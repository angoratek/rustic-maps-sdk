//! The committed contract dumps must be the frozen contract's model, and the
//! model must carry every marker the contract-sync gates inspect.

use std::fs;
use std::path::{Path, PathBuf};

use rustic_maps_contract_dump::{
    ContractModel, TypeModel, contract_json, parse_contract, parse_contract_without_interface,
};

/// The crate name every binding parses the contract under.
const CRATE_NAME: &str = "rustic_maps";
/// The native surface interface the WebAssembly contract drops.
const SURFACE_INTERFACE_NAME: &str = "MapView";

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn frozen_contract() -> String {
    read(&repository_root().join("crates/rustic-maps-native-core/src/rustic_maps.udl"))
}

fn wasm_contract() -> String {
    read(&repository_root().join("crates/rustic-maps-native-core/src/rustic_maps_wasm.udl"))
}

fn committed_frozen_dump() -> String {
    read(&repository_root().join("platform/contract/rustic_maps.contract.json"))
}

fn committed_wasm_dump() -> String {
    read(&repository_root().join("platform/contract/rustic_maps_wasm.contract.json"))
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?} must be readable: {error}"))
}

fn interface<'model>(
    model: &'model ContractModel,
    name: &str,
) -> &'model rustic_maps_contract_dump::InterfaceModel {
    model
        .interfaces
        .iter()
        .find(|interface| interface.name == name)
        .unwrap_or_else(|| panic!("the contract must declare `{name}`"))
}

#[test]
fn the_committed_dumps_are_a_fresh_parse() {
    assert_eq!(
        committed_frozen_dump(),
        contract_json(&frozen_contract(), CRATE_NAME).unwrap(),
        "platform/contract/rustic_maps.contract.json is stale; run scripts/regenerate-contract-dump.sh",
    );
    assert_eq!(
        committed_wasm_dump(),
        contract_json(&wasm_contract(), CRATE_NAME).unwrap(),
        "platform/contract/rustic_maps_wasm.contract.json is stale; run scripts/regenerate-contract-dump.sh",
    );
}

#[test]
fn the_wasm_dump_is_the_frozen_dump_without_the_surface_interface() {
    let frozen = parse_contract(&frozen_contract(), CRATE_NAME).unwrap();
    let expected =
        parse_contract_without_interface(&frozen_contract(), CRATE_NAME, SURFACE_INTERFACE_NAME)
            .unwrap();
    let wasm = parse_contract(&wasm_contract(), CRATE_NAME).unwrap();

    assert!(
        frozen
            .interfaces
            .iter()
            .any(|interface| interface.name == SURFACE_INTERFACE_NAME),
        "the frozen contract must declare the `{SURFACE_INTERFACE_NAME}` interface",
    );
    assert!(
        wasm.interfaces
            .iter()
            .all(|interface| interface.name != SURFACE_INTERFACE_NAME),
        "the WebAssembly contract must not declare the `{SURFACE_INTERFACE_NAME}` interface",
    );
    assert_eq!(
        wasm, expected,
        "the WebAssembly contract must be the frozen contract minus `{SURFACE_INTERFACE_NAME}` and its members",
    );
}

#[test]
fn the_dump_records_arguments_return_types_async_and_throws() {
    let model = parse_contract(&frozen_contract(), CRATE_NAME).unwrap();

    let geocoding = interface(&model, "GeocodingProvider");
    let forward = geocoding
        .methods
        .iter()
        .find(|method| method.name == "forward_geocode")
        .expect("the geocoding contract declares `forward_geocode`");
    assert!(forward.is_async, "`forward_geocode` is marked [Async]");
    assert_eq!(
        forward.arguments[0].name, "address_text",
        "the dump records the argument name",
    );
    assert!(matches!(forward.arguments[0].ty, TypeModel::String));
    assert!(
        matches!(forward.returns, Some(TypeModel::Sequence { .. })),
        "the dump records structured return types",
    );
    assert!(
        matches!(forward.throws, Some(TypeModel::Enum { ref name }) if name == "SdkError"),
        "the dump records the `Throws=` marker",
    );

    let camera = interface(&model, "MapCamera");
    assert!(
        camera
            .constructors
            .iter()
            .any(|constructor| constructor.name == "new"),
        "the dump records constructors on the interface they build",
    );

    let sdk_error = model
        .errors
        .iter()
        .find(|error| error.name == "SdkError")
        .expect("the dump separates errors from enums");
    assert!(
        sdk_error
            .variants
            .iter()
            .any(|variant| variant.name == "InvalidCoordinateInput"),
        "the dump records error variants",
    );
}

#[test]
fn a_representative_contract_edit_changes_the_dump() {
    let contract = frozen_contract();
    let baseline = contract_json(&contract, CRATE_NAME).unwrap();

    let renamed = contract.replacen(
        "string get_sdk_compiled_version();",
        "string get_sdk_version();",
        1,
    );
    assert_ne!(renamed, contract, "the edit anchor must exist exactly once");
    let renamed_dump = contract_json(&renamed, CRATE_NAME).unwrap();
    assert_ne!(
        renamed_dump, baseline,
        "renaming a contract function must change the dump, so the round-trip gate fails",
    );

    let retyped = contract.replacen(
        "NormalizedWorldCoordinate coordinate_to_normalized_world(GeographicCoordinate coordinate);",
        "ScreenPoint coordinate_to_normalized_world(GeographicCoordinate coordinate);",
        1,
    );
    assert_ne!(retyped, contract, "the edit anchor must exist exactly once");
    let retyped_model = parse_contract(&retyped, CRATE_NAME).unwrap();
    let projected = retyped_model
        .functions
        .iter()
        .find(|function| function.name == "coordinate_to_normalized_world")
        .unwrap();
    assert!(
        matches!(
            projected.returns,
            Some(TypeModel::Record { ref name }) if name == "ScreenPoint",
        ),
        "changing a return type must be visible in the model",
    );
    assert_ne!(
        contract_json(&retyped, CRATE_NAME).unwrap(),
        baseline,
        "changing a return type must change the dump",
    );
}

#[test]
fn removing_an_undeclared_interface_is_an_error() {
    let error =
        parse_contract_without_interface(&frozen_contract(), CRATE_NAME, "MissingInterface")
            .expect_err("the split must fail when the interface is absent");
    assert!(
        error.to_string().contains("MissingInterface"),
        "the error names the missing interface: {error}",
    );
}
