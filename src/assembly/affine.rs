mod resize;
use super::*;
use glam::Mat3;
pub(super) fn identity(m: &Mat3) -> bool {
    *m == Mat3::IDENTITY
}
impl Part {
    // Share the exact rendered bounds with whole-assembly dimensions and alignment.
    pub(crate) fn world_bounds(&self) -> (V, V) {
        use std::{cell::RefCell, collections::VecDeque};
        thread_local! {
            static BOUNDS: RefCell<VecDeque<(Part, V, V)>> = const { RefCell::new(VecDeque::new()) };
        }
        BOUNDS.with_borrow_mut(|cache| {
            if let Some((_, lo, hi)) = cache.iter().find(|(old, _, _)| old == self) {
                return (*lo, *hi);
            }
            let mut l = V::splat(f32::MAX);
            let mut h = -l;
            for v in crate::scene::part_vertices(self.clone()) {
                let x = V::from(v.pos);
                l = l.min(x);
                h = h.max(x);
            }
            if h.x < l.x {
                return self.aabb();
            }
            if cache.len() >= 320 {
                cache.pop_front();
            }
            cache.push_back((self.clone(), l, h));
            (l, h)
        })
    }

    // The closest points of the two world-axis boxes, not the mesh-to-mesh distance.
    // On shared axes both endpoints lie at the midpoint of the common interval.
    pub fn gap_points(&self, other: &Part) -> (V, V) {
        let (lo, hi) = self.world_bounds();
        let (other_lo, other_hi) = other.world_bounds();
        let middle = (lo.max(other_lo) + hi.min(other_hi)) * 0.5;
        (middle.clamp(lo, hi), middle.clamp(other_lo, other_hi))
    }

    pub fn linear(&self) -> Mat3 {
        self.basis * Mat3::from_diagonal(self.flip() * self.scale)
    }
    pub fn axis(&self, i: usize) -> V {
        self.q() * self.basis.col(i).normalize()
    }
    pub fn factor(&self, i: usize) -> f32 {
        self.basis.col(i).length() * self.scale
    }
    pub fn ports(&self) -> &[Port] {
        self.body.as_ref().map_or(&self.def().ports, |b| &b.ports)
    }
    pub fn radial(&self, k: usize) -> f32 {
        if self.round_bores && self.bores.iter().any(|b| b.id == k) {
            return self.scale;
        }
        let dir = self.port(k).1;
        let v = dir.any_orthonormal_vector();
        let m = self.linear().transpose() * Mat3::from_quat(self.q().conjugate());
        (m * v).length().min((m * dir.cross(v)).length())
    }
    pub(super) fn fits(&self, k: usize, diameter: f32, s: &Self, clearance: f32) -> bool {
        let check = |d: f32| (-0.2501..=clearance + 0.0001).contains(&d);
        let sd = s.def().diameter();
        if identity(&self.basis) && identity(&s.basis) {
            return check(diameter * self.scale - sd * s.scale);
        }
        let axis = self.port(k).1;
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let width = |p: &Self, d: V| (p.linear().transpose() * (p.q().conjugate() * d)).length();
        (0..24).all(|i| {
            let (sn, cs) = (i as f32 * std::f32::consts::PI / 24.).sin_cos();
            let dir = u * cs + v * sn;
            let w = if self.round_bores && self.bores.iter().any(|b| b.id == k) {
                self.scale
            } else {
                width(self, dir)
            };
            check(diameter * w - sd * width(s, dir))
        })
    }
    pub fn extended_valid(&self) -> bool {
        let m = self.basis;
        m.is_finite()
            && m.determinant() > 0.00001
            && (0..3).all(|k| (0.0099..=100.01).contains(&m.col(k).length()))
            && (self.group.is_some() || self.subgroups.is_empty())
            && self.subgroups.len() <= 32
            && self.group_name.len() < 512
            && self
                .subgroups
                .iter()
                .all(|(id, s)| *id > 0 && *id < 1_000_000 && s.len() < 512)
            && (self.body.is_some() == (self.sku == "CUSTOM-MESH"))
            && self.body.as_ref().is_none_or(|b| {
                !b.vertices.is_empty()
                    && b.vertices.len() <= 600000
                    && b.vertices.len() % 3 == 0
                    && b.vertices
                        .iter()
                        .all(|x| x.is_finite() && x.abs().max_element() <= 20000.)
                    && b.ports.len() <= 256
                    && b.ports.iter().all(|port| {
                        port.at.is_finite()
                            && port.axis.is_normalized()
                            && port.dia > 0.
                            && port.dia.is_finite()
                            && port.clearance.is_finite()
                            && (0.0..=100.).contains(&port.clearance)
                    })
            })
    }
}
impl Assembly {
    pub fn resize_axis(
        &mut self,
        k: usize,
        target: f32,
        visible: bool,
    ) -> Result<(), &'static str> {
        let ids: Vec<_> = self
            .parts
            .iter()
            .filter(|p| !visible || !p.hidden)
            .map(|p| p.id)
            .collect();
        let (lo, hi) = self.extents(visible);
        if k >= 3 {
            return Err(tr!("无有效尺寸", "Invalid size"));
        }
        let mut size = hi - lo;
        size[k] = target;
        self.resize_selection(&ids, size)
    }
    pub fn selected_size(&self, ids: &[u32]) -> V {
        let (lo, hi) = self.filtered_extents(|p| ids.contains(&p.id));
        hi - lo
    }
    pub fn resize_selection(&mut self, ids: &[u32], target: V) -> Result<(), &'static str> {
        self.resize_frame(ids, target, false)
    }
    pub fn drag_resize(&mut self, ids: &[u32], factor: f32) -> Result<(), &'static str> {
        self.resize_frame(ids, self.selected_size(ids) * factor, true)
    }
    fn resize_frame(&mut self, ids: &[u32], mut target: V, drag: bool) -> Result<(), &'static str> {
        let selected = |id: u32| ids.contains(&id);
        let (lo, hi) = self.filtered_extents(|p| selected(p.id));
        if !target.is_finite()
            || target.min_element() <= 0.
            || target.max_element() > 60000.
            || (hi - lo).min_element() < 0.001
        {
            return Err(tr!("请填写有效尺寸", "Enter a valid size"));
        }
        let mut next = self.clone();
        self.resize_members(&mut next, ids, lo, hi, &mut target, drag)?;
        let (low, high) = next.filtered_extents(|p| selected(p.id));
        let mut base_shift = ((hi - lo) - target) * 0.5;
        base_shift.y = 0.;
        if !(high - low).abs_diff_eq(target, 0.01) || !low.abs_diff_eq(lo + base_shift, 0.01) {
            return Err(tr!(
                "无法在保留零件规格的情况下达到目标尺寸",
                "Cannot reach this size with fixed hardware"
            ));
        }
        for (i, s) in self.surfaces.iter().enumerate() {
            if !selected(s.fixed) || !selected(s.moving) {
                continue;
            }
            if s.current(self) {
                let Some((_, d)) = s.measure(&next) else {
                    #[cfg(test)]
                    eprintln!("unmeasurable {s:?}");
                    return Err(tr!(
                        "无法保持原来的表面间距",
                        "Cannot keep surface connection"
                    ));
                };
                if d < -EPS || (s.gap == 0. && d.abs() > EPS) {
                    return Err(tr!("与原来的表面位置冲突", "Face connection conflict"));
                }
                next.surfaces[i].gap = if s.gap == 0. { 0. } else { d.max(0.) };
            }
        }
        if !next.valid()
            || self
                .axial
                .iter()
                .zip(&next.axial)
                .any(|(a, b)| a.current(self) && !b.current(&next))
            || self
                .surfaces
                .iter()
                .zip(&next.surfaces)
                .any(|(a, b)| a.current(self) && !b.current(&next))
        {
            #[cfg(test)]
            eprintln!(
                "valid {} stale {:?} bad links {:?}",
                next.valid(),
                next.surfaces
                    .iter()
                    .filter(|s| !s.current(&next))
                    .collect::<Vec<_>>(),
                next.links
                    .iter()
                    .filter(|l| !next.aligned(l))
                    .collect::<Vec<_>>()
            );
            return Err(tr!(
                "尺寸超限或会断开连接，未调整",
                "Size out of range or connection would break"
            ));
        }
        *self = next;
        Ok(())
    }
    pub fn extents(&self, visible: bool) -> (V, V) {
        self.filtered_extents(|p| !visible || !p.hidden)
    }
    pub(super) fn filtered_extents(&self, include: impl Fn(&Part) -> bool) -> (V, V) {
        let mut l = V::splat(f32::MAX);
        let mut h = -l;
        for p in self.parts.iter().filter(|p| include(p)) {
            let (lo, hi) = p.world_bounds();
            l = l.min(lo);
            h = h.max(hi);
        }
        if h.x < l.x {
            (V::ZERO, V::ZERO)
        } else {
            (l, h)
        }
    }
}

#[test]
fn scale_selection_only_and_reject_broken_connections() {
    let mut a = Assembly::default();
    let x = a.add("PANEL-001", V::ZERO);
    let y = a.add("PANEL-001", V::Y * 200.);
    let z = a.add("SHAFT-10-500", V::X * 900.);
    a.get_mut(z).unwrap().locked = true;
    let outside = a.get(z).unwrap().clone();
    let mut size = a.selected_size(&[x, y]);
    size.x *= 1.5;
    a.resize_selection(&[x, y], size).unwrap();
    assert!(a.selected_size(&[x, y]).distance(size) < 0.005);
    assert_eq!(a.get(z).unwrap(), &outside);
    a.set_surface(x, y, 0., Some((3, 2))).unwrap();
    let before = a.clone();
    assert!(a.resize_selection(&[x], size * 1.25).is_err());
    assert_eq!(a, before);
    assert!(a.resize_selection(&[x, z], size * 1.25).is_err());
    assert_eq!(a, before);
}
#[test]
fn resize_shelf_axes_preserves_links() {
    let mut a = crate::model::Project::default()
        .as_assembly()
        .unwrap()
        .assembly
        .unwrap();
    let ids: Vec<_> = a.parts.iter().map(|p| p.id).collect();
    let size = V::new(920., 950., 420.);
    a.resize_selection(&ids, size).unwrap();
    assert!(a.selected_size(&ids).distance(size) < 0.02);
    assert_eq!(a.links.len(), 36);
    assert_eq!(a.stale_count(), 0);
}

#[test]
fn axis_gaps_use_actual_edges_and_do_not_depend_on_selection_order() {
    let mut a = Part::new(1, "PANEL-001", V::ZERO);
    a.size = V::new(100., 12., 40.);
    let mut b = a.clone();
    b.id = 2;
    b.pos = V::new(-125.5, 22., 71.);
    let (from, to) = a.gap_points(&b);
    assert_eq!((to, from), b.gap_points(&a));
    assert!((to - from).abs_diff_eq(V::new(-25.5, 10., 31.), 0.001));
    b.pos = V::new(15., 12., 0.);
    let (from, to) = a.gap_points(&b);
    assert_eq!(from, to);
    b.rot.y = 90.;
    b.scale = 2.;
    b.pos = V::new(100., 30., 150.);
    let (from, to) = a.gap_points(&b);
    assert!((to - from).abs_diff_eq(V::new(10., 12., 30.), 0.001));
}
