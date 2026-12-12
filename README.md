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

The development toolchain is defined in [flake.nix](flake.nix) and pinned in [flake.lock](flake.lock). The next task after T0.02 review is **T0.03 — Run local PostgreSQL**.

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

`flake.lock` pins the package set used to build the development shell. Cargo, uv and pnpm dependency locks will be written when their respective projects are initialized.
