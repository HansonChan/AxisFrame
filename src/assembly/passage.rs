// The render mesh approximates cylinders with polygons. A shaft and a matching
// bore can therefore have intersecting triangles even at a perfect fit.
// Use the actual bore definition for diagnostics, independently of saved links.
use super::*;
use glam::Mat3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    Solid,
    CheckHole,
    NeedsHole,
}

struct Shaft {
    center: V,
    half: V,
    x: V,
    z: V,
}
impl Shaft {
    fn in_frame(s: &Part, origin: V, inverse: Mat3) -> Self {
        let m = inverse * Mat3::from_quat(s.q()) * s.linear();
        let radius = s.def().diameter() * 0.5;
        Self {
            center: inverse * (s.pos - origin),
            half: m.y_axis * (s.size.y * 0.5),
            x: m.x_axis * radius,
            z: m.z_axis * radius,
        }
    }
    // Largest radius of the transformed section, including shear.
    fn radius(&self, normal: V) -> f32 {
        let project = |v: V| v - self.half * (v.dot(normal) / self.half.dot(normal));
        let (x, z) = (project(self.x), project(self.z));
        let (a, b, c) = (x.length_squared(), x.dot(z), z.length_squared());
        ((a + c + (a - c).hypot(2. * b)) * 0.5).sqrt()
    }
    fn through(&self, center: V, axis: V, span: f32, diameter: f32) -> bool {
        let dir = self.half.normalize();
        if dir.cross(axis).length() > 0.0001 {
            return false;
        }
        let delta = self.center - center;
        let slope = dir / dir.dot(axis);
        let offset = delta - slope * delta.dot(axis);
        // Account for any remaining angular drift across the host.
        let runout = (slope - axis) * span;
        let eccentricity = (offset - runout).length().max((offset + runout).length());
        eccentricity + self.radius(axis) <= diameter * 0.5 + 0.001
    }
}

impl Part {
    fn admits(&self, s: &Part) -> bool {
        let inverse = self.linear().inverse() * Mat3::from_quat(self.q().inverse());
        let local = Shaft::in_frame(s, self.pos, inverse);
        let (mid, half) = self.raw_bounds();
        if !self.def().stem() {
            for (i, port) in self.ports().iter().enumerate() {
                let rotation = self.joint_q(i);
                let center = rotation * port.at;
                let axis = rotation * port.axis;
                // Do not exempt shafts extending past a blind socket's floor.
                if self.def().socket(i)
                    && (local.center - center).dot(axis) - local.half.dot(axis).abs() < -0.001
                {
                    continue;
                }
                if local.through(
                    center,
                    axis,
                    axis.abs().dot(half) + (mid - center).dot(axis).abs(),
                    port.dia,
                ) {
                    return true;
                }
            }
        }
        if self.def().family == "pegboard-600"
            && (0..self.peg_count())
                .any(|i| local.through(self.peg_at(i), V::Y, half.y, self.grid.diameter))
        {
            return true;
        }
        self.bores.iter().filter(|b| b.depth == 0.).any(|b| {
            if self.round_bores {
                let (at, axis) = self.port(b.id);
                Shaft::in_frame(s, at, Mat3::IDENTITY).through(
                    V::ZERO,
                    axis,
                    self.bounds().1.length(),
                    b.diameter * self.scale,
                )
            } else {
                local.through(mid + b.at, V::AXES[b.axis], half[b.axis], b.diameter)
            }
        })
    }

    // Shared by "From shafts" and the overlap report. Test both ends of
    // the finite rod in the board's coordinate system before offering a cut.
    pub fn projected_bore(&self, s: &Part, k: usize) -> Option<Bore> {
        if !self.def().shelf_board() || !s.def().rod() || self.id == s.id || k >= 3 {
            return None;
        }
        let (mid, half) = self.raw_bounds();
        let inverse = self.linear().inverse() * Mat3::from_quat(self.q().inverse());
        let local = Shaft::in_frame(s, self.pos, inverse);
        let axis = V::AXES[k];
        if local.half.normalize().cross(axis).length() > 0.0001 {
            return None;
        }
        let rel = local.center - mid;
        if rel[k].abs() + half[k] > local.half[k].abs() + 0.001 {
            return None;
        }
        let mut at = rel - local.half * (rel[k] / local.half[k]);
        at[k] = 0.;
        let radius = if self.round_bores {
            Shaft::in_frame(s, self.pos, Mat3::IDENTITY).radius(self.axis(k)) / self.scale
        } else {
            local.radius(axis)
        };
        let id = (self.first_hole()..self.first_hole() + MAX_BORES)
            .find(|id| !self.bores.iter().any(|b| b.id == *id))?;
        let hole = Bore {
            id,
            axis: k,
            at,
            diameter: 2. * radius,
            depth: 0.,
        };
        if self
            .bores
            .iter()
            .any(|b| b.axis == k && b.at.distance(at) < radius + b.diameter * 0.5 + 0.01)
        {
            return None;
        }
        if self.def().family == "pegboard-600"
            && k == 1
            && (0..self.peg_count())
                .any(|i| self.peg_at(i).distance(at) < radius + self.grid.diameter * 0.5 + 0.01)
        {
            return None;
        }
        let mut next = self.clone();
        next.bores.push(hole.clone());
        (next.bores_valid() && crate::scene::cuts_valid(&next) && next.admits(s)).then_some(hole)
    }
}

impl Overlap {
    pub fn between(a: &Part, b: &Part) -> Option<Self> {
        let (s, p) = match (a.def().rod(), b.def().rod()) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return spatial::distance(a, b).clash.then_some(Self::Solid),
        };
        if p.admits(s) {
            return None;
        }
        if !spatial::distance(a, b).clash {
            return None;
        }
        if p.def().panel() && p.projected_bore(s, 1).is_some() {
            return Some(Self::NeedsHole);
        }
        if p.def().panel() || (!p.def().stem() && !p.ports().is_empty()) || !p.bores.is_empty() {
            return Some(Self::CheckHole);
        }
        Some(Self::Solid)
    }
}

impl Assembly {
    pub fn clashes(&self) -> Vec<(u32, u32, Overlap)> {
        let mut result = vec![];
        let boxes: Vec<_> = self.parts.iter().map(Part::aabb).collect();
        for (i, a) in self.parts.iter().enumerate() {
            let (lo, hi) = boxes[i];
            for (j, b) in self.parts[..i].iter().enumerate() {
                let (l, h) = boxes[j];
                if (hi.min(h) - lo.max(l)).min_element() <= 0.0001 {
                    continue;
                }
                if let Some(issue) = Overlap::between(a, b) {
                    let ids = if a.def().rod() && !b.def().rod() {
                        (b.id, a.id)
                    } else {
                        (a.id, b.id)
                    };
                    result.push((ids.0, ids.1, issue));
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn board(dia: f32) -> (Part, Part) {
        let mut p = Part::new(1, "PANEL-001", V::ZERO);
        if dia > 0. {
            p.bores.push(Bore {
                id: 0,
                axis: 1,
                at: V::ZERO,
                diameter: dia,
                depth: 0.,
            });
        }
        (p, Part::new(2, "SHAFT-10-500", V::ZERO))
    }
    #[test]
    fn through_holes_without_links_and_true_intersections() {
        let (mut p, mut s) = board(10.);
        s.rot.y = 17.;
        assert_eq!(Overlap::between(&p, &s), None);
        p.bores[0].diameter = 12.;
        s.pos.x = 0.85;
        assert_eq!(Overlap::between(&s, &p), None);
        s.pos.x = 1.6;
        assert_eq!(Overlap::between(&p, &s), Some(Overlap::CheckHole));
        s.pos = V::ZERO;
        p.bores[0].diameter = 8.;
        assert_eq!(Overlap::between(&p, &s), Some(Overlap::CheckHole));
        p.bores[0].diameter = 12.;
        p.bores[0].depth = 4.;
        assert_eq!(Overlap::between(&p, &s), Some(Overlap::CheckHole));
        let other = Part::new(3, "SHAFT-10-500", V::ZERO);
        assert_eq!(Overlap::between(&s, &other), Some(Overlap::Solid));
    }
    #[test]
    fn missing_holes_require_full_crossing_and_edge_clearance() {
        let (mut p, mut s) = board(0.);
        assert_eq!(Overlap::between(&s, &p), Some(Overlap::NeedsHole));
        s.pos.x = p.size.x / 2. - 6.;
        assert_eq!(Overlap::between(&s, &p), Some(Overlap::CheckHole));
        s.pos = V::Y * 250.;
        assert_eq!(Overlap::between(&s, &p), Some(Overlap::CheckHole));
        s.pos = V::ZERO;
        s.rot.x = 12.;
        assert_eq!(Overlap::between(&s, &p), Some(Overlap::CheckHole));
        p.rot.x = 12.;
        p.scale = 2.;
        let hole = p.projected_bore(&s, 1).unwrap();
        assert!((hole.diameter - 5.).abs() < 0.001);
        p.bores.push(hole);
        assert_eq!(Overlap::between(&s, &p), None);
        p.basis.x_axis *= 0.5;
        assert_eq!(Overlap::between(&s, &p), Some(Overlap::CheckHole));
        p.round_bores = true;
        assert_eq!(Overlap::between(&s, &p), None);
    }
    #[test]
    fn connectors_and_pegboard_respect_the_actual_bore() {
        let mut s = Part::new(2, "SHAFT-10-500", V::ZERO);
        for sku in [
            "LIMITER-D10-B10-OD30",
            "ROUND-BASE-10-D49",
            "EQUAL-CROSS-10-10",
            "PARA-10-10-C15",
            "SK10",
            "SHF10",
            "EQUAL-SWIVEL-10-10",
        ] {
            let p = Part::new(1, sku, V::ZERO);
            for i in p.port_ids() {
                let (at, axis) = p.port(i);
                s.pos = at;
                s.rot = if axis == V::Z { V::X * 90. } else { V::ZERO };
                assert!(p.admits(&s), "{sku} {i}");
                assert_eq!(Overlap::between(&s, &p), None);
            }
        }
        let p = Part::new(1, "LIMITER-D10-B10-OD30", V::ZERO);
        s.rot = V::ZERO;
        s.pos = V::X * 2.;
        assert_eq!(Overlap::between(&s, &p), Some(Overlap::CheckHole));
        let mut p = Part::new(1, "PEGBOARD-600-450-P25", V::ZERO);
        s.pos = p.peg_at(3);
        p.grid.diameter = 10.;
        assert!(p.admits(&s));
        p.grid.diameter = 6.;
        assert!(!p.admits(&s));
        assert!(p.projected_bore(&s, 1).is_none());
    }
    #[test]
    fn shelf_template_and_demo_passages() {
        for a in [
            Assembly::demo(),
            crate::model::Project::default()
                .as_assembly()
                .unwrap()
                .assembly
                .unwrap(),
        ] {
            for link in &a.links {
                let shaft = a.get(link.shaft).unwrap();
                let host = a.get(link.joint).unwrap();
                assert_eq!(Overlap::between(host, shaft), None, "{link:?}");
            }
        }
    }
    #[test]
    fn optional_recovery_scan_is_read_only() {
        let (Some(file), Some(log)) = (
            std::env::var_os("AXISFRAME_OVERLAP_SAMPLE"),
            std::env::var_os("AXISFRAME_SCAN_LOG"),
        ) else {
            return;
        };
        let data = std::fs::read_to_string(file).unwrap();
        let Some(a) = crate::model::decode(&data).unwrap().assembly else {
            return;
        };
        let original = a.clone();
        let mut previous = vec![];
        for (i, p) in a.parts.iter().enumerate() {
            for q in &a.parts[..i] {
                let (lo, hi) = p.aabb();
                let (l, h) = q.aabb();
                if (hi.min(h) - lo.max(l)).min_element() > 0.0001 && spatial::distance(p, q).clash {
                    previous.push((p.id, q.id));
                }
            }
        }
        let issues = a.clashes();
        assert_eq!(original, a);
        std::fs::write(
            log,
            format!(
                "parts={} links={}\noriginal={} {:?}\nnew={} {:?}\n",
                a.parts.len(),
                a.links.len(),
                previous.len(),
                previous,
                issues.len(),
                issues
            ),
        )
        .unwrap();
    }
}
