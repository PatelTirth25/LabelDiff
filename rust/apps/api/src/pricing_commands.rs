use std::{
    env,
    error::Error,
    io::{self, Read},
};

use labeldiff_domain::{
    pricing::{PriceInput, PriceObservation},
    purchase_spec::PurchaseSpec,
};
use labeldiff_storage::pricing::PriceWriteError;
use serde::de::DeserializeOwned;
use serde_json::json;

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
