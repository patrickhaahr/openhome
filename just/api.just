# Add an API dependency and update its lockfile
[group('api')]
[working-directory: 'api']
api-add-package package *args:
    cargo add {{quote(package)}} {{args}}

# Format the Axum API server
[group('api')]
[working-directory: 'api']
api-fmt:
    cargo fmt

# Lint the Axum API (clippy denies warnings)
[group('api')]
[working-directory: 'api']
api-lint:
    cargo clippy --all-targets --all-features --locked -- -D warnings

# Run the full API test suite
[group('api')]
[working-directory: 'api']
api-test:
    cargo test

# Run an API test by its full name or a unique module suffix
[group('api')]
api-test-one name: (_api-test-exact name "")

# Run one API unit test without rebuilding the integration tests
[group('api')]
api-test-unit name: (_api-test-exact name "--lib")

[working-directory: 'api']
[positional-arguments]
_api-test-exact name target:
    #!/usr/bin/env bash
    set -euo pipefail
    tests=$(cargo test --quiet ${2:+"$2"} -- --list)
    matches=()
    while read -r name kind; do
        if [[ $kind == test && ($name == "$1:" || $name == *"::$1:") ]]; then
            matches+=("${name%:}")
        fi
    done <<< "$tests"
    if [[ ${#matches[@]} != 1 ]]; then
        echo "Expected one API test named $1, found ${#matches[@]}: ${matches[*]}" >&2
        exit 1
    fi
    cargo test ${2:+"$2"} -- --exact "${matches[0]}"

# Run an integration suite, for example training or fitness::workouts
[group('api')]
[working-directory: 'api']
[positional-arguments]
api-test-integration name:
    #!/usr/bin/env bash
    set -euo pipefail
    case "$1" in
        integration) exec cargo test --test integration ;;
        fitness_*) suite="fitness::${1#fitness_}" ;;
        exercise_progress) suite=fitness::exercise_progress ;;
        training_exercise_history) suite=training::exercise_history ;;
        health_check|adguard|ir|switchbot|weather|departures|map|important_dates) suite="home::$1" ;;
        watchlist_tmdb) suite=watchlist::tmdb ;;
        food_database) suite=food_workbook::food_database ;;
        *) suite="$1" ;;
    esac
    tests=$(cargo test --quiet --test integration -- --list)
    [[ $'\n'$tests == *$'\n'"$suite::"* ]] || { echo "Unknown API suite: $1" >&2; exit 1; }
    cargo test --test integration -- "$suite::"

# Run the Axum API server
[group('api')]
[working-directory: 'api']
api-run:
    cargo run

# Run the actual API against a separate private SQLite database for local verification
[group('api')]
[working-directory: 'api']
api-run-isolated database_url:
    SQLX_OFFLINE=true DATABASE_URL={{quote(database_url)}} cargo run

# Apply main API migrations to DATABASE_URL
[group('api')]
[working-directory: 'api']
api-migrate:
    sqlx migrate run

# Revert the latest main API migration
[group('api')]
[working-directory: 'api']
api-migrate-revert:
    sqlx migrate revert

# Regenerate the offline SQLx query cache (api/.sqlx) used by the SQLX_OFFLINE Docker build
[group('api')]
[working-directory: 'api']
api-sqlx-prepare:
    cargo sqlx prepare -- --all-targets

# Format, lint, and test the API in one pass
[group('api')]
[working-directory: 'api']
api-check: comment-check api-fmt api-lint api-migrations-check api-sqlx-check api-test

# Fail when api/.sqlx no longer matches the checked queries; the SQLX_OFFLINE Docker build reads it
[group('api')]
[working-directory: 'api']
api-sqlx-check:
    sqlx migrate run
    cargo sqlx prepare --check -- --all-targets

# Fail when a migration that exists on origin/master was edited, renamed or deleted; sqlx checksums applied migrations
[group('api')]
api-migrations-check:
    #!/usr/bin/env bash
    set -euo pipefail
    base=$(git merge-base origin/master HEAD 2>/dev/null || git rev-parse HEAD)
    changed=$(git diff --name-status --no-renames "$base" -- api/migrations api/noop_migrations api/food_migrations | grep -v '^A' || true)
    if [ -n "$changed" ]; then
        echo "$changed"
        echo "Applied migrations are immutable: add a new migration instead."
        exit 1
    fi

# Create a reversible NOOP push migration (just api-noop-migration-add receiver_state)
[group('api')]
[working-directory: 'api']
api-noop-migration-add name:
    sqlx migrate add -r --source noop_migrations {{name}}

# Apply NOOP push migrations to NOOP_DB_URL (default: noop.db next to DATABASE_URL)
[group('api')]
[working-directory: 'api']
api-noop-migrate:
    #!/usr/bin/env bash
    set -euo pipefail
    # Mirrors noop_push::resolve_db_url in src/services/noop_push.rs; keep the two in sync.
    url="${NOOP_DB_URL:-}"
    url="${url#"${url%%[![:space:]]*}"}"
    url="${url%"${url##*[![:space:]]}"}"
    if [ -z "$url" ]; then
        db="${DATABASE_URL:?DATABASE_URL must be set}"
        location="${db%%\?*}"
        query=""
        if [ "$location" != "$db" ]; then query="?${db#*\?}"; fi
        if [[ "$location" != sqlite:* ]]; then
            echo "cannot derive the NOOP push database location from DATABASE_URL; set NOOP_DB_URL explicitly" >&2
            exit 1
        fi
        path="${location#sqlite:}"
        dir=""
        file="$path"
        if [[ "$path" == */* ]]; then dir="${path%/*}/"; file="${path##*/}"; fi
        case "$file" in
            "" | ":memory:" | "noop.db")
                echo "cannot derive the NOOP push database location from DATABASE_URL; set NOOP_DB_URL explicitly" >&2
                exit 1
                ;;
        esac
        url="sqlite:${dir}noop.db${query}"
    fi
    echo "NOOP push database: $url"
    sqlx database create --database-url "$url"
    sqlx migrate run --source noop_migrations --database-url "$url"

# Create a reversible Food database migration (just api-food-migration-add search_terms); the API applies them on start
[group('api')]
[working-directory: 'api']
api-food-migration-add name:
    sqlx migrate add -r --source food_migrations {{name}}

# Build the API image for amd64 + arm64 (Raspberry Pi) locally
[group('api')]
[working-directory: 'api']
api-docker-build version: docker-builder
    docker buildx build --builder openhome-local --platform linux/amd64,linux/arm64 --output type=oci,dest=../.devenv/openhome-api.tar -t patrickhaahr/openhome-api:{{version}} -t patrickhaahr/openhome-api:latest .

# Build the API image for amd64 + arm64 and push it to Docker Hub
[group('api')]
[working-directory: 'api']
api-docker-push version: docker-builder
    docker buildx build --builder openhome-local --platform linux/amd64,linux/arm64 -t patrickhaahr/openhome-api:{{version}} -t patrickhaahr/openhome-api:latest --push .
