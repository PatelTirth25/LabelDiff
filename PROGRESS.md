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
