#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { parseProjectImport, PROJECT_SCHEMA_VERSION } from "../../../src/domain/projects/projectSchema.ts";

const kinds = new Set(["joint", "rod", "panel"]);
const portKinds = new Set(["shaft-bore", "shaft-end", "mount", "fastener", "support"]);
const behaviors = new Set(["fixed", "slide", "stop"]);
const preciseRelationTypes = new Set(["surface-contact", "surface-gap", "shaft-bore", "thread-bore"]);
const preciseRelationStatuses = new Set(["valid", "warning", "invalid"]);
const materials = new Set([
  "oak",
  "walnut",
  "acrylic",
  "acrylicOrange",
  "acrylicKleinBlue",
  "acrylicGreen",
  "stainless",
  "matteBlack",
  "whiteMetal",
]);
const transformFields = [
  "x",
  "y",
  "z",
  "sizeX",
  "sizeY",
  "sizeZ",
  "rotX",
  "rotY",
  "rotZ",
  "scaleX",
  "scaleY",
  "scaleZ",
];

function isRecord(value) {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function isFiniteNumber(value) {
  return typeof value === "number" && Number.isFinite(value);
}

function isVec3(value) {
  return Array.isArray(value) && value.length === 3 && value.every(isFiniteNumber);
}

function assertCondition(condition, message) {
  if (!condition) throw new Error(message);
}

function isSavedProject(value) {
  if (!isRecord(value)) return false;
  return typeof value.id === "string"
    && typeof value.name === "string"
    && (value.version === 1 || value.version === PROJECT_SCHEMA_VERSION)
    && typeof value.createdAt === "string"
    && typeof value.updatedAt === "string"
    && isRecord(value.snapshot?.dimensions);
}

function validateTransform(transform, id) {
  assertCondition(isRecord(transform), `${id}: missing transform.`);
  for (const field of transformFields) {
    assertCondition(isFiniteNumber(transform[field]), `${id}: transform.${field} must be finite.`);
  }
  assertCondition(transform.sizeX > 0 && transform.sizeY > 0 && transform.sizeZ > 0, `${id}: transform sizes must be positive.`);
  assertCondition(transform.scaleX !== 0 && transform.scaleY !== 0 && transform.scaleZ !== 0, `${id}: transform scales must be non-zero; negative values are valid mirrors.`);
}

function validateLibraryPart(part, instance) {
  assertCondition(isRecord(part), `${instance.id}: libraryPart is required.`);
  for (const key of ["id", "model", "name", "kind", "status", "material", "compatibleRod", "connector", "source", "updatedAt"]) {
    assertCondition(typeof part[key] === "string" && part[key].length > 0, `${instance.id}: libraryPart.${key} is required.`);
  }
  assertCondition(kinds.has(part.kind), `${instance.id}: unsupported libraryPart.kind.`);
  assertCondition(part.kind === instance.kind, `${instance.id}: instance/library kind mismatch.`);
  assertCondition(["ready", "draft", "review"].includes(part.status), `${instance.id}: invalid libraryPart.status.`);
  assertCondition(Array.isArray(part.usageTags), `${instance.id}: libraryPart.usageTags must be an array.`);
  assertCondition(isRecord(part.dimensions), `${instance.id}: libraryPart.dimensions is required.`);
  for (const field of ["width", "length", "height"]) {
    assertCondition(isFiniteNumber(part.dimensions[field]) && part.dimensions[field] > 0, `${instance.id}: invalid libraryPart.dimensions.${field}.`);
  }
  assertCondition(isRecord(part.geometry), `${instance.id}: libraryPart.geometry is required.`);
  assertCondition(Array.isArray(part.geometry.primitives) && part.geometry.primitives.length > 0, `${instance.id}: geometry.primitives must not be empty.`);
  assertCondition(Array.isArray(part.geometry.ports) && part.geometry.ports.length > 0, `${instance.id}: geometry.ports must not be empty.`);

  for (const [index, primitive] of part.geometry.primitives.entries()) {
    assertCondition(isRecord(primitive), `${instance.id}: primitive ${index} must be an object.`);
    assertCondition(["box", "roundedBox", "cylinder", "ring"].includes(primitive.shape), `${instance.id}: primitive ${index} has an invalid shape.`);
    assertCondition(isVec3(primitive.size) && primitive.size.every((value) => value > 0), `${instance.id}: primitive ${index} has an invalid size.`);
    assertCondition(isVec3(primitive.position), `${instance.id}: primitive ${index} has an invalid position.`);
    if (primitive.rotation !== undefined) assertCondition(isVec3(primitive.rotation), `${instance.id}: primitive ${index} has an invalid rotation.`);
  }

  const portIds = new Set();
  for (const [index, port] of part.geometry.ports.entries()) {
    assertCondition(isRecord(port), `${instance.id}: port ${index} must be an object.`);
    assertCondition(typeof port.id === "string" && port.id.length > 0, `${instance.id}: port ${index} needs an id.`);
    assertCondition(!portIds.has(port.id), `${instance.id}: duplicate port ${port.id}.`);
    portIds.add(port.id);
    assertCondition(["x", "y", "z"].includes(port.axis), `${instance.id}/${port.id}: invalid axis.`);
    assertCondition(isVec3(port.position), `${instance.id}/${port.id}: invalid position.`);
    if (port.direction !== undefined) assertCondition(isVec3(port.direction), `${instance.id}/${port.id}: invalid direction.`);
    assertCondition(isFiniteNumber(port.diameter) && port.diameter >= 0, `${instance.id}/${port.id}: invalid diameter.`);
    assertCondition(portKinds.has(port.kind), `${instance.id}/${port.id}: typed port kind is required.`);
    assertCondition(behaviors.has(port.behavior), `${instance.id}/${port.id}: typed port behavior is required.`);
    assertCondition(isFiniteNumber(port.toleranceMm) && port.toleranceMm >= 0, `${instance.id}/${port.id}: invalid toleranceMm.`);
    if (port.maximumClearanceMm !== undefined) {
      assertCondition(isFiniteNumber(port.maximumClearanceMm) && port.maximumClearanceMm >= 0, `${instance.id}/${port.id}: invalid maximumClearanceMm.`);
    }
    assertCondition(Number.isInteger(port.capacity) && port.capacity > 0, `${instance.id}/${port.id}: invalid capacity.`);
  }
}

function partPort(part, portId) {
  return part?.libraryPart?.geometry?.ports?.find(({ id }) => id === portId);
}

function pairKey(leftId, rightId) {
  return [leftId, rightId].sort().join("::");
}

function shaftDiameterMm(part, snapshot) {
  return snapshot.transforms[part.id]?.sizeY ?? part.libraryPart.shaftParameters?.diameter;
}

function maximumClearanceForPort(part, port) {
  if (isFiniteNumber(port.maximumClearanceMm)) return port.maximumClearanceMm;
  if (part.libraryPart.model.startsWith("EQUAL-CROSS-") && port.kind === "shaft-bore") return 0.25;
  return 2;
}

function portFitsShaft(part, port, shaftDiameter) {
  const clearance = port.diameter - shaftDiameter;
  const oversizeTolerance = Math.max(0.25, port.toleranceMm ?? 0);
  return clearance >= 0
    ? clearance <= Math.max(maximumClearanceForPort(part, port), oversizeTolerance)
    : -clearance <= oversizeTolerance;
}

export function validateProjectImportValue(value) {
  const original = typeof value === "string" ? JSON.parse(value) : value;
  assertCondition(isRecord(original), "Import root must be an object.");
  assertCondition(original.schema === "axisframe-project-backup", "Generated deliverables must use the axisframe-project-backup envelope.");
  assertCondition(original.schemaVersion === PROJECT_SCHEMA_VERSION, `Generated backup schemaVersion must be ${PROJECT_SCHEMA_VERSION}.`);
  const text = JSON.stringify(original);
  const backup = parseProjectImport(text, isSavedProject);
  assertCondition(backup.schemaVersion === PROJECT_SCHEMA_VERSION, `Backup must resolve to schema version ${PROJECT_SCHEMA_VERSION}.`);
  assertCondition(backup.projects.length > 0, "Import must contain at least one project.");

  for (const project of backup.projects) {
    assertCondition(project.version === PROJECT_SCHEMA_VERSION, `${project.id}: generate the current project version ${PROJECT_SCHEMA_VERSION}.`);
    const snapshot = project.snapshot;
    assertCondition(snapshot.schemaVersion === PROJECT_SCHEMA_VERSION, `${project.id}: snapshot.schemaVersion must be ${PROJECT_SCHEMA_VERSION}.`);
    assertCondition(isRecord(snapshot.dimensions), `${project.id}: snapshot.dimensions is required.`);
    for (const field of ["width", "depth", "height"]) {
      assertCondition(isFiniteNumber(snapshot.dimensions[field]) && snapshot.dimensions[field] > 0, `${project.id}: invalid dimensions.${field}.`);
    }
    for (const field of ["transforms", "materials", "panelCutouts"]) {
      assertCondition(isRecord(snapshot[field]), `${project.id}: snapshot.${field} must be an object.`);
    }
    for (const field of ["resolvedRiskIds", "deletedIds", "addedParts", "userGroups", "hiddenIds", "lockedIds", "isolatedIds", "assemblyConnections", "preciseAssemblyRelations"]) {
      assertCondition(Array.isArray(snapshot[field]), `${project.id}: snapshot.${field} must be an array.`);
    }

    const partById = new Map();
    for (const instance of snapshot.addedParts) {
      assertCondition(isRecord(instance), `${project.id}: each added part must be an object.`);
      assertCondition(typeof instance.id === "string" && instance.id.length > 0, `${project.id}: added part id is required.`);
      assertCondition(!partById.has(instance.id), `${project.id}: duplicate added part ${instance.id}.`);
      assertCondition(kinds.has(instance.kind), `${instance.id}: invalid instance kind.`);
      assertCondition(!snapshot.deletedIds.includes(instance.id), `${instance.id}: added part cannot also be deleted.`);
      validateLibraryPart(instance.libraryPart, instance);
      if (instance.kind === "rod") {
        assertCondition(isRecord(instance.libraryPart.shaftParameters), `${instance.id}: rod shaftParameters are required.`);
        assertCondition(isFiniteNumber(instance.libraryPart.shaftParameters.diameter) && instance.libraryPart.shaftParameters.diameter > 0, `${instance.id}: invalid shaft diameter.`);
        assertCondition(isFiniteNumber(instance.libraryPart.shaftParameters.length) && instance.libraryPart.shaftParameters.length > 0, `${instance.id}: invalid shaft base length.`);
      }
      if (instance.libraryPart.model.startsWith("EQUAL-SWIVEL-")) {
        const angles = instance.libraryPart.equalBoreSwivelClampAngles;
        assertCondition(isRecord(angles), `${instance.id}: swivel angles are required.`);
        for (const field of ["leftDeg", "rightDeg"]) {
          assertCondition(isFiniteNumber(angles[field]) && angles[field] >= -180 && angles[field] <= 180, `${instance.id}: invalid swivel ${field}.`);
        }
        for (const portId of ["P1-Z", "P2-Z"]) {
          const port = instance.libraryPart.geometry.ports.find(({ id }) => id === portId);
          assertCondition(port?.kind === "shaft-bore" && isVec3(port.direction), `${instance.id}/${portId}: swivel dynamic direction is required.`);
        }
      }
      validateTransform(snapshot.transforms[instance.id], instance.id);
      assertCondition(materials.has(snapshot.materials[instance.id]), `${instance.id}: current material id is required.`);
      partById.set(instance.id, instance);
    }

    const threadRelationsByPair = new Map(snapshot.preciseAssemblyRelations
      .filter((relation) => isRecord(relation) && relation.type === "thread-bore" && relation.status === "valid")
      .map((relation) => [pairKey(relation.fixedPartId, relation.movingPartId), relation]));
    const assemblyConnectionKeys = new Set();

    for (const relation of snapshot.assemblyConnections) {
      assertCondition(isRecord(relation), `${project.id}: assembly relation must be an object.`);
      const connector = partById.get(relation.connectorId);
      const shaft = partById.get(relation.shaftId);
      assertCondition(connector?.kind === "joint", `${project.id}: relation connector ${relation.connectorId} is missing or not a joint.`);
      assertCondition(shaft?.kind === "rod" || shaft?.kind === "joint", `${project.id}: relation shaft/stem ${relation.shaftId} is missing or invalid.`);
      const port = partPort(connector, relation.portId);
      assertCondition(port?.kind === "shaft-bore", `${relation.connectorId}: relation port ${relation.portId} is missing or not a shaft-bore.`);
      if (shaft.kind === "rod") {
        const diameter = shaftDiameterMm(shaft, snapshot);
        assertCondition(
          isFiniteNumber(diameter) && portFitsShaft(connector, port, diameter),
          `${relation.connectorId}/${relation.portId}: Ø${diameter} shaft is incompatible with Ø${port.diameter} bore and its maximum-clearance policy.`,
        );
      } else {
        const stemPorts = shaft.libraryPart.geometry.ports.filter(({ kind, diameter }) => kind === "shaft-end" && diameter > 0);
        assertCondition(stemPorts.length > 0, `${relation.shaftId}: joint used as a shaftId must expose a typed shaft-end stem port.`);
        assertCondition(threadRelationsByPair.has(pairKey(connector.id, shaft.id)), `${connector.id}/${shaft.id}: joint-to-joint threaded assembly requires a matching thread-bore precise relation.`);
      }
      assertCondition(isFiniteNumber(relation.positionOnShaft) && relation.positionOnShaft >= 0 && relation.positionOnShaft <= 1, `${relation.connectorId}: invalid positionOnShaft.`);
      assertCondition(behaviors.has(relation.behavior), `${relation.connectorId}: invalid relation behavior.`);
      assemblyConnectionKeys.add(`${relation.connectorId}::${relation.portId}::${relation.shaftId}`);
    }

    for (const relation of snapshot.preciseAssemblyRelations) {
      assertCondition(isRecord(relation), `${project.id}: precise relation must be an object.`);
      assertCondition(typeof relation.id === "string" && relation.id.length > 0, `${project.id}: precise relation id is required.`);
      assertCondition(preciseRelationTypes.has(relation.type), `${relation.id}: unsupported precise relation type.`);
      assertCondition(preciseRelationStatuses.has(relation.status), `${relation.id}: invalid precise relation status.`);
      assertCondition(isFiniteNumber(relation.residualMm) && relation.residualMm >= 0, `${relation.id}: residualMm must be a non-negative finite number.`);
      const fixedPart = partById.get(relation.fixedPartId);
      const movingPart = partById.get(relation.movingPartId);
      assertCondition(fixedPart && movingPart, `${relation.id}: precise relation references an unknown part.`);
      assertCondition(typeof relation.fixedFeatureId === "string" && typeof relation.movingFeatureId === "string", `${relation.id}: precise feature ids are required.`);
      if (relation.type !== "thread-bore") continue;

      const fixedPort = partPort(fixedPart, relation.fixedFeatureId);
      const movingPort = partPort(movingPart, relation.movingFeatureId);
      assertCondition(fixedPort && movingPort, `${relation.id}: thread-bore features must reference real component ports.`);
      const stemPart = fixedPort.kind === "shaft-end" ? fixedPart : movingPort.kind === "shaft-end" ? movingPart : null;
      const stemPort = fixedPort.kind === "shaft-end" ? fixedPort : movingPort.kind === "shaft-end" ? movingPort : null;
      const borePart = fixedPort.kind === "shaft-bore" ? fixedPart : movingPort.kind === "shaft-bore" ? movingPart : null;
      const borePort = fixedPort.kind === "shaft-bore" ? fixedPort : movingPort.kind === "shaft-bore" ? movingPort : null;
      assertCondition(stemPart && stemPort && borePart && borePort, `${relation.id}: thread-bore needs one shaft-end stem and one shaft-bore port.`);
      assertCondition(
        portFitsShaft(borePart, { ...borePort, maximumClearanceMm: Math.max(0.25, borePort.toleranceMm ?? 0) }, stemPort.diameter),
        `${relation.id}: threaded stem M${stemPort.diameter} does not strictly fit Ø${borePort.diameter} bore.`,
      );
      assertCondition(
        assemblyConnectionKeys.has(`${borePart.id}::${borePort.id}::${stemPart.id}`),
        `${relation.id}: thread-bore precise relation lacks its matching assembly connection.`,
      );
    }

    for (const group of snapshot.userGroups) {
      assertCondition(isRecord(group) && typeof group.id === "string" && typeof group.name === "string" && Array.isArray(group.partIds), `${project.id}: invalid user group.`);
      assertCondition(group.partIds.every((id) => partById.has(id)), `${project.id}/${group.id}: group references an unknown part.`);
    }
  }
  return backup;
}

async function main() {
  const inputArg = process.argv[2];
  if (!inputArg) {
    console.error("Usage: node validate_project_import.mjs <AxisFrame-project.json>");
    process.exit(2);
  }
  const inputPath = path.resolve(process.cwd(), inputArg);
  const backup = validateProjectImportValue(fs.readFileSync(inputPath, "utf8"));
  const partCount = backup.projects.reduce((sum, project) => sum + project.snapshot.addedParts.length, 0);
  const connectionCount = backup.projects.reduce((sum, project) => sum + project.snapshot.assemblyConnections.length, 0);
  console.log(`VALID_IMPORT: ${backup.projects.length} project(s), ${partCount} added part(s), ${connectionCount} assembly connection(s), schema v${PROJECT_SCHEMA_VERSION}.`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main();
  } catch (error) {
    console.error(`INVALID_IMPORT: ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
