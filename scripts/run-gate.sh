#!/bin/sh
# Runs the full verification gate once, outside a push, and records a stamp
# keyed on the tree it checked. The pre-push hook accepts that stamp and
# returns immediately, so a push never holds the transport open for the
# gate's duration while the remote waits for the pack.
#
# The gate covers the Rust checks CI runs on every push, with the same feature
# sets: the full workspace lints on all targets with every feature, the test
# suite with every feature, the benchmark-feature budget test and the runnable
# rustdoc examples. A stamp is written only when every step passed and the
# working tree matches the commit, so a stamp always names a tree that was
# actually checked.
#
#     scripts/run-gate.sh          # gate this tree, write its stamp
#     git push                     # hook finds the stamp, returns at once
#
# Bypass a single push with MAPS_SDK_SKIP_HOOKS=1, as the hook documents.
set -eu

repository_root=$(git rev-parse --show-toplevel)
cd "$repository_root"

gate() {
    gate_name="$1"
    shift
    printf '\n==> maps-sdk gate: %s\n' "$gate_name"
    if ! "$@"; then
        printf '\nmaps-sdk gate: the %s step failed (output above). Fix it and run the gate again.\n' "$gate_name"
        exit 1
    fi
}

gate 'cargo fmt' cargo fmt --all --check
gate 'cargo clippy' cargo clippy --workspace --all-targets --all-features -- -D warnings
gate 'cargo test' cargo test --workspace --all-features
gate 'cargo test (bench feature)' cargo test -p rustic-maps-core --features bench
gate 'cargo test (rustdoc)' cargo test --workspace --doc
gate 'style artifact converter' node scripts/convert-vector-style-artifacts.mjs --check

# The browser closure compiles only under the wasm32 target, so a native
# clippy pass never sees it. The CI workflow lints this exact crate set;
# running it here keeps a wasm-only breakage from reaching the remote.
if ! rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
    printf '\nmaps-sdk gate: the wasm32-unknown-unknown target is not installed; run: rustup target add wasm32-unknown-unknown\n'
    exit 1
fi
gate 'wasm closure clippy' cargo clippy --target wasm32-unknown-unknown --lib \
    -p geospatial-types \
    -p geospatial-traits \
    -p rustic-maps-offline-graph-archive \
    -p rustic-maps-core \
    -p rustic-maps-rendering \
    -p rustic-maps-navigation \
    -p rustic-maps-positioning \
    -p rustic-maps-web-bindings \
    -p rustic-maps-vector-tiles \
    -p rustic-maps-style \
    -p rustic-maps-glyphs \
    -p everymap-providers-photon \
    -p everymap-core \
    -p everymap-providers-mapquest \
    -p everymap-providers-url-template-vector \
    -p everymap-providers-url-template-raster \
    -- -D warnings

printf '\nmaps-sdk gate: every gate step is green.\n'

if [ -n "$(git status --porcelain)" ]; then
    printf '%s\n' 'maps-sdk gate: the working tree has uncommitted changes, so no stamp was written.'
    exit 0
fi

head_tree=$(git rev-parse --verify HEAD^{tree})
stamp_directory=$(git rev-parse --git-path maps-sdk-gate-stamps)
mkdir -p "$stamp_directory"
date -u +%Y-%m-%dT%H:%M:%SZ > "$stamp_directory/$head_tree"
printf 'maps-sdk gate: stamp written for tree %s.\n' "$head_tree"
