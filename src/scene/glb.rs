use super::*;
use serde_json::json;

// Write the same triangles as the viewport, in glTF metres and local part coordinates.
pub fn component_glb(p: &Part) -> Vec<u8> {
    let mut local = p.clone();
    local.pos = V::ZERO;
    local.rot = V::ZERO;
    let vertices = part_vertices(local);
    let mut bin = Vec::<u8>::new();
    let (mut min, mut max) = (V::splat(f32::MAX), V::splat(f32::MIN));
    for tri in vertices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| V::from(tri[i].pos));
        let normal = (b - a).cross(c - a);
        if normal.length_squared() < 1e-14 {
            continue;
        }
        let order = if normal.dot(V::from(tri[0].norm)) < 0. {
            [0, 2, 1]
        } else {
            [0, 1, 2]
        };
        for i in order {
            let v = tri[i];
            let pos = V::from(v.pos) * 0.001;
            min = min.min(pos);
            max = max.max(pos);
            for n in pos
                .to_array()
                .into_iter()
                .chain(v.norm)
                .chain(v.paint[..3].iter().copied())
            {
                bin.extend(n.to_le_bytes());
            }
        }
    }
    let count = bin.len() / 36;
    let transparent = p.finish().style().2 == 7.;
    let doc = json!({
        "asset":{"version":"2.0","generator":"AxisFrame 2.0"},
        "scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"name":p.label()}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"COLOR_0":2},"material":0}]}],
        "materials":[{"doubleSided":true,"alphaMode":if transparent{"BLEND"}else{"OPAQUE"},"pbrMetallicRoughness":{"baseColorFactor":[1,1,1,if transparent{0.66}else{1.}],"metallicFactor":if p.def().panel(){0.}else{0.65},"roughnessFactor":0.52}}],
        "buffers":[{"byteLength":bin.len()}],
        "bufferViews":[{"buffer":0,"byteLength":bin.len(),"byteStride":36,"target":34962}],
        "accessors":[
          {"bufferView":0,"componentType":5126,"count":count,"type":"VEC3","min":min.to_array(),"max":max.to_array()},
          {"bufferView":0,"byteOffset":12,"componentType":5126,"count":count,"type":"VEC3"},
          {"bufferView":0,"byteOffset":24,"componentType":5126,"count":count,"type":"VEC3"}]
    });
    let mut header = serde_json::to_vec(&doc).unwrap();
    header.resize(header.len().next_multiple_of(4), b' ');
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend(((28 + header.len() + bin.len()) as u32).to_le_bytes());
    for (tag, data) in [(b"JSON", header), (b"BIN\0", bin)] {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(tag);
        out.extend(data);
    }
    out
}
