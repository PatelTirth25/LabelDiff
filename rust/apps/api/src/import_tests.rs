use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use super::{ImportToken, MAX_BODY_BYTES, router};
use crate::proposal::prepare_proposal;

const START: &str = "/internal/v1/import-runs";
const TOKEN: &str = "synthetic-local-token-for-tests-00000";

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../contracts/fixtures/proposal-valid.json"
    ))
    .unwrap()
}

fn invalid_fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../contracts/fixtures/proposal-invalid.json"
    ))
    .unwrap()
}

async fn post(app: &Router, path: &str, content: String, authorize: bool) -> (StatusCode, Value) {
    let mut request = Request::post(path).header(header::CONTENT_TYPE, "application/json");
    if authorize {
        request = request.header(header::AUTHORIZATION, format!("Bearer {TOKEN}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(content)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), MAX_BODY_BYTES)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

async fn public_get(app: &Router, path: &str) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), MAX_BODY_BYTES)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
#[ignore = "requires a fresh disposable PostgreSQL database"]
async fn postgres_off_rights_hold_blocks_publication() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("LABELDIFF_OFF_RIGHTS_TEST_DATABASE_URL")?;
    let pool = labeldiff_storage::connect_lazy(&url)?;
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM pg_tables WHERE schemaname = current_schema())",
    )
    .fetch_one(&pool)
    .await?;
    assert!(empty, "rights tests need an empty disposable database");
    labeldiff_storage::migrate(&pool).await?;
    let token = ImportToken::new(TOKEN)?;
    let import = router(Some(pool.clone()), token);
    let reviewer = crate::review::router(Some(pool.clone()), token, "fixture-reviewer".into());
    let public = crate::catalog::router(Some(pool.clone()));

    for (source, gtin, expected_status) in [
        ("open_food_facts", "01020304", StatusCode::CONFLICT),
        ("synthetic-rights-fixture", "001234500014", StatusCode::OK),
    ] {
        let run = Uuid::new_v4();
        let start =
            json!({"run_id": run, "source": source, "source_name": "Synthetic rights fixture"});
        assert_eq!(
            post(&import, START, start.to_string(), true).await.0,
            StatusCode::OK
        );
        let mut proposal = fixture();
        proposal["gtin"] = json!(gtin);
        let body = json!({"batch_id": Uuid::new_v4(), "proposals": [proposal]});
        let (status, receipt) = post(
            &import,
            &format!("{START}/{run}/batches"),
            body.to_string(),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let observation = receipt["rows"][0]["observation_id"].as_str().unwrap();
        let decision = json!({"action": "accept", "reason": "Synthetic rights test"});
        let (status, result) = post(
            &reviewer,
            &format!("/admin/v1/review-tasks/{observation}/decision"),
            decision.to_string(),
            true,
        )
        .await;
        assert_eq!(status, expected_status);
        let barcode = format!("/v1/products/by-gtin/{gtin}");
        if source == "open_food_facts" {
            assert_eq!(result["code"], "source_rights_pending");
            assert_eq!(public_get(&public, &barcode).await.0, StatusCode::NOT_FOUND);
        } else {
            let (status, product) = public_get(&public, &barcode).await;
            assert_eq!(status, StatusCode::OK);
            let item = product["id"].as_str().unwrap();
            let version = receipt["rows"][0]["version_id"].as_str().unwrap();
            let detail = format!("/v1/products/{item}/versions/{version}");
            assert_eq!(public_get(&public, &detail).await.0, StatusCode::OK);

            sqlx::query("UPDATE sources SET publication_hold_reason = 'Synthetic hold' WHERE source_key = $1")
                .bind(source).execute(&pool).await?;
            assert_eq!(public_get(&public, &barcode).await.0, StatusCode::NOT_FOUND);
            assert_eq!(public_get(&public, &detail).await.0, StatusCode::NOT_FOUND);
            assert_eq!(
                public_get(&public, "/v1/products?limit=1").await.1["products"],
                json!([])
            );
        }
    }
    Ok(())
}

#[test]
fn accepts_and_rejects_shared_wire_fixtures() {
    assert!(prepare_proposal(fixture()).is_ok());
    assert_eq!(
        prepare_proposal(invalid_fixture()).err(),
        Some("invalid_proposal")
    );
    let mut wrong_checksum = fixture();
    wrong_checksum["gtin"] = json!("01020305");
    assert_eq!(
        prepare_proposal(wrong_checksum).err(),
        Some("invalid_gtin_check_digit")
    );
}

#[test]
fn raw_hash_deduplication_excludes_retrieval_time() {
    let mut original = fixture();
    original.as_object_mut().unwrap().remove("source_revision");
    let mut repeat = original.clone();
    repeat["retrieved_at"] = json!("2026-12-13T06:00:00Z");
    repeat["source_revision"] = Value::Null;
    let key = |value| {
        prepare_proposal(value)
            .ok()
            .unwrap()
            .observation
            .revision_key
    };
    assert_eq!(key(original.clone()), key(repeat.clone()));
    repeat["price_paise"] = json!(100);
    assert_ne!(key(original), key(repeat));
}

#[tokio::test]
async fn authenticates_before_reading_and_bounds_body_and_row_count() {
    let app = router(None, ImportToken::new(TOKEN).unwrap());
    let (status, error) = post(&app, START, "wrong-shaped json".into(), false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(error["code"], "unauthorized");
    assert!(Uuid::parse_str(error["request_id"].as_str().unwrap()).is_ok());

    let (status, error) = post(&app, START, " ".repeat(MAX_BODY_BYTES + 1), true).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(error["code"], "body_too_large");

    let finish = format!("{START}/{}/finish", Uuid::new_v4());
    let (status, error) = post(&app, &finish, " ".repeat(MAX_BODY_BYTES + 1), true).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(error["code"], "body_too_large");

    let url = format!("{START}/{}/batches", Uuid::new_v4());
    let content = json!({"batch_id": Uuid::new_v4(), "proposals": vec![Value::Null; 101]});
    let (status, error) = post(&app, &url, content.to_string(), true).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["code"], "invalid_batch_size");
}

#[tokio::test]
#[ignore = "requires a fresh disposable PostgreSQL database"]
async fn postgres_import_batch_provenance_versions_and_replay()
-> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("LABELDIFF_IMPORT_TEST_DATABASE_URL")?;
    let pool = labeldiff_storage::connect_lazy(&url)?;
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM pg_tables WHERE schemaname = current_schema())",
    )
    .fetch_one(&pool)
    .await?;
    assert!(empty, "import tests need an empty disposable database");
    labeldiff_storage::migrate(&pool).await?;
    let app = router(Some(pool.clone()), ImportToken::new(TOKEN)?);
    let run = Uuid::new_v4();
    let batches = format!("{START}/{run}/batches");
    let start = json!({"run_id": run, "source": "synthetic", "source_name": "Synthetic labels"});
    assert_eq!(
        post(&app, START, start.to_string(), true).await,
        (StatusCode::OK, json!({"run_id": run}))
    );
    assert_eq!(
        post(&app, START, start.to_string(), true).await.0,
        StatusCode::OK
    );

    let first = fixture();
    let mut second = first.clone();
    second["source_revision"] = json!("fixture-r2");
    second["retrieved_at"] = json!("2026-12-13T05:00:00Z");
    second["gtin"] = json!("00000001020304");
    second["quantity_raw"] = json!("0.35 kg");
    second["raw_record_ref"] = json!("synthetic/record-02.json");
    second["ingredients"][0] = json!("Roasted  peanuts");
    second.as_object_mut().unwrap().remove("observed_on");

    let mut price = second.clone();
    price["source_revision"] = json!("fixture-r3");
    price["price_paise"] = json!(17500);
    price.as_object_mut().unwrap().remove("ingredients");
    price.as_object_mut().unwrap().remove("nutrients");

    let mut changed = price.clone();
    changed["source_revision"] = json!("fixture-r4");
    changed["ingredients"] = json!(["Salt", "Roasted peanuts"]);

    let mut conflict = changed.clone();
    conflict["source_revision"] = json!("fixture-r5");
    conflict["brand"] = json!("Another Fixture Brand");

    // Force a late database failure after an earlier proposal in the same batch has been written.
    sqlx::query("ALTER TABLE observations ADD CONSTRAINT test_reject_raw_ref CHECK (raw_record_ref <> 'synthetic/fail')")
        .execute(&pool).await?;
    let mut blocked = second.clone();
    blocked["raw_record_ref"] = json!("synthetic/fail");
    let batch_id = Uuid::new_v4();
    let (status, error) = post(
        &app,
        &batches,
        json!({"batch_id":batch_id,"proposals":[first, blocked]}).to_string(),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(error["code"], "import_unavailable");
    let wrote_rows: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM trade_items UNION ALL SELECT FROM observations UNION ALL SELECT FROM import_batches)",
    ).fetch_one(&pool).await?;
    assert!(!wrote_rows);

    let proposals = [first, second, price, changed, invalid_fixture(), conflict];
    let payload = json!({"batch_id":batch_id,"proposals":proposals}).to_string();
    let (request, concurrent_retry) = tokio::join!(
        post(&app, &batches, payload.clone(), true),
        post(&app, &batches, payload.clone(), true),
    );
    assert_eq!(request, concurrent_retry);
    assert_eq!(request.0, StatusCode::OK, "{}", request.1);
    let receipt = request.1;
    assert_eq!(
        receipt["counts"],
        json!({"recorded":4,"duplicate":0,"rejected":1,"quarantined":1})
    );
    let rows = receipt["rows"].as_array().unwrap();
    assert_ne!(rows[0]["observation_id"], rows[1]["observation_id"]);
    assert_eq!(rows[0]["version_id"], rows[1]["version_id"]);
    assert_eq!(rows[0]["version_id"], rows[2]["version_id"]);
    assert_ne!(rows[0]["version_id"], rows[3]["version_id"]);
    assert_eq!(rows[4]["code"], "invalid_proposal");
    assert_eq!(rows[5]["code"], "identity_conflict");

    let dates: Vec<(Option<String>, bool, String)> = sqlx::query_as(
        "SELECT observed_on::text, observed_at IS NULL, raw_record_ref FROM observations ORDER BY sequence",
    ).fetch_all(&pool).await?;
    assert_eq!(
        dates[0],
        (
            Some("2026-12-11".into()),
            true,
            "synthetic/record-01.json".into()
        )
    );
    assert_eq!(dates[1], (None, true, "synthetic/record-02.json".into()));
    let inherited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM version_claim_links l JOIN field_claims f ON f.id = l.claim_id
         WHERE l.observation_id = $1 AND f.observation_id <> l.observation_id",
    )
    .bind(
        rows[2]["observation_id"]
            .as_str()
            .unwrap()
            .parse::<Uuid>()?,
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(inherited, 2);
    let immutable = sqlx::query("UPDATE observations SET raw_record_ref = 'synthetic/changed'")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        immutable.as_database_error().unwrap().code().as_deref(),
        Some("55000")
    );

    let reused = post(
        &app,
        &batches,
        json!({"batch_id": batch_id, "proposals": [fixture()]}).to_string(),
        true,
    )
    .await;
    assert_eq!(
        (reused.0, &reused.1["code"]),
        (StatusCode::CONFLICT, &json!("id_reused"))
    );
    let replay = post(
        &app,
        &batches,
        json!({"batch_id": Uuid::new_v4(), "proposals": proposals}).to_string(),
        true,
    )
    .await;
    assert_eq!(
        replay.1["counts"],
        json!({"recorded":0,"duplicate":4,"rejected":1,"quarantined":1})
    );
    let counts: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM trade_items), (SELECT count(*) FROM observations),
                (SELECT count(*) FROM label_versions), (SELECT count(*) FROM evidence_assets),
                (SELECT count(*) FROM identity_conflicts)",
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(counts, (1, 4, 2, 4, 1));

    let finish = format!("{START}/{run}/finish");
    let result = post(&app, &finish, String::new(), true).await;
    assert_eq!(
        result,
        (
            StatusCode::OK,
            json!({"run_id":run,"counts":{"recorded":4,"duplicate":4,"rejected":2,"quarantined":2}})
        )
    );
    assert_eq!(post(&app, &finish, String::new(), true).await, result);
    assert_eq!(
        post(&app, &batches, payload, true).await,
        (StatusCode::OK, receipt)
    );
    let after_finish = post(
        &app,
        &batches,
        json!({"batch_id": Uuid::new_v4(),"proposals":[fixture()]}).to_string(),
        true,
    )
    .await;
    assert_eq!(after_finish.0, StatusCode::CONFLICT);
    assert_eq!(after_finish.1["code"], "run_finished");
    Ok(())
}
