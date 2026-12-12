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
