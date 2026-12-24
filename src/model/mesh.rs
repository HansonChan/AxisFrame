// External references are deliberately never opened. Only static embedded triangles enter a project.
use crate::assembly::{Assembly, Body, Port};
use base64::Engine;
use glam::{Mat4, Vec3 as V};
use serde_json::Value;
use std::{fs, path::Path};
mod primitives;
pub(crate) use primitives::build as build_primitives;
const LIMIT: usize = 600_000;
fn invalid() -> String {
    tr!(
        "模型尺寸、实体或三角面数据无效",
        "Invalid model dimensions, solid or triangle data"
    )
    .into()
}
fn node(
    n: gltf::Node<'_>,
    parent: Mat4,
    blob: &[u8],
    out: &mut Vec<V>,
    depth: u32,
    budget: &mut usize,
) -> Result<(), String> {
    if depth > 64 || *budget == 0 || n.skin().is_some() {
        return Err(invalid());
    }
    *budget -= 1;
    let m = parent * Mat4::from_cols_array_2d(&n.transform().matrix());
    if let Some(mesh) = n.mesh() {
        for p in mesh.primitives() {
            if p.mode() != gltf::mesh::Mode::Triangles {
                return Err(tr!("只支持三角面模型", "Only triangle meshes are supported").into());
            }
            let reader =
                p.reader(|b| matches!(b.source(), gltf::buffer::Source::Bin).then_some(blob));
            let points = reader.read_positions().ok_or_else(invalid)?;
            if points.len() > LIMIT {
                return Err(invalid());
            }
            let pts: Vec<_> = points
                .map(|x| m.transform_point3(V::from(x)) * 1000.)
                .collect();
            let start = out.len();
            if let Some(accessor) = p.indices() {
                if accessor.count() > LIMIT - start {
                    return Err(invalid());
                }
                for i in reader.read_indices().ok_or_else(invalid)?.into_u32() {
                    out.push(*pts.get(i as usize).ok_or_else(invalid)?);
                }
            } else {
                out.extend(pts);
            }
            if out.len() > LIMIT || !out.len().is_multiple_of(3) {
                return Err(invalid());
            }
            if m.determinant() < 0. {
                for t in out[start..].chunks_exact_mut(3) {
                    t.swap(1, 2);
                }
            }
        }
    }
    for c in n.children() {
        node(c, m, blob, out, depth + 1, budget)?;
    }
    Ok(())
}
fn glb(data: &[u8]) -> Result<Vec<V>, String> {
    let g = gltf::Gltf::from_slice(data).map_err(|e| e.to_string())?;
    let blob = g.blob.as_deref().ok_or_else(invalid)?;
    let scene = g
        .default_scene()
        .or_else(|| g.scenes().next())
        .ok_or_else(invalid)?;
    let mut out = vec![];
    let mut budget = 8192;
    for n in scene.nodes() {
        node(n, Mat4::IDENTITY, blob, &mut out, 0, &mut budget)?;
    }
    Ok(out)
}
fn stl(data: &[u8]) -> Result<Vec<V>, String> {
    let mut out = vec![];
    if data.len() >= 84
        && u32::from_le_bytes(data[80..84].try_into().unwrap()) as usize * 50 + 84 == data.len()
    {
        for face in data[84..].chunks_exact(50) {
            for v in face[12..48].chunks_exact(12) {
                out.push(V::from_array(std::array::from_fn(|k| {
                    f32::from_le_bytes(v[k * 4..k * 4 + 4].try_into().unwrap())
                })));
            }
            if out.len() > LIMIT {
                return Err(invalid());
            }
        }
    } else {
        let text = std::str::from_utf8(data).map_err(|_| invalid())?;
        if !text.trim_start().starts_with("solid") {
            return Err(invalid());
        }
        for l in text.lines() {
            let mut fields = l.split_whitespace();
            if fields.next() != Some("vertex") {
                continue;
            }
            let mut number = || {
                fields
                    .next()
                    .and_then(|x| x.parse::<f32>().ok())
                    .ok_or_else(invalid)
            };
            out.push(V::new(number()?, number()?, number()?));
            if out.len() > LIMIT {
                return Err(invalid());
            }
        }
    }
    Ok(out)
}
fn body(
    name: &str,
    mut vertices: Vec<V>,
    mut ports: Vec<Port>,
    target: Option<V>,
) -> Result<Body, String> {
    if vertices.is_empty()
        || vertices.len() > LIMIT
        || !vertices.len().is_multiple_of(3)
        || vertices.iter().any(|v| !v.is_finite())
    {
        return Err(invalid());
    }
    let (lo, hi) = vertices
        .iter()
        .fold((V::splat(f32::MAX), V::splat(f32::MIN)), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        });
    let pivot = (lo + hi) * 0.5;
    let size = hi - lo;
    let final_size = target.unwrap_or(size);
    if size.min_element() < 0.00001
        || !final_size.is_finite()
        || final_size.min_element() < 0.01
        || final_size.max_element() > 6000.
    {
        return Err(invalid());
    }
    let ratio = final_size / size;
    for v in &mut vertices {
        *v = (*v - pivot) * ratio;
    }
    for p in &mut ports {
        p.at = (p.at - pivot) * ratio;
    }
    Ok(Body {
        name: name.chars().take(128).collect(),
        vertices,
        ports,
    })
}
pub fn read(path: &Path) -> Result<Assembly, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 64 * 1024 * 1024 {
        return Err(invalid());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let pts = std::panic::catch_unwind(|| {
        if bytes.starts_with(b"glTF") {
            glb(&bytes)
        } else {
            stl(&bytes)
        }
    })
    .map_err(|_| invalid())??;
    let mut a = Assembly::default();
    a.add("CUSTOM-MESH", V::ZERO);
    let p = &mut a.parts[0];
    p.body = Some(
        body(
            &path.file_stem().unwrap_or_default().to_string_lossy(),
            pts,
            vec![],
            None,
        )?
        .into(),
    );
    p.size = p.raw_bounds().1 * 2.;
    if !a.valid() {
        return Err(invalid());
    }
    Ok(a)
}
fn vec3(x: &Value) -> Option<V> {
    serde_json::from_value(x.clone()).ok()
}
pub fn legacy(lib: &Value) -> Result<Body, String> {
    std::panic::catch_unwind(|| {
        let g = &lib["geometry"];
        let vertices = if let Some((_, data)) = lib["modelAssetUrl"]
            .as_str()
            .filter(|u| u.starts_with("data:"))
            .and_then(|u| u.split_once(";base64,"))
        {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| invalid())?;
            if bytes.starts_with(b"glTF") {
                glb(&bytes)?
            } else {
                stl(&bytes)?
            }
        } else {
            primitives::build(lib)?
        };
        let mut ports = vec![];
        for p in g["ports"].as_array().into_iter().flatten() {
            let axis = vec3(&p["direction"])
                .unwrap_or(match p["axis"].as_str() {
                    Some("x") => V::X,
                    Some("z") => V::Z,
                    _ => V::Y,
                })
                .normalize_or_zero();
            ports.push(Port {
                id: p["id"].as_str().ok_or_else(invalid)?.into(),
                at: vec3(&p["position"]).ok_or_else(invalid)?,
                axis,
                dia: p["diameter"].as_f64().ok_or_else(invalid)? as f32,
                clearance: p["maximumClearanceMm"].as_f64().unwrap_or(2.) as f32,
            });
        }
        let d = &lib["dimensions"];
        let size = vec3(&serde_json::json!([d["width"], d["height"], d["length"]]));
        body(
            lib["name"]
                .as_str()
                .or_else(|| lib["model"].as_str())
                .unwrap_or("Mesh"),
            vertices,
            ports,
            size,
        )
    })
    .map_err(|_| invalid())?
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembly::{Bore, Part, spatial::ray};
    use crate::model::{Project, decode, encode};
    #[test]
    fn procedural_ports_and_csg() {
        let lib = serde_json::json!({"name":"fixture","dimensions":{"width":50,"height":20,"length":30},"geometry":{"primitives":[
 {"shape":"roundedBox","size":[5,2,3],"radius":0.1},{"shape":"cylinder","size":[1,4,1],"appearance":"cutout"}],
 "ports":[{"id":"bore","position":[0,0,0],"axis":"y","diameter":10}]}});
        let mut p = Part::new(1, "CUSTOM-MESH", V::ZERO);
        p.body = Some(legacy(&lib).unwrap().into());
        assert_eq!(p.port(0), (V::ZERO, V::Y));
        assert_eq!(ray(&p, V::Y * 30., -V::Y), None);
        assert!(ray(&p, V::Y * 30. + V::X * 12., -V::Y).is_some());
    }
    #[test]
    fn glb_drill_reopen() {
        let mut panel = Part::new(1, "PANEL-001", V::ZERO);
        panel.size = V::new(120., 20., 80.);
        let bytes = crate::scene::component_glb(&panel);
        let dir = std::env::temp_dir().join(format!("axisframe-{}-mesh.glb", std::process::id()));
        fs::write(&dir, &bytes).unwrap();
        let mut a = read(&dir).unwrap();
        fs::remove_file(dir).unwrap();
        let p = &mut a.parts[0];
        assert!(p.size.abs_diff_eq(panel.size, 0.001));
        p.bores.push(Bore {
            id: 2000,
            axis: 1,
            at: V::ZERO,
            diameter: 10.,
            depth: 0.,
        });
        assert!(crate::scene::cuts_valid(p));
        assert_eq!(ray(p, V::Y * 100., -V::Y), None);
        let glb_out = crate::scene::component_glb(p);
        assert!(glb(&glb_out).unwrap().len() > 36);
        let project = Project::free(a);
        assert_eq!(decode(&encode(&project)).unwrap(), project);
    }
}
#[cfg(test)]
#[test]
fn stl_binary_ascii_and_malformed() {
    let mut bin = vec![0u8; 134];
    bin[80] = 1;
    bin[108..112].copy_from_slice(&1f32.to_le_bytes());
    bin[124..128].copy_from_slice(&1f32.to_le_bytes());
    let ascii=b"solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid t";
    assert_eq!(stl(&bin).unwrap(), stl(ascii).unwrap());
    assert!(stl(&bin[..121]).is_err());
}
