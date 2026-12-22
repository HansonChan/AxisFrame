use super::*;
use crate::assembly::plane_axes;

// Split both faces at the same chords used to build the inside walls.
// Non-intersecting bores have a stable vertical order throughout a strip.
pub(super) fn drilled(m: &mut Mesh, p: &Part, color: Color) {
    let half = p.size * 0.5;
    for axis in 0..3 {
        let [u, v] = plane_axes(axis);
        let point = |x: f32, y: f32, s: f32| {
            V::AXES[u] * x + V::AXES[v] * y + V::AXES[axis] * s * half[axis]
        };
        let mut holes: Vec<_> = p.bores.iter().filter(|h| h.axis == axis).collect();
        holes.sort_by(|a, b| a.at[v].total_cmp(&b.at[v]));
        let mut cuts = vec![-half[u], half[u]];
        for h in &holes {
            for i in 0..=20 {
                cuts.push(h.at[u] + 0.5 * h.diameter * (PI * (i as f32) / 20.).cos());
            }
        }
        cuts.sort_by(f32::total_cmp);
        cuts.dedup();
        for strip in cuts.windows(2) {
            let (l, r) = (strip[0], strip[1]);
            let fill = |m: &mut Mesh, b: [f32; 2], t: [f32; 2]| {
                for s in [-1., 1.] {
                    m.quad(
                        [
                            point(l, b[0], s),
                            point(r, b[1], s),
                            point(r, t[1], s),
                            point(l, t[0], s),
                        ],
                        V::AXES[axis] * s,
                        color,
                    );
                }
            };
            let mut floor = [-half[v]; 2];
            for h in &holes {
                let radius = 0.5 * h.diameter;
                if l < h.at[u] - radius || r > h.at[u] + radius {
                    continue;
                }
                let rise = [l, r].map(|x| {
                    if x == h.at[u] - radius || x == h.at[u] + radius {
                        0.
                    } else {
                        (radius.powi(2) - (x - h.at[u]).powi(2)).max(0.).sqrt()
                    }
                });
                let bottom = rise.map(|d| h.at[v] - d);
                let top = rise.map(|d| h.at[v] + d);
                fill(m, floor, bottom);
                for boundary in [bottom, top] {
                    let a = point(l, boundary[0], 0.);
                    let b = point(r, boundary[1], 0.);
                    let depth = V::AXES[axis] * half[axis];
                    let n = (h.at - (a + b) * 0.5).normalize_or_zero();
                    m.quad([a - depth, b - depth, b + depth, a + depth], n, color);
                }
                floor = top;
            }
            fill(m, floor, [half[v]; 2]);
        }
    }
}

// A ray inside the same open cylinder at both panel faces passes through it.
pub(super) fn through(p: &Part, origin: V, dir: V, near: f32, far: f32) -> bool {
    if p.def().family == "pegboard-600" {
        // Both endpoints must lie inside the same dodecagonal aperture.
        let (cols, rows) = p.peg_grid();
        let local = |t: f32| p.linear().inverse() * (origin + dir * t);
        let index = |d: f32, count: usize| {
            (d / p.grid.pitch + (count - 1) as f32 * 0.5)
                .round()
                .clamp(0., (count - 1) as f32) as usize
        };
        let start = local(near);
        let c = p.peg_at(index(start.x, cols) * rows + index(start.z, rows));
        let r = p.grid.diameter * 0.5 * (PI / 12.).cos();
        return [near, far].into_iter().all(|t| {
            let d = local(t) - c;
            (0..6).all(|i| {
                let a = i as f32 * PI / 6.;
                (d.x * a.cos() + d.z * a.sin()).abs() < r
            })
        });
    }
    p.bores.iter().any(|h| {
        [near, far].iter().all(|t| {
            let mut d = (origin + dir * *t) * p.flip() / p.scale - h.at;
            d[h.axis] = 0.;
            d.length_squared() < (h.diameter * 0.5).powi(2)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembly::Bore;
    #[test]
    fn openings_hit_test_mesh_area_and_glb() {
        for k in 0..3 {
            let mut a = Assembly::default();
            let id = a.add("PANEL-001", V::ZERO);
            let p = a.get_mut(id).unwrap();
            p.bores.push(Bore {
                depth: 0.,
                id: 0,
                axis: k,
                at: V::ZERO,
                diameter: 6.,
            });
            let size = p.size;
            let glb = component_glb(p);
            assert_eq!(&glb[..4], b"glTF");
            let word = |i| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap()) as usize;
            assert_eq!(word(8), glb.len());
            let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + word(12)]).unwrap();
            assert_eq!(json["buffers"][0]["byteLength"], word(20 + word(12)));
            let mesh = free_mesh(&a, None);
            let mut area = 0.;
            for tri in mesh.chunks_exact(3) {
                if tri[0].norm[k] > 0.9999 {
                    let [x, y, z] = [0, 1, 2].map(|i| V::from(tri[i].pos));
                    area += (y - x).cross(z - x).length() * 0.5;
                }
            }
            let [u, v] = plane_axes(k);
            assert!((area - (size[u] * size[v] - PI * 9.)).abs() < 0.3, "{area}");
            let mut cam = Camera {
                yaw: 0.,
                tilt: 0.,
                ..Default::default()
            };
            if k == 0 {
                cam.yaw = PI / 2.;
            } else if k == 1 {
                cam.tilt = PI / 2.;
            }
            let view = cam.assembly_view(
                Rect::from_min_size(Pos2::ZERO, vec2(800., 700.)),
                V::ZERO,
                440.,
            );
            assert!(view.hit(&a, view.project(V::ZERO)).is_none());
            assert_eq!(view.hit(&a, view.project(V::AXES[u] * 45.)), Some(id));
        }
    }
}

#[cfg(test)]
#[test]
fn custom_grid_hit_and_contact_use_same_apertures() {
    let mut a = Assembly::default();
    let id = a.add("PEGBOARD-600-450-P25", V::ZERO);
    let p = a.get_mut(id).unwrap();
    p.size = V::new(240., 12., 240.);
    p.grid = crate::assembly::GridSpec {
        pitch: 80.,
        diameter: 60.,
        margin: 40.,
    };
    let ray = |d| through(p, V::new(d, 6., 0.), -V::Y, 0., 12.);
    assert!(ray(0.) && ray(75.) && !ray(38.));
    let ring = a.add("LIMITER-D10-B10-OD30", V::Y * 70.);
    assert!(a.set_surface(id, ring, 0., None).is_err());
    a.get_mut(id).unwrap().grid.diameter = 8.;
    a.set_surface(id, ring, 0., None).unwrap();
    assert!(a.surfaces[0].current(&a));
    assert!(a.valid());
    a.get_mut(id).unwrap().grid.pitch = 5.;
    assert!(!a.valid());
}
