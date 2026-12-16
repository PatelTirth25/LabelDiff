COMPOSE = sudo docker compose --project-directory . -f infra/compose.yaml

.PHONY: infra-up infra-down api migrate worker web contracts contracts-check check test test-m1 test-m3 test-m3-e2e test-m4 test-m4-e2e test-m5 test-m6 test-operations test-operations-e2e measure-m6 stage smoke

infra-up:
	$(COMPOSE) up --wait db

infra-down:
	$(COMPOSE) --profile test down

api:
	cargo run --locked --manifest-path rust/Cargo.toml --package labeldiff-api

migrate:
	cargo run --locked --manifest-path rust/Cargo.toml --package labeldiff-api -- migrate

worker:
	cargo run --locked --manifest-path rust/Cargo.toml --package labeldiff-api -- worker

web:
	pnpm --dir web dev

contracts:
	bash scripts/contracts.sh generate

contracts-check:
	bash scripts/contracts.sh check

check:
	cargo fmt --manifest-path rust/Cargo.toml --all -- --check
	cargo clippy --manifest-path rust/Cargo.toml --locked --workspace --all-targets -- -D warnings
	$(MAKE) contracts-check
	cd python && uv run --locked ruff check .
	pnpm --dir web lint
	pnpm --dir web typecheck

test:
	cargo test --manifest-path rust/Cargo.toml --locked --workspace
	cd python && uv run --locked pytest
	pnpm --dir web test

test-m1:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	uv run --locked --project python python scripts/test_m1.py

test-m3:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	pnpm --dir web build
	uv run --locked --project python python scripts/test_m3.py

test-m3-e2e:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	pnpm --dir web build
	uv run --locked --project python python scripts/test_m3.py --playwright

test-m4:
	cargo test --manifest-path rust/Cargo.toml --locked --package labeldiff-domain --test purchase_spec --test unit_price
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	uv run --locked --project python python scripts/test_m4_prices.py
	pnpm --dir web build
	uv run --locked --project python python scripts/test_m4_preview.py
	uv run --locked --project python python scripts/test_m4_saved.py

test-m4-e2e: test-m4
	uv run --locked --project python python scripts/test_m4_preview.py --playwright
	uv run --locked --project python python scripts/test_m4_saved.py --playwright

test-m5:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	uv run --locked --project python python scripts/test_m5_worker.py
	pnpm --dir web build
	uv run --locked --project python python scripts/test_m5_notifications.py
	uv run --locked --project python python scripts/test_m5_integrations.py

test-m6:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	pnpm --dir web build
	uv run --locked --project python python scripts/test_m6.py

test-operations:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	pnpm --dir web build
	uv run --locked --project python python scripts/test_operations.py
	python3 scripts/test_beta_report.py

test-operations-e2e: test-operations
	uv run --locked --project python python scripts/test_operations.py --playwright

measure-m6:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	uv run --locked --project python python scripts/measure_m6.py

stage:
	python3 scripts/staging.py

smoke:
	cargo build --manifest-path rust/Cargo.toml --locked --package labeldiff-api --target-dir rust/target
	pnpm --dir web build
	bash scripts/smoke-m0.sh
