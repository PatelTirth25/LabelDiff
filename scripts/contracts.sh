#!/usr/bin/env bash
set -euo pipefail

case "${1:-}" in
    generate|check) mode=$1 ;;
    *) echo 'usage: bash scripts/contracts.sh generate|check' >&2; exit 2 ;;
esac

cd -- "$(dirname -- "$0")/.."
temporary=$(mktemp -d)
trap 'rm -rf -- "$temporary"' EXIT

export_contract() {
    cargo run --quiet --locked --manifest-path rust/Cargo.toml --package labeldiff-api -- "$1"
}

export_contract openapi > "$temporary/openapi.json"
export_contract proposal-schema > "$temporary/proposal-v1.schema.json"
pnpm --dir web exec openapi-typescript "$temporary/openapi.json" -o "$temporary/api.ts"

publish_contract() {
    if [[ "$mode" == check ]]; then
        if ! cmp -s -- "$temporary/$1" "$2"; then
            printf '%s is stale. Run make contracts.\n' "$2" >&2
            return 1
        fi
    else
        mkdir -p -- "$(dirname -- "$2")"
        cp -- "$temporary/$1" "$2"
    fi
}

publish_contract openapi.json contracts/openapi.json
publish_contract proposal-v1.schema.json python/src/labeldiff_ingest/proposal-v1.schema.json
publish_contract api.ts web/src/lib/api.generated.ts
