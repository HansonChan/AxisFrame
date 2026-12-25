// Render catalogue images once from the same triangles as the workspace.
// A small software depth buffer avoids allocating a Metal surface per SKU.
use super::*;
use eframe::egui::{Color32, ColorImage};
pub fn thumbnail(sku: &str) -> ColorImage {
    let mut p = Part::new(1, sku, V::ZERO);
    if p.def().rod() {
        p.size.y = 96.;
    }
    part_image(&p)
}
pub fn part_image(part: &Part) -> ColorImage {
    let mut a = Assembly::default();
    let mut p = part.clone();
    p.pos = V::ZERO;
    p.rot = V::ZERO;
    if p.def().rod() {
        p.rot.z = -90.;
    }
    a.parts.push(p);
    assembly_image(&a, 336, 204)
}
pub fn assembly_image(a: &Assembly, w: usize, h: usize) -> ColorImage {
    render(
        free_mesh(a, None),
        w,
        h,
        V::new(-0.64, 0.51, 1.).normalize(),
    )
}
pub fn render(verts: Vec<Vertex>, w: usize, h: usize, eye: V) -> ColorImage {
    render_oriented(
        verts,
        w,
        h,
        eye,
        V::Y.cross(eye).try_normalize().unwrap_or(V::X),
    )
}
pub fn render_oriented(mut verts: Vec<Vertex>, w: usize, h: usize, eye: V, right: V) -> ColorImage {
    if verts.is_empty() {
        return ColorImage::filled([w, h], Color32::TRANSPARENT);
    }
    let up = eye.cross(right);
    let map = |v: V| V::new(v.dot(right), -v.dot(up), v.dot(eye));
    let mut lo = V::splat(f32::MAX);
    let mut hi = -lo;
    for v in &mut verts {
        let p = map(v.pos.into());
        lo = lo.min(p);
        hi = hi.max(p);
        v.pos = p.into();
    }
    let span = hi - lo;
    let scale = ((w - 20) as f32 / span.x).min((h - 17) as f32 / span.y);
    let mut img = ColorImage::filled([w, h], Color32::TRANSPARENT);
    let mut z = vec![f32::NEG_INFINITY; w * h];
    for tri in verts.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| {
            (V::from(tri[k].pos) - (lo + hi) * 0.5) * scale
                + V::new(w as f32 * 0.5, h as f32 * 0.5, 0.)
        });
        let u = (b - a).truncate();
        let v = (c - a).truncate();
        let det = u.perp_dot(v);
        if det.abs() < 1e-5 {
            continue;
        }
        let l = a.min(b).min(c);
        let h = a.max(b).max(c);
        for y in l.y as usize..=h.y as usize {
            for x in l.x as usize..=h.x as usize {
                let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let i = d.perp_dot(v) / det;
                let j = u.perp_dot(d) / det;
                let k = 1. - i - j;
                if i.min(j).min(k) < -0.00001 {
                    continue;
                }
                let t = k * a.z + i * b.z + j * c.z;
                let idx = x + y * w;
                if t < z[idx] {
                    continue;
                }
                z[idx] = t;
                let n = (V::from(tri[0].norm) * k
                    + V::from(tri[1].norm) * i
                    + V::from(tri[2].norm) * j)
                    .normalize_or_zero();
                let reflect = 2. * eye.dot(n) * n - eye;
                let l = 0.38
                    + 0.44 * n.y
                    + 0.24 * n.z
                    + 0.12 * n.x
                    + 0.36 * (reflect.x * 7. + reflect.y * 5.).cos().max(0.).powi(6);
                let [r, g, b, kind] = tri[0].paint;
                let c = V::new(r, g, b)
                    * if kind == 2. {
                        0.75 + n.y * 0.25
                    } else {
                        l.clamp(0.19, 1.1)
                    };
                img.pixels[idx] =
                    Color32::from_rgb((255. * c.x) as u8, (255. * c.y) as u8, (255. * c.z) as u8);
            }
        }
    }
    img
}
