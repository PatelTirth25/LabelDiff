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
