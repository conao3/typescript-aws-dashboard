.PHONY: help
help:
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-20s\033[0m %s\n", $$1, $$2}'

.PHONY: setup
setup: ## setup project
	pnpm -C frontend install

.PHONY: build
build: ## build project
	cargo build --manifest-path backend/Cargo.toml
	pnpm -C frontend build

.PHONY: build-release
build-release: ## build project in release mode
	cargo build --release --manifest-path backend/Cargo.toml
	pnpm -C frontend build

.PHONY: test
test: ## run tests
	cargo test --manifest-path backend/Cargo.toml
	pnpm -C frontend test

.PHONY: test-db
test-db: ## run backend tests that require postgres
	cargo test --manifest-path backend/Cargo.toml -- --ignored

.PHONY: fmt
fmt: ## format code
	nix fmt

.PHONY: lint
lint: ## lint code
	cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
	pnpm -C frontend lint

.PHONY: check
check: ## check code
	nix flake check

.PHONY: clean
clean: ## clean build artifacts
	cargo clean --manifest-path backend/Cargo.toml
	rm -rf frontend/node_modules
	rm -rf frontend/dist

.PHONY: dev
dev: ## start frontend development server
	pnpm -C frontend dev

.PHONY: dev-backend
dev-backend: ## start backend server
	cargo run --manifest-path backend/Cargo.toml

.PHONY: watch
watch: ## watch and restart backend server on changes
	cargo watch -C backend -x run

.PHONY: db-up
db-up: ## start postgres database
	docker compose up -d

.PHONY: db-down
db-down: ## stop postgres database
	docker compose down

.PHONY: db-logs
db-logs: ## show postgres logs
	docker compose logs -f postgres

.PHONY: db-reset
db-reset: ## reset postgres database
	docker compose down -v
	docker compose up -d

.PHONY: db-migrate-dry
db-migrate-dry: ## preview database schema changes
	PGPASSWORD=dashboard psqldef -U dashboard -h localhost dashboard --file=backend/schema.sql --dry-run

.PHONY: db-migrate
db-migrate: ## apply database schema changes
	PGPASSWORD=dashboard psqldef -U dashboard -h localhost dashboard --file=backend/schema.sql

.PHONY: db-seed
db-seed: ## apply development seed data
	PGPASSWORD=dashboard psql -v ON_ERROR_STOP=1 -U dashboard -h localhost -d dashboard -f backend/seed.sql

.PHONY: docker-build
docker-build: ## build docker images for production
	docker compose -f docker-compose.prod.yml build

.PHONY: docker-up
docker-up: ## start production services with docker compose
	docker compose -f docker-compose.prod.yml up -d

.PHONY: docker-down
docker-down: ## stop production services
	docker compose -f docker-compose.prod.yml down

.PHONY: docker-logs
docker-logs: ## show production services logs
	docker compose -f docker-compose.prod.yml logs -f
