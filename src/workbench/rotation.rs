use super::*;
use handles::project_axis;
use std::f32::consts::PI;

const RADIUS: f32 = 75.;
const STEPS: usize = 64;

/// Orthographic projection of a world-space circle onto a small gizmo facing
/// the camera at the selection pivot. The front half runs from +side to -side.
#[derive(Clone, Copy)]
pub(super) struct Ring {
    pub axis: usize,
    side: Vec2,
    front: Vec2,
}

impl Ring {
    fn new(v: &View, origin: V, axis: usize) -> Self {
        let normal = AXES[axis];
        let eye = v.eye_at(origin);
        let tangent = normal
            .cross(eye)
            .try_normalize()
            .unwrap_or(AXES[(axis + 1) % 3]);
        let side = project_axis(v, origin, tangent).normalized() * RADIUS;
        let front = vec2(-side.y, side.x) * normal.dot(eye);
        Self { axis, side, front }
    }

    fn at(self, t: f32) -> Vec2 {
        let (sin, cos) = t.sin_cos();
        self.side * cos + self.front * sin
    }

    fn arc(self, near: bool) -> impl Iterator<Item = Vec2> {
        (0..=STEPS)
            .map(move |i| self.at(i as f32 * PI / STEPS as f32 * if near { 1. } else { -1. }))
    }

    /// Use the same polyline for hit testing and drawing, including edge-on views.
    fn distance(self, point: Vec2, near: bool) -> f32 {
        let mut prev = self.side;
        let mut best = f32::INFINITY;
        for next in self.arc(near).skip(1) {
            let d = next - prev;
            let t = ((point - prev).dot(d) / d.length_sq().max(1e-8)).clamp(0., 1.);
            best = best.min((point - prev - d * t).length_sq());
            prev = next;
        }
        best.sqrt()
    }

    pub fn pick(v: &View, origin: V, point: Vec2, preferred: usize) -> Option<Self> {
        if point.length() < 9. || point.length() > RADIUS + 8. {
            return None;
        }
        (0..3)
            .map(|axis| Self::new(v, origin, axis))
            .filter_map(|ring| {
                let near = ring.distance(point, true);
                let far = ring.distance(point, false);
                // Resolve intersections in favour of the selected axis, then the visible arc.
                let score = near.min(far + 0.5) - if ring.axis == preferred { 1. } else { 0. };
                (near.min(far) <= 8.).then_some((score, ring))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, ring)| ring)
    }

    fn radians(self, from: Vec2, to: Vec2) -> f32 {
        // A circle viewed along its plane collapses to a line. In that case
        // follow the tangent on its front side instead of dividing by zero.
        if self.front.length() < RADIUS * 0.12 {
            return (to - from).dot(self.side) / self.side.length_sq();
        }
        let angle = |p: Vec2| {
            (-p.dot(self.front) / self.front.length_sq())
                .atan2(p.dot(self.side) / self.side.length_sq())
        };
        angle(to) - angle(from)
    }

    pub fn paint(v: &View, origin: V, painter: &Painter, selected: usize, hot: Option<usize>) {
        let center = v.project(origin);
        let active = hot.unwrap_or(selected);
        let rings = [1, 2, 0].map(|n| Self::new(v, origin, (active + n) % 3));
        for near in [false, true] {
            for ring in rings {
                let axis = ring.axis;
                let color = COLORS[axis];
                let width = if hot == Some(axis) {
                    4.
                } else if active == axis {
                    3.
                } else {
                    2.4
                };
                let arc: Vec<_> = ring.arc(near).map(|p| center + p).collect();
                let outline = Color32::from_black_alpha(if near { 125 } else { 55 });
                painter.add(Shape::line(arc.clone(), Stroke::new(width + 1.6, outline)));
                let tint = if near {
                    color
                } else {
                    color.gamma_multiply(0.55)
                };
                painter.add(Shape::line(arc, Stroke::new(width, tint)));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Spin {
    Ring(Ring),
    Body(usize),
}

impl Spin {
    pub fn axis(self) -> usize {
        match self {
            Self::Ring(r) => r.axis,
            Self::Body(axis) => axis,
        }
    }

    pub fn degrees(self, from: Vec2, to: Vec2) -> (f32, bool) {
        let raw = if (to - from).length() <= 2. {
            0.
        } else if let Self::Ring(ring) = self {
            ring.radians(from, to).to_degrees()
        } else if from.length() < 8. {
            (to - from).x
        } else {
            (from.angle() - to.angle()).to_degrees()
        };
        let deg = (raw + 180.).rem_euclid(360.) - 180.;
        let nearest = (deg / 45.).round() * 45.;
        if (nearest - deg).abs() <= 3. {
            (nearest, true)
        } else {
            (deg, false)
        }
    }

    pub fn dial(self, p: &Painter, center: Pos2, from: Pos2, to: Pos2) {
        let (deg, snapped) = self.degrees(from - center, to - center);
        let color = COLORS[self.axis()];
        let accent = if snapped {
            Color32::from_rgb(246, 200, 73)
        } else {
            color
        };
        let radius = (p.clip_rect().size().min_elem() / 3.48).clamp(0., 108.);
        if radius > RADIUS + 10. {
            p.circle_stroke(center, radius, Stroke::new(1.5, color));
            for i in 0..72 {
                let dir = Vec2::angled(-(i as f32 * 5.).to_radians());
                let length = if i % 9 == 0 {
                    12.
                } else if i % 3 == 0 {
                    7.
                } else {
                    4.
                };
                p.line_segment(
                    [center + dir * (radius - length), center + dir * radius],
                    Stroke::new(1.2, color),
                );
                if i % 9 == 0 {
                    let pos = center + dir * (radius + 16.);
                    let label =
                        p.layout_no_wrap(format!("{}°", i * 5), FontId::proportional(11.), WHITE);
                    let chip = Rect::from_center_size(pos, label.size() + vec2(6., 2.));
                    p.rect_filled(chip, 4, INK.gamma_multiply(0.78));
                    p.galley(pos - label.size() * 0.5, label, WHITE);
                }
            }
            let tip = center + Vec2::angled(-deg.to_radians()) * (radius - 9.);
            p.line_segment([center, tip], Stroke::new(2., accent));
            p.circle(tip, 4., accent, Stroke::new(1., INK));
        }
        let axis = ["X", "Y", "Z"][self.axis()];
        let angle = deg.rem_euclid(360.);
        let label = if snapped {
            tr_format!(
                "{axis}  {angle:.1}° · 已吸附",
                "{axis}  {angle:.1}° · Snapped"
            )
        } else {
            format!("{axis}  {angle:.1}°")
        };
        tag(p, center, &label, accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    #[test]
    fn rings_match_world_rotation_on_both_sides_and_at_different_zooms() {
        for (yaw, tilt) in [(0.65, 0.49), (-2.5, -0.57)] {
            for zoom in [0.35, 2.5] {
                let view = Camera {
                    perspective: false,
                    yaw,
                    tilt,
                    zoom,
                    ..Default::default()
                }
                .assembly_view(
                    Rect::from_min_size(Pos2::ZERO, vec2(900., 740.)),
                    V::ZERO,
                    500.,
                );
                for (axis, normal) in AXES.into_iter().enumerate() {
                    let ring = Ring::new(&view, V::ZERO, axis);
                    let point = (AXES[(axis + 1) % 3] + AXES[(axis + 2) % 3] * 0.7).normalize();
                    let project =
                        |q| project_axis(&view, V::ZERO, q) * (RADIUS / (100. * view.scale));
                    let start = project(point);
                    assert!(ring.distance(start, true).min(ring.distance(start, false)) < 0.1);
                    for (angle, expected, snap) in [
                        (43.0_f32, 45., true),
                        (-68., -68., false),
                        (92., 90., true),
                        (-135., -135., true),
                    ] {
                        let end =
                            project(Quat::from_axis_angle(normal, angle.to_radians()) * point);
                        let (actual, snapped) = Spin::Ring(ring).degrees(start, end);
                        assert!(
                            (actual - expected).abs() < 0.01,
                            "axis {axis} angle {actual}"
                        );
                        assert_eq!(snap, snapped);
                    }
                }
            }
        }
    }

    #[test]
    fn edge_on_rings_use_the_front_tangent_and_crossings_respect_axis_selection() {
        let view = Camera {
            yaw: 0.,
            tilt: 0.,
            ..Default::default()
        }
        .assembly_view(
            Rect::from_min_size(Pos2::ZERO, vec2(900., 740.)),
            V::ZERO,
            500.,
        );
        for (axis, dir) in [(0, Vec2::Y), (1, Vec2::X)] {
            let start = dir * 35.;
            let r = Ring::pick(&view, V::ZERO, start, 2).unwrap();
            assert_eq!(r.axis, axis);
            assert_eq!(Spin::Ring(r).degrees(start, start + dir * 59.), (45., true));
            for preferred in [axis, 2] {
                assert_eq!(
                    Ring::pick(&view, V::ZERO, dir * RADIUS, preferred)
                        .unwrap()
                        .axis,
                    preferred
                );
            }
        }
        assert!(Ring::pick(&view, V::ZERO, vec2(25., 25.), 0).is_none());
    }
}
