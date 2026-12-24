use super::*;

impl MatePath {
    // Intersection with a movement axis. Projecting a 3-D correction directly
    // onto the handle can otherwise pull a hole away from its shaft.
    fn along(self, dir: V) -> Option<V> {
        let normal = dir - self.axis * dir.dot(self.axis);
        let shift = if normal.length_squared() < 1e-6 {
            dir * self.closest(V::ZERO).dot(dir)
        } else {
            dir * (self.center.dot(normal) / normal.length_squared())
        };
        (self.closest(shift).distance(shift) < EPS).then_some(shift)
    }
}

impl Assembly {
    /// Find one translation for the entire moving set. Internal ports never
    /// compete with external candidates, including when the cursor is on a panel.
    pub fn snap_selection(
        &mut self,
        ids: &[u32],
        axis: Option<V>,
        eye: V,
        scale: f32,
        visible: impl Fn(&Part) -> bool,
    ) -> usize {
        let moving: HashSet<_> = ids.iter().copied().collect();
        let parts: Vec<_> = self.parts.iter().filter(|p| visible(p)).collect();
        let shafts: Vec<_> = parts.iter().copied().filter(|p| p.def().rod()).collect();
        if shafts.is_empty() {
            return 0;
        }
        let score = |v: V| {
            if axis.is_some() {
                return (v.length() <= SNAP).then_some(v.length());
            }
            let depth = v.dot(eye);
            let plane = (v - eye * depth).length();
            (depth.abs() < 2000. && plane <= SNAP && plane * scale <= 16.)
                .then_some(plane * scale + 0.003 * depth.abs())
        };
        let occupied: HashSet<_> = self.links.iter().map(|l| (l.joint, l.port)).collect();
        let connected: HashSet<_> = self.links.iter().map(|l| (l.joint, l.shaft)).collect();
        let mut pairs = vec![];
        for j in parts {
            let joint_moves = moving.contains(&j.id);
            for s in shafts
                .iter()
                .filter(|s| moving.contains(&s.id) != joint_moves)
            {
                if connected.contains(&(j.id, s.id)) {
                    continue;
                }
                for port in j.port_ids() {
                    if occupied.contains(&(j.id, port)) {
                        continue;
                    }
                    let Some(mut path) = mate_path(j, port, s) else {
                        continue;
                    };
                    let link = Link {
                        joint: j.id,
                        shaft: s.id,
                        port,
                    };
                    if !joint_moves {
                        path.center = -path.center;
                    }
                    let shift = match axis {
                        Some(dir) => {
                            let Some(v) = path.along(dir) else { continue };
                            v
                        }
                        None => path.projected(eye),
                    };
                    if let Some(cost) = score(shift) {
                        pairs.push((cost, shift, path, link));
                    }
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Limit the number of trials for dense pegboards. Parallel ports on
        // different members often give exactly the same correction.
        let mut trials = Vec::new();
        for (_, shift, _, _) in &pairs {
            if trials.iter().all(|v: &V| v.distance(*shift) > EPS * 0.25) {
                trials.push(*shift);
                if trials.len() == 32 {
                    break;
                }
            }
        }
        if axis.is_none() {
            // Two perpendicular shafts can require sliding along the first
            // shaft before the second one seats.
            for (_, base, path, primary) in pairs.iter().take(12) {
                if path.axis == V::ZERO {
                    continue;
                }
                for (_, _, other, l) in pairs.iter().take(12) {
                    if primary.conflict(l) {
                        continue;
                    }
                    let relative = MatePath {
                        center: other.center - *base,
                        ..*other
                    };
                    if let Some(extra) = relative.along(path.axis) {
                        let v = *base + extra;
                        if path.closest(v).distance(v) < EPS
                            && trials.iter().all(|w| w.distance(v) > EPS * 0.25)
                        {
                            trials.push(v);
                        }
                    }
                }
            }
        }
        let mut best: Option<(f32, V, Vec<Link>)> = None;
        for shift in trials {
            let Some(cost) = score(shift) else { continue };
            let mut matches = vec![];
            for (_, _, path, l) in &pairs {
                if path.closest(shift).distance(shift) < EPS
                    && !matches.iter().any(|other| l.conflict(other))
                {
                    matches.push(l.clone());
                }
            }
            if !matches.is_empty()
                && best.as_ref().is_none_or(|(prev, _, links)| {
                    matches.len() > links.len() || (matches.len() == links.len() && cost < *prev)
                })
            {
                best = Some((cost, shift, matches));
            }
        }
        let Some((_, shift, matches)) = best else {
            return 0;
        };
        let mut next = self.clone();
        if !next.transform(ids, shift, Quat::IDENTITY, 1.)
            || next.links != self.links
            || matches.iter().any(|l| !next.aligned(l))
        {
            return 0;
        }
        let count = matches.len();
        next.links.extend(matches);
        next.clean_unresolved();
        *self = next;
        count
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Unit {
    Group(u32),
    Part(u32),
}
fn unit(p: &Part) -> Unit {
    p.group.map_or(Unit::Part(p.id), Unit::Group)
}

impl Assembly {
    // Include the whole group even when selection came from a filtered list.
    pub fn move_set(&self, ids: &[u32], linked: bool) -> Vec<u32> {
        if !linked && ids.len() == 1 && self.get(ids[0]).is_some_and(|p| p.group.is_none()) {
            return ids.to_vec();
        }
        let mut selected = std::collections::BTreeSet::from_iter(ids.iter().copied());
        let mut visited = HashSet::new();
        loop {
            let count = selected.len();
            let groups: HashSet<_> = self
                .parts
                .iter()
                .filter(|p| selected.contains(&p.id))
                .filter_map(|p| p.group)
                .collect();
            selected.extend(
                self.parts
                    .iter()
                    .filter(|p| p.group.is_some_and(|g| groups.contains(&g)))
                    .map(|p| p.id),
            );
            if !linked {
                break;
            }
            for id in selected.clone() {
                if !visited.contains(&id) {
                    let connected = self.connected(id);
                    visited.extend(connected.iter().copied());
                    selected.extend(connected);
                }
            }
            if count == selected.len() {
                break;
            }
        }
        selected.into_iter().collect()
    }

    pub fn align_selection(
        &mut self,
        ids: &[u32],
        axis: usize,
        edge: usize,
    ) -> Result<(), &'static str> {
        let invalid = tr!(
            "请选择两个或更多零件或编组",
            "Select two or more parts or groups"
        );
        let reference = unit(self.get(*ids.last().ok_or(invalid)?).ok_or(invalid)?);
        let units = ids
            .iter()
            .map(|&id| self.get(id).map(unit).ok_or(invalid))
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        if units.len() < 2 || axis > 2 || edge > 2 {
            return Err(invalid);
        }
        let plane = |key| {
            let (min, max) = self.filtered_extents(|p| unit(p) == key);
            [min[axis], (min[axis] + max[axis]) * 0.5, max[axis]][edge]
        };
        let target = plane(reference);
        let mut next = self.clone();
        for key in units {
            if key == reference {
                continue;
            }
            let delta = target - plane(key);
            if delta.abs() < 0.0001 {
                continue;
            }
            for part in next.parts.iter_mut().filter(|p| unit(p) == key) {
                if part.locked {
                    return Err(tr!("请先解锁要移动的零件", "Unlock moving parts first"));
                }
                part.pos[axis] += delta;
            }
        }
        next.prune();
        if !next.valid() {
            return Err(tr!("位置超出范围，未对齐", "Position out of range"));
        }
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ROD: &str = "SHAFT-10-500";
    const STOP: &str = "LIMITER-D10-B10-OD30";

    #[test]
    fn group_snap_seats_multiple_shafts_without_moving_the_targets() {
        let mut a = Assembly::default();
        let mut ids = vec![];
        for x in [-60., 60.] {
            let s = a.add(ROD, V::new(x + 5., 0., 110.));
            let c = a.add(STOP, V::new(x + 5., 75., 110.));
            a.solve(c, &[s], SNAP).unwrap();
            ids.extend([s, c]);
        }
        for &id in &ids {
            a.get_mut(id).unwrap().group = Some(1);
        }
        for x in [-60., 60., 63.] {
            let target = a.add(STOP, V::new(x, -100., 0.));
            a.get_mut(target).unwrap().locked = true;
        }
        let original = a.clone();
        assert_eq!(a.snap_selection(&ids, None, V::Z, 1., |_| true), 2);
        assert_eq!(a.links.len(), 4);
        assert!(a.links.starts_with(&original.links));
        for &id in &ids {
            assert_eq!(
                a.get(id).unwrap().pos - original.get(id).unwrap().pos,
                V::new(-5., 0., -110.)
            );
        }
        assert_eq!(&a.parts[4..], &original.parts[4..]);
        assert!(a.valid());
        let project = crate::model::Project::free(a);
        assert_eq!(
            crate::model::decode(&crate::model::encode(&project)).unwrap(),
            project
        );
    }

    #[test]
    fn moving_socket_respects_axis_visibility_and_occupied_ports() {
        let mut a = Assembly::default();
        let corner = a.add("CORNER-3-10", V::X * 4.);
        let post = a.add(ROD, V::X * 4.);
        a.solve(corner, &[post], SNAP).unwrap();
        let rail = a.add(ROD, -V::X * 260.);
        a.get_mut(rail).unwrap().rot.z = 90.;
        let ids = [corner, post];
        let before = a.clone();
        assert_eq!(a.snap_selection(&ids, Some(V::Y), V::Z, 1., |_| true), 0);
        assert_eq!(a.snap_selection(&ids, None, V::Z, 1., |p| p.id != rail), 0);
        assert_eq!(a.snap_selection(&ids, None, V::Z, 6., |_| true), 0);
        assert_eq!(before, a);
        assert_eq!(a.snap_selection(&ids, Some(V::X), V::Z, 1., |_| true), 1);
        assert!(a.get(post).unwrap().pos.length() < EPS);
        assert_eq!(a.links.len(), 2);
        a.add(ROD, V::X);
        assert_eq!(a.snap_selection(&ids, None, V::Z, 1., |_| true), 0);
        assert!(a.valid());
    }

    #[test]
    fn grouped_panel_holes_find_posts_without_changing_internal_offsets() {
        let mut scene = Assembly::default();
        let p = scene.add("PANEL-001", V::ZERO);
        let first = scene.add(ROD, -V::X * 100.);
        let other = scene.add(ROD, V::X * 100.);
        assert!(scene.drill_boards(&[(p, first), (p, other)], 0.5));
        let extra = scene.add(STOP, V::Y * 60.);
        let ids = [p, extra];
        for id in ids {
            scene.get_mut(id).unwrap().group = Some(1);
        }
        assert!(scene.transform(&ids, V::new(5., 0., 4.), Quat::IDENTITY, 1.));
        assert!(scene.links.is_empty());
        assert_eq!(scene.snap_selection(&ids, None, V::Z, 1., |_| true), 2);
        assert!(scene.get(p).unwrap().pos.length() < EPS);
        assert_eq!(scene.get(extra).unwrap().pos, V::Y * 60.);
        assert!(scene.unresolved.is_empty() && scene.valid());
    }

    #[test]
    fn linked_drag_includes_groups_on_both_sides() {
        let mut a = Assembly::default();
        let rod = a.add(ROD, V::ZERO);
        let stop = a.add(STOP, V::ZERO);
        a.solve(stop, &[rod], SNAP).unwrap();
        a.add("PANEL-001", V::X * 400.);
        a.add("PANEL-001", -V::X * 400.);
        for (p, g) in a.parts.iter_mut().zip([1, 2, 1, 2]) {
            p.group = Some(g);
        }
        assert_eq!(a.move_set(&[3], false), vec![1, 3]);
        assert_eq!(a.move_set(&[3], true), vec![1, 2, 3, 4]);
    }

    #[test]
    fn align_mesh_bounds_on_all_axes_with_rigid_groups_and_locked_reference() {
        let mut original = Assembly::default();
        let s = original.add(ROD, V::new(-55., -12., 30.));
        let c = original.add(STOP, V::new(-55., -240., 30.));
        original.solve(c, &[s], SNAP).unwrap();
        original.get_mut(s).unwrap().group = Some(8);
        original.get_mut(c).unwrap().group = Some(8);
        let q = original.add("CORNER-3-10", V::new(0., -130., 60.));
        original.get_mut(q).unwrap().rot.y = 45.;
        let panel = original.add("PANEL-001", V::new(300., 400., 500.));
        original.get_mut(panel).unwrap().locked = true;
        for axis in 0..3 {
            for edge in 0..3 {
                let mut a = original.clone();
                a.align_selection(&[s, c, q, panel], axis, edge).unwrap();
                assert_eq!(a.get(panel), original.get(panel));
                assert_eq!(a.links, original.links);
                assert!(
                    (a.get(s).unwrap().pos - a.get(c).unwrap().pos).abs_diff_eq(V::Y * 228., 0.001)
                );
                let measure = |(lo, hi): (V, V)| [lo, (lo + hi) * 0.5, hi][edge][axis];
                for id in [s, q] {
                    let x = measure(a.filtered_extents(|p| unit(p) == unit(a.get(id).unwrap())));
                    let y = measure(a.filtered_extents(|p| p.id == panel));
                    assert!((x - y).abs() < 0.001);
                }
            }
        }
        let mut a = original.clone();
        assert!(a.align_selection(&[panel, q, s], 0, 0).is_err());
        assert!(a.align_selection(&[s, c], 1, 2).is_err());
        assert_eq!(a, original);
    }
}
