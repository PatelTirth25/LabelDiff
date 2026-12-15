# LabelDiff

LabelDiff helps people search and compare packaged products using evidence from their labels. PurchaseSpec is a module within LabelDiff that evaluates saved buying requirements against catalog evidence and reports meaningful changes. The first market is India, with **peanut butter and protein bars** as the initial categories.

## Project boundaries

| Area | Responsibility |
| --- | --- |
| Rust, Axum and PostgreSQL | Own canonical product identity, evidence review, label versions, publication and deterministic matching. Rust services control writes to the canonical database. |
| Python | Import source data and produce candidate claims for review. Future OCR and AI extraction follow the same proposal boundary. |
| TypeScript and SvelteKit | Present the consumer and review interfaces using the Rust API contracts. |

The MVP excludes checkout and automatic purchases, medical or allergy-safety guarantees, health scores, native mobile apps, and a nationwide catalog. Live retailer integrations and automated monitoring follow the initial evidence-backed catalog slice. See the [scope decision](docs/adr/0001-scope.md) for the rationale.

## Development status

M0 sets up the local stack. M1 takes imported label evidence through review to published product search and version history. M2 supports resumable Open Food Facts imports, label review, private images, and local OCR candidates. Real-product capture and curation remain open. [Capture protocol](docs/physical-capture.md) · [OCR workflow](docs/ocr-benchmark.md)

The [M2 quality report](docs/quality-reports/2026-12-14.md) records the measured import coverage, OCR accuracy and limitations, source rights, and remaining physical checks.

M3 adds barcode scanning and a private contribution queue to search, comparison, evidence, and label history. The usability study and physical-device verification are open. [M3 usability test](docs/m3-usability-test.md)

M4 includes typed PurchaseSpec previews, exact unit-price checks, private saved revisions, a watchlist, and saved results. M5 adds event-driven reevaluation, freshness checks, notifications, optional assisted drafting and email, and authorized receipt imports. Automated OCR is deferred until manual review throughput shows a bottleneck. [M5 integration decisions](docs/adr/0012-m5-integrations.md)

- [BUILD_PLAN.md](BUILD_PLAN.md) defines the architecture, milestone order, and acceptance checks.
- [AGENTS.md](AGENTS.md) describes how to work on one task at a time.
- [PROGRESS.md](PROGRESS.md) records task status and verification evidence.
- [.env.example](.env.example) lists planned local settings. Keep actual environment values in `.env` and downloads and private evidence under `data/`. Git ignores those local paths.

## Test M1

Run the golden fixture from the repository root.

```sh
nix develop --command make test-m1
```

The fixture starts a disposable PostgreSQL cluster directly, applies migrations, and launches Axum on a loopback port with generated test credentials. It imports two pack sizes, reviews and corrects their labels, tests barcode conflict reassignment and undo, then checks search, version history, and replay against [the expected JSON](contracts/fixtures/m1-expected.json). The API and database stop at the end. A passing run ends with `M1 golden fixture passed, including replay on the same database.`

With the non-Nix setup, put PostgreSQL 17 server commands `initdb` and `pg_ctl` and the `psql` client on `PATH`, then run `make test-m1` as a regular user. For the broader formatting, contract, and unit test checks, install the locked web dependencies with `pnpm --dir web install --frozen-lockfile`, then run `make check` and `make test` in the development shell.

## Development tools

### With Nix

Install Nix with the `nix-command` and `flakes` experimental features enabled, then run `nix develop` from the checkout. The shell includes Rust and Cargo with formatting and lint tools, Python and uv, Node and pnpm, the PostgreSQL client commands, and a native build toolchain. It is defined for x86-64 Linux, ARM64 Linux, and Apple silicon macOS. The non-Nix setup also applies to Intel macOS. [Nix development shell reference](https://nix.dev/manual/nix/2.34/command-ref/new-cli/nix3-develop)

For a clean version check, run `nix develop --ignore-environment` and then run the commands under [Verify tools](#verify-tools). When working on the flake itself, Git must track both flake files for `nix develop` from the checkout to see them.

### Without Nix

Use the versions recorded in [PROGRESS.md](PROGRESS.md#2026-12-12--t002--pin-development-tools). Install the application tools on your `PATH` and use host packages for the native build tools.

1. Install Rust 1.99.1 with `rustup toolchain install 1.99.1 --component rustfmt --component clippy`. Run `rustup override set 1.99.1` from the checkout to select it here. [Rustup toolchains](https://rust-lang.github.io/rustup/concepts/toolchains.html)
2. Install uv 0.13.10 using its release binaries. Run `uv python install 3.13.18 --default` to make that Python release available as `python3` in your user bin directory. [uv installation](https://docs.astral.sh/uv/getting-started/installation/) and [Python installation with uv](https://docs.astral.sh/uv/guides/install-python/)
3. Install Node 24.22.3 LTS for your platform, then run `npm install --global pnpm@12.9.0` with that Node installation. [Node 24.22.3 downloads](https://nodejs.org/en/blog/release/v24.22.3) and [pnpm installation](https://pnpm.io/installation)
4. Install PostgreSQL 17 client tools (`psql` and `pg_isready`), a C compiler and linker, GNU Make, `pkg-config` or `pkgconf`, and OpenSSL development headers and libraries. On Debian or Ubuntu, the package names are `postgresql-client-17`, `build-essential`, `pkg-config`, and `libssl-dev`. Use the official PostgreSQL package repository if your distribution does not provide PostgreSQL 17. [PostgreSQL downloads](https://www.postgresql.org/download/)

### Verify tools

```sh
rustc --version && cargo --version && rustfmt --version && cargo clippy --version
python3 --version && uv --version
node --version && pnpm --version
psql --version && pg_isready --version
cc --version && make --version && pkg-config --version && pkg-config --modversion openssl
```

`flake.lock` pins the development toolchain. [Cargo.lock](rust/Cargo.lock), [uv.lock](python/uv.lock), and [pnpm-lock.yaml](web/pnpm-lock.yaml) pin project dependencies.

## Run the stack

1. Enter `nix develop` or use the documented non-Nix toolchain. Install the web dependencies with `pnpm --dir web install --frozen-lockfile`.
2. Follow [Local PostgreSQL](#local-postgresql) to start the development database and export `DATABASE_URL`. Run `APP_ENV=local make migrate` after the database is healthy.
3. Run `make api` in the same terminal. In a second terminal with the development toolchain, run `make web` and open `http://127.0.0.1:3000`. For local review, set `APP_ENV=local` in both terminals and keep both services on loopback.

SvelteKit renders the home page, `/search`, category pages, and product details from the public Axum catalog API. It reads `API_INTERNAL_ORIGIN` on the server and defaults to `http://127.0.0.1:8080`. Visit `/status` for the original Axum connectivity page. The separate API `/readyz` handler acquires a connection from the SQLx pool to check PostgreSQL.

Open `/compare` or choose **Compare this label** from a product. Select two to four reviewed label versions and enter optional pack prices in INR to see cost per gram of protein. The comparison URL preserves the exact versions and any entered prices. Open **Label history** from a product to see first-observed dates and compare two reviewed snapshots. [Comparison and history design](docs/adr/0005-label-comparison-and-history.md)

Open `/scan` to use your camera or enter the digits under a barcode. Camera scanning works on HTTPS or localhost. Manual lookup works when the camera is unavailable or access is denied. [Camera browser requirements](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia)

Open `/specs` to preview a PurchaseSpec. Choose peanut butter or protein bars, set one or more requirements, and select **Preview products**. Budget rules use the selected location and age limit. Each result links to the reviewed label and explains its match, mismatch, or unknown status.

Sign in with the same local consumer account to name and **Save specification**. The saved page lets you edit a revision, open earlier revisions, evaluate the current revision again, and delete the specification. The private `/watchlist` shows saved specs, watched products, and their saved match outcomes, with stale price evidence marked. Add a product from its detail page. Saved evaluations cover the first twelve candidates in the selected category. [Saved specifications and watchlists](docs/adr/0009-saved-specifications-and-watchlists.md)

On a product, choose **Contribute a label** to describe a label you observed or **Request a correction** to report a specific reviewed version. Create a consumer account and save the one-time sign-in key. After submitting, attach private label photos and check **My contributions** for the reviewer’s decision. Start the loopback API with `APP_ENV=local make api` to enable local consumer accounts. For photo uploads to the built Node server, set `BODY_SIZE_LIMIT=6M`. [Consumer account and contribution design](docs/adr/0006-consumer-contributions.md)

The web app uses Node 24.22.3, pnpm 12.9.0, Svelte 5.60.2, SvelteKit 3.5.2, Vite 8.4.2, and the Node adapter 6.0.7. To run the production build, stop the Vite server and run the commands below. [SvelteKit Node adapter](https://svelte.dev/docs/kit/adapter-node)

```sh
pnpm --dir web build
HOST=127.0.0.1 PORT=3000 node web/build
```

## Run the checks

From the repository root, run `make check` for formatting, lint, and TypeScript checks and `make test` for the Rust, Python, and web tests. The Python fixture uses Python 3.13.18, uv 0.13.10, pytest 9.2.0, and Ruff 0.15.22. Run it separately with `cd python && uv run --locked pytest`.

With Docker running, `make smoke` builds the API and Node server, applies the bootstrap migration to a disposable PostgreSQL instance, and checks `/healthz`, `/readyz`, and both server-rendered API states. [GitHub Actions](.github/workflows/ci.yml) runs these same checks on pushes and pull requests.

Run `make test-m3` to verify the built consumer app on a disposable PostgreSQL cluster with synthetic data. It covers catalog reads, comparisons, history, barcode lookup, owner isolation, private images, and reviewer decisions. PostgreSQL needs the `pg_trgm` extension for fallback search. [Catalog read design](docs/adr/0004-consumer-catalog-reads.md)

Run `make test-m6` to check the benchmark fixture, publication holds, account deletion, credential-safe logging, and production reviewer-route boundaries. [Quality benchmark](docs/quality-reports/2026-12-15.md) · [Rights and privacy release gate](docs/release-privacy.md) · [Security review](docs/security-review.md)

Run `make test-operations` with `age`, Caddy, and PostgreSQL 17 tools for the recovery and HTTPS staging drill. The Nix shell supplies the required tools. [Backup and restore](docs/backup-restore.md) · [TLS staging](docs/staging.md) · [Private beta protocol](docs/private-beta.md)

Run `make measure-m6` for a disposable local baseline of catalog requests, receipt refresh, evidence storage, and encrypted backup. [Operating cost and discovery](docs/commercial-discovery.md) · [M6 decision](docs/m6-decision.md)

Run the mobile browser suite with the Playwright Chromium build installed. `LABELDIFF_CHROMIUM` can point the fixture at a compatible Chromium executable when the platform needs a browser wrapper. [Playwright browser installation](https://playwright.dev/docs/browsers)

```sh
pnpm --dir web exec playwright install chromium --only-shell
make test-m3-e2e
```

## Test PurchaseSpec and price capture

Run `make test-m4` from the development shell. It tests rules, price capture, preview, account boundaries, spec revision history, and watchlists with synthetic data on disposable PostgreSQL. `make test-m4-e2e` also exercises preview, save, edit, and watchlist flows in mobile Chromium with the Playwright installation described above.

To validate and normalize the sample PurchaseSpec without a database, run the following command from the repository root.

```sh
cargo run --quiet --locked --manifest-path rust/Cargo.toml -p labeldiff-api -- validate-spec \
  < contracts/fixtures/purchase-spec-v1.json
```

For a migrated local test database with the synthetic catalog loaded, `record-price` can capture the sample observation. A published GTIN and compatible pack give an exact mapping. The output includes the observation ID and mapping state.

```sh
APP_ENV=local cargo run --quiet --locked --manifest-path rust/Cargo.toml -p labeldiff-api -- record-price \
  < contracts/fixtures/price-observation.json
```

To preview the sample requirements against the running local catalog, wrap the spec in a preview request. Each response contains evaluated candidates and a cursor when more products are available. Supply that cursor with the same category to read the next page.

```sh
python3 -c 'import json, sys; print(json.dumps({"spec": json.load(sys.stdin), "limit": 8}))' \
  < contracts/fixtures/purchase-spec-v1.json \
  | curl --fail-with-body -sS -H 'Content-Type: application/json' \
      --data-binary @- http://127.0.0.1:8080/v1/specs/preview
```

## Local reevaluation worker

Use the same `DATABASE_URL` as your local API. After applying migrations to your development database, start the worker in a separate terminal.

```sh
make worker
```

No additional API key is required. Save a spec, add a published product to the watchlist, and review a label or record a new price for that product. The worker recalculates affected results, which the watchlist shows after refresh. The default saved-spec page continues to show the latest manual run. Events start accruing with migration 0016. Revise an existing spec to queue its category immediately.

Open **Notifications** from the footer to see confirmed changes to saved results. Each entry links to an exact evaluation when its evidence is still public. The card shows the observation date when evidence is available. The worker checks an evaluated product again when its selected price expires or after 24 hours, whichever comes first.

Run `make test-m5` to verify event rollback, replay, worker recovery, revision races, price expiry, and inbox privacy with synthetic data. It uses the PostgreSQL tools on your `PATH` and the built web app.

## Optional drafting and email

For assisted drafting, set `OPENAI_API_KEY` and `LABELDIFF_SPEC_MODEL` in the Rust API environment. Use a model that supports Structured Outputs. A signed-in user can choose **Draft editable rules** on `/specs`. Only the description is sent to OpenAI. Suggested fields open in the typed editor for review and an explicit save. The typed editor is available when no provider is configured. [OpenAI Structured Outputs](https://developers.openai.com/api/docs/guides/structured-outputs)

Set `NOTIFICATION_MODE=log` in the API and worker environments to test email opt-in with a local log sink. For Resend, configure `NOTIFICATION_MODE=resend`, `RESEND_API_KEY`, `EMAIL_DIGEST_FROM` with a verified sender, and an HTTPS `WEB_ORIGIN`. Email is opt-in from **Notifications** and a digest runs once per 24-hour window when there are new notices. Both integrations use the `curl` already supplied by the Nix shell. For other installations use curl 8.4 or newer. [Resend send API](https://resend.com/docs/api-reference/emails/send-email) · [curl download size option](https://curl.se/docs/manpage.html#--max-filesize)

## Import authorized receipt prices

Prepare local JSONL with one validated price observation per line. Use `source_kind: "authorized_receipt"`, a stable `source_key` for the authorized collection, and unique `record_key` values. Keep authorization notes and original receipts out of Git. Provide the opaque reference for your permission note as the command argument. Read the receipt source rules before collecting or importing observations. [Source and rights register](docs/source-rights.md)

```sh
APP_ENV=local cargo run --locked --manifest-path rust/Cargo.toml -p labeldiff-api -- import-receipts rights-note-01 < data/receipts/observations.jsonl
APP_ENV=local cargo run --locked --manifest-path rust/Cargo.toml -p labeldiff-api -- receipt-status my-receipt-source
```

Status reports the last validated import attempt, last success and any batch write error. Each source accepts up to 64 records and 128 KiB per batch with a 60-second interval between new attempts. An identical successful file can replay immediately. Prices age according to their observation time.

## Local API

From the repository root, enter your development shell and run `make api`. The API listens on `127.0.0.1:8080` by default. Set `API_BIND_ADDR` in the process environment to use a different IP address and port. `RUST_LOG` controls tracing and defaults to `info`.

In a second terminal, check liveness and readiness.

```sh
curl -i http://127.0.0.1:8080/healthz
curl -i http://127.0.0.1:8080/readyz
```

`GET /healthz` reports HTTP process liveness with `200 OK` and `{"status":"ok"}`. With `DATABASE_URL` set in the API's environment, SQLx opens a database connection on the first readiness check and reuses connections from its pool. `GET /readyz` returns the same `200` response when the database is reachable and its applied migration versions and checksums match the binary. An unconfigured, unreachable, or incompatible database returns `503 Service Unavailable` with `{"status":"unavailable"}`. Each readiness check has a two-second deadline. Ctrl+C (or SIGTERM on Unix) lets Axum finish in-flight requests before the API closes the pool.

Run the Rust tests with `cargo test --locked --workspace --manifest-path rust/Cargo.toml` from the repository root.

## Local PostgreSQL

The Nix development shell supplies the Docker CLI and Compose. Start a Docker Engine for your session, then use `docker compose version` and `docker info --format '{{.ServerVersion}}'` to verify the client and engine. On NixOS, `virtualisation.docker.rootless.enable = true;` enables the user service, and `virtualisation.docker.rootless.setSocketVariable = true;` points the client to its socket. [NixOS rootless Docker setup](https://wiki.nixos.org/wiki/Docker#Rootless_Docker)

Run these commands from the repository root. `make infra-up` waits for the development container's `pg_isready` health check. The credentials below are public defaults for local development and testing. Both ports bind to `127.0.0.1`.

```sh
make infra-up
export DATABASE_URL=postgresql://labeldiff_dev:labeldiff_dev_local@127.0.0.1:5432/labeldiff_dev
pg_isready -h 127.0.0.1 -p 5432 -U labeldiff_dev -d labeldiff_dev
psql "$DATABASE_URL" -c 'SELECT current_database();'
```

Start the disposable test database when needed. It has its own credentials and stores data in memory, so stopping its container clears it.

```sh
docker compose --project-directory . -f infra/compose.yaml up --wait test-db
export TEST_DATABASE_URL=postgresql://labeldiff_test:labeldiff_test_local@127.0.0.1:5433/labeldiff_test
psql "$TEST_DATABASE_URL" -c 'SELECT current_database();'
```

`make infra-down` removes both containers and preserves the development volume. The next `make infra-up` reuses that volume. If a host port is already in use, set `LABELDIFF_DB_PORT` or `LABELDIFF_TEST_DB_PORT` in the environment or root `.env` and use the new port in the corresponding URL. [Compose volume lifecycle](https://docs.docker.com/reference/cli/docker/compose/down/)

### Migrations

Run migrations explicitly against the disposable development or test database after starting its container and exporting its URL. SQLx applies migrations from [rust/migrations](rust/migrations) and records them in `_sqlx_migrations`. Repeating the command reuses that history.

```sh
APP_ENV=local make migrate
APP_ENV=test DATABASE_URL="$TEST_DATABASE_URL" make migrate
```

To run the API against the test database, use `DATABASE_URL="$TEST_DATABASE_URL" make api`. The API reads `DATABASE_URL` from its process environment. Readiness checks PostgreSQL connectivity. Run migrations separately when setting up a database or after adding a migration.

### Identity integration test

Use a fresh disposable test database. This test applies the migrations, writes synthetic data, and exercises the schema constraints and concurrent GTIN resolution. Run it before applying any migrations to that test database.

```sh
LABELDIFF_IDENTITY_TEST_DATABASE_URL="$TEST_DATABASE_URL" \
  cargo test --manifest-path rust/Cargo.toml --locked -p labeldiff-storage \
  --test postgres_identity -- --ignored
```

## Local import API

Import routes are enabled in `APP_ENV=local` or `APP_ENV=test` when the API binds to loopback and `INTERNAL_IMPORT_TOKEN` is set. Generate a local token with `openssl rand -hex 32`, export it for the API process, and send it as `Authorization: Bearer <token>` from the import client.

| Request | JSON body or result |
| --- | --- |
| `POST /internal/v1/import-runs` | Send `run_id` (UUID), `source` (source registry key), and `source_name`. |
| `POST /internal/v1/import-runs/{id}/batches` | Send `batch_id` (UUID) and `proposals` (1–100 rows, request body up to 256 KiB). The receipt gives counts and a result per row. |
| `POST /internal/v1/import-runs/{id}/finish` | Returns the final run counts and closes the run to new batches. |

Use client-chosen run and batch UUIDs. Retrying a committed batch with the same ID and proposals returns its original receipt, including after the run finishes. A new batch containing a previously recorded source revision reports that row as a duplicate. Invalid rows are rejected and identity contradictions are quarantined. Recorded label snapshots remain pending review.

The [OpenAPI document](contracts/openapi.json) describes the endpoints, and the [synthetic fixture](contracts/fixtures/proposal-valid.json) shows a complete proposal. `make contracts` regenerates OpenAPI, the Python JSON Schema, and the TypeScript types. `make contracts-check` verifies the committed files, and `make check` runs it in CI.

Run the import integration test on a fresh disposable database before applying migrations to it. The test applies the schema and exercises batch replay, rollback, observation provenance, and snapshot reuse.

```sh
LABELDIFF_IMPORT_TEST_DATABASE_URL="$TEST_DATABASE_URL" \
  cargo test --manifest-path rust/Cargo.toml --locked -p labeldiff-api \
  postgres_import -- --ignored
```

## Local review and public catalog

Set a distinct `REVIEWER_TOKEN` in the API environment to enable the loopback reviewer routes in `APP_ENV=local` or `APP_ENV=test`. The optional `REVIEWER_ID` labels the audit trail and defaults to `local-reviewer`. Generate the token with `openssl rand -hex 32`. Start the API with `make api` and the web app with `make web`, then open `/admin` on the web app and enter the reviewer token. Set `API_INTERNAL_ORIGIN` for the web app if the API is listening on a port other than 8080. Rust keeps local reviewer sessions in memory for up to eight hours. Sign out or restart the API to end a session.

The inbox shows queued label claims and their source provenance. Open a barcode conflict to compare the current mapping with the submitted claim, search for candidates, and record a reason. **Keep items separate** confirms the current mapping. **Link barcode to candidate** redirects barcode lookup to a compatible item while preserving both item IDs. Open the conflict from recent decisions to see who decided it and why, or undo its active reassignment and return it to the queue.

For direct API access, use the reviewer token as the bearer credential for `GET /admin/v1/review-tasks`, `GET /admin/v1/identity-conflicts/{id}`, and `POST /admin/v1/review-tasks/{id}/decision`. Label corrections identify the reviewed observation they replace. The [OpenAPI document](contracts/openapi.json) shows the request shapes.

For an API serving an already reviewed fixture database, browse `GET /v1/products?query=Peanut+Butter&category=peanut_butter`, `GET /v1/products/{id}`, or `GET /v1/products/by-gtin/{gtin}`. Use `GET /v1/products/{id}/versions` and its `/{version_id}` detail for reviewed history and source summaries. Use `next_cursor` for the next page. A `409 gtin_conflict` indicates that the barcode is under identity review. A barcode maps to a trade item UUID and can be corrected independently. The history marks which version a transcription correction replaces and retains the earlier reviewed snapshot.

### Review labels and attach images

Open a pending label in `/admin`. Compare the raw and normalized claims, follow inherited evidence back to its original observation, and compare against a reviewed version. Flagging missing evidence keeps a task in the queue. To correct an extraction, import the corrected proposal and select the prior reviewed observation on the comparison form.

Attach a JPEG or PNG to a label panel. The Rust API accepts up to 5 MiB, 6000 pixels per side, and 12 megapixels. It stores sanitized images under `EVIDENCE_DIR`, which defaults to `./data/evidence` from the API's starting directory. For uploads through the built Node server, set `BODY_SIZE_LIMIT=6M` in its environment. [SvelteKit Node adapter configuration](https://svelte.dev/docs/kit/adapter-node#Environment-variables-BODY_SIZE_LIMIT)

Private links require a reviewer session and an observation ID that matches the attachment. After reviewing an eligible label transcription, record the photo rights and explicitly approve its public preview. The public API serves a reduced JPEG at `GET /v1/evidence/{image}/preview`. Revoking approval or superseding the associated observation removes public access. The [capture protocol](docs/physical-capture.md) describes how to collect and document the photos.

## Open Food Facts dry run

The [source and rights register](docs/source-rights.md) records the publication hold for `open_food_facts`. The [snapshot report](docs/off-snapshot.md) records the measured slice, checksum, and reproduction commands. The profiler and dry run read local Parquet. The dry run uses the Rust proposal validator, then writes `proposals.jsonl`, `issues.jsonl`, and `report.json` under the output directory. The default dry run examines 100 India-tagged rows, with launch-category rows first. Pass `--all` to process the full launch-category slice in the supplied snapshot.

### Import validated OFF proposals

Start the local API with a disposable migrated database and export the same `INTERNAL_IMPORT_TOKEN` for the CLI. Point to the dry-run output and keep the checkpoint under the ignored `data/` directory.

```sh
uv run --locked --project python python -m labeldiff_ingest.import_cli \
  data/reports/openfoodfacts/f8194242/dry-run-launch/proposals.jsonl \
  --checkpoint data/reports/openfoodfacts/f8194242/import-local
```

Rerun the same command after an interruption. The checkpoint binds the run to the input checksum and loopback API origin. It saves batch receipts with rejected or quarantined rows identified by proposal line, source key, and raw record reference. `report.json` gives the final counts. When starting an import against a different database, use a fresh checkpoint. OFF observations remain under the source publication hold.
