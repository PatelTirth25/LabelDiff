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

The development toolchain is pinned in [flake.lock](flake.lock). Local PostgreSQL runs through [Docker Compose](infra/compose.yaml), and the [Rust workspace](rust/Cargo.toml) provides the Axum health endpoint. The next task after T0.04 review is **T0.05 — Connect SQLx and readiness**.

- [BUILD_PLAN.md](BUILD_PLAN.md) defines the architecture, milestone order, and acceptance checks.
- [AGENTS.md](AGENTS.md) describes how to work on one task at a time.
- [PROGRESS.md](PROGRESS.md) records task status and verification evidence.
- [.env.example](.env.example) lists planned local settings. Keep actual environment values in `.env` and downloads and private evidence under `data/`. Git ignores those local paths.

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

`flake.lock` pins the development toolchain, and `rust/Cargo.lock` pins Rust dependencies. The uv and pnpm lockfiles will be written when their projects are initialized.

## Local API

From the repository root, enter your development shell and run `make api`. The API listens on `127.0.0.1:8080` by default. Set `API_BIND_ADDR` in the process environment to use a different IP address and port. `RUST_LOG` controls tracing and defaults to `info`.

In a second terminal, check the health endpoint and an unknown route.

```sh
curl -i http://127.0.0.1:8080/healthz
curl -i http://127.0.0.1:8080/missing
```

Tokio listens for connections. Axum routes `GET /healthz` to an async handler that returns `200 OK` with `{"status":"ok"}`. Unknown routes return `404 Not Found`. The health check reports HTTP process liveness and runs independently of PostgreSQL.

Run the Rust tests with `cargo test --locked --workspace --manifest-path rust/Cargo.toml` from the repository root.

## Local PostgreSQL

With Docker running and the Compose plugin installed, run these commands from the repository root. `make infra-up` waits for the development container's `pg_isready` health check. The credentials below are public defaults for local development and testing. Both ports bind to `127.0.0.1`.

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
