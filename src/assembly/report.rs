use super::*;
use glam::Vec2;

#[derive(Clone)]
pub struct Report {
    pub mass: f32,
    pub approximated: Vec<String>,
    pub reactions: Vec<(String, f32)>,
    pub materials: [f32; 3],
    pub deficient: Vec<String>,
    pub disconnected: bool,
    pub center: V,
    pub margin: Option<f32>,
    pub unsupported: Vec<String>,
}

// Counterclockwise convex hull of projected mesh vertices in the floor contact band.
fn margin(mut points: Vec<Vec2>, center: Vec2) -> Option<f32> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let mut hull = Vec::<Vec2>::new();
    for _ in 0..2 {
        let start = hull.len();
        for &p in &points {
            while hull.len() >= start + 2 {
                let b = hull[hull.len() - 1];
                let a = hull[hull.len() - 2];
                if (b - a).perp_dot(p - b) > 0. {
                    break;
                }
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
        points.reverse();
    }
    if hull.len() < 3 {
        return None;
    }
    (0..hull.len())
        .map(|i| {
            let a = hull[i];
            (hull[(i + 1) % hull.len()] - a)
                .normalize()
                .perp_dot(center - a)
        })
        .reduce(f32::min)
}
impl Assembly {
    pub fn report(&self) -> Report {
        let mut mass = 0.;
        let mut materials = [0.; 3];
        let mut center = V::ZERO;
        let mut grounded = HashSet::new();
        let mut points = vec![];
        let floor = self.extents(false).0.y;
        let mut approximated = vec![];
        let mut forces = BTreeMap::new();
        let mut boxes = vec![];
        for p in &self.parts {
            let weight = p.mass();
            let mid = if let Some((_, c)) = p.volume_center() {
                c
            } else {
                if p.mesh_cut() || (!p.def().panel() && !p.def().rod()) {
                    approximated.push(p.label());
                }
                p.pos + p.q() * p.bounds().0
            };
            forces.insert(p.id, weight * 9.80665);
            mass += weight;
            materials[if !p.def().panel() {
                0
            } else if p.finish().style().2 == 7. {
                2
            } else {
                1
            }] += weight;
            center += mid * weight;
            let mut lo = V::splat(f32::MAX);
            let mut hi = -lo;
            for v in crate::scene::part_vertices(p.clone()) {
                let x = V::from(v.pos);
                lo = lo.min(x);
                hi = hi.max(x);
                if x.y - floor <= 0.05 {
                    grounded.insert(p.id);
                    points.push(Vec2::new(x.x, x.z));
                }
            }
            boxes.push((p, lo, hi));
        }
        center /= mass.max(0.001);
        let direct = grounded.clone();
        let mut edges = vec![];
        for l in &self.links {
            if !self.get(l.joint).unwrap().def().panel() {
                edges.extend([(l.joint, l.shaft), (l.shaft, l.joint)]);
            }
        }
        for s in &self.surfaces {
            if !s.pending
                && s.gap == 0.
                && let Some((n, d)) = s.measure(self)
                && d.abs() < EPS
                && n.y.abs() > 0.995
            {
                edges.push(if n.y > 0. {
                    (s.fixed, s.moving)
                } else {
                    (s.moving, s.fixed)
                });
            }
        }
        // Only a real underside contact supports a board. A shaft passing
        // through a hole or a coincident side wall alone is not a support.
        for &(panel, lo, hi) in &boxes {
            if !panel.def().panel() || (panel.q() * V::Y).y.abs() < 0.99999 {
                continue;
            }
            let face = if (panel.q() * V::Y).y > 0. { 2 } else { 3 };
            for &(bottom, blo, bhi) in &boxes {
                if bottom.id == panel.id
                    || (lo.y - bhi.y).abs() > EPS
                    || hi.x <= blo.x
                    || hi.z <= blo.z
                    || bhi.x <= lo.x
                    || bhi.z <= lo.z
                {
                    continue;
                }
                if contact::clearance(panel, bottom, face).is_some_and(|d| d.abs() < EPS) {
                    edges.push((bottom.id, panel.id));
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        let mut layers = vec![grounded.clone()];
        loop {
            let next: HashSet<_> = edges
                .iter()
                .filter_map(|(i, j)| (grounded.contains(i) && !grounded.contains(j)).then_some(*j))
                .collect();
            if next.is_empty() {
                break;
            }
            grounded.extend(&next);
            layers.push(next);
        }
        // Distribute only the supported self-weight over equally short paths.
        for i in (1..layers.len()).rev() {
            for id in &layers[i] {
                let parents: Vec<_> = edges
                    .iter()
                    .filter(|(p, c)| c == id && layers[i - 1].contains(p))
                    .collect();
                let load = forces[id] / parents.len() as f32;
                for (p, _) in parents {
                    *forces.get_mut(p).unwrap() += load;
                }
            }
        }
        let reactions = self
            .parts
            .iter()
            .filter(|p| direct.contains(&p.id))
            .map(|p| (p.label(), forces[&p.id]))
            .collect();
        let mut connected = HashSet::new();
        if let Some(p) = self.parts.first() {
            connected.insert(p.id);
        }
        loop {
            let count = connected.len();
            for (i, j) in edges
                .iter()
                .copied()
                .chain(self.links.iter().map(|l| (l.joint, l.shaft)))
                .chain(
                    self.surfaces
                        .iter()
                        .filter(|s| s.current(self))
                        .map(|s| (s.fixed, s.moving)),
                )
            {
                if connected.contains(&i) || connected.contains(&j) {
                    connected.extend([i, j]);
                }
            }
            if connected.len() == count {
                break;
            }
        }
        let disconnected = connected.len() != self.parts.len();
        let deficient = self
            .parts
            .iter()
            .filter(|p| {
                p.def().panel()
                    && !direct.contains(&p.id)
                    && edges
                        .iter()
                        .filter(|(i, j)| *j == p.id && grounded.contains(i))
                        .count()
                        < 2
            })
            .map(Part::label)
            .collect();
        let unsupported = self
            .parts
            .iter()
            .filter(|p| !grounded.contains(&p.id))
            .map(Part::label)
            .collect();
        Report {
            mass,
            approximated,
            reactions,
            materials,
            deficient,
            disconnected,
            center,
            margin: margin(points, Vec2::new(center.x, center.z)),
            unsupported,
        }
    }
    pub fn resize_all(&mut self, axis: usize, target: f32) -> Result<(), &'static str> {
        let (lo, hi) = self.extents(false);
        if self.parts.is_empty() || axis >= 3 || !target.is_finite() || target <= 0. {
            return Err(tr!("请填写有效尺寸", "Enter a valid size"));
        }
        let ids: Vec<_> = self.parts.iter().map(|p| p.id).collect();
        self.resize_selection(&ids, (hi - lo) * (target / (hi - lo)[axis]))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn support_and_dimensions() {
        let mut a = Assembly::default();
        let x = a.add("PANEL-001", V::ZERO);
        let y = a.add("PANEL-001", V::Y * 100.);
        assert_eq!(a.report().unsupported.len(), 1);
        a.set_surface(x, y, 0., Some((3, 2))).unwrap();
        let report = a.report();
        assert!(report.unsupported.is_empty() && report.margin.unwrap() > 150.);
        assert!((report.mass - 2. * 0.88 * 0.335 * 0.012 * 600.).abs() < 0.001);
        a.set_surface(x, y, 6., Some((3, 2))).unwrap();
        let floor = a.bounds().0.y;
        // Half of 30 mm would be less than the two 12 mm panels alone.
        let before = a.clone();
        assert!(a.resize_all(0, 440.).is_err());
        assert_eq!(a, before);
        a.resize_all(0, 1320.).unwrap();
        assert_eq!(floor, a.bounds().0.y);
        assert_eq!(a.parts[0].size.y, 12.);
        assert_eq!(a.surfaces[0].gap, 21.);
        assert!(a.surfaces[0].current(&a));
        a.parts[1].locked = true;
        let old = a.clone();
        assert!(a.resize_all(1, 91.).is_err());
        assert_eq!(a, old);
        a.parts[1].pos.x += 2000.;
        assert!(a.report().margin.unwrap() < 0.);
    }
}
#[cfg(test)]
#[test]
fn reactions_require_contact_and_balance() {
    let mut a = Assembly::default();
    for x in [-100., 100.] {
        let id = a.add("PANEL-001", V::X * x);
        a.get_mut(id).unwrap().size = V::new(75., 12., 120.);
    }
    a.add("PANEL-001", V::Y * 12.);
    let r = a.report();
    assert!(!r.disconnected && r.unsupported.is_empty() && r.deficient.is_empty());
    assert_eq!(r.reactions.len(), 2);
    assert!((r.reactions.iter().map(|x| x.1).sum::<f32>() - r.mass * 9.80665).abs() < 0.001);
    for y in [11., 13.] {
        a.parts[2].pos.y = y;
        assert_eq!(a.report().unsupported.len(), 1);
    }
}
#[cfg(test)]
#[test]
fn blind_volume_and_bias() {
    let mut p = Part::new(1, "PANEL-001", V::ZERO);
    p.size = V::new(100., 20., 100.);
    p.bores.push(Bore {
        id: 0,
        axis: 1,
        at: V::X * 20.,
        depth: 10.,
        diameter: 30.,
    });
    let (v, c) = p.volume_center().unwrap();
    assert!((v - 192931.).abs() < 50., "{v}");
    assert!(c.x < 0. && c.y < 0.);
}
