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
