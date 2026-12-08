# AxisFrame Project Import Format

Read this when the user asks to import, restore, open, or continue editing a generated design in the AxisFrame application.

Source of truth:

- `src/domain/projects/projectSchema.ts`
- `src/domain/model/editorSchema.ts`
- `src/app/App.tsx` types `SavedProject`, `EditorSnapshot`, `LibraryPart`, and `PartMaterial`
- Optional historical example: `sample/projects/AxisFrame_projects_20260724.json`, not required or included in the public checkout.

## Boundary

Do not give the internal `validate_design.py` input to the user as an import file. Although the parser accepts a single saved-project object, Skill output must always use this current backup envelope:

```json
{
  "schema": "axisframe-project-backup",
  "schemaVersion": 2,
  "exportedAt": "2026-07-25T08:30:00.000Z",
  "projects": []
}
```

Each `projects[]` entry must contain:

- string `id` and `name`;
- `version: 2`;
- ISO `createdAt` and `updatedAt`;
- a complete `snapshot`.

Create the shell from the current runtime constant instead of typing the version by hand:

```bash
node skills/axisframe-diy-designer/scripts/create_project_scaffold.mjs \
  artifacts/designs/AxisFrame_<name>_<YYYYMMDD>.json \
  "<project name>" <width-mm> <depth-mm> <height-mm> <project-id>
```

## Required snapshot content

Include:

- `schemaVersion: 2`;
- `dimensions` with `width`, `height`, and `depth`;
- `transforms`;
- `materials`;
- `resolvedRiskIds`;
- `deletedIds`;
- `addedParts`;
- `userGroups`;
- `hiddenIds`, `lockedIds`, and `isolatedIds`;
- `assemblyConnections`;
- `preciseAssemblyRelations`;
- `panelCutouts`.

For a fixed load-bearing panel crossed by a shaft, `panelCutouts` is only the machining declaration. The snapshot must also contain a lower and upper shaft-limiter part at that hole, with both limiter/shaft pairs recorded in `assemblyConnections` using `behavior: "stop"`. Keep each limiter face 0-3 mm from the corresponding panel face and out of the panel volume.

Use `deletedIds` to remove the 16 built-in rods, 3 built-in panels, and 12 built-in connectors when the generated project is entirely custom.

## Component instances

Every `addedParts[]` entry needs:

```json
{
  "id": "R-101",
  "kind": "rod",
  "libraryPart": {}
}
```

Serialize the full `libraryPart`, including its model, dimensions, material metadata, geometry primitives, and typed ports. Do not provide only a SKU: the project snapshot must remain renderable even when the live catalog changes.

For parameterized shafts:

- keep `libraryPart.shaftParameters` as the base diameter and base length;
- set transform `sizeX` to the length percentage of the base length; a 460 mm cut from a 1000 mm base is `46`, not `460`;
- set transform `sizeY` to the effective shaft diameter;
- orient the shaft's local Z axis into world X/Y/Z with the saved Euler rotation.

For an equal-bore swivel clamp:

- set `libraryPart.model` to an exact stock model: `EQUAL-SWIVEL-8-8`, `-10-10`, `-12-12`, or `-15-15`;
- include `equalBoreSwivelClampDiameter`;
- include `equalBoreSwivelClampAngles` with finite `leftDeg` and `rightDeg` values in −180°…180°;
- regenerate `dimensions`, boolean geometry, and both typed port records for those final angles;
- preserve each port's explicit `direction`; `axis: "z"` alone is insufficient once a half is rotated;
- keep the connector instance `rotX/rotY/rotZ` in `transforms` separate from the internal half angles. `rotationX`, `rotationY`, and `rotationZ` are not current fields and fail deterministic validation.

For current equal-bore cross clamps, preserve `maximumClearanceMm: 0.25` on both typed shaft-bore ports. The application applies this policy to older `EQUAL-CROSS-*` snapshots that omit the field, but newly generated projects must use the current component definition rather than relying on migration.

For `CASTER-BRAKE-2IN-M8`:

- keep its catalog status `review` and embed the full 68 × 29 × 86 mm component definition from `createBrakeCasterDefinition()`;
- preserve `THREAD-M8` as a local-Y `shaft-end` port with diameter 8, fixed behavior, 0.25 mm tolerance, and capacity 1;
- retain the component finish/primitives and the supplier-check boundary; do not recast the wheel as a rod instance.

Instance `x`, `y`, and `z` are offsets in millimetres from AxisFrame's generated base position, not absolute world centers. Derive them with the same logic as `transformAtWorldPoint`.

Every transform must contain these 12 finite fields:

```text
x y z sizeX sizeY sizeZ rotX rotY rotZ scaleX scaleY scaleZ
```

Scale fields must be non-zero, not necessarily positive. Negative `scaleX/scaleY/scaleZ` values are valid mirrors. For every fitted port, use:

```text
worldPortPosition = instanceCenter + EulerXYZ(signedScale ⊙ fittedLocalPortPosition)
worldPortDirection = normalize(EulerXYZ(signedScale ⊙ localPortDirection))
```

Do not replace signed scale with absolute scale when authoring or validating a connection. Absolute scale is appropriate only for envelope size.

For added parts, base position depends on order among parts of the same kind. With world coordinates expressed in millimetres, current bases are:

- rod index `i`: `(0, height/2 + 55, i × 25)`;
- panel index `i`: `(0, height/2 + 48 + i × 32, 0)`;
- joint index `i`: `(0, height/2 + 40 + i × 35, 0)`.

Preserve the exact same-kind ordering used by `addedParts` when computing offsets.

Use current domain functions such as `createEqualBoreCrossClampDefinition`, `createEqualBoreTClampDefinition`, and `createEqualBoreSwivelClampDefinition` for geometry. Their raw ports must be upgraded to the current typed-port fields: `kind`, `behavior`, `toleranceMm`, and `capacity`.

Current material identifiers are:

```text
oak walnut acrylic acrylicOrange acrylicKleinBlue acrylicGreen
stainless matteBlack whiteMetal
```

## Connections

Each `assemblyConnections[]` entry must name:

- `connectorId`;
- `portId`;
- `shaftId`;
- normalized `positionOnShaft` from 0 to 1;
- `behavior`: `fixed`, `slide`, or `stop`.

The current threaded joint-to-joint relation intentionally reuses this record shape:

```json
{
  "connectorId": "J-BORE",
  "portId": "SHAFT",
  "shaftId": "J-CASTER",
  "positionOnShaft": 0.5,
  "behavior": "fixed"
}
```

Here `connectorId` is the component carrying the typed shaft-bore, while `shaftId` is the component carrying `THREAD-M8`; the latter is a joint instance, not an optical-shaft rod. This exception is valid only with a matching precise relation:

```json
{
  "id": "REL-THREAD-J-BORE-SHAFT-J-CASTER",
  "type": "thread-bore",
  "fixedPartId": "J-BORE",
  "movingPartId": "J-CASTER",
  "fixedFeatureId": "SHAFT",
  "movingFeatureId": "THREAD-M8",
  "status": "valid",
  "residualMm": 0,
  "message": "M8 ↔ Ø8"
}
```

`fixedPartId` and `movingPartId` preserve selection order and may be reversed when the user selected the caster first; the feature IDs must remain attached to their actual parts. Current threaded matching preserves both rotations, translates only the moving part, uses a 7.5° axis tolerance, and applies the ports' strict fit tolerance.

Serialize only geometrically valid relations. A relation record does not repair a visually misaligned transform.

If the imported design changes a swivel diameter or angle after connections were authored, remove every `assemblyConnections` record for that connector, mark its precise relations invalid, regenerate its geometry/ports, and solve again. Do not carry old relations across a dynamic port-direction change.

## Verification

Before delivery:

1. run `node skills/axisframe-diy-designer/scripts/validate_project_import.mjs <file>`;
2. confirm it prints `VALID_IMPORT`;
3. run `node skills/axisframe-diy-designer/scripts/validate_project_clearances.mjs <file>`;
4. confirm it prints `CLEARANCE_VALID`;
5. import the file through the real Create → Import JSON flow;
6. confirm the intended project opens;
7. compare stored part and connection counts;
8. inspect the rendered model and structure tree;
9. record the application's measured envelope, including connector bodies;
10. confirm no browser console or page errors;
11. for every swivel, compare stored angles, rendered half poses, dynamic port directions, and post-import connection counts.
12. for every mirrored connector, verify the physical bore—not only its nominal axis label—coincides with the intended shaft after signed scale and rotation.
13. for every threaded caster, verify the joint-to-joint assembly record, valid `thread-bore` relation, M8/Ø8 feature IDs, brake access, and measured wheel envelope survive import.

Static JSON parsing, a headless schema assertion, or an engineering-plan `VALID` result does not replace clearance checking and the real import. If any gate fails, do not hand off the file.

Name the user-facing file distinctly, for example:

```text
AxisFrame_<project-name>_<YYYYMMDD>.json
```
