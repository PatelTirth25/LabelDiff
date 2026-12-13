CREATE TABLE sources (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_key TEXT COLLATE "C" NOT NULL UNIQUE CHECK (octet_length(source_key) BETWEEN 1 AND 512),
    name TEXT NOT NULL CHECK (btrim(name) <> '')
);

CREATE TABLE brands (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL CHECK (btrim(name) <> ''),
    name_key TEXT COLLATE "C" NOT NULL UNIQUE CHECK (octet_length(name_key) BETWEEN 1 AND 512)
);

CREATE TABLE families (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    brand_id UUID NOT NULL REFERENCES brands(id),
    name TEXT NOT NULL CHECK (btrim(name) <> ''),
    name_key TEXT COLLATE "C" NOT NULL CHECK (octet_length(name_key) BETWEEN 1 AND 512),
    UNIQUE (brand_id, name_key)
);

CREATE TABLE variants (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    family_id UUID NOT NULL REFERENCES families(id),
    name TEXT NOT NULL CHECK (btrim(name) <> ''),
    name_key TEXT COLLATE "C" NOT NULL CHECK (octet_length(name_key) BETWEEN 1 AND 512),
    UNIQUE (family_id, name_key)
);

CREATE TABLE trade_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    variant_id UUID NOT NULL REFERENCES variants(id),
    market TEXT NOT NULL CHECK (market = 'IN'),
    pack_count BIGINT NOT NULL CHECK (pack_count BETWEEN 1 AND 4294967295),
    each_amount NUMERIC NOT NULL CHECK (each_amount >= 0 AND each_amount < 'Infinity'::numeric),
    each_unit TEXT NOT NULL CHECK (each_unit IN ('g', 'ml'))
);

CREATE INDEX trade_items_by_variant ON trade_items (variant_id);

CREATE TABLE identifiers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trade_item_id UUID NOT NULL REFERENCES trade_items(id),
    source_id UUID NOT NULL REFERENCES sources(id),
    namespace TEXT COLLATE "C" NOT NULL CHECK (octet_length(namespace) BETWEEN 1 AND 64),
    scope TEXT COLLATE "C" NOT NULL DEFAULT '' CHECK (octet_length(scope) <= 256),
    canonical_value TEXT COLLATE "C" NOT NULL CHECK (octet_length(canonical_value) BETWEEN 1 AND 512),
    original_value TEXT NOT NULL CHECK (original_value <> ''),
    retired_at TIMESTAMPTZ,
    CHECK (namespace <> 'gtin' OR (
        scope = ''
        AND original_value COLLATE "C" ~ '^([0-9]{8}|[0-9]{12,14})$'
        AND canonical_value = lpad(original_value, 14, '0')
    ))
);

CREATE UNIQUE INDEX identifiers_one_active_mapping
    ON identifiers (namespace, scope, canonical_value) WHERE retired_at IS NULL;
CREATE INDEX identifiers_by_trade_item ON identifiers (trade_item_id);
CREATE INDEX identifiers_by_source ON identifiers (source_id);

CREATE TABLE identity_conflicts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    identifier_id UUID NOT NULL REFERENCES identifiers(id),
    source_id UUID NOT NULL REFERENCES sources(id),
    submitted_gtin TEXT NOT NULL CHECK (submitted_gtin COLLATE "C" ~ '^([0-9]{8}|[0-9]{12,14})$'),
    claimed_brand TEXT NOT NULL CHECK (btrim(claimed_brand) <> ''),
    claimed_family TEXT NOT NULL CHECK (btrim(claimed_family) <> ''),
    claimed_variant TEXT NOT NULL CHECK (btrim(claimed_variant) <> ''),
    claimed_market TEXT NOT NULL CHECK (claimed_market = 'IN'),
    claimed_pack_count BIGINT NOT NULL CHECK (claimed_pack_count BETWEEN 1 AND 4294967295),
    claimed_each_amount NUMERIC NOT NULL
        CHECK (claimed_each_amount >= 0 AND claimed_each_amount < 'Infinity'::numeric),
    claimed_each_unit TEXT NOT NULL CHECK (claimed_each_unit IN ('g', 'kg', 'ml', 'l')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX identity_conflicts_by_identifier ON identity_conflicts (identifier_id, source_id);
CREATE INDEX identity_conflicts_by_source ON identity_conflicts (source_id);
