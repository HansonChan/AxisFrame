use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Datum {
    #[default]
    Preserve,
    ShaftStart,
    ShaftCenter,
    ShaftEnd,
}
impl Datum {
    pub fn label(self) -> &'static str {
        match self {
            Self::Preserve => tr!("保持原位", "Keep position"),
            Self::ShaftStart => tr!("光轴起点", "Start"),
            Self::ShaftCenter => tr!("光轴中心", "Center"),
            Self::ShaftEnd => tr!("光轴终点", "End"),
        }
    }
}

// The physical connection and the precision constraint are independent.
// A stale axial setting must not detach a ring that is still on its host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Axial {
    pub link: Link,
    pub moving: u32,
    pub datum: Datum,
    pub offset: f32,
    pub pending: bool,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub residual: f32,
}
impl Axial {
    pub fn fixed(&self) -> u32 {
        if self.moving == self.link.joint {
            self.link.shaft
        } else {
            self.link.joint
        }
    }
    pub fn position(&self, a: &Assembly) -> Option<(f32, f32)> {
        let rod = a.get(self.link.shaft)?;
        if !rod.def().rod() {
            return None;
        }
        let j = a.get(self.link.joint)?;
        j.bore_spec(self.link.port)?;
        let length = rod.size.y * rod.factor(1);
        let d = (j.port(self.link.port).0 - rod.pos).dot(rod.axis(1));
        Some((d + length * 0.5, length))
    }
    // Preserve follows the actual projected bore, not the legacy offset.
    // Old files can store a rounded percentage in that field instead of mm.
    pub fn shift(&self, a: &Assembly) -> Option<V> {
        let delta = a.correction(&self.link)?;
        if self.datum == Datum::Preserve {
            return Some(delta);
        }
        let (_, length) = self.position(a)?;
        let target = match self.datum {
            Datum::ShaftCenter => length * 0.5,
            Datum::ShaftStart => self.offset,
            Datum::ShaftEnd => length - self.offset,
            Datum::Preserve => unreachable!(),
        };
        if !(0.0..=length).contains(&target) {
            return None;
        }
        let rod = a.get(self.link.shaft)?;
        let point = a.get(self.link.joint)?.port(self.link.port).0;
        Some(rod.pos + rod.axis(1) * (target - length * 0.5) - point)
    }
    pub fn current(&self, a: &Assembly) -> bool {
        !self.pending
            && a.links.contains(&self.link)
            && self.shift(a).is_some_and(|v| v.length() < EPS)
    }
}
impl Assembly {
    pub(super) fn axial_valid(&self) -> bool {
        let mut seen = HashSet::new();
        self.axial.len() <= 900
            && self.axial.iter().all(|r| {
                let l = &r.link;
                l.has(r.moving)
                    && seen.insert((l.joint, l.port))
                    && (self.links.contains(l) || self.unresolved.contains(l))
                    && self.get(l.shaft).is_some_and(|p| {
                        p.def().rod() || (p.def().stem() && r.datum == Datum::Preserve)
                    })
                    && r.offset.is_finite()
                    && r.offset >= 0.
                    && r.residual.is_finite()
                    && r.note.len() <= 4096
            })
    }
    pub fn clean_axial(&mut self) {
        self.axial
            .retain(|r| self.links.contains(&r.link) || self.unresolved.contains(&r.link));
    }
    pub fn solve_axial(&mut self, mut r: Axial) -> Result<(), &'static str> {
        let l = &r.link;
        let broken = self.unresolved.contains(l);
        if !(l.has(r.moving) && (self.links.contains(l) || (broken && self.free(l)))) {
            return Err(tr!("原连接不可用", "Original link unavailable"));
        }
        let delta = r.shift(self).ok_or(tr!(
            "请检查孔径、方向和移动距离",
            "Check diameter, axis and offset range"
        ))?;
        let mut next = self.clone();
        let p = next
            .get_mut(r.moving)
            .ok_or(tr!("缺少移动件", "Missing moving part"))?;
        if p.locked || p.group.is_some() {
            return Err(tr!("请先解锁移动件或取消编组", "Unlock or ungroup first"));
        }
        p.pos += if r.moving == l.joint { delta } else { -delta };
        if broken {
            next.unresolved.retain(|old| old != l);
            next.links.push(l.clone());
        }
        r.pending = false;
        r.note.clear();
        r.residual = 0.;
        next.axial.retain(|old| old.link != *l);
        next.axial.push(r.clone());
        if !next.valid()
            || !r.current(&next)
            || self
                .surfaces
                .iter()
                .any(|s| s.has(r.moving) && s.current(self) && !s.current(&next))
            || self.axial.iter().any(|old| {
                old.link != *l && old.link.has(r.moving) && old.current(self) && !old.current(&next)
            })
        {
            return Err(tr!(
                "将破坏已有连接或超出限制，已保留原位",
                "Other connections or limits prevent this move"
            ));
        }
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> (Assembly, Axial) {
        let mut a = Assembly::default();
        let shaft = a.add("SHAFT-10-500", V::ZERO);
        let ring = a.add("LIMITER-D10-B10-OD30", V::Y * 52.);
        let link = a.solve(ring, &[shaft], SNAP).unwrap().remove(0);
        let r = Axial {
            link,
            moving: ring,
            datum: Datum::ShaftStart,
            offset: 33.,
            pending: false,
            note: String::new(),
            residual: 0.,
        };
        (a, r)
    }
    #[test]
    fn both_endpoints_and_remapping() {
        let (mut a, mut r) = pair();
        let j = r.link.joint;
        let s = r.link.shaft;
        a.solve_axial(r.clone()).unwrap();
        assert_eq!(a.get(j).unwrap().pos.y, -217.);
        r.moving = s;
        r.datum = Datum::ShaftEnd;
        a.solve_axial(r.clone()).unwrap();
        assert_eq!(a.get(j).unwrap().pos.y, -217.);
        assert_eq!(a.get(s).unwrap().pos.y, -434.);
        assert!(r.current(&a));
        a.shaft_motion(s, None, 2.);
        assert!(!r.current(&a));
        r.datum = Datum::ShaftCenter;
        a.solve_axial(r.clone()).unwrap();
        assert_eq!(a.get(j).unwrap().pos, a.get(s).unwrap().pos);
        let clip = a.subset(&[j, s]);
        let pasted = a.paste(&clip, V::X * 200., None).unwrap();
        assert_eq!(a.axial.len(), 2);
        assert!(a.axial[1].current(&a));
        assert_eq!(a.axial[1].moving, pasted[1]);
        a.remove(j);
        assert!(a.axial.len() == 1 && a.valid());
        a.axial[0].moving = s;
        assert!(!a.valid());
    }
    #[test]
    fn rollback_on_lock_group_overtravel_or_other_mate() {
        let (mut a, r) = pair();
        let j = r.link.joint;
        for (locked, group) in [(true, None), (false, Some(9))] {
            let mut b = a.clone();
            b.get_mut(j).unwrap().locked = locked;
            b.get_mut(j).unwrap().group = group;
            let before = b.clone();
            assert!(b.solve_axial(r.clone()).is_err());
            assert_eq!(b, before);
        }
        let before = a.clone();
        assert!(
            a.solve_axial(Axial {
                offset: 501.,
                ..r.clone()
            })
            .is_err()
        );
        assert_eq!(a, before);
        let panel = a.add("PANEL-001", V::ZERO);
        a.set_surface(panel, j, 0., None).unwrap();
        let before = a.clone();
        assert!(a.solve_axial(r).is_err());
        assert_eq!(a, before);
    }
}
