COMPOSE = docker compose --project-directory . -f infra/compose.yaml

.PHONY: infra-up infra-down

infra-up:
	$(COMPOSE) up --wait db

infra-down:
	$(COMPOSE) --profile test down
