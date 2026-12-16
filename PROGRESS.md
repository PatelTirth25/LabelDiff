# Progress

## 2026-12-12 — T0.01 — Initialize the repository

- **Status** REVIEW.
- **Commit** Pending review. Suggested message `chore: initialize LabelDiff repository [T0.01]`.
- **Changed files** `README.md`, `BUILD_PLAN.md`, `AGENTS.md`, `PROGRESS.md`, `.gitignore`, `.env.example`, and `docs/adr/0001-scope.md`.
- **What I learned** Git's ignore rules keep local settings and downloaded data out of a new commit. The scope ADR records ownership and the first categories so future implementation can follow the same boundaries.
- **Test evidence** `git init` initialized the workspace (exit 0). In a disposable repository, `git check-ignore --quiet` returned 0 for synthetic private environment files, credentials and downloads and 1 for the public template and a fixture path. `git diff --cached --check` passed for the authored files (exit 0). A local `git clone --no-local` and `git ls-files` confirmed the expected files, the next task in the README and no synthetic secrets or downloads (exit 0). `cmp` confirmed the plan copy is byte-for-byte identical (exit 0). All local README and AGENTS links resolved.
- **Manual verification** Run `git check-ignore -v -- .env .env.local data/downloads/catalog.parquet` from the workspace root.
- **Review note** Both plan filenames are present to preserve the supplied file. Update `BUILD_PLAN.md` as the canonical plan. The workspace has an initial Git repository and awaits the first commit.
- **Next task after review** T0.02 — Pin development tools.

## 2026-12-12 — T0.02 — Pin development tools

- **Status** REVIEW. T0.01 is present as commit `1f4a6d4`.
- **Commit** Pending review. Suggested message `chore: pin development toolchain [T0.02]`.
- **Changed files** `flake.nix`, `flake.lock`, `README.md`, and `PROGRESS.md`.
- **What I learned** The flake lock pins Nixpkgs revision `66c57d8321982360dbdfea29dc7815778ae28b97` and its content hash. Application dependency locks will be added with their respective projects. The shell keeps Cargo's pinned subcommands ahead of Rustup shims in the user Cargo bin directory.
- **Test evidence** `nix flake lock` generated the lockfile (exit 0). `nix flake check --all-systems --no-build --no-write-lock-file` evaluated all three declared systems from a disposable Git clone (exit 0). `nix develop --no-write-lock-file --ignore-environment --keep-env-var CARGO_HOME --command bash <smoke-script>` ran on x86-64 Linux (exit 0). The script found every tool in the Nix store, excluded a host-only PATH probe, and selected the pinned Clippy and formatter with competing Cargo shims present. It also formatted, linted and ran an offline Rust fixture, compiled and ran a C program linked with OpenSSL, and checked the Python and Node executables used by uv and pnpm.
- **Manual verification** Run `nix develop --ignore-environment` and the version commands in the README.
- **Verification coverage** The ARM64 Linux and Apple silicon shells passed evaluation. Runtime checks ran on x86-64 Linux. The documented non-Nix installation was not run.
- **Next task after review** T0.03 — Run local PostgreSQL.

| Tool | Version from the clean x86-64 Linux shell |
| --- | --- |
| Nix | 2.34.9 |
| Rust compiler | 1.99.1 |
| Cargo | 1.99.0 |
| rustfmt | 1.10.0 |
| Clippy | 0.1.99 |
| Python | 3.13.18 |
| uv | 0.13.10 |
| Node.js LTS | 24.22.3 |
| pnpm | 12.9.0 |
| `psql` and `pg_isready` | 17.12 |
| GCC | 16.2.0 |
| GNU Make | 4.4.1 |
| `pkg-config` | 0.29.2 |
| OpenSSL | 3.5.9 |

## 2026-12-12 — T0.03 — Run local PostgreSQL

- **Status** REVIEW. The T0.02 toolchain is present in commit `c33c9f3`.
- **Commit** Pending review. Suggested message `chore: add local PostgreSQL infrastructure [T0.03]`.
- **Changed files** `infra/compose.yaml`, `Makefile`, `.env.example`, `README.md`, and `PROGRESS.md`.
- **What I learned** The development cluster keeps its data in a named volume that Compose reuses after container recreation. The opt-in test cluster has its own credentials and keeps its data in memory. Compose reads the repository's `.env` because the commands set the project directory explicitly.
- **Configuration checks** `docker compose --project-directory . -f infra/compose.yaml --profile test config --quiet` passed (exit 0). The rendered config confirmed both loopback bindings, the named and in-memory mounts, and custom ports supplied by a root `.env`. `git diff --check` passed (exit 0).
- **Runtime checks** With rootless Docker Engine 29.9.3 and Compose 5.7.1 on x86-64 Linux, `make infra-up`, `docker compose --project-directory . -f infra/compose.yaml up --wait test-db`, and `make infra-down` passed (exit 0). The pinned PostgreSQL 17.12 image passed `pg_isready` and authenticated `psql` checks on both documented ports. The smoke test confirmed the test database started only when requested and could neither see the development table nor log in to development with test credentials. The failed login and the readiness probe after shutdown both returned exit 2 as expected. After `make infra-down` and recreation, the development row persisted and the test database was empty (smoke run exit 0).
- **Manual verification** Follow the startup and connection commands under [Local PostgreSQL](README.md#local-postgresql). Run `make infra-down` to remove the local containers and leave the development volume in place.
- **Next task after review** T0.04 — Rust workspace and Axum hello API.

## 2026-12-12 — T0.04 — Rust workspace and Axum hello API

- **Status** REVIEW. The T0.02 toolchain and T0.03 local PostgreSQL setup are present in Git.
- **Commit** Pending review. Suggested message `feat(api): add Axum health endpoint [T0.04]`.
- **Changed files** `rust/Cargo.toml`, `rust/Cargo.lock`, `rust/apps/api/`, `rust/crates/domain/`, `Makefile`, `.env.example`, `README.md`, and `PROGRESS.md`.
- **What I learned** Tokio runs the async server and opens its listener. Axum's router matches the HTTP method and path, calls the handler, and converts its `Json` return value into a response. The domain crate is dependency-free.
- **Resolved versions** Rust 1.99.1, Cargo 1.99.0, Axum 0.8.9, Tokio 1.54.2, `serde_json` 1.0.157, `tracing` 0.1.44, `tracing-subscriber` 0.3.23, and Tower 0.5.3 for router tests.
- **Check results** From `rust/`, `cargo generate-lockfile`, `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, and `cargo build --locked --package labeldiff-api` all exited 0. The two router tests passed.
- **HTTP smoke test** `make api` listened on `127.0.0.1:8080` and logged its address. `curl` verified `200 OK` and `application/json` with `{"status":"ok"}` on `/healthz`, and `404 Not Found` on `/missing`. An ephemeral port override worked. Invalid and occupied bind addresses both exited 1 with a diagnostic. The smoke test ran on x86-64 Linux and exited 0.
- **Manual verification** Run `make api` and the two `curl` commands under [Local API](README.md#local-api).
- **Next task after review** T0.05 — Connect SQLx and readiness.

## 2026-12-12 — T0.05 — Connect SQLx and readiness

- **Status** REVIEW. Local PostgreSQL and the first Axum endpoint are present in Git.
- **Commit** Pending review. Suggested message `feat(api): add PostgreSQL readiness and migrations [T0.05]`.
- **Changed files** `rust/Cargo.toml`, `rust/Cargo.lock`, `rust/apps/api/`, `rust/crates/storage/`, `rust/migrations/0001_bootstrap.sql`, `Makefile`, `.env.example`, `README.md`, and `PROGRESS.md`.
- **What I learned** The API and its handlers share a lazy SQLx 0.9.1 pool. A readiness request borrows a connection, executes `SELECT 1` within two seconds, and returns the connection to the pool. `/healthz` can still respond during a database outage. `make migrate` applies embedded migrations when `APP_ENV` is `local` or `test` and records the result in `_sqlx_migrations`.
- **Rust checks** From `rust/`, `cargo fmt --all -- --check`, `cargo clippy --locked --offline --workspace --all-targets -- -D warnings`, `cargo test --locked --offline --workspace`, and `cargo build --locked --offline --package labeldiff-api` all exited 0. Three router tests passed.
- **Database checks** On x86-64 Linux with a disposable PostgreSQL 17.12 cluster, `/readyz` returned 503 before startup, 200 when reachable, 503 after stopping PostgreSQL, and 200 again after restart. `/healthz` remained 200. `make migrate` populated migration history starting from empty schemas in local and test modes. A rerun preserved the original history, and the command rejected `APP_ENV=production` with exit 1. Synthetic bad credentials and malformed URLs stayed out of API responses and logs at trace level. The smoke run exited 0.
- **Shutdown checks** SIGINT and SIGTERM returned exit 0. PostgreSQL had no remaining API connections after shutdown. In a separate smoke test, a stalled database connection kept a readiness request in flight when SIGTERM arrived. Axum delivered the timed-out request's 503 response and exited cleanly (exit 0).
- **Manual verification** Follow [Local PostgreSQL](README.md#local-postgresql) and [Migrations](README.md#migrations), then run `make api` and check `/healthz` and `/readyz` as shown under [Local API](README.md#local-api).
- **Next task after review** T0.06 — Python and web skeletons.

## 2026-12-12 — T0.06 — Python and web skeletons

- **Status** REVIEW.
- **Commit** Pending review. Suggested message `feat: add Python and SvelteKit skeletons [T0.06]`.
- **Changed files** `python/`, `web/`, the `make web` target, `README.md`, and `PROGRESS.md`.
- **What I learned** The official `sv` CLI generated a SvelteKit 3 scaffold. SvelteKit reads the Axum origin using `$app/env/private`, calls `/healthz` from its server load, and sends a status value to the page. The page renders that status in the initial HTML. The uv package reads a synthetic JSON fixture using the Python standard library.
- **Pinned versions** Python 3.13.18, uv 0.13.10, pytest 9.2.0, Ruff 0.15.22, Node 24.22.3, pnpm 12.9.0, Svelte 5.60.2, SvelteKit 3.5.2, Vite 8.4.2, Node adapter 6.0.7, TypeScript 6.0.3, and Vitest 5.1.2.
- **Check results** `uv run --locked ruff check .`, `uv run --locked pytest`, `pnpm --dir web lint`, `pnpm --dir web typecheck`, `pnpm --dir web test`, and `pnpm --dir web build` all exited 0. One Python test and three web tests passed. Svelte reported zero type errors or warnings.
- **Development smoke test** `make web` served port 3000 on loopback. `curl` saw both health states in initial HTML with Axum running and after it stopped. The internal API origin stayed private in the HTML and built client assets. The smoke run exited 0.
- **Next task in M0** T0.07 — Quality checks and CI.

## 2026-12-12 — T0.07 — Quality checks and CI

- **Status** REVIEW. The M0 exit gate passed locally.
- **Commit** Pending review. Suggested message `ci: verify the M0 stack [T0.07]`.
- **Changed files** `.github/workflows/ci.yml`, `scripts/smoke-m0.sh`, `Makefile`, `flake.nix`, `README.md`, and `PROGRESS.md`.
- **What I learned** Local development and CI use the same Make targets and pinned toolchain. `make smoke` builds the Rust API and Node server, applies the migration to the disposable Compose test database, and checks the stack over loopback.
- **Failure check** In a temporary checkout, an intentionally false Python assertion failed pytest and stopped the local CI job. `make test` exited 2 and the local `act` run exited 1. The test was restored before the green run.
- **Green checks** From a clean Git snapshot, the frozen pnpm install, `make check`, `make test`, and `make smoke` passed (exit 0). The smoke test verified the bootstrap migration, `200` responses from `/healthz` and `/readyz`, and both initial HTML states of the built Node server. Compose removed the test container afterward. `actionlint .github/workflows/ci.yml`, `shellcheck scripts/smoke-m0.sh`, and `git diff --check` passed (exit 0).
- **Verification coverage** The CI job commands ran on x86-64 Linux with `act` 0.2.97, local Nix, and rootless Docker. The local runner used the clean snapshot in place of the hosted checkout and Nix installation steps. The hosted workflow awaits a GitHub push or pull request.
- **Next task after review** T1.01 — Define domain primitives.

## 2026-12-13 — T0.03 follow-up — Restore local PostgreSQL startup

- **Status** REVIEW. `make infra-up` failed with error 127 because Docker was missing from the development shell, and the host had no Docker daemon running.
- **Commit** Pending review. Suggested message `fix(dev): include Docker Compose in the Nix shell`.
- **Changed files** `flake.nix`, `README.md`, and `PROGRESS.md`.
- **Setup** The pinned shell now supplies Docker CLI 29.9.3 and Compose 5.7.1. It detects the user Docker socket when the default context is active and the system socket is absent. A transient rootless `labeldiff-docker.service` was started for this login, with data under the ignored `data/docker-engine/` directory.
- **Verification** `make infra-up` exited 0 from a fresh `nix develop` invocation and left the development database running. `pg_isready` and an authenticated `psql` query exited 0 on `127.0.0.1:5432`. Tests with explicit `DOCKER_HOST` and `DOCKER_CONTEXT` passed (exit 0). `nix flake check --all-systems --no-build --no-write-lock-file` and `git diff --check` passed (exit 0).

## 2026-12-13 — T1.01 — Define domain primitives

- **Status** REVIEW. M0 is present in Git and its exit gate passed locally.
- **Commit** Pending review. Suggested message `feat(domain): define product primitives [T1.01]`.
- **Changed files** `rust/crates/domain/Cargo.toml`, `rust/Cargo.lock`, `rust/crates/domain/src/{lib,error,identity,primitives,quantity}.rs`, `rust/crates/domain/tests/primitives.rs`, and `PROGRESS.md`.
- **Domain behavior** Product IDs use distinct UUID types. Amounts parse as exact decimal strings, and optional quantities preserve the distinction between an unknown amount and zero. The unit guard rejects conversions between mass and volume by unit ratio alone. INR amounts use integer paise, nutrition values carry an explicit reference and preparation, and source times preserve day or instant precision.
- **Dependencies** Serde handles serialization, UUID validates identifiers, `rust_decimal` 1.43.0 stores exact base-ten amounts, Chrono 0.4.46 validates dates and instants, and `thiserror` implements errors alongside stable codes.
- **Test evidence** From the workspace root in the pinned Rust 1.99.1 shell, `cargo fmt --manifest-path rust/Cargo.toml --package labeldiff-domain` and `cargo test --manifest-path rust/Cargo.toml --package labeldiff-domain` exited 0. The seven primitive tests cover typed IDs, string amounts, malformed and negative values, unknown and zero, incompatible units, India/INR, and source date precision.

## 2026-12-13 — T1.02 — Validate GTINs

- **Status** REVIEW. The validator builds on the Rust domain crate from T1.01.
- **Commit** Pending review. Suggested message `feat(identity): validate GTINs [T1.02]`.
- **Changed files** `rust/crates/domain/src/{lib,gtin}.rs`, `rust/crates/domain/tests/gtin.rs`, `README.md`, and `PROGRESS.md`.
- **Domain behavior** The validator checks the submitted ASCII digits and the GS1 check digit before creating a zero-padded 14-digit key. The key drives equality and hashing. Serde preserves the submitted string for provenance. [GS1 General Specifications](https://ref.gs1.org/standards/genspecs/)
- **Test evidence** `cargo test --manifest-path rust/Cargo.toml --package labeldiff-domain` exited 0. Five tests covered all supported lengths, leading zeros, a zero check digit, invalid lengths and characters, changed digits, equivalent padded inputs, and Serde validation.
- **Workspace checks** In the pinned shell, `cargo fmt --manifest-path rust/Cargo.toml --all -- --check`, `cargo clippy --manifest-path rust/Cargo.toml --locked --offline --workspace --all-targets -- -D warnings`, `cargo test --manifest-path rust/Cargo.toml --locked --offline --workspace`, and `git diff --check` exited 0. All 15 Rust tests passed.
- **Next task after review** T1.03 — Normalization primitives.

## 2026-12-13 — T1.03 — Normalize names and pack quantities

- **Status** REVIEW. T1.01 and T1.02 are present in commit `8b00a54`.
- **Commit** Pending review. Suggested message `feat(domain): normalize names and pack quantities [T1.03]`.
- **Changed files** `rust/crates/domain/src/{error,lib,normalization,quantity}.rs`, `rust/crates/domain/tests/normalization.rs`, and `PROGRESS.md`.
- **Domain behavior** Name normalization lowercases and collapses whitespace while preserving punctuation, accents, and word order. Pack parsing keeps an explicit count and a quantity per pack. Metric conversions and pack totals adjust the decimal mantissa and scale and reject results that cannot be represented exactly. The caller can retain the original label text.
- **Test evidence** The pinned Rust workspace tests exited 0. Five normalization tests cover metric conversions in both directions, explicit multipacks, conservative names, missing and invalid units, ambiguous packaging, overflow, and attempted mass-to-volume conversion.

## 2026-12-13 — T1.04 — Add product identity migrations

- **Status** REVIEW. The bootstrap migration and the domain quantity and GTIN primitives are present.
- **Commit** Pending review. Suggested message `feat(storage): add product identity schema [T1.04]`.
- **Changed files** `rust/migrations/0002_identity.sql`, the constraint cases in `rust/crates/storage/tests/postgres_identity.rs`, and `PROGRESS.md`.
- **Database behavior** Sources, brands, families, variants, and trade items have UUID-backed relationships. The partial unique index allows a single active identifier per namespace, scope, and canonical value while retaining retired rows. The conflict table links the submitted claim and source to the existing identifier. [PostgreSQL partial indexes](https://www.postgresql.org/docs/17/indexes-partial.html)
- **Test evidence** `APP_ENV=test make migrate` exited 0 on a fresh disposable PostgreSQL 17.12 database and again on a rerun. The integration test verified migrations `1` and `2`, a duplicate active mapping error (`23505`), a missing parent error (`23503`), coexistence with a retired mapping, and rollback of all inserted fixture rows.

## 2026-12-13 — T1.05 — Resolve identity by GTIN

- **Status** REVIEW. The resolver runs against the identity schema from T1.04.
- **Commit** Pending review. Suggested message `feat(identity): resolve trade items by GTIN [T1.05]`.
- **Changed files** `rust/crates/domain/src/{error,identity,lib,primitives}.rs`, `rust/crates/storage/{Cargo.toml,src/identity.rs,src/lib.rs,tests/postgres_identity.rs}`, `rust/Cargo.lock`, `README.md`, and `PROGRESS.md`.
- **Resolution behavior** `resolve_gtin` takes a registered source, a validated GTIN, and complete brand, family, variant, market, and pack attributes. Rust normalizes the identity attributes for comparison. The transaction locks the canonical GTIN before reading its active mapping, so a waiting import sees the previous commit. A compatible import reuses the item. A contradiction queues the submitted claim, and an identical retry from that source reuses the queue entry. A new GTIN creates its own trade item. SQLx UUID and decimal features bind the typed values to PostgreSQL. [PostgreSQL transaction locks](https://www.postgresql.org/docs/17/functions-admin.html)
- **Database checks** `cargo test --manifest-path rust/Cargo.toml --locked --offline -p labeldiff-storage --test postgres_identity -- --ignored` exited 0 with `LABELDIFF_IDENTITY_TEST_DATABASE_URL` pointing to an empty disposable PostgreSQL 17.12 database. The fixture verified padded GTINs, equivalent quantities, unknown sources, brand and multipack conflicts, separate items for different GTINs, and two concurrent import transactions observed waiting before one creation and one match.
- **Workspace checks** In the pinned Rust 1.99.1 shell, `cargo fmt --manifest-path rust/Cargo.toml --all -- --check`, `cargo clippy --manifest-path rust/Cargo.toml --locked --offline --workspace --all-targets -- -D warnings`, `cargo test --manifest-path rust/Cargo.toml --locked --offline --workspace`, and `git diff --check` exited 0. All 20 regular Rust tests and the separate PostgreSQL integration test passed.
- **Next task after review** T1.06 — Observations and field claims.

## 2026-12-13 — T1.06 — Store observations and field claims

- **Status** REVIEW. T1.03–T1.05 are present in commit `c421f79`.
- **Commit** Pending review. Suggested message `feat(evidence): store observations and field claims [T1.06]`.
- **Changed files** `rust/migrations/0003_observations.sql`, `rust/crates/storage/src/{lib,observation}.rs`, the storage manifest and Rust lockfile, and `PROGRESS.md`.
- **Persistence** Each observation references a registered source and resolved trade item. Its source record key and revision give it a stable deduplication key. An observation retains the raw record reference, source kind, original claims, and evidence metadata. A date-only observation stores a date without an instant, and an unknown time leaves both fields empty. The database rejects mutation of recorded evidence.
- **Test evidence** On disposable PostgreSQL 17.12, the import integration test verified separate observation IDs and raw references for two sightings, source revision deduplication, day and unknown time, associated evidence, and an attempted update rejected with SQLSTATE `55000`. `APP_ENV=test make migrate` exited 0 on an empty disposable database and on rerun.

## 2026-12-13 — T1.07 — Fingerprint and diff label snapshots

- **Status** REVIEW. Builds on the observation and claim schema from T1.06.
- **Commit** Pending review. Suggested message `feat(labels): fingerprint and diff label snapshots [T1.07]`.
- **Changed files** `rust/crates/domain/src/{error,label,lib,normalization,primitives}.rs`, `rust/crates/domain/tests/labels.rs`, `rust/crates/storage/src/{label,lib}.rs`, `rust/migrations/0004_label_versions.sql`, the domain manifest and Rust lockfile, and `PROGRESS.md`.
- **Version behavior** Rust fingerprints the canonical versioned label with SHA-256. Ingredient order, compatible pack quantities, nutrient units, and nutrient basis are explicit. A new observation can reuse a fingerprint while retaining its own provenance. Partial revisions inherit missing claims from the preceding candidate for the same source record and trade item in ingestion order. Per-observation claim links preserve the evidence for inherited values. All stored versions await review.
- **Test evidence** The three `labels` tests verified whitespace and equivalent-unit stability, material composition and quantity changes, and preservation of missing fields and nutrients. The PostgreSQL integration test verified whitespace and retrieval-time changes, a price-only revision reusing the version, a composition revision creating a version, and links to inherited evidence.

## 2026-12-13 — T1.08 — Generate contracts and import batches

- **Status** REVIEW. Uses GTIN resolution, immutable observations, and pending label candidates.
- **Commit** Pending review. Suggested message `feat(import): add versioned batch ingestion [T1.08]`.
- **Changed files** `.env.example`, `README.md`, `Makefile`, `scripts/contracts.sh`, `contracts/`, the Rust API and storage modules and manifests, `rust/migrations/0005_import_runs.sql`, `rust/Cargo.lock`, Python proposal validation and lockfile, generated TypeScript types and server-side client, and `PROGRESS.md`.
- **Request flow** In local/test loopback mode, bearer authentication runs before the body is read. Requests are bounded to 256 KiB and batches to 100 rows. The API validates each proposal and commits the recorded observations, conflicts, and row receipts in one transaction. Writers serialize across batches to prevent lock cycles across multiple GTINs. An identical committed batch returns its saved receipt, while reusing an ID with different proposals returns `409`. Finish closes the run and returns its totals.
- **Contracts and dependencies** Utoipa 5.5.0 derives OpenAPI from the Axum DTOs. The generator exports the proposal schema for Python `jsonschema` validation, including RFC 3339 formats, and `openapi-typescript` 7.13.0 derives types for the server-only `openapi-fetch` client. `subtle` supplies constant-time credential comparison. Rust validates domain rules, including the GTIN checksum. [Utoipa schema derivation](https://docs.rs/utoipa/5.5.0/utoipa/derive.ToSchema.html)
- **Database and HTTP checks** Both disposable PostgreSQL suites exited 0. The import test verified a forced database error rolling back the entire batch, simultaneous replay, mixed-row receipts, unchanged domain counts on reimport, and repeatable finish. A real loopback HTTP smoke run exited 0 and exercised run creation, ingestion, replay, finish, authentication, and route gating outside local/test mode.
- **Generated contracts** `make contracts` and `make contracts-check` exited 0. An altered Python schema in a disposable copy caused `scripts/contracts.sh check` to exit 1 with a stale-schema diagnostic. Rust and Python validated the same checked-in synthetic fixtures.
- **Workspace checks** In the pinned toolchain, `make check`, `make test`, `pnpm --dir web build`, and `git diff --check` exited 0. The regular suites passed 26 Rust, 4 Python, and 3 web tests. The two PostgreSQL tests ran separately with the disposable database URLs.
- **Next task after review** T1.09 — Review and acceptance service.

## 2026-12-13 — T1.09 — Review and accept evidence

- **Status** REVIEW. T1.06–T1.08 are present in commit `1410bfc`.
- **Commit** Pending review. Suggested message `feat(review): add audited evidence and identity decisions [T1.09]`.
- **Changed files** `rust/migrations/0006_reviews.sql`, `rust/crates/storage/src/{identity,lib,review}.rs`, `rust/apps/api/src/{http,imports,main,review}.rs`, `.env.example`, generated API contracts, and `PROGRESS.md`.
- **Decision flow** The loopback review routes require a distinct reviewer bearer credential. Accept, reject, and correct decisions record the reviewer and reason. Correcting a label accepts a separate observation and links it to the earlier accepted one. Publication requires prior acceptance of inherited claims. Identity reassignments retire the active mapping and write a compatible replacement under the GTIN transaction lock. Undo restores the former item through a new mapping and reopens the conflict while retaining the decision history. [Authorization guidance](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html)
- **Test evidence** The M1 HTTP fixture exercised reviewer credential separation, pending and rejected evidence, rejected inherited claims, correction history, incompatible reassignment, reassignment and undo, and exact decision replay.

## 2026-12-13 — T1.10 — Read the published catalog

- **Status** REVIEW. Catalog publication uses the review decisions from T1.09.
- **Commit** Pending review. Suggested message `feat(catalog): expose published products and label history [T1.10]`.
- **Changed files** `rust/migrations/0007_published_catalog.sql`, `rust/crates/storage/src/{catalog,lib,observation}.rs`, `rust/crates/domain/src/{lib,primitives}.rs`, `rust/apps/api/src/{catalog,contracts,main,proposal}.rs`, the API manifest, Rust lockfile, generated contracts, `README.md`, and `PROGRESS.md`.
- **Read model** Review acceptance inserts the trade item into an indexed PostgreSQL search projection. Search takes an optional category, uses bounded keyset pagination, and returns only published items. Observations can carry either initial product category or leave it unknown. Version reads show accepted evidence summaries and distinguish superseded versions from active ones. An open GTIN dispute produces a generic `409` when its mapped item is published. Axum's query extractor parses the bounded search and cursor parameters. [PostgreSQL text search indexes](https://www.postgresql.org/docs/17/textsearch-indexes.html)
- **Test evidence** The M1 fixture found both approved packs by word and category queries, followed product and version cursors, rejected invalid cursors and GTINs, checked ambiguity and source date precision, and confirmed private and rejected fields were absent from public responses.

## 2026-12-13 — T1.11 — Verify the M1 fixture end to end

- **Status** REVIEW. The M1 exit gate passed locally.
- **Commit** Pending review. Suggested message `test: exercise the M1 golden import and review flow [T1.11]`.
- **Changed files** `scripts/test_m1.py`, `contracts/fixtures/m1-expected.json`, `Makefile`, `.github/workflows/ci.yml`, `README.md`, and `PROGRESS.md`.
- **Fixture behavior** `make test-m1` starts an isolated PostgreSQL server and a loopback API with generated credentials. It validates and imports synthetic proposals, records review decisions, retrieves both the original and corrected label, and verifies a deterministic JSON projection and database counts. It replays the import and selected decisions in the same database and checks for unchanged counts. The CI job runs the same target.
- **Exit-gate evidence** `make test-m1` exited 0 on fresh PostgreSQL 17.12. The fixture matched the expected JSON for two published items, six observations, five snapshots, five evidence decisions, and three identity decisions. Reimporting the dispute after undo reused the open conflict, and replay preserved the recorded counts and public results.
- **Regression checks** `make check`, `make test`, `uv run --locked --project python ruff check scripts/test_m1.py`, `pnpm --dir web build`, and `git diff --check` exited 0. The 26 Rust, 4 Python, and 3 web tests passed. The earlier identity and import integration tests also exited 0 against separate fresh PostgreSQL databases.
- **Manual verification** From the repository root, run `nix develop --command make test-m1`. The final line reports that the M1 golden fixture and replay passed. See [Test M1](README.md#test-m1) for the non-Nix command and the general checks.
- **Next task after review** T2.01 — Source and rights register.

## 2026-12-13 — T2.01 — Register OFF source and rights

- **Status** REVIEW. The M1 exit gate is present in commit `714e82d`.
- **Commit** Pending review. Suggested message `feat(sources): register Open Food Facts publication rights [T2.01]`.
- **Changed files** `docs/source-rights.md`, `rust/migrations/0008_off_publication_hold.sql`, Rust review and catalog storage, the review error mapping and PostgreSQL tests, `README.md`, and `PROGRESS.md`.
- **Rights and release** The register records the publisher, licenses, attribution, storage, retrieval, and release requirements. The canonical source key `open_food_facts` starts with a publication hold. Review decisions that would publish data or reassign a barcode from the held source return `source_rights_pending`. Public queries exclude held review evidence and barcode mappings, including previously published data that later receives a hold. [Publisher licensing guide](https://openfoodfacts.github.io/documentation/docs/Product-Opener/api/tutorials/license-be-on-the-legal-side/)
- **Checks** The `postgres_off_rights_hold_blocks_publication` fixture and previous identity/import PostgreSQL fixtures exited 0. The rights test used synthetic data and verified both a rejected publication attempt and public removal after a hold was added. `git check-ignore -v` exited 0 for the selected Parquet and local dry-run artifacts.

## 2026-12-13 — T2.02 — Profile the OFF Parquet snapshot

- **Status** REVIEW. A documented slice of the publisher’s pinned Parquet export was selected and measured.
- **Commit** Pending review. Suggested message `feat(ingest): profile a pinned Open Food Facts Parquet snapshot [T2.02]`.
- **Changed files** `python/src/labeldiff_ingest/{off,off_snapshot}.py`, `python/tests/test_off.py`, `python/pyproject.toml`, `python/uv.lock`, `flake.nix`, `docs/off-snapshot.md`, `docs/off-snapshot.manifest.json`, `README.md`, and `PROGRESS.md`.
- **Snapshot and query** The publisher revision is `f8194242117b5fced464112006add3e611a1cd7b`. The selected Parquet is a projection of 1,392 complete row groups, with 1,388,917 rows and SHA-256 `6b42b4c339531b18d65b0a3c130417c106fd065a67bbac5c848d9cc85f95feda`. DuckDB 1.5.6 inspected the local schema and found 1,131 India-tagged rows, including 12 tagged peanut butter and 2 tagged protein bars. The [snapshot report](docs/off-snapshot.md) lists the row ranges, completeness counts, and exact reproduction steps.
- **Checks** The real `off profile` command exited 0 against the verified slice. Recreating the selection with pinned DuckDB reproduced its SHA-256. Synthetic tests checked completeness, exact country tags, checksum errors, and missing columns. The pinned Linux shell supplies the C++ runtime required by the DuckDB wheel. `nix flake check --all-systems --no-build --no-write-lock-file` exited 0.

## 2026-12-13 — T2.03 — Dry-run OFF proposal mapping

- **Status** REVIEW. Uses the pinned local snapshot and the proposal v1 contract from T1.08.
- **Commit** Pending review. Suggested message `feat(ingest): map OFF proposals in an offline dry run [T2.03]`.
- **Changed files** `python/src/labeldiff_ingest/{off,off_adapter}.py`, `python/tests/{test_off.py,fixtures/off-proposal.json}`, `rust/apps/api/src/{main,proposal_validation}.rs`, `docs/off-snapshot.md`, `README.md`, and `PROGRESS.md`.
- **Mapping behavior** Python reads local Parquet in batches, keeps source revisions or a content fingerprint and Parquet row references, and validates the proposal shape against the existing generated schema. The offline Rust command applies the same proposal validation as the HTTP import, including GTIN and unit checks. Output consists of local proposal JSONL, reason-coded issues, counts, and checksums.
- **Real run evidence** The 100-row India run exited 0 with 11 proposals, 87 rejected rows, and 2 quarantined rows. The full 14-row launch-category selection exited 0 with 11 proposals, 1 rejected row, and 2 quarantined rows. The identical 100-row replay exited 0 with byte-for-byte matching outputs and reconciled counts. The synthetic fixtures covered invalid GTIN checksums, unsupported units, internal OFF codes, and stable mapping.
- **Regression checks** `make check`, `make test`, the directly invoked M1 golden fixture, and `git diff --check` exited 0. The regular suites passed 27 Rust, 9 Python, and 3 web tests.
- **Next task after review** T2.04 — Import CLI and first real ingest.

## 2026-12-13 — T2.04 — Import CLI and first real ingest

- **Status** REVIEW. Verified against the T2.03 launch-category proposal output in a disposable PostgreSQL cluster.
- **Commit** Pending review. Suggested message `feat(ingest): resume local Open Food Facts imports [T2.04]`.
- **Changed files** `python/src/labeldiff_ingest/import_cli.py`, `python/tests/test_import_cli.py`, `README.md`, and `PROGRESS.md`.
- **Flow** The CLI sends at most 100 rows and 256 KiB per batch to the loopback Rust API. A lock protects the checkpoint, which binds the run to the input checksum and API origin. Stable run and batch IDs make retry safe when a response is lost. Batch receipts retain rejected or quarantined rows with source references. The CLI reconciles the finish response against the local totals.
- **Evidence** The launch-category input SHA-256 was `8583f880d6d8634b9ced5f600727aaf5ea6c5ce0b0810b2842533a5c6bfb3cfd`. The disposable run recorded 11 pending OFF observations. Replay with a lost local receipt recovered the same result. A fresh run returned 11 duplicates, and the publication hold blocked approval and left the public catalog empty. The local integration exited 0. `make test` exited 0 and covered size limits, a lost receipt, a rejected source row, and changed-input refusal.

## 2026-12-13 — T2.05 — Admin session and review inbox

- **Status** REVIEW. The `/admin` inbox shows pending label claims and source provenance to a signed-in local reviewer.
- **Commit** Pending review. Suggested message `feat(review): add local reviewer sessions and inbox [T2.05]`.
- **Changed files** `rust/apps/api/src/{main,http,review,review_session}.rs`, `rust/apps/api/Cargo.toml`, `rust/Cargo.lock`, `web/src/lib/server/reviewer.ts`, `web/src/routes/admin/{+page.server.ts,+page.svelte,login/}`, `contracts/openapi.json`, `web/src/lib/api.generated.ts`, `Makefile`, `scripts/test_m1.py`, `README.md`, and `PROGRESS.md`.
- **Flow** Rust exchanges the local reviewer token for an opaque session ID using `tower-sessions` and an eight-hour expiry. The SvelteKit server forwards the session cookie and checks the origin of reviewer forms. Rust checks reviewer credentials on every private request. The memory store suits the loopback development scope. Restarting the API clears active sessions. The existing bearer credential still works for direct API clients.
- **Checks** `make check`, `make test`, `make test-m1`, `pnpm --dir web build`, and the built-web HTTP smoke test exited 0. The checks rejected anonymous access, the importer credential, cross-origin forms, and a revoked session. Signed-in requests showed the pending inbox and provenance.

## 2026-12-13 — T2.06 — Identity conflict UI

- **Status** REVIEW. Reviewers can compare identity facts, search for matching trade items, and see conflict decisions and reversal history.
- **Commit** Pending review. Suggested message `feat(review): add audited barcode conflict decisions [T2.06]`.
- **Changed files** `rust/crates/storage/src/{lib,review}.rs`, `rust/apps/api/src/review.rs`, `web/src/routes/admin/{+page.svelte,conflicts/[id]/}`, `contracts/openapi.json`, `web/src/lib/api.generated.ts`, `scripts/test_m1.py`, `README.md`, and `PROGRESS.md`.
- **Flow** The private detail endpoint returns the current mapping, submitted claim, compatible candidates, and audit entries. The UI submits keep-separate, link, and undo decisions to the existing Rust decision endpoint. Rust rechecks state, compatibility, and source holds. Linking changes barcode lookup while preserving both item UUIDs. Undo restores the previous mapping and reopens the conflict with both events in the audit trail.
- **Checks** `make check`, `make test`, `make test-m1`, `pnpm --dir web build`, the built-web HTTP smoke test, and `git diff --check` exited 0. The fixture confirmed that a disputed GTIN stays unresolved, rejected an invalid destination, verified the reviewer and reason, and exercised reassign, undo, and keep-separate. Generated OpenAPI and TypeScript contracts passed `make contracts-check` within `make check`.
- **Next task after review** T2.07 — Label review UI.

## 2026-12-14 — T2.07 — Label review UI

- **Status** REVIEW. Reviewers can inspect original claims, normalized values, nutrition units and basis, and evidence provenance.
- **Commit** Pending review. Suggested message `feat(review): compare and review label evidence [T2.07]`.
- **Changed files** `rust/apps/api/src/{main,label_review,review}.rs`, `rust/crates/domain/src/label.rs`, `rust/crates/storage/src/{lib,label_review,review}.rs`, `rust/migrations/0009_label_review_flags.sql`, the admin inbox and label pages, generated OpenAPI and TypeScript contracts, `scripts/test_m1.py`, `README.md`, and `PROGRESS.md`.
- **Flow** The private detail API reads snapshots and claim links, compares against a reviewed observation on the same item using Rust's material diff, and identifies inherited fields and their source records. The review mutation reuses approve, reject, and correct. A partial flag records reviewer and reason while the task remains pending. Correcting an extraction marks which observation and version it replaces and keeps the previous snapshot in reviewed history.
- **Checks** `make check`, `make test`, `make test-m1`, `pnpm --dir web build`, and the built-web HTTP smoke test exited 0. The checks exercised fixture approval, rejection, partial flag replay, comparison, correction history, and a rejected cross-item comparison.

## 2026-12-14 — T2.08 — Physical capture protocol

- **Status** BLOCKED on the five real product captures. The protocol and capture note template are ready. Verified real captures are currently 0 of 5.
- **Commit** Pending review. Suggested message `docs(evidence): define the physical label capture protocol [T2.08]`.
- **Changed files** `docs/physical-capture.md`, `README.md`, and `PROGRESS.md`.
- **Protocol** Capture front, GTIN, ingredients, nutrition, and pack details. Record date precision, broad location, consent and photo rights. Review legibility before import and keep originals and record-level notes under ignored `data/`.
- **Evidence** Compared the checklist with every T2.08 panel and provenance requirement. `git diff --check` exited 0. The manual count and review require five owned products or actual captures and notes. T2.09 used generated fixtures for software verification.

## 2026-12-14 — T2.09 — Private evidence storage

- **Status** REVIEW. Verified upload, private retrieval, and public preview rights on disposable PostgreSQL and a temporary evidence directory.
- **Commit** Pending review. Suggested message `feat(evidence): store private label images and gate previews [T2.09]`.
- **Changed files** `rust/apps/api/src/{evidence,evidence_files,contracts,label_review,main,review}.rs`, `rust/apps/api/Cargo.toml`, `rust/Cargo.lock`, `rust/crates/storage/src/{evidence,lib}.rs`, `rust/migrations/0010_evidence_images.sql`, the admin label and image routes, `web/src/lib/server/reviewer.ts`, generated OpenAPI and TypeScript contracts, `scripts/test_m1.py`, `.env.example`, `README.md`, `docs/adr/0002-label-review-and-evidence-images.md`, and `PROGRESS.md`.
- **Flow** Rust uses the JPEG and PNG codecs from the `image` crate to validate and re-encode image pixels within byte and dimension limits. It strips metadata before it stores the sanitized PNG and reduced JPEG. SHA-256 deduplicates the files while PostgreSQL records separate observation links. Private retrieval checks the reviewer credential and observation ID. Public retrieval serves only a reduced preview from an explicitly approved link on an active, publishable label transcription. The reviewer can revoke that decision.
- **Tradeoff** Files are installed atomically before the database link, so a failed database write can leave unreferenced files. The database and evidence directory are both needed for restoration. The build uses the local filesystem and existing PostgreSQL.
- **Checks** `make check`, `make test`, `make test-m1`, `pnpm --dir web build`, the built-web HTTP smoke test, and `git diff --check` exited 0. Coverage includes invalid type and dimensions, oversized body, stripped synthetic GPS EXIF, deduplication across observation links, rejected reads, multipart upload, and rights approval and revocation. The generated contracts were inspected and passed `make contracts-check`.
- **Next task after review** T2.10 — OCR extraction experiment. Label the real capture examples before evaluating accuracy.

## 2026-12-14 — T2.10 — OCR extraction experiment

- **Status** REVIEW for the local benchmark tooling and synthetic results. Real package accuracy requires authorized, manually transcribed captures, which are unavailable in the workspace.
- **Commit** Pending review. Suggested message `feat(ocr): benchmark local label crop recognition [T2.10]`.
- **Changed files** `python/src/labeldiff_ingest/ocr.py`, `python/tests/test_ocr.py`, `scripts/make_ocr_fixture.py`, `docs/ocr-benchmark.md`, `docs/quality-reports/2026-12-14.md`, and `PROGRESS.md`.
- **Evidence** The benchmark command exited 0 with 8 manually annotated synthetic crops. Tesseract 5.5.4 matched 3 of 6 readable values and PP-OCRv4 matched 5 of 6. Both flagged the decimal-comma example and misread a spaced number as a plausible value. Median latency was about 240 ms and 43 ms per crop respectively. Inference ran locally with zero provider charges. The report records per-field and per-basis outcomes, checksums, setup time, and limitations.
- **Checks** `make check` and `make test` exited 0. Tests cover unparseable numeric values, manually flagged ambiguity, and preservation of the original OCR text after editing.

## 2026-12-14 — T2.11 — OCR review integration

- **Status** REVIEW. A manually invoked OCR run produces pending proposals through the existing loopback import API.
- **Commit** Pending review. Suggested message `feat(review): send OCR crops and edits through label review [T2.11]`.
- **Changed files** `python/src/labeldiff_ingest/{import_cli,ocr}.py`, `rust/apps/api/src/{evidence,imports,label_review,main,ocr_review,proposal,review}.rs`, `rust/crates/storage/src/{import,lib,ocr}.rs`, `rust/migrations/0011_ocr_candidates.sql`, the private label and crop routes under `web/src/routes/admin/labels`, `scripts/test_m1.py`, generated contracts, `docs/adr/0003-ocr-candidate-provenance.md`, `docs/ocr-benchmark.md`, `README.md`, and `PROGRESS.md`.
- **Flow** Python prepares proposals from declared field regions. Rust binds source images to the same source record and trade item in the import transaction, and stores raw OCR, confidence and crop references apart from the label fingerprint. Reviewers see the crop and raw text. A manual edit creates another pending revision that retains the original OCR text and the edit reason. The existing review decision records reviewer identity before publication.
- **Checks** `make check`, `make test`, `make test-m1`, the web build, and the built-web local HTTP smoke test exited 0. The fixture sent both accurate and inaccurate OCR to review, rejected an image from a different capture, checked anonymous and unrelated crop reads, verified the edit trail, and confirmed that a local model output became public only after explicit acceptance. The generated OpenAPI, JSON Schema and TypeScript contracts were inspected and passed `make contracts-check`.

## 2026-12-14 — T2.12 — Curate launch catalog

- **Status** BLOCKED on real physical captures, the real review and correction demonstration, and the 2–4 week recheck interval. The catalog query and quality and rights report are ready.
- **Commit** Pending review. Suggested message `docs(catalog): report measured M2 coverage and remaining curation [T2.12]`.
- **Changed files** `scripts/catalog-quality.sql`, `docs/quality-reports/2026-12-14.md`, `README.md`, and `PROGRESS.md`.
- **Evidence** The repeatable OFF import and read-only quality query exited 0 on disposable PostgreSQL before seeding synthetic fixtures. The import had 9 pending peanut butter items and 2 pending protein bars, covering 11 distinct active GTINs and zero open identity conflicts. Zero items were reviewed or published. Ingredients were present in 8 observations and some nutrition in 6. No physical observation dates were known. OFF remains on publication hold.
- **Milestone gate** The workload has 0 real reviewed physical items and 0 of 5 verified initial captures. The 25 + 25 launch targets remain open. The physical review and recheck cannot be measured until authorized captures and notes are available. The earlier synthetic demonstrations and repeatable OFF import are verified separately.

## 2026-12-14 — T2.08, T2.10–T2.12 follow-up — Stage the first physical capture

- **Status** One of five physical captures received and checked. One corrected peanut butter observation is pending human approval in a separate local review database.
- **Commit** Pending review. Suggested message `docs(catalog): record the first physical capture and OCR benchmark`.
- **Changed files** `docs/quality-reports/2026-12-14.md` and `PROGRESS.md`. The capture notes, proposals, benchmark and launch files are under ignored `data/`.
- **Evidence** The pack photo corrected the net quantity in the submitted notes. Verified the 14 nutrition values against the per-100-g column. PP-OCRv4 matched 14/14 and Tesseract matched 9/14 on the same private image crops. The corrected observation preserves five edit reasons and the original OCR, with the inaccurate draft rejected under the preparation audit identity.
- **Checks** Local staging and reviewer verification exited 0. The API rejected the oversized original and unauthorized image reads. Confirmed five attached images, 14 crop references, removed EXIF, a signed-in reviewer page, and absent public product and preview results. The read-only catalog query and `git diff --check` exited 0.
- **Remaining** Human approval of the pending capture, four additional initial captures, and the subset recheck after review.

## 2026-12-14 — T3.01 — Design UI shell and contracts

- **Status** REVIEW. The consumer route group has a shared responsive layout, keyboard skip link, navigation progress, and a retryable API error state. The deferred M2 capture work stays in its own review queue.
- **Commit** Pending review. Suggested message `feat(web): add the consumer catalog shell [T3.01]`.
- **Changed files** `web/src/routes/(catalog)/`, `web/src/routes/+layout.svelte`, `web/src/routes/status/`, `web/src/lib/catalog/`, `web/src/lib/server/catalog.ts` and its tests, `web/static/catalog/`, `scripts/smoke-m0.sh`, `README.md`, and `PROGRESS.md`.
- **Flow** Each server request creates a typed public client. The public transport omits credentials, rejects redirects, and bounds request time. The home page remains usable with an unavailable catalog. The generated artwork is used for category discovery, with product names and label facts read from Axum. The connectivity check now lives at `/status`.
- **Checks** `make check`, `make test`, the production web build, and built HTTP outage checks exited 0. The integration fixture checked the initial HTML and browser JavaScript for private origins and credential configuration.
- **Browser evidence** Headless Chromium checks exited 0 at 1440 × 1050 and 375 × 820. Keyboard focus reached the skip link, main content, and search in order. Home, search and detail pages fit both viewports. The home page loaded 39,047 encoded JavaScript bytes on loopback. The recorded initial loads were 58 ms on the desktop viewport and 36 ms on the mobile viewport with cache disabled and no network throttling.

## 2026-12-14 — T3.02 — Search and browse

- **Status** REVIEW. Search and category browsing use shareable queries, search aliases, evidence badges, and deterministic pages.
- **Commit** Pending review. Suggested message `feat(catalog): add indexed search and category browsing [T3.02]`.
- **Changed files** `rust/migrations/0012_catalog_search.sql`, `rust/crates/storage/src/{catalog,lib}.rs`, `rust/apps/api/src/catalog.rs`, public search and category routes, catalog components, regenerated API contracts, `scripts/test_{m1,m3}.py`, and `docs/adr/0004-consumer-catalog-reads.md`.
- **Flow** Rust expands a small list of category aliases. PostgreSQL uses full-text matching first, then a trigram fallback for longer search text. The rank and item ID form the cursor, with compatibility for the previous UUID-only cursor. Exact names are preserved in catalog identity.
- **Checks** `make test-m1` and `make test-m3` exited 0. Fixtures covered aliases, typos, no matches, category rejection, and consecutive result pages. The upgrade check applied migration 0012 after a fixture was already published and verified that the product could then be found by alias and typo. The migration ran on disposable databases.

## 2026-12-14 — T3.03 — Product details and evidence

- **Status** REVIEW. Product identity, declared nutrition and ingredients, pack quantity, and observation sources appear in initial HTML.
- **Commit** Pending review. Suggested message `feat(catalog): show product labels and approved evidence [T3.03]`.
- **Changed files** `rust/apps/api/src/catalog.rs`, `rust/crates/storage/src/catalog.rs`, the product detail and public preview routes in `web/src/routes/`, generated API contracts, `scripts/test_m3.py`, `Makefile`, `README.md`, and `PROGRESS.md`.
- **Flow** The page selects an active reviewed snapshot and offers version selection when several are available. It shows unknown values explicitly and preserves the declared unit and basis. Source records distinguish imported data from reviewed label transcriptions. Evidence links come from the approved-preview view and are served through a same-origin route.
- **Checks** `make check`, `make test`, `make test-m1`, and `make test-m3` exited 0. The latter checked metadata, nutrition and dates in HTML without JavaScript, unknown fields, invalid product versions, and denial of unapproved images. Generated contracts passed `make contracts-check`.
- **Next task after review** T3.04 — Comparison engine.

## 2026-12-14 — T3.04 — Comparison engine

- **Status** REVIEW. The public comparison API returns compatible nutrient rows and pack-level protein and cost calculations for two to four exact reviewed label versions.
- **Commit** Pending review. Suggested message `feat(catalog): calculate comparable label and pack values [T3.04]`.
- **Changed files** `rust/crates/domain/src/{comparison,label,lib,primitives}.rs`, `rust/crates/domain/tests/comparison.rs`, `rust/apps/api/src/{catalog.rs,catalog/comparison.rs}`, `rust/crates/storage/src/{catalog,lib}.rs`, the generated contracts, `scripts/test_m1.py`, and `docs/adr/0005-label-comparison-and-history.md`.
- **Flow and tradeoff** Rust verifies each item and version pair in a read-only transaction. It groups nutrients by compatible units and basis, calculates protein from the net pack quantity, and rounds the optional shopper-entered INR price per gram of protein to a paise. Missing quantity, incompatible basis, and missing price each return an explicit unknown reason. Prices are supplied with the request.
- **Checks** The focused comparison suite, `make check`, `make test`, and `make test-m1` exited 0. Fixtures verified 350 g and 1 kg pack calculations, zero protein, missing price, incompatible bases, and rejected duplicate selections, malformed prices, and cross-item version IDs. OpenAPI and TypeScript contracts were reviewed and passed `make contracts-check` within `make check`.

## 2026-12-14 — T3.05 — Comparison UI

- **Status** REVIEW. Consumers can search for published items, choose reviewed labels, and view side-by-side comparisons with provenance and explicit unknown values.
- **Commit** Pending review. Suggested message `feat(web): compare exact reviewed label versions [T3.05]`.
- **Changed files** `web/src/routes/(catalog)/compare/`, the catalog layout and product detail page, `web/src/lib/catalog/{selection,label-display}.ts`, `scripts/test_m3.py`, and `README.md`.
- **Flow and tradeoff** The browser sends selected item and version IDs and optional prices in the URL. SvelteKit calls Rust for comparison values and renders them in the initial HTML. Two columns of labels fit the tested mobile viewport and wider selections can scroll within the table.
- **Checks** `make check`, `make test`, the production web build, and `make test-m3` exited 0. A local headless Chromium run exited 0 for the product-to-comparison flow, search and exact label selection, price submission, and a reload at 375 px with the selected versions, result, and unknown values retained.

## 2026-12-14 — T3.06 — History and neutral diffs

- **Status** REVIEW. The history page shows the first observed date, active and earlier labels, and material changes between two reviewed versions of the same trade item.
- **Commit** Pending review. Suggested message `feat(catalog): show reviewed label history and neutral diffs [T3.06]`.
- **Changed files** `rust/apps/api/src/{catalog.rs,catalog/history.rs}`, `rust/crates/storage/src/catalog.rs`, the product detail and history routes, the generated contracts, `scripts/test_{m1,m3}.py`, `README.md`, and `docs/adr/0005-label-comparison-and-history.md`.
- **Flow and tradeoff** PostgreSQL returns the earliest dated publishable observation for a version and flags undated evidence. Rust reuses the material diff and checks reviewed correction links or coexistence. The consumer view explains that earlier versions and transitions can be missing. Separate trade item IDs keep separate histories, including after a barcode reassignment.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m3`, and `git diff --check` exited 0. Synthetic fixtures verified earliest observation dates, India calendar date conversion, undated evidence, corrections, coexistence, and rejection of cross-item and identical version comparisons. Headless Chromium rendered the correction and first-observed date at 375 px without page overflow.
- **Next task after review** T3.07 — Barcode scan and manual fallback.

## 2026-12-14 — T3.07 — Barcode scan and manual fallback

- **Status** REVIEW. The scan route accepts camera scans and manually entered barcodes, with separate messages for invalid codes, no published match, and an identity dispute.
- **Commit** Pending review. Suggested message `feat(web): add barcode scanning and manual lookup [T3.07]`.
- **Changed files** `web/src/routes/(catalog)/scan/`, the catalog layout, `web/src/lib/catalog/barcode-reader.ts`, the web package manifest and lockfile, `scripts/test_m3.py`, `web/src/e2e/m3.spec.ts`, `Makefile`, and `README.md`.
- **Flow and tradeoff** The browser loads ZXing on camera start and sends decoded digits through the same form as manual entry. Axum checks the GTIN and resolves the published trade item. Permission denial moves focus to manual entry. The browser stops camera tracks on a match, cancel or navigation. The browser suite uses a synthetic media stream and an emulated 375 px mobile viewport.
- **Checks** `make check`, `make test-m3`, and `make test-m3-e2e` exited 0. Verified a published barcode, bad check digit, unpublished no-match, EAN-13 decoding from image frames, media stream shutdown, and manual lookup after camera denial. Physical handset verification is pending in T3.09.

## 2026-12-14 — T3.08 — Contribution and correction flow

- **Status** REVIEW. Consumers can submit a label for a published product, report an exact reviewed version, attach private panel photos, and check the status in My contributions.
- **Commit** Pending review. Suggested message `feat(catalog): queue owner-scoped label contributions for review [T3.08]`.
- **Changed files** `rust/migrations/0013_consumer_contributions.sql`, `rust/apps/api/src/{consumer_session,contribution,contracts,evidence,label_review,main}.rs`, `rust/crates/storage/src/{contribution,evidence,label,label_review,lib,review}.rs`, generated OpenAPI and TypeScript contracts, `web/src/routes/(catalog)/contributions/`, the catalog layout and product detail page, `web/src/routes/admin/labels/[id]/+page.svelte`, `web/src/lib/{catalog/contributions,server/consumer}.ts`, `web/src/e2e/m3.spec.ts`, `scripts/test_{m1,m3}.py`, `Makefile`, `README.md`, and `docs/adr/0006-consumer-contributions.md`.
- **Flow and tradeoff** Axum exchanges a generated account key for an eight-hour session and stores the account key hash. A submission appends explicit consent, a pending observation and any proposed label claims in one transaction. Reviewers use the existing inbox. Owner-scoped uploads reuse sanitized image storage and remain private after review. The form captures pack quantity and ordered ingredients as structured claims and other corrections as private notes. Accounts persist across API restarts and active sessions expire.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m3`, `make test-m3-e2e`, and `git diff --check` exited 0. Fixtures rejected cross-account reads and uploads, missing consent and mutation headers, mismatched item versions, conflicting retries, and a public-preview attempt after correction. They verified status updates, sign-out and sign-in, and a mobile search-to-correction flow with a private upload. The generated contracts were reviewed and passed `make contracts-check`.

## 2026-12-14 — T3.09 — Consumer usability test

- **Status** BLOCKED on five to ten participant sessions using real products and a physical handset check. There are zero recorded participant sessions and no physical-device test result.
- **Commit** Pending review. Suggested message `docs(catalog): prepare the M3 usability study and record the exit checks [T3.09]`.
- **Changed files** `docs/m3-usability-test.md`, `README.md`, and `PROGRESS.md`.
- **Evidence** Three Chromium Playwright tests on the disposable catalog cover the automated M3 gate, including search, comparison, evidence, history, correction submission, and scanning. The protocol records tasks, anonymized outcomes, missing data, friction, and physical-device checks for the pending study. Participant findings and any follow-up fixes require those sessions.

## 2026-12-14 — T4.01 — Requirement schema and taxonomy

- **Status** REVIEW. PurchaseSpec v1 validates bounded hard requirements for peanut butter and protein bars, using a closed set of fields, operators, values, units, and price contexts.
- **Commit** Pending review. Suggested message `feat(spec): validate typed requirements and ingredient terms [T4.01]`.
- **Changed files** `rust/crates/domain/src/{lib,purchase_spec}.rs`, `rust/crates/domain/src/purchase_spec/taxonomy.rs`, `rust/crates/domain/tests/purchase_spec.rs`, `rust/apps/api/src/{main,pricing_commands}.rs`, `contracts/fixtures/purchase-spec-v1.json`, `README.md`, and `docs/adr/0007-purchase-spec-and-price-observations.md`.
- **Flow and tradeoff** Rust validates the category, field-specific operator and value, unique requirement IDs, and budget context. Ingredient taxonomy v1 looks up exact aliases after case and whitespace normalization. A complete reviewed list with unclassified entries can still yield unknown. `validate-spec` exposes the validated JSON format for local testing.
- **Checks** The focused domain suite, `make check`, `make test`, and `make test-m4` exited 0. Invalid field, operator, type, range, category, schema version, and location or currency context are rejected. The sample spec normalizes on the local CLI and the existing generated contracts pass their check.

## 2026-12-14 — T4.02 — Pure tri-state evaluator

- **Status** REVIEW. Rust evaluates each requirement and combines per-version results. Item-level outcomes account for every plausible label version.
- **Commit** Pending review. Suggested message `feat(spec): evaluate reviewed labels with tri-state results [T4.02]`.
- **Changed files** `rust/crates/domain/src/purchase_spec/{evaluator,taxonomy}.rs`, `rust/crates/domain/src/purchase_spec.rs`, `rust/crates/domain/tests/purchase_spec.rs`, and `docs/adr/0007-purchase-spec-and-price-observations.md`.
- **Flow and tradeoff** Per-rule results carry a reason and available claim and observation IDs. A confirmed mismatch wins within a label version. An item receives a confirmed outcome when all plausible versions agree. Source assertions, incompatible bases, incomplete panels, and ambiguous ingredients have explicit unknown reasons. Budget rules return `price_evidence_required` for T4.04.
- **Checks** The golden matrix and competing-version checks in `make test-m4` exited 0. They cover all-match, mismatch plus unknown, missing and weak evidence, incomplete and ambiguous ingredient declarations, incompatible basis, and conflicting active labels.

## 2026-12-14 — T4.03 — Price observation and listing mapping

- **Status** REVIEW. Local Rust capture records observations by retailer, listing, location, time, source and price kind. The sale-price view requires a verified mapping to the exact trade item.
- **Commit** Pending review. Suggested message `feat(pricing): store contextual price observations and safe listings [T4.03]`.
- **Changed files** `rust/migrations/0014_price_observations.sql`, `rust/crates/domain/src/{pricing,primitives,lib}.rs`, `rust/crates/storage/src/{pricing,catalog,lib}.rs`, `rust/apps/api/src/{main,pricing_commands}.rs`, `contracts/fixtures/price-observation.json`, `scripts/test_m4_prices.py`, `Makefile`, `README.md`, and `docs/adr/0007-purchase-spec-and-price-observations.md`.
- **Flow and tradeoff** `record-price` validates a single local observation and maps a supplied GTIN through published identity inside the write transaction. The source record key makes replay safe. Conflicting GTIN or pack evidence holds a listing out of the sale-price view. GTIN reassignment leaves historical observations with their captured items. MRP, availability, and promotion conditions remain available for their respective uses.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m3`, `make test-m4`, and `git diff --check` exited 0. Migration 0014 ran on disposable PostgreSQL. The fixture verified separate retailer and city prices, timestamps, conditional and unavailable sales, MRP exclusion, concurrent replay, invalid data, and disputed or reassigned barcode handling. The fixture uses synthetic records.
- **Next task after review** T4.04 — Unit-price evaluator.

## 2026-12-14 — T4.04 — Unit-price evaluator

- **Status** REVIEW. A budget rule uses exact reviewed pack weight and the cheapest eligible observed sale at the requested location. The result includes the offer context and price evidence.
- **Commit** Pending review. Suggested message `feat(spec): evaluate exact unit prices in the requested context [T4.04]`.
- **Changed files** `rust/crates/domain/src/purchase_spec/{evaluator,unit_price}.rs`, `rust/crates/domain/src/purchase_spec.rs`, `rust/crates/domain/tests/{unit_price,purchase_spec}.rs`, and `docs/adr/0008-purchase-spec-preview.md`.
- **Flow and tradeoff** Rust compares integer paise against the exact gram quantity with an inclusive budget boundary. The latest sale at each listing and location determines its state. Stale, future, unavailable, conditionally priced, and incompatible observations cannot serve as eligible offers. Displayed unit rates round to paise after evaluation.
- **Checks** The unit-price tests in `make test` and `make test-m4` exited 0. They covered 350 g at ₹175 and at ₹175.01, fractional weights that round to the same display value, multipacks, kg conversion, volume-only and missing quantities, freshness boundaries, and promotion or availability changes.

## 2026-12-14 — T4.05 — Preview API

- **Status** REVIEW. The public preview returns a bounded catalog page with per-version rule results, reviewed claim references, and price context.
- **Commit** Pending review. Suggested message `feat(api): preview PurchaseSpec against bounded catalog pages [T4.05]`.
- **Changed files** `rust/apps/api/src/catalog.rs`, `rust/apps/api/src/catalog/spec_preview.rs`, `rust/crates/storage/src/{catalog,lib,spec_preview}.rs`, schema metadata in the Rust domain, Cargo manifests and lockfile, generated OpenAPI and TypeScript contracts, `scripts/test_m4_preview.py`, `README.md`, and `docs/adr/0008-purchase-spec-preview.md`.
- **Flow and tradeoff** Axum validates a typed spec and category cursor before reading PostgreSQL. The read-only transaction batches candidate items, active versions with claim provenance, and current listings. The API caps each page at sixteen items. It reports unknown if the relevant eight-version or sixteen-listing limits are exceeded.
- **Checks** `make check`, `make test-m4`, `make test-m1`, `make test-m3`, and `git diff --check` exited 0. The disposable fixture checked all three result states, enforced request and page limits, rejected invalid inputs, and verified stable pagination and public evidence boundaries. A direct curl request reproduced match, mismatch, and unknown. The generated contracts were reviewed and passed `make contracts-check`.

## 2026-12-14 — T4.06 — Typed specification editor

- **Status** REVIEW. The editor at `/specs` supports both categories and shows the server’s rule explanations and links to the reviewed label versions.
- **Commit** Pending review. Suggested message `feat(web): add the typed PurchaseSpec editor [T4.06]`.
- **Changed files** `web/src/routes/(catalog)/specs/`, the catalog layout, `web/src/lib/catalog/spec-display.ts`, `web/src/e2e/spec-preview.spec.ts`, `scripts/test_{m3,m4_preview}.py`, `Makefile`, and `README.md`.
- **Flow and tradeoff** The form sends typed requirements through the SvelteKit server. Rust evaluates the rules. The page renders the result and formats units, rounded unit prices, location, and observation age. The controls expose texture for peanut butter and keep the protein, ingredient, and budget fields available for both categories.
- **Checks** `make check`, `make test`, `make test-m4`, and `make test-m4-e2e` exited 0. Tests covered initial HTML, rejected out-of-range input, and changes to budget, protein and category in Chromium at 375 px. They also verified exact label links and stale-price explanations.
- **Next task after review** T4.07 — User accounts and ownership.

## 2026-12-14 — T4.07 — User accounts and ownership

- **Status** REVIEW. One local consumer sign-in covers contributions, saved specifications, and watchlists.
- **Commit** Pending review. Suggested message `feat(account): scope saved specifications and watchlists to the owner [T4.07]`.
- **Changed files** `rust/apps/api/src/{consumer_session,contribution,main,saved_specs}.rs`, `rust/crates/storage/src/{saved_specs,watchlist}.rs`, `rust/migrations/0015_saved_purchase_specs.sql`, the SvelteKit consumer transport and sign-in routes, generated contracts, `scripts/test_m4_saved.py`, and `docs/adr/0009-saved-specifications-and-watchlists.md`.
- **Flow** Private routes share the consumer session and keep reviewer credentials separate. Axum derives the owner from the session, requires the mutation header, and scopes storage reads and writes to that account. SvelteKit checks the form origin and sets private cache headers. Signing out revokes the shared session.
- **Checks** `make check`, `make test-m4`, and `make test-m3-e2e` exited 0. Two accounts exercised private reads and writes, hostile form origins, missing mutation headers, reviewer/consumer isolation, and sign-out revocation. The existing contribution flow passed with the shared session.

## 2026-12-14 — T4.08 — Save and revise specifications

- **Status** REVIEW. Owners can preview, save, edit, and delete specs. Each saved revision retains the exact server evaluation and its evidence.
- **Commit** Pending review. Suggested message `feat(spec): persist immutable revisions and their evaluations [T4.08]`.
- **Changed files** `rust/migrations/0015_saved_purchase_specs.sql`, `rust/crates/storage/src/saved_specs.rs`, `rust/apps/api/src/{saved_specs,contracts,catalog}.rs`, `rust/apps/api/src/catalog/spec_preview.rs`, the spec editor and detail routes, the shared spec form and result components, generated contracts, `scripts/test_m4_saved.py`, and `docs/adr/0009-saved-specifications-and-watchlists.md`.
- **Flow and tradeoff** Saving runs the existing evaluator on a bounded catalog snapshot and commits the revision and its initial results together. A submission key replays the original save. An edit checks its base revision under a row lock. The delete action retires the saved spec and clears monitoring eligibility. The account can open results by exact revision and evaluation ID while the spec is active.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m4`, and `make test-m4-e2e` exited 0. Migration 0015 ran on disposable PostgreSQL. Fixtures verified original results after a newer price, evaluation replay, concurrent revision conflicts, retained history, and disabled monitoring after deletion. OpenAPI and TypeScript contracts were reviewed and passed `make contracts-check`.

## 2026-12-14 — T4.09 — Watchlist and saved results

- **Status** REVIEW. The watchlist shows saved specs and products, historical match explanations, evaluation times, and stale price evidence.
- **Commit** Pending review. Suggested message `feat(web): show private watchlists and saved match evidence [T4.09]`.
- **Changed files** `rust/crates/storage/src/watchlist.rs`, `rust/apps/api/src/saved_specs.rs`, the watchlist, product, and saved-spec routes, `web/src/lib/catalog/SpecResult.svelte`, `web/src/e2e/saved-specs.spec.ts`, `scripts/test_m4_saved.py`, `Makefile`, `README.md`, and `docs/adr/0009-saved-specifications-and-watchlists.md`.
- **Flow and tradeoff** The watchlist looks up visible results for watched trade items across the current revisions of the owner’s specs. Saved evaluations cover the first twelve candidates and label the outcome as historical. A result marks price evidence as stale once its recorded freshness window has expired. Manual reevaluation records a new run against the current revision.
- **Checks** `make test-m4-e2e` exited 0. Chromium verified typed preview, save, revision, historical results, reevaluation, stale prices, watch and remove, deletion, owner isolation, and session revocation at 375 px. The synthetic catalog also verified that ambiguous labels and stale prices stay unknown in current evaluations.
- **Next task after review** T5.01 — Transactional outbox.

## 2026-12-15 — T5.01 — Transactional outbox

- **Status** REVIEW. Migration 0016 records label acceptance and correction, identity review, price observation, and spec revision events when their canonical transactions commit.
- **Changed files** `rust/migrations/0016_purchase_spec_worker.sql`, `rust/crates/storage/src/reevaluation.rs`, and `docs/adr/0010-event-driven-spec-reevaluation.md`.
- **Flow** The outbox stores canonical IDs. The worker creates a unique dispatch job and marks the event dispatched in one statement. Capture begins with writes after the migration.
- **Checks** `make test-m5` exited 0. The fixture saw the event inside the write transaction, then verified that rollback removed both the review and the event. Committed events survived a separate connection, and API and dispatch replays kept the same logical records.

## 2026-12-15 — T5.02 — PostgreSQL job worker

- **Status** REVIEW. `make worker` runs one job at a time per process. Jobs use 30-second leases, attempt counters, bounded backoff, and a dead-letter status after five attempts. Results and child jobs commit only under the active lease.
- **Changed files** `rust/apps/api/src/{main,worker}.rs`, `rust/apps/api/Cargo.toml`, `rust/crates/storage/src/{lib,reevaluation}.rs`, migration 0016, `scripts/test_m5_worker.py`, `Makefile`, and `README.md`.
- **Checks** `make test-m5` exited 0. Two workers held distinct leases, a killed process left recoverable work, and recovery produced one result. The fixture advanced the dead worker's lease deadline and verified backoff and dead-letter behavior for failed writes and an expired final lease.

## 2026-12-15 — T5.03 — Incremental spec reevaluation

- **Status** REVIEW. Dispatch targets current specs by item and category. Price events further limit work to budget rules in the affected market and location. The worker verifies the exact revision under a lock before recording a result.
- **Changed files** `rust/apps/api/src/catalog/spec_preview.rs`, `rust/apps/api/src/saved_specs.rs`, `rust/crates/storage/src/{reevaluation,saved_specs,watchlist}.rs`, and the worker fixture and ADR.
- **Flow and tradeoff** The worker evaluates one published item with the existing matcher. A spec revision fans out to the products in that category using one SQL insert. The watchlist can open the latest eligible incremental result while the saved-spec page defaults to its manual run. Prior revisions retain their evidence.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m4`, `make test-m5`, and `git diff --check` exited 0. The worker fixture verified targeted acceptance and correction, scoped price invalidation, paused and deleted spec exclusion, and a revision committed while an earlier job waited to save.
- **Commit** Pending review. Suggested message `feat(worker): reevaluate saved specs from catalog events [T5.01–T5.03]`.
- **Next task after review** T5.04 — Match transition logic.

## 2026-12-15 — T5.04 — Match transition logic

- **Status** REVIEW. The worker compares successive results for the same spec revision and trade item. The first evaluation establishes a baseline. A change records outcome, observed budget crossing, and publication correction or withdrawal as applicable.
- **Changed files** `rust/migrations/0017_spec_notifications.sql`, `rust/crates/storage/src/{notifications,reevaluation}.rs`, `scripts/test_m5_notifications.py`, and `docs/adr/0011-spec-notifications-and-freshness.md`.
- **Flow** Result persistence, transition insertion, and lease completion share one transaction. A unique evaluation pair prevents duplicate notices. The spec lock and evaluation times prevent superseded revisions and older snapshots from emitting current changes.
- **Checks** `make test-m5` exited 0. It verified a quiet baseline, a match gained, a lost match accompanied by an observed price crossing, an unchanged outcome after replay, and a correction with a new evidence record.

## 2026-12-15 — T5.05 — Time-based freshness

- **Status** REVIEW. The worker persists deadlines for evaluated items. A check becomes due when its price expires or after 24 hours, whichever comes first.
- **Changed files** Migration 0017, `rust/apps/api/src/{catalog/spec_preview,worker}.rs`, `rust/crates/storage/src/{reevaluation,saved_specs}.rs`, and the notification fixture and ADR.
- **Flow and tradeoff** The poller locks up to 32 due rows and atomically queues jobs and advances their deadlines. Workers recalculate from current evidence. The existing monitoring flag gates scheduling for a paused spec, and enabling it again makes overdue checks eligible. Superseded and deleted specs are excluded.
- **Checks** `make test-m5` exited 0. An explicit worker clock checked the exact age boundary, paused and resumed work, and a single transition to unknown with a stale price explanation and the original observation date.

## 2026-12-15 — T5.06 — In-app notification inbox

- **Status** REVIEW. `/notifications` shows changes, dates, and evidence links to exact evaluations, with a persistent read state.
- **Changed files** `rust/apps/api/src/{main,consumer_session,contracts,notifications}.rs`, `rust/crates/storage/src/{lib,notifications}.rs`, `web/src/routes/(catalog)/notifications/`, the catalog layout and sign-in routes, generated OpenAPI and TypeScript contracts, the notification fixture, `Makefile`, and `README.md`.
- **Flow** The SvelteKit page uses the existing private consumer session and same-origin form handling. Rust scopes list and mark-read to the owner and applies current publication rules before exposing evidence. A withdrawn result has a clear status and its evidence link is withheld.
- **Checks** `make check`, `make test`, `make test-m4`, `make test-m5`, and `git diff --check` exited 0. The fixture checked private cache headers, another account, rejected cross-origin writes, read replay, and evidence redaction after a publication hold. Generated contracts were reviewed and passed `make contracts-check`.
- **Commit** Pending review. Suggested message `feat(spec): add freshness checks and a private notification inbox [T5.04–T5.06]`.

## 2026-12-15 — T5.07 — Natural-language PurchaseSpec

- **Status** REVIEW. The signed-in draft action uses a strict output schema and returns editable rules. The existing typed form handles preview and save.
- **Changed files** `rust/apps/api/src/{spec_draft,integrations,consumer_session,contracts}.rs`, `rust/crates/storage/src/lib.rs`, migration 0018, the SvelteKit spec editor and consumer client, generated API contracts, `.env.example`, and the integration fixture.
- **Flow and tradeoff** Rust validates the model output, exact supporting quotes, and explicit numeric units. It rejects unaccounted numeric constraints. Drafting uses fixed hourly quotas and a bounded provider request. The two provider adapters use the already packaged curl executable for HTTPS. User descriptions and provider keys pass through stdin. The typed form remains available when the provider is disabled, times out, or rejects the request.
- **Checks** `make test-m5` exited 0. A loopback mock exercised valid output, unknown units, an unexpected SQL-shaped field, omitted budget information, timeout, quota, disabled mode, and editable web preview. The fixture verified that drafting leaves saved specs untouched. Generated contracts were reviewed and `make contracts-check` exited 0.

## 2026-12-15 — T5.08 — Optional email digest

- **Status** REVIEW. Accounts can opt in on the notifications page and unsubscribe from a digest link. The worker schedules and records one delivery per eligible 24-hour window.
- **Changed files** `rust/apps/api/src/{digest,integrations,worker}.rs`, `rust/crates/storage/src/digest.rs`, migration 0018, the notification settings and unsubscribe routes, generated contracts, and the integration fixture.
- **Flow and tradeoff** Settings revisions fence queued jobs. The ledger caps retries and reuses the delivery ID as a Resend idempotency key. Ambiguous transport failures or abandoned send leases are retained for reconciliation. The email contains a generic subject and links back to the account.
- **Checks** `make test-m5` exited 0. The fixture exercised disabled accounts, a local log sink, the same delivery key after a simulated rate limit, an abandoned lease, and idempotent unsubscribe through the web and API. Delivery was verified with synthetic addresses and a loopback provider.

## 2026-12-15 — T5.09 — Optional automated OCR jobs

- **Status** DEFERRED under the plan's measurement requirement. The benchmark records OCR accuracy and runtime on synthetic crops and lists human review time as unmeasured. There is no measured manual review throughput bottleneck. The local candidate and review flow passed the M1/OCR fixture. [Benchmark results](docs/quality-reports/2026-12-14.md#ocr-on-eight-synthetic-crops)

## 2026-12-15 — T5.10 — Authorized price refresh

- **Status** REVIEW. The local `import-receipts` and `receipt-status` commands support permissioned, user-supplied receipt observations.
- **Changed files** `rust/apps/api/src/{main,pricing_commands}.rs`, `rust/crates/storage/src/pricing.rs`, migration 0018, `docs/source-rights.md`, `README.md`, and the integration fixture.
- **Flow and tradeoff** Each source uses one opaque rights reference. A byte and row limit, one-minute backoff, and content cache bound repeat work. Normalized records use the existing price writer, including the mapping and outbox transaction. A failed batch preserves the previous successful sync and reports an error. Polling the catalog uses observed times and applies the existing freshness window.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m4`, `make test-m5`, and `git diff --check` exited 0. The receipt fixture verified source-kind and rights rejection, throttling, replay, and complete rollback of a conflicting batch. A successful receipt created one match transition after replay, and the existing worker recovery and stale-price fixtures passed. Migration 0018 ran on disposable PostgreSQL.
- **Commit** Pending review. Suggested message `feat(m5): add assisted specs, email digests, and receipt imports`.

## 2026-12-15 — T6.01 — Data quality benchmark

- **Status** Real-catalog acceptance blocked by the published sample size. The aggregate query on a read-only temporary copy found zero published items and one corrected physical observation pending review. The older held OFF baseline remains distinct.
- **Changed files** `docs/quality-reports/2026-12-15.md`, `scripts/test_m6.py`, and `Makefile`.
- **Checks** `scripts/catalog-quality.sql` exited 0 on the temporary read-only copy. `make test-m6` scored 12 reviewed synthetic examples, six exact fields with zero errors, and two expected confirmed matches with no false positives. It logged nine distinct unknown reasons. Published real-field accuracy and matching precision remain unmeasurable with zero eligible rows.

## 2026-12-15 — T6.02 — Rights and privacy release gate

- **Status** REVIEW. The application enforces the technical gate. Beta release still requires source sign-off, retention and purge policy, and export handling.
- **Changed files** Migration 0019, canonical storage modules for review, import, pricing, accounts, and evidence, the consumer account API and watchlist, generated API contracts, `docs/source-rights.md`, and `docs/release-privacy.md`.
- **Flow and tradeoff** New unregistered sources start on hold. Held evidence cannot drive a public result or override eligible barcode and sale evidence. Deletion clears credentials, removes private account records and revokes every session. It also withdraws contributions and prevents review or public access to them. Canonical provenance and inaccessible files remain subject to the documented retention decision.
- **Checks** `make test-m6` exited 0. It verified held data and conflicts stay out of public matching, simultaneous sessions become invalid after deletion, another owner retains access to their own data, and a withdrawn contribution loses public and reviewer access.

## 2026-12-15 — T6.03 — Security and abuse checks

- **Status** REVIEW. The public API surface omits private routes and the web app defaults to hiding all reviewer routes. Added authentication quotas, pre-buffer upload concurrency limits, and application-only trace targets.
- **Changed files** `rust/apps/api/src/{consumer_session,contribution,evidence,main,review}.rs`, `web/src/{env,hooks.server}.ts`, the catalog layout, `scripts/test_m6.py`, `.github/workflows/ci.yml`, and `docs/security-review.md`.
- **Checks** `make check`, `make test`, `make test-m1`, `make test-m3`, `make test-m4`, `make test-m5`, `make test-m6`, and `git diff --check` exited 0. The negative checks covered cross-owner, reviewer and machine boundaries, missing mutation headers, oversized images, auth quota, and credential-safe trace logging. Generated contracts passed `make contracts-check` and were reviewed.
- **Dependency scan** OSV Scanner 2.7.1 exited 1 for the informational, unpatched `chrono` maintenance advisory. It scanned all three resolved lockfiles offline and reported no vulnerability findings. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
- **Commit** Pending review. Suggested message `feat(beta): add quality checks and enforce privacy release gates [T6.01–T6.03]`.

## 2026-12-15 — T6.04 — Backup and restore

- **Status** REVIEW. An `age` archive pairs a PostgreSQL custom dump with the evidence originals and previews referenced by the database. The runbook records capture quiescence, private object-store handling, retention windows and recovery failure cases.
- **Changed files** `scripts/backup.py`, `scripts/test_operations.py`, `docs/backup-restore.md`, `flake.nix`, and `Makefile`.
- **Flow and tradeoff** Capture verifies content-addressed objects and publishes the encrypted archive atomically. Restore authenticates the ciphertext, checks the manifest, requires an empty database and a new evidence directory, and uses a single PostgreSQL transaction. The exercise used isolated local storage. Hosted retention setup and a representative recovery-time measurement remain release operations.
- **Checks** `make test-operations` and `make test-operations-e2e` exited 0. The drill restored one product, two observations, two evidence links, two physical files, and one saved spec. Both the public preview and authenticated private image matched the originals over HTTPS. Missing evidence, a wrong identity, truncated ciphertext, and a nonempty target were rejected.

## 2026-12-15 — T6.05 — Deployment and observability

- **Status** REVIEW for disposable TLS staging. Hosted staging requires an approved host, access boundary, TLS material, and release catalog.
- **Changed files** `infra/Caddyfile`, `scripts/staging.py`, `rust/apps/api/src/{main,ops,consumer_session}.rs`, `rust/crates/storage/src/lib.rs`, the unsubscribe route, browser fixture, CI workflow, `.env.example`, and `docs/staging.md`.
- **Flow and tradeoff** The launcher runs one API, worker, and Node server behind Caddy. Staging enables Secure consumer sessions and keeps reviewer, import, and operator metrics off the gateway. Readiness requires the binary's exact migration history. Loopback metrics summarize HTTP error classes and queue and digest state. The runbook restores an older matching release into a separate target when migrations have changed.
- **Checks** The TLS fixture verified SSR, Secure cookie sign-in, same-origin browser API calls, private-cache isolation, blocked prefixes, worker drainage, and credential-safe logs. The readiness probe rejected an empty database. Browser testing caught a referrer policy that interfered with same-origin form submission. The origin-only policy passed the browser drill. `make check`, `make test`, `make test-m1`, `make test-m5`, `make test-m6`, and `git diff --check` exited 0.

## 2026-12-15 — T6.06 — Private beta

- **Status** BLOCKED on the published catalog and privacy release gates, an approved hosted environment, and consented recruitment. Actual enrollment is zero and there are zero observation weeks. No live outcomes can be reported.
- **Changed files** `docs/private-beta.md`, `scripts/beta_report.py`, and `scripts/test_beta_report.py`.
- **Flow** The protocol defines the 20–30 person target, opt-in diary, privacy limits, weekly return and usefulness denominators, and how to prioritize defects. The local summary distinguishes missing follow-ups from reported inactivity and omits incomplete weeks.
- **Checks** `python3 scripts/test_beta_report.py` exited 0. Synthetic input tested return, usefulness, missing and partial weeks, duplicate entries, and inconsistent counts. Empty intake produced zero consented participants and no week totals.
- **Commit** Pending review. Suggested message `feat(ops): add encrypted recovery, TLS staging, and beta reporting [T6.04–T6.06]`.

## 2026-12-15 — T6.07 — Cost and commercial discovery

- **Status** Local operating baseline and interview materials ready for review. Live economics and commercial acceptance remain open. Researched ten candidate organizations. Actual contact attempts and conversations are both zero.
- **Changed files** `scripts/measure_m6.py`, `Makefile`, `README.md`, and `docs/commercial-discovery.md`.
- **Evidence and limits** The disposable baseline measured 20 warmed requests per endpoint, with medians of 1.92 ms for lookup and 14.32 ms for spec preview. One synthetic receipt reached the inbox in 119.96 ms. An exact replay left one notification. The synthetic encrypted backup used 186,011 bytes. The one private capture occupies 30,138,625 bytes locally. Verified records per hour, actual hosted costs, and human support and refresh effort remain unmeasured.
- **Flow** `make measure-m6` runs the existing synthetic catalog and receipt paths with provider calls disabled, then measures encrypted backup creation in temporary storage. The discovery guide defines the staff and invoice measures, interview questions, and outreach evidence log. The measurement utility adds no runtime dependency.
- **Checks** `make measure-m6`, `make check`, `make test`, focused Ruff, and `python3 scripts/test_beta_report.py` exited 0. Replaying the same observation confirmed that the worker did not create a second notification.

## 2026-12-15 — T6.08 — Go/pivot decision

- **Status** Written decision ready for review. Refine the core with the first approved peanut butter slice and pause commercial development. The M6 release gate remains open.
- **Changed files** `docs/m6-decision.md` and `README.md`.
- **Evidence and next milestone** No approved public real records, consented beta participants, or completed diary weeks. Source permissions, privacy procedures, and hosted staging are pending. An approved slice with independent review and timed verification comes before recruiting the existing 20–30 person beta cohort. The decision records the tradeoff between limited search coverage and the smaller initial review burden.
- **Checks** `make test-m6` passed inside the combined run. `make test-operations` exited 2 initially because `openssl` was missing from the shell. After adding it to the path, the target exited 0 and verified encrypted restore, HTTPS staging, private-cache isolation, and queue metrics. Local documentation links and `git diff --check` passed.
- **Commit** Pending review. Suggested message `feat(m6): measure operating costs and record the beta decision [T6.07–T6.08]`.

## 2026-12-16 — T2.04 follow-up — Load Open Food Facts into the local review queue

- **Status** Imported the previously downloaded launch-category proposals into the localhost review database used for the Sundrop capture.
- **Evidence** The import recorded 11 observations, with zero duplicates, rejections, or quarantines. The authenticated review endpoint returned all 11 held candidates, nine peanut butters and two protein bars. The public catalog still contained one approved product, Sundrop.
- **Local data** The importer wrote its replay checkpoint under `data/physical-review-run/off-import`. Open Food Facts publication clearance remains pending.
- **Commit** Suggested message `docs(ingest): record local Open Food Facts review import [T2.04]`.

## 2026-12-16 — T6.02 follow-up — Clear Open Food Facts for local review

- **Status** Recorded private-use clearance for the 11 imported product records in the isolated localhost review copy. The decision covers product facts and records the source attribution and licenses. Hosted use remains subject to the release gate.
- **Evidence** The guarded update verified the local database path, the 11 pending source assertions, and zero attached Open Food Facts photos. After the update, all 11 review pages rendered an enabled Approve button. The public catalog still contained one product because approval decisions are separate.
- **Local data** The clearance is recorded under `data/physical-review-run/open-food-facts-clearance.md`.
- **Commit** Suggested message `docs(beta): record private Open Food Facts review clearance [T6.02]`.
