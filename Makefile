COMPOSE = docker compose --project-directory . -f infra/compose.yaml

.PHONY: infra-up infra-down api migrate web check test smoke

infra-up:
	$(COMPOSE) up --wait db

infra-down:
	$(COMPOSE) --profile test down

api:
	cargo run --locked --manifest-path rust/Cargo.toml --package labeldiff-api

migrate:
	cargo run --locked --manifest-path rust/Cargo.toml --package labeldiff-api -- migrate

web:
	pnpm --dir web dev

check:
	cargo fmt --manifest-path rust/Cargo.toml --all -- --check
	cargo clippy --manifest-path rust/Cargo.toml --locked --workspace --all-targets -- -D warnings
	cd python && uv run --locked ruff check .
	pnpm --dir web lint
	pnpm --dir web typecheck

test:
	cargo test --manifest-path rust/Cargo.toml --locked --workspace
	cd python && uv run --locked pytest
	pnpm --dir web test

smoke:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	pnpm --dir web build
	bash scripts/smoke-m0.sh
