# 0004 — Consumer catalog reads

## Context

Consumers need to discover reviewed products, distinguish evidence sources, and open approved label images. Search also needs predictable pagination when there is a spelling variation.

## Decision

Keep catalog reads in the existing Rust API. Search reuses the published-item full-text index and adds a PostgreSQL `pg_trgm` index for fallback matching. Map a small set of category aliases at query time. Sort exact matches first and paginate by match tier and item ID. Existing UUID-only search cursors are read as exact matches. [PostgreSQL trigram indexes](https://www.postgresql.org/docs/17/pgtrgm.html)

Expose reviewed source status, a typed label snapshot, and references to approved preview images. SvelteKit uses request-scoped server clients and serves previews through a same-origin route. The evidence view determines which image references are public. The consumer routes receive approved data through the API contracts.

## Consequences

The search migration requires the PostgreSQL `pg_trgm` extension. Typo matching is used for strings of five or more characters. The catalog can be explored before physical curation finishes, with an explicit empty state for a database without published items.

The home page uses generic jar and protein bar category photography generated with the built-in imagegen tool. The prompts specified an editorial green still life, a peanut butter jar on pale sand, and cut protein bars on ochre. The artwork is decorative and only appears on the category and home surfaces. [Web assets](../../web/static/catalog/)
