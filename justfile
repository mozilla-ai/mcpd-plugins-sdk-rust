# justfile for mcpd-plugins-sdk-rust

# Default recipe to display help information.
default:
    @just --list

# Format code with rustfmt.
fmt:
    cargo fmt

# Check code formatting without making changes.
fmt-check:
    cargo fmt --check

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
    mv target/plugin.proto.new proto/plugin.proto
    printf '%s\n' "$tag" > PROTO_VERSION
    just codegen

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
ci: fmt-check lint codegen-check pin-check deny audit test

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
all: codegen-check build examples test
