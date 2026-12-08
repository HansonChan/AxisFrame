#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import * as THREE from "three";
import { OBB } from "three/addons/math/OBB.js";
import { validateProjectImportValue } from "./validate_project_import.mjs";

const degToRad = (value) => value * Math.PI / 180;
const collisionInsetMm = 0.25;

function partBasePositionMm(part, snapshot) {
  const sameKind = snapshot.addedParts.filter(({ kind }) => kind === part.kind);
  const index = sameKind.findIndex(({ id }) => id === part.id);
  if (part.kind === "rod") return [0, snapshot.dimensions.height / 2 + 55, index * 25];
  if (part.kind === "panel") return [0, snapshot.dimensions.height / 2 + 48 + index * 32, 0];
  return [0, snapshot.dimensions.height / 2 + 40 + index * 35, 0];
}

function partPhysicalSizeMm(part, transform) {
  if (part.kind === "rod") {
    const baseLength = part.libraryPart.shaftParameters?.length ?? part.libraryPart.dimensions.length;
    const length = baseLength * transform.sizeX / 100;
    return [transform.sizeY, transform.sizeY, length];
  }
  if (part.kind === "panel") return [transform.sizeX, transform.sizeY, transform.sizeZ];
  return [
    part.libraryPart.dimensions.width,
    part.libraryPart.dimensions.height,
    part.libraryPart.dimensions.length,
  ];
}

function partPose(part, snapshot) {
  const transform = snapshot.transforms[part.id];
  const base = partBasePositionMm(part, snapshot);
  const center = new THREE.Vector3(
    base[0] + transform.x,
    base[1] + transform.y,
    base[2] + transform.z,
  );
  const quaternion = new THREE.Quaternion().setFromEuler(new THREE.Euler(
    degToRad(transform.rotX),
    degToRad(transform.rotY),
    degToRad(transform.rotZ),
    "XYZ",
  ));
  const size = partPhysicalSizeMm(part, transform);
  const halfSize = new THREE.Vector3(
    size[0] * Math.abs(transform.scaleX) / 2,
    size[1] * Math.abs(transform.scaleY) / 2,
    size[2] * Math.abs(transform.scaleZ) / 2,
  );
  const rotation = new THREE.Matrix3().setFromMatrix4(new THREE.Matrix4().makeRotationFromQuaternion(quaternion));
  return {
    center,
    quaternion,
    halfSize,
    size,
    scale: new THREE.Vector3(transform.scaleX, transform.scaleY, transform.scaleZ),
    obb: new OBB(center, halfSize, rotation),
  };
}

function insetObb(pose, insetMm = collisionInsetMm) {
  return new OBB(
    pose.center,
    new THREE.Vector3(
      Math.max(0.001, pose.halfSize.x - insetMm),
      Math.max(0.001, pose.halfSize.y - insetMm),
      Math.max(0.001, pose.halfSize.z - insetMm),
    ),
    pose.obb.rotation,
  );
}

function pairKey(leftId, rightId) {
  return [leftId, rightId].sort().join("::");
}

function declaredPanelHoleForRod(rod, panel, snapshot, poses) {
  const cutouts = snapshot.panelCutouts[panel.id] ?? [];
  if (cutouts.length === 0) return null;
  const rodPose = poses.get(rod.id);
  const panelPose = poses.get(panel.id);
  const rodAxis = new THREE.Vector3(0, 0, Math.sign(rodPose.scale.z || 1)).applyQuaternion(rodPose.quaternion).normalize();
  const panelNormal = new THREE.Vector3(0, Math.sign(panelPose.scale.y || 1), 0).applyQuaternion(panelPose.quaternion).normalize();
  if (Math.abs(rodAxis.dot(panelNormal)) < Math.cos(degToRad(5))) return null;
  const denominator = rodAxis.dot(panelNormal);
  if (Math.abs(denominator) < 1e-6) return null;
  const distanceAlongRod = panelPose.center.clone().sub(rodPose.center).dot(panelNormal) / denominator;
  if (Math.abs(distanceAlongRod) > rodPose.halfSize.z + panelPose.halfSize.y + 0.5) return null;
  const intersection = rodPose.center.clone().addScaledVector(rodAxis, distanceAlongRod);
  const panelLocal = intersection.clone().sub(panelPose.center).applyQuaternion(panelPose.quaternion.clone().invert());
  const rodDiameter = rodPose.halfSize.x * 2;
  const cutout = cutouts.find((candidate) => {
    const holeX = (candidate.xMm - panelPose.size[0] / 2) * panelPose.scale.x;
    const holeZ = (candidate.zMm - panelPose.size[2] / 2) * panelPose.scale.z;
    const radialError = Math.hypot(panelLocal.x - holeX, panelLocal.z - holeZ);
    return candidate.diameterMm + 0.25 >= rodDiameter
      && radialError <= Math.max(0.5, (candidate.diameterMm - rodDiameter) / 2 + 0.5);
  });
  return cutout ? { cutout, panelNormal, intersection } : null;
}

function projectedRadius(pose, direction) {
  const localAxes = [
    new THREE.Vector3(1, 0, 0).applyQuaternion(pose.quaternion),
    new THREE.Vector3(0, 1, 0).applyQuaternion(pose.quaternion),
    new THREE.Vector3(0, 0, 1).applyQuaternion(pose.quaternion),
  ];
  return localAxes.reduce(
    (sum, axis, index) => sum + Math.abs(axis.dot(direction)) * pose.halfSize.getComponent(index),
    0,
  );
}

function isShaftStop(part, relation) {
  if (part.kind !== "joint") return false;
  if (relation.behavior === "stop") return true;
  if (part.libraryPart.model?.startsWith("LIMITER-")) return true;
  const port = part.libraryPart.geometry?.ports?.find(({ id }) => id === relation.portId);
  return port?.behavior === "stop";
}

function panelHoleRetainerIssues(projectId, rod, panel, holeMatch, snapshot, poses) {
  const panelPose = poses.get(panel.id);
  const panelHalfThickness = projectedRadius(panelPose, holeMatch.panelNormal);
  const retainers = snapshot.assemblyConnections.flatMap((relation) => {
    if (relation.shaftId !== rod.id) return [];
    const part = snapshot.addedParts.find(({ id }) => id === relation.connectorId);
    if (!part || !isShaftStop(part, relation)) return [];
    const pose = poses.get(part.id);
    const signedCenterDistance = pose.center.clone().sub(panelPose.center).dot(holeMatch.panelNormal);
    const surfaceGapMm = Math.abs(signedCenterDistance) - panelHalfThickness - projectedRadius(pose, holeMatch.panelNormal);
    if (surfaceGapMm < -0.5 || surfaceGapMm > 3) return [];
    return [{ part, side: signedCenterDistance < 0 ? "lower" : signedCenterDistance > 0 ? "upper" : "inside", surfaceGapMm }];
  });
  const issues = [];
  for (const side of ["lower", "upper"]) {
    if (retainers.some((retainer) => retainer.side === side)) continue;
    issues.push({
      projectId,
      category: `panel-hole-missing-${side}-retainer`,
      partIds: [rod.id, panel.id],
      message: `${rod.id} passes through ${panel.id} at ${holeMatch.cutout.id}, but no connected shaft limiter is in direct ${side} contact (0-3 mm surface gap).`,
    });
  }
  return issues;
}

export function validateProjectClearancesValue(value) {
  const backup = validateProjectImportValue(value);
  const issues = [];
  for (const project of backup.projects) {
    const snapshot = project.snapshot;
    const parts = snapshot.addedParts;
    const poses = new Map(parts.map((part) => [part.id, partPose(part, snapshot)]));
    const connectedJointRodPairs = new Set(snapshot.assemblyConnections.map(({ connectorId, shaftId }) => pairKey(connectorId, shaftId)));
    const threadedAssemblyPairs = new Set(snapshot.assemblyConnections.flatMap(({ connectorId, shaftId }) => {
      const connector = parts.find(({ id }) => id === connectorId);
      const stem = parts.find(({ id }) => id === shaftId);
      return connector?.kind === "joint" && stem?.kind === "joint" ? [pairKey(connectorId, shaftId)] : [];
    }));
    const connectedThreadedJointPairs = new Set(snapshot.preciseAssemblyRelations.flatMap((relation) =>
      relation.type === "thread-bore"
        && relation.status === "valid"
        && threadedAssemblyPairs.has(pairKey(relation.fixedPartId, relation.movingPartId))
        ? [pairKey(relation.fixedPartId, relation.movingPartId)]
        : []));

    for (let leftIndex = 0; leftIndex < parts.length; leftIndex += 1) {
      for (let rightIndex = leftIndex + 1; rightIndex < parts.length; rightIndex += 1) {
        const left = parts[leftIndex];
        const right = parts[rightIndex];
        const kinds = new Set([left.kind, right.kind]);
        const checkPair = kinds.has("panel")
          || (left.kind === "joint" && right.kind === "joint")
          || (left.kind === "rod" && right.kind === "rod")
          || kinds.has("joint") && kinds.has("rod");
        if (!checkPair) continue;
        if (!insetObb(poses.get(left.id)).intersectsOBB(insetObb(poses.get(right.id)), 1e-8)) continue;

        if (kinds.has("joint") && kinds.has("rod") && connectedJointRodPairs.has(pairKey(left.id, right.id))) continue;
        if (left.kind === "joint" && right.kind === "joint" && connectedThreadedJointPairs.has(pairKey(left.id, right.id))) continue;
        if (kinds.has("panel") && kinds.has("rod")) {
          const panel = left.kind === "panel" ? left : right;
          const rod = left.kind === "rod" ? left : right;
          const holeMatch = declaredPanelHoleForRod(rod, panel, snapshot, poses);
          if (holeMatch) {
            issues.push(...panelHoleRetainerIssues(project.id, rod, panel, holeMatch, snapshot, poses));
            continue;
          }
        }

        const category = kinds.has("panel")
          ? "panel-penetration"
          : left.kind === "joint" && right.kind === "joint"
            ? "connector-connector"
            : left.kind === "rod" && right.kind === "rod"
              ? "shaft-shaft"
              : "unrelated-connector-shaft";
        issues.push({
          projectId: project.id,
          category,
          partIds: [left.id, right.id],
          message: `${left.id} (${left.kind}) intersects ${right.id} (${right.kind}) after a ${collisionInsetMm} mm per-part contact inset.`,
        });
      }
    }
  }
  return { backup, issues };
}

async function main() {
  const inputArg = process.argv[2];
  if (!inputArg) {
    console.error("Usage: node validate_project_clearances.mjs <AxisFrame-project.json>");
    process.exit(2);
  }
  const inputPath = path.resolve(process.cwd(), inputArg);
  const result = validateProjectClearancesValue(fs.readFileSync(inputPath, "utf8"));
  if (result.issues.length > 0) {
    for (const issue of result.issues) {
      console.error(`COLLISION ${issue.category}: ${issue.message}`);
    }
    throw new Error(`${result.issues.length} unintended solid intersection(s).`);
  }
  console.log(`CLEARANCE_VALID: ${result.backup.projects.length} project(s), 0 unintended solid intersections.`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main();
  } catch (error) {
    console.error(`CLEARANCE_INVALID: ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
