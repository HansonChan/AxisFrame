use super::*;

impl Assembly {
    pub fn subset(&self, ids: &[u32]) -> Self {
        Self {
            reference: None,
            axial: self
                .axial
                .iter()
                .filter(|r| ids.contains(&r.link.joint) && ids.contains(&r.link.shaft))
                .cloned()
                .collect(),
            unresolved: self
                .unresolved
                .iter()
                .filter(|l| ids.contains(&l.joint) && ids.contains(&l.shaft))
                .cloned()
                .collect(),
            surfaces: self
                .surfaces
                .iter()
                .filter(|s| ids.contains(&s.fixed) && ids.contains(&s.moving))
                .cloned()
                .collect(),
            parts: ids.iter().filter_map(|id| self.get(*id).cloned()).collect(),
            links: self
                .links
                .iter()
                .filter(|l| ids.contains(&l.joint) && ids.contains(&l.shaft))
                .cloned()
                .collect(),
        }
    }

    // Stage the entire insertion, including port and group IDs, before changing the document.
    pub fn paste(
        &mut self,
        source: &Self,
        offset: V,
        mirror: Option<usize>,
    ) -> Result<Vec<u32>, &'static str> {
        if source.parts.is_empty() {
            return Err(tr!("请先复制零件", "Copy parts first"));
        }
        let mut next = self.clone();
        let mut ids = BTreeMap::new();
        let mut groups = BTreeMap::new();
        let mut group_id = self.parts.iter().flat_map(Part::groups).max().unwrap_or(0);
        let mut selection = Vec::new();
        for original in &source.parts {
            let mut p = original.clone();
            p.id = next.add(&p.sku, p.pos);
            ids.insert(original.id, p.id);
            selection.push(p.id);
            p.group = p.group.map(|g| {
                *groups.entry(g).or_insert_with(|| {
                    group_id += 1;
                    group_id
                })
            });
            for (g, _) in &mut p.subgroups {
                *g = *groups.entry(*g).or_insert_with(|| {
                    group_id += 1;
                    group_id
                });
            }
            p.locked = false;
            p.hidden = false;
            if let Some(axis) = mirror {
                p.pos[axis] *= -1.;
                p.rot.y = (p.rot.y + 360.).rem_euclid(360.) - 180.;
            } else {
                p.pos += offset;
            }
            p.home = Some(p.pos);
            p.template_anchor = false;
            *next.parts.last_mut().unwrap() = p;
        }
        for l in &source.links {
            next.links.push(Link {
                joint: ids[&l.joint],
                shaft: ids[&l.shaft],
                port: l.port,
            });
        }
        for l in &source.unresolved {
            next.unresolved.push(Link {
                joint: ids[&l.joint],
                shaft: ids[&l.shaft],
                port: l.port,
            });
        }
        for r in &source.axial {
            let mut copy = r.clone();
            copy.link.joint = ids[&r.link.joint];
            copy.link.shaft = ids[&r.link.shaft];
            copy.moving = ids[&r.moving];
            next.axial.push(copy);
        }
        for s in &source.surfaces {
            next.surfaces.push(Surface {
                fixed: ids[&s.fixed],
                moving: ids[&s.moving],
                ..s.clone()
            });
        }
        next.prune();
        if !next.valid() {
            return Err(tr!(
                "超出数量或位置限制，未复制",
                "Part count or position out of range"
            ));
        }
        *self = next;
        Ok(selection)
    }

    pub fn pivot(&self, ids: &[u32]) -> V {
        ids.iter()
            .filter_map(|id| self.get(*id))
            .map(|p| p.pos)
            .sum::<V>()
            / ids.len().max(1) as f32
    }
    pub fn transform(&mut self, ids: &[u32], shift: V, rotation: Quat, scale: f32) -> bool {
        let center = self.pivot(ids);
        let mut edits = Vec::new();
        for &id in ids {
            let Some(mut p) = self.get(id).cloned() else {
                return false;
            };
            if p.locked {
                return false;
            }
            p.pos = if rotation == Quat::IDENTITY && scale == 1. {
                p.pos + shift
            } else {
                center + rotation * ((p.pos - center) * scale) + shift
            };
            if rotation != Quat::IDENTITY {
                let (x, y, z) = (rotation * p.q()).normalize().to_euler(EulerRot::XYZ);
                p.rot = V::new(x, y, z) * 180. / std::f32::consts::PI;
            }
            p.scale *= scale;
            if !p.valid() {
                return false;
            }
            edits.push(p);
        }
        for p in edits {
            let id = p.id;
            *self.get_mut(id).unwrap() = p;
        }
        self.prune();
        true
    }

    // Match the two end planes of the last selected shaft. Projection keeps
    // the transverse layout and handles arbitrary rotations and reversed axes.
    pub fn align_shafts(&mut self, ids: &[u32]) -> Result<f32, &'static str> {
        let invalid = tr!(
            "请选择至少两根平行光轴",
            "Select at least two parallel shafts"
        );
        let (&last, rest) = ids.split_last().ok_or(invalid)?;
        let reference = self.get(last).filter(|p| p.def().rod()).ok_or(invalid)?;
        if rest.is_empty() || rest.contains(&last) {
            return Err(invalid);
        }
        let axis = reference.axis(1).normalize();
        let length = reference.size.y * reference.factor(1);
        let mut next = self.clone();
        for &id in rest {
            let p = next.get_mut(id).filter(|p| p.def().rod()).ok_or(invalid)?;
            if p.axis(1).cross(axis).length() > 1e-5 {
                return Err(invalid);
            }
            if p.locked {
                return Err(tr!("待调整的光轴已锁定", "A target shaft is locked"));
            }
            let mm = length / p.factor(1);
            if !(10.0..=6000.).contains(&mm) {
                return Err(tr!("长度超出可调范围", "Length out of range"));
            }
            p.pos += axis * (reference.pos - p.pos).dot(axis);
            p.size.y = mm;
            if !crate::scene::cuts_valid(p) {
                return Err(tr!("新长度会破坏加工孔", "Length conflicts with a bore"));
            }
        }
        if !next.valid()
            || self
                .axial
                .iter()
                .any(|r| r.current(self) && !r.current(&next))
            || self
                .surfaces
                .iter()
                .any(|s| s.current(self) && !s.current(&next))
        {
            return Err(tr!(
                "对齐会破坏现有连接或超出范围，未更改",
                "Conflicting connections or bounds. No changes made."
            ));
        }
        *self = next;
        Ok(length)
    }

    // Motion is measured in world millimetres along the shaft's local +Y.
    // Moving an end keeps the opposite end fixed. Sliding leaves both ends free.
    pub fn shaft_motion(&mut self, id: u32, end: Option<f32>, distance: f32) -> Option<f32> {
        let p = self.get(id)?;
        if !p.def().rod() || p.locked || !distance.is_finite() {
            return None;
        }
        let axis = p.axis(1);
        let half = p.size.y * p.factor(1) * 0.5;
        let mut low = f32::NEG_INFINITY;
        let mut high = f32::INFINITY;
        for l in self.links.iter().filter(|l| l.shaft == id) {
            let joint = self.get(l.joint)?;
            let (point, opening) = joint.port(l.port);
            if joint.def().socket(l.port) && end.is_none_or(|sign| sign * opening.dot(axis) < 0.) {
                return Some(0.);
            }
            let t = (point - p.pos).dot(axis).clamp(-half, half);
            low = low.max(t - half);
            high = high.min(t + half);
        }
        let mut next = p.clone();
        let delta = if let Some(sign) = end {
            let min = (10. * p.factor(1) - 2. * half).max(if sign > 0. { low } else { -high });
            let length = snap_mm(
                2. * half + sign * distance,
                2. * half + min,
                6000. * p.factor(1),
            );
            next.size.y = (length / p.factor(1)).clamp(10., 6000.);
            sign * (next.size.y - p.size.y) * p.factor(1)
        } else {
            distance.clamp(low, high)
        };
        next.pos += axis * delta * if end.is_some() { 0.5 } else { 1. };
        if !next.valid() || !crate::scene::cuts_valid(&next) {
            return None;
        }
        *self.get_mut(id)? = next;
        Some(delta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_shaft_ends_world_scale_and_reversed_axes() {
        let mut a = Assembly::default();
        let ids = [V::new(50., 100., 0.), V::new(50., 0., 0.), V::ZERO]
            .map(|pos| a.add("SHAFT-10-500", pos));
        a.get_mut(ids[0]).unwrap().rot.z = 90.;
        a.get_mut(ids[1]).unwrap().rot.z = -90.;
        a.get_mut(ids[1]).unwrap().scale = 2.;
        a.get_mut(ids[2]).unwrap().rot.z = 90.;
        a.get_mut(ids[2]).unwrap().size.y = 380.;
        assert_eq!(a.align_shafts(&ids), Ok(380.));
        for (&id, y) in ids.iter().zip([100., 0., 0.]) {
            let p = a.get(id).unwrap();
            assert!(p.pos.distance(V::Y * y) < 0.001);
            assert_eq!(p.size.y * p.factor(1), 380.);
        }
    }
    #[test]
    fn match_shafts_rejects_partial_changes() {
        let mut a = Assembly::demo();
        let last = a.add("SHAFT-10-500", V::ZERO);
        a.get_mut(last).unwrap().size.y = 10.;
        for ids in [vec![1, last], vec![last, 2], vec![last]] {
            let old = a.clone();
            assert!(a.align_shafts(&ids).is_err());
            assert_eq!(a, old);
        }
        let other = a.add("SHAFT-10-500", V::X * 220.);
        for locked in [true, false] {
            let p = a.get_mut(other).unwrap();
            p.locked = locked;
            if !locked {
                p.rot.z = 90.;
            }
            let old = a.clone();
            assert!(a.align_shafts(&[last, other, 1]).is_err());
            assert_eq!(a, old);
        }
    }
    #[test]
    fn shaft_stops_at_outer_ports_and_keeps_other_end() {
        let mut a = Assembly::demo();
        let original = a.clone();
        let shaft = 1;
        let stationary = a.get(shaft).unwrap().pos - V::Y * 250.;
        let moved = a.shaft_motion(shaft, Some(1.), -600.).unwrap();
        assert!((moved + 100.).abs() < 0.01);
        let p = a.get(shaft).unwrap();
        assert!((p.pos - V::Y * p.size.y * 0.5).distance(stationary) < 0.001);
        assert_eq!(a.links, original.links);
        assert!(a.valid());
        assert_eq!(a.shaft_motion(shaft, None, -1000.), Some(0.));
        assert!(a.shaft_motion(shaft, None, 1000.).unwrap() < 25.);
        for p in &a.parts {
            if p.id != shaft {
                assert_eq!(original.get(p.id), Some(p));
            }
        }
        assert!(a.valid());
    }
    #[test]
    fn all_stock_shafts_snap_both_ends_to_world_mm() {
        for def in CATALOG.iter().filter(|d| d.rod()) {
            for sign in [-1., 1.] {
                let mut a = Assembly::default();
                let id = a.add(&def.sku, V::ZERO);
                let p = &mut a.parts[0];
                p.size.y = 417.35;
                p.rot.z = 45.;
                p.scale = 1.25;
                let axis = p.axis(1);
                let before = p.size.y * p.factor(1);
                let fixed = p.pos - axis * (sign * before * 0.5);
                a.shaft_motion(id, Some(sign), -18.24).unwrap();
                let q = &a.parts[0];
                let length = q.size.y * q.factor(1);
                assert!((length - (before - sign * 18.24).round()).abs() < 0.001);
                assert!((q.pos - axis * (sign * length * 0.5)).abs_diff_eq(fixed, 0.001));
                assert_eq!(q.size.x, def.diameter());
                assert!(a.valid());
            }
        }
    }

    #[test]
    fn rotated_scaled_shaft_tracks_world_mm() {
        let mut a = Assembly::default();
        let id = a.add("SHAFT-10-500", V::ZERO);
        let p = a.get_mut(id).unwrap();
        p.rot = V::new(21., -27., 47.);
        p.scale = 2.;
        let dir = p.axis(1);
        let fixed = p.pos + dir * 500.;
        a.shaft_motion(id, Some(-1.), -130.).unwrap();
        let p = a.get(id).unwrap();
        assert_eq!(p.size.y, 565.);
        assert!((p.pos + dir * 565.).distance(fixed) < 0.001);
        a.shaft_motion(id, None, 70.).unwrap();
        assert!(a.get(id).unwrap().pos.distance(dir * 5.) < 0.001);
        assert!(a.valid());
    }
    #[test]
    fn rigid_set_rotation_scaling_and_paste_preserve_internal_links() {
        let mut a = Assembly::demo();
        let ids: Vec<_> = a.parts.iter().map(|p| p.id).collect();
        let before = a.links.clone();
        for p in &mut a.parts {
            p.group = Some(1);
        }
        assert!(a.transform(&ids, V::splat(1.), Quat::from_rotation_z(0.7), 1.25));
        assert_eq!(a.links, before);
        let clip = a.subset(&ids);
        let added = a.paste(&clip, V::X * 50., None).unwrap();
        assert_eq!(a.links.len(), before.len() * 2);
        for l in &a.links[before.len()..] {
            assert!(added.contains(&l.joint) && added.contains(&l.shaft));
        }
        assert_eq!(a.get(added[0]).unwrap().group, Some(2));
        assert!(a.valid());
        let saved = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Assembly>(&saved).unwrap(), a);
        let frozen = a.clone();
        assert!(a.paste(&clip, V::X * 20500., None).is_err());
        assert_eq!(frozen, a);
    }
    #[test]
    fn mirror_and_lock_are_atomic() {
        let mut a = Assembly::demo();
        let part = a.get(1).unwrap().clone();
        let copies = a.paste(&a.subset(&[1]), V::ZERO, Some(0)).unwrap();
        let mirrored = a.get(copies[0]).unwrap();
        assert_eq!(mirrored.pos.x, -part.pos.x);
        assert_eq!(mirrored.rot.y.abs(), 180.);
        a.get_mut(2).unwrap().locked = true;
        let old = a.clone();
        assert!(!a.transform(&[1, 2], V::Y, Quat::IDENTITY, 1.));
        assert!(a.solve(2, &[1], SNAP).is_err());
        assert_eq!(old, a);
    }
}
