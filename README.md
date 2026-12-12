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

The repository currently contains the project plan and setup documentation. Local runtime setup begins with **T0.02 — Pin development tools** after T0.01 is reviewed. T0.02 will define a Nix development shell and document a non-Nix setup.

- [BUILD_PLAN.md](BUILD_PLAN.md) defines the architecture, milestone order, and acceptance checks.
- [AGENTS.md](AGENTS.md) describes how to work on one task at a time.
- [PROGRESS.md](PROGRESS.md) records task status and verification evidence.
- [.env.example](.env.example) lists planned local settings. Keep actual environment values in `.env` and downloads and private evidence under `data/`. Git ignores those local paths.
