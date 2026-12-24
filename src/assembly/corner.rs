// FA 岩田 L 型三孔夹, https://item.taobao.com/item.htm?id=844464298790
// Dimensions in mm. The seller gives overall sizes and screw centres, not
// socket depths. Seat each horizontal rod at the face of the central block.
use super::*;
use serde_json::json;

const FAMILY: &str = "corner-3";
const SIZES: [(u8, u8, u8, u8); 9] = [
    // bore, arm length, section, set screw diameter
    (4, 25, 15, 4),
    (6, 25, 15, 4),
    (8, 25, 15, 4),
    (10, 30, 20, 4),
    (12, 30, 20, 4),
    (14, 40, 25, 5),
    (16, 40, 25, 5),
    (18, 45, 30, 5),
    (20, 45, 30, 5),
];

impl Def {
    pub fn corner(&self) -> bool {
        self.family == FAMILY
    }
    pub fn socket(&self, port: usize) -> bool {
        self.corner() && matches!(port, 1 | 2)
    }
    pub fn corner_alias(&self, query: &str) -> bool {
        self.corner()
            && [
                "转角连接件",
                "三通直角支架",
                "L型固定夹",
                "三孔夹",
                "90°",
                "3-WAY",
                "L形",
            ]
            .iter()
            .any(|alias| alias.contains(&query.to_uppercase()))
    }
    pub fn corner_spec(&self) -> String {
        let span = (self.max - self.min).round();
        let d = self.diameter();
        format!("Ø{d} · {} × {} × {} mm", span.x, span.z, span.y)
    }
}

pub(super) fn extend(all: &mut Vec<Def>) {
    for (d, length, width, screw) in SIZES {
        for stock in [500, 1000] {
            let sku = format!("SHAFT-{d}-{stock}");
            if !all.iter().any(|p| p.sku == sku) {
                all.push(Def {
                    sku,
                    family: "shaft-10".into(),
                    name: "精密光轴".into(),
                    review: false,
                    ports: vec![],
                    chunks: vec![],
                    min: V::ZERO,
                    max: V::ZERO,
                });
            }
        }
        let dia = f32::from(d);
        let side = f32::from(width);
        let half = side * 0.5;
        let arm = f32::from(length) - side;
        let end = half + arm;
        let center = V::new(-arm, 0., arm) * 0.5;
        let size = V::new(length.into(), side, length.into());
        let cut = |p: V, rotation: V, diameter: f32, depth: f32| {
            json!({
                "shape":"cylinder","appearance":"cutout","position":p,"rotation":rotation,
                "size":[diameter,depth,diameter]
            })
        };
        // Center the local origin on the upright, so rotating the corner
        // around Y keeps the through hole and both seating planes in register.
        let arm_mid = half + (arm + 1.) * 0.5;
        let edge = end - 5.;
        let thread = f32::from(screw);
        let solid = json!({"geometry":{"primitives":[
            {"shape":"roundedBox","radius":0.4,"size":size,"position":center},
            {"shape":"roundedBox","radius":1.5,"size":[arm+2.,side+2.,arm+2.],
             "position":[-end+arm*0.5-1.,0.,end-arm*0.5+1.],"appearance":"cutout"},
            cut(V::ZERO,V::ZERO,dia,side+2.),
            cut(-V::X*arm_mid, V::Z*90., dia,arm+1.),
            cut(V::Z*arm_mid,V::X*90.,dia,arm+1.),
            cut(V::X*(half*0.5),V::Z*90.,thread,half+2.),
            cut(V::new(-edge,-half*0.5,0.),V::ZERO,thread,half+2.),
            cut(V::new(0.,-half*0.5,edge),V::ZERO,thread,half+2.)
        ]}});
        let vertices = crate::model::mesh::build_primitives(&solid)
            .unwrap_or_else(|e| panic!("CORNER-3-{d}: {e}"));
        let port = |id: &str, axis: V, distance: f32| Port {
            id: id.into(),
            at: axis * distance,
            axis,
            dia,
            clearance: 0.,
        };
        all.push(Def {
            family: FAMILY.into(),
            sku: format!("CORNER-3-{d}"),
            name: "三孔直角连接件".into(),
            review: false,
            min: center - size * 0.5,
            max: center + size * 0.5,
            ports: vec![
                port("Y", V::Y, 0.),
                port("X", -V::X, half),
                port("Z", V::Z, half),
            ],
            chunks: vec![Chunk {
                group: "body".into(),
                offset: 0,
                count: vertices.len(),
                vertices,
            }],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, decode, encode};

    #[test]
    fn corner_all_sizes_three_rods_and_roundtrip() {
        for (d, length, width, _) in SIZES {
            let mut a = Assembly::default();
            let joint = a.add(&format!("CORNER-3-{d}"), V::ZERO);
            let part = &a.parts[0];
            let stock = format!("SHAFT-{d}-500");
            let dims = V::new(length.into(), width.into(), length.into());
            let def = part.def();
            assert_eq!(part.size, dims);
            let vertices = &def.chunks[0].vertices;
            let (lo, hi) = vertices
                .iter()
                .fold((V::splat(f32::MAX), V::splat(f32::MIN)), |(l, h), &v| {
                    (l.min(v), h.max(v))
                });
            assert!((hi - lo).abs_diff_eq(dims, 0.001));
            let upright = a.add(&stock, V::Y * 60.);
            let stop = width as f32 * 0.5;
            let x = a.add(&stock, -V::X * (250. + stop));
            a.get_mut(x).unwrap().rot.z = 90.;
            let z = a.add(&stock, V::Z * (250. + stop));
            a.get_mut(z).unwrap().rot.x = -90.;
            a.get_mut(joint).unwrap().pos = V::new(-2., 3., 1.);
            assert_eq!(a.solve(joint, &[upright, x, z], SNAP).unwrap().len(), 3);
            assert!(a.get(joint).unwrap().pos.length() < EPS);
            for s in &a.parts[1..] {
                assert_eq!(Overlap::between(&a.parts[0], s), None, "D{d}");
            }
            assert!(a.valid());
            assert_eq!(a.bom().len(), 2);
            let project = Project::free(a);
            assert_eq!(decode(&encode(&project)).unwrap(), project);
            assert!(project.csv().contains(&format!("CORNER-3-{d}")));
        }
    }

    #[test]
    fn corner_socket_has_a_floor_and_reverses_with_the_part() {
        let mut a = Assembly::default();
        let j = a.add("CORNER-3-10", V::ZERO);
        let rod = a.add("SHAFT-10-500", V::ZERO);
        a.get_mut(rod).unwrap().rot.z = 90.;
        assert!(a.solve(rod, &[], SNAP).is_err());
        assert_eq!(
            Overlap::between(&a.parts[0], &a.parts[1]),
            Some(Overlap::CheckHole)
        );
        a.get_mut(rod).unwrap().pos = -V::X * 257.;
        assert_eq!(a.drag_snap(rod, V::Z, 1.).unwrap().len(), 1);
        assert!(a.get(rod).unwrap().pos.abs_diff_eq(-V::X * 260., EPS));
        assert_eq!(a.shaft_motion(rod, None, 5.), Some(0.));
        assert_eq!(a.shaft_motion(rod, Some(-1.), 2.), Some(0.));
        assert!(a.shaft_motion(rod, Some(1.), 5.).unwrap() > 4.9);
        assert!(a.valid());
        a.get_mut(j).unwrap().mirror = true;
        a.prune();
        assert!(a.links.is_empty());
        a.get_mut(rod).unwrap().pos = V::X * 265.;
        a.solve(rod, &[j], SNAP).unwrap();
        assert!(a.valid());
        a.get_mut(rod).unwrap().set_sku("SHAFT-8-500");
        a.prune();
        assert!(a.solve(rod, &[], f32::INFINITY).is_err());
    }
}
