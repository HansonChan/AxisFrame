#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { createProjectBackup, PROJECT_SCHEMA_VERSION } from "../../../src/domain/projects/projectSchema.ts";

function usage() {
  console.error(
    "Usage: node create_project_scaffold.mjs <output.json> <project-name> <width-mm> <depth-mm> <height-mm> [project-id]",
  );
}

const [, , outputArg, nameArg, widthArg, depthArg, heightArg, idArg] = process.argv;
if (!outputArg || !nameArg || !widthArg || !depthArg || !heightArg) {
  usage();
  process.exit(2);
}

const dimensions = {
  width: Number(widthArg),
  depth: Number(depthArg),
  height: Number(heightArg),
};
if (!Object.values(dimensions).every((value) => Number.isFinite(value) && value > 0)) {
  throw new Error("Width, depth, and height must be positive finite millimetre values.");
}

const safeId = nameArg
  .normalize("NFKD")
  .replace(/[^\p{Letter}\p{Number}]+/gu, "-")
  .replace(/^-+|-+$/g, "")
  .toLowerCase()
  .slice(0, 60) || "generated-design";
const timestamp = new Date().toISOString();
const builtInIds = [
  ...Array.from({ length: 16 }, (_, index) => `R-${String(index + 1).padStart(3, "0")}`),
  ...Array.from({ length: 3 }, (_, index) => `P-${String(index + 1).padStart(3, "0")}`),
  ...Array.from({ length: 12 }, (_, index) => `J-${String(index + 1).padStart(3, "0")}`),
];

const project = {
  id: idArg ?? `project-${safeId}`,
  name: nameArg,
  version: PROJECT_SCHEMA_VERSION,
  createdAt: timestamp,
  updatedAt: timestamp,
  snapshot: {
    schemaVersion: PROJECT_SCHEMA_VERSION,
    dimensions,
    background: "room",
    referenceImageDataUrl: null,
    referenceImageVisible: false,
    transforms: {},
    materials: {},
    resolvedRiskIds: [],
    deletedIds: builtInIds,
    addedParts: [],
    userGroups: [],
    hiddenIds: [],
    lockedIds: [],
    isolatedIds: [],
    assemblyConnections: [],
    preciseAssemblyRelations: [],
    panelCutouts: {},
  },
};

const outputPath = path.resolve(process.cwd(), outputArg);
fs.mkdirSync(path.dirname(outputPath), { recursive: true });
fs.writeFileSync(outputPath, `${JSON.stringify(createProjectBackup([project]), null, 2)}\n`, "utf8");
console.log(`Wrote AxisFrame project scaffold v${PROJECT_SCHEMA_VERSION}: ${outputPath}`);
