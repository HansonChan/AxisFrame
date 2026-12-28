// Architectural (two-point) perspective for free orbit and preview. The vanishing
// points lie on the horizon; verticals stay vertical even with a pitched camera.
use super::*;
use glam::{Mat4, Vec4};

pub(super) fn project(cam: Camera, canvas: Rect, focus: V, span: f32, natural: bool) -> View {
    let mut view = Camera {
        zoom: 1.,
        pan: Vec2::ZERO,
        ..cam
    }
    .assembly_view(canvas, focus, span);
    if natural {
        // Camera is roughly six model diagonals away, independent of output size.
        // w decreases toward the viewer. Depth is centred in wgpu's [0,w] range.
        let horizontal = view.eye * V::new(1., 0., 1.);
        let relative = |v: V| v.extend(-v.dot(focus));
        let k = 0.18 / span;
        let w = Vec4::W - relative(horizontal) * k;
        let depth = w * 0.5 - relative(view.eye) * (0.60 / span);
        view.m = Mat4::from_cols(view.m.row(0), view.m.row(1), depth, w).transpose();
        view.perspective = Some((focus, k * horizontal.length_squared()));
    }
    view
}

// Pan and zoom after projection. Moving the composition must not change the lens.
pub(super) fn frame(mut view: View, zoom: f32, pan: Vec2) -> View {
    let delta = pan * vec2(2., -2.) / view.rect.size();
    view.m = Mat4::from_translation(V::new(delta.x, delta.y, 0.))
        * Mat4::from_scale(V::new(zoom, zoom, 1.))
        * view.m;
    view.scale *= zoom;
    view
}

impl Bench {
    pub(super) fn canvas_view(&self, cam: Camera, rect: Rect, a: &Assembly) -> View {
        if !self.natural
            || edit::VIEWS
                .iter()
                .any(|&(yaw, tilt)| cam.aligned(yaw, tilt))
        {
            return cam.assembly_view(rect, self.focus, self.span);
        }
        // Focusing on a small part must not place other parts behind the lens.
        // Keep the framing scale separate from the scene's safe depth range.
        let (lo, hi) = self.moving.as_ref().map_or(a, |d| &d.base).bounds();
        let span = self.span.max(
            (lo - self.focus)
                .abs()
                .max((hi - self.focus).abs())
                .length()
                * 1.4,
        );
        let unit = project(cam, rect, self.focus, span, true);
        frame(unit, cam.zoom * span.max(60.) / self.span.max(60.), cam.pan)
    }
}

#[test]
fn mild_perspective_keeps_verticals_and_correct_depth_order() {
    let focus = V::new(-310., 250., 150.);
    for (yaw, tilt) in [(0., 0.4), (1.57, 0.4), (-1.2, -0.35), (3.2, 0.85)] {
        let cam = Camera {
            yaw,
            tilt,
            ..Default::default()
        };
        let (eye, right) = orbit_basis(yaw, tilt);
        let ahead = (eye * V::new(1., 0., 1.)).normalize();
        for size in [vec2(670., 810.), vec2(1440., 1920.), vec2(1920., 1080.)] {
            let rect = Rect::from_min_size(pos2(21., 37.), size);
            for natural in [true, false] {
                let v = frame(
                    project(cam, rect, focus, 840., natural),
                    1.4,
                    vec2(41., -67.),
                );
                let width = |p| {
                    v.project(p + right * 150.)
                        .distance(v.project(p - right * 150.))
                };
                for y in [-170., 230.] {
                    let center = focus + V::Y * y;
                    let near = center + ahead * 300.;
                    let far = center - ahead * 300.;
                    let ratio = width(near) / width(far);
                    if natural {
                        assert!((1.07..1.15).contains(&ratio));
                    } else {
                        assert!((1. - ratio).abs() < 0.0001);
                    }
                    for point in [near, far] {
                        assert!(
                            (v.project(point).x - v.project(point + V::Y * 400.).x).abs() < 0.001
                        );
                        for dir in [V::X, V::Y, V::Z] {
                            let delta = v.project(point + dir * 84.) - v.project(point);
                            assert!((v.axis_motion(point, dir, delta) - 84.).abs() < 0.01);
                        }
                    }
                }
            }
        }
    }
}
