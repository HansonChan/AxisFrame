# AxisFrame Assembly Rules

Use this as the assembly-rule summary for concept design. The current implementations in `src/domain/assembly/assembly.ts` and `src/domain/assembly/structuralAnalysis.ts` are the source of truth. The local product notes in `docs/product/AxisFrame_装配规则_v1.0.md` may not be present in a public checkout.

## Mechanical relations

- A shaft may carry multiple connectors, including multiple connectors at the same normalized axial position.
- Capacity belongs to a connector port, not to the whole shaft.
- Different ports of one connector cannot consume the same shaft in one solve.
- Only a `shaft-bore` port participates in connector-to-shaft fitting. Mount, fastener, flange, lock, and support ports do not.
- A recorded/validated relation is required; visual overlap alone is invalid.
- A threaded stem/bore mate is a joint-to-joint exception to the ordinary connector/shaft graph. Store the bore component as `connectorId`, the stem component as `shaftId`, and also store a matching valid `thread-bore` precise relation.

## Bore fit

Let `clearance = bore diameter − shaft diameter`.

- If clearance is non-negative, accept only `clearance ≤ 2 mm`.
- If clearance is negative, accept only `abs(clearance) ≤ 0.25 mm`.
- Do not treat the rule as symmetric. An Ø8 bore rejects an Ø10 shaft; an Ø10 bore accepts an Ø8 shaft at the boundary.
- A port may override the general maximum clearance. Both stock `EQUAL-CROSS-D-D` bores use `maximumClearanceMm = 0.25`, so they require the matching shaft diameter; an Ø10 cross clamp rejects an Ø8 shaft.
- Older embedded equal-cross snapshots may omit this field. The current application applies the same 0.25 mm fallback from the model/family; generated projects should serialize the field explicitly.

## Axes and snapping

- AxisFrame is Y-up: world X is left/right width, world Y is vertical height, and world Z is front/back depth. Do not use a Z-up convention.
- Bore and shaft axes must be within 5°, with parallel and anti-parallel both valid.
- Connector-to-shaft and shaft-to-panel-hole snap distance defaults to 35 mm.
- Smart connection preserves both parts' current rotations and may translate only the second selected part.
- If the current pose has no compatible port, fail atomically: do not move parts or mutate the connection graph.
- “Horizontal” is insufficient in 3D. Record the world axis as X, Y, or Z.
- A port's explicit local `direction` overrides its nominal `axis`. Rotate that local direction by the component's current XYZ Euler pose before comparing it with a shaft.
- Before Euler rotation, multiply both local port position and direction component-wise by the instance's signed `(scaleX, scaleY, scaleZ)`. Keep the signs: a mirror moves an asymmetric port center and may reflect a dynamic direction. Use absolute scale only for solid extents, never for solving ports.

## Threaded stem/bore semantics

- `CASTER-BRAKE-2IN-M8` exposes `THREAD-M8`, a typed `shaft-end` port on local Y. It is a review-only component.
- A threaded mate requires exactly one typed `shaft-end` port and one typed `shaft-bore` port. The current M8/Ø8 pair uses the ports' strict 0.25 mm fit tolerance rather than the general 2 mm clearance.
- Threaded axes may differ by at most 7.5°. Parallel and anti-parallel both qualify.
- The first selected component stays fixed; the second translates until the two port centers coincide. Neither component is auto-rotated, and a failed solve mutates nothing.
- Persist both a fixed `assemblyConnections` record (`connectorId` = bore part, `portId` = bore port, `shaftId` = stem part, `positionOnShaft = 0.5`) and a valid `thread-bore` precise relation naming both features.
- Removing or manually moving either part invalidates/removes the threaded relation as implemented by the editor; re-solve before treating the wheel/base as connected.

## Equal-bore swivel semantics

- `EQUAL-SWIVEL-D-D` has two dynamic `shaft-bore` ports: `P1-Z` uses `leftDeg`; `P2-Z` uses `rightDeg`.
- Each internal angle is clamped by the application to the inclusive range −180°…180°. Keep both values explicit in generated plans rather than relying on the 0° default.
- Internal swivel angles are component parameters, not instance rotations. Apply the internal bore rotation first, then the connector instance's XYZ Euler rotation.
- The smart solver uses the resulting per-port direction and preserves the connector's current instance rotation. It does not search for a different swivel angle.
- Editing the swivel diameter or either angle removes that connector's old shaft relations and invalidates affected precise relations. Re-solve before treating the structure as connected.
- The center pivot shown by the current model is image-derived. “ready” means selectable and parameterized in AxisFrame; it does not certify pivot locking, fatigue life, or load transfer.

## Behavior

- `fixed`: ordinary clamp or fixed joint.
- `slide`: linear bushing or shaft through a panel hole; it is not automatically a bearing support.
- `stop`: shaft collar/limiter; preserve the host shaft and current axis.

## Precision editing lifecycle

- The 360° rotation dial advances in 5° increments and snaps to 45° multiples only within a 3° threshold. This is an editing aid, not evidence of a mechanical relation.
- Free movement or rotation invalidates affected relations when the geometry is no longer valid; re-run smart/precise assembly instead of preserving a stale record.
- Moving a connected shaft along its own axis preserves all retained shaft relations only within the tightest available end travel. Update every affected `positionOnShaft`; do not move one relation independently.
- A parameter change that modifies a bore, pitch, component envelope, or dynamic port direction requires relation invalidation and a new solve.
- Mirroring or changing any signed instance scale changes fitted port positions/directions and requires a new solve; do not retain a pre-mirror relation.

## Panels and support

- A panel hole relation does not by itself carry panel load.
- For a fixed drilled shelf, each through-shaft hole uses a sandwich: one connected `stop` limiter directly below the panel carries the local vertical reaction, and one connected `stop` limiter directly above prevents lift-off/rattle. Each limiter face must be 0-3 mm from its panel face without volumetric penetration.
- The lower and upper limiters must connect to the same shaft that crosses that hole. Nearby unconnected collars and visual overlap do not qualify.
- A hole-only, lower-only, or upper-only arrangement is not a fully fixed shelf. A deliberately removable panel may omit the upper limiter only when called out as an explicit exception and must not be reported as fixed.
- A horizontal shaft can support a panel when the surface gap is within 25 mm and projected footprints overlap.
- A connector surface can support a panel when the normal gap/penetration is within 3 mm and the two tangential footprints have positive overlap.
- A panel needs at least two independent support sources.
- Four-point support is the preferred household-furniture pattern.

## Solid clearance

- A valid port/shaft relation does not prove that the connector body clears a panel or adjacent connector.
- Test final, instance-rotated envelopes. Rotating a T or cross clamp can place its longest body dimension vertically even when the unrotated height looks small.
- Panel/support contact is allowed; volumetric panel penetration is not. Place the panel above the highest support/connector envelope.
- A shaft may cross a panel only through an explicit `panelCutout` whose center, normal, and diameter match the shaft.
- A connector may intersect a shaft only when an assembly relation records that exact connector/shaft pair.
- Distinct connector bodies and unrelated shafts must not occupy the same solid volume.
- A stem component and bore component may meet only when the exact pair has both a valid `thread-bore` precise relation and its matching assembly connection. This exception does not legalize overlap with any third component.
- Run `node skills/axisframe-diy-designer/scripts/validate_project_clearances.mjs` on every generated application project. It uses oriented bounding boxes with a 0.25 mm per-part contact inset so tangent contact is not treated as penetration.

## Ground path and stability

- Fixed, slide, stop, rod-support, connector-contact, and explicit mount relations form the structural graph.
- Every load-bearing part needs a path to a grounded or explicitly fixed node.
- Ground contact tolerance in the app is 20 mm.
- Keep the loaded center-of-mass projection inside the support footprint. A positive margin is necessary but is not a certified anti-tip rating.

## Default numerical limits

| Rule | Value |
| --- | ---: |
| Bore larger than shaft | ≤ 2 mm |
| Equal-cross bore clearance override | ≤ 0.25 mm |
| Shaft larger than bore | ≤ 0.25 mm |
| Axis mismatch | ≤ 5° |
| Threaded stem/bore axis mismatch | ≤ 7.5° |
| Current M8 stem/Ø8 bore fit | ≤ 0.25 mm absolute diameter difference |
| Connector/shaft snap | ≤ 35 mm |
| Shaft/panel-hole snap | ≤ 35 mm |
| Multi-hole collinearity error | ≤ 1 mm |
| Connector/panel surface gap | ≤ 3 mm |
| Horizontal rod panel-support tolerance | ≤ 25 mm |
| Stop-to-panel placement distance | ≤ 45 mm |
| Through-panel limiter face gap | 0-3 mm on each face |
| Ground contact tolerance | ≤ 20 mm |
| Minimum panel support sources | 2 |
| Rotation dial increment | 5° |
| Rotation snap | 45° multiples within 3° |
| Clearance collision contact inset | 0.25 mm per part |

## Safety boundary

The current project estimates self-weight and topology. It does not provide connector rated loads, shaft deflection limits, fastener pull-out strength, fatigue, impact, seismic, child-climb, or finite-element certification. Treat load-bearing conclusions as hypotheses requiring real component ratings and physical verification.

## Repository sources

- General fitting and translation-only smart connection: `docs/product/AxisFrame_装配规则_v1.0.md` and `src/domain/assembly/assembly.ts`.
- Swivel direction override: `src/domain/components/equalBoreSwivelClamp.ts` and `src/domain/assembly/assembly.ts`.
- Swivel relation invalidation: `src/app/App.tsx` (`applySelectedEqualBoreSwivelClamp`).
- Rotation increment/snap: `src/domain/geometry/rotationSnap.ts`.
- Retained-connection axial travel: `src/domain/assembly/preciseRelations.ts` (`solveShaftAxisMove`).
- Signed mirror/scale and per-port clearance: `src/domain/assembly/assembly.ts` (`scaleAxes`, `findBestSmartSnap`) and `src/domain/components/equalBoreCrossClamp.ts`.
- M8 caster geometry and port: `src/domain/components/brakeCaster.ts`; threaded solver/persistence: `findBestThreadedPortMate` and `createThreadBoreRelation`.
