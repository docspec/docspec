# Default recipe: run all checks (what CI does)
default: fmt clippy test doc build

# Format all Rust code
fmt:
    cargo fmt --all

# Check formatting without modifying files
fmt-check:
    cargo fmt --all --check

# Run clippy with workspace-wide strict lints
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Lint and doc-test each docspec feature selection on its own (the CI `features` job)
features:
    #!/usr/bin/env bash
    set -euo pipefail
    for features in \
        "" markdown html docx odt json \
        blocknote-writer oxa-writer html-writer pandoc-native-writer markdown-writer \
        docx,markdown-writer all-readers all-writers full
    do
        echo "== --no-default-features --features '$features'"
        cargo clippy -p docspec --no-default-features --features "$features" --all-targets -- -D warnings
        cargo test --doc -p docspec --no-default-features --features "$features"
    done

# Build the entire workspace
build:
    cargo build --workspace

# Build in release mode
release:
    cargo build --workspace --release

# Run all tests
test:
    cargo test --workspace

# Check documentation builds without warnings
# To open in browser, run `just doc -- --open`
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# Run coverage and produce a report.
# --ignore-filename-regex excludes binary/WASM entry points per TESTING.md tolerance:
# CLI and WASM entry points are integration-tested via smoke tests but cannot be covered
# by unit tests (no testable main() or wasm_bindgen entry points).
# Coverage is informational: new code is held to 98% in review; workspace totals are not gated.
coverage:
    cargo llvm-cov --workspace --lcov --output-path lcov.info \
        --ignore-filename-regex "src/bin/|bindings/[^/]+/src/lib\.rs"
    cargo llvm-cov report \
        --ignore-filename-regex "src/bin/|bindings/[^/]+/src/lib\.rs"

# Run coverage and open HTML report
coverage-html:
    cargo llvm-cov --workspace --html \
        --ignore-filename-regex "src/bin/|bindings/[^/]+/src/lib\.rs"
    cargo llvm-cov report \
        --ignore-filename-regex "src/bin/|bindings/[^/]+/src/lib\.rs"

# Check spelling with typos
typos:
    typos

# Check TOML formatting
taplo:
    taplo fmt --check

# Build the WASM artifact for browser use (debug)
wasm:
    wasm-pack build --dev --target web bindings/wasm

# Build the WASM artifact for browser use (release)
wasm-release:
    wasm-pack build --release --target web bindings/wasm

# Build the @docspec/wasm npm package (Node and web builds) into bindings/wasm/dist
wasm-package:
    rm -rf bindings/wasm/dist
    wasm-pack build --release --target nodejs --out-dir dist/node bindings/wasm
    wasm-pack build --release --target web --out-dir dist/web bindings/wasm
    node bindings/wasm/packaging/assemble.mjs

# Verify and install the @docspec/wasm package, convert a DOCX through every entry point, test the publish job's scripts
wasm-smoke: wasm-package
    node bindings/wasm/packaging/smoke.mjs
    node bindings/wasm/packaging/dist-tag.test.mjs
    node bindings/wasm/packaging/verify-artifact.test.mjs

# Clean build artifacts
clean:
    cargo clean
