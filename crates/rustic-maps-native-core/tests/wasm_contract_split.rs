//! The committed WebAssembly contract must be exactly the frozen contract
//! minus the native surface interface, so `ubrn`'s on-disk lookup and the wasm
//! scaffolding generation consume the same file and a contract edit cannot
//! drift away from the browser generation input.
//!
//! Both files are read with the real UniFFI UDL parser and compared as
//! contract models, so whitespace, comments and docstrings never decide the
//! split: only a declared member or type that differs does.

use rustic_maps_contract_dump::{ContractModel, parse_contract, parse_contract_without_interface};

/// The frozen contract the native and React Native bindings compile whole.
const FROZEN_CONTRACT: &str = include_str!("../src/rustic_maps.udl");

/// The committed generation input for the WebAssembly scaffolding and the
/// browser bindings.
const WASM_CONTRACT: &str = include_str!("../src/rustic_maps_wasm.udl");

/// The crate name the contract is parsed under.
const CRATE_NAME: &str = "rustic_maps";

/// The native surface interface the WebAssembly module does not compile.
const SURFACE_INTERFACE_NAME: &str = "MapView";

fn frozen_model() -> ContractModel {
    parse_contract(FROZEN_CONTRACT, CRATE_NAME).expect("the frozen contract must parse")
}

fn wasm_model() -> ContractModel {
    parse_contract(WASM_CONTRACT, CRATE_NAME).expect("the WebAssembly contract must parse")
}

#[test]
fn the_committed_wasm_contract_is_the_frozen_contract_without_the_surface_interface() {
    let expected =
        parse_contract_without_interface(FROZEN_CONTRACT, CRATE_NAME, SURFACE_INTERFACE_NAME)
            .expect("the frozen contract must declare the surface interface");
    assert_eq!(
        wasm_model(),
        expected,
        "src/rustic_maps_wasm.udl must be regenerated from src/rustic_maps.udl: \
         it is the frozen contract with the `MapView` interface and its members removed"
    );
}

#[test]
fn the_wasm_contract_keeps_every_other_interface_and_dictionary() {
    let frozen = frozen_model();
    let wasm = wasm_model();

    assert!(
        frozen
            .interfaces
            .iter()
            .any(|interface| interface.name == SURFACE_INTERFACE_NAME),
        "the frozen contract must carry the surface interface"
    );
    assert!(
        wasm.interfaces
            .iter()
            .all(|interface| interface.name != SURFACE_INTERFACE_NAME),
        "the WebAssembly contract must not carry the surface interface"
    );
    assert_eq!(
        wasm.interfaces.len(),
        frozen.interfaces.len() - 1,
        "the WebAssembly contract drops exactly the surface interface"
    );

    for name in [
        "MapSdk",
        "MapCamera",
        "Navigator",
        "RouteSimulator",
        "GeocodingProvider",
        "RasterTileProvider",
    ] {
        assert!(
            frozen
                .interfaces
                .iter()
                .any(|interface| interface.name == name),
            "the frozen contract must carry interface {name}"
        );
        assert!(
            wasm.interfaces
                .iter()
                .any(|interface| interface.name == name),
            "the WebAssembly contract must keep interface {name}"
        );
    }

    for name in ["FrameStatistics", "MapOverlay", "SurfaceHandle"] {
        assert!(
            frozen
                .dictionaries
                .iter()
                .any(|dictionary| dictionary.name == name),
            "the frozen contract must carry dictionary {name}"
        );
        assert!(
            wasm.dictionaries
                .iter()
                .any(|dictionary| dictionary.name == name),
            "the WebAssembly contract must keep dictionary {name}"
        );
    }
}
