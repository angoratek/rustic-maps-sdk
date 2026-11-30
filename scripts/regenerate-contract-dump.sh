#!/usr/bin/env bash
# Regenerates the committed contract models from the two UDL files.
#
#   platform/contract/rustic_maps.contract.json      <- src/rustic_maps.udl
#   platform/contract/rustic_maps_wasm.contract.json <- src/rustic_maps_wasm.udl
#
# The models are the machine-readable form the contract-sync gates read. The
# producer parses each UDL once with the real UniFFI reader, so regenerate both
# files whenever the frozen contract or its WebAssembly split changes, then
# review the JSON diff. The workspace tests fail when either file is stale.
set -euo pipefail

readonly REPOSITORY_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly CONTRACT_DIRECTORY="${REPOSITORY_ROOT}/platform/contract"
readonly NATIVE_CORE_CONTRACT_DIRECTORY="${REPOSITORY_ROOT}/crates/rustic-maps-native-core/src"

mkdir -p "${CONTRACT_DIRECTORY}"

cargo run --quiet --manifest-path "${REPOSITORY_ROOT}/Cargo.toml" \
    -p rustic-maps-contract-dump -- \
    "${NATIVE_CORE_CONTRACT_DIRECTORY}/rustic_maps.udl" \
    --output "${CONTRACT_DIRECTORY}/rustic_maps.contract.json"

cargo run --quiet --manifest-path "${REPOSITORY_ROOT}/Cargo.toml" \
    -p rustic-maps-contract-dump -- \
    "${NATIVE_CORE_CONTRACT_DIRECTORY}/rustic_maps_wasm.udl" \
    --output "${CONTRACT_DIRECTORY}/rustic_maps_wasm.contract.json"

printf 'regenerated %s/rustic_maps.contract.json and %s/rustic_maps_wasm.contract.json\n' \
    "${CONTRACT_DIRECTORY}" "${CONTRACT_DIRECTORY}"
