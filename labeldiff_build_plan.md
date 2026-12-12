# LabelDiff 2.0 + PurchaseSpec — Engineering Handbook

**Status:** Proposed implementation plan; no implementation assumed complete  
**Last updated:** 2026-12-12 · Revision 2 (SvelteKit frontend)  
**Target:** Solo developer, local-first development, India-first food product intelligence  
**Use:** Keep this file in the root of the repository as `BUILD_PLAN.md`. Read it before asking an AI coding agent to implement anything. Check off a task only after its acceptance test passes and you understand the change.

## 1. What we are building

LabelDiff is a consumer product intelligence platform. It lets people search, scan, compare and understand packaged products using traceable label information. PurchaseSpec adds persistent buying requirements: the user sets criteria once, the system reevaluates them when new product evidence or price observations arrive, and it reports meaningful changes.

Example: “Find crunchy peanut butter with at least 25 g declared protein per 100 g, no listed added sugar or palm oil, and a price at or below ₹500/kg.” The system transforms the sentence into structured requirements, asks the user to confirm them, checks those rules deterministically, and explains matches, mismatches and unknowns. It never makes a purchase or claims that a product is safe for a medical condition.

**Product boundaries:**

- LabelDiff is the product identity, evidence, versioning and comparison engine.
- PurchaseSpec is a module within LabelDiff, not a separate application or generic autonomous agent platform.
- AI assists extraction, normalization suggestions and natural-language input; it does not decide what is factual, merge products without review, or override deterministic matching rules.
- Product attributes describe declared label contents, not independently measured nutrition or ingredient purity.
- Prices are location-, retailer-, item- and time-specific observations, not permanent properties of a product.
- Public release requires data licensing, privacy, security and quality gates. A local prototype does not imply permission to distribute a combined database.

### 1.1 Initial scope

Start with **peanut butter and protein bars**, in India. Breakfast cereals and packaged snacks are expansion categories, not day-one requirements. First target: 25 verified products in each initial category; aim for 200–500 sufficiently complete catalog records only if source quality supports that number. Imported records and physically verified records must be visibly distinguishable.

The first useful slice is intentionally small: import a fixture → resolve barcode → accept label version → search product → evaluate three rules → display evidence. Live retailer prices, automated monitoring and AI extraction come after that slice. The consumer can use a typed filter even before the natural-language interface exists.

### 1.2 Non-goals for MVP

No marketplace, checkout, automatic purchases, health scores, medical/allergy safety guarantees, unauthorized retailer scraping, full catalog for all India, mobile native apps, vector database, Kubernetes, Kafka, microservices per domain, payment integration or enterprise SDK. No claim of real-time availability unless an authorized feed provides it. Do not store private receipts publicly or expose internal source payloads wholesale.

## 2. How to use this file with AI coding agents

This plan is the source of truth for **scope and sequence**, not proof that code exists. All task boxes below begin unchecked. Dependencies refer to task IDs. Implement at most one task per agent request (a closely related subtask can be split further by the human). Before starting, inspect actual repo state and the latest progress log. Never scaffold all later modules just because they appear here.

### 2.1 Rules for the agent

1. Read this file, `AGENTS.md`, `docs/architecture.md`, relevant ADRs and the relevant module README. State the task ID, prerequisites, expected changes, planned tests and open questions before editing.
2. Respect ownership boundaries. Rust owns canonical identity, persistence, product versions, matching and publishing. Python produces proposals. TypeScript consumes contracts. No duplicate implementation of domain rules in a second language.
3. Make the smallest coherent change. Do not add dependencies, new services, broad refactors, or change API/schema contracts without explaining the reason and obtaining approval when scope changes. Do not replace working modules to make a task easier.
4. Write tests for the task, including a negative case. Run the exact commands applicable to the task and report actual exit status. Never report a test as passing when it was not run. If prerequisites are unavailable, mark blocked; do not substitute fabricated results.
5. Never use real credentials, secret-bearing logs, private user records or copyrighted source material as fixtures. No destructive DB commands, external uploads, live retailer scraping, or production changes without explicit approval. Ask before applying migrations to any non-disposable DB.
6. Show changed files and explain the request/data flow, important functions, failure modes and tradeoffs in plain language. Identify any code generated but not reviewed.
7. Append a progress entry, propose the commit message, and leave the checkbox unchecked until the human completes review. Never skip ahead to the next milestone automatically.

### 2.2 Task prompt template

Copy this into your coding agent, replacing the task ID:

```text
Read BUILD_PLAN.md and AGENTS.md. Implement only task T1.02.
Check prerequisites and existing code first. Explain the plan and affected files.
Follow module boundaries, shared contracts and documented invariants.
Write focused tests and run them. Do not implement later tasks or add unnecessary packages.
At the end provide:
- changes and why they were necessary
- data flow and 2–3 important concepts I should understand
- actual test commands, results and any untested cases
- a minimal manual reproduction or verification command
- open issues, migration/contract changes and suggested commit
- a proposed PROGRESS.md entry
Stop for my review; do not mark the task complete yourself.
```

### 2.3 Tracking and definition of done

Use Git, this checklist, and a separate `PROGRESS.md`. Suggested branches: `task/T1.02-gtin`, commit `feat(identity): validate GTINs [T1.02]`. Avoid mixing unrelated tasks in a single commit. One branch/PR per task is preferred, even when working alone. A PR is optional; review the diff either way.

A task is **done** only if its acceptance checks pass, relevant formatting/lint/type/test checks pass, the human can explain the behavior, migrations are safe on a disposable database, docs are updated, and a commit exists. A milestone is done only when its end-to-end gate passes. Checkboxes mean verified completion, not code generation. If blocked, keep unchecked and write `BLOCKED` in `PROGRESS.md` with the reason. Estimates are planning assumptions, not deadlines.

```markdown
## YYYY-MM-DD — T1.02 — GTIN validation
- Status: TODO | IN_PROGRESS | BLOCKED | REVIEW | DONE
- Commit: <hash or pending>
- Changed files:
- What I learned:
- Test commands and actual results:
- Manual verification / evidence:
- Known limitations / unresolved decisions:
- Next eligible task:
```

Use `git status --short`, `git diff --stat`, `git diff`, and `git log --oneline` before moving on. Maintain ADRs (architecture decision records) for changes to framework, schema, identity, licensing, matching semantics or inter-service communication. Each ADR records context, decision, alternatives and consequences. Keep task checkboxes in this file; keep evidence and learning notes in `PROGRESS.md` rather than duplicating the entire checklist there.

## 3. Architecture and ownership

### 3.1 Language split

| Area | Language / tools | Responsibility | Not responsible for |
|---|---|---|---|
| Core domain | Rust, Serde, thiserror, rust_decimal, UUID, chrono/time (choose one date crate) | GTIN, units, evidence policies, label versions, diffs, PurchaseSpec evaluation | HTTP, OCR, UI |
| HTTP backend | Rust, **Axum**, Tokio, Tower/Tower HTTP, tracing, utoipa | Request handlers, orchestration, validation, API docs, auth boundary | Rendering pages, parsing external spreadsheets |
| Persistence | Rust, SQLx, PostgreSQL, SQL migrations | Transactions, repositories, constraints, query/search | Independent Python writes to product tables |
| Ingestion | Python, uv, DuckDB, PyArrow (where needed), Pydantic, httpx, pytest | Bulk data extraction, source profiling, mapping to a canonical proposal envelope | Canonical decisions, version acceptance |
| OCR | Python, FastAPI optional later, Pillow/OpenCV, PaddleOCR or vision provider after benchmark | Image preprocessing, extraction candidates with evidence coordinates | Publishing facts |
| Consumer/admin UI | TypeScript, Svelte 5, SvelteKit, Vite, scoped CSS, pnpm | Search, product details, compare, review, spec UI, notifications | Reimplementing GTIN or match engine |
| Jobs | Rust executable, Tokio, SQLx, PostgreSQL job table/outbox | Retryable match recomputation, delivery, ingestion control | Arbitrary AI tool execution |
| Contracts | OpenAPI JSON + JSON Schema, generated TS client | Cross-language transport definitions | Shared language-specific implementation |
| Dev/CI | Nix flake, Docker Compose, GitHub Actions, Makefile | Reproducible setup, checks and fixtures | Complex orchestration |

**Why Axum?** It exposes Rust async HTTP concepts (Router, extractors, State, IntoResponse, middleware) without a large opinionated application framework. You already know Rust; this is a chance to learn Tokio service boundaries, SQLx transactions and reliable background execution. Actix Web is a credible alternative, but select one framework now; don't combine them. Axum is the chosen framework for this plan. Use SQLx with explicit SQL instead of adding an ORM so you understand joins, indexes, constraints and transaction isolation. See [Axum docs](https://docs.rs/axum/latest/axum/) and [SQLx docs](https://docs.rs/sqlx/latest/sqlx/).

Do not pin guessed package versions in this plan. T0.02 records the actual compatible Rust toolchain and Axum/SQLx versions, Node LTS and pnpm, Python and uv, PostgreSQL major, then commits `Cargo.lock`, `pnpm-lock.yaml`, `uv.lock`, `flake.lock` and container image tags/digests as appropriate. Read docs matching the pinned versions, not random AI-generated examples. No new runtime simply for variety.

**Why SvelteKit?** Use Svelte's compiler-based component model and SvelteKit's file-based routing, server rendering, and Vite development tooling. It is a practical middle ground between a plain Vite SPA (simpler hosting, but additional work for indexable product pages) and a larger application stack. SvelteKit is the selected frontend framework for both consumer and admin pages. Use Svelte 5 runes (`$state`, `$derived`, `$props`) for local component state, TypeScript strict checks, scoped CSS and a small global design-token stylesheet. Do not add a component library, utility CSS framework, global state manager or animation framework initially. Measure actual frontend performance rather than assuming a framework alone guarantees speed. Pin a mutually compatible stable Svelte/SvelteKit/Vite/Node/adapter combination at T0.06; use the documentation for that major version (configuration and private environment APIs differ across SvelteKit majors).

### 3.2 Runtime topology

```mermaid
flowchart TD
    OFF[OFF bulk dataset / approved sources] --> PY[Python importer CLI]
    PHOTO[User label photos] --> API[Axum API]
    PY -->|Versioned proposal JSONL via import API| API
    API --> DB[(PostgreSQL)]
    API --> OBJ[(Private evidence storage)]
    UI[SvelteKit consumer + admin SSR] -->|Typed HTTP client| API
    API -->|Persist OCR job| DB
    WORK[Rust worker] -->|Claim leased jobs| DB
    WORK -->|OCR request, scoped asset access| OCR[Python OCR process / service]
    OCR -->|Candidate claims only| WORK
    WORK -->|Validated results / outbox| DB
    WORK -->|Notification adapter| NOTIF[In-app / email later]
```

Implement in order: first Rust API + PostgreSQL + Python CLI, then UI, then optional OCR and worker. OCR can initially be invoked manually via Python CLI and submitted using the same proposal contract; add a private HTTP service only when background integration is necessary. No public Python endpoint. For local dev use a filesystem evidence directory behind a storage interface; use S3-compatible private object storage for beta. No Python/TS write credentials to canonical tables. Both Rust binaries share the same application/storage crates; the API owns writes on external requests, the worker owns internal jobs via the same domain functions.

### 3.3 Repository layout (create incrementally)

```text
labeldiff/
├── BUILD_PLAN.md                # this file
├── AGENTS.md                    # agent rules, link to task plan
├── PROGRESS.md                  # task diary + test evidence
├── README.md
├── docs/
│   ├── architecture.md
│   ├── adr/
│   ├── data-dictionary.md
│   ├── source-register.md
│   ├── runbooks/
│   └── quality-reports/
├── rust/
│   ├── Cargo.toml               # workspace
│   ├── crates/
│   │   ├── domain/              # pure types + logic; no SQLx/Axum
│   │   ├── application/         # use cases and boundaries
│   │   ├── storage/             # SQLx repositories and migrations
│   │   └── contracts/           # wire DTOs, OpenAPI / schema generation
│   ├── apps/
│   │   ├── api/                 # Axum binary
│   │   └── worker/              # background binary (later)
│   └── migrations/              # single migration source; storage uses this
├── python/
│   ├── pyproject.toml
│   ├── uv.lock
│   ├── src/labeldiff_ingest/    # importer + source adapters
│   ├── src/labeldiff_ocr/       # optional OCR modules (later)
│   └── tests/
├── web/
│   ├── package.json
│   ├── pnpm-lock.yaml
│   ├── vite.config.ts           # SvelteKit plugin; config per pinned major
│   ├── tsconfig.json
│   ├── src/
│   │   ├── app.html
│   │   ├── routes/              # +page.svelte, +page.server.ts, +layout.svelte
│   │   │   ├── (public)/        # search, catalog, comparison, history
│   │   │   ├── (account)/       # watchlists, specs, contributions
│   │   │   └── admin/           # reviewer UI; protected by Rust authorization
│   │   ├── lib/
│   │   │   ├── api/             # generated client and transport types
│   │   │   ├── server/          # private API transport and session forwarding
│   │   │   ├── components/      # shared .svelte UI components
│   │   │   └── features/        # catalog, compare, scan, review, specs
│   │   └── app.css              # CSS tokens, reset and global layout
│   ├── static/                  # public static assets only
│   └── tests/                   # component and browser tests
├── contracts/
│   ├── openapi.json             # generated from Rust DTOs
│   ├── ingestion-proposal.v1.schema.json
│   ├── ocr-result.v1.schema.json
│   └── purchase-spec.v1.schema.json
├── fixtures/                    # synthetic/redistributable inputs only
│   ├── source/
│   ├── canonical/
│   ├── expected/
│   └── images/
├── data/                        # local downloads, excluded from Git
├── infra/
│   └── compose.yaml
├── .github/workflows/
├── .env.example
├── .gitignore
├── Makefile
└── flake.nix
```

Dependency direction: `domain <- application <- api/worker`; storage implements application ports and depends on domain/application. Transport DTOs are translated at the edge, not passed into pure domain functions. Keep DTOs small and versioned. Do not add repository abstractions for every single table; only use boundaries needed for meaningful tests and ownership.

### 3.4 Local development contract

Suggested ports: web 3000, Rust API 8080, Postgres 5432 (bind localhost only if exposed), optional private OCR 8001. Never expose local admin/import endpoints to the internet. The initial API binds to `127.0.0.1` on the host; if containerized, bind internally and publish only to loopback. Use a same-origin `/v1/*` reverse proxy for browser API calls (Vite dev proxy locally; reverse proxy in staging/production). SvelteKit server loads call the configured internal Axum origin over HTTP. Do not create a second business API in SvelteKit. Disable dev bypass outside local mode. `make` targets below are **planned**; T0 creates basic targets, later tasks implement others. Do not run them before they exist.

```sh
nix develop                 # preferred, or documented non-Nix setup
make infra-up               # local PostgreSQL
make migrate                # disposable development DB only
make api                    # local Rust API
make web                    # SvelteKit/Vite dev server on port 3000
make test                   # all implemented fast checks
make check                  # fmt/lint/types/schema checks
make seed-fixtures           # deterministic, disposable fixture DB
make worker                 # after jobs are implemented
```

Environment variables to document: `DATABASE_URL`, `APP_ENV`, `API_BIND_ADDR`, `WEB_ORIGIN`, server-side `INTERNAL_IMPORT_TOKEN`, `EVIDENCE_DIR` or `S3_*`, optional `OCR_ENDPOINT`, optional provider secret, `NOTIFICATION_MODE=log` for dev. `.env.example` contains placeholders only. Keep `API_INTERNAL_ORIGIN` and machine credentials server-only using the pinned SvelteKit major’s private environment API. Never expose private values via public environment variables, client bundles or serialized page data; the web process does not need `INTERNAL_IMPORT_TOKEN`. Separate public API, admin session and machine credentials. Avoid real outbound emails in tests.

### 3.5 Frontend conventions and boundary

- **One SvelteKit app:** public catalog and protected account/admin routes share components, not permissions. Axum validates every protected request; route layouts may improve navigation but are not authorization barriers.
- **Rendering:** use SSR for public category and product detail pages. Return meaningful HTML, page title, canonical URL and description based on published data. Do not disable SSR globally or prerender dynamic catalog records as the default. Keep camera scanning and other browser-only APIs behind client-side lifecycle/feature checks. Private account/admin pages must not be indexed or shared-cached.
- **Fetching:** use generated OpenAPI types and a thin `openapi-fetch` client. Server `load` functions use a request-scoped client with the internal API origin; browser calls use the relative same-origin `/v1` routes. Forward only the intended session cookie to the trusted Axum origin when SSR needs authentication; never forward arbitrary credentials or headers to external origins. Do not use module-global mutable user state on the server.
- **Mutations:** browser forms or thin SvelteKit form actions call Axum, display validation errors, and refresh affected data. Axum remains responsible for sessions, authorization, CSRF protection, persistence, matching, publication and validation. Use secure HttpOnly session cookies, appropriate SameSite settings, and explicit cross-site request protections. No direct PostgreSQL access or provider API keys in the web app.
- **State:** use URL search parameters for filters, pagination and shareable comparisons; Svelte local state for presentation; server responses for domain truth. Do not copy matching logic or nutrition calculations into TS. Use accessible native controls first and extract reusable `.svelte` components only after duplication appears.
- **Performance:** lazy-load barcode scanning and other heavy browser-only libraries on demand; use responsive image sizes, bounded API pages and explicit cache policies. Record production build output, JS transferred and measured page load on a representative mobile profile before introducing optimizations. Never cache private responses publicly.
- **Development:** initialize `web/` with the official `sv create` CLI (e.g. `pnpm dlx sv create web` from the root if supported by the pinned CLI), minimal TypeScript template and only necessary test/lint tooling. Configure Vite port 3000 and an explicit Node deployment adapter (`@sveltejs/adapter-node`). Follow the version-specific configuration layout emitted by the CLI instead of copying older examples. Commit the lockfile. Use `pnpm dev`, `pnpm typecheck` (backed by `svelte-check` and required framework preparation), `pnpm test`, `pnpm lint`, and `pnpm build`; define scripts explicitly. Run the built Node server using the adapter's documented entrypoint and smoke-test it separately from Vite dev/preview.

#### Proposed page map (implement only in the corresponding tasks)

| Route | Purpose | Rendering / owner |
|---|---|---|
| `/` | Discover categories and search | SSR, public |
| `/search?q=...` | Search, filters, pagination | SSR + interactive filters |
| `/category/[slug]` | Category browsing | SSR, public |
| `/products/[id]` | Product, label evidence and history | SSR, public; stable canonical item ID |
| `/compare?items=...` | Version-aware comparison | SSR or interactive page; Rust comparison API |
| `/scan` | Camera barcode and manual entry | Browser feature detection; SSR-safe shell |
| `/specs`, `/specs/[id]` | Persistent PurchaseSpec editor and results | Authenticated, no shared caching |
| `/watchlist`, `/notifications` | Saved items and event history | Authenticated |
| `/contributions` | Private submissions and corrections | Authenticated |
| `/admin/review`, `/admin/conflicts` | Review evidence and resolve identity | Reviewer authorization, no public indexing |

This is an application layout, not an instruction to scaffold every page in T0.06. Use the existing milestone tasks to implement and test individual routes.

## 4. Product data model and invariants

### 4.1 Identity hierarchy

```text
Brand → Product family → Variant → Trade item (market/pack size/GTIN)
                                       ├── identifiers
                                       ├── accepted label versions
                                       │     └── observations / field claims / evidence
                                       └── retailer mappings → price observations
```

Example: Brand X → Natural peanut butter → Crunchy → 350 g India pack. A 1 kg pack is a different trade item even if the recipe is identical. A barcode is an identifier, not the primary key. Use UUIDs for internal identities. GTIN values remain strings. Validate supported lengths 8/12/13/14 and check digits; normalize valid GTIN to 14-digit representation by padding with zeros, preserving original value. UPC-E expansion only with known symbology; non-GTIN local codes have a different namespace. Barcode prefix 890 alone is not proof of Indian manufacture or market.

### 4.2 Tables by milestone (not all at once)

| Group | Tables / entities | Constraints and notes |
|---|---|---|
| Source | `sources`, `import_runs`, `source_records`, `ingestion_errors` | Source key/revision/hash, immutable original record pointer, retrieval timestamp, license/provenance |
| Identity | `brands`, `brand_aliases`, `categories`, `families`, `variants`, `trade_items`, `identifiers`, `identity_conflicts`, `item_relationships`, `item_redirects` | One active identifier mapping per namespace/scope/value; never silently reassign; reversible merge decisions |
| Evidence | `observations`, `evidence_assets`, `field_claims`, `review_tasks`, `review_events` | Source type, observed/ingested time, date precision, verification state, evidence location, rights and reviewer |
| Version | `label_versions`, `version_claim_links`, `version_relationships`, `change_events` | Immutable accepted snapshot, canonical schema version, fingerprint, explicit supersession/correction |
| Search | `product_search` view/read model, taxonomy aliases | Only publishable versions; expose confidence/source and uncertainty |
| Price | `retailers`, `retailer_listings`, `listing_mappings`, `price_observations` | Location scope, currency, amount, conditions, timestamp, source, GTIN mapping confidence |
| Users | `users`, `sessions` (if provider requires), `watchlists`, `watchlist_items`, `contributions` | Owner scope, consent, access, retention |
| Spec | `purchase_specs`, `purchase_spec_versions`, `match_results`, `match_rule_results` | Immutable spec revision, input references, ruleset version, unique evaluation key |
| Jobs | `outbox_events`, `jobs`, `notification_events`, `delivery_attempts` | Idempotency keys, leases, retries, unique notification keys |

Add SQL CHECKs, foreign keys, indexes and uniqueness constraints with each module. Use `timestamptz` for instants and explicit date precision for observations; don't invent an exact time for a date-only label. Avoid unbounded JSONB as the only model. Use typed indexed columns for frequently queried attributes, versioned JSONB for the normalized snapshot and original source payload where lawful. Store raw source rows separately from accepted catalog facts.

### 4.3 Golden rules

- Same GTIN + compatible identity → attach observation; same GTIN + contradictory brand/pack/product → conflict queue, not overwrite. Same name + different barcode → candidate relationship, never automatic merge. A new GTIN for a changed pack may be a successor, not proof of shrinkflation. Different pack sizes can coexist.
- Separate `observed_at`, `source_modified_at`, `manufactured_at`, `ingested_at` and review timestamps. OFF edits are not evidence of physical product changes. Unknown historical dates remain unknown.
- Canonical fingerprint hashes stable serialized label fields plus normalization schema version; preserve ingredient order, sort object keys, normalize units/decimal representation; exclude incidental OCR whitespace, price, retrieval time and record IDs. Use distinct composition/pack/artwork fingerprints if needed. Missing vs zero stays distinct.
- A partial observation can add evidence but cannot erase an existing known field or automatically create a full version. Compare overlapping fields, queue material conflicts; corrections to prior extraction are correction events, not real product changes. Multiple accepted versions may coexist; no guaranteed current version at a shop.
- A physical label proves what was printed, not what was in the jar. A published “verified” label means reviewed evidence, not laboratory verification. Source assertions, user claims and verified label observations are visibly distinct.
- Use integer paise for INR, decimal/rational for exact nutrient/weight conversion, explicit rounding at display only. Reject zero/negative denominator and inconsistent units. 100 ml is not 100 g; don't infer density. Pack amount is net quantity, not serving size or gross package weight. Keep nutrition basis explicit (as sold/prepared, per 100 g/ml, per serving).
- Allergen safety is excluded as a guaranteed match. “Not listed in a reviewed ingredient panel” is not “allergen free.” Handle trace warnings separately and never infer safety from missing data. Do not claim ingredient absence from incomplete/ambiguous OCR.

### 4.4 Evidence, corrections and data rights

Source register entries must include source URL, retrieval method, version/revision, license, image license, attribution text, allowed storage/redistribution, retention and legal-review status. OFF database ODbL obligations and image permissions are separate; combining datasets or separating tables does not automatically avoid share-alike obligations. Review [OFF licensing guide](https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/tutorials/license-be-on-the-legal-side/) and obtain appropriate advice before commercial reuse. Don't claim original observations exempt a derived database. Do not use proprietary retailer feeds until terms and rights are agreed. Use only synthetic and appropriately licensed fixtures in Git.

## 5. Shared API contracts

Use JSON over HTTP. Axum generates an OpenAPI document from actual DTOs (utoipa); export it via a deterministic command, generate TS types/client with `openapi-typescript` + `openapi-fetch` or an equivalent chosen at T1.08. Python uses a versioned JSON Schema/Pydantic model for proposals; schema compatibility tested with the same fixtures. Commit generated contracts; do not hand-edit them; break CI on stale generation. Changes require an explicit ADR if incompatible. `v1` endpoints are stable after beta; dev contracts can evolve with coordinated regeneration.

### 5.1 Initial API surface (implement only with relevant task)

| Endpoint | Purpose | Access |
|---|---|---|
| `GET /healthz` / `GET /readyz` | Process / database readiness | Minimal public response |
| `GET /v1/products?query=&category=&cursor=&limit=` | Published search | Public after beta gate |
| `GET /v1/products/{id}` | Public detail and version ambiguity | Public |
| `GET /v1/products/by-gtin/{gtin}` | Match, not found or conflict | Public |
| `GET /v1/products/{id}/versions` | Accepted history + evidence status | Public |
| `GET /v1/products/{id}/versions/{version_id}` | Label snapshot and provenance | Public |
| `POST /v1/compare` | Compare exact selected versions/items | Public, bounded |
| `POST /internal/v1/import-runs` | Register a source/import | Machine token, private |
| `POST /internal/v1/import-runs/{id}/batches` | Ingest bounded JSON proposal batches | Machine token, private |
| `POST /internal/v1/import-runs/{id}/finish` | Record final counts/status | Machine token, private |
| `GET /admin/v1/review-tasks` | Pending evidence/identity/version decisions | Reviewer |
| `POST /admin/v1/review-tasks/{id}/decision` | Accept/reject/resolve with reason | Reviewer |
| `POST /v1/contributions` | Create observation + authorized uploads | Owner |
| `POST /v1/specs/preview` | Evaluate typed spec against catalog | Public bounded or owner |
| `POST /v1/specs/interpret` | Turn natural language into draft only | Owner, quota |
| `GET/POST /v1/specs`, `PATCH /v1/specs/{id}` | Save / revise specs | Owner |
| `GET /v1/specs/{id}/matches` | Explain result history | Owner |
| `GET /v1/notifications` | In-app alerts | Owner |

Errors use stable `code`, `message`, `request_id` and optional field details, with correct HTTP status. Do not leak SQL errors, secret headers or private evidence. Barcode conflict may be a 409 with safe alternatives, not a silent match. Lists are bounded and paginated with a stable tie-breaker; invalid input gives 400/422 as documented. Explicit `null`/unknown vs omitted fields are defined in schemas. No direct database access from SvelteKit or Python source adapters.

### 5.2 Ingestion proposal contract (illustrative, finalize in T1.08)

One JSON object per line in a local JSONL file; the CLI sends bounded batches over authenticated HTTP, so re-running a file is safe. Use a source revision or canonical raw-record hash, not an ingestion timestamp, for dedupe. Server verifies canonical fields and owns identity decisions.

```json
{
  "schema_version": 1,
  "source": "open_food_facts",
  "source_key": "example-record-id",
  "source_revision": "example-revision",
  "retrieved_at": "2026-12-12T05:00:00Z",
  "market_tags": ["en:india"],
  "identifiers": [{"namespace": "gtin", "value": "8901234567890"}],
  "name_raw": "Example Crunchy Peanut Butter",
  "brand_raw": "Example Brand",
  "quantity_raw": "350 g",
  "ingredients_raw": "Roasted peanuts",
  "nutrients": [{"code": "protein", "value": "28", "unit": "g", "basis": "per_100g"}],
  "raw_record_ref": "local-source-artifact-id",
  "evidence_refs": []
}
```

Example identifiers/payloads are fictional; generate valid check digits for test fixtures, never rely on real products. A proposal is not accepted evidence. For real ingestion include rights metadata at source/run level, original fields and source dates; avoid retaining unnecessary contributor PII. Use retryable batch IDs; report accepted, duplicate, rejected and quarantined counts, then reconcile with run totals.

### 5.3 PurchaseSpec contract (implement after core)

```json
{
  "schema_version": 1,
  "name": "My crunchy peanut butter",
  "category": "peanut_butter",
  "requirements": [
    {"id": "r1", "field": "variant.texture", "op": "eq", "value": "crunchy"},
    {"id": "r2", "field": "nutrition.protein_per_100g_g", "op": "gte", "value": "25"},
    {"id": "r3", "field": "ingredients.listed_added_sugar", "op": "eq", "value": false},
    {"id": "r4", "field": "ingredients.listed_palm_oil", "op": "eq", "value": false},
    {"id": "r5", "field": "price.per_kg_paise", "op": "lte", "value": 50000}
  ],
  "price_context": {"currency": "INR", "market": "IN", "location_scope": "user_selected_city", "max_age_days": 7},
  "monitoring": {"new_matches": true, "lost_matches": true, "price_changes": true}
}
```

Only whitelisted fields/operators/types allowed; numeric precision and range validation; missing fields never imply false. Requirements are AND in MVP, no free-form code or LLM-generated SQL. Rule result = `MATCH`, `MISMATCH` or `UNKNOWN`, with machine-readable reason and evidence IDs. Aggregate: any confirmed mismatch → mismatch; otherwise any unknown → unknown; all match → match. Report why each rule failed, unknown or matched. Require sufficient reviewed evidence and appropriate source policy for negative ingredient claims; a complete ingredient list with ambiguous terms remains unknown. Normalize known synonyms via versioned curated taxonomy, not guesses (e.g. unspecified vegetable oil may be ambiguous). No automatic allergy-safety inference.

Use actual recent price observations, not printed MRP as sale price; allow MRP comparison separately. Evaluate `price_paise * 1000 <= budget_paise_per_kg * net_quantity_g` for weight-based budget using exact decimal/integer arithmetic. 350 g at ₹175 is exactly ₹500/kg. If multiple offers match, report the specific one and its age/location. Stale or missing price and unknown net quantity → unknown. An offer may map to the trade item but not the exact physical label version; mark this explicitly, and if plausible versions conflict on hard requirements, do not present a confident item-level match. A user-selected version can be evaluated as a label snapshot without guaranteeing what a retailer will deliver.

## 6. Implementation tracker — one task at a time

**Reading order:** complete M0 → M1 → M2 → M3 → M4 → M5 → M6. The dependencies below are minimum prerequisites, not permission to skip milestone gates. `R` = Rust, `P` = Python, `W` = TypeScript/web, `I` = infrastructure, `D` = data/operations. Tasks are intentionally small; if a task grows beyond one coherent review, create sub-IDs (e.g. T1.08a) in PROGRESS.md. All tasks are unchecked because this is a plan, not an implemented repository.

| Milestone | Outcome | Main area |
|---|---|---|
| M0 | Reproducible development and first Axum endpoint | Infra + Rust |
| M1 | Fixture-to-API product intelligence core | Rust + PostgreSQL |
| M2 | Real Indian food catalog and human review | Python + Rust + admin UI |
| M3 | Useful public-facing search, comparison and evidence | SvelteKit + Rust |
| M4 | PurchaseSpec matching and price observations | Rust + UI |
| M5 | Recurring monitoring and optional AI | Rust worker + Python/AI + UI |
| M6 | Private beta, security, quality and commercial validation | All |

### M0 — Project foundation

- [ ] **T0.01 — Initialize the repository (I).** Create root README, BUILD_PLAN.md, AGENTS.md, PROGRESS.md, `.gitignore`, `.env.example` and `docs/adr/0001-scope.md`. Document responsibilities, initial categories and non-goals. **Accept:** a fresh clone contains no secrets/downloads and documents the next task. **Learn:** Git commits, module ownership and ADRs.
- [ ] **T0.02 — Pin development tools (I; T0.01).** Create `flake.nix` dev shell with Rust/Cargo, Python/uv, Node/pnpm, PostgreSQL client and required native build tools. Provide non-Nix setup; pin compatible toolchain versions and locks as components are created. **Accept:** print all tool versions from a clean shell and record them; no reliance on undeclared globally installed packages. **Learn:** toolchain reproducibility vs dependency locking.
- [ ] **T0.03 — Run local PostgreSQL (I; T0.02).** Add Compose DB with local-only binding, healthcheck and a named volume; create development/test DB separation. Add `make infra-up`, `infra-down`; never delete persistent volumes by default. **Accept:** `pg_isready` succeeds; documented connection works, restart preserves a test row. **Learn:** containers, persistence and connection URLs.
- [ ] **T0.04 — Rust workspace and Axum hello API (R; T0.02).** Create minimal `domain` crate and API binary, Tokio main, Router and `GET /healthz`; add tracing and configuration. **Accept:** cargo tests, HTTP 200 JSON on loopback, unknown route 404. **Learn:** Tokio runtime, async handlers, Router, extractors and IntoResponse.
- [ ] **T0.05 — Connect SQLx and readiness (R; T0.03,T0.04).** Add pool initialization, migration invocation for dev/test, `/readyz` and graceful shutdown; never leak DB credentials in errors. **Accept:** readiness returns 200 with DB, 503 when unavailable; test DB migration from empty schema. **Learn:** pool vs connection, async IO and migration lifecycle.
- [ ] **T0.06 — Python and web skeletons (P/W; T0.02,T0.04).** Initialize uv package with one fixture test; minimal SvelteKit TypeScript app using `sv create`, Vite port 3000, scoped CSS and Node adapter, with one `+page.server.ts` load calling the Axum health API and one `+page.svelte` displaying the result. Document compatible pinned versions. No UI features yet. **Accept:** `uv run pytest`, pnpm lint/typecheck/test/build, local page showing API status, and HTML containing server-rendered status; disconnected API gives a clear error. **Learn:** Svelte components, props, SSR vs hydration, private environment config, HTTP boundary and Python environments.
- [ ] **T0.07 — Quality checks and CI (I; T0.05,T0.06).** Add Makefile commands and CI for Rust formatting/clippy/test, Python ruff/pytest and TS lint/typecheck/test/build. Integration DB is disposable. **Accept:** intentional failing test fails CI; restore test and obtain green checks; record actual commands. **Learn:** exit codes, repeatable tests, why CI is not proof of correctness alone.

**M0 exit gate:** from clean clone, start DB + API + web; get health/readiness and green checks. Explain how an HTTP request reaches an Axum handler and where DB connections are acquired. Do not proceed if basic setup is not reproducible.

### M1 — Product identity, evidence and version engine (Rust-first)

- [ ] **T1.01 — Define domain primitives (R; M0).** Newtypes for IDs, market, quantity, currency, nutrient basis, verification status and source timestamps. Define decimal representation and stable errors. **Accept:** malformed and negative quantities rejected; unknown != zero; 100 ml cannot convert to grams without evidence. **Learn:** Rust enums, newtypes, Result, serde.
- [ ] **T1.02 — GTIN validator (R; T1.01).** Implement check digit, supported lengths, canonical 14-digit key and original string retention. Reject unsupported inputs. **Accept:** fixture matrix of valid 8/12/13/14 codes, leading zeros, invalid digit/length/checksum and equivalent padded representations. **Learn:** pure functions, table-driven tests.
- [ ] **T1.03 — Normalization primitives (R; T1.01).** Normalize names conservatively; parse quantities like `350 g`, `0.35 kg`, `2 × 175 g` without guessing ambiguous packaging. Convert compatible units exactly. **Accept:** tests of valid conversions, multipacks, missing and invalid units. **Learn:** decimal math, raw vs canonical data.
- [ ] **T1.04 — Identity migrations (R; T1.02,T1.03).** Create source, brand, family, variant, trade-item, identifiers and conflict tables; enforce active identifier uniqueness and foreign keys. **Accept:** migrate empty DB; duplicate active identifier fails; invalid parent fails; transaction rollback works. **Learn:** unique constraints, FK, partial indexes.
- [ ] **T1.05 — Identity resolver (R; T1.04).** Match exact canonical GTIN only with compatible identity; queue contradictions; no fuzzy auto-merge. Use transaction-safe insert/upsert and concurrency controls. **Accept:** identical imports share one item, same barcode/different brand becomes conflict, similar name/different barcode stays separate; concurrent import does not duplicate mapping. **Learn:** transaction isolation, races, conflict resolution.
- [ ] **T1.06 — Observations and field claims (R; T1.05).** Add immutable observation and evidence metadata tables, raw references, dates and source statuses. **Accept:** two sightings retain independent provenance; a repeated source revision is deduplicated; missing time remains unknown. **Learn:** provenance and append-only modeling.
- [ ] **T1.07 — Label snapshots and fingerprints (R; T1.06).** Canonicalize declared fields, preserve ingredient ordering, hash stable serialization and implement material diff. Add version and claim links. **Accept:** whitespace/retrieval time does not create new version; composition/quantity change does; missing claim cannot erase a value; price-only change does not alter label fingerprint. **Learn:** content hashing, canonicalization, semantic vs textual diff.
- [ ] **T1.08 — Wire contracts and batch import (R/P; T1.07).** Define versioned proposal schema, OpenAPI generation, import-run endpoints and typed errors; enforce local machine credential, request/batch limits and transactional idempotency. Create shared golden fixtures. **Accept:** repeat import yields unchanged domain counts; malformed rows accounted for; stale schemas fail generation check; Python parses the same valid/invalid fixtures. **Learn:** DTO mapping, HTTP validation and API evolution.
- [ ] **T1.09 — Review and acceptance service (R; T1.08).** Create review queue and decisions with reasons; only authorized reviewers can accept/reject/correct; no public publication from a raw import. Add reversible identity correction records. **Accept:** pending observations absent from public queries, rejected evidence cannot publish, correction retains old snapshot, conflict cannot silently overwrite. **Learn:** state transitions and transaction boundaries.
- [ ] **T1.10 — Published read API (R; T1.09).** Implement bounded product search/detail/by-GTIN/history endpoints with source summaries, safe ambiguity, stable pagination and indexes. **Accept:** synthetic 2-product dataset searchable, GTIN conflict safe, private/rejected claims absent; invalid cursor handled. **Learn:** read models, SQL joins and query plans.
- [ ] **T1.11 — Golden end-to-end fixture (R/P; T1.10).** Script deterministic import, explicit review, retrieve and compare old/new label snapshots. Seed multiple size variants and conflicting observations. **Accept:** fresh disposable DB reproduces expected JSON and counts; re-run safe; no production/source files involved. **Learn:** trace complete request through domain → storage → API.

**M1 exit gate:** demonstrate import → resolve GTIN → observe → review → accepted version → search/history. Be able to explain why a barcode is not a primary key and why an OCR correction is not a physical product change. No real-data scraping, OCR or agents required yet.

### M2 — Data acquisition and admin review

- [ ] **T2.01 — Source and rights register (D; M1).** Record OFF source URL, database/image licenses, attribution, retrieval policy and permitted publication; document uncertain rights as pending. **Accept:** source register exists; downloaded data excluded from Git; public release blocked if rights unresolved. **Learn:** source provenance vs redistribution rights.
- [ ] **T2.02 — OFF snapshot profiler (P; T2.01).** Download/select a documented Parquet snapshot, inspect actual schema with DuckDB, filter `countries_tags` for India and examine category taxonomy. Measure counts and completeness of names, GTIN, ingredients, nutrition, pack quantity, image refs. **Accept:** reproducible report with snapshot date/hash/query and missing-value counts; no guessed market totals. **Learn:** columnar data and source schema drift.
- [ ] **T2.03 — OFF adapter and dry run (P; T2.02,T1.08).** Map actual records to proposal JSONL, preserve source revision/raw references, validate Pydantic/schema and quarantine invalid units/codes. Start with 100 records, then expand to category slice. **Accept:** mapping golden tests, counts reconcile (input = output + rejected/quarantined), rerun deterministic; Python has no canonical DB credentials. **Learn:** streaming ETL, schema mapping and unit hygiene.
- [ ] **T2.04 — Import CLI and first real ingest (P/R; T2.03).** Send bounded batches, resume using import IDs/checkpoints, apply retries only for safe idempotent operations. **Accept:** interrupted import resumes, duplicate input does not duplicate accepted data, error report shows source records. **Learn:** retries and batch idempotency.
- [ ] **T2.05 — Admin session and review inbox (W/R; T1.09,T2.04).** Build reviewer login using a maintained auth/session approach; local reviewer setup; show pending claims and source provenance. No hidden dev bypass in hosted environments. **Accept:** unauthenticated/non-reviewer access rejected server-side; reviewer sees queue. **Learn:** authentication vs authorization, server-side enforcement.
- [ ] **T2.06 — Identity conflict UI (W/R; T2.05).** Side-by-side claims, candidate search, explicit keep-separate/link/resolve decisions with audit history. Never expose customer PII. **Accept:** conflicting GTIN stays unresolved until decision; decision has reviewer/reason; wrong merge can be corrected with redirect/history. **Learn:** entity resolution and auditability.
- [ ] **T2.07 — Label review UI (W/R; T2.05).** Show original ingredient/nutrition claims, normalized values, unit/basis and version diff; approve/reject/correct with field-level evidence. **Accept:** reviewer can approve complete fixture, flag partial claim, and correct a prior extraction without false change alert. **Learn:** human-in-loop publishing.
- [ ] **T2.08 — Physical capture protocol (D; T2.01,T2.07).** Collect front, GTIN, ingredients, nutrition, net quantity, MRP/batch/date panels where available; record date/location scope, consent and image rights. Begin with products already owned. **Accept:** manually capture 5 products end-to-end with legible panels and review notes. Do not photograph shoppers or expose receipt PII. **Learn:** evidence quality and sampling bias.
- [ ] **T2.09 — Private evidence storage (R/W; T2.08).** Implement bounded upload, checksum, safe decoding/type validation, metadata stripping, private paths, scoped read authorization and permitted public derivatives. **Accept:** oversized/invalid files rejected; duplicate hash linked safely; unauthorized reads fail; EXIF location removed; no raw secret-bearing object URL exposed. **Learn:** upload threat model and object storage.
- [ ] **T2.10 — OCR extraction experiment (P; T2.09).** Benchmark local OCR vs selected vision model on manually transcribed panels; use local crops and authorized images only, output field candidates with crop/coordinates, confidence and source image. **Accept:** report exact-field accuracy and errors per field/basis on labeled examples; compare cost/latency; ambiguous numbers flagged. **Learn:** OCR vs semantic extraction, benchmark limitations.
- [ ] **T2.11 — OCR review integration (P/R/W; T2.10).** Submit OCR candidate proposals, show evidence crops and raw text in reviewer UI. Initially invoke CLI manually; do not add service/queue unless needed. **Accept:** correct and incorrect OCR results both reach review; no direct publish; human edits recorded. **Learn:** separation of extraction and acceptance.
- [ ] **T2.12 — Curate launch catalog (D; T2.11).** Target 25 peanut butter + 25 protein bars with physical observations; curate imported records separately; track completeness and evidence status. **Accept:** quality report states actual reviewed counts, coverage, known unknowns and unresolved conflicts. Recheck a subset after 2–4 weeks. **Learn:** catalog operations and evidence cost.

**M2 exit gate:** one repeatable OFF import, one human-reviewed physical product, one real conflict/correction demonstration and a documented quality/rights report. The 50-product target is a goal, not permission to fabricate entries or rush review. If image or data rights remain unclear, keep affected data private.

### M3 — Consumer-facing LabelDiff

- [ ] **T3.01 — Design UI shell and contracts (W; M2).** Establish SvelteKit route layouts, scoped CSS/design tokens, accessible Svelte components, generated client and API error/loading states. **Accept:** no hardcoded catalog data in production paths; responsive layout; keyboard navigation; schema generation matches Rust; SSR uses request-scoped transport; browser bundle contains no private config. **Learn:** Svelte 5 props/state/derived values, route layouts, server loads, SSR/hydration and typed API calls.
- [ ] **T3.02 — Search and browse (W/R; T3.01,T1.10).** Build category pages, text search, pagination and evidence badges. Add FTS/trigram indices as justified by query tests. **Accept:** typo/alias tests on curated fixtures, empty states and deterministic pagination. **Learn:** search ranking, debounce, indexed queries.
- [ ] **T3.03 — Product details and evidence (W; T3.02).** Render identity, declared nutrition, ingredient list, net weight, observations, sources, uncertainty and observation date. **Accept:** unknown fields shown as unknown, not zero; imported vs reviewed distinct; accessible evidence links; public product content and metadata present in initial HTML without JavaScript. **Learn:** transparent data presentation and SSR metadata.
- [ ] **T3.04 — Comparison engine (R; T1.07,T1.10).** `POST /v1/compare` accepts bounded item/version selections; normalize like-for-like units, calculate protein per pack and cost per protein gram only when compatible data exists. **Accept:** tests for 350 g vs 1 kg, zero protein, incompatible basis and unknown price. **Learn:** exact arithmetic and semantic comparison.
- [ ] **T3.05 — Comparison UI (W; T3.03,T3.04).** Side-by-side attributes, clear units, source/date context, no invented health score. **Accept:** selected version IDs preserved in URL or state; missing data legible on mobile; tests match API results. **Learn:** state and derived UI.
- [ ] **T3.06 — History and neutral diffs (R/W; T3.03,T1.07).** Show material changes between accepted versions, first observed dates and corrections/coexistence. **Accept:** same-item snapshots differ, changed GTIN not automatically treated as successor, incomplete history explicitly disclosed. **Learn:** temporal modeling.
- [ ] **T3.07 — Barcode scan and manual fallback (W/R; T3.03).** Browser camera scan with ZXing or maintained equivalent; HTTPS/camera permission handling, manual entry and invalid/no-match state. **Accept:** known fixture barcode resolves, invalid code rejected, camera denial falls back to text. **Learn:** PWA capabilities and browser permissions.
- [ ] **T3.08 — Contribution and correction flow (W/R; T2.09,T3.07).** Add a minimal consumer account/session and owner-scoped contribution submission, consent, private evidence upload and correction request linked to review. Reuse the auth approach from T2.05; T4.07 extends this to specs and watchlists. **Accept:** non-owner cannot see private submission; submitter sees status; contribution not instantly published. **Learn:** ownership and asynchronous review.
- [ ] **T3.09 — Consumer usability test (D/W; T3.08).** Ask 5–10 users to find, compare and scan real products; log anonymized task success, missing data and friction. **Accept:** record actual observations, prioritize top issues and fix critical blockers. **Learn:** user research rather than feature counting.

**M3 exit gate:** a mobile user can search, compare two published products, see evidence/history and submit a correction. Verify with at least one Playwright end-to-end test and real-device manual test. This is already a usable product without AI.

### M4 — PurchaseSpec deterministic engine

- [ ] **T4.01 — Requirement schema and taxonomy (R; M3).** Define allowed fields/operators, hard requirements and units for both categories; version ingredient taxonomy; restrict user-entered ingredient exclusions to supported terms. **Accept:** invalid field/operator/type/range rejected, ambiguous oils/sugars produce unknown, no arbitrary expression execution. **Learn:** domain-specific schemas and validation.
- [ ] **T4.02 — Pure tri-state evaluator (R; T4.01).** Implement individual match/mismatch/unknown reasons and AND aggregation. Treat evidence quality and competing versions explicitly. **Accept:** golden matrix for all-match, one mismatch plus unknown, one unknown, ambiguous ingredient term and missing evidence. **Learn:** Rust pattern matching and three-valued logic.
- [ ] **T4.03 — Price observation and listing mapping (R/D; T4.01).** Implement listing-to-item mapping, retailer/location/time context, MRP vs sale price, currency and promotion conditions. Begin with synthetic observations and user-authorized receipts or permitted data. **Accept:** distinct retailer/location prices retained; ambiguous listing cannot silently match; MRP not treated as purchase offer. **Learn:** time-series provenance and offer eligibility.
- [ ] **T4.04 — Unit-price evaluator (R; T4.02,T4.03).** Exact comparison with budget, freshness/context filters and supported pack units. **Accept:** 350 g at ₹175 matches ₹500/kg inclusively; one paise above does not; missing/expired price unknown; unavailable or conditional offer handled explicitly. **Learn:** rational comparison and freshness policy.
- [ ] **T4.05 — Preview API (R; T4.04).** Evaluate bounded catalog candidates, explain each rule, version and price context, and avoid per-item unbounded queries. **Accept:** fixture matches, mismatches and unknowns reproducible via curl; query limit enforced; API contract regenerated. **Learn:** filtering vs full evaluation, pagination and performance.
- [ ] **T4.06 — Typed specification editor (W; T4.05).** Build category-specific rule controls with explicit units, input validation and preview; show why each result qualifies. **Accept:** changing protein/budget filters updates results; unknowns have explanations; no duplicated business math in JS. **Learn:** Svelte bindings, derived UI state and server-authoritative results.
- [ ] **T4.07 — User accounts and ownership (R/W; T3.08,T4.06).** Extend the consumer authentication from T3.08 to specs and watchlists; test CSRF where applicable, tenant boundaries and session revocation. **Accept:** user A cannot read or update user B's data, admin permissions are distinct, private preference data never public. **Learn:** auth middleware and security testing.
- [ ] **T4.08 — Save and revise specifications (R/W; T4.07).** Add immutable spec versions and save/edit/delete routes; store match evaluation evidence references and input versions. **Accept:** edited spec keeps old revision history, duplicate submissions idempotent, deletion disables monitoring. **Learn:** optimistic concurrency and immutable revisions.
- [ ] **T4.09 — Watchlist and saved results (W/R; T4.08).** Show saved products/specs, last evaluated time, match reason and price uncertainty. **Accept:** own watchlist only; saved results reflect exact evaluated input; stale status clearly displayed. **Learn:** read models vs current state.

**M4 exit gate:** user can enter a typed PurchaseSpec, preview matches against actual catalog evidence and save it. A stale price or ambiguous label must not produce a confident match. This completes the core product before any LLM interpretation or automatic monitoring.

### M5 — Recurring agent and notifications

- [ ] **T5.01 — Transactional outbox (R; M4).** Emit version-accepted, price-observed, spec-revised and publication-corrected events in the same transaction as canonical updates. **Accept:** rollback creates neither update nor event; committed update yields durable event; replay harmless. **Learn:** outbox pattern and atomicity.
- [ ] **T5.02 — PostgreSQL job worker (R; T5.01).** Implement job claim with row locking/lease, bounded concurrency, attempt counter, backoff, expired lease recovery and dead-letter handling. **Accept:** two workers do not claim same active lease; kill one mid-job then recover; repeated handling does not duplicate result. **Learn:** Tokio tasks, `FOR UPDATE SKIP LOCKED`, at-least-once delivery.
- [ ] **T5.03 — Incremental spec reevaluation (R; T5.02).** Select affected saved specs by category/item and schedule evaluation, record input revision and ignore superseded jobs. **Accept:** new product and accepted change trigger relevant specs only; revision race cannot publish outdated status as current. **Learn:** event-driven computation and version checks.
- [ ] **T5.04 — Match transition logic (R; T5.03).** Compare previous and new evaluation states; emit gained/lost/unknown transitions, price threshold crossing and evidence correction events with stable keys. **Accept:** repeated identical events do not notify; unknown != mismatch; first evaluation does not flood user with old events. **Learn:** event dedupe and state-machine transitions.
- [ ] **T5.05 — Time-based freshness (R; T5.03).** Schedule bounded reevaluation when price observations expire or no new evidence arrives; persist next run time and support paused/deleted specs. **Accept:** fake-clock tests for stale price, resumed worker and paused spec; no notification claiming availability when not observed. **Learn:** scheduling, UTC and deterministic clocks.
- [ ] **T5.06 — In-app notification inbox (R/W; T5.04,T5.05).** Show why the result changed, evidence, observation date and read state. **Accept:** duplicate event appears once, owner-only access, correction/retraction clearly indicated. **Learn:** idempotent notifications.
- [ ] **T5.07 — Natural-language PurchaseSpec (R/W; T4.01,T4.06,T4.07).** Use model structured output to propose validated rules only. Present editable review before saving; reject unsupported requests and unknown units; set quotas/timeouts and fallback to typed editor. **Accept:** provider mock tests invalid output, prompt injection strings, ambiguous budget and timeout; agent cannot execute arbitrary SQL or publish facts. **Learn:** structured generation, trust boundaries and model limitations.
- [ ] **T5.08 — Optional email digest (R; T5.06).** Add opt-in settings, digest schedule, unsubscribe, delivery retry and notification ledger. Use test sink in dev. **Accept:** disabled users receive none; duplicate jobs do not knowingly send twice (provider idempotency if available; ambiguous sends need reconciliation); no sensitive details in subject. **Learn:** side effects and delivery uncertainty.
- [ ] **T5.09 — Optional automated OCR jobs (P/R; T5.02,T2.11).** Move proven extraction CLI to private service or controlled subprocess only if manual review bottleneck measured; scoped assets, size/time limits and candidate-only result. **Accept:** timeout/retry does not publish, duplicate job produces one logical proposal, failed jobs visible. **Learn:** cross-language job protocols.
- [ ] **T5.10 — Authorized price/source refresh (P/R; T5.05,T2.01,T4.03).** Add one permitted source or user import pipeline, cache/backoff and rate limits; skip automated fetching if rights/access unavailable. **Accept:** documented rights, last successful sync and error state; stale data visibly stale. **Learn:** data freshness vs polling.

**M5 exit gate:** save a spec, inject a new accepted product or price, observe reevaluation and exactly one in-app transition notification; restart worker mid-run and verify logical deduplication. With provider disabled, typed specs and all deterministic features still work. Recurrence checks only data we actually receive; no false promise to monitor every retailer.

### M6 — Beta quality, security and validation

- [ ] **T6.01 — Data quality benchmark (D/R/P; M5).** Stratified manual sample of published records; measure exact-field accuracy, conflict rate, coverage, unknown reasons and matching precision on reviewed examples. **Accept:** report actual sample sizes, errors and correction backlog. Proposed target ≥98% exact-field accuracy before considering reduced review, not a universal guarantee. **Learn:** precision, recall, sample bias.
- [ ] **T6.02 — Rights and privacy release gate (D/R/W; M5).** Audit source register, attribution, redistribution, image rights, consent, retention/export/deletion, private uploads and public exposure. **Accept:** unresolved source rights excluded from public endpoints; document legal questions and data handling; owner deletion tested. **Learn:** data governance.
- [ ] **T6.03 — Security and abuse checks (R/W/I; T6.02).** Review auth, rate limits, upload decoding, injection, CSRF, secrets, access logs, dependency checks and cross-user access; model inputs untrusted. **Accept:** automated negative authorization tests and resolved critical issues; no public admin or machine import route. **Learn:** threat modeling.
- [ ] **T6.04 — Backup and restore (I/R; T6.03).** Set encrypted backups, object-store backup strategy, retention and separate restore target. **Accept:** restore a disposable environment from backup and check known counts/evidence links; record runbook and failure scenarios. **Learn:** recovery testing rather than backup existence.
- [ ] **T6.05 — Deployment and observability (I/R/W; T6.04).** Deploy single API, worker, SvelteKit Node adapter server, managed DB/object store or minimal secured equivalent. Reverse proxy routes `/v1/*` to Axum and other UI paths to SvelteKit (keep internal import endpoints inaccessible publicly); configure public origin, TLS, migrations, health endpoints, structured logs and job/error metrics; no secrets/raw private evidence in logs. **Accept:** staging smoke test for production SSR, browser API calls, authenticated routes, private cache isolation and documented rollback compatible with migrations. **Learn:** release operations and monitoring.
- [ ] **T6.06 — Private beta (D/W; T6.01,T6.02,T6.03,T6.04,T6.05).** Recruit 20–30 interested users, measure weekly return, searches with useful results, spec saves, repeat matches, data corrections and notification usefulness. **Accept:** report measured outcomes (including poor ones), not vanity metrics; prioritize missing data and fix reliability issues. **Learn:** retention and product validation.
- [ ] **T6.07 — Cost and commercial discovery (D; T6.06).** Track verified records/hour, actual OCR/storage/API cost, support effort and refresh burden. Interview potential brand/retailer customers about independently useful catalog attributes. **Accept:** 10 conversations or documented attempts; no fabricated revenue/partnerships; explicit next decision. **Learn:** unit economics and willingness to pay.
- [ ] **T6.08 — Go/pivot decision (D; T6.07).** Review product quality, repeated personal usage, user feedback, rights and cost. Decide whether to expand one category, refine core or pause commercial work. **Accept:** written decision with evidence, tradeoffs and next milestone. **Learn:** avoiding sunk-cost feature expansion.

**M6 exit gate:** only release data we have rights to publish, with working access controls, backup restore, documented matching limitations and a measured beta report. Do not call it a production-grade retailer SDK until its own requirements are tested.

## 7. Later roadmap — deliberately not in the beta

These are conditional initiatives, not work to scaffold now. Create separate task IDs and acceptance criteria only after M6. Each requires a new scope ADR and measurable reason to build it.

| Initiative | Trigger to consider it | First deliverable |
|---|---|---|
| Category expansion | Repeated demand and reviewed coverage in the first two categories | One additional category taxonomy and 20 reviewed products |
| Brand intelligence | Interviews establish interest in evidence-backed product changes | A manual category report, with licensed data and clear limitations |
| Retailer catalog resolution | Authorized feed or pilot with documented reuse rights | Mapping endpoint with exact, ambiguous and unknown outcomes; tested on partner-approved examples |
| Commercial product API | A buyer agrees to a bounded pilot and data rights permit it | Read-only API, API key scopes, quota and versioned response with evidence/source metadata |
| Retailer SDK | API pilot proves integration value | Framework-agnostic TypeScript client and optional embeddable comparison/filter UI (e.g. Svelte custom element after integration testing); no client-side duplicate matching engine |
| Enterprise monitoring | Recurring user demand and sustainable source refresh costs | Webhooks with idempotency, delivery status and correction events |

The consumer product is free in the initial experiment. Commercial pricing and partner integrations are hypotheses. Do not promise retailer relationships, availability, coverage, a particular delivered label version or guaranteed dietary suitability.

## 8. Minimum testing strategy and engineering habits

| Boundary | Required checks | Suggested tooling |
|---|---|---|
| Pure Rust domain | Table-driven cases, invalid inputs, property tests for GTIN and unit conversions | `cargo test`, proptest when useful |
| SQLx persistence | Real disposable Postgres, transaction rollback, uniqueness, repeated/concurrent ingestion | SQLx integration tests |
| Axum API | Status codes, schema, authorization, pagination, request limits | Tower service tests and HTTP integration |
| Python importer/OCR | Golden raw-to-proposal fixtures, input schema drift, missing fields, actual quality sample | pytest, ruff |
| Cross-language contracts | Same valid/invalid fixtures; generated OpenAPI/client freshness | JSON Schema validation and CI diff check |
| SvelteKit | SSR HTML, hydration, form interaction, unknown state, ownership, accessible rendering | svelte-check, Vitest, @testing-library/svelte, Playwright |
| Jobs | Retry, lease expiry, duplicate event, restart, stale revision, time-based expiry | Fake clock + real DB tests |
| Operational | Backup restore, access controls, redaction, migrations, end-to-end smoke | Runbooks + automated integration tests |

Example commands, to be adapted to the repository as each module is implemented:

```sh
cd rust && cargo fmt --all -- --check
# from rust/
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# from the project root
cd python && uv run ruff check . && uv run pytest
# from the project root
cd web && pnpm lint && pnpm typecheck && pnpm test && pnpm build
```

The `pnpm` script names are proposed; define them explicitly. Pin dependencies and consult official documentation for actual APIs. Don't blindly copy commands from an agent. Keep migrations forward-only after shared deployment; use a tested corrective migration for schema mistakes. Never reset an environment containing valuable data just to make a test pass.

### Human review questions after each task

1. What input reaches this component, and what output should it produce?
2. Where is the source of truth, and which process is allowed to write to it?
3. What happens if input is missing, malformed, contradictory or duplicated?
4. Which tests prove the expected behavior, and what remains untested?
5. What new dependency, interface, table or assumption was introduced? Can it be removed or simplified?
6. Can I reproduce the result without the coding agent?

If you cannot answer these, request a focused walkthrough of the code and rerun the checks before accepting the task. Do not use AI-generated summaries as a substitute for reading the changed implementation.

## 9. Data and release quality dashboard (manual at first)

Record these metrics in `docs/quality-reports/YYYY-MM-DD.md`. A blank or unknown measurement is preferable to a guessed number.

| Metric | Why track it |
|---|---|
| Source snapshot date/hash, rows by category | Reproducibility and coverage |
| Valid unique GTINs; missing identifiers; unresolved collisions | Identity accuracy |
| Fields complete by attribute and source | Usable data, not total row count |
| Independently reviewed labels vs imported records | Evidence quality |
| Exact-field extraction accuracy and sample size | OCR quality |
| Confirmed material changes vs corrections | Version history integrity |
| Match/mismatch/unknown distribution by rule | PurchaseSpec usability |
| Price observation age/location/coverage | Whether price matching is useful |
| Alerts delivered, duplicate rate, corrections | Recurrence quality |
| Weekly returning users, repeat specs, task completion | Actual product utility |
| Cost and time per accepted product/version | Sustainable catalog economics |

## 10. Reference documentation

Use official docs matching your pinned versions. These are starting links, not proof that every specific proposed integration exists or has been tested.

- Rust/Axum: https://docs.rs/axum/latest/axum/ and https://tokio.rs/tokio/tutorial
- SQLx: https://docs.rs/sqlx/latest/sqlx/ ; PostgreSQL: https://www.postgresql.org/docs/
- Svelte: https://svelte.dev/docs/svelte/overview ; SvelteKit: https://svelte.dev/docs/kit/introduction
- SvelteKit setup/layout: https://svelte.dev/docs/kit/creating-a-project ; https://svelte.dev/docs/kit/project-structure
- SvelteKit adapters: https://svelte.dev/docs/kit/adapters ; https://svelte.dev/docs/kit/adapter-node
- SvelteKit version differences: https://svelte.dev/docs/kit/migrating-to-sveltekit-3
- Vite: https://vite.dev/guide/ ; uv: https://docs.astral.sh/uv/ ; DuckDB: https://duckdb.org/docs/
- OFF bulk data: https://huggingface.co/datasets/openfoodfacts/product-database
- OFF API documentation: https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/
- OFF licensing: https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/tutorials/license-be-on-the-legal-side/
- Open Prices: https://prices.openfoodfacts.org/
- GS1 GTIN management: https://www.gs1.org/standards/id-keys/gtin

Do not assume source coverage, API availability, license compatibility, or OCR accuracy until the relevant task verifies them. The project is not a medical decision tool and does not recommend purchases automatically.

## 11. Start here — the first agent request

Create a fresh repository and copy this document to `BUILD_PLAN.md`. The first agent task is **T0.01 only**. No feature scaffolding, DB schema, UI, model integration or ingestion code until its corresponding task.

```text
Read BUILD_PLAN.md completely. Implement only T0.01.
Create the minimal repository documentation and safety files described there.
Create AGENTS.md with the agent rules from section 2.1, and PROGRESS.md with
one pending review entry. Do not implement later tasks or install frameworks.
Explain the directory structure and what I should review. Show actual checks
performed, any blockers and the proposed commit. Leave T0.01 unchecked until
I review the work. Stop after this task.
```

After reviewing T0.01, commit it, tick the task and proceed to T0.02. When you finish a milestone, run its end-to-end gate before starting another. The aim is to own the engineering decisions yourself while using AI to accelerate bounded implementation work.
