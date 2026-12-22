// Directional clearance of the same polygonal solids drawn in the viewport.
// Along a common projected ray we need the lowest moving depth minus the
// highest fixed depth. On each triangle overlap this difference is affine,
// so its extrema occur at vertices of the clipped polygon.
use super::*;
use glam::{DVec2 as P, DVec3 as D};
use std::{cell::RefCell, collections::VecDeque};

struct Triangle {
    xy: [P; 3],
    origin: f64,
    slope: P,
    lo: D,
    hi: D,
}
impl Triangle {
    fn new(mut v: [D; 3]) -> Option<Self> {
        let mut n = (v[1] - v[0]).cross(v[2] - v[0]);
        if n.z.abs() <= 1e-9 + n.length() * 1e-7 {
            return None;
        }
        if n.z < 0. {
            v.swap(1, 2);
            n = -n;
        }
        Some(Self {
            xy: v.map(D::truncate),
            origin: v[0].z,
            slope: -n.truncate() / n.z,
            lo: v[0].min(v[1]).min(v[2]),
            hi: v[0].max(v[1]).max(v[2]),
        })
    }
    fn depth(&self, x: P) -> f64 {
        self.origin + self.slope.dot(x - self.xy[0])
    }
    fn test(&self, b: &Self, best: &mut f64) {
        if b.lo.z - self.hi.z >= *best || !overlaps(self.lo, self.hi, b) {
            return;
        }
        // Sutherland-Hodgman. Two triangles intersect in at most six vertices.
        let mut poly = [P::ZERO; 8];
        poly[..3].copy_from_slice(&self.xy);
        let mut len = 3;
        for edge in 0..3 {
            let start = b.xy[edge];
            let dir = b.xy[(edge + 1) % 3] - start;
            let side = |x: P| dir.perp_dot(x - start);
            let input = poly;
            let mut prev = input[len - 1];
            let old_len = len;
            len = 0;
            for &cur in &input[..old_len] {
                let (s, t) = (side(prev), side(cur));
                if (s < 0. && t > 0.) || (s > 0. && t < 0.) {
                    poly[len] = prev.lerp(cur, s / (s - t));
                    len += 1;
                }
                if t >= 0. {
                    poly[len] = cur;
                    len += 1;
                }
                prev = cur;
            }
            if len < 3 {
                return;
            }
        }
        let area: f64 = (2..len)
            .map(|i| (poly[i - 1] - poly[0]).perp_dot(poly[i] - poly[0]))
            .sum();
        if area <= 1e-9 {
            return;
        }
        for &x in &poly[..len] {
            *best = best.min(b.depth(x) - self.depth(x));
        }
    }
}
fn overlaps(lo: D, hi: D, b: &Triangle) -> bool {
    hi.x > b.lo.x && hi.y > b.lo.y && lo.x < b.hi.x && lo.y < b.hi.y
}
// Index only the fixed part. Depth bounds also reject triangles behind a
// contact already found, without assuming consistent winding on imported meshes.
struct Node {
    lo: D,
    hi: D,
    children: Option<Box<[Node; 2]>>,
}
impl Node {
    fn build(tris: &mut [Triangle]) -> Self {
        let mut lo = D::splat(f64::INFINITY);
        let mut hi = -lo;
        for t in tris.iter() {
            lo = lo.min(t.lo);
            hi = hi.max(t.hi);
        }
        let children = if tris.len() > 8 {
            let axis = usize::from(hi.y - lo.y > hi.x - lo.x);
            let center = |t: &Triangle| t.lo[axis] + t.hi[axis];
            let mid = tris.len() / 2;
            tris.select_nth_unstable_by(mid, |a, b| center(a).total_cmp(&center(b)));
            let (l, r) = tris.split_at_mut(mid);
            Some(Box::new([Self::build(l), Self::build(r)]))
        } else {
            None
        };
        Self { lo, hi, children }
    }
    fn query(&self, tris: &[Triangle], b: &Triangle, best: &mut f64) {
        if b.lo.z - self.hi.z >= *best || !overlaps(self.lo, self.hi, b) {
            return;
        }
        if let Some(children) = &self.children {
            let (l, r) = tris.split_at(tris.len() / 2);
            children[0].query(l, b, best);
            children[1].query(r, b, best);
        } else {
            for t in tris {
                t.test(b, best);
            }
        }
    }
}
fn projected(p: &Part, base: &Part, face: usize) -> Vec<Triangle> {
    let mut local = p.clone();
    local.pos = V::ZERO;
    local.rot = V::ZERO;
    let inv = base.q().as_dquat().normalize().conjugate();
    let rot = inv * p.q().as_dquat().normalize();
    let offset = inv * (p.pos.as_dvec3() - base.pos.as_dvec3());
    let axis = face / 2;
    let [u, v] = plane_axes(axis);
    let sign = if face.is_multiple_of(2) { -1. } else { 1. };
    let project = |x: V| {
        let d = offset + rot * x.as_dvec3();
        D::new(d[u], d[v], sign * d[axis])
    };
    crate::scene::part_vertices(local)
        .chunks_exact(3)
        .filter_map(|t| Triangle::new(std::array::from_fn(|i| project(t[i].pos.into()))))
        .collect()
}

struct Entry {
    a: Part,
    b: Part,
    face: usize,
    gap: Option<f32>,
}
thread_local! {
    // The inspector, tree and support analysis may query the same pair every frame.
    static CACHE:RefCell<VecDeque<Entry>>=const {RefCell::new(VecDeque::new())};
}
pub(super) fn clearance(a: &Part, b: &Part, face: usize) -> Option<f32> {
    CACHE.with_borrow_mut(|cache| {
        if let Some(hit) = cache
            .iter()
            .find(|e| e.face == face && &e.a == a && &e.b == b)
        {
            return hit.gap;
        }
        let mut fixed = projected(a, a, face);
        let index = Node::build(&mut fixed);
        let mut best = f64::INFINITY;
        for t in projected(b, a, face) {
            index.query(&fixed, &t, &mut best);
        }
        let gap = best.is_finite().then_some(best as f32);
        if cache.len() >= 128 {
            cache.pop_front();
        }
        cache.push_back(Entry {
            a: a.clone(),
            b: b.clone(),
            face,
            gap,
        });
        gap
    })
}

impl super::Assembly {
    /// Auto-contact for a single loose connector or panel. Keep solved bores,
    /// the user's drag axis and explicit clearance records intact.
    pub fn snap_contact(&mut self, id: u32, axis: Option<glam::Vec3>) -> bool {
        use super::Surface;
        let Some(p) = self.get(id) else { return false };
        if p.locked || p.group.is_some() || p.def().rod() || p.def().stem() {
            return false;
        }
        let (lo, hi) = p.aabb();
        let mut best = None;
        for fixed in &self.parts {
            if fixed.id == id
                || fixed.hidden
                || fixed.def().rod()
                || (p.def().panel() && fixed.def().panel())
                || self
                    .surfaces
                    .iter()
                    .any(|s| s.has(id) && s.has(fixed.id) && (s.pending || s.gap > 0. || s.nearest))
            {
                continue;
            }
            let (fl, fh) = fixed.aabb();
            if (fl - hi).max_element() > 3.001 || (lo - fh).max_element() > 3.001 {
                continue;
            }
            let mut next = self.clone();
            let request = Surface {
                fixed: fixed.id,
                moving: id,
                face: 0,
                mate: 1,
                gap: 0.,
                pending: false,
                nearest: false,
            };
            if next.apply_with_options(&request, true, true, true).is_err() {
                continue;
            }
            let Some(solved) = next.surfaces.last() else {
                continue;
            };
            let Some((_, gap)) = solved.measure(self) else {
                continue;
            };
            let delta = next.get(id).unwrap().pos - p.pos;
            let distance = delta.length();
            if gap > 3.001
                || (gap < -3.001 && !(fixed.def().panel() || p.def().panel()))
                || axis.is_some_and(|v| delta.cross(v).length() > 0.02)
                || self
                    .links
                    .iter()
                    .any(|l| l.has(id) && !next.links.contains(l))
                || self
                    .axial
                    .iter()
                    .any(|r| r.link.has(id) && r.current(self) && !r.current(&next))
            {
                continue;
            }
            if best.as_ref().is_none_or(|(value, _)| distance < *value) {
                best = Some((distance, next));
            }
        }
        if let Some((_, result)) = best {
            *self = result;
            true
        } else {
            false
        }
    }
}
#[cfg(test)]
#[test]
fn automatic_face_snap_respects_clearance_axis_and_visibility() {
    use super::*;
    let mut a = Assembly::default();
    let panel = a.add("PANEL-001", V::ZERO);
    let ring = a.add("LIMITER-D10-B10-OD30", V::Y * 35.);
    a.set_surface(panel, ring, 2., None).unwrap();
    let base = a.clone();
    assert!(!a.snap_contact(ring, None));
    assert_eq!(a, base);
    a.surfaces.clear();
    assert!(!a.snap_contact(ring, Some(V::X)));
    a.get_mut(panel).unwrap().hidden = true;
    assert!(!a.snap_contact(ring, None));
    a.get_mut(panel).unwrap().hidden = false;
    let prev = a.get(ring).unwrap().pos;
    assert!(a.snap_contact(ring, Some(V::Y)));
    assert!((prev.distance(a.get(ring).unwrap().pos) - 2.).abs() < 0.01);
    assert!(a.surfaces[0].current(&a));
    a.get_mut(ring).unwrap().pos += V::Y * 3.2;
    assert!(!a.snap_contact(ring, None));
    a.get_mut(ring).unwrap().pos -= V::Y * 5.;
    assert!(a.snap_contact(panel, None));
    assert!(a.surfaces[0].current(&a));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cylinder_silhouettes_and_offset_contact() {
        let mut a = Assembly::default();
        let x = a.add("ROUND-BASE-10-D49", V::ZERO);
        let y = a.add("ROUND-BASE-10-D49", V::new(40., 80., 40.));
        assert!(a.set_surface(x, y, 0., Some((3, 2))).is_err());
        a.get_mut(y).unwrap().pos = V::new(80., 0., 24.);
        a.set_surface(x, y, 2.5, Some((1, 0))).unwrap();
        if let Some(dir) = std::env::var_os("AXISFRAME_SAMPLE_OUTPUT") {
            use crate::model::{Project, encode, read};
            let path = std::path::PathBuf::from(dir).join("错位圆座-曲面间距.axisframe");
            let sample = Project::free(a.clone());
            std::fs::write(&path, encode(&sample)).unwrap();
            assert_eq!(read(&path).unwrap(), sample);
        }
        let result = a.get(y).unwrap().pos.x;
        let expected = (49_f32.powi(2) - 24_f32.powi(2)).sqrt() + 2.5;
        println!("Offset round bases: x={result} mm, ideal cylinders x={expected} mm");
        assert!((result - expected).abs() < 0.5 && result < 49.);
        assert!(a.surfaces[0].current(&a));
        a.get_mut(y).unwrap().pos.z += 5.;
        assert!(!a.surfaces[0].current(&a));
    }
    #[test]
    fn hole_is_empty_until_a_rim_overlaps() {
        let mut a = Assembly::default();
        let board = a.add("PANEL-001", V::ZERO);
        let b = a.add("LIMITER-D10-B10-OD30", V::Y * 100.);
        let h = Bore {
            depth: 0.,
            id: 0,
            axis: 1,
            at: V::ZERO,
            diameter: 70.,
        };
        a.get_mut(board).unwrap().bores.push(h);
        let before = a.clone();
        assert!(a.set_surface(board, b, 0., None).is_err());
        assert_eq!(a, before);
        a.get_mut(b).unwrap().pos.x = 31.;
        a.set_surface(board, b, 0., Some((3, 2))).unwrap();
        assert!((a.get(b).unwrap().aabb().0.y - 6.).abs() < 0.001);
        a.get_mut(board).unwrap().bores[0].diameter = 120.;
        assert!(!a.surfaces[0].current(&a));
    }
    #[test]
    fn tilted_board_edge_and_pegboard() {
        let mut a = Assembly::default();
        let x = a.add("PEGBOARD-600-450-P25", V::ZERO);
        let y = a.add("PANEL-001", V::Y * 140.);
        let p = a.get_mut(y).unwrap();
        p.rot.z = 25.;
        p.size.x = 200.;
        p.mirror = true;
        p.scale = 0.75;
        let fixed_top = a.get(x).unwrap().aabb().1.y;
        a.set_surface(x, y, 4.25, Some((3, 2))).unwrap();
        assert!((a.get(y).unwrap().aabb().0.y - fixed_top - 4.25).abs() < 0.002);
        assert!(a.surfaces[0].current(&a));
    }
}
