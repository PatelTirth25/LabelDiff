use std::{
    env,
    error::Error,
    io::{self, Read},
    time::SystemTime,
};

use labeldiff_domain::{
    pricing::{PriceInput, PriceObservation, PriceSourceKind},
    purchase_spec::PurchaseSpec,
};
use labeldiff_storage::pricing::PriceWriteError;
use serde::de::DeserializeOwned;
use serde_json::json;
use sha2::{Digest, Sha256};

const INPUT_LIMIT: u64 = 8192;

pub fn validate_spec() -> Result<(), Box<dyn Error>> {
    let spec: PurchaseSpec = read_json()?;
    println!("{}", serde_json::to_string(&spec)?);
    Ok(())
}

pub async fn record_price() -> Result<(), Box<dyn Error>> {
    if !matches!(env::var("APP_ENV").as_deref(), Ok("local" | "test")) {
        return Err("set APP_ENV=local or APP_ENV=test to record price observations".into());
    }
    let input: PriceInput =
        read_json().map_err(|_| "price observation must be valid JSON within 8 KiB")?;
    let price = PriceObservation::try_from(input)?;
    let pool = crate::database_pool()?.ok_or("DATABASE_URL is required to record prices")?;
    let recorded = labeldiff_storage::pricing::record_price(&pool, &price).await;
    pool.close().await;
    let recorded = recorded.map_err(|error| match error {
        PriceWriteError::RecordConflict => {
            "price source record was already recorded with different data"
        }
        PriceWriteError::Database(_) => "could not record the price observation",
    })?;
    println!(
        "{}",
        json!({
            "id": recorded.id,
            "listing_id": recorded.listing_id,
            "trade_item_id": recorded.trade_item_id,
            "mapping_state": recorded.mapping_state,
            "replayed": recorded.replayed,
        })
    );
    Ok(())
}

fn read_json<T: DeserializeOwned>() -> Result<T, Box<dyn Error>> {
    let mut input = Vec::new();
    io::stdin()
        .lock()
        .take(INPUT_LIMIT + 1)
        .read_to_end(&mut input)?;
    if input.len() as u64 > INPUT_LIMIT {
        return Err("JSON input exceeds 8 KiB".into());
    }
    Ok(serde_json::from_slice(&input)?)
}

pub async fn receipt_command(command: &str, reference: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(env::var("APP_ENV").as_deref(), Ok("local" | "test")) {
        return Err("set APP_ENV=local or APP_ENV=test to use the receipt importer".into());
    }
    if !(1..=128).contains(&reference.len())
        || !reference
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(
            "enter a non-sensitive reference using letters, numbers, dots, dashes or underscores"
                .into(),
        );
    }
    let pool = crate::database_pool()?.ok_or("DATABASE_URL is required for receipt import")?;
    if command == "receipt-status" {
        let status = labeldiff_storage::pricing::receipt_status(&pool, reference)
            .await
            .map_err(|_| "could not read receipt import status")?;
        println!("{}", json!(status));
        return Ok(());
    }
    const BATCH_LIMIT: u64 = 128 * 1024;
    let mut input = Vec::new();
    io::stdin()
        .lock()
        .take(BATCH_LIMIT + 1)
        .read_to_end(&mut input)?;
    if input.len() as u64 > BATCH_LIMIT {
        return Err("receipt JSONL exceeds 128 KiB".into());
    }
    let hash: [u8; 32] = Sha256::digest(&input).into();
    let now: chrono::DateTime<chrono::Utc> = SystemTime::now().into();
    let mut records = Vec::new();
    for (line, row) in std::str::from_utf8(&input)?
        .lines()
        .filter(|row| !row.trim().is_empty())
        .enumerate()
    {
        if line >= 64 || row.len() as u64 > INPUT_LIMIT {
            return Err("receipt import is limited to 64 records and 8 KiB per record".into());
        }
        let payload: PriceInput = serde_json::from_str(row)
            .map_err(|_| format!("invalid receipt observation on record {}", line + 1))?;
        if payload.source_kind != PriceSourceKind::AuthorizedReceipt || payload.observed_at > now {
            return Err(
                "receipt records require authorized_receipt and an observation time in the past"
                    .into(),
            );
        }
        records.push(PriceObservation::try_from(payload)?);
    }
    let source = &records
        .first()
        .ok_or("provide at least one receipt record")?
        .input()
        .source_key;
    if records
        .iter()
        .any(|price| price.input().source_key != *source)
    {
        return Err("each batch must contain one authorized receipt source".into());
    }
    let recorded =
        labeldiff_storage::pricing::import_receipts(&pool, source, reference, &hash, &records)
            .await;
    pool.close().await;
    let recorded = recorded.map_err(|error| error.to_string())?;
    println!(
        "{}",
        json!({"source_key":source, "recorded":recorded, "replayed": records.len() - recorded})
    );
    Ok(())
}
