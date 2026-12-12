COMPOSE = docker compose --project-directory . -f infra/compose.yaml

.PHONY: infra-up infra-down api

infra-up:
	$(COMPOSE) up --wait db

infra-down:
	$(COMPOSE) --profile test down

api:
	cargo run --locked --manifest-path rust/Cargo.toml --package labeldiff-api
