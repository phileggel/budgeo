set shell := ["bash", "-euo", "pipefail", "-c"]

core := "--manifest-path src-tauri/Cargo.toml"

# The backend's queries are checked against src-tauri/.sqlx, never a live database.
export SQLX_OFFLINE := "true"

# List the recipes
default:
    @just --list

# Install the frontend's dependencies, as CI does
install:
    npm ci

# Run the application, rebuilt on every change
dev: (_used "dev")
    npm run tauri dev

# Write the frontend's copy of the core's types (src/bindings.ts)
generate-types: (_used "generate-types")
    cargo test {{core}} --quiet export_bindings

# Rewrite src-tauri/.sqlx after a query or a migration changes (needs sqlx-cli; rebuilds
# a throwaway database in src-tauri/target, never the owner's)
prepare-sqlx:
    cd src-tauri && mkdir -p target && rm -f target/sqlx-dev.sqlite && \
        DATABASE_URL="sqlite:$PWD/target/sqlx-dev.sqlite" SQLX_OFFLINE=false cargo sqlx database setup --source migrations && \
        DATABASE_URL="sqlite:$PWD/target/sqlx-dev.sqlite" SQLX_OFFLINE=false cargo sqlx prepare -- --all-targets

# Format the frontend and the core
format:
    npx biome format --write .
    cargo fmt {{core}}

# Run the frontend's tests
test:
    npx vitest run

# Run the core's tests
test-rust:
    cargo test {{core}}

# Run every check CI runs: format, lint, types, tests, bindings, build
harness: (_used "harness") harness-frontend harness-rust

# The frontend's half of the harness: format, lint, types, tests, build, and the scripts'
# tests (CI job "Frontend")
harness-frontend:
    npx biome ci .
    npx tsc
    npx vitest run
    npx vite build
    python3 -B -m unittest discover -s scripts -p "*_test.py"

# Publish the newest draft release, after checking it and asking: the owner's alone, the
# agent never runs it (scripts/publish_release.py)
publish-release:
    python3 scripts/publish_release.py

# The core's half of the harness: format, lint, tests, bindings (CI job "Rust")
harness-rust:
    cargo fmt {{core}} --check
    cargo clippy {{core}} --all-targets -- -D warnings
    cargo test {{core}}
    git diff --exit-code -- src/bindings.ts

# Note a run of a recipe that runs no script in the usage log (scripts/usage_log.py)
[private]
_used recipe:
    @python3 scripts/usage_log.py used "{{recipe}}"
