// The legacy rack planner uses world Y up and five support elevations.
// Stage the whole move. Existing constraints are anchors, never disposable.
use super::*;
#[derive(Clone, Copy)]
struct Slot {
    center: V,
    axis: usize,
    length: f32,
}
impl Slot {
    fn overlaps(self, other: Slot) -> bool {
        let k = self.axis;
        if k != other.axis {
            return false;
        }
        let mut delta = (self.center - other.center).abs();
        let overlap = delta[k] < (self.length + other.length) * 0.5 - 0.01;
        delta[k] = 0.;
        overlap && delta.length() < 0.01
    }
}
fn cost_min<T: Copy>(items: impl Iterator<Item = T>, cost: impl Fn(T) -> f32) -> Option<T> {
    items.min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
}
fn support(p: &Part) -> bool {
    matches!(
        p.def().family.as_str(),
        "shf10" | "sk10" | "single-bore-fixed-clamp-10"
    )
}
fn rod_axis(p: &Part) -> usize {
    let v = p.axis(1).abs();
    if v.x >= v.y && v.x >= v.z {
        0
    } else if v.y >= v.z {
        1
    } else {
        2
    }
}
impl Assembly {
    pub fn align_rack(
        &mut self,
        size: V,
        visible: &Self,
    ) -> Result<(usize, usize, usize), &'static str> {
        if !size.is_finite() || size.min_element() <= 0. || size.max_element() > 12000. {
            return Err(tr!("架体尺寸无效", "Invalid frame size"));
        }
        let frame = (size / 10.).round().max(V::splat(10.)) * 10.;
        let levels = [0., 0.25, 0.5, 0.75, 1.].map(|t| t * frame.y);
        let nearest = |y: f32| cost_min(0..5, |i| (levels[i] - y).abs()).unwrap();
        let xs = [-frame.x / 2., frame.x / 2.];
        let zs = [-frame.z / 2., frame.z / 2.];
        let mut nodes = Vec::new();
        let mut slots = Vec::new();
        for y in levels {
            for z in zs {
                slots.push(Slot {
                    center: V::new(0., y, z),
                    axis: 0,
                    length: frame.x,
                });
            }
            for x in xs {
                slots.push(Slot {
                    center: V::new(x, y, 0.),
                    axis: 2,
                    length: frame.z,
                });
                for z in zs {
                    nodes.push(V::new(x, y, z));
                }
            }
        }
        for x in xs {
            for z in zs {
                for (center, length) in [(0.25, 0.5), (0.75, 0.5), (0.5, 1.)] {
                    slots.push(Slot {
                        center: V::new(x, frame.y * center, z),
                        axis: 1,
                        length: frame.y * length,
                    });
                }
            }
        }
        let movable = |p: &Part| {
            visible.get(p.id).is_some()
                && !p.hidden
                && !p.template_anchor
                && !p.locked
                && p.group.is_none()
                && p.body.is_none()
                && !self
                    .links
                    .iter()
                    .chain(&self.unresolved)
                    .any(|l| l.has(p.id))
                && !self
                    .surfaces
                    .iter()
                    .any(|s| s.fixed == p.id || s.moving == p.id)
        };
        let targets: Vec<_> = self
            .parts
            .iter()
            .filter(|p| movable(p))
            .map(|p| p.id)
            .collect();
        if targets.is_empty() {
            return Err(tr!("没有可整理的可见散件", "No visible loose parts"));
        }
        let mut used = Vec::<Slot>::new();
        let mut taken = [false; 5];
        let mut preferred = [false; 5];
        let mut occupied = Vec::new();
        for p in &self.parts {
            if targets.contains(&p.id) {
                if p.def().panel() || support(p) {
                    preferred[nearest(p.pos.y)] = true;
                }
                continue;
            }
            if p.def().rod() {
                let length = p.size.y * p.factor(1);
                if let Some(s) = cost_min(
                    slots.iter().copied().filter(|s| {
                        s.axis == rod_axis(p)
                            && s.center.distance(p.pos) <= 45.
                            && (length - s.length).abs() <= (0.18 * s.length).max(80.)
                    }),
                    |s| s.center.distance(p.pos) + (length - s.length).abs(),
                ) {
                    used.push(s);
                }
            } else if p.def().panel() {
                taken[nearest(p.pos.y)] = true;
            } else {
                occupied.push(p.pos);
            }
        }
        let mut next = self.clone();
        let moving = |p: &Part| targets.contains(&p.id);
        for p in next.parts.iter_mut().filter(|p| moving(p) && p.def().rod()) {
            let length = p.size.y * p.factor(1);
            let candidate = cost_min(
                slots
                    .iter()
                    .copied()
                    .filter(|&s| !used.iter().any(|t| t.overlaps(s))),
                |s| {
                    let mut score = p.pos.distance(s.center) + 0.7 * (length - s.length).abs();
                    if rod_axis(p) != s.axis {
                        score += 100.;
                    }
                    if s.axis != 1 && (!preferred.contains(&true) || preferred[nearest(s.center.y)])
                    {
                        score -= 220.;
                    }
                    if s.axis == 1 && s.center.y == s.length * 0.5 {
                        score -= 140.;
                    }
                    score
                },
            );
            if let Some(s) = candidate {
                p.rot = [-V::Z * 90., V::ZERO, V::X * 90.][s.axis];
                p.pos = s.center;
                used.push(s);
            }
        }
        let mut supports = [0; 5];
        for s in &used {
            if s.axis != 1 {
                supports[nearest(s.center.y)] += 1;
            }
        }
        for p in next
            .parts
            .iter_mut()
            .filter(|p| moving(p) && p.def().panel())
        {
            if let Some(i) = cost_min((0..5).filter(|&i| !taken[i]), |i| {
                (p.pos.y - levels[i]).abs() - 125. * supports[i] as f32
            }) {
                p.pos = V::Y * (levels[i] + 5. + p.size.y * p.factor(1) * 0.5);
                p.rot = V::Y * (p.rot.y / 90.).round() * 90.;
                taken[i] = true;
            }
        }
        let mut joints = Vec::new();
        for p in next
            .parts
            .iter_mut()
            .filter(|p| moving(p) && p.def().class() == 2)
        {
            let best = cost_min(
                nodes
                    .iter()
                    .copied()
                    .filter(|n| !occupied.iter().any(|pt| pt.distance(*n) < 45.)),
                |n| {
                    let incident = used
                        .iter()
                        .filter(|s| {
                            let d = V::AXES[s.axis] * (s.length * 0.5);
                            (s.center + d).distance(n) < 0.01 || (s.center - d).distance(n) < 0.01
                        })
                        .count();
                    let i = nearest(n.y);
                    if support(p) {
                        p.pos.distance(n)
                            - if taken[i] || supports[i] >= 2 {
                                frame.length()
                            } else {
                                0.
                            }
                    } else {
                        p.pos.distance(n) - 140. * incident as f32
                    }
                },
            );
            if let Some(n) = best {
                occupied.push(n);
                p.pos = n;
                p.rot = (p.rot / 90.).round() * 90.;
                joints.push(p.id);
            }
        }
        let shown: Vec<_> = next
            .parts
            .iter()
            .map(|p| p.hidden || visible.get(p.id).is_none())
            .collect();
        for (p, &hide) in next.parts.iter_mut().zip(&shown) {
            p.hidden = hide;
        }
        for id in joints {
            let part = next.get(id).unwrap().clone();
            // Prefer the nearest rotation among equally connected solutions.
            let mut best = None;
            for turn in [0., 90., -90., 180.] {
                let mut trial = next.clone();
                let p = trial.get_mut(id).unwrap();
                p.rot.y = (p.rot.y + turn).rem_euclid(360.);
                if let Ok(links) = trial.solve(id, &[], SNAP) {
                    let score = links.len() as f32 * 1000.
                        - turn.abs() * 0.01
                        - trial.get(id).unwrap().pos.distance(part.pos);
                    if best.as_ref().is_none_or(|(value, _)| score > *value) {
                        best = Some((score, trial));
                    }
                }
            }
            if let Some((_, trial)) = best {
                next = trial;
            }
        }
        for (p, old) in next.parts.iter_mut().zip(&self.parts) {
            p.hidden = old.hidden;
        }
        if !next.valid() {
            return Err(tr!(
                "对齐结果超限，已保持原装配",
                "Invalid alignment. Original assembly kept."
            ));
        }
        let moved = next
            .parts
            .iter()
            .zip(&self.parts)
            .filter(|(a, b)| a != b)
            .count();
        let count = next.links.len() - self.links.len();
        *self = next;
        Ok((moved, count, self.parts.len() - moved))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rack_uses_free_positions_and_preserves_anchors() {
        let mut a = Assembly::default();
        let locked = a.add("SHAFT-10-500", V::new(-250., 250., -150.));
        a.get_mut(locked).unwrap().locked = true;
        let rod = a.add("SHAFT-10-500", V::new(245., 237., -141.));
        let anchor = a.add("PANEL-001", V::new(0., 12., 0.));
        a.get_mut(anchor).unwrap().template_anchor = true;
        let panel = a.add("PANEL-001", V::new(14., 501., -11.));
        let hidden = a.add("SHAFT-10-500", V::new(110., -20., 300.));
        a.get_mut(hidden).unwrap().hidden = true;
        let joint = a.add("ROUND-BASE-10-D49", V::new(231., 5., -144.));
        let before = a.clone();
        let (moved, _, _) = a.align_rack(V::new(500., 500., 300.), &before).unwrap();
        assert!(moved >= 3);
        for id in [locked, anchor, hidden] {
            assert_eq!(a.get(id), before.get(id));
        }
        assert_eq!(a.get(rod).unwrap().pos, V::new(250., 250., -150.));
        assert_eq!(a.get(panel).unwrap().pos.x, 0.);
        assert!(a.get(panel).unwrap().pos.y > 500.);
        assert!(a.links.iter().any(|l| l.shaft == rod && l.joint == joint));
        assert!(a.valid());
    }
    #[test]
    fn rack_keeps_connections_groups_and_isolation() {
        let mut a = Assembly::demo();
        let id = a.add("PANEL-001", V::new(13., 23., 32.));
        a.get_mut(id).unwrap().group = Some(10);
        let visible = a.clone();
        a.add("SHAFT-10-500", V::new(14., 28., 197.));
        let before = a.clone();
        assert!(a.align_rack(V::splat(500.), &visible).is_err());
        assert_eq!(a, before);
    }
}
