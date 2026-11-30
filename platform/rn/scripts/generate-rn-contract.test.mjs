// Tests for the React Native contract generator's round-trip gate.
//
// Run with: node --test platform/rn/scripts/generate-rn-contract.test.mjs
//
// The generation step itself proves the real UDL and the real ubrn output
// agree; these tests pin the checks that are supposed to fail when they do
// not, so a future edit cannot quietly turn the gate into a no-op.

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  camelCaseMember,
  parseGeneratedSwiftEnums,
  parseGeneratedTypeScriptEnums,
  parseGeneratedTypeScriptRecordFields,
  roundTripEnums,
  roundTripRecords,
  roundTripSwiftEnums,
} from "./generate-rn-contract.mjs";

/** Builds the minimal UDL model the round-trip checks consume. */
function udlEnum(name, variantNames) {
  return { name, variants: variantNames.map((variantName) => ({ name: variantName })) };
}

test("camelCaseMember converts contract member names", () => {
  assert.equal(camelCaseMember("minimum_zoom_level"), "minimumZoomLevel");
  assert.equal(camelCaseMember("south_west"), "southWest");
  assert.equal(camelCaseMember("region_id"), "regionId");
  assert.equal(camelCaseMember("phase"), "phase");
});

test("the enum parser preserves declaration order", () => {
  const enums = parseGeneratedTypeScriptEnums(`
export enum MapOverlayKind {
  RoutePolyline,
  FilledPolygon,
}
`);
  assert.deepEqual(enums.get("MapOverlayKind"), [
    "RoutePolyline",
    "FilledPolygon",
  ]);
});

test("the record parser preserves field order and ignores doc comments", () => {
  const fields = parseGeneratedTypeScriptRecordFields(
    `
export type RegionDefinition = {
  /**
   * A documented field.
   */
  regionId: string;
  timeToLiveSeconds?: bigint;
};
`,
    "RegionDefinition",
  );
  assert.deepEqual(fields, ["regionId", "timeToLiveSeconds"]);
});

test("a record absent from the generated bindings is a drift failure", () => {
  const problems = roundTripRecords(
    [{ name: "RegionDefinition", fields: [{ name: "region_id" }] }],
    "export type SomethingElse = {\n  regionId: string;\n};\n",
    [{ udlName: "RegionDefinition", emitName: "RegionDefinition" }],
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /not in the generated TypeScript/u);
});

test("a renamed record field is a drift failure", () => {
  const problems = roundTripRecords(
    [{ name: "RegionDefinition", fields: [{ name: "region_id" }] }],
    "export type RegionDefinition = {\n  identifier: string;\n};\n",
    [{ udlName: "RegionDefinition", emitName: "RegionDefinition" }],
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /differs: UDL/u);
});

test("a reordered enum is a drift failure", () => {
  const problems = roundTripEnums(
    [udlEnum("RegionDownloadPhase", ["Downloading", "Completed"])],
    new Map([["RegionDownloadPhase", ["Completed", "Downloading"]]]),
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /differs: UDL/u);
});

test("a matching enum and record pass the round-trip", () => {
  assert.deepEqual(
    roundTripEnums(
      [udlEnum("RegionDownloadPhase", ["Downloading", "Completed"])],
      new Map([["RegionDownloadPhase", ["Downloading", "Completed"]]]),
    ),
    [],
  );
  assert.deepEqual(
    roundTripRecords(
      [{ name: "RegionDefinition", fields: [{ name: "region_id" }] }],
      "export type RegionDefinition = {\n  regionId: string;\n};\n",
      [{ udlName: "RegionDefinition", emitName: "RegionDefinition" }],
    ),
    [],
  );
});

test("the Swift parser reads cases in declaration order", () => {
  const enums = parseGeneratedSwiftEnums(`
public enum MapOverlayKind: Equatable, Hashable {
    case routePolyline
    case pointPins
}
`);
  assert.deepEqual(enums.get("MapOverlayKind"), ["routePolyline", "pointPins"]);
});

test("a Swift case order that disagrees with the UDL is a drift failure", () => {
  const problems = roundTripSwiftEnums(
    [udlEnum("MapOverlayKind", ["RoutePolyline", "PointPins"])],
    new Map([["MapOverlayKind", ["pointPins", "routePolyline"]]]),
  );
  assert.equal(problems.length, 1);
  assert.match(problems[0], /generated Swift/u);
});

test("the Swift round-trip is skipped when no Swift binding is present", () => {
  assert.deepEqual(
    roundTripSwiftEnums([udlEnum("MapOverlayKind", ["RoutePolyline"])], new Map()),
    [],
  );
});
