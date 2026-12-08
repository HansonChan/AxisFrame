# AxisFrame Component Catalog

Use only listed stock rows. Do not interpolate variants. `ready` means modeled and parameterized in the current library; it does not mean structurally certified.

## Shafts and panels

| Family | Models / options | Status | Notes |
| --- | --- | --- | --- |
| Precision shaft | `SHAFT-{D}-{L}`; D = 6, 8, 10, 12, 15, 16, 20 mm; recorded stock L = 500 or 1000 mm | ready | Custom cut length is allowed; confirm stock above 1000 mm |
| Shelf panel | `PANEL-001` | ready | Custom width/length/thickness; oak, walnut, or clear acrylic appearance |
| Pegboard | `PEGBOARD-600-450-P25` | ready | 600 × 450 × 12 mm; Ø6 holes, 25 mm pitch, four M5 mount positions |

## Structural connectors

| Family | Valid stock variants | Ports | Status |
| --- | --- | --- | --- |
| Equal-bore cross clamp | `EQUAL-CROSS-D-D`; D = 5, 6, 8, 10, 12, 14, 15, 16, 17, 18, 20 | two perpendicular bores, `P1-Y`, `P2-Z` | ready |
| Equal-bore T clamp | `EQUAL-T-D-D`; D = 8, 10, 12, 15 | two perpendicular bores, `P1-Z`, `P2-Y` | ready |
| Equal-bore swivel clamp | `EQUAL-SWIVEL-D-D`; D = 8, 10, 12, 15 | two equal bores on independently twisting halves; bore centers stay fixed on local X while `P1-Z` / `P2-Z` directions rotate in local YZ | ready |
| Parallel clamp | `PARA-D-D-C{pitch}`; D 6: pitch 10/15/20/25; D 8/10/12: pitch 15/20/25/30 | two parallel Z bores, `P1`, `P2` | ready |
| Round fixed base | `ROUND-BASE-8-D39`, `ROUND-BASE-10-D49`, `ROUND-BASE-12-D52` | vertical `SHAFT` plus mount holes | ready |
| Vertical fixed base | `SK8`, `SK10`, `SK12`, `SK13`, `SK16` | horizontal Z `SHAFT` plus two M5 mounts | ready |
| Shaft limiter | `LIMITER-D{D}-B{B}-OD{OD}` | Y-axis `SHAFT`, stop behavior | ready |

Stock equal-bore cross clamps are same-diameter clamps, not generic loose bores. Both ports declare `maximumClearanceMm: 0.25`; select the cross model whose D matches the shaft D.

Equal-bore swivel clamp stock rows:

| D | Overall length mm | One-half length mm | Section mm | Bore pitch mm | Lock |
| ---: | ---: | ---: | --- | ---: | --- |
| 8 | 55 | 32 | 20 × 20 | 26 | M5 |
| 10 | 58 | 34 | 20 × 20 | 28 | M5 |
| 12 | 62 | 36 | 20 × 20 | 30 | M5 |
| 15 | 68 | 39 | 20 × 20 | 33 | M5 |

The supplied drawing establishes these stock rows. The center male-boss/female-recess detail is modeled for visual and assembly semantics, but its exact diameter, engagement depth, clearance, and pin specification remain image-derived and must be checked before fabrication.

For a swivel instance, store `leftDeg` and `rightDeg` independently in the inclusive range −180°…180°. Before the instance Euler rotation is applied, the corresponding local bore direction is:

```text
P1-Z = (0, -sin(leftDeg),  cos(leftDeg))
P2-Z = (0, -sin(rightDeg), cos(rightDeg))
```

The two shafts are parallel only when the final undirected port axes are parallel. A 90° relative port direction makes a perpendicular joint; intermediate differences make an oblique joint. The stock row defines geometry, not a certified pivot lock or load rating.

Equal-bore cross clamp envelope `(length × width × height)` and bore-center pitch:

| D | Envelope mm | Pitch mm |
| ---: | --- | ---: |
| 5 | 34 × 12 × 12 | 10 |
| 6 | 34 × 12 × 12 | 10 |
| 8 | 41 × 15 × 15 | 13 |
| 10 | 45 × 20 × 20 | 15 |
| 12 | 49 × 20 × 20 | 17 |
| 14 | 53 × 20 × 20 | 19 |
| 15 | 57 × 25 × 25 | 21 |
| 16 | 57 × 25 × 25 | 21 |
| 17 | 61 × 25 × 25 | 23 |
| 18 | 61 × 25 × 25 | 23 |
| 20 | 69 × 25 × 25 | 25 |

Shaft limiter stock rows:

- D3: B8 → OD16
- D4: B8 → OD18
- D5: B8 → OD20; B10 → OD22
- D6: B8/B10 → OD20
- D8: B8/B10/B12/B15 → OD25
- D10: B8/B10/B12 → OD30; B15 → OD35
- D12: B8/B10/B12 → OD30; B15 → OD35

## Review-only components

| Model | Purpose | Risk |
| --- | --- | --- |
| `SINGLE-BORE-CLAMP-10` | panel/wall side mount | Dimensions inferred from an image; remeasure before purchase |
| `SHF10` | flanged shaft support | Imported/manual reference; confirm supplier geometry and fasteners |
| `CASTER-BRAKE-2IN-M8` | mobile base / brake caster | Recorded wheel Ø50 × 17 mm, installed height 66 mm, M8 × 20 mm stem; overall modeled envelope 68 × 29 × 86 mm. Fork, swivel housing, brake pedal envelope, load rating, and brake performance remain image/supplier checks |

Do not make a build depend on a review-only component without stating the exact unresolved dimension or supplier check.

## Selection heuristics

- Cross/T clamps create perpendicular frame nodes.
- Parallel clamps couple two parallel rails at an exact stock pitch; they are not a general wide spacer.
- Swivel clamps couple two equal-diameter shafts at independently selected coplanar directions through an articulated center joint. Prefer fixed cross/T/parallel clamps for matching fixed geometry; verify the swivel's locked-use angle and center-joint hardware before fabrication.
- Round bases mount a shaft normal to a flat substrate.
- SK bases support a shaft parallel to their mounting surface; “vertical fixed base” names the body form, not a vertical shaft path.
- Limiters control axial position but do not replace a structural two-axis node.
- The M8 brake caster connects through `THREAD-M8` (`shaft-end`, local Y, 0.25 mm tolerance) to a compatible typed Ø8 shaft-bore. Use the dedicated threaded mate and preserve its `thread-bore` relation; do not treat it as an ordinary rod or a certified wheel assembly.
- Prefer one shaft diameter within a load-bearing frame. Mixed diameters require a specifically compatible interface and must be validated relation by relation.

## Repository sources

- Stock rows, angle normalization, angle-dependent bounds, and dynamic port directions: `src/domain/components/equalBoreSwivelClamp.ts`.
- Current library status and serialized parameter fields: `src/app/App.tsx` (`initialLibraryParts` and `parameterizedEqualBoreSwivelClampPart`).
- Dynamic direction-aware smart connection: `src/domain/assembly/assembly.ts` (`portLocalDirection` and `findBestSmartSnap`).
- Strict cross-clamp port metadata: `src/domain/components/equalBoreCrossClamp.ts` and the legacy fallback in `src/app/App.tsx` (`fittedComponentPorts`).
- Brake-caster dimensions and `THREAD-M8`: `src/domain/components/brakeCaster.ts`; catalog status and supplier boundary: `src/app/App.tsx` (`lib-brake-caster-m8`).
- The supplier images retained by the project are `public/assets/references/equal-bore-swivel-clamp/specifications.png` and `observed-angles.png`; the center-pivot detail is explicitly recorded as display-inferred.
