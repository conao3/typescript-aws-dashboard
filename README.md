<p align="center"><img src="docs/assets/banner.png" alt="aws-dashboard: A multi-tenant dashboard for AWS features missing from the AWS Console" width="880"></p>
<p align="center"><strong>A multi-tenant dashboard for AWS features missing from the AWS Console</strong></p>
<p align="center"><a href="https://github.com/conao3/typescript-aws-dashboard/actions/workflows/ci.yml"><img src="https://github.com/conao3/typescript-aws-dashboard/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/typescript-aws-dashboard" alt="License"></a> <a href="https://github.com/conao3/typescript-aws-dashboard/stargazers"><img src="https://img.shields.io/github/stars/conao3/typescript-aws-dashboard?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#quick-start">Quick start</a> | <a href="#architecture">Architecture</a> | <a href="#development">Development</a> | <a href="#license">License</a></p>
<h1>aws-dashboard</h1>

Several operational AWS workflows have APIs without a dedicated view in the AWS Management Console, forcing teams to poll the AWS CLI across accounts just to track long-running jobs. `aws-dashboard` provides a multi-tenant web interface for those gaps, starting with a per-tenant EC2 AMI import task list with status and task ID filtering (25 items per page).

## Quick start

Enter the Nix development shell, install dependencies, start PostgreSQL via Docker Compose, and seed local development data:

```bash
nix develop && make setup
make db-up && make db-migrate && make db-seed
```

Start the Rust GraphQL backend and the TypeScript frontend in separate terminals:

```bash
# Terminal 1: GraphQL backend on :17231
make dev-backend

# Terminal 2: TypeScript frontend on :17232
make dev
```

Open `http://localhost:17232` and sign in with either seeded development account:

- `user1@test1.example.com` (password: `password`)
- `user1@test2.example.com` (password: `password`)

To inspect the GraphQL API interactively, open GraphiQL at `http://localhost:17231/admin/graphiql`.

## Architecture

```text
Browser (:17232, TypeScript frontend)
    |  GraphQL (override via VITE_GRAPHQL_URL)
    v
Rust GraphQL backend (:17231, GraphiQL at /admin/graphiql)
    |
    v
PostgreSQL via Docker Compose (:5432, db/user/pass: dashboard)
```

- **Multi-tenant isolation**: each tenant sees its own AWS task records and credentials scope.
- **EC2 AMI import tracking**: browse import tasks with pagination (25 per page) and filter by task ID or status.
- **Configurable API endpoint**: point the frontend at a custom backend URL using `VITE_GRAPHQL_URL`.

## Development

Common Make targets for local development and verification:

| Command            | Purpose                                                                             |
| ------------------ | ----------------------------------------------------------------------------------- |
| `make setup`       | Install project dependencies                                                        |
| `make db-up`       | Start PostgreSQL in Docker Compose (`dashboard`/`dashboard`/`dashboard` on `:5432`) |
| `make db-migrate`  | Apply database migrations                                                           |
| `make db-seed`     | Load seeded multi-tenant development users and fixtures                             |
| `make dev-backend` | Run the Rust GraphQL backend on `:17231`                                            |
| `make dev`         | Run the TypeScript frontend on `:17232`                                             |
| `make test`        | Run unit and application tests                                                      |
| `make test-db`     | Run database-backed integration tests                                               |

Additional project guides live in the [docs/](docs/) directory.

## License

Licensed under the [Apache-2.0](LICENSE) license. Copyright (c) conao3.
