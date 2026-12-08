#!/usr/bin/env node

import assert from "node:assert/strict";
import test from "node:test";
import { createProjectBackup, PROJECT_SCHEMA_VERSION } from "../../../src/domain/projects/projectSchema.ts";
import { validateProjectImportValue } from "./validate_project_import.mjs";

const transform = {
  x: 0,
  y: 0,
  z: 0,
  sizeX: 100,
  sizeY: 8,
  sizeZ: 8,
  rotX: 0,
  rotY: 0,
  rotZ: 0,
  scaleX: 1,
  scaleY: 1,
  scaleZ: 1,
};

function libraryPart(id, kind, ports) {
  return {
    schemaVersion: 1,
    id: `lib-${id}`,
    model: kind === "rod" ? "SHAFT-8-1000" : "EQUAL-T-8-8",
    name: id,
    kind,
    status: "ready",
    material: "哑黑色金属",
    dimensions: { width: 8, length: 1000, height: 8 },
    compatibleRod: "Ø8 mm",
    connector: "测试",
    usageTags: ["frame-structure"],
    source: "manual",
    updatedAt: "2026-07-30",
    ...(kind === "rod" ? { shaftParameters: { diameter: 8, length: 1000 } } : {}),
    geometry: {
      primitives: [{ shape: "cylinder", size: [0.26, 3.5, 0.26], position: [0, 0, 0] }],
      ports,
    },
  };
}

function port(id, kind) {
  return {
    id,
    axis: "z",
    position: [0, 0, 0],
    diameter: 8,
    kind,
    behavior: "fixed",
    toleranceMm: 0.25,
    capacity: 1,
  };
}

function validBackup() {
  const timestamp = "2026-07-30T00:00:00.000Z";
  const rod = { id: "R-101", kind: "rod", libraryPart: libraryPart("rod", "rod", [port("START", "shaft-end"), port("END", "shaft-end")]) };
  const joint = { id: "J-101", kind: "joint", libraryPart: libraryPart("joint", "joint", [port("P1-Z", "shaft-bore")]) };
  return createProjectBackup([{
    id: "project-import-regression",
    name: "Import regression",
    version: PROJECT_SCHEMA_VERSION,
    createdAt: timestamp,
    updatedAt: timestamp,
    snapshot: {
      schemaVersion: PROJECT_SCHEMA_VERSION,
      dimensions: { width: 400, depth: 200, height: 300 },
      background: "room",
      referenceImageDataUrl: null,
      referenceImageVisible: false,
      transforms: { "R-101": { ...transform }, "J-101": { ...transform, sizeX: 40, sizeY: 15, sizeZ: 15 } },
      materials: { "R-101": "matteBlack", "J-101": "matteBlack" },
      resolvedRiskIds: [],
      deletedIds: [],
      addedParts: [rod, joint],
      userGroups: [],
      hiddenIds: [],
      lockedIds: [],
      isolatedIds: [],
      assemblyConnections: [{ connectorId: "J-101", portId: "P1-Z", shaftId: "R-101", positionOnShaft: 0.5, behavior: "fixed" }],
      preciseAssemblyRelations: [],
      panelCutouts: {},
    },
  }]);
}

test("accepts a complete current AxisFrame import", () => {
  const backup = validateProjectImportValue(validBackup());
  assert.equal(backup.projects.length, 1);
});

test("rejects a Skill validation plan as an application import", () => {
  assert.throws(
    () => validateProjectImportValue({ schemaVersion: 1, design: { name: "not a project" } }),
    /axisframe-project-backup envelope/,
  );
});

test("rejects obsolete rotation field names", () => {
  const backup = validBackup();
  const value = backup.projects[0].snapshot.transforms["R-101"];
  value.rotationX = value.rotX;
  delete value.rotX;
  assert.throws(() => validateProjectImportValue(backup), /transform\.rotX/);
});

test("rejects untyped connector ports", () => {
  const backup = validBackup();
  delete backup.projects[0].snapshot.addedParts[1].libraryPart.geometry.ports[0].kind;
  assert.throws(() => validateProjectImportValue(backup), /typed port kind/);
});

test("rejects relation references to unknown parts", () => {
  const backup = validBackup();
  backup.projects[0].snapshot.assemblyConnections[0].shaftId = "R-MISSING";
  assert.throws(() => validateProjectImportValue(backup), /missing or invalid/);
});

test("accepts negative instance scale as a mirror and rejects a degenerate zero scale", () => {
  const mirrored = validBackup();
  mirrored.projects[0].snapshot.transforms["J-101"].scaleX = -1;
  assert.equal(validateProjectImportValue(mirrored).projects.length, 1);

  const degenerate = validBackup();
  degenerate.projects[0].snapshot.transforms["J-101"].scaleX = 0;
  assert.throws(() => validateProjectImportValue(degenerate), /negative values are valid mirrors/);
});

test("applies strict stock clearance to legacy equal-bore cross ports", () => {
  const backup = validBackup();
  const joint = backup.projects[0].snapshot.addedParts.find(({ id }) => id === "J-101");
  joint.libraryPart.model = "EQUAL-CROSS-10-10";
  joint.libraryPart.geometry.ports[0].diameter = 10;
  delete joint.libraryPart.geometry.ports[0].maximumClearanceMm;
  assert.throws(() => validateProjectImportValue(backup), /maximum-clearance policy/);
});

test("accepts a matched M8 threaded-stem and bore relation", () => {
  const backup = validBackup();
  const snapshot = backup.projects[0].snapshot;
  const bore = snapshot.addedParts.find(({ id }) => id === "J-101");
  const caster = {
    id: "J-CASTER",
    kind: "joint",
    libraryPart: {
      ...libraryPart("caster", "joint", [port("THREAD-M8", "shaft-end")]),
      model: "CASTER-BRAKE-2IN-M8",
      name: "M8 brake caster",
      status: "review",
      dimensions: { width: 68, length: 29, height: 86 },
      compatibleRod: "M8 / Ø8 mm bore",
    },
  };
  snapshot.addedParts = [bore, caster];
  snapshot.transforms = {
    "J-101": { ...transform, sizeX: 40, sizeY: 15, sizeZ: 15 },
    "J-CASTER": { ...transform, sizeX: 68, sizeY: 86, sizeZ: 29 },
  };
  snapshot.materials = { "J-101": "matteBlack", "J-CASTER": "matteBlack" };
  snapshot.assemblyConnections = [{ connectorId: "J-101", portId: "P1-Z", shaftId: "J-CASTER", positionOnShaft: 0.5, behavior: "fixed" }];
  snapshot.preciseAssemblyRelations = [{
    id: "REL-THREAD-J-101-J-CASTER",
    type: "thread-bore",
    fixedPartId: "J-101",
    movingPartId: "J-CASTER",
    fixedFeatureId: "P1-Z",
    movingFeatureId: "THREAD-M8",
    status: "valid",
    residualMm: 0,
    message: "M8 ↔ Ø8",
  }];
  assert.equal(validateProjectImportValue(backup).projects.length, 1);

  const missingPreciseRelation = structuredClone(backup);
  missingPreciseRelation.projects[0].snapshot.preciseAssemblyRelations = [];
  assert.throws(() => validateProjectImportValue(missingPreciseRelation), /requires a matching thread-bore/);

  const invalidPreciseRelation = structuredClone(backup);
  invalidPreciseRelation.projects[0].snapshot.preciseAssemblyRelations[0].status = "invalid";
  assert.throws(() => validateProjectImportValue(invalidPreciseRelation), /requires a matching thread-bore/);
});
