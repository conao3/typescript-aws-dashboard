<p align="center"><img src="docs/assets/banner.png" alt="aws-dashboard: A multi-tenant dashboard for AWS features missing from the AWS Console" width="880"></p>

<p align="center"><strong>A multi-tenant dashboard for AWS features missing from the AWS Console</strong></p>

<p align="center"><a href="https://github.com/conao3/typescript-aws-dashboard/actions/workflows/ci.yml"><img src="https://github.com/conao3/typescript-aws-dashboard/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/typescript-aws-dashboard" alt="License"></a> <a href="https://github.com/conao3/typescript-aws-dashboard/stargazers"><img src="https://img.shields.io/github/stars/conao3/typescript-aws-dashboard?style=flat" alt="GitHub stars"></a></p>

<p align="center"><a href="#setup">Setup</a> | <a href="#development">Development</a> | <a href="#deployment">Deployment</a> | <a href="#documentation">Documentation</a></p>

<h1>aws-dashboard</h1>

a multi-tenant SaaS dashboard providing AWS management features missing from the AWS Console.

## Overview

this project fills gaps in AWS Console functionality by providing:

- **service-specific modules**: organized by AWS service for targeted functionality
- **multi-tenant architecture**: secure isolation for multiple organizations

see [docs/requirements.md](./docs/requirements.md) for detailed requirements and scope.

## Setup

```bash
nix develop
make setup
```

## Development

Start PostgreSQL database:

```bash
make db-up
make db-migrate
make db-seed
```

The seed data provides `user1@test1.example.com` and
`user1@test2.example.com`, both with the password `password`. Use it only for
development.

Start backend server:

```bash
make dev-backend
```

GraphiQL IDE: http://localhost:17231/admin/graphiql

Start frontend development server:

```bash
make dev
```

Frontend: http://localhost:17232

After signing in, the dashboard lists EC2 AMI imports already stored for the
current tenant. Filter by exact import task ID or status, or use Previous and
Next to browse 25 tasks at a time. The list shows the import status, progress,
image ID, and creation time. Opening or filtering the list does not sync with AWS.

The browser uses `http://localhost:17231/graphql` by default. Set
`VITE_GRAPHQL_URL` when starting Vite or building the frontend to use a
different browser-reachable GraphQL endpoint.

screenshots (taken with dummy data):

sign in:

<img src="images/login.png" width="840" alt="sign in screen with email address and password fields">

dashboard:

<img src="images/dashboard.png" width="840" alt="dashboard with a navigation sidebar and cards for total users, active sessions and API calls">

### Database Commands

```bash
make db-up           # start postgres
make db-down         # stop postgres
make db-logs         # show logs
make db-reset        # recreate an empty database
make db-migrate-dry  # preview schema changes
make db-migrate      # apply schema changes
make db-seed         # load development tenants and users
```

Database connection:

- Host: localhost
- Port: 5432
- User: dashboard
- Password: dashboard
- Database: dashboard
- Schema: dashboard

## Build

```bash
make build
```

## Test

```bash
make test
make test-db  # requires PostgreSQL from make db-up
```

## Format

```bash
make fmt
```

## Lint

```bash
make lint
```

## Deployment

### using Docker Compose

create `.env` file from template:

```bash
cp .env.example .env
```

edit `.env` and set the values described in
[environment variables](#environment-variables). Generate each secret with
`openssl rand -hex 32`.

build and start services:

```bash
docker compose -f docker-compose.prod.yml up -d
```

the backend container automatically:

1. waits for PostgreSQL to be ready
2. applies database schema using psqldef
3. starts the backend server

services will be available at:

- backend: http://localhost:17231
- GraphiQL: http://localhost:17231/admin/graphiql
- frontend: http://localhost:17232

view logs:

```bash
docker compose -f docker-compose.prod.yml logs -f
```

stop services:

```bash
docker compose -f docker-compose.prod.yml down
```

or use Makefile commands:

```bash
make docker-build    # build images
make docker-up       # start services
make docker-logs     # view logs
make docker-down     # stop services
```

### environment variables

required for production:

- `POSTGRES_PASSWORD`: strong PostgreSQL password, using only characters that are safe in a URL (default: `dashboard`)
- `JWT_SECRET`: secret key for JWT token signing
- `ENCRYPTION_KEY`: 32-byte key, as 64 hex characters, that encrypts stored AWS credentials. Keep it backed up: stored credentials cannot be decrypted without it

optional:

- `RUST_LOG`: log level (default: info)
- `VITE_GRAPHQL_URL`: GraphQL endpoint reachable from the browser, embedded when the frontend image is built (default: `http://localhost:17231/graphql`)

outside Docker Compose, the backend also reads:

- `DATABASE_URL`: PostgreSQL connection URL (default: the development database)
- `BIND_ADDRESS`: address to listen on (default: `127.0.0.1`; the backend image sets `0.0.0.0`)

the backend logs a warning and uses insecure development values when
`JWT_SECRET` or `ENCRYPTION_KEY` is unset, and refuses to start when either is
empty.

## Documentation

For detailed documentation, see the [docs](./docs) directory:

- [Requirements](./docs/requirements.md) - project requirements and scope
- [Claude Code Coordination Guide](./docs/coordination.md) - guidelines for multiple Claude Code instances
- [Current Tasks](./docs/tasks.md) - task tracking and assignments
- [Architecture](./docs/architecture.md) - system architecture and multi-tenancy design
- [Multi-Tenancy Guide](./docs/multi-tenancy.md) - multi-tenancy implementation details
- [Database Guide](./docs/database.md) - database setup and sqldef schema management
- [Development Guide](./docs/development.md) - development environment and workflow
- [API Specification](./docs/api.md) - GraphQL API specification
