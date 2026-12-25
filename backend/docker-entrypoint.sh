#!/usr/bin/env bash
set -euo pipefail

echo "waiting for postgres to be ready..."
for attempt in {1..60}; do
  if error="$(PGPASSWORD="${POSTGRES_PASSWORD}" psql -h postgres -U dashboard -d dashboard -c 'select 1' 2>&1 >/dev/null)"; then
    break
  fi
  if [[ "${attempt}" -eq 60 ]]; then
    echo "postgres is not ready: ${error}" >&2
    exit 1
  fi
  sleep 1
done

echo "applying database schema..."
PGPASSWORD="${POSTGRES_PASSWORD}" psqldef -U dashboard -h postgres dashboard --file=/app/schema.sql

echo "starting backend server..."
exec /app/backend
