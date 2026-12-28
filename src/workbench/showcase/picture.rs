use super::*;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub(super) const FORMATS: [(&str, [u32; 2]); 4] = [
    ("3:4", [1440, 1920]),
    ("1:1", [1600, 1600]),
    ("9:16", [1080, 1920]),
    ("16:9", [1920, 1080]),
];

// Project once in output pixels. The viewport is a scaled copy of that composition.
impl Showcase {
    pub(super) fn size(&self) -> Vec2 {
        let [w, h] = FORMATS[self.format].1;
        vec2(w as f32, h as f32)
    }
    pub(super) fn view(&self) -> View {
        let size = self.size();
        let canvas = Rect::from_min_size(Pos2::ZERO, size);
        let (lo, hi) = self.limits;
        let focus = (lo + hi) * 0.5;
        let span = (hi - lo).length().max(60.);
        let mut cam = Camera {
            zoom: 1.,
            pan: Vec2::ZERO,
            ..self.cam
        };
        let unit = lens::project(cam, canvas, focus, span, self.natural);
        let bounds = if self.turntable {
            // Fit a cylinder around the full sweep. Keep that framing on pause/export.
            let d = hi - lo;
            let diameter = d.x.hypot(d.z);
            let (s, c) = cam.tilt.sin_cos();
            let height = d.y * c.abs() + diameter * s.abs();
            let margin = if self.natural {
                1. - 0.09 * diameter * c.abs() / span
            } else {
                1.
            };
            Rect::from_center_size(
                canvas.center(),
                vec2(diameter, height) * unit.scale / margin,
            )
        } else {
            self.scene
                .assembly
                .as_ref()
                .unwrap()
                .parts
                .iter()
                .fold(Rect::NOTHING, |r, p| r.union(handles::projected(&unit, p)))
        };
        // Reserve the taller two-line heading on square canvases and the
        // enlarged logo on wide ones. All dimensions are fractions of height.
        let stack = self.title_on && !self.title.trim().is_empty() && self.dims && size.x <= size.y;
        let top = if stack {
            0.185 + 0.085 * size.x / size.y
        } else if self.title_on || self.dims {
            0.215
        } else {
            0.14
        };
        let base = if size.x > size.y { 0.80 } else { 0.827 };
        let coverage = vec2(0.79, base - top);
        let fit = (coverage * size / bounds.size().max(Vec2::splat(0.001))).min_elem();
        let bottom = if self.has_floor() {
            base
        } else {
            (top + base) * 0.5 + bounds.height() * fit * 0.5 / size.y
        };
        let shift = size.y * (bottom - 0.5) - bounds.height() * 0.5 * fit;
        cam.zoom = fit * self.cam.zoom;
        cam.pan =
            (canvas.center() - bounds.center()) * cam.zoom + vec2(0., shift) + self.cam.pan * size;
        lens::frame(unit, cam.zoom, cam.pan)
    }
    fn has_floor(&self) -> bool {
        self.bg.is_some()
            && self.cam.tilt.cos() > 0.
            && self.cam.tilt.sin() >= 0.
            && self.cam.tilt.sin() < 0.94
    }
    fn shadows(&self, p: &Painter, r: Rect, view: &View) {
        if !self.has_floor() {
            return;
        }
        let (lo, hi) = self.limits;
        let center = (lo + hi) * 0.5;
        let k = r.width() / view.rect.width();
        let at = |world| r.min + view.project(world).to_vec2() * k;
        let floor = at(V::new(center.x, lo.y, center.z));
        let d = hi - lo;
        let scale = view.scale * k;
        let (s, c) = self.cam.yaw.sin_cos();
        let width = (d.x * c.abs() + d.z * s.abs()) * scale;
        let depth = (d.x * s.abs() + d.z * c.abs()) * scale * self.cam.tilt.sin().abs();
        ellipse(
            p,
            floor,
            vec2(width * 0.68, depth * 0.6 + width * 0.055),
            57,
        );
        for &(min, max) in &self.floor_parts {
            let foot = (min + max) * 0.5;
            let diameter =
                ((max.x - min.x).max(max.z - min.z) * view.scale_at(foot) * k).min(width * 0.28);
            ellipse(
                p,
                at(V::new(foot.x, lo.y, foot.z)),
                vec2(diameter * 1.15, diameter * 0.36),
                115,
            );
        }
    }
    pub(super) fn compose(
        &self,
        p: &Painter,
        r: Rect,
        v: &View,
        model: TextureId,
        bg: Option<TextureId>,
        logo: TextureId,
    ) {
        let p = &p.with_clip_rect(r.intersect(p.clip_rect()));
        if let (Some(id), Some(bg)) = (bg, self.bg.as_ref()) {
            let (lo, hi) = self.limits;
            let center = (lo + hi) * 0.5;
            let (s, c) = self.cam.yaw.sin_cos();
            let rear = self
                .floor_parts
                .iter()
                .map(|&(min, max)| {
                    let foot = (min + max) * 0.5;
                    let mut contact = V::new(foot.x, lo.y, foot.z);
                    if self.turntable {
                        // Keep the photo fixed for the full rotation, including pause and export.
                        let d = contact - center;
                        contact.x = center.x - s * d.x.hypot(d.z);
                        contact.z = center.z - c * d.x.hypot(d.z);
                    }
                    v.project(contact).y / v.rect.height()
                })
                .fold(1.0_f32, f32::min);
            let limit = if self.has_floor() && self.scene_id.is_some() {
                (rear - 0.045).clamp(0.43, 0.64)
            } else {
                0.64
            };
            let uv = backgrounds::floor_crop(r.size(), bg.size_vec2(), self.scene_id, limit);
            p.image(id, r, uv, WHITE);
        } else {
            p.rect_filled(r, 0, self.solid);
        }
        self.shadows(p, r, v);
        p.image(
            model,
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
        signature::heading(p, r, self);
        signature::paint(p, r, logo);
    }

    pub(super) fn draw(&mut self, app: &mut Studio, p: &Painter, r: Rect, dir: Option<&Path>) {
        let v = self.view();
        let gpu = &mut app.gpu;
        let flags = (gpu.wireframe, gpu.outlines);
        gpu.wireframe = false;
        gpu.outlines = false;
        let density = if dir.is_some() {
            1.
        } else {
            (r.width() * p.ctx().pixels_per_point() / self.size().x).min(1.5)
        };
        let tex = gpu.draw(&self.scene, None, &v, density, false, false);
        (gpu.wireframe, gpu.outlines) = flags;
        let bg = self.bg.as_ref().map(TextureHandle::id);
        let logo = app.bench.logo.id();
        self.compose(p, r, &v, tex, bg, logo);
        if let Some(dir) = dir {
            let result = gpu
                .postcard(
                    FORMATS[self.format].1,
                    bg,
                    logo,
                    |paint, area, part, back, mark| {
                        self.compose(paint, area, &v, part, back, mark);
                    },
                )
                .and_then(|image| save(dir, &image));
            self.last = Some(result);
            self.scroll_to_result = true;
            p.ctx().request_repaint();
        }
    }
}

fn ellipse(p: &Painter, center: Pos2, radii: Vec2, opacity: u8) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, Color32::from_black_alpha(opacity));
    for i in 0..32 {
        let pos = center + Vec2::angled(std::f32::consts::TAU * i as f32 / 32.) * radii;
        mesh.colored_vertex(pos, Color32::TRANSPARENT);
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 32);
    }
    p.add(Shape::mesh(mesh));
}

pub(super) fn destination(dir: &Path, extension: &str) -> Result<PathBuf, String> {
    if !dir.is_dir() {
        return Err(tr!("导出目录不可用", "Export folder unavailable").into());
    }
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    Ok(dir.join(format!("AxisFrame-{timestamp}.{extension}")))
}

fn save(dir: &Path, img: &image::RgbaImage) -> Result<PathBuf, String> {
    let path = destination(dir, "png")?;
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, img.width(), img.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(img))
        .map_err(|e| e.to_string())?;

    let mut file = fs::File::create_new(&path).map_err(|e| e.to_string())?;
    if let Err(err) = file.write_all(&bytes).and_then(|_| file.flush()) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(err.to_string());
    }
    Ok(path)
}
