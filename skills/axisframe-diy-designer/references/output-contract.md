# Output Contract

The machine-readable plan in this document is for the skill validator. It is **not directly importable by the AxisFrame application**. Save it with a `.validation.json` suffix. The primary JSON deliverable must instead follow [axisframe-project-import.md](axisframe-project-import.md).

## Reader-facing design

Deliver these sections in order:

1. **Proposal** — object name, target outer size, usable clear size, primary shaft diameter, and matched sample/archetype.
2. **Topology** — grounded/fixed nodes, shaft runs by X/Y/Z world axis, connector nodes and port use, panel supports, bracing, and anti-tip measures.
3. **BOM and cut list** — exact SKU, status, quantity, cut length, panel size/material, fasteners, feet/anchors, waste/stock assumption.
4. **Assembly order** — staged sequence that does not require an impossible trapped-part insertion.
5. **Validation** — engineering, import-schema, and solid-clearance command/results plus qualitative checks.
6. **Assumptions and open checks** — distinguish known project data, calculated choices, and user/supplier measurements still needed.

Use millimetres and kilograms. Put alternatives after the primary proposal.

## Machine-readable plan

Save an internal validation JSON file with this shape before claiming engineering-rule validation:

```json
{
  "schemaVersion": 1,
  "design": {
    "name": "Example shelf",
    "overallDimensionsMm": { "width": 600, "depth": 300, "height": 500 },
    "primaryShaftDiameterMm": 10
  },
  "shafts": [
    { "id": "R-001", "diameterMm": 10, "cutLengthMm": 500, "axis": "z" },
    {
      "id": "R-002",
      "diameterMm": 10,
      "cutLengthMm": 300,
      "direction": [0, -0.707107, 0.707107]
    }
  ],
  "connectors": [
    {
      "id": "J-001",
      "model": "EQUAL-SWIVEL-10-10",
      "swivelAnglesDeg": { "leftDeg": 0, "rightDeg": 45 },
      "rotationDeg": { "x": 0, "y": 0, "z": 0 },
      "scale": { "x": 1, "y": 1, "z": 1 }
    }
  ],
  "panels": [
    {
      "id": "P-001",
      "model": "PANEL-001",
      "dimensionsMm": { "width": 560, "depth": 280, "thickness": 12 },
      "supportIds": ["R-001", "R-002"]
    }
  ],
  "connections": [
    {
      "connectorId": "J-001",
      "portId": "P1-Z",
      "shaftId": "R-001",
      "axisAngleDeg": 0
    },
    {
      "connectorId": "J-001",
      "portId": "P2-Z",
      "shaftId": "R-002",
      "axisAngleDeg": 0
    }
  ],
  "threadedConnections": [],
  "groundedPartIds": ["R-001"],
  "stability": {
    "supportFootprintMm": { "width": 600, "depth": 300 },
    "loadedCenterOfMassProjectionMm": { "xFromCenter": 0, "zFromCenter": 20 },
    "minimumDesiredMarginMm": 20
  },
  "assumptions": ["Payload centered on the panel."],
  "openChecks": ["Confirm connector rated load with supplier."]
}
```

Rules:

- IDs must be unique across shafts, connectors, and panels.
- Use `axis: "x" | "y" | "z"` for a cardinal shaft. Use a non-zero three-number `direction` vector for a diagonal shaft. If both are present they must describe the same undirected line.
- `axisAngleDeg` is the measured smallest angle between the port's current world axis and shaft axis. Do not invent zero without deriving the pose.
- Every `EQUAL-SWIVEL-D-D` connector must contain both `swivelAnglesDeg.leftDeg/rightDeg` in −180°…180° and a finite `rotationDeg` XYZ object. These internal angles are separate from the instance rotation.
- For swivel ports, derive the local direction from the stored angle, apply the connector's XYZ Euler rotation, and compare the result with the connected shaft direction. The validator cross-checks this computed angle against `axisAngleDeg`.
- Connector `scale` defaults to `{x:1,y:1,z:1}`. Each value must be finite and non-zero; negative values are mirrors. Apply signed scale to local port directions before the XYZ Euler rotation. Application-import port positions use the same signed-scale-first order.
- Stock `EQUAL-CROSS-D-D` ports allow at most 0.25 mm clearance. Do not apply the general 2 mm rule to this family.
- Put M8 caster mates in `threadedConnections`, not ordinary shaft `connections`. Each record names `fixedPartId`, `movingPartId`, `stemConnectorId`, `stemPortId`, `boreConnectorId`, `borePortId`, and measured `axisAngleDeg`; the current threaded limit is 7.5° and current M8/Ø8 fit is strict to 0.25 mm.
- In the application project, every threaded record must become both the bore-side joint-to-joint `assemblyConnections` record and the matching valid `thread-bore` precise relation described in [axisframe-project-import.md](axisframe-project-import.md).
- List only load-bearing panel supports in `supportIds`.
- For every shaft-through-panel hole in the application project, list the lower limiter as a load-bearing support and preserve both lower and upper limiter-to-shaft `stop` relations. The clearance validator rejects a hole without both face-adjacent retainers.
- `groundedPartIds` may also contain explicitly fixed wall/desk mounts, but explain the substrate and anchor in `assumptions`.
- The stability projection uses the center of the rectangular support footprint as origin.
- The schema records concept-level topology, not exact AxisFrame editor transforms.

Run:

```bash
python3 skills/axisframe-diy-designer/scripts/validate_design.py design.validation.json
```

Exit code 0 and `VALID` mean only that the plan satisfies the encoded catalog and topology rules.

Do not link this file as “下载项目” or give it an `AxisFrame_...json` export-style name. Deliver the actual application project first.

For the application project, also require:

```bash
node skills/axisframe-diy-designer/scripts/validate_project_import.mjs AxisFrame_project.json
node skills/axisframe-diy-designer/scripts/validate_project_clearances.mjs AxisFrame_project.json
```

`VALID_IMPORT` does not imply `CLEARANCE_VALID`; both are required.
