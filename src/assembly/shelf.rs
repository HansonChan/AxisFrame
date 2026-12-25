use super::*;

#[derive(Clone, Default)]
pub struct Suggestions {
    pub links: Vec<Link>,
    pub cuts: Vec<(u32, u32)>,
}
impl Assembly {
    // Only propose work. In particular a deliberate detach must never be silently reversed.
    pub fn suggestions(&self, visible: impl Fn(&Part) -> bool) -> Suggestions {
        let mut out = Suggestions::default();
        let rods: Vec<_> = self
            .parts
            .iter()
            .filter(|s| visible(s) && s.def().rod())
            .collect();
        for j in self
            .parts
            .iter()
            .filter(|j| visible(j) && !j.locked && !j.def().rod() && !j.def().stem())
        {
            let (lo, hi) = j.aabb();
            let near: Vec<_> = rods
                .iter()
                .copied()
                .filter(|s| {
                    let (min, max) = s.aabb();
                    min.cmple(hi + V::splat(EPS)).all() && max.cmpge(lo - V::splat(EPS)).all()
                })
                .collect();
            if near.is_empty() {
                continue;
            }
            let busy: Vec<_> = self
                .links
                .iter()
                .chain(&self.unresolved)
                .filter(|l| l.joint == j.id)
                .collect();
            for port in j.port_ids() {
                if busy.iter().any(|l| l.port == port) {
                    continue;
                }
                let mut matches = near.iter().filter(|s| {
                    !s.locked
                        && !busy.iter().any(|l| l.shaft == s.id)
                        && gap(j, port, s).is_some_and(|d| d.length() < EPS)
                        && j.port(port).1.cross(s.axis(1)).length() < 0.0001
                });
                if let Some(s) = matches.next()
                    && matches.next().is_none()
                    && !out.links.iter().any(|l| l.joint == j.id && l.shaft == s.id)
                {
                    out.links.push(Link {
                        joint: j.id,
                        port,
                        shaft: s.id,
                    });
                }
            }
            if j.can_drill() {
                // Project once per shaft. Reject both candidates when their cuts collide.
                let projected: Vec<_> = near
                    .iter()
                    .filter_map(|s| j.projected_bore(s, 1).map(|h| (*s, h)))
                    .collect();
                let mut board = j.clone();
                for (s, h) in &projected {
                    if !s.locked
                        && !busy.iter().any(|l| l.shaft == s.id)
                        && !projected.iter().any(|(other, b)| {
                            other.id != s.id
                                && b.at.distance(h.at) < (b.diameter + h.diameter) * 0.5 + 0.01
                        })
                        && let Some(hole) = board.projected_bore(s, 1)
                    {
                        board.bores.push(hole);
                        out.cuts.push((j.id, s.id));
                    }
                }
            }
        }
        out
    }
    pub fn link_aligned(&mut self, links: &[Link]) -> bool {
        let mut next = self.clone();
        for l in links {
            if !next.free(l)
                || !next.aligned(l)
                || next.unresolved.iter().any(|p| p.conflict(l))
                || next
                    .parts
                    .iter()
                    .any(|p| l.has(p.id) && (p.locked || p.hidden))
            {
                return false;
            }
            next.links.push(l.clone());
        }
        if !next.valid() {
            return false;
        }
        *self = next;
        true
    }
    pub fn drill_boards(&mut self, cuts: &[(u32, u32)], extra: f32) -> bool {
        let mut next = self.clone();
        let mut links = vec![];
        for &(joint, shaft) in cuts {
            let Some(j) = next.get(joint).filter(|p| p.can_drill()) else {
                return false;
            };
            let Some(s) = next.get(shaft) else {
                return false;
            };
            let Some(mut h) = j.projected_bore(s, 1) else {
                return false;
            };
            if !(0.0..=2.).contains(&extra) {
                return false;
            }
            h.diameter += extra / j.scale;
            if j.hits_grid(&h) {
                return false;
            }
            links.push(Link {
                joint,
                shaft,
                port: h.id,
            });
            let p = next.get_mut(joint).unwrap();
            p.bores.push(h);
            if !p.bores_valid() || !crate::scene::cuts_valid(p) {
                return false;
            }
        }
        if !next.link_aligned(&links) {
            return false;
        }
        *self = next;
        true
    }

    pub fn rectangular(
        &mut self,
        ids: &[u32],
        counts: [usize; 2],
        step: [f32; 2],
    ) -> Result<Vec<u32>, &'static str> {
        let [nx, nz] = counts;
        let msg = tr!(
            "请调整数量或中心距，工程最多 300 件",
            "Check counts and pitch. Limit 300 parts."
        );
        if ids.is_empty()
            || !(1..=300).contains(&nx)
            || !(1..=300).contains(&nz)
            || nx * nz < 2
            || self.parts.len() + ids.len() * (nx * nz - 1) > 300
            || counts
                .iter()
                .zip(step)
                .any(|(&n, d)| n > 1 && (!d.is_finite() || d.abs() < 0.01))
        {
            return Err(msg);
        }
        let src = self.subset(ids);
        if src.parts.len() != ids.len() {
            return Err(msg);
        }
        let mut next = self.clone();
        let mut selected = ids.to_vec();
        for x in 0..nx {
            for z in 0..nz {
                if x + z > 0 {
                    selected.extend(next.paste(
                        &src,
                        V::new(x as f32 * step[0], 0., z as f32 * step[1]),
                        None,
                    )?);
                }
            }
        }
        *self = next;
        Ok(selected)
    }

    pub fn level_refs(
        &self,
        id: u32,
        visible: impl Fn(&Part) -> bool,
    ) -> (Option<(u32, f32)>, Vec<f32>, Vec<u32>) {
        let mut lower = None;
        let mut stop = vec![];
        let mut resting = Vec::new();
        let Some(board) = self.get(id) else {
            return (lower, stop, resting);
        };
        let (lo, hi) = board.aabb();
        for p in &self.parts {
            if p.id == id {
                continue;
            }
            let (min, max) = p.aabb();
            if min.x >= hi.x || min.z >= hi.z || max.x <= lo.x || max.z <= lo.z {
                continue;
            }
            if p.def().panel()
                && visible(p)
                && p.axis(1).y.abs() > 0.99999
                && p.pos.y < board.pos.y
                && lower.is_none_or(|(_, y)| max.y > y)
            {
                lower = Some((p.id, max.y));
            }
            if p.def().family != "fixed-ring-10" || p.axis(1).y.abs() < 0.99999 {
                continue;
            }
            let local = board.q().inverse() * (p.pos - board.pos);
            if local.x.abs() >= board.bounds().1.x || local.z.abs() >= board.bounds().1.z {
                continue;
            }
            if (max.y - lo.y).abs() < EPS || (min.y - hi.y).abs() < EPS {
                resting.push(p.id)
            }
            if visible(p) {
                stop.push(max.y);
            }
        }
        stop.sort_by(f32::total_cmp);
        stop.dedup_by(|a, b| (*a - *b).abs() < EPS);
        (lower, stop, resting)
    }

    pub fn set_level(&mut self, id: u32, bottom: f32, follow: &[u32]) -> Result<(), &'static str> {
        let mut ids = vec![id];
        ids.extend_from_slice(follow);
        if ids.iter().any(|&i| {
            self.get(i)
                .is_none_or(|p| p.locked || p.hidden || p.group.is_some())
        }) {
            return Err(tr!(
                "请先显示、解锁或解除相关零件的编组",
                "Show, unlock or ungroup affected parts first"
            ));
        }
        let delta = bottom - self.get(id).unwrap().aabb().0.y;
        let mut next = self.clone();
        if !delta.is_finite()
            || !next.transform(&ids, V::Y * delta, Quat::IDENTITY, 1.)
            || next.links.len() != self.links.len()
            || next.stale_count() > self.stale_count()
            || self
                .surfaces
                .iter()
                .any(|r| r.current(self) && !r.current(&next))
            || self
                .axial
                .iter()
                .any(|r| r.current(self) && !r.current(&next))
            || !next.valid()
        {
            return Err(tr!(
                "会超出光轴或破坏已有连接，请调整高度",
                "Outside shaft or breaks an existing connection"
            ));
        }
        for &i in &ids {
            let q = next.get(i).unwrap();
            let (lo, hi) = q.aabb();
            for p in next.parts.iter().filter(|p| !ids.contains(&p.id)) {
                let (min, max) = p.aabb();
                if (max.min(hi) - min.max(lo)).min_element() > EPS
                    && matches!(
                        Overlap::between(q, p),
                        Some(Overlap::Solid | Overlap::CheckHole)
                    )
                {
                    return Err(tr!(
                        "与其他零件重叠，请调整高度或先移开支撑",
                        "Collision. Adjust height or move supports first."
                    ));
                }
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
    fn only_unlocked_boards_accept_automatic_cuts() {
        for sku in [
            "PEGBOARD-600-450-P25",
            "ROUND-BASE-10-D49",
            "SHAFT-10-500",
            "PANEL-001",
        ] {
            let mut a = Assembly::default();
            let board = a.add(sku, V::ZERO);
            let rod = a.add("SHAFT-10-500", V::X * 35.);
            a.get_mut(board).unwrap().locked = a.get(board).unwrap().def().panel();
            let before = a.clone();
            assert!(a.suggestions(|_| true).cuts.is_empty(), "{sku}");
            assert!(!a.drill_boards(&[(board, rod)], 0.), "{sku}");
            assert_eq!(a, before);
        }
    }

    #[test]
    fn array_identity_and_limits() {
        let mut a = Assembly::default();
        let rod = a.add("SHAFT-10-500", V::ZERO);
        let ring = a.add("LIMITER-D10-B10-OD30", V::ZERO);
        for p in &mut a.parts {
            p.group = Some(1);
        }
        let links = a.suggestions(|_| true).links;
        assert_eq!(links.len(), 1);
        assert!(a.link_aligned(&links));
        let before = a.clone();
        for (count, step) in [
            ([0, 1], [0., 0.]),
            ([8, 20], [1., 1.]),
            ([3, 2], [15000., 10.]),
        ] {
            assert!(a.rectangular(&[rod, ring], count, step).is_err());
            assert_eq!(a, before);
        }
        a.rectangular(&[rod, ring], [2, 2], [-520., 220.]).unwrap();
        assert_eq!(a.parts.len(), 8);
        assert_eq!(a.links.len(), 4);
        assert_eq!(a.parts[6].pos, V::new(-520., 0., 220.));
        assert_eq!(
            a.parts
                .iter()
                .map(|p| p.group)
                .collect::<HashSet<_>>()
                .len(),
            4
        );
        assert!(a.suggestions(|_| true).links.is_empty());
    }
    #[test]
    fn ignore_locked_hidden_ambiguous_and_preserve_on_failure() {
        let mut a = Assembly::default();
        let s = a.add("SHAFT-10-500", V::ZERO);
        let j = a.add("ROUND-BASE-10-D49", V::ZERO);
        a.get_mut(j).unwrap().locked = true;
        assert!(a.suggestions(|_| true).links.is_empty());
        a.get_mut(j).unwrap().locked = false;
        assert!(a.suggestions(|p| p.id != s).links.is_empty());
        let t = a.add("SHAFT-10-500", V::ZERO);
        assert!(a.suggestions(|_| true).links.is_empty());
        a.remove(t);
        a.remove(j);
        let b = a.add("PANEL-001", V::ZERO);
        let before = a.clone();
        assert!(!a.drill_boards(&[(b, s), (b, s)], 0.));
        assert_eq!(a, before);
        assert!(a.drill_boards(&[(b, s)], 0.3));
        assert!((a.get(b).unwrap().bores[0].diameter - 10.3).abs() < 0.001);
        assert!(a.clashes().is_empty());
        let before = a.clone();
        assert!(a.set_level(b, 350., &[]).is_err());
        assert_eq!(a, before);
    }

    #[test]
    fn pegboard_shaft_cut_preserves_existing_grid() {
        let mut a = Assembly::default();
        let id = a.add("PEGBOARD-600-450-P25", V::ZERO);
        let rod = a.add("SHAFT-10-500", V::new(12.5, 0., 12.5));
        let p = a.get(id).unwrap();
        let count = p.peg_count();
        assert!(p.can_drill());
        assert_eq!(
            Overlap::between(p, a.get(rod).unwrap()),
            Some(Overlap::NeedsHole)
        );
        assert_eq!(a.suggestions(|_| true).cuts, vec![(id, rod)]);
        assert!(a.drill_boards(&[(id, rod)], 0.5));
        assert!(a.valid());
        let p = a.get(id).unwrap();
        assert_eq!(p.peg_count(), count);
        assert_eq!(a.links[0].port, p.first_hole());
        assert_eq!(Overlap::between(p, a.get(rod).unwrap()), None);
        assert!(a.clashes().is_empty());
        assert!(!a.drill_boards(&[(id, rod)], 0.));
    }
}
