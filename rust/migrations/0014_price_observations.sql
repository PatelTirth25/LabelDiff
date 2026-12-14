CREATE TABLE retailers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    retailer_key TEXT COLLATE "C" NOT NULL UNIQUE
        CHECK (retailer_key ~ '^[A-Za-z0-9._-]{1,128}$')
);

CREATE TABLE retailer_listings (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    retailer_id UUID NOT NULL REFERENCES retailers(id),
    market TEXT NOT NULL CHECK (market = 'IN'),
    listing_key TEXT COLLATE "C" NOT NULL CHECK (listing_key ~ '^[A-Za-z0-9._-]{1,128}$'),
    UNIQUE (retailer_id, market, listing_key)
);

-- Retain the exact identifiers claimed for a listing. Competing claims put every offer on hold.
CREATE TABLE listing_mappings (
    listing_id UUID NOT NULL REFERENCES retailer_listings(id),
    canonical_gtin TEXT COLLATE "C" NOT NULL CHECK (canonical_gtin ~ '^[0-9]{14}$'),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (listing_id, canonical_gtin)
);

CREATE TABLE price_observations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    listing_id UUID NOT NULL REFERENCES retailer_listings(id),
    source_id UUID NOT NULL REFERENCES sources(id),
    source_kind TEXT NOT NULL CHECK (source_kind IN ('synthetic', 'authorized_receipt', 'permitted_source')),
    source_record_key TEXT COLLATE "C" NOT NULL CHECK (source_record_key ~ '^[A-Za-z0-9._-]{1,128}$'),
    input_hash BYTEA NOT NULL CHECK (octet_length(input_hash) = 32),
    reported_gtin TEXT COLLATE "C",
    canonical_gtin TEXT COLLATE "C",
    mapping_state TEXT NOT NULL CHECK (mapping_state IN ('exact', 'unresolved', 'ambiguous', 'incompatible_pack')),
    trade_item_id UUID REFERENCES trade_items(id),
    CHECK ((mapping_state = 'exact') = (trade_item_id IS NOT NULL)),
    CHECK (canonical_gtin IS NOT NULL OR mapping_state = 'unresolved'),
    CHECK ((reported_gtin IS NULL AND canonical_gtin IS NULL)
        OR (reported_gtin IS NOT NULL AND canonical_gtin IS NOT NULL
            AND reported_gtin ~ '^([0-9]{8}|[0-9]{12,14})$' AND canonical_gtin = lpad(reported_gtin, 14, '0'))),
    FOREIGN KEY (listing_id, canonical_gtin) REFERENCES listing_mappings(listing_id, canonical_gtin),
    pack_count BIGINT CHECK (pack_count BETWEEN 1 AND 4294967295),
    each_amount NUMERIC CHECK (each_amount > 0 AND each_amount < 'Infinity'::numeric),
    each_unit TEXT CHECK (each_unit IN ('g', 'ml')),
    CHECK (num_nonnulls(pack_count, each_amount, each_unit) IN (0, 3)),
    location_scope TEXT NOT NULL,
    location_key TEXT COLLATE "C" NOT NULL,
    CHECK ((location_scope = 'national' AND location_key = '')
        OR (location_scope = 'city' AND location_key ~ '^[A-Z]{2}:.+$' AND octet_length(location_key) <= 83)
        OR (location_scope = 'postal_code' AND location_key ~ '^[1-9][0-9]{5}$')),
    observed_at TIMESTAMPTZ NOT NULL CHECK (isfinite(observed_at)),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    currency TEXT NOT NULL CHECK (currency = 'INR'),
    price_kind TEXT NOT NULL CHECK (price_kind IN ('mrp', 'sale')),
    amount_paise INTEGER NOT NULL CHECK (amount_paise BETWEEN 1 AND 100000000),
    availability TEXT CHECK (availability IN ('available', 'unavailable', 'unknown')),
    promotions JSONB NOT NULL CHECK (jsonb_typeof(promotions) = 'array' AND jsonb_array_length(promotions) <= 4),
    CHECK ((price_kind = 'sale' AND availability IS NOT NULL)
        OR (price_kind = 'mrp' AND availability IS NULL AND promotions = '[]'::jsonb)),
    UNIQUE (source_id, source_record_key)
);

CREATE INDEX sale_prices_by_item_location_time
    ON price_observations (trade_item_id, location_scope, location_key, observed_at DESC, id)
    WHERE mapping_state = 'exact' AND price_kind = 'sale';
CREATE INDEX prices_by_listing_time ON price_observations (listing_id, observed_at DESC, id);

CREATE TRIGGER listing_mappings_immutable BEFORE UPDATE OR DELETE ON listing_mappings
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();
CREATE TRIGGER price_observations_immutable BEFORE UPDATE OR DELETE ON price_observations
    FOR EACH ROW EXECUTE FUNCTION reject_evidence_mutation();

CREATE VIEW ambiguous_retailer_listings AS
SELECT listing_id FROM listing_mappings GROUP BY listing_id HAVING count(*) > 1
UNION
SELECT listing_id FROM price_observations WHERE mapping_state = 'incompatible_pack';

-- Keep real sale observations, including availability and promotions, for context-specific evaluation.
-- A new conflict or identifier reassignment must never move an old observation to a different item.
CREATE VIEW mapped_sale_prices AS
SELECT p.*, l.retailer_id, l.market
FROM price_observations p
JOIN retailer_listings l ON l.id = p.listing_id
JOIN sources s ON s.id = p.source_id AND s.publication_hold_reason IS NULL
JOIN catalog_products item ON item.id = p.trade_item_id AND p.canonical_gtin = ANY(item.gtins)
WHERE p.price_kind = 'sale' AND p.mapping_state = 'exact'
  AND NOT EXISTS (
      SELECT FROM ambiguous_retailer_listings disputed WHERE disputed.listing_id = p.listing_id
  );
