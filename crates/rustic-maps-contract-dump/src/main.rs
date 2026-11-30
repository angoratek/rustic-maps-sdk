//! Emits the stable JSON model of a UDL contract.
//!
//! ```text
//! rustic-maps-contract-dump <udl-path> [--output <path>]
//! ```
//!
//! The document goes to stdout unless `--output` names a file. Run it through
//! `scripts/regenerate-contract-dump.sh` to refresh the committed dumps after
//! a contract edit.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use rustic_maps_contract_dump::contract_json;

/// The crate name the contract is parsed under; it is the contract namespace
/// and the module path every binding shares.
const CRATE_NAME: &str = "rustic_maps";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rustic-maps-contract-dump: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments = env::args().skip(1);
    let contract_path = arguments
        .next()
        .ok_or_else(|| usage("a UDL path is required"))?;
    let mut output_path = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--output" => {
                let value = arguments
                    .next()
                    .ok_or_else(|| usage("--output needs a path"))?;
                output_path = Some(PathBuf::from(value));
            }
            other => return Err(usage(&format!("unknown argument `{other}`"))),
        }
    }

    let udl = fs::read_to_string(&contract_path)
        .map_err(|error| format!("cannot read {contract_path}: {error}"))?;
    let document = contract_json(&udl, CRATE_NAME)
        .map_err(|error| format!("cannot parse {contract_path}: {error}"))?;

    match output_path {
        Some(path) => {
            fs::write(&path, document).map_err(|error| format!("cannot write {path:?}: {error}"))
        }
        None => {
            print!("{document}");
            Ok(())
        }
    }
}

fn usage(detail: &str) -> String {
    format!("{detail}\nusage: rustic-maps-contract-dump <udl-path> [--output <path>]")
}
