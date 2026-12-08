# Sample Patterns

Samples are topology and product-intent references. Recalculate all dimensions, fits, axes, support counts, and connections before reuse.

The summaries below are usable on their own. The source exports and design notes are local historical references and are not included in a public checkout.

## Historical project samples

Source: `sample/projects/AxisFrame_projects_20260724.json` and `sample/projects/manifest.json`, exported 2026-07-24.

| Sample | Saved envelope mm | Parts | Useful pattern | Caution |
| --- | --- | ---: | --- | --- |
| 单层置物架 | 901 × 351 × 810 | 67 | Four-post storage frame, multiple panels, bases and limiters | Only 1 assembly connection is recorded; includes Ø8 bores with Ø10 shafts, which fails the current oversize rule |
| 双层置物架 | 901 × 351 × 810 | 67 | Multi-level shelf spacing and repeated corner structure | Only 5 assembly connections are recorded; re-author the load graph |
| 洞洞板支架 | 900 × 350 × 900 | 32 | Front panel, freestanding frame, SK supports and parallel coupling | Only 2 assembly connections are recorded; contains review/custom wall clamps |
| 手办架 | 900 × 350 × 900 | 9 | Minimal four-post display shelf | Its Ø6 cross clamps and Ø10 shafts are incompatible; use a single verified diameter family |

The validator should reject the incompatible pairings above. This is intentional: a finished-looking sample is not automatically a mechanically valid template.

## Proven design archetypes

Source: `docs/designs/2026-07-18_三类实用支架设计记录.md` and `docs/designs/2026-07-19_重力校验家具方案.md`.

### Low platform / bicycle stand

- Low center of mass, long floor rails, front/rear guides, and rear limit uprights.
- Expand the footprint beyond the carried object's center of mass.
- Verify the actual folded vehicle envelope, tire width, projections, and strap/anti-slip needs.
- For a mobile variant, connect each review-only M8 caster through a dedicated compatible bore and threaded relation; verify wheel sweep, brake access, supplier load rating, and braking force instead of treating visual ground contact as certification.

### Shelf or appliance rack

- Four posts, front/rear panel-support rails, four-point SK support per load-bearing panel, and a full-depth base.
- Directly couple the front and rear post planes with left/right depth rails at every load-bearing level, or use an explicit diagonal/back-plane brace; the shelf panel is secondary shear support, not the sole post-plane connection.
- When a fixed shelf panel is drilled for shafts to pass through, treat each hole as a complete module: aligned compatible hole, stock limiter directly below for bearing, and stock limiter directly above for lift-off restraint. Both limiters connect to the same shaft with `stop` behavior; the hole wall does not carry the shelf load.
- Use repeated bays for two or more levels.
- Include payload mass and its front-to-back shift; self-weight alone is insufficient.

### Freestanding pegboard

- Front rectangular frame plus front-to-back feet or a rear support plane.
- Attach the board at four explicit mount points.
- A shallow flat frame without feet or wall fixing is a tip hazard.

### Clothes rack

- Two top hanging rails, mid-height anti-sway cross member, low shelf, and full-depth base.
- Check asymmetric clothing load and user pull separately.

### Monitor riser / display shelf

- Low four-post structure, two support rails under each panel, and cable clearance.
- Verify concentrated stand-foot loads and do not clamp a monitor arm to an unverified cantilevered edge.

## Matching order

Match by:

1. mounting mode: floor, desktop, wall;
2. load path: platform, shelf, hanging, panel-mounted;
3. height-to-footprint ratio;
4. required adjustability;
5. visual similarity.

When no sample matches, combine load-path modules and explain the new topology rather than naming a misleading sample.
