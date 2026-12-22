use super::*;
impl Assembly {
    pub fn correction(&self, l: &Link) -> Option<V> {
        gap(self.get(l.joint)?, l.port, self.get(l.shaft)?)
    }
    pub fn reconnect(&mut self, l: &Link, moving: u32) -> Result<(), &'static str> {
        if !l.has(moving) || !self.unresolved.contains(l) {
            return Err(tr!("请选择需要修复的连接", "Select a broken connection"));
        }
        if let Some(r) = self.axial.iter().find(|r| r.link == *l) {
            return self.solve_axial(Axial {
                moving,
                ..r.clone()
            });
        }
        let shift = self.correction(l).ok_or(tr!(
            "请先调整光轴方向或选择匹配的孔径",
            "Check shaft axis and bore diameter"
        ))?;
        if !self.free(l) {
            return Err(tr!(
                "连接点已占用，请先断开现有连接",
                "Connection point in use. Detach the existing connection first."
            ));
        }
        let mut next = self.clone();
        let p = next
            .get_mut(moving)
            .ok_or(tr!("移动件不存在", "Moving part not found"))?;
        if p.locked || p.group.is_some() {
            return Err(tr!("请先解锁移动件或取消编组", "Unlock or ungroup first"));
        }
        p.pos += if moving == l.joint { shift } else { -shift };
        next.links.push(l.clone());
        next.unresolved.retain(|other| other != l);
        if !next.valid() || next.relation_count() != self.relation_count() + 1 {
            return Err(tr!(
                "会破坏已有连接或超出限制，已保留原位",
                "Would break a connection or exceed limits"
            ));
        }
        *self = next;
        Ok(())
    }
    pub(super) fn clean_unresolved(&mut self) {
        let stale = std::mem::take(&mut self.unresolved);
        for l in stale {
            if self.unresolved.len() < 900
                && self
                    .get(l.joint)
                    .is_some_and(|p| p.bore_spec(l.port).is_some())
                && self.get(l.shaft).is_some()
                && l.joint != l.shaft
                && self.free(&l)
                && !self.unresolved.iter().any(|other| other.conflict(&l))
            {
                self.unresolved.push(l);
            }
        }
        self.clean_axial();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_hole_can_be_reconnected_from_either_end() {
        let mut a = crate::model::decode(include_str!("../../examples/双层贯穿与间距.axisframe"))
            .unwrap()
            .assembly
            .unwrap();
        let prior = a.links[0].clone();
        let id = prior.joint;
        a.get_mut(id).unwrap().pos.x += 7.;
        a.prune();
        assert_eq!(a.unresolved, vec![prior.clone()]);
        assert!(a.valid());
        assert!(a.reconnect(&prior, prior.shaft).is_err());
        a.reconnect(&prior, id).unwrap();
        assert_eq!(a.links.len(), 2);
        assert!(a.unresolved.is_empty());
        a.get_mut(id).unwrap().bores.retain(|h| h.id != prior.port);
        a.prune();
        assert!(a.unresolved.is_empty() && a.valid());
    }
    #[test]
    fn dense_custom_board() {
        let mut a = Assembly::default();
        let id = a.add("PEGBOARD-600-450-P25", V::ZERO);
        let p = a.get_mut(id).unwrap();
        p.size = V::new(520., 12., 590.);
        assert_eq!(p.peg_count(), 418);
        let pos = p.peg_at(417);
        let shaft = a.add("SHAFT-6-1000", pos);
        a.solve(id, &[shaft], 2000.).unwrap();
        assert_eq!(a.links[0].port, 417);
    }
}

impl Assembly {
    pub fn stale_count(&self) -> usize {
        self.unresolved.len()
            + self
                .axial
                .iter()
                .filter(|r| !self.unresolved.contains(&r.link) && !r.current(self))
                .count()
            + self.surfaces.iter().filter(|s| !s.current(self)).count()
    }
    // Repair only where the move is unambiguous and preserves solved mates.
    pub fn resolve_pending(&mut self) -> usize {
        self.resolve_for(None)
    }
    pub fn needs_repair(&self, id: u32) -> bool {
        self.unresolved.iter().any(|l| l.has(id))
            || self
                .axial
                .iter()
                .any(|r| r.link.has(id) && !r.current(self))
            || self.surfaces.iter().any(|s| s.has(id) && !s.current(self))
    }
    pub fn resolve_for(&mut self, part: Option<u32>) -> usize {
        let mut count = self.stale_count();
        let safe = |a: &Self, b: &Self| {
            a.links.iter().all(|l| b.links.contains(l))
                && a.axial.iter().all(|r| !r.current(a) || r.current(b))
                && a.surfaces.iter().all(|s| !s.current(a) || s.current(b))
        };
        for l in self.unresolved.clone().into_iter().chain(
            self.axial
                .iter()
                .filter(|r| !r.current(self) && self.links.contains(&r.link))
                .map(|r| r.link.clone())
                .collect::<Vec<_>>(),
        ) {
            let mut next = self.clone();
            if part.is_some_and(|id| !l.has(id)) {
                continue;
            }
            let (fixed, moving) = if let Some(r) = self.axial.iter().find(|r| r.link == l) {
                if next.solve_axial(r.clone()).is_err() {
                    continue;
                }
                (r.fixed(), r.moving)
            } else {
                if next.reconnect(&l, l.joint).is_err() {
                    continue;
                }
                (l.shaft, l.joint)
            };
            if safe(self, &next)
                && self.blockers(&next, fixed, moving).is_empty()
                && next.stale_count() < count
            {
                *self = next;
                count -= 1;
            }
        }
        for s in self.surfaces.clone() {
            if part.is_some_and(|id| !s.has(id)) || s.current(self) {
                continue;
            }
            let mut next = self.clone();
            if next.apply_with_options(&s, false, true, true).is_ok()
                && safe(self, &next)
                && next.stale_count() < count
            {
                *self = next;
                count -= 1;
            }
        }
        self.stale_count()
    }
}
#[cfg(test)]
#[test]
fn batch_preserves_constraints_and_rejects_conflicts() {
    let mut a = Assembly::default();
    let x = a.add("PANEL-001", V::ZERO);
    let y = a.add("PANEL-001", V::Y * 24.);
    a.set_surface(x, y, 12., None).unwrap();
    let mut nearest = Surface {
        fixed: x,
        moving: y,
        nearest: true,
        face: 0,
        mate: 1,
        gap: 12.,
        pending: false,
    };
    a.apply_with_options(&nearest, false, true, true).unwrap();
    assert_eq!(a.surfaces.len(), 2);
    nearest.gap = 4.;
    let before = a.clone();
    assert!(a.apply_with_options(&nearest, false, true, true).is_err());
    assert_eq!(a, before);
    a.parts[1].pos.y += 1.;
    a.parts[1].locked = true;
    assert_eq!(a.resolve_pending(), 2);
    a.parts[1].locked = false;
    assert_eq!(a.resolve_pending(), 0);
    a.paste(&a.clone(), V::X * 2000., None).unwrap();
    assert_eq!(
        a.surfaces
            .iter()
            .filter(|s| s.nearest && s.current(&a))
            .count(),
        2
    );
}
