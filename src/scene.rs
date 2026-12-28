mod cut;
mod drill;
mod glb;
pub use glb::component_glb;
pub mod preview;
use crate::model::*;
use eframe::egui::{Pos2, Rect, Vec2 as Delta, vec2};
use glam::{Mat4, Vec2, Vec3 as V};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub pan: Delta,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: Self::ISO.0,
            tilt: Self::ISO.1,
            zoom: 1.,
            pan: Delta::ZERO,
        }
    }
}
pub struct View {
    // Focus and inverse viewing distance, only for photographic previews.
    pub perspective: Option<(V, f32)>,
    pub m: Mat4,
    pub eye: V,
    pub scale: f32,
    pub rect: Rect,
}
// Wrap after a full turn without stopping or reflecting at the poles.
pub fn orbit_angles(start: Delta, drag: Delta, reverse: bool, speed: Delta) -> Delta {
    let angles = start + (if reverse { drag } else { -drag }) * speed;
    vec2(angles.x % TAU, angles.y % TAU)
}

// Derive right from yaw, not world-up cross eye, which vanishes at a
// vertical view and reverses as soon as the camera passes over the top.
pub fn orbit_basis(yaw: f32, tilt: f32) -> (V, V) {
    let (s, c) = yaw.sin_cos();
    let (v, t) = tilt.sin_cos();
    (V::new(s * t, v, c * t), V::new(c, 0., -s))
}

impl Camera {
    // Look along (1, 1, 1). Elevation = asin(1 / sqrt(3)), so all axes
    // foreshorten equally and the two ground axes appear at ±30 degrees.
    pub const ISO: (f32, f32) = (std::f32::consts::FRAC_PI_4, 0.615_479_7);

    pub fn orbit(self, drag: Delta, reverse: bool) -> Self {
        let angles = orbit_angles(vec2(self.yaw, self.tilt), drag, reverse, vec2(0.008, 0.007));
        Self {
            yaw: angles.x,
            tilt: angles.y,
            ..self
        }
    }

    // Snap only at the end of a hand orbit, retaining the chosen elevation.
    pub fn align_near_axis(&mut self) {
        let quarter = std::f32::consts::FRAC_PI_2;
        let goal = (self.yaw / quarter).round() * quarter;
        if (self.yaw - goal).abs() < 1.0_f32.to_radians() {
            self.yaw = goal;
        }
    }
    pub fn can_drag_layer(self) -> bool {
        self.tilt.cos().abs() > 0.09
    }

    pub fn aligned(self, yaw: f32, tilt: f32) -> bool {
        (self.tilt - tilt).cos() > 0.999_999_5 && (self.yaw - yaw).cos() > 0.999_999_5
    }

    pub fn view(self, r: Rect, p: &Project) -> View {
        let (eye, right) = orbit_basis(self.yaw, self.tilt);
        let up = eye.cross(right);
        let size = V::new(p.width as f32, p.height as f32, p.depth as f32);
        let w = right.abs().dot(size);
        let h = up.abs().dot(size);
        let scale =
            ((r.width() - 132.).max(80.) / w).min((r.height() - 172.).max(100.) / h) * self.zoom;
        let center =
            V::Y * (p.height as f32 * 0.5) + (up * self.pan.y - right * self.pan.x) / scale;
        let (x, y) = (r.width() * 0.5 / scale, r.height() * 0.5 / scale);
        let m = Mat4::orthographic_rh(-x, x, -y, y, 1., 50000.)
            * Mat4::look_at_rh(center + eye * 20000., center, up);
        View {
            perspective: None,
            m,
            eye,
            scale,
            rect: r,
        }
    }
}
impl View {
    pub fn project(&self, p: V) -> Pos2 {
        let q = self.m.project_point3(p);
        self.rect.center() + vec2(q.x * self.rect.width(), -q.y * self.rect.height()) * 0.5
    }
    pub fn pick(&self, p: &Project, pos: Pos2) -> Option<usize> {
        let d = (pos - self.rect.center()) / self.rect.size() * 2.;
        let origin = self.m.inverse().transform_point3(V::new(d.x, -d.y, 0.));
        let dir = -self.eye;
        let mut nearest = f32::MAX;
        let mut hit = None;
        for (i, y) in p.levels.iter().enumerate() {
            let a = V::new(0., *y as f32, 0.);
            let b = V::new(p.width as f32, p.thickness as f32, p.depth as f32) * 0.5;
            let mut near = 0f32;
            let mut far = f32::MAX;
            for k in 0..3 {
                let u = a[k] - origin[k];
                if dir[k].abs() < 1e-6 {
                    if u.abs() > b[k] {
                        far = -1.;
                    }
                    continue;
                }
                let lo = (u - b[k]) / dir[k];
                let hi = (u + b[k]) / dir[k];
                near = near.max(lo.min(hi));
                far = far.min(lo.max(hi));
            }
            if near <= far && near < nearest {
                nearest = near;
                hit = Some(i)
            }
        }
        hit
    }
}
#[derive(bytemuck::Pod, bytemuck::Zeroable, Clone, Copy)]
#[repr(C)]
pub struct Vertex {
    pub(crate) pos: [f32; 3],
    pub(crate) norm: [f32; 3],
    paint: [f32; 4],
}
type Color = [f32; 4];
struct Mesh(Vec<Vertex>);
impl Mesh {
    fn tri(&mut self, a: V, b: V, c: V, n: V, color: Color) {
        for v in [a, b, c] {
            self.0.push(Vertex {
                pos: v.to_array(),
                norm: n.to_array(),
                paint: color,
            });
        }
    }
    fn quad(&mut self, p: [V; 4], n: V, color: Color) {
        self.tri(p[0], p[1], p[2], n, color);
        self.tri(p[2], p[3], p[0], n, color)
    }
    // Lathed parts with smooth radial normals and chamfered ends.
    fn cyl(&mut self, base: V, r: f32, h: f32, color: Color) {
        let b = (r * 0.12).min(h * 0.2);
        let top = base + V::Y * h;
        let rings = [(0., r - b), (b, r), (h - b, r), (h, r - b)];
        for i in 0..40 {
            let dir = |i: i32| {
                let a = i as f32 * TAU / 40.;
                V::new(a.cos(), 0., a.sin())
            };
            let u = dir(i);
            let v = dir(i + 1);
            self.tri(base, base + u * (r - b), base + v * (r - b), -V::Y, color);
            self.tri(top, top + v * (r - b), top + u * (r - b), V::Y, color);
            for w in rings.windows(2) {
                let (y1, r1) = w[0];
                let (y2, r2) = w[1];
                for (d, y, radius) in [
                    (u, y1, r1),
                    (v, y1, r1),
                    (v, y2, r2),
                    (v, y2, r2),
                    (u, y2, r2),
                    (u, y1, r1),
                ] {
                    let n = (d * (y2 - y1) + V::Y * (r1 - r2)).normalize();
                    self.0.push(Vertex {
                        pos: (base + V::Y * y + d * radius).to_array(),
                        norm: n.to_array(),
                        paint: color,
                    });
                }
            }
        }
    }
    fn board(&mut self, p: &Project, y: f32, color: Color) {
        let (x, z, t) = (
            p.width as f32 * 0.5,
            p.depth as f32 * 0.5,
            p.thickness as f32 * 0.5,
        );
        let mut outline = vec![];
        for i in 0..4 {
            let a = i as f32 * PI * 0.5;
            let center = Vec2::from_angle(a + PI * 0.25).signum() * Vec2::new(x - 14., z - 14.);
            for j in 0..=8 {
                outline.push((center, Vec2::from_angle(a + j as f32 * PI / 16.)));
            }
        }
        for i in 0..outline.len() {
            let point = |k: usize, h: f32, bevel: f32| {
                let (o, d) = outline[k % outline.len()];
                let q = o + d * (14. - bevel);
                V::new(q.x, y + h, q.y)
            };
            let a = point(i, -t + 1.5, 0.);
            let b = point(i + 1, -t + 1.5, 0.);
            let n = (b - a).cross(V::Y).normalize() * -1.;
            self.quad(
                [a, b, point(i + 1, t - 1.5, 0.), point(i, t - 1.5, 0.)],
                n,
                color,
            );
            for s in [-1., 1.] {
                let l = point(i, s * t, 1.5);
                let r = point(i + 1, s * t, 1.5);
                self.tri(l, r, V::Y * (y + s * t), V::Y * s, color);
                self.quad(
                    [
                        l,
                        r,
                        point(i + 1, s * (t - 1.5), 0.),
                        point(i, s * (t - 1.5), 0.),
                    ],
                    (n + V::Y * s).normalize(),
                    color,
                );
            }
        }
    }
}
pub fn mesh(p: &Project, selected: Option<usize>, glass: &mut Vec<ClearPanel>) -> Vec<Vertex> {
    if let Some(a) = &p.assembly {
        return assembly_batches(a, selected, glass);
    }
    let mut m = Mesh(vec![]);
    let gray = [0.24, 0.27, 0.31, 0.];
    let steel = [0.83, 0.86, 0.9, 1.];
    let dark = [0.31, 0.34, 0.39, 1.];
    let h = p.height as f32;
    let r = p.diameter as f32 * 0.5;
    let g = 24000.;
    m.quad(
        [
            V::new(-g, 0., -g),
            V::new(g, 0., -g),
            V::new(g, 0., g),
            V::new(-g, 0., g),
        ],
        V::Y,
        [0., 0., 0., 3.],
    );
    for sx in [-1., 1.] {
        for sz in [-1., 1.] {
            let o = V::new(
                sx * (p.width as f32 * 0.5 - 36.),
                0.,
                sz * (p.depth as f32 * 0.5 - 36.),
            );
            m.cyl(o, r + 7., 8., gray);
            m.cyl(o + V::Y * 8., r, h - 12., steel);
            m.cyl(o + V::Y * (h - 4.), r + 0.6, 4., dark);
            for y in &p.levels {
                for sign in [-1., 1.] {
                    let base = o + V::Y * (*y as f32 + sign * (p.thickness as f32 * 0.5 + 7.));
                    m.cyl(base - V::Y * 7., r + 6., 14., dark);
                    m.cyl(base - V::Y * 5.5, r + 6.2, 11., [0.54, 0.58, 0.62, 1.]);
                }
            }
        }
    }
    let [a, b, c] = p.finish.rgb().map(|v| v as f32 / 255.);
    for (i, y) in p.levels.iter().enumerate() {
        let start = m.0.len() as u32;
        let kind = p.finish.material().style().2;
        let selected_kind = if p.finish.acrylic() { 8. } else { kind + 4. };
        m.board(
            p,
            *y as f32,
            [
                a,
                b,
                c,
                if selected == Some(i) {
                    selected_kind
                } else {
                    kind
                },
            ],
        );
        if p.finish.acrylic() {
            glass.push(ClearPanel {
                center: V::Y * (*y as f32),
                range: start..m.0.len() as u32,
            });
        }
    }
    m.0
}
use crate::assembly::{Assembly, Part};
impl Camera {
    pub fn assembly_view(self, r: Rect, focus: V, span: f32) -> View {
        let (eye, right) = orbit_basis(self.yaw, self.tilt);
        let up = eye.cross(right);
        let scale = ((r.width() - 100.)
            .max(140.)
            .min((r.height() - 192.).max(140.))
            / span.max(60.))
            * self.zoom;
        let center = focus + (up * self.pan.y - right * self.pan.x) / scale;
        let (x, y) = (r.width() / scale * 0.5, r.height() / scale * 0.5);
        // Center the depth range on the model. A distant artificial eye
        // would lose precision on small parts at high zoom.
        let m = Mat4::orthographic_rh(-x, x, -y, y, -85000., 85000.)
            * Mat4::look_to_rh(center, -eye, up);
        View {
            perspective: None,
            m,
            eye,
            scale,
            rect: r,
        }
    }
}
impl View {
    pub fn eye_at(&self, p: V) -> V {
        self.perspective.map_or(self.eye, |(center, k)| {
            (self.eye - (p - center) * k).normalize()
        })
    }
    pub fn scale_at(&self, p: V) -> f32 {
        self.scale / self.m.row(3).dot(p.extend(1.)).max(0.01)
    }
    pub fn motion(&self, d: Delta) -> V {
        let center = self.perspective.map_or(V::ZERO, |v| v.0);
        let clip = self.m * center.extend(1.);
        let axis = |i| {
            (self.m.row(i) - self.m.row(3) * clip[i])
                .truncate()
                .normalize()
        };
        (axis(0) * d.x - axis(1) * d.y) / self.scale
    }
    fn ray(&self, pos: Pos2) -> (V, V) {
        let n = (pos - self.rect.center()) / self.rect.size() * 2.;
        let start = self.m.inverse().project_point3(V::new(n.x, -n.y, 0.));
        (start, -self.eye_at(start))
    }
    pub fn on_plane(&self, pos: Pos2, anchor: V) -> V {
        if self.perspective.is_none() {
            return anchor + self.motion(pos - self.project(anchor));
        }
        let (start, ray) = self.ray(pos);
        let dot = ray.dot(self.eye);
        if dot.abs() < 1e-5 {
            return anchor;
        }
        start + ray * ((anchor - start).dot(self.eye) / dot)
    }
    // Local derivative and change in homogeneous depth per millimetre.
    pub fn projected_axis(&self, anchor: V, axis: V) -> (Delta, f32) {
        let p = self.m * anchor.extend(1.);
        let v = self.m * axis.extend(0.);
        let slope = v.w / p.w;
        let q = (v - p * slope) / p.w;
        (vec2(q.x, -q.y) * self.rect.size() * 0.5, slope)
    }
    pub fn axis_motion(&self, anchor: V, axis: V, delta: Delta) -> f32 {
        let (q, slope) = self.projected_axis(anchor, axis);
        let shift = delta.dot(q) / q.length_sq().max(1e-8);
        shift / (1. - shift * slope).max(0.05)
    }
    pub fn hit(&self, a: &Assembly, pos: Pos2) -> Option<u32> {
        self.hit_point(a, pos).map(|(id, _)| id)
    }
    pub fn hit_point(&self, a: &Assembly, pos: Pos2) -> Option<(u32, V)> {
        let (start, ray) = self.ray(pos);
        let mut nearest = f32::MAX;
        let mut hit = None;
        for p in &a.parts {
            let (mid, mut half) = p.bounds();
            let q = p.q().inverse();
            let origin = q * (start - p.pos) - mid;
            let dir = q * ray;
            if p.bores.is_empty() && p.def().family != "pegboard-600" {
                half = half.max(V::splat((4. / self.scale_at(p.pos)).min(12.)));
            }
            let mut near = 0f32;
            let mut far = f32::MAX;
            for k in 0..3 {
                if dir[k].abs() < 1e-6 {
                    if origin[k].abs() > half[k] {
                        far = -1.;
                    }
                    continue;
                }
                let l = (-half[k] - origin[k]) / dir[k];
                let h = (half[k] - origin[k]) / dir[k];
                near = near.max(l.min(h));
                far = far.min(l.max(h));
            }
            if near <= far
                && near < nearest
                && (p.def().class() == 2
                    || p.mesh_cut()
                    || p.body.is_some()
                    || p.basis != glam::Mat3::IDENTITY)
            {
                if let Some(depth) =
                    crate::assembly::spatial::ray(p, start, ray).filter(|v| *v < nearest)
                {
                    nearest = depth;
                    hit = Some(p.id);
                }
                continue;
            }
            if near <= far && near < nearest && !drill::through(p, origin, dir, near, far) {
                nearest = near;
                hit = Some(p.id);
            }
        }
        hit.map(|id| (id, start + ray * nearest))
    }
}
// Split a pegboard into cells. Annular faces and the inside wall form a real through hole.
fn panels(m: &mut Mesh, p: &Part, color: Color) {
    if !p.bores.is_empty() && !p.mesh_cut() {
        drill::drilled(m, p, color);
        return;
    }
    let b = p.size * 0.5;
    for (axis, u, v) in [
        (V::X, V::Y * b.y, V::Z * b.z),
        (V::Z, V::X * b.x, V::Y * b.y),
        (V::Y, V::Z * b.z, V::X * b.x),
    ] {
        if axis == V::Y && p.def().family == "pegboard-600" {
            continue;
        }
        for s in [-1., 1.] {
            let c = axis * b * s;
            m.quad(
                [c - u - v, c + u - v, c + u + v, c - u + v],
                axis * s,
                color,
            );
        }
    }
    if p.def().family != "pegboard-600" {
        return;
    }
    let (cols, rows) = p.peg_grid();
    for x in 0..cols {
        for z in 0..rows {
            let center = p.peg_at(x * rows + z);
            let point = |j: i32| {
                let a = j as f32 * TAU / 12. + PI * 0.25;
                let d = V::new(a.cos(), 0., a.sin());
                let radius = p.grid.pitch * 0.5;
                let mut edge = d * radius / d.abs().max_element();
                if (x == 0 && edge.x < 0.) || (x + 1 == cols && edge.x > 0.) {
                    edge.x *= (b.x - center.x.abs()) / radius;
                }
                if (z == 0 && edge.z < 0.) || (z + 1 == rows && edge.z > 0.) {
                    edge.z *= (b.z - center.z.abs()) / radius;
                }
                (center + edge, center + d * (p.grid.diameter * 0.5))
            };
            for j in 0..12 {
                let (a, i) = point(j);
                let (c, k) = point(j + 1);
                let h = V::Y * b.y;
                for y in [-1., 1.] {
                    m.quad([a, i, k, c].map(|v| v + h * y), V::Y * y, color);
                }
                m.quad(
                    [i - h, k - h, k + h, i + h],
                    (center - i).normalize(),
                    color,
                );
            }
        }
    }
}
pub(crate) fn cuts_valid(p: &Part) -> bool {
    !p.mesh_cut() || part_vertices(p.clone()).len() > 3
}
pub(crate) fn part_vertices(p: Part) -> Vec<Vertex> {
    free_mesh(
        &Assembly {
            parts: vec![p],
            ..Default::default()
        },
        None,
    )
}
fn free_mesh(a: &Assembly, selected: Option<usize>) -> Vec<Vertex> {
    assembly_batches(a, selected, &mut Vec::new())
}
pub struct ClearPanel {
    pub center: V,
    pub range: std::ops::Range<u32>,
}
pub fn assembly_batches(
    a: &Assembly,
    selected: Option<usize>,
    glass: &mut Vec<ClearPanel>,
) -> Vec<Vertex> {
    let mut m = Mesh(vec![]);
    let clear = |p: &&Part| p.finish().style().2 == 7.;
    for p in a
        .parts
        .iter()
        .filter(|p| !clear(p))
        .chain(a.parts.iter().filter(clear))
    {
        let start = m.0.len();
        let d = p.def();
        let active = selected == Some(p.id as usize);
        let (_, [r, g, b], kind) = p.finish().style();
        let steel = [r, g, b, if active { 5. } else { kind }];
        if let Some(body) = &p.body {
            for t in body.vertices.chunks_exact(3) {
                m.tri(
                    t[0],
                    t[1],
                    t[2],
                    (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero(),
                    steel,
                );
            }
        } else if d.rod() {
            m.cyl(-V::Y * p.size.y * 0.5, p.size.x * 0.5, p.size.y, steel);
        } else if d.panel() {
            panels(
                &mut m,
                p,
                [
                    r,
                    g,
                    b,
                    if active {
                        if kind == 7. { 8. } else { 6. }
                    } else {
                        kind
                    },
                ],
            );
        } else {
            for (i, g) in d.chunks.iter().enumerate() {
                let q = p.joint_q(i);
                let color = if kind == 7. {
                    // The translucent source pose also covers rubber and bolts.
                    steel
                } else if g.group == "rubber" {
                    [0.19, 0.2, 0.23, 0.]
                } else if g.group == "dark-metal" {
                    [0.38, 0.4, 0.45, 1.]
                } else {
                    steel
                };
                for tri in g.vertices.chunks_exact(3) {
                    let [a, b, c] = [tri[0], tri[1], tri[2]].map(|v| q * v);
                    let n = (b - a).cross(c - a).normalize_or_zero();
                    m.tri(a, b, c, n, color)
                }
            }
        }
        let q = p.q();
        if p.mesh_cut() {
            let paint = m.0.get(start).map_or(steel, |v| v.paint);
            let result = cut::apply(&m.0[start..], p, paint);
            m.0.truncate(start);
            if let Some(tris) = result {
                m.0.extend(tris);
            }
        }
        if kind == 7. && m.0.len() > start {
            glass.push(ClearPanel {
                center: p.pos,
                range: start as u32..m.0.len() as u32,
            });
        }
        let linear = p.linear();
        let normals = linear.inverse().transpose();
        for v in &mut m.0[start..] {
            v.pos = (p.pos + q * (linear * V::from(v.pos))).into();
            v.norm = (q * (normals * V::from(v.norm)).normalize_or_zero()).into();
        }
    }
    if m.0.is_empty() {
        m.tri(V::ZERO, V::ZERO, V::ZERO, V::Y, [0.; 4]);
    }
    m.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picking() {
        let p = Project::default();
        let r = Rect::from_min_size(Pos2::ZERO, vec2(720., 720.));
        for yaw in [0., 0.7, 1.57, 3.1] {
            let v = Camera {
                yaw,
                ..Default::default()
            }
            .view(r, &p);
            for (i, y) in p.levels.iter().enumerate() {
                assert_eq!(v.pick(&p, v.project(V::Y * (*y as f32))), Some(i));
            }
            assert_eq!(v.pick(&p, r.min), None);
        }
        assert!(
            mesh(&p, None, &mut Vec::new())
                .iter()
                .all(|v| V::from(v.norm).is_normalized())
        );
    }
}

#[test]
fn shelf_material_batches() {
    for f in Finish::ALL {
        let p = &Project {
            finish: f,
            ..Default::default()
        };
        let mut glass = vec![];
        let vertices = mesh(p, Some(0), &mut glass);
        assert_eq!(glass.len(), if f.acrylic() { p.levels.len() } else { 0 });
        for (i, board) in glass.iter().enumerate() {
            let paint = vertices[board.range.start as usize].paint;
            assert_eq!(paint[3], if i == 0 { 8. } else { 7. });
            assert_eq!(&paint[..3], &f.material().style().1);
        }
    }
}

#[test]
fn rack_posts_keep_parallel_edges_across_orbit_and_zoom() {
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(560., 634.));
    let focus = V::new(30., 300., -60.);
    for (yaw, tilt) in [(0.08, 0.06), (0.57, 0.39), (-1.4, -0.7), (2.7, 1.22)] {
        for zoom in [0.4, 1., 3.8] {
            let cam = Camera {
                yaw,
                tilt,
                zoom,
                pan: vec2(25., -51.),
            };
            let v = cam.assembly_view(rect, focus, 900.);
            let edge = |start| v.project(start + V::Y * 500.) - v.project(start);
            let reference = edge(V::ZERO);
            for x in [-180., 180.] {
                for z in [-120., 120.] {
                    assert!((edge(V::new(x, 0., z)) - reference).length() < 0.01);
                }
            }
            for axis in [V::X, V::Y, V::Z] {
                let segment = |p| v.project(p + axis * 180.) - v.project(p);
                assert!(
                    (segment(focus + v.eye * 450.) - segment(focus - v.eye * 450.)).length() < 0.01
                );
            }
        }
    }
}

#[test]
fn isometric_axes_are_equal_and_separated_by_120_degrees() {
    for size in [vec2(500., 850.), vec2(1400., 680.)] {
        let r = Rect::from_min_size(Pos2::new(35., 71.), size);
        let camera = Camera::default();
        for v in [
            camera.assembly_view(r, V::ZERO, 720.),
            camera.view(r, &Project::default()),
        ] {
            let [x, y, z] =
                [V::X, V::Y, V::Z].map(|axis| v.project(axis * 100.) - v.project(V::ZERO));
            assert!(y.x.abs() < 0.001 && y.y < 0.);
            assert!((x.angle().to_degrees() - 30.).abs() < 0.01);
            assert!((z.angle().to_degrees() - 150.).abs() < 0.01);
            for (a, b) in [(x, y), (y, z), (z, x)] {
                assert!((a.length() - b.length()).abs() < 0.001);
                assert!((a.normalized().dot(b.normalized()) + 0.5).abs() < 0.0001);
            }
        }
    }
}

#[test]
fn vertical_orbit_keeps_screen_basis_and_shelf_bounds() {
    let r = Rect::from_min_size(Pos2::ZERO, vec2(900., 720.));
    let p = Project::default();
    for degrees in -360..=360 {
        let camera = Camera {
            tilt: (degrees as f32).to_radians(),
            ..Default::default()
        };
        let view = camera.view(r, &p);
        assert!(view.m.is_finite() && view.scale > 0.);
        let half = V::new(p.width as f32, p.height as f32, p.depth as f32) * 0.5;
        for x in [-half.x, half.x] {
            for y in [0., half.y * 2.] {
                for z in [-half.z, half.z] {
                    assert!(r.contains(view.project(V::new(x, y, z))));
                }
            }
        }
        if degrees % 180 == 0 {
            assert!(camera.can_drag_layer());
        } else if degrees % 90 == 0 {
            assert!(!camera.can_drag_layer());
        }
    }
}
