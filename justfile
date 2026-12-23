@_default:
    just --list

# Compile
assemble:
    cargo build

# Run tests
test:
    cargo test

# Lint and format check
lint:
    cargo clippy -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items
    cargo rustdoc --bin upskill -- -D warnings --document-private-items
    cargo fmt -- --check
    prim fmt --check --exclude 'tests/fixtures/**'
    prim lint .
    shellcheck install.sh bootstrap
    shellcheck --shell=sh --exclude=SC1007,SC3067 src/pack/rule.sh
    python3 scripts/test-precommit-hook.py
    PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts/tests -p 'test_*.py'

# Pre-push checks: changed-file hygiene, Clippy, and type checking.
sanity:
    prim lint --since "$(git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' 2>/dev/null || printf 'origin/main')"
    cargo clippy --all-targets -- -D warnings
    cargo check --all-targets --locked

# Validate commits in a pull request range.
ci-commits base head:
    git std lint --range "{{base}}..{{head}}"

# Check all targets against the minimum supported Rust version.
msrv-check:
    cargo +1.85.0 check --locked --all-targets

# Run all checks (test + lint)
check: test lint docs-check

# Assemble + check
build: assemble check

# Validate commits on branch and build — run before PR
verify: check build

# Format Rust and Markdown
fmt:
    cargo fmt
    prim fmt --exclude 'tests/fixtures/**'

# Smoke test of installed content against the real clients (release build)
smoke *args:
    cargo build --release
    python3 scripts/qualify-native-instructions.py --smoke --upskill target/release/upskill {{args}}

# Generate and open rustdoc
doc:
    cargo doc --open

# Generate man pages into target/man/ (one .1 per command)
man:
    cargo run --example mangen --release --quiet

# Build the mdBook docs into book/
book:
    mdbook build

# Check repository links, rendered book and publication isolation
docs-check:
    python3 scripts/test-check-docs.py
    python3 scripts/check-docs.py

# Serve the mdBook docs with live reload (opens in browser)
book-serve:
    mdbook serve --open

# Bump version, update changelog, commit, and tag
release:
    git std bump

# Publish crate to crates.io
publish: check
    cargo publish

# Remove build artifacts
clean:
    cargo clean
