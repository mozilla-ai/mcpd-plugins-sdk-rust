# justfile for mcpd-plugins-sdk-rust

# The package a fetched schema must declare. Generation names its output file
# after this value, so a schema declaring anything else leaves the build looking
# for a module that was never written.
PROTO_PACKAGE := "mozilla.mcpd.plugins.v1"

# Default recipe to display help information.
default:
    @just --list

# Format code with rustfmt.
fmt:
    cargo fmt

# Check code formatting without making changes.
fmt-check:
    cargo fmt --check

# Check the documented minimum Rust version matches the declared one.
msrv-check:
    #!/usr/bin/env bash
    set -euo pipefail
    msrv="$(sed -n 's/^rust-version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' Cargo.toml)"
    if [ -z "$msrv" ]; then
        echo "Cargo.toml declares no rust-version" >&2
        exit 1
    fi
    # NOTE: Compare the captured version as a string. Matching it as a pattern
    # against the whole grep output lets a line number stand in for a version.
    status=0
    versions=$(git grep -hIoE '(rust|Rust|RUST|MSRV)[^0-9]{0,40}[0-9]+\.[0-9]+' -- '*.md' \
        | grep -oE '[0-9]+\.[0-9]+$' | sort -u || true)
    for v in $versions; do
        if [ "$v" != "$msrv" ]; then
            echo "documentation states Rust $v, but the manifest declares $msrv:" >&2
            git grep -nIE "(rust|Rust|RUST|MSRV)[^0-9]{0,40}$v" -- '*.md' >&2 || true
            status=1
        fi
    done
    exit $status
# Run clippy linter.
lint:
    cargo clippy --all-targets --all-features -- -D warnings

# Run clippy with automatic fixes.
lint-fix:
    cargo clippy --all-targets --all-features --fix --allow-dirty -- -D warnings

# Build the library.
build:
    cargo build

# Build in release mode.
release:
    cargo build --release

# Build static binary with musl (Linux only).
static:
    cargo build --release --target x86_64-unknown-linux-musl

# Regenerate Rust code from the vendored proto. Requires protoc.
codegen:
    rm -f src/generated/mozilla.mcpd.plugins.v1.rs
    touch proto/plugin.proto
    cargo build --locked

# Check the committed generated code matches the vendored proto.
# NOTE: This regenerates in place to compare, so a stale committed file is
# left corrected in the working tree when the check fails. Commit it.
codegen-check: codegen
    #!/usr/bin/env bash
    set -euo pipefail
    drift="$(git status --porcelain -- src/generated/)"
    if [ -n "$drift" ]; then
        echo "$drift" >&2
        echo "generated code does not match the vendored proto; commit the regenerated output" >&2
        exit 1
    fi

# Check the vendored proto matches the tag recorded in PROTO_VERSION.
pin-check:
    #!/usr/bin/env bash
    set -euo pipefail
    tag="${PROTO_VERSION:-$(cat PROTO_VERSION)}"
    # A proto tag must be a plain release tag. Any other value can traverse out
    # of the repository path in the fetch URL and reach an unrelated repository.
    if ! [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        echo "PROTO_VERSION is not a release tag: $tag" >&2
        exit 1
    fi
    mkdir -p target
    curl -fsS --proto '=https' -o target/pin-check.proto \
        "https://raw.githubusercontent.com/mozilla-ai/mcpd-proto/${tag}/plugins/v1/plugin.proto"
    diff -u proto/plugin.proto target/pin-check.proto

# Fetch a proto tag, record it in PROTO_VERSION, and regenerate.
update-proto:
    #!/usr/bin/env bash
    set -euo pipefail
    tag="${PROTO_VERSION:-$(cat PROTO_VERSION)}"
    # A proto tag must be a plain release tag. Any other value can traverse out
    # of the repository path in the fetch URL and reach an unrelated repository.
    if ! [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        echo "PROTO_VERSION is not a release tag: $tag" >&2
        exit 1
    fi
    mkdir -p target
    curl -fsS --proto '=https' -o target/plugin.proto.new \
        "https://raw.githubusercontent.com/mozilla-ai/mcpd-proto/${tag}/plugins/v1/plugin.proto"
    # NOTE: curl rejects an error status but accepts any successful body, so an
    # interstitial or truncated page would otherwise replace the schema.
    pkg='{{PROTO_PACKAGE}}'
    if ! grep -Eq '^[[:space:]]*syntax[[:space:]]*=[[:space:]]*"proto3"' target/plugin.proto.new; then
        echo "fetched file does not declare proto3 syntax; keeping the vendored schema" >&2
        exit 1
    fi
    if ! grep -Eq "^[[:space:]]*package[[:space:]]+${pkg//./\\.}[[:space:]]*;" target/plugin.proto.new; then
        echo "fetched file does not declare package ${pkg}; keeping the vendored schema" >&2
        exit 1
    fi
    cp proto/plugin.proto target/plugin.proto.prev
    cp PROTO_VERSION target/PROTO_VERSION.prev
    mv target/plugin.proto.new proto/plugin.proto
    printf '%s\n' "$tag" > PROTO_VERSION
    if ! just codegen; then
        cp target/plugin.proto.prev proto/plugin.proto
        cp target/PROTO_VERSION.prev PROTO_VERSION
        echo "generation failed; restored the previous schema and version" >&2
        echo "run 'just codegen' to bring the generated code back into step" >&2
        exit 1
    fi

# Run tests.
test:
    cargo test

# Run tests with output.
test-verbose:
    cargo test -- --nocapture

# Build all examples.
examples:
    cargo build --examples

# Build examples in release mode.
examples-release:
    cargo build --examples --release

# Run a specific example (usage: just run-example simple_plugin).
run-example name:
    cargo run --example {{name}} -- --address /tmp/{{name}}.sock

# Fast compile check.
check:
    cargo check --all-targets --all-features

# Check for security vulnerabilities.
audit:
    cargo audit

# Check dependencies with cargo-deny.
deny:
    cargo deny check

# Run all checks (format, lint, pinning, dependencies, test).
ci: fmt-check lint msrv-check codegen-check pin-check deny audit test

# Clean build artifacts.
clean:
    cargo clean

# Generate documentation.
doc:
    cargo doc --no-deps --open

# Install required tools.
install-tools:
    rustup component add clippy rustfmt
    cargo install cargo-audit cargo-deny

# Install musl target for static builds.
install-musl:
    rustup target add x86_64-unknown-linux-musl

# Full pre-commit check.
pre-commit: fmt lint test

# Build everything (lib, examples, tests) and check the generated code.
all: fmt-check lint msrv-check codegen-check build examples test
