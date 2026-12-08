#!/usr/bin/env node

import assert from "node:assert/strict";
import test from "node:test";
import { createProjectBackup, PROJECT_SCHEMA_VERSION } from "../../../src/domain/projects/projectSchema.ts";
import { validateProjectClearancesValue } from "./validate_project_clearances.mjs";

const timestamp = "2026-07-31T00:00:00.000Z";
const baseTransform = {
  x: 0, y: 0, z: 0,
  sizeX: 100, sizeY: 8, sizeZ: 8,
  rotX: 0, rotY: 0, rotZ: 0,
  scaleX: 1, scaleY: 1, scaleZ: 1,
};
const ports = {
  rod: [
    { id: "START", axis: "z", position: [0, 0, -1.75], diameter: 8, kind: "shaft-end", behavior: "fixed", toleranceMm: 0.1, capacity: 1 },
    { id: "END", axis: "z", position: [0, 0, 1.75], diameter: 8, kind: "shaft-end", behavior: "fixed", toleranceMm: 0.1, capacity: 1 },
  ],
  joint: [
    { id: "P1-Z", axis: "z", position: [0, 0, 0], diameter: 8, kind: "shaft-bore", behavior: "fixed", toleranceMm: 0.25, capacity: 1 },
  ],
  panel: [
    { id: "SUPPORT", axis: "y", position: [0, -0.08, 0], diameter: 0, kind: "support", behavior: "fixed", toleranceMm: 0.1, capacity: 1 },
  ],
};

function part(id, kind, dimensions, options = {}) {
  return {
    id,
    kind,
    libraryPart: {
      id: `lib-${id}`,
      model: options.model ?? (kind === "rod" ? "SHAFT-8-1000" : kind === "panel" ? "PANEL-001" : "EQUAL-T-8-8"),
      name: id,
      kind,
      status: "ready",
      material: "测试",
      dimensions,
      ...(kind === "rod" ? { shaftParameters: { diameter: 8, length: 1000 } } : {}),
      compatibleRod: "Ø8 mm",
      connector: "测试",
      usageTags: ["frame-structure"],
      source: "manual",
      updatedAt: "2026-07-31",
      geometry: {
        primitives: [{ shape: "box", size: [1, 1, 1], position: [0, 0, 0] }],
        ports: options.ports ?? ports[kind],
      },
    },
  };
}

function backupWith({ addedParts, transforms, assemblyConnections = [], preciseAssemblyRelations = [], panelCutouts = {} }) {
  return createProjectBackup([{
    id: "clearance-regression",
    name: "Clearance regression",
    version: PROJECT_SCHEMA_VERSION,
    createdAt: timestamp,
    updatedAt: timestamp,
    snapshot: {
      schemaVersion: PROJECT_SCHEMA_VERSION,
      dimensions: { width: 400, depth: 200, height: 300 },
      background: "room",
      referenceImageDataUrl: null,
      referenceImageVisible: false,
      transforms,
      materials: Object.fromEntries(addedParts.map(({ id, kind }) => [id, kind === "panel" ? "acrylic" : "matteBlack"])),
      resolvedRiskIds: [],
      deletedIds: [],
      addedParts,
      userGroups: [],
      hiddenIds: [],
      lockedIds: [],
      isolatedIds: [],
      assemblyConnections,
      preciseAssemblyRelations,
      panelCutouts,
    },
  }]);
}

test("rejects a connector penetrating a panel", () => {
  const panel = part("P-101", "panel", { width: 200, length: 100, height: 8 });
  const joint = part("J-101", "joint", { width: 40, length: 15, height: 15 });
  const backup = backupWith({
    addedParts: [panel, joint],
    transforms: {
      "P-101": { ...baseTransform, sizeX: 200, sizeY: 8, sizeZ: 100, y: -198 },
      "J-101": { ...baseTransform, sizeX: 40, sizeY: 15, sizeZ: 15, y: -190 },
    },
  });
  assert.equal(validateProjectClearancesValue(backup).issues[0]?.category, "panel-penetration");
});

test("accepts separated connector and panel", () => {
  const panel = part("P-101", "panel", { width: 200, length: 100, height: 8 });
  const joint = part("J-101", "joint", { width: 40, length: 15, height: 15 });
  const backup = backupWith({
    addedParts: [panel, joint],
    transforms: {
      "P-101": { ...baseTransform, sizeX: 200, sizeY: 8, sizeZ: 100, y: -180 },
      "J-101": { ...baseTransform, sizeX: 40, sizeY: 15, sizeZ: 15, y: -210 },
    },
  });
  assert.deepEqual(validateProjectClearancesValue(backup).issues, []);
});

test("allows a connector and shaft only when an assembly relation exists", () => {
  const rod = part("R-101", "rod", { width: 8, length: 1000, height: 8 });
  const joint = part("J-101", "joint", { width: 40, length: 15, height: 15 });
  const transforms = {
    "R-101": { ...baseTransform, sizeX: 10, y: -205, z: 0 },
    "J-101": { ...baseTransform, sizeX: 40, sizeY: 15, sizeZ: 15, y: -190, z: -25 },
  };
  const withoutRelation = backupWith({ addedParts: [rod, joint], transforms });
  assert.equal(validateProjectClearancesValue(withoutRelation).issues[0]?.category, "unrelated-connector-shaft");
  const withRelation = backupWith({
    addedParts: [rod, joint],
    transforms,
    assemblyConnections: [{ connectorId: "J-101", portId: "P1-Z", shaftId: "R-101", positionOnShaft: 0.5, behavior: "fixed" }],
  });
  assert.deepEqual(validateProjectClearancesValue(withRelation).issues, []);
});

test("requires a compatible panel hole plus lower and upper shaft retainers", () => {
  const rod = part("R-101", "rod", { width: 8, length: 1000, height: 8 });
  const panel = part("P-101", "panel", { width: 200, length: 100, height: 8 });
  const limiterPorts = [
    { id: "SHAFT", axis: "y", position: [0, 0, 0], diameter: 8, kind: "shaft-bore", behavior: "stop", toleranceMm: 0.25, capacity: 1 },
  ];
  const lower = part("J-LOWER", "joint", { width: 25, length: 25, height: 8 }, { model: "LIMITER-D8-B8-OD25", ports: limiterPorts });
  const upper = part("J-UPPER", "joint", { width: 25, length: 25, height: 8 }, { model: "LIMITER-D8-B8-OD25", ports: limiterPorts });
  const coreTransforms = {
    "R-101": { ...baseTransform, sizeX: 10, rotX: 90, y: -205 },
    "P-101": { ...baseTransform, sizeX: 200, sizeY: 8, sizeZ: 100, y: -198 },
  };
  const transforms = {
    ...coreTransforms,
    "J-LOWER": { ...baseTransform, sizeX: 25, sizeY: 8, sizeZ: 25, y: -198 },
    "J-UPPER": { ...baseTransform, sizeX: 25, sizeY: 8, sizeZ: 25, y: -217 },
  };
  const withoutHole = backupWith({ addedParts: [rod, panel], transforms: coreTransforms });
  assert.equal(validateProjectClearancesValue(withoutHole).issues[0]?.category, "panel-penetration");
  const withHoleOnly = backupWith({
    addedParts: [rod, panel],
    transforms: coreTransforms,
    panelCutouts: { "P-101": [{ id: "hole-1", xMm: 100, zMm: 50, diameterMm: 8.5 }] },
  });
  assert.deepEqual(
    validateProjectClearancesValue(withHoleOnly).issues.map(({ category }) => category).sort(),
    ["panel-hole-missing-lower-retainer", "panel-hole-missing-upper-retainer"],
  );
  const withSandwichRetainers = backupWith({
    addedParts: [rod, panel, lower, upper],
    transforms,
    assemblyConnections: [
      { connectorId: lower.id, portId: "SHAFT", shaftId: rod.id, positionOnShaft: 0.46, behavior: "stop" },
      { connectorId: upper.id, portId: "SHAFT", shaftId: rod.id, positionOnShaft: 0.54, behavior: "stop" },
    ],
    panelCutouts: { "P-101": [{ id: "hole-1", xMm: 100, zMm: 50, diameterMm: 8.5 }] },
  });
  assert.deepEqual(validateProjectClearancesValue(withSandwichRetainers).issues, []);
});

test("mirrors panel-hole coordinates with signed instance scale", () => {
  const rod = part("R-101", "rod", { width: 8, length: 1000, height: 8 });
  const panel = part("P-101", "panel", { width: 200, length: 100, height: 8 });
  const limiterPorts = [
    { id: "SHAFT", axis: "y", position: [0, 0, 0], diameter: 8, kind: "shaft-bore", behavior: "stop", toleranceMm: 0.25, capacity: 1 },
  ];
  const lower = part("J-LOWER", "joint", { width: 25, length: 25, height: 8 }, { model: "LIMITER-D8-B8-OD25", ports: limiterPorts });
  const upper = part("J-UPPER", "joint", { width: 25, length: 25, height: 8 }, { model: "LIMITER-D8-B8-OD25", ports: limiterPorts });
  const backup = backupWith({
    addedParts: [rod, panel, lower, upper],
    transforms: {
      "R-101": { ...baseTransform, x: 50, sizeX: 10, rotX: 90, y: -205 },
      "P-101": { ...baseTransform, sizeX: 200, sizeY: 8, sizeZ: 100, scaleX: -1, y: -198 },
      "J-LOWER": { ...baseTransform, x: 50, sizeX: 25, sizeY: 8, sizeZ: 25, y: -198 },
      "J-UPPER": { ...baseTransform, x: 50, sizeX: 25, sizeY: 8, sizeZ: 25, y: -217 },
    },
    assemblyConnections: [
      { connectorId: lower.id, portId: "SHAFT", shaftId: rod.id, positionOnShaft: 0.46, behavior: "stop" },
      { connectorId: upper.id, portId: "SHAFT", shaftId: rod.id, positionOnShaft: 0.54, behavior: "stop" },
    ],
    panelCutouts: { "P-101": [{ id: "hole-mirrored", xMm: 50, zMm: 50, diameterMm: 8.5 }] },
  });
  assert.deepEqual(validateProjectClearancesValue(backup).issues, []);
});

test("rejects two connector envelopes occupying the same volume", () => {
  const left = part("J-101", "joint", { width: 40, length: 15, height: 15 });
  const right = part("J-102", "joint", { width: 40, length: 15, height: 15 });
  const backup = backupWith({
    addedParts: [left, right],
    transforms: {
      "J-101": { ...baseTransform, sizeX: 40, sizeY: 15, sizeZ: 15, y: -190 },
      "J-102": { ...baseTransform, sizeX: 40, sizeY: 15, sizeZ: 15, y: -225 },
    },
  });
  assert.equal(validateProjectClearancesValue(backup).issues[0]?.category, "connector-connector");
});

test("allows joint envelopes to meet only for a recorded valid thread-bore mate", () => {
  const bore = part("J-BORE", "joint", { width: 40, length: 15, height: 15 });
  const stem = part("J-CASTER", "joint", { width: 68, length: 29, height: 86 }, {
    model: "CASTER-BRAKE-2IN-M8",
    ports: [{ id: "THREAD-M8", axis: "y", position: [0, 0, 0], diameter: 8, kind: "shaft-end", behavior: "fixed", toleranceMm: 0.25, capacity: 1 }],
  });
  const transforms = {
    "J-BORE": { ...baseTransform, sizeX: 40, sizeY: 15, sizeZ: 15, y: -190 },
    "J-CASTER": { ...baseTransform, sizeX: 68, sizeY: 86, sizeZ: 29, y: -225 },
  };
  const withoutRelation = backupWith({ addedParts: [bore, stem], transforms });
  assert.equal(validateProjectClearancesValue(withoutRelation).issues[0]?.category, "connector-connector");

  const withThreadMate = backupWith({
    addedParts: [bore, stem],
    transforms,
    assemblyConnections: [{ connectorId: bore.id, portId: "P1-Z", shaftId: stem.id, positionOnShaft: 0.5, behavior: "fixed" }],
    preciseAssemblyRelations: [{
      id: "REL-THREAD-J-BORE-J-CASTER",
      type: "thread-bore",
      fixedPartId: bore.id,
      movingPartId: stem.id,
      fixedFeatureId: "P1-Z",
      movingFeatureId: "THREAD-M8",
      status: "valid",
      residualMm: 0,
    }],
  });
  assert.deepEqual(validateProjectClearancesValue(withThreadMate).issues, []);
});
