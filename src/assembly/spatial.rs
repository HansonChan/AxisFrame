// World-space narrow phase. Bounds only cull candidates. Distance witnesses
// include vertex/triangle, edge/edge and edge/face intersections.
use super::*;
use glam::DVec3 as D;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
type Tri = [D; 3];
#[derive(Clone, Copy, Debug)]
pub struct Distance {
    pub a: V,
    pub b: V,
    pub mm: f32,
    pub clash: bool,
}
#[derive(Clone, Copy)]
struct Box3(D, D);
impl Box3 {
    fn bounds(t: &[Tri]) -> Self {
        let mut lo = D::splat(f64::MAX);
        let mut hi = -lo;
        for &p in t.iter().flatten() {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        Self(lo, hi)
    }
    fn dist(self, b: Self) -> f64 {
        (self.0 - b.1)
            .max(b.0 - self.1)
            .max(D::ZERO)
            .length_squared()
    }
    fn moved(self, v: D) -> Self {
        Self(self.0 + v.min(D::ZERO), self.1 + v.max(D::ZERO))
    }
}
struct Tree {
    bb: Box3,
    children: Option<Box<[Tree; 2]>>,
    range: std::ops::Range<usize>,
}
impl Tree {
    fn new(t: &mut [Tri], start: usize) -> Self {
        let bb = Box3::bounds(t);
        let range = start..start + t.len();
        let children = if t.len() > 5 {
            let k = (bb.1 - bb.0).max_position();
            let mid = t.len() / 2;
            let key = |t: &Tri| t[0][k] + t[1][k] + t[2][k];
            t.select_nth_unstable_by(mid, |a, b| key(a).total_cmp(&key(b)));
            let (x, y) = t.split_at_mut(mid);
            Some(Box::new([Self::new(x, start), Self::new(y, start + mid)]))
        } else {
            None
        };
        Self {
            bb,
            children,
            range,
        }
    }
}
struct Solid {
    t: Vec<Tri>,
    root: Tree,
}
thread_local! {
 static MESHES:RefCell<VecDeque<(Part,Rc<Solid>)>>=const{RefCell::new(VecDeque::new())};
 static RESULTS:RefCell<VecDeque<(Part,Part,Distance)>>=const{RefCell::new(VecDeque::new())};
}
fn solid(p: &Part) -> Rc<Solid> {
    MESHES.with_borrow_mut(|cache| {
        if let Some((_, s)) = cache.iter().find(|(old, _)| old == p) {
            return s.clone();
        }
        let mut t: Vec<Tri> = crate::scene::part_vertices(p.clone())
            .chunks_exact(3)
            .map(|tri| std::array::from_fn(|i| V::from(tri[i].pos).as_dvec3()))
            .filter(|t: &Tri| (t[1] - t[0]).cross(t[2] - t[0]).length_squared() > 1e-19)
            .collect();
        let root = Tree::new(&mut t, 0);
        let s = Rc::new(Solid { root, t });
        while !cache.is_empty()
            && (cache.len() >= 40
                || cache.iter().map(|(_, x)| x.t.len()).sum::<usize>() + s.t.len() > 400000)
        {
            cache.pop_front();
        }
        cache.push_back((p.clone(), s.clone()));
        s
    })
}
fn edges(t: Tri) -> [(D, D); 3] {
    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
}
fn project(p: D, [a, b, c]: Tri) -> Option<D> {
    let n = (b - a).cross(c - a);
    let q = p - n * (n.dot(p - a) / n.length_squared());
    edges([a, b, c])
        .iter()
        .all(|&(s, e)| (e - s).cross(q - s).dot(n) >= -1e-13)
        .then_some(q)
}
fn hit(p: D, d: D, [a, b, c]: Tri) -> Option<f64> {
    let e = b - a;
    let f = c - a;
    let h = d.cross(f);
    let det = e.dot(h);
    if det.abs() < 1e-13 {
        return None;
    }
    let s = p - a;
    let u = s.dot(h) / det;
    let q = s.cross(e);
    let v = d.dot(q) / det;
    (u >= -1e-10 && v >= -1e-10 && u + v <= 1. + 1e-10).then(|| f.dot(q) / det)
}
pub fn ray(p: &Part, start: V, dir: V) -> Option<f32> {
    solid(p)
        .t
        .iter()
        .filter_map(|&tri| hit(start.as_dvec3(), dir.as_dvec3(), tri))
        .filter(|t| *t >= 0.)
        .min_by(f64::total_cmp)
        .map(|x| x as f32)
}
fn inside(s: &Solid, p: D) -> bool {
    if !p.cmpge(s.root.bb.0).all() || !p.cmple(s.root.bb.1).all() {
        return false;
    }
    let d = D::new(0.376297, 0.815761, 0.47711);
    let mut hits: Vec<_> =
        s.t.iter()
            .filter_map(|t| hit(p, d, *t))
            .filter(|&v| v > 1e-7)
            .collect();
    hits.sort_by(f64::total_cmp);
    hits.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    hits.len() % 2 == 1
}
struct Search<'a> {
    x: &'a Solid,
    y: &'a Solid,
    best: f64,
    a: D,
    b: D,
    cross: bool,
    sweep: Option<D>,
}
impl Search<'_> {
    fn offer(&mut self, a: D, b: D) {
        let d = (a - b).length_squared();
        if d < self.best {
            self.best = d;
            self.a = a;
            self.b = b;
        }
    }
    fn pair(&mut self, t: Tri, u: Tri) {
        if let Some(v) = self.sweep {
            self.cross = swept(t, u, v);
            return;
        }
        for (a, b) in edges(t) {
            if let Some(v) = hit(a, b - a, u).filter(|v| (0.0..=1.).contains(v)) {
                let p = a + (b - a) * v;
                self.offer(p, p);
                if strict(p, u, v) {
                    self.cross = true;
                    return;
                }
            }
            if let Some(q) = project(a, u) {
                self.offer(a, q);
            }
            for (c, d) in edges(u) {
                let e = b - a;
                let f = d - c;
                let w = a - c;
                let ee = e.length_squared();
                let ff = f.length_squared();
                let ef = e.dot(f);
                let ew = e.dot(w);
                let fw = f.dot(w);
                let den = ee * ff - ef * ef;
                let mut s = if den > 1e-15 * ee * ff {
                    ((ef * fw - ff * ew) / den).clamp(0., 1.)
                } else {
                    0.
                };
                let r = (fw + ef * s) / ff;
                let z = r.clamp(0., 1.);
                if r != z {
                    s = ((z * ef - ew) / ee).clamp(0., 1.);
                }
                self.offer(a + e * s, c + f * z);
            }
        }
        for (a, b) in edges(u) {
            if let Some(v) = hit(a, b - a, t).filter(|v| (0.0..=1.).contains(v)) {
                let p = a + (b - a) * v;
                self.offer(p, p);
                if strict(p, t, v) {
                    self.cross = true;
                    return;
                }
            }
            if let Some(q) = project(a, t) {
                self.offer(q, a);
            }
        }
    }
    fn visit(&mut self, x: &Tree, y: &Tree) {
        let bb = x.bb.moved(self.sweep.unwrap_or_default());
        if self.cross || bb.dist(y.bb) > self.best {
            return;
        }
        if let Some(c) = &x.children
            && (x.range.len() >= y.range.len() || y.children.is_none())
        {
            let i = usize::from(c[1].bb.dist(y.bb) < c[0].bb.dist(y.bb));
            self.visit(&c[i], y);
            self.visit(&c[1 - i], y);
        } else if let Some(c) = &y.children {
            let i = usize::from(c[1].bb.dist(bb) < c[0].bb.dist(bb));
            self.visit(x, &c[i]);
            self.visit(x, &c[1 - i]);
        } else {
            for &a in &self.x.t[x.range.clone()] {
                for &b in &self.y.t[y.range.clone()] {
                    if Box3::bounds(&[a])
                        .moved(self.sweep.unwrap_or_default())
                        .dist(Box3::bounds(&[b]))
                        <= self.best
                    {
                        self.pair(a, b);
                    }
                    if self.cross {
                        return;
                    }
                }
            }
        }
    }
}
fn strict(p: D, t: Tri, v: f64) -> bool {
    (1e-7..1. - 1e-7).contains(&v)
        && edges(t)
            .iter()
            .all(|&(a, b)| (b - a).cross(p - a).length() > 1e-6 * (b - a).length())
}
// Continuous SAT over the full translation, including narrow obstacles between endpoints.
fn swept(a: Tri, b: Tri, d: D) -> bool {
    let x = edges(a).map(|(p, q)| q - p);
    let y = edges(b).map(|(p, q)| q - p);
    let n = x[0].cross(x[1]);
    let m = y[0].cross(y[1]);
    let mut lo: f64 = 1e-7;
    let mut hi: f64 = 1. - 1e-7;
    for axis in [n, m]
        .into_iter()
        .chain(x.into_iter().flat_map(|e| y.map(|f| e.cross(f))))
        .chain(x.map(|e| n.cross(e)))
        .chain(y.map(|e| m.cross(e)))
    {
        if axis.length_squared() < 1e-18 {
            continue;
        }
        let axis = axis.normalize();
        let range = |t: Tri| {
            let v = D::from(t.map(|p| p.dot(axis)));
            (v.min_element(), v.max_element())
        };
        let (l, r) = range(a);
        let (s, t) = range(b);
        let v = d.dot(axis);
        if v.abs() < 1e-12 {
            if r < s - 1e-7 || l > t + 1e-7 {
                return false;
            }
        } else {
            let p = (s - r) / v;
            let q = (t - l) / v;
            lo = lo.max(p.min(q));
            hi = hi.min(p.max(q));
            if lo > hi {
                return false;
            }
        }
    }
    true
}
pub fn distance(p: &Part, q: &Part) -> Distance {
    RESULTS.with_borrow_mut(|cache| {
        if let Some((_, _, d)) = cache.iter().find(|(a, b, _)| a == p && b == q) {
            return *d;
        }
        let x = solid(p);
        let y = solid(q);
        let mut search = Search {
            x: &x,
            y: &y,
            best: f64::INFINITY,
            a: D::ZERO,
            b: D::ZERO,
            cross: false,
            sweep: None,
        };
        search.visit(&x.root, &y.root);
        // Positions and mesh vertices reach this stage as f32. Scaling two touching
        // pieces independently can put their end faces a few ULPs across each other.
        let overlap = x.root.bb.1.min(y.root.bb.1) - x.root.bb.0.max(y.root.bb.0);
        let roundoff = (p.pos.abs().max(q.pos.abs()) * (3. * f32::EPSILON))
            .as_dvec3()
            .max(D::splat(0.0001));
        let interior = overlap.cmpgt(roundoff).all();
        let mut clash = search.cross && interior;
        if !clash && interior {
            // A closed shell may lie completely inside another with no crossing.
            for (s, t) in [(&x, &y), (&y, &x)] {
                for tri in s.t.iter().step_by((s.t.len() / 12).max(1)).take(12) {
                    let mid = (tri[0] + tri[1] + tri[2]) / 3.;
                    let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize() * 0.0001;
                    if (inside(s, mid + n) && inside(t, mid + n))
                        || (inside(s, mid - n) && inside(t, mid - n))
                    {
                        clash = true;
                        break;
                    }
                }
                if clash {
                    break;
                }
            }
        }
        let r = Distance {
            a: search.a.as_vec3(),
            b: search.b.as_vec3(),
            mm: search.best.sqrt() as f32,
            clash,
        };
        if cache.len() >= 120 {
            cache.pop_front();
        }
        cache.push_back((p.clone(), q.clone(), r));
        r
    })
}
pub fn blocked(p: &Part, q: &Part, d: V) -> bool {
    let x = solid(p);
    let y = solid(q);
    let mut s = Search {
        x: &x,
        y: &y,
        best: 0.,
        a: D::ZERO,
        b: D::ZERO,
        cross: false,
        sweep: Some(d.as_dvec3()),
    };
    s.visit(&x.root, &y.root);
    s.cross
}
impl Assembly {
    pub fn blockers(&self, other: &Self, fixed: u32, moving: u32) -> Vec<u32> {
        let p = self.get(moving).unwrap();
        let q = other.get(moving).unwrap();
        let v = q.pos - p.pos;
        if v.length() < EPS {
            return vec![];
        }
        let (l, h) = p.aabb();
        self.parts
            .iter()
            .filter(|t| t.id != moving && t.id != fixed)
            .filter(|t| {
                let (x, y) = t.aabb();
                if ((h + v.max(V::ZERO)).min(y) - (l + v.min(V::ZERO)).max(x)).min_element()
                    <= 0.0001
                {
                    return false;
                }
                if self
                    .links
                    .iter()
                    .any(|link| link.has(moving) && link.has(t.id))
                    && other
                        .links
                        .iter()
                        .any(|link| link.has(moving) && link.has(t.id))
                {
                    return false;
                }
                // An axial slide cannot change the radial overlap with an existing parallel
                // shaft. Keep that pre-existing interference in the global report.
                if self.host_rod(moving).is_some()
                    && t.def().rod()
                    && t.axis(1).cross(v.normalize()).length() < 0.0001
                    && distance(p, t).clash
                {
                    return false;
                }
                if distance(q, t).clash {
                    return true;
                }
                blocked(p, t, v) && !distance(p, t).clash
            })
            .map(|t| t.id)
            .collect()
    }
    pub fn nearest_gap(&mut self, fixed: u32, moving: u32, gap: f32) -> Result<(), &'static str> {
        let fail = tr!(
            "无法按当前方向设置间距，请先旋转零件",
            "No solution at this orientation"
        );
        let p = self.get(fixed).ok_or(fail)?;
        let q = self.get(moving).ok_or(fail)?;
        if fixed == moving || q.locked || q.group.is_some() || !(0.0..=40000.).contains(&gap) {
            return Err(fail);
        }
        let mut next = self.clone();
        let mut last = V::ZERO;
        for _ in 0..16 {
            let r = distance(p, next.get(moving).unwrap());
            if !r.clash && (gap - r.mm).abs() < 0.001 {
                next.surfaces.retain(|s| !(s.has(fixed) && s.has(moving)));
                next.surfaces.push(Surface {
                    fixed,
                    moving,
                    face: 0,
                    mate: 1,
                    gap,
                    pending: false,
                    nearest: true,
                });
                if !next.valid() || !next.surfaces.last().unwrap().current(&next) {
                    return Err(fail);
                }
                *self = next;
                return Ok(());
            }
            let mut direction = (r.b - r.a).normalize_or_zero();
            if direction == V::ZERO {
                direction = last;
            }
            if direction == V::ZERO {
                direction = (q.pos - p.pos).normalize_or_zero();
            }
            if direction == V::ZERO {
                direction = V::Y;
            }
            if let Some(rod) = self.host_rod(moving) {
                let axis = rod.axis(1);
                direction = axis * axis.dot(direction).signum();
            }
            if r.clash {
                let (_, h) = p.aabb();
                let (l, _) = q.aabb();
                if self.host_rod(moving).is_some() {
                    return Err(fail);
                }
                next.get_mut(moving).unwrap().pos =
                    p.pos + direction * ((h - p.pos).length() + (l - q.pos).length() + gap + 1.);
            } else {
                next.get_mut(moving).unwrap().pos += direction * (gap - r.mm);
            }
            last = direction;
        }
        Err(fail)
    }
}
impl Assembly {
    pub fn apply_surface(&mut self, s: &Surface, auto: bool, check: bool) -> Result<(), String> {
        self.apply_with_options(
            s,
            auto,
            check,
            self.surfaces
                .iter()
                .filter(|r| r.has(s.fixed) && r.has(s.moving))
                .count()
                > 1,
        )
    }
    pub fn apply_with_options(
        &mut self,
        s: &Surface,
        auto: bool,
        check: bool,
        keep: bool,
    ) -> Result<(), String> {
        let mut next = self.clone();
        let (x, y) = (s.fixed, s.moving);
        if s.nearest {
            next.nearest_gap(x, y, s.gap)?;
        } else {
            next.set_surface(x, y, s.gap, (!auto).then_some((s.face, s.mate)))?;
        }
        if keep {
            let solved = next.surfaces.pop().unwrap();
            next.surfaces.extend(
                self.surfaces
                    .iter()
                    .filter(|old| old.has(x) && old.has(y) && old.key() != solved.key())
                    .cloned(),
            );
            next.surfaces.push(solved);
            if !next.valid()
                || self.surfaces.iter().any(|old| {
                    old.key() != next.surfaces.last().unwrap().key()
                        && old.has(y)
                        && old.current(self)
                        && !old.current(&next)
                })
            {
                return Err(
                    tr!("与已设置的表面间距冲突", "Conflicts with the existing gap").into(),
                );
            }
        }
        if check {
            let blocked = self.blockers(&next, x, y);
            if !blocked.is_empty() {
                let ids = blocked
                    .iter()
                    .filter_map(|&i| self.get(i).map(Part::label))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(tr_format!("移动路径受阻 · {ids}", "Path blocked by {ids}"));
            }
        }
        *self = next;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corner_clearance_and_containment() {
        let mut a = Assembly::default();
        let x = a.add("PANEL-001", V::ZERO);
        let y = a.add("PANEL-001", V::new(103., 0., 104.));
        for p in &mut a.parts {
            p.size = V::new(100., 12., 100.);
        }
        let d = distance(&a.parts[0], &a.parts[1]);
        assert!(!d.clash && (d.mm - 5.).abs() < 0.001);
        a.nearest_gap(x, y, 1.25).unwrap();
        assert!(a.surfaces[0].current(&a));
        a.nearest_gap(x, y, 0.).unwrap();
        assert!(a.clashes().is_empty());
        a.parts[1].pos = V::ZERO;
        a.parts[1].scale = 0.5;
        assert_eq!(a.clashes().len(), 1);
        a.parts[1].pos = V::X * 55.;
        assert_eq!(a.clashes().len(), 1);
    }
    #[test]
    fn thin_obstacle_and_rollback() {
        let mut a = Assembly::default();
        let x = a.add("PANEL-001", V::ZERO);
        let y = a.add("PANEL-001", V::Y * 500.);
        let z = a.add("PANEL-001", V::Y * 128.);
        a.get_mut(z).unwrap().size.y = 1.;
        let s = Surface {
            fixed: x,
            moving: y,
            face: 3,
            mate: 2,
            pending: false,
            nearest: false,
            gap: 0.,
        };
        let orig = a.clone();
        assert!(
            a.apply_surface(&s, false, true)
                .unwrap_err()
                .contains("P-003")
        );
        assert_eq!(a, orig);
        a.remove(z);
        a.apply_surface(&s, false, true).unwrap();
        assert!(!distance(&a.parts[0], &a.parts[1]).clash);
    }
    #[test]
    fn world_axis_scale_keeps_rotated_members_and_ports() {
        let mut a = Assembly::default();
        let s = a.add("SHAFT-10-500", V::ZERO);
        let j = a.add("LIMITER-D10-B10-OD30", V::Y * 20.);
        a.solve(j, &[s], SNAP).unwrap();
        a.transform(&[s, j], V::ZERO, Quat::from_rotation_z(0.38), 1.);
        let (l, h) = a.extents(false);
        a.resize_axis(0, 333., false).unwrap();
        let (u, v) = a.extents(false);
        assert!(((v - u) - V::new(333., h.y - l.y, h.z - l.z)).length() < 0.002);
        assert!(a.valid() && a.links.len() == 1);
        let p = crate::model::Project::free(a);
        assert_eq!(crate::model::decode(&crate::model::encode(&p)).unwrap(), p);
    }
}
#[cfg(test)]
#[test]
fn advanced_example() {
    let mut a = Assembly::default();
    let x = a.add("PANEL-001", V::ZERO);
    let p = &mut a.parts[0];
    p.size = V::new(160., 30., 95.);
    p.basis = glam::Mat3::from_diagonal(V::new(1.25, 1., 1.));
    p.cross_drill = true;
    p.round_bores = true;
    for (id, (axis, at, diameter, depth)) in [
        (1, V::ZERO, 14., 0.),
        (0, V::ZERO, 8., 0.),
        (1, V::new(45., 0., 20.), 18., 9.),
    ]
    .into_iter()
    .enumerate()
    {
        p.bores.push(Bore {
            id,
            axis,
            at,
            diameter,
            depth,
        });
    }
    let y = a.add("ROUND-BASE-10-D49", V::new(-55., 60., 0.));
    let q = &mut a.parts[1];
    q.size = q.raw_bounds().1 * 2.;
    q.bores.push(Bore {
        id: 2000,
        axis: 1,
        at: V::new(10., 0., 5.),
        diameter: 3.,
        depth: 0.,
    });
    assert!(a.valid());
    a.nearest_gap(x, y, 8.).unwrap();
    assert_eq!(ray(&a.parts[0], V::Y * 100., -V::Y), None);
    assert!(a.surfaces[0].current(&a));
    let p = crate::model::Project::free(a);
    let s = crate::model::encode(&p);
    assert_eq!(crate::model::decode(&s).unwrap(), p);
    if let Some(dir) = std::env::var_os("AXISFRAME_SAMPLE_OUTPUT") {
        let path = std::path::PathBuf::from(dir);
        let a = p.assembly.unwrap();
        std::fs::write(path.join("交孔盲孔与圆座.axisframe"), s).unwrap();
        std::fs::write(
            path.join("cut.glb"),
            crate::scene::component_glb(&a.parts[0]),
        )
        .unwrap();
        std::fs::write(path.join("cut.xlsx"), crate::export::workbook(&a).unwrap()).unwrap();
    }
}
