use super::*;
use glam::Mat3;
pub(super) fn identity(m: &Mat3) -> bool {
    *m == Mat3::IDENTITY
}
impl Part {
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
        let selected = |id: u32| ids.contains(&id);
        let (lo, hi) = self.filtered_extents(|p| selected(p.id));
        if !target.is_finite()
            || target.min_element() <= 0.
            || target.max_element() > 60000.
            || (hi - lo).min_element() < 0.001
        {
            return Err(tr!("请填写有效尺寸", "Enter a valid size"));
        }
        let ratio = target / (hi - lo);
        let uniform = (ratio.max_element() - ratio.min_element()) <= ratio.max_element() * 1e-6;
        let mut next = self.clone();
        let mut center = (lo + hi) * 0.5;
        center.y = lo.y;
        for p in &mut next.parts {
            if !selected(p.id) {
                if let Some(group) = p.group
                    && self
                        .parts
                        .iter()
                        .any(|q| q.group == Some(group) && selected(q.id))
                {
                    return Err(tr!("请选中完整编组", "Select the whole group"));
                }
                continue;
            }
            if p.locked {
                return Err(tr!("请先解锁选中的零件", "Unlock selected parts first"));
            }
            if uniform {
                p.scale *= ratio.x;
            } else {
                let q = Mat3::from_quat(p.q());
                p.basis = q.transpose() * Mat3::from_diagonal(ratio) * q * p.basis;
            }
            p.pos = center + (p.pos - center) * ratio;
        }
        for r in &mut next.axial {
            if selected(r.link.shaft) && selected(r.link.joint) {
                let factor = (ratio * self.get(r.link.shaft).unwrap().axis(1)).length();
                r.offset *= factor;
                r.residual *= factor;
            }
        }
        for (i, s) in self.surfaces.iter().enumerate() {
            if !selected(s.fixed) || !selected(s.moving) {
                continue;
            }
            if uniform {
                next.surfaces[i].gap *= ratio.x;
            } else if s.current(self) {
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
        thread_local! {static BOUNDS:std::cell::RefCell<std::collections::VecDeque<(Part,V,V)>>=const{std::cell::RefCell::new(std::collections::VecDeque::new())};}
        for p in self.parts.iter().filter(|p| include(p)) {
            let (lo, hi) = BOUNDS.with_borrow_mut(|cache| {
                if let Some((_, lo, hi)) = cache.iter().find(|(old, _, _)| old == p) {
                    return (*lo, *hi);
                }
                let mut l = V::splat(f32::MAX);
                let mut h = -l;
                for v in crate::scene::part_vertices(p.clone()) {
                    let x = V::from(v.pos);
                    l = l.min(x);
                    h = h.max(x);
                }
                if cache.len() >= 320 {
                    cache.pop_front();
                }
                cache.push_back((p.clone(), l, h));
                (l, h)
            });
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
