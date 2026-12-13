use std::time::Duration;

use labeldiff_domain::{DomainError, Gtin, Market, TradeItemId, TradeItemIdentity};
use labeldiff_storage::{
    IdentityResolution, PgPool, ResolveIdentityError, connect_lazy, migrate, resolve_gtin,
};
use sqlx::{Acquire, types::Uuid};

#[tokio::test]
#[ignore = "requires a fresh disposable PostgreSQL database"]
async fn postgres_identity() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("LABELDIFF_IDENTITY_TEST_DATABASE_URL")?;
    let pool = connect_lazy(&url)?;
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT FROM pg_tables WHERE schemaname = current_schema())",
    )
    .fetch_one(&pool)
    .await?;
    assert!(empty, "identity tests need an empty disposable database");
    migrate(&pool).await?;
    migrate(&pool).await?;
    let versions: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY version")
            .fetch_all(&pool)
            .await?;
    assert!(versions.starts_with(&[1, 2]));

    check_constraints(&pool).await?;
    check_resolution(&pool).await?;
    check_concurrent_resolution(&pool).await?;
    Ok(())
}

async fn check_constraints(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (item, source): (Uuid, Uuid) = sqlx::query_as(
        "WITH source AS (
             INSERT INTO sources (source_key, name) VALUES ('schema-fixture', 'Schema fixture') RETURNING id
         ), brand AS (
             INSERT INTO brands (name, name_key) VALUES ('Fixture', 'fixture') RETURNING id
         ), family AS (
             INSERT INTO families (brand_id, name, name_key) SELECT id, 'Spread', 'spread' FROM brand RETURNING id
         ), variant AS (
             INSERT INTO variants (family_id, name, name_key) SELECT id, 'Crunchy', 'crunchy' FROM family RETURNING id
         ), item AS (
             INSERT INTO trade_items (variant_id, market, pack_count, each_amount, each_unit)
             SELECT id, 'IN', 1, 350, 'g' FROM variant RETURNING id
         )
         SELECT item.id, source.id FROM item, source",
    )
    .fetch_one(&mut *tx)
    .await?;

    let insert_identifier = "INSERT INTO identifiers (
            trade_item_id, source_id, namespace, canonical_value, original_value, retired_at
        ) VALUES ($1, $2, 'gtin', '00000001020304', '01020304', $3::text::timestamptz)";
    sqlx::query(insert_identifier)
        .bind(item)
        .bind(source)
        .bind(None::<&str>)
        .execute(&mut *tx)
        .await?;

    let mut savepoint = tx.begin().await?;
    let duplicate = sqlx::query(insert_identifier)
        .bind(item)
        .bind(source)
        .bind(None::<&str>)
        .execute(&mut *savepoint)
        .await
        .unwrap_err();
    assert_eq!(
        duplicate.as_database_error().unwrap().code().as_deref(),
        Some("23505")
    );
    savepoint.rollback().await?;

    let mut savepoint = tx.begin().await?;
    let invalid_parent = sqlx::query(
        "INSERT INTO families (brand_id, name, name_key) VALUES ($1, 'Orphan', 'orphan')",
    )
    .bind(Uuid::nil())
    .execute(&mut *savepoint)
    .await
    .unwrap_err();
    assert_eq!(
        invalid_parent
            .as_database_error()
            .unwrap()
            .code()
            .as_deref(),
        Some("23503")
    );
    savepoint.rollback().await?;

    sqlx::query(insert_identifier)
        .bind(item)
        .bind(source)
        .bind("2026-12-12T00:00:00Z")
        .execute(&mut *tx)
        .await?;
    let mappings: i64 = sqlx::query_scalar("SELECT count(*) FROM identifiers")
        .fetch_one(&mut *tx)
        .await?;
    assert_eq!(mappings, 2);
    tx.rollback().await?;
    let any_rows: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM identifiers UNION ALL SELECT FROM trade_items
                         UNION ALL SELECT FROM variants UNION ALL SELECT FROM families
                         UNION ALL SELECT FROM brands
                         UNION ALL SELECT FROM sources WHERE source_key = 'schema-fixture')",
    )
    .fetch_one(pool)
    .await?;
    assert!(!any_rows);
    Ok(())
}

async fn check_resolution(pool: &PgPool) -> Result<(), Box<dyn std::error::Error>> {
    sqlx::query("INSERT INTO sources (source_key, name) VALUES ('fixture-a', 'Fixture A'), ('fixture-b', 'Fixture B')")
        .execute(pool)
        .await?;
    let gtin: Gtin = "01020304".parse()?;
    let padded: Gtin = gtin.canonical().parse()?;
    let product = fixture_product("Fixture Café", "Crunchy", "350 g");
    let equivalent = fixture_product(" fixture\u{00a0}CAFÉ ", "CRUNCHY", "0.35 kg");
    let unknown = resolve_gtin(pool, "not-registered", &gtin, &product).await;
    assert!(matches!(unknown, Err(ResolveIdentityError::UnknownSource)));
    let invalid = resolve_gtin(
        pool,
        "fixture-a",
        &gtin,
        &fixture_product("  ", "Crunchy", "350 g"),
    )
    .await;
    assert!(matches!(
        invalid,
        Err(ResolveIdentityError::InvalidIdentity(
            DomainError::InvalidIdentityName
        ))
    ));

    let IdentityResolution::Created(item) =
        resolve_gtin(pool, "fixture-a", &gtin, &product).await?
    else {
        panic!("the first import should create a trade item");
    };
    assert_eq!(
        resolve_gtin(pool, "fixture-a", &gtin, &product).await?,
        IdentityResolution::Matched(item)
    );
    assert_eq!(
        resolve_gtin(pool, "fixture-b", &padded, &equivalent).await?,
        IdentityResolution::Matched(item)
    );

    let different_brand = fixture_product("Another Brand", "Crunchy", "350 g");
    let conflict = resolve_gtin(pool, "fixture-b", &gtin, &different_brand).await?;
    let IdentityResolution::Conflict(conflict_id) = conflict else {
        panic!("the same GTIN with a different brand should queue a conflict");
    };
    assert_eq!(
        resolve_gtin(pool, "fixture-b", &gtin, &different_brand).await?,
        conflict
    );
    let queued_claim: (Uuid, String, String, String) = sqlx::query_as(
        "SELECT i.trade_item_id, s.source_key, c.claimed_brand, c.submitted_gtin
         FROM identity_conflicts c JOIN identifiers i ON i.id = c.identifier_id
         JOIN sources s ON s.id = c.source_id WHERE c.id = $1",
    )
    .bind(conflict_id.as_uuid())
    .fetch_one(pool)
    .await?;
    assert_eq!(
        queued_claim,
        (
            item.as_uuid(),
            "fixture-b".into(),
            "Another Brand".into(),
            gtin.original().into()
        )
    );

    let multipack = fixture_product("Fixture Café", "Crunchy", "2 × 175 g");
    assert!(matches!(
        resolve_gtin(pool, "fixture-a", &gtin, &multipack).await?,
        IdentityResolution::Conflict(_)
    ));
    assert_eq!(
        resolve_gtin(pool, "fixture-a", &gtin, &product).await?,
        IdentityResolution::Matched(item)
    );

    let different_gtin: Gtin = "001234500014".parse()?;
    let similar_name = fixture_product("Fixture Café", "Extra Crunchy", "350 g");
    let IdentityResolution::Created(other_item) =
        resolve_gtin(pool, "fixture-a", &different_gtin, &similar_name).await?
    else {
        panic!("a different GTIN should create another trade item");
    };
    assert_ne!(other_item, item);
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM trade_items), (SELECT count(*) FROM identifiers),
                (SELECT count(*) FROM identity_conflicts), (SELECT count(*) FROM brands)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(counts, (2, 2, 2, 1));
    let original: String =
        sqlx::query_scalar("SELECT original_value FROM identifiers WHERE trade_item_id = $1")
            .bind(item.as_uuid())
            .fetch_one(pool)
            .await?;
    assert_eq!(original, gtin.original());
    Ok(())
}

async fn check_concurrent_resolution(pool: &PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let gtin: Gtin = "0991234567899".parse()?;
    let padded: Gtin = gtin.canonical().parse()?;
    let product = fixture_product("Fixture Café", "Smooth", "500 g");
    let mut blocker = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1::text::bigint)")
        .bind(gtin.canonical())
        .execute(&mut *blocker)
        .await?;

    let (first, second, ()) = tokio::join!(
        resolve_gtin(pool, "fixture-a", &gtin, &product),
        resolve_gtin(pool, "fixture-b", &padded, &product),
        async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let waiting: i64 = sqlx::query_scalar(
                        "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND NOT granted
                         AND database = (SELECT oid FROM pg_database WHERE datname = current_database())",
                    )
                    .fetch_one(pool)
                    .await
                    .unwrap();
                    if waiting == 2 {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("both imports should wait for the same GTIN lock");
            blocker.commit().await.unwrap();
        }
    );
    let item: TradeItemId = match (first?, second?) {
        (IdentityResolution::Created(item), IdentityResolution::Matched(other))
        | (IdentityResolution::Matched(other), IdentityResolution::Created(item))
            if item == other =>
        {
            item
        }
        other => panic!("expected one creation and one match for the same item, got {other:?}"),
    };
    let mappings: Vec<Uuid> =
        sqlx::query_scalar("SELECT trade_item_id FROM identifiers WHERE canonical_value = $1")
            .bind(gtin.canonical())
            .fetch_all(pool)
            .await?;
    assert_eq!(mappings, [item.as_uuid()]);
    let total_items: i64 = sqlx::query_scalar("SELECT count(*) FROM trade_items")
        .fetch_one(pool)
        .await?;
    assert_eq!(total_items, 3);
    Ok(())
}

fn fixture_product(brand: &str, variant: &str, pack: &str) -> TradeItemIdentity {
    TradeItemIdentity {
        brand: brand.into(),
        family: "Peanut Butter".into(),
        variant: variant.into(),
        market: Market::India,
        pack: pack.parse().unwrap(),
    }
}
