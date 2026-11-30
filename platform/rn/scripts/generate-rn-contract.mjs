#!/usr/bin/env node
// Generates the curated React Native bridge's declaration and ordinal layers
// from the frozen UDL, and round-trips both against the ubrn-generated
// TypeScript declarations.
//
// The package's `MapsSdk` proxy speaks lower-camel enums and plain JSON
// record shapes across the JSON bridge. Both are contract data: an enum's
// ordinal is its declaration order, and a record's fields are the contract
// dictionary's fields carried as JSON. Keeping either by hand lets the bridge
// drift from the contract (an enum reorder once rejected a valid overlay on
// iOS, and a record field added to the UDL never reached the bridge). This
// script derives both from the UDL:
//
//   * `src/generated/rustic_maps-ordinals.ts` — the curated lower-camel enums
//     and their ordinal lookups.
//   * `src/generated/rustic_maps-declarations.ts` — the JSON bridge's record
//     shapes, one interface per contract dictionary the bridge exposes.
//   * `ios/generated/MapsSdkContractOrdinals.generated.swift` — the ordinal
//     mapping the iOS JSON codec uses, so its hand-written `switch` cases
//     become generated.
//
// The round-trip gate compares every UDL enum's variants and order with the
// generated TypeScript enum, and every curated record's UDL fields with the
// generated TypeScript record. A disagreement fails the generation. When the
// Swift bindings are present, the gate also compares every Generated Swift
// enum's case order with the UDL, so the emitted Swift ordinal map cannot
// disagree with the declaration it maps onto.
//
// Usage:
//   node platform/rn/scripts/generate-rn-contract.mjs \
//     --udl <frozen-udl-path> --project-root <platform/rn> \
//     [--swift-binding <generated-rustic_maps.swift>]
//
// The optional `--swift-binding` adds the Swift case-order round-trip and is
// passed by the native build once it has produced a fresh binding; a plain
// generation skips it so a stale local binding cannot fail a contract change
// before the native build regenerates it.
//
// The output is written into the project root. The generation step runs this
// after ubrn, so the drift check in `scripts/generate-rn-bindings.sh`
// compares every output byte-for-byte.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { parseUdl } from "../../../scripts/generate-api-reference.mjs";

const ORDINALS_OUTPUT_RELATIVE_PATH = "src/generated/rustic_maps-ordinals.ts";
const DECLARATIONS_OUTPUT_RELATIVE_PATH =
  "src/generated/rustic_maps-declarations.ts";
const SWIFT_ORDINALS_OUTPUT_RELATIVE_PATH =
  "ios/generated/MapsSdkContractOrdinals.generated.swift";
const GENERATED_TYPESCRIPT_RELATIVE_PATH = "src/generated/rustic_maps.ts";

/**
 * One curated lower-camel enum: the UDL enum behind it and the emitted names.
 */
const CURATED_ORDINAL_ENUMS = [
  {
    udlName: "RegionDownloadPhase",
    constantName: "regionDownloadPhasesByOrdinal",
    typeName: "RegionDownloadPhase",
  },
  {
    udlName: "PositionSourceError",
    constantName: "positionSourceFailureReasonsByOrdinal",
    typeName: "PositionSourceFailureReason",
  },
];

/**
 * How a record's optional fields are shaped for the JSON bridge:
 *
 *   * `required-null` — present and `| null` (the native side always writes
 *     the key, with null when the contract value is absent).
 *   * `optional-null` — absent or `| null` (the bridge never sends the key
 *     when there is no value).
 *   * `optional` — absent only.
 */
const BRIDGE_OPTIONAL_STYLES = {
  requiredNull: "required-null",
  optionalNull: "optional-null",
  optional: "optional",
};

/** The named scalar UDL types the JSON bridge carries as JavaScript numbers. */
const JSON_NUMBER_UDL_TYPES = new Set([
  "double",
  "float",
  "u8",
  "u16",
  "u32",
  "u64",
  "i8",
  "i16",
  "i32",
  "i64",
]);

/**
 * One contract dictionary the curated bridge exposes, its public bridge name
 * and the bridge's optional-field shape. The record's fields and their types
 * always come from the UDL; the config only names the surface and its JSON
 * convention.
 */
const CURATED_RECORDS = [
  {
    udlName: "PositionFix",
    emitName: "DevicePositionFix",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.requiredNull,
    note:
      "The name is deliberately distinct from the generated contract record\n" +
      "`PositionFix`: the bridge always carries every key, with null where the\n" +
      "source reported no value.",
  },
  {
    udlName: "UrlTemplateRasterTileSource",
    emitName: "UrlTemplateRasterTileSourceDefinition",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
    note:
      "The name is deliberately distinct from the generated contract record of\n" +
      "the same concept: this is the plain JSON shape the proxy sends across the\n" +
      "bridge, and a public type may not share the generated record's name.",
  },
  {
    udlName: "UrlTemplateVectorTileSource",
    emitName: "UrlTemplateVectorTileSource",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "VectorTileSourceStatus",
    emitName: "VectorTileSourceStatus",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "RegionDefinition",
    emitName: "RegionDefinition",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "RegionRecord",
    emitName: "RegionRecord",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "RegionDownloadProgress",
    emitName: "RegionDownloadProgress",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "RegionRemovalReport",
    emitName: "RegionRemovalReport",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "TrafficFlowCacheStatistics",
    emitName: "TrafficFlowCacheStatistics",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optionalNull,
  },
  {
    udlName: "TileCacheStatistics",
    emitName: "TileCacheStatistics",
    optionalStyle: BRIDGE_OPTIONAL_STYLES.optional,
  },
];

/** Parses the generator's command-line arguments. */
function parseArguments(argv) {
  const parsedArguments = {
    udlPath: null,
    projectRoot: null,
    swiftBindingPath: null,
  };
  for (let index = 0; index < argv.length; index += 1) {
    switch (argv[index]) {
      case "--udl":
        parsedArguments.udlPath = argv[index + 1];
        index += 1;
        break;
      case "--project-root":
        parsedArguments.projectRoot = argv[index + 1];
        index += 1;
        break;
      case "--swift-binding":
        parsedArguments.swiftBindingPath = argv[index + 1];
        index += 1;
        break;
      default:
        throw new Error(`unknown argument: ${argv[index]}`);
    }
  }
  if (!parsedArguments.udlPath || !parsedArguments.projectRoot) {
    throw new Error("usage: --udl <path> --project-root <directory>");
  }
  return parsedArguments;
}

/** Converts a contract `snake_case` member name to the bridge's camelCase. */
export function camelCaseMember(snakeCaseName) {
  return snakeCaseName.replace(/_([a-z0-9])/gu, (_match, character) =>
    character.toUpperCase(),
  );
}

/** Converts a contract enum variant to the curated lower-camel name. */
function lowerCamelCase(variant) {
  return variant.charAt(0).toLowerCase() + variant.slice(1);
}

/** Renders one UDL documentation block as a TypeScript JSDoc comment. */
function renderTypeScriptDoc(docLines, note, indentation) {
  if (docLines.length === 0 && !note) {
    return [];
  }
  const lines = [`${indentation}/**`];
  for (const docLine of docLines) {
    lines.push(`${indentation} *${docLine === "" ? "" : ` ${docLine}`}`);
  }
  if (note) {
    if (docLines.length > 0) {
      lines.push(`${indentation} *`);
    }
    for (const noteLine of note.split("\n")) {
      lines.push(`${indentation} * ${noteLine}`);
    }
  }
  lines.push(`${indentation} */`);
  return lines;
}

/** Renders one UDL documentation block as a Swift `///` comment. */
function renderSwiftDoc(docLines, indentation = "") {
  return docLines.map((docLine) =>
    docLine === "" ? `${indentation}///` : `${indentation}/// ${docLine}`,
  );
}

/** Parses the generated TypeScript enum variants, preserving declaration order. */
export function parseGeneratedTypeScriptEnums(typescriptSource) {
  const source = typescriptSource
    .replace(/\/\*[\s\S]*?\*\//gu, "")
    .replace(/^\s*\/\/.*$/gmu, "");
  const enums = new Map();
  const enumPattern =
    /^export enum\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{([\s\S]*?)\}/gmu;
  for (const match of source.matchAll(enumPattern)) {
    const variants = [];
    for (const line of match[2].split("\n")) {
      const trimmed = line.trim();
      if (!trimmed) {
        continue;
      }
      const member = trimmed.match(
        /^([A-Za-z_][A-Za-z0-9_]*)\s*(?:=\s*[^,]+)?,?$/u,
      );
      if (member) {
        variants.push(member[1]);
      }
    }
    enums.set(match[1], variants);
  }
  return enums;
}

/** Parses one generated TypeScript record alias's field names. */
export function parseGeneratedTypeScriptRecordFields(typescriptSource, name) {
  const pattern = new RegExp(
    `^export type ${name} = \\{([\\s\\S]*?)\\n\\};$`,
    "mu",
  );
  const match = typescriptSource.match(pattern);
  if (match === null) {
    return null;
  }
  const fields = [];
  for (const line of match[1].split("\n")) {
    const member = line.match(/^\s{2}([A-Za-z_][A-Za-z0-9_]*)(\?)?\s*:/u);
    if (member) {
      fields.push(member[1]);
    }
  }
  return fields;
}

/**
 * Parses the generated Swift enum case names, preserving declaration order.
 * Returns an empty map when the Swift binding is absent.
 */
export function parseGeneratedSwiftEnums(swiftSource) {
  const enums = new Map();
  const enumPattern = /(?:^|\n)public enum ([A-Za-z_][A-Za-z0-9_]*)[^{]*\{([\s\S]*?)\n\}/gu;
  for (const match of swiftSource.matchAll(enumPattern)) {
    const cases = [];
    for (const caseMatch of match[2].matchAll(/^\s*case\s+([A-Za-z_][A-Za-z0-9_]*)/gmu)) {
      cases.push(caseMatch[1]);
    }
    enums.set(match[1], cases);
  }
  return enums;
}

/**
 * Fails when the UDL enums and the generated TypeScript enums disagree on a
 * variant name or order.
 */
export function roundTripEnums(udlEnums, generatedEnums) {
  const problems = [];
  for (const udlEnum of udlEnums) {
    const generatedVariants = generatedEnums.get(udlEnum.name);
    if (!generatedVariants) {
      problems.push(
        `enum ${udlEnum.name} is in the UDL but not in the generated TypeScript`,
      );
      continue;
    }
    const udlVariants = udlEnum.variants.map((variant) => variant.name);
    if (
      udlVariants.length !== generatedVariants.length ||
      udlVariants.some((variant, index) => variant !== generatedVariants[index])
    ) {
      problems.push(
        `enum ${udlEnum.name} differs: UDL ${JSON.stringify(udlVariants)} but generated ${JSON.stringify(generatedVariants)}`,
      );
    }
  }
  return problems;
}

/**
 * Fails when a curated record's UDL fields and the generated TypeScript
 * record disagree on a field name or order.
 */
export function roundTripRecords(
  udlDictionaries,
  generatedTypescriptSource,
  curatedRecords = CURATED_RECORDS,
) {
  const problems = [];
  for (const record of curatedRecords) {
    const dictionary = udlDictionaries.find(
      (candidate) => candidate.name === record.udlName,
    );
    if (!dictionary) {
      problems.push(
        `record ${record.emitName} names the UDL dictionary ${record.udlName}, which is absent`,
      );
      continue;
    }
    const udlFields = dictionary.fields.map((field) =>
      camelCaseMember(field.name),
    );
    const generatedFields = parseGeneratedTypeScriptRecordFields(
      generatedTypescriptSource,
      record.udlName,
    );
    if (generatedFields === null) {
      problems.push(
        `record ${record.udlName} is in the UDL but not in the generated TypeScript`,
      );
      continue;
    }
    if (
      udlFields.length !== generatedFields.length ||
      udlFields.some((field, index) => field !== generatedFields[index])
    ) {
      problems.push(
        `record ${record.udlName} differs: UDL ${JSON.stringify(udlFields)} but generated ${JSON.stringify(generatedFields)}`,
      );
    }
  }
  return problems;
}

/**
 * Fails when the generated Swift enum case order disagrees with the UDL. The
 * emitted Swift ordinal map is only correct when the contract's declaration
 * order is the Swift binding's case order.
 */
export function roundTripSwiftEnums(udlEnums, generatedSwiftEnums) {
  if (generatedSwiftEnums.size === 0) {
    return [];
  }
  const problems = [];
  for (const udlEnum of udlEnums) {
    const swiftCases = generatedSwiftEnums.get(udlEnum.name);
    if (!swiftCases) {
      problems.push(
        `enum ${udlEnum.name} is in the UDL but not in the generated Swift binding`,
      );
      continue;
    }
    const expectedCases = udlEnum.variants.map((variant) =>
      lowerCamelCase(variant.name),
    );
    if (
      expectedCases.length !== swiftCases.length ||
      expectedCases.some((swiftCase, index) => swiftCase !== swiftCases[index])
    ) {
      problems.push(
        `enum ${udlEnum.name} differs: UDL ${JSON.stringify(expectedCases)} but generated Swift ${JSON.stringify(swiftCases)}`,
      );
    }
  }
  return problems;
}

/** Renders the curated lower-camel enum module. */
export function renderOrdinalsModule(udlEnums) {
  const lines = [
    "// Generated from the frozen UDL by the React Native generation step.",
    "// Do not edit: the generation round-trips every enum against the",
    "// generated bindings, so the curated bridge cannot invent an ordinal.",
    "",
  ];
  for (const curated of CURATED_ORDINAL_ENUMS) {
    const udlEnum = udlEnums.find((candidate) => candidate.name === curated.udlName);
    if (!udlEnum) {
      throw new Error(`the UDL does not declare enum ${curated.udlName}`);
    }
    const curatedVariants = udlEnum.variants.map((variant) =>
      lowerCamelCase(variant.name),
    );
    lines.push(`export const ${curated.constantName} = [`);
    for (const variant of curatedVariants) {
      lines.push(`  ${JSON.stringify(variant)},`);
    }
    lines.push("] as const;");
    lines.push(
      `export type ${curated.typeName} = (typeof ${curated.constantName})[number];`,
      "",
    );
  }
  return `${lines.join("\n")}`;
}

/** Renders a UDL type as the JSON bridge's TypeScript type. */
function renderBridgeFieldType(udlType, importedNames, curatedEnumTypeNames) {
  if (udlType.kind === "optional") {
    // Optionals are placed by the field renderer, which owns the `| null` and
    // `?` convention; the inner type is what it needs.
    return renderBridgeFieldType(
      udlType.inner,
      importedNames,
      curatedEnumTypeNames,
    );
  }
  if (udlType.kind === "sequence") {
    const inner = renderBridgeFieldType(
      udlType.inner,
      importedNames,
      curatedEnumTypeNames,
    );
    return `${inner}[]`;
  }
  if (udlType.kind === "bytes") {
    return "number[]";
  }
  const name = udlType.name;
  if (JSON_NUMBER_UDL_TYPES.has(name)) {
    return "number";
  }
  if (name === "string") {
    return "string";
  }
  if (name === "boolean") {
    return "boolean";
  }
  const curatedTypeName = curatedEnumTypeNames.get(name);
  if (curatedTypeName) {
    importedNames.ordinals.add(curatedTypeName);
    return curatedTypeName;
  }
  importedNames.bindings.add(name);
  return name;
}

/** Renders one bridge record interface. */
function renderBridgeRecord(dictionary, record, importedNames, curatedEnumTypeNames) {
  const fieldLines = [];
  const udlFields = dictionary.fields;
  udlFields.forEach((field, fieldIndex) => {
    if (fieldIndex > 0) {
      fieldLines.push("");
    }
    fieldLines.push(...renderTypeScriptDoc(field.docLines, null, "  "));
    const isOptional = field.type.kind === "optional";
    const baseType = renderBridgeFieldType(
      isOptional ? field.type.inner : field.type,
      importedNames,
      curatedEnumTypeNames,
    );
    const fieldName = camelCaseMember(field.name);
    let declaration;
    if (!isOptional) {
      declaration = `${fieldName}: ${baseType};`;
    } else if (record.optionalStyle === BRIDGE_OPTIONAL_STYLES.requiredNull) {
      declaration = `${fieldName}: ${baseType} | null;`;
    } else if (record.optionalStyle === BRIDGE_OPTIONAL_STYLES.optionalNull) {
      declaration = `${fieldName}?: ${baseType} | null;`;
    } else {
      declaration = `${fieldName}?: ${baseType};`;
    }
    fieldLines.push(`  ${declaration}`);
  });
  return [
    ...renderTypeScriptDoc(dictionary.docLines, record.note, ""),
    `export interface ${record.emitName} {`,
    ...fieldLines,
    "}",
  ].join("\n");
}

/** Renders the JSON bridge's declaration layer. */
export function renderDeclarationsModule(udlDictionaries, udlEnums) {
  const curatedEnumTypeNames = new Map(
    CURATED_ORDINAL_ENUMS.map((curated) => [curated.udlName, curated.typeName]),
  );
  // Every curated enum must exist in the UDL; the ordinals renderer enforces
  // it, but resolving it here yields a precise failure too.
  for (const curated of CURATED_ORDINAL_ENUMS) {
    if (!udlEnums.some((candidate) => candidate.name === curated.udlName)) {
      throw new Error(`the UDL does not declare enum ${curated.udlName}`);
    }
  }
  const importedNames = { bindings: new Set(), ordinals: new Set() };
  const recordBlocks = [];
  for (const record of CURATED_RECORDS) {
    const dictionary = udlDictionaries.find(
      (candidate) => candidate.name === record.udlName,
    );
    if (!dictionary) {
      throw new Error(
        `the UDL does not declare dictionary ${record.udlName} for ${record.emitName}`,
      );
    }
    recordBlocks.push(
      renderBridgeRecord(
        dictionary,
        record,
        importedNames,
        curatedEnumTypeNames,
      ),
    );
  }
  const lines = [
    "// Generated from the frozen UDL by the React Native generation step.",
    "// Do not edit: the generation round-trips every record field against the",
    "// generated bindings, so the curated bridge cannot invent a field.",
    "//",
    "// These are the JSON bridge's record shapes: the contract's dictionaries",
    "// with u64 fields carried as JavaScript numbers and optional fields shaped",
    "// for the bridge's null convention. The contract enum types stay the",
    "// generated ones.",
    "",
  ];
  const bindingImports = [...importedNames.bindings].sort();
  const ordinalImports = [...importedNames.ordinals].sort();
  if (bindingImports.length > 0) {
    lines.push("import type {");
    for (const importName of bindingImports) {
      lines.push(`  ${importName},`);
    }
    lines.push('} from "./rustic_maps";');
  }
  if (ordinalImports.length > 0) {
    if (bindingImports.length > 0) {
      lines.push("");
    }
    lines.push("import type {");
    for (const importName of ordinalImports) {
      lines.push(`  ${importName},`);
    }
    lines.push('} from "./rustic_maps-ordinals";');
  }
  lines.push("");
  lines.push(recordBlocks.join("\n\n"));
  return `${lines.join("\n")}\n`;
}

/** Renders the Swift ordinal mapping the iOS JSON codec uses. */
export function renderSwiftOrdinalsModule(udlEnums) {
  const lines = [
    "// Generated from the frozen UDL by the React Native generation step.",
    "// Do not edit: the generation round-trips every enum against the generated",
    "// bindings, so the JSON bridge's ordinal mapping cannot drift.",
    "//",
    "// A generated Swift enum carries no ordinal, so the iOS bridge maps through",
    "// these helpers instead of a hand-written switch whose cases can drift from",
    "// the contract's declaration order.",
    "",
  ];
  for (const udlEnum of udlEnums) {
    const cases = udlEnum.variants.map((variant) => lowerCamelCase(variant.name));
    lines.push(...renderSwiftDoc(udlEnum.docLines));
    lines.push(`extension ${udlEnum.name} {`);
    lines.push(
      "    /// The contract case for a zero-based ordinal, or nil when none matches.",
    );
    lines.push(
      `    static func contractCase(fromOrdinal ordinal: Int) -> ${udlEnum.name}? {`,
    );
    lines.push("        switch ordinal {");
    cases.forEach((swiftCase, index) => {
      lines.push(`        case ${index}: return .${swiftCase}`);
    });
    lines.push("        default: return nil");
    lines.push("        }");
    lines.push("    }");
    lines.push("");
    lines.push("    /// The zero-based ordinal the generated TypeScript enum uses.");
    lines.push("    var contractOrdinal: Int {");
    lines.push("        switch self {");
    cases.forEach((swiftCase, index) => {
      lines.push(`        case .${swiftCase}: return ${index}`);
    });
    lines.push("        }");
    lines.push("    }");
    lines.push("}");
    lines.push("");
  }
  return `${lines.join("\n")}`;
}

/**
 * Parses the UDL and the generated TypeScript declarations, proves they
 * agree, and renders every generated surface. Pure: no filesystem access.
 *
 * @param {object} options
 * @param {string} options.udlSource the frozen UDL source.
 * @param {string} options.generatedTypescriptSource the ubrn TypeScript output.
 * @param {string} [options.generatedSwiftSource] the generated Swift binding,
 *   when present, used for the stronger Swift-case round-trip.
 * @returns {{ordinalsSource: string, declarationsSource: string, swiftOrdinalsSource: string, enumCount: number, recordCount: number}}
 */
export function generateContractSurfaces({
  udlSource,
  generatedTypescriptSource,
  generatedSwiftSource = null,
}) {
  const model = parseUdl(udlSource);
  if (model.enums.length === 0 || model.dictionaries.length === 0) {
    throw new Error("the UDL yielded no enums or no dictionaries");
  }
  const generatedEnums = parseGeneratedTypeScriptEnums(
    generatedTypescriptSource,
  );
  const problems = [
    ...roundTripEnums(model.enums, generatedEnums),
    ...roundTripRecords(model.dictionaries, generatedTypescriptSource),
  ];
  if (generatedSwiftSource !== null) {
    problems.push(
      ...roundTripSwiftEnums(
        model.enums,
        parseGeneratedSwiftEnums(generatedSwiftSource),
      ),
    );
  }
  if (problems.length > 0) {
    throw new Error(problems.join("\n"));
  }
  return {
    ordinalsSource: renderOrdinalsModule(model.enums),
    declarationsSource: renderDeclarationsModule(
      model.dictionaries,
      model.enums,
    ),
    swiftOrdinalsSource: renderSwiftOrdinalsModule(model.enums),
    enumCount: model.enums.length,
    recordCount: CURATED_RECORDS.length,
  };
}

/** Reads a file when it exists, else returns null. */
function readOptionalFile(filePath) {
  return fs.existsSync(filePath) ? fs.readFileSync(filePath, "utf8") : null;
}

/** Writes one generated file, creating its directory. */
function writeGeneratedFile(filePath, content) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, content);
}

function main() {
  const { udlPath, projectRoot, swiftBindingPath } = parseArguments(
    process.argv.slice(2),
  );
  const generatedTypescriptPath = path.join(
    projectRoot,
    GENERATED_TYPESCRIPT_RELATIVE_PATH,
  );
  if (!fs.existsSync(generatedTypescriptPath)) {
    throw new Error(
      `the generated TypeScript bindings are missing: ${generatedTypescriptPath}`,
    );
  }
  // The Swift round-trip is opt-in: a plain generation runs before the iOS
  // binding exists, so reading a stale local copy would fail a legitimate
  // contract change. `build-rn.sh` passes `--swift-binding` after it has
  // produced a fresh binding, where the case-order check is meaningful.
  let generatedSwiftSource = null;
  if (swiftBindingPath !== null) {
    generatedSwiftSource = readOptionalFile(swiftBindingPath);
    if (generatedSwiftSource === null) {
      throw new Error(`the Swift binding is missing: ${swiftBindingPath}`);
    }
  }
  const surfaces = generateContractSurfaces({
    udlSource: fs.readFileSync(udlPath, "utf8"),
    generatedTypescriptSource: fs.readFileSync(generatedTypescriptPath, "utf8"),
    generatedSwiftSource,
  });
  writeGeneratedFile(
    path.join(projectRoot, ORDINALS_OUTPUT_RELATIVE_PATH),
    surfaces.ordinalsSource,
  );
  writeGeneratedFile(
    path.join(projectRoot, DECLARATIONS_OUTPUT_RELATIVE_PATH),
    surfaces.declarationsSource,
  );
  writeGeneratedFile(
    path.join(projectRoot, SWIFT_ORDINALS_OUTPUT_RELATIVE_PATH),
    surfaces.swiftOrdinalsSource,
  );
  console.log(
    `==> generated ${surfaces.recordCount} bridge records and the curated ordinal layer for ${surfaces.enumCount} UDL enums`,
  );
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    main();
  } catch (error) {
    console.error(`generate-rn-contract: ${error.message}`);
    process.exit(1);
  }
}
