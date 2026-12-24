// Legacy BooleanComponentPrimitive. Three.js rotations use XYZ Euler angles in degrees.
use super::*;
use boolmesh::prelude::*;
use glam::{EulerRot, Quat};
fn solid(p: &Value, ring: &Value) -> Result<Manifold, String> {
    let mut size = vec3(&p["size"]).ok_or_else(invalid)?;
    let center = vec3(&p["position"]).unwrap_or_default();
    let r = vec3(&p["rotation"]).unwrap_or_default() * std::f32::consts::PI / 180.;
    let rotation = Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
    if !size.is_finite() || size.min_element() <= 0. {
        return Err(invalid());
    }
    let make = |vs: Vec<V>| {
        let flat = vs
            .into_iter()
            .flat_map(|x| (center + rotation * x).as_dvec3().to_array())
            .collect::<Vec<_>>();
        Manifold::new(&flat, &(0..flat.len() / 3).collect::<Vec<_>>())
    };
    let cyl = |dim: V| {
        let mut verts = vec![];
        let point = |i: usize, y: f32| {
            let (s, c) = (((i % 48) as f32) * std::f32::consts::TAU / 48.).sin_cos();
            V::new(c, y, s) * dim * 0.5
        };
        for i in 0..48 {
            let [a, b, c, d] = [
                point(i, -1.),
                point(i, 1.),
                point(i + 1, 1.),
                point(i + 1, -1.),
            ];
            verts.extend([
                a,
                b,
                c,
                a,
                c,
                d,
                -V::Y * dim.y * 0.5,
                a,
                d,
                V::Y * dim.y * 0.5,
                c,
                b,
            ]);
        }
        make(verts)
    };
    match p["shape"].as_str() {
        Some("box" | "roundedBox") => {
            let radius = if p["shape"] == "roundedBox" {
                (p["radius"].as_f64().unwrap_or(0.08) as f32).clamp(0., size.min_element() * 0.4999)
            } else {
                0.
            };
            size *= 0.5;
            let inner = size - V::splat(radius);
            let mut verts = vec![];
            for k in 0..3 {
                let i = (k + 1) % 3;
                let j = (k + 2) % 3;
                let grid = |u: usize| {
                    let a = size[u];
                    let b = inner[u];
                    if radius > 0. {
                        vec![-a, -b - radius * 0.5, -b, b, b + radius * 0.5, a]
                    } else {
                        vec![-a, a]
                    }
                };
                for sign in [-1., 1.] {
                    let pt = |x: f32, y: f32| {
                        let mut d = V::ZERO;
                        d[k] = size[k] * sign;
                        d[i] = x;
                        d[j] = y;
                        let m = d.clamp(-inner, inner);
                        m + (d - m).normalize_or_zero() * radius
                    };
                    for x in grid(i).windows(2) {
                        for y in grid(j).windows(2) {
                            let a = pt(x[0], y[0]);
                            let b = pt(x[1], y[0]);
                            let c = pt(x[1], y[1]);
                            let d = pt(x[0], y[1]);
                            verts.extend(if sign > 0. {
                                [a, b, c, a, c, d]
                            } else {
                                [a, c, b, a, d, c]
                            });
                        }
                    }
                }
            }
            make(verts)
        }
        Some("cylinder") => cyl(size),
        Some("ring") => {
            let ratio = (ring["innerDiameter"].as_f64().unwrap_or(10.)
                / ring["outerDiameter"].as_f64().unwrap_or(25.)) as f32;
            if !(0.001..1.).contains(&ratio) {
                return Err(invalid());
            }
            compute_boolean(
                &cyl(size)?,
                &cyl(size * V::new(ratio, 1.2, ratio))?,
                OpType::Subtract,
            )
        }
        _ => Err(invalid()),
    }
}
pub(crate) fn build(lib: &Value) -> Result<Vec<V>, String> {
    let list = lib["geometry"]["primitives"]
        .as_array()
        .ok_or_else(invalid)?;
    if list.is_empty() || list.len() > 256 {
        return Err(invalid());
    }
    let mut groups = std::collections::BTreeMap::new();
    for p in list {
        groups
            .entry(p["booleanGroup"].as_str().unwrap_or(""))
            .or_insert_with(Vec::new)
            .push(p);
    }
    let mut vs = vec![];
    for (_, mut parts) in groups {
        let stage = |p: &&Value| match p["appearance"].as_str() {
            Some("cutout") => 1,
            Some("post-cutout") => 2,
            _ => 0,
        };
        parts.sort_by_key(stage);
        let mut shape = None;
        for p in parts {
            let b = solid(p, &lib["ringParameters"])?;
            let cut = stage(&p) == 1;
            let next = if let Some(a) = shape {
                compute_boolean(&a, &b, if cut { OpType::Subtract } else { OpType::Add })?
            } else if !cut {
                b
            } else {
                return Err(invalid());
            };
            if next.hs.len() > LIMIT || next.hs.is_empty() {
                return Err(invalid());
            }
            shape = Some(next);
        }
        let m = shape.ok_or_else(invalid)?;
        for h in &m.hs {
            let x = m.ps[h.tail];
            vs.push(V::new(x.x as f32, x.y as f32, x.z as f32));
        }
        if vs.len() > LIMIT {
            return Err(invalid());
        }
    }
    Ok(vs)
}
