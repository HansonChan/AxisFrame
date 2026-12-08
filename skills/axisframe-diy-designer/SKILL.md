---
name: axisframe-diy-designer
description: Interview the user, then design buildable AxisFrame optical-shaft DIY objects from purpose, dimensions, load, placement, shaft preferences, panel material, finish, fixed or adjustable joint geometry, mirrored instances, and optional threaded brake casters. Use when asked to design, size, revise, compare, produce a BOM/cut list for, import, or validate a rack, shelf, stand, mobile frame, pegboard support, furniture item, angled structure, or other DIY object made from current AxisFrame shafts, connectors, panels, and assembly rules.
---

# AxisFrame DIY Designer

Turn a plain-language need into an auditable concept design that uses current AxisFrame components and assembly semantics. Treat samples as patterns, not as verified truth.

Run the examples and validators from the AxisFrame repository root after `npm ci`, using Node.js 22.18+ and Python 3.10+. The skill can be invoked by name or by pointing Codex to this file. If invoked from an installed copy, use the scripts in the checkout so they load that checkout's schema. The summarized archetypes are available without the private sample exports.

## Workflow

### 1. Normalize the brief

Extract:

- purpose and objects supported;
- outer width × depth × height in mm;
- required clear openings, levels, and adjustable regions;
- estimated static load, load location, and likely side loads;
- floor, desktop, wall, or mixed installation;
- fixed, mobile, or sliding behavior;
- fixed-angle, field-adjustable, or repeatedly articulated joints;
- preferred shaft diameter or permission to recommend one;
- preferred panel material, panel color/transparency, exposed-metal finish, and other visual constraints.

Mark each item as known, missing, or safe to assume. Do not start selecting parts or drawing topology yet.

### 2. Run the pre-design intake

For every new design, ask one compact batch of 3–6 questions before selecting an archetype, choosing components, calculating dimensions, or generating files. Read [intake-question-guide.md](references/intake-question-guide.md) before composing the questions.

- Ask only questions whose answers can change topology, compatibility, clearances, safety, procurement, or the visible result.
- Do not repeat facts already supplied. Replace answered generic questions with design-specific ones.
- Always resolve the intended payload and load, placement/mounting mode, and whether the stated dimensions are outer limits or required clear space.
- Always ask whether the user requires a specific available shaft diameter or wants the skill to recommend one.
- For any design with panels, ask for panel material, thickness if constrained, and color/transparency.
- When the object contains sloped members, folding sections, or adjustable branches, ask for the target included angle, rotation plane, and whether the joint must lock during use.
- Ask for the exposed shaft/connector finish or color when appearance matters. Treat non-catalog colors as procurement/finishing preferences, not ready SKUs.
- Offer concise choices and a recommended default when that reduces user effort.
- Add at most one short sentence explaining why the unanswered items matter.

After asking the questions, stop and wait for the user's answer. Do not produce topology, BOM, validation JSON, or an AxisFrame project in the same turn.

Skip this intake gate only when the user explicitly asks to use defaults or not to ask questions, or when revising an existing design whose relevant choices are already recorded. In that case, state the inherited/default assumptions before continuing.

### 3. Load only the needed knowledge

- Always read [assembly-rules.md](references/assembly-rules.md).
- Read [component-catalog.md](references/component-catalog.md) before choosing a model or SKU.
- Read [sample-patterns.md](references/sample-patterns.md) to select an archetype or when the user mentions an existing sample.
- Read [output-contract.md](references/output-contract.md) before producing the final design or machine-readable plan.
- Read [axisframe-project-import.md](references/axisframe-project-import.md) before generating any final design files. The primary machine deliverable is an application-importable project; the engineering validator plan is secondary.

Do not use an unlisted SKU or interpolate a stock variant. Prefer `ready` components. Use `review` components only with a visible procurement/dimension warning.

### 4. Choose and adapt an archetype

Select the nearest sample pattern by load path and mounting mode. State what is reused and what is changed. Never copy sample transforms, diameter pairings, or recorded connections without revalidation.

Choose one primary shaft diameter. Use Ø10 mm by default for ordinary household concept designs only when the load does not justify another choice. A diameter choice is a compatibility decision, not a load rating.

Use a fixed cross/T/parallel connector when its stock geometry already matches the required relation. Use an equal-bore swivel clamp only when the design needs a non-orthogonal or adjustable coplanar relation, or its exact bore pitch. Treat the center pivot and its locking/load capacity as procurement checks, not as certified properties.

Treat `CASTER-BRAKE-2IN-M8` as a review-only mobility component. Its M8 × 20 mm stem may mate only to a compatible typed shaft-bore port through the dedicated threaded relation; do not model the stem as an ordinary optical shaft or claim a wheel/load rating from the visual envelope.

### 5. Build the topology before dimensions

Define:

1. grounded or fixed nodes;
2. vertical and horizontal shaft runs;
3. connector ports and current world-axis direction;
4. panel supports or explicit mounts;
5. bracing and anti-tip footprint;
6. optional slide or stop relations.
7. solid envelopes and intentional clearances between panels, connectors, shafts, and braces.

Use the AxisFrame world-coordinate contract: X = left/right width, Y = vertical height, and Z = front/back depth. Never substitute a Z-up CAD convention.

Every connector-to-shaft relation must name the connector, port, shaft, and verified axis angle. Visual overlap is not a relation. Do not rotate parts implicitly to make a relation work.

Treat connection validity and solid collision as separate gates. A connector may have valid bore axes while its rotated body penetrates a panel or another connector. Reserve the full rotated connector envelope before placing a panel.

For every mirrored or non-uniformly scaled instance, apply the signed local XYZ scale to both port positions and port directions before applying the instance XYZ Euler rotation. Negative scale values are valid mirrors; replacing them with absolute values moves an asymmetric bore to the wrong side. Zero scale is invalid.

For an M8 threaded stem/bore mate, record both representations required by the editor: the bore-side `assemblyConnections` entry and a matching valid `thread-bore` precise relation that names both component ports and preserves the fixed-first/moving-second selection order. The solver translates only the second component and never rotates either part.

For every `EQUAL-SWIVEL-D-D` connector, also record:

- `leftDeg` for `P1-Z` and `rightDeg` for `P2-Z`, each within −180° to 180°;
- the connector instance XYZ Euler rotation separately from the two internal angles;
- each shaft's actual world direction, including a direction vector for a diagonal shaft;
- the derived world direction of both ports after internal-angle and instance-rotation transforms.

Do not call the two swivel bores “parallel” unless their final undirected axes are actually parallel. Changing either swivel angle changes the port directions, clears that connector's shaft relations in the editor, and requires a new solve.

For a freestanding frame with three or more posts, explicitly close every load-bearing level with rod connections in both horizontal axes, or provide a verified diagonal/back-plane brace. Do not count a shelf panel as the only connection between post planes.

### 6. Resolve dimensions and stock

Work from required clear space outward. Account for panel thickness, the full rotated connector envelope, bore-center offsets, feet, and safe edge setbacks. Report:

- target outer envelope;
- clear usable envelope;
- every shaft cut length and quantity;
- every connector SKU and quantity;
- panels with width × depth/length × thickness;
- fasteners, feet, wall anchors, and unmodeled items separately.

For an equal-bore swivel clamp, calculate the final angle-dependent envelope and collision clearance from the selected stock row. Do not use the default 0° preview envelope as a substitute for the final pose.

Respect per-port maximum clearance. The general shaft-bore rule permits up to 2 mm bore clearance, but both stock `EQUAL-CROSS-D-D` bores override this with `maximumClearanceMm: 0.25`; therefore an Ø8 shaft does not fit an Ø10 stock cross clamp. Preserve this metadata in newly generated component definitions and apply the same legacy fallback when an older embedded cross-clamp snapshot omits it.

For a brake caster, include the complete 68 × 29 × 86 mm modeled envelope, the 66 mm installed height, wheel/brake swing clearance, and tool access to the M8 stem. Treat the fork, swivel housing, brake pedal envelope, load rating, brake holding force, and substrate suitability as unresolved until supplier-verified.

Place shelf panels above support shafts and connector bodies. Do not use acrylic transparency as evidence that a visible connector is outside the panel. A shaft may pass through a panel only when the project contains a compatible, aligned `panelCutout`.

When a vertical shaft intentionally passes through a load-bearing shelf panel, use the complete drilled-panel sandwich module at every hole:

1. declare a round `panelCutout` aligned with the shaft, with stock-compatible clearance and adequate edge setback;
2. connect a stock shaft limiter to that same shaft immediately below the panel (0-3 mm surface gap) so the limiter, not the hole wall, carries vertical load;
3. connect a second stock shaft limiter immediately above the panel (0-3 mm surface gap) to prevent lift-off and rattle;
4. keep both limiter bodies tangent to the panel faces, never embedded in the panel volume;
5. record both limiter-to-shaft relations with `behavior: "stop"` and plan assembly order before trapping the panel between them.

The hole is a guide/clearance feature, not a load-bearing connector. A through-panel shaft with only a hole, only a lower limiter, or only an upper limiter is incomplete unless the user explicitly requests a removable/lift-off panel; in that exception, label the missing restraint and do not describe the panel as fully fixed.

Prefer 500 mm and 1000 mm recorded shaft stock. Flag every shaft longer than 1000 mm for supplier confirmation or a split-and-brace redesign.

### 7. Validate

Write the engineering validator plan defined in [output-contract.md](references/output-contract.md), using a filename ending in `.validation.json`, then run:

```bash
python3 skills/axisframe-diy-designer/scripts/validate_design.py path/to/design.validation.json
```

Resolve every `ERROR`. Explain remaining `WARNING` items. Do not claim the design passed unless the command exits with code 0 and prints `VALID`.

The validator plan is an internal engineering artifact, never the user-facing import file. For every completed design, generate a separate current-version `axisframe-project-backup` as the primary machine deliverable:

1. inspect the current `src/domain/projects/projectSchema.ts`, `src/domain/model/editorSchema.ts`, and the relevant component definition modules;
2. create the wrapper and complete snapshot with `skills/axisframe-diy-designer/scripts/create_project_scaffold.mjs`;
3. populate full component definitions, typed ports, transforms, materials, and assembly relations from the current source code;
4. run `node skills/axisframe-diy-designer/scripts/validate_project_import.mjs <AxisFrame_project.json>`;
5. run `node skills/axisframe-diy-designer/scripts/validate_project_clearances.mjs <AxisFrame_project.json>` and resolve every collision;
6. import through the real Create → Import JSON flow and verify the opened project, stored counts, rendered structure tree, measured envelope, and zero browser/page errors.

For projects with mirrors, also verify the rendered physical bore center against the connected shaft after import. For projects with threaded casters, verify both the `assemblyConnections` entry and the valid `thread-bore` precise relation survive import.

Do not hand off the import file if the import validator, clearance validator, or real UI import fails. Never rename the engineering validator plan to look like an AxisFrame export.

Also perform the qualitative checks the script cannot prove:

- load is distributed rather than concentrated on an unsupported span;
- side pull, impact, rolling, and user interaction are considered;
- fasteners and mounting surfaces suit the real substrate;
- cut lengths leave enough engagement around each bore;
- freestanding multi-post frames resist racking through closed rod loops or explicit bracing independent of the panel;
- moving parts have stops and pinch-point clearance;
- mobile frames have the intended number of grounded wheels/feet, brake access, wheel swivel clearance, and a supplier-confirmed load/brake rating;
- swivel joints have a stated locked-use angle, accessible fasteners, collision clearance through the intended range, and a supplier-confirmed center-pivot/locking method;
- the design can be assembled in the stated sequence.

### 8. Deliver

Follow [output-contract.md](references/output-contract.md). Lead with the proposed object and dimensions, then show topology, BOM/cut list, assembly order, validation, assumptions, and procurement-before-build checks.

Deliver files in this order:

1. `AxisFrame_<project-name>_<YYYYMMDD>.json` — current application-importable backup, linked as the primary file;
2. reader-facing design document;
3. `<project-name>.validation.json` — clearly labeled internal engineering validation plan, only when useful for audit.

The import file must be produced even when the user did not explicitly say “导入”; this prevents the internal plan from being mistaken for the project. State the application-measured outer envelope, not only the nominal coordinate envelope.

Always state that AxisFrame's self-weight/topology checks are concept-stage checks, not a certified load rating, fatigue analysis, impact test, or finite-element validation.

## Revision Rules

When the user changes a dimension, load, panel count, mounting mode, connector stock variant, signed instance scale/mirror, instance rotation, swivel angle, or threaded wheel/base interface:

1. identify which clearances and spans changed;
2. recompute affected cut lengths;
3. re-evaluate connector count and support topology;
4. invalidate incompatible recorded relations;
5. recompute dynamic port directions and final component bounds;
6. rerun the engineering, import, and clearance validators;
7. summarize the delta instead of restating unchanged sections.

## Hard Stops

Do not finalize a build-ready recommendation when:

- a bore/shaft pair fails the asymmetric fit rule;
- a stock equal-bore cross clamp is paired with a different shaft diameter, including the formerly accepted Ø8-shaft/Ø10-cross legacy case;
- a mirrored/non-uniformly scaled connector was solved with absolute scale or a zero scale;
- a threaded stem/bore pair exceeds its current strict fit tolerance, exceeds 7.5° axis mismatch, omits either the assembly connection or matching valid `thread-bore` relation, or relies on automatic rotation;
- a multi-port connector is missing a required structural relation;
- a swivel connector omits either internal angle or its instance rotation, or a derived port axis misses its shaft by more than 5°;
- a panel has fewer than two independent support sources;
- a load-bearing panel is crossed by a shaft without a declared compatible hole, or a declared through-hole lacks connected lower and upper shaft limiters in direct 0-3 mm face contact;
- no grounded/fixed load path exists;
- the center-of-mass projection is outside the support footprint;
- the requested load requires a rating that the available component data does not provide.
- the primary JSON lacks the current `axisframe-project-backup` envelope, complete embedded component geometry/typed ports, or current `rotX/rotY/rotZ` transforms;
- any connector intersects a panel, any two connector bodies intersect, an unrelated connector intersects a shaft, two shafts occupy the same solid volume, or a shaft crosses a panel without an aligned compatible cutout;
- the generated project has not passed `validate_project_import.mjs`, `validate_project_clearances.mjs`, and a real application import.

In these cases, return a concept with explicit blockers and the smallest information or component change needed to proceed.
