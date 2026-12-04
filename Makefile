# Makefile for mcpd-plugins-sdk-rust.
# Note: justfile is the recommended interface for development.

PROTO_URL_BASE := https://raw.githubusercontent.com/mozilla-ai/mcpd-proto

# The package a fetched schema must declare. Generation names its output file
# after this value, so a schema declaring anything else leaves the build looking
# for a module that was never written.
PROTO_PACKAGE := mozilla.mcpd.plugins.v1
PROTO_PACKAGE_RE := ^[[:space:]]*package[[:space:]]+$(subst .,\.,$(PROTO_PACKAGE))[[:space:]]*;

# A proto tag must be a plain release tag. Any other value can traverse out of
# the repository path in the fetch URL and reach an unrelated repository.
# NOTE: The pattern must be matched against the whole value. grep is line
# oriented, so a value holding a newline satisfies the pattern on one line
# while carrying anything at all on another.
PROTO_TAG_PATTERN := ^v[0-9]+\.[0-9]+\.[0-9]+$$

.PHONY: help
help:
	@echo "Available targets:"
	@echo "  all            - Check, build, and test, without the network"
	@echo "  build          - Build the library"
	@echo "  release        - Build release version"
	@echo "  test           - Run tests"
	@echo "  clean          - Clean build artifacts"
	@echo "  examples       - Build all examples"
	@echo "  lint           - Run clippy linter"
	@echo "  fmt            - Format code"
	@echo "  fmt-check      - Check formatting without changing files"
	@echo "  msrv-check     - Check the documented minimum Rust version"
	@echo "  check          - Fast compile check"
	@echo "  install-tools  - Install clippy and rustfmt"
	@echo "  codegen        - Regenerate Rust code from the vendored proto"
	@echo "  codegen-check  - Check generated code matches the vendored proto"
	@echo "  pin-check      - Check the vendored proto matches PROTO_VERSION"
	@echo "  update-proto   - Fetch a proto tag, record it, and regenerate"
	@echo "  run-simple     - Run simple_plugin example"
	@echo "  run-auth       - Run auth_plugin example"
	@echo "  run-ratelimit  - Run rate_limit_plugin example"
	@echo "  doc            - Build and open documentation"
	@echo "  coverage       - Generate test coverage"
	@echo "  static         - Build static binary (Linux musl)"

.PHONY: all
all: fmt-check lint msrv-check codegen-check build test

.PHONY: build
build:
	cargo build

.PHONY: release
release:
	cargo build --release

.PHONY: test
test:
	cargo test

.PHONY: clean
clean:
	cargo clean

.PHONY: codegen
codegen:
	rm -f src/generated/mozilla.mcpd.plugins.v1.rs
	touch proto/plugin.proto
	cargo build --locked

# NOTE: This regenerates in place to compare, so a stale committed file is
# left corrected in the working tree when the check fails. Commit it.
.PHONY: codegen-check
codegen-check: codegen
	@set -e; \
	drift="$$(git status --porcelain -- src/generated/)"; \
	if [ -n "$$drift" ]; then \
		echo "$$drift" >&2; \
		echo "generated code does not match the vendored proto; commit the regenerated output" >&2; \
		exit 1; \
	fi

.PHONY: pin-check
pin-check:
	@set -e; \
	tag="$${PROTO_VERSION:-$$(cat PROTO_VERSION)}"; \
	bash -c '[[ "$$1" =~ $(PROTO_TAG_PATTERN) ]]' validate-proto-tag "$$tag" \
		|| { echo "PROTO_VERSION is not a release tag: $$tag" >&2; exit 1; }; \
	mkdir -p target; \
	curl -fsS --proto '=https' -o target/pin-check.proto "$(PROTO_URL_BASE)/$$tag/plugins/v1/plugin.proto"; \
	diff -u proto/plugin.proto target/pin-check.proto

.PHONY: update-proto
update-proto:
	@set -e; \
	tag="$${PROTO_VERSION:-$$(cat PROTO_VERSION)}"; \
	bash -c '[[ "$$1" =~ $(PROTO_TAG_PATTERN) ]]' validate-proto-tag "$$tag" \
		|| { echo "PROTO_VERSION is not a release tag: $$tag" >&2; exit 1; }; \
	mkdir -p target; \
	curl -fsS --proto '=https' -o target/plugin.proto.new "$(PROTO_URL_BASE)/$$tag/plugins/v1/plugin.proto"; \
	grep -Eq '^[[:space:]]*syntax[[:space:]]*=[[:space:]]*"proto3"' target/plugin.proto.new \
		|| { echo "fetched file does not declare proto3 syntax; keeping the vendored schema" >&2; exit 1; }; \
	grep -Eq '$(PROTO_PACKAGE_RE)' target/plugin.proto.new \
		|| { echo "fetched file does not declare package $(PROTO_PACKAGE); keeping the vendored schema" >&2; exit 1; }; \
	cp proto/plugin.proto target/plugin.proto.prev; \
	cp PROTO_VERSION target/PROTO_VERSION.prev; \
	mv target/plugin.proto.new proto/plugin.proto; \
	printf '%s\n' "$$tag" > PROTO_VERSION
	@$(MAKE) codegen || { \
		cp target/plugin.proto.prev proto/plugin.proto; \
		cp target/PROTO_VERSION.prev PROTO_VERSION; \
		echo "generation failed; restored the previous schema and version" >&2; \
		echo "run 'make codegen' to bring the generated code back into step" >&2; \
		exit 1; \
	}

.PHONY: examples
examples:
	cargo build --examples

.PHONY: lint
lint:
	cargo clippy --all-targets --all-features -- -D warnings

.PHONY: fmt
fmt:
	cargo fmt

.PHONY: fmt-check
fmt-check:
	cargo fmt --check

.PHONY: msrv-check
msrv-check:
	@set -e; \
	msrv="$$(sed -n 's/^rust-version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' Cargo.toml)"; \
	test -n "$$msrv" || { echo "Cargo.toml declares no rust-version" >&2; exit 1; }; \
	status=0; \
	for v in $$(git grep -hIoE '(rust|Rust|RUST|MSRV)[^0-9]{0,40}[0-9]+\.[0-9]+' -- '*.md' \
		| grep -oE '[0-9]+\.[0-9]+$$' | sort -u); do \
		if [ "$$v" != "$$msrv" ]; then \
			echo "documentation states Rust $$v, but the manifest declares $$msrv:" >&2; \
			git grep -nIE "(rust|Rust|RUST|MSRV)[^0-9]{0,40}$$v" -- '*.md' >&2 || true; \
			status=1; \
		fi; \
	done; \
	exit $$status
.PHONY: check
check:
	cargo check

.PHONY: install-tools
install-tools:
	rustup component add clippy rustfmt

.PHONY: run-simple
run-simple:
	cargo run --example simple_plugin -- --address /tmp/simple.sock

.PHONY: run-auth
run-auth:
	cargo run --example auth_plugin -- --address /tmp/auth.sock

.PHONY: run-ratelimit
run-ratelimit:
	cargo run --example rate_limit_plugin -- --address /tmp/ratelimit.sock

.PHONY: doc
doc:
	cargo doc --no-deps --open

.PHONY: coverage
coverage:
	cargo tarpaulin --out Html --output-dir coverage/

.PHONY: static
static:
	cargo build --release --target x86_64-unknown-linux-musl
