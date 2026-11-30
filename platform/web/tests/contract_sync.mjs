// Contract-sync test: the browser surface is generated from the frozen UniFFI
// contract, so the gate asserts the two facts a generation drift would break.
//
//   1. The committed WebAssembly contract model
//      (`platform/contract/rustic_maps_wasm.contract.json`) is exactly the
//      frozen contract model (`platform/contract/rustic_maps.contract.json`)
//      minus the native surface `MapView` interface and its members. The
//      models are produced from the UDL files once by
//      `rustic-maps-contract-dump`, which reads them with the real UniFFI
//      parser; this test never parses UDL text.
//   2. The generated package (`platform/web/generated`) is the published
//      browser module: it exports every interface and namespace function the
//      WebAssembly model declares, carries the wasm-bindgen canvas glue with
//      the distinct `BrowserMapView`, does not carry the stripped contract
//      `MapView`, and matches the workspace version.
//
// The committed models are kept current by the producer's tests, which the
// workspace `cargo test` runs and which fail when either dump is stale.
//
// Run directly (no server or browser involved); the package must have been
// built by `scripts/build-wasm2-package.sh`:
//   node --test platform/web/tests/contract_sync.mjs
// Playwright also runs it through its `globalSetup`, which builds the package
// first.

import { strict as assert } from 'node:assert';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

const TEST_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const REPOSITORY_ROOT = path.resolve(TEST_DIRECTORY, '..', '..', '..');

const FROZEN_MODEL_PATH = path.join(
  REPOSITORY_ROOT,
  'platform',
  'contract',
  'rustic_maps.contract.json',
);
const WASM_MODEL_PATH = path.join(
  REPOSITORY_ROOT,
  'platform',
  'contract',
  'rustic_maps_wasm.contract.json',
);
const PACKAGE_DIRECTORY = path.join(REPOSITORY_ROOT, 'platform', 'web', 'generated');
const NPM_MANIFEST_PATH = path.join(REPOSITORY_ROOT, 'platform', 'web', 'npm', 'package.json');
const WORKSPACE_MANIFEST_PATH = path.join(REPOSITORY_ROOT, 'Cargo.toml');

/** The schema version the producer emits; a consumer must notice a bump. */
const CONTRACT_SCHEMA_VERSION = 1;
/** The contract namespace every binding shares. */
const CONTRACT_NAMESPACE = 'rustic_maps';
/** The native surface interface the WebAssembly module does not compile. */
const SURFACE_INTERFACE_NAME = 'MapView';
/** The distinct wasm-bindgen canvas class the page owns. */
const BROWSER_CANVAS_CLASS_NAME = 'BrowserMapView';

/**
 * Reads one committed contract model and asserts the document identity.
 * @param {string} model_path The JSON document path.
 * @returns {object}
 */
function load_contract_model(model_path) {
  assert.ok(
    existsSync(model_path),
    `the contract model ${model_path} is missing; run scripts/regenerate-contract-dump.sh`,
  );
  const model = JSON.parse(readFileSync(model_path, 'utf8'));
  assert.equal(
    model.schema_version,
    CONTRACT_SCHEMA_VERSION,
    `the contract model ${model_path} has an unexpected schema version`,
  );
  assert.equal(
    model.namespace,
    CONTRACT_NAMESPACE,
    `the contract model ${model_path} must describe the ${CONTRACT_NAMESPACE} namespace`,
  );
  return model;
}

/**
 * Returns the model with one interface removed. An interface owns its
 * constructors and methods in the model, so removing it removes its members.
 * @param {object} model The frozen contract model.
 * @param {string} interface_name The interface to remove.
 * @returns {object}
 */
function without_interface(model, interface_name) {
  const remaining_interfaces = model.interfaces.filter(
    (interface_) => interface_.name !== interface_name,
  );
  assert.equal(
    remaining_interfaces.length,
    model.interfaces.length - 1,
    `the frozen contract must carry exactly one \`${interface_name}\` interface`,
  );
  return { ...model, interfaces: remaining_interfaces };
}

/**
 * Converts a contract snake_case member name to the camelCase the generated
 * JavaScript module exports.
 * @param {string} snake_name The contract name.
 * @returns {string}
 */
function camel_case(snake_name) {
  return snake_name.replace(/_([a-z0-9])/g, (_match, letter) => letter.toUpperCase());
}

/**
 * The class name the generated JavaScript module declares for an interface.
 * Struct interfaces keep their name; trait and callback interfaces are
 * generated with an `Impl` suffix because application code implements them.
 * @param {object} interface_ One model interface.
 * @returns {string}
 */
function generated_interface_class_name(interface_) {
  return interface_.implementation === 'struct'
    ? interface_.name
    : `${interface_.name}Impl`;
}

/** The workspace version from the root manifest. */
function workspace_version() {
  const version_match = readFileSync(WORKSPACE_MANIFEST_PATH, 'utf8')
    .match(/^version = "([^"]+)"$/m);
  assert.ok(version_match !== null, 'the workspace manifest declares a version');
  return version_match[1];
}

/** Asserts the WebAssembly model is the frozen model minus the surface interface. */
function assert_wasm_contract_is_the_split() {
  const frozen_model = load_contract_model(FROZEN_MODEL_PATH);
  const wasm_model = load_contract_model(WASM_MODEL_PATH);
  assert.deepStrictEqual(
    wasm_model,
    without_interface(frozen_model, SURFACE_INTERFACE_NAME),
    'platform/contract/rustic_maps_wasm.contract.json must be '
      + 'platform/contract/rustic_maps.contract.json without the '
      + `\`${SURFACE_INTERFACE_NAME}\` interface: regenerate the models with `
      + 'scripts/regenerate-contract-dump.sh',
  );
}

/** Asserts the generated package carries the published browser surface. */
function assert_generated_package_identity() {
  assert.ok(
    existsSync(PACKAGE_DIRECTORY),
    'the generated browser package is missing; run scripts/build-wasm2-package.sh first',
  );
  for (const file_name of [
    'index.js',
    'rustic_maps.js',
    'rustic_maps-ffi.js',
    'rustic_maps_bg.js',
    'rustic_maps.wasm',
  ]) {
    assert.ok(
      existsSync(path.join(PACKAGE_DIRECTORY, file_name)),
      `the generated browser package is missing ${file_name}`,
    );
  }

  const index_text = readFileSync(path.join(PACKAGE_DIRECTORY, 'index.js'), 'utf8');
  assert.ok(
    index_text.includes('uniffiInitAsync'),
    'the generated entrypoint exports uniffiInitAsync',
  );

  const wasm_model = load_contract_model(WASM_MODEL_PATH);
  const contract_text = readFileSync(path.join(PACKAGE_DIRECTORY, 'rustic_maps.js'), 'utf8');
  for (const interface_ of wasm_model.interfaces) {
    const class_name = generated_interface_class_name(interface_);
    assert.ok(
      contract_text.includes(`class ${class_name}`),
      `the generated contract module carries the ${class_name} interface`,
    );
  }
  for (const function_ of wasm_model.functions) {
    const exported_name = camel_case(function_.name);
    assert.ok(
      contract_text.includes(exported_name),
      `the generated contract module exports the ${exported_name} function`,
    );
  }
  assert.ok(
    !contract_text.includes(`class ${SURFACE_INTERFACE_NAME}`),
    `the generated contract module must not carry the stripped ${SURFACE_INTERFACE_NAME} interface`,
  );

  const canvas_text = readFileSync(path.join(PACKAGE_DIRECTORY, 'rustic_maps_bg.js'), 'utf8');
  assert.ok(
    canvas_text.includes(BROWSER_CANVAS_CLASS_NAME),
    `the wasm-bindgen glue exports the ${BROWSER_CANVAS_CLASS_NAME} canvas class`,
  );

  // The signature table names every contract member the module must export; a
  // `MapView` entry means the generation read the frozen UDL instead of the
  // stripped WebAssembly one.
  const signature_table_text = readFileSync(
    path.join(PACKAGE_DIRECTORY, 'rustic_maps-ffi.js'),
    'utf8',
  );
  assert.ok(
    !new RegExp(`\\b${SURFACE_INTERFACE_NAME}\\b`).test(signature_table_text),
    `the generated signature table must not name the stripped ${SURFACE_INTERFACE_NAME} interface`,
  );

  const manifest = JSON.parse(readFileSync(NPM_MANIFEST_PATH, 'utf8'));
  assert.equal(manifest.name, '@angoratek/rustic-maps-sdk-web', 'the npm package identity');
  assert.equal(
    manifest.version,
    workspace_version(),
    'the npm package version matches the workspace version',
  );
}

/**
 * Runs every contract-sync comparison; throws on the first drift. Shared by
 * the `node --test` registration and the Playwright `globalSetup`.
 */
export function run_contract_sync_checks() {
  assert_wasm_contract_is_the_split();
  assert_generated_package_identity();
}

/** The `node --test` suite name of the parity assertions. */
const CONTRACT_SYNC_TEST_NAME =
  'the browser surface is generated from the frozen contract';

// Run the suite only when this file is the entry point; the Playwright
// `globalSetup` imports the exported runner instead.
const RUNNING_AS_ENTRY = process.argv[1] !== undefined
  && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url;

if (RUNNING_AS_ENTRY) {
  test(CONTRACT_SYNC_TEST_NAME, () => {
    run_contract_sync_checks();
  });
}
