// Convert the parametric shelf to independently editable, millimetre-based parts.
use super::*;
use crate::assembly::*;
use glam::Vec3 as V;
use std::sync::Arc;
fn turned(label: &str, d: f32, h: f32, hole: f32) -> Arc<Body> {
    let mut vertices = vec![];
    for i in 0..48 {
        let point = |k: usize, y: f32, r: f32| {
            let (s, c) = ((k % 48) as f32 * std::f32::consts::TAU / 48.).sin_cos();
            V::new(c * r, y * h, s * r) * 0.5
        };
        let [a, b, c, e] = [
            point(i, -1., d),
            point(i, 1., d),
            point(i + 1, 1., d),
            point(i + 1, -1., d),
        ];
        let [f, g, j, k] = [
            point(i, -1., hole),
            point(i, 1., hole),
            point(i + 1, 1., hole),
            point(i + 1, -1., hole),
        ];
        vertices.extend([a, b, c, a, c, e, f, a, e, g, c, b]);
        if hole > 0. {
            vertices.extend([f, e, k, g, j, c, f, j, g, f, k, j]);
        }
    }
    Arc::new(Body {
        name: label.into(),
        vertices,
        ports: if hole > 0. {
            vec![Port {
                id: "collar".into(),
                axis: V::Y,
                at: V::ZERO,
                dia: hole,
                clearance: 0.25,
            }]
        } else {
            vec![]
        },
    })
}
fn turned_part(a: &mut Assembly, body: &Arc<Body>, pos: V) -> u32 {
    let id = a.add("CUSTOM-MESH", pos);
    let p = a.get_mut(id).unwrap();
    p.body = Some(body.clone());
    p.size = p.raw_bounds().1 * 2.;
    p.material = Material::MatteBlack;
    id
}
impl Project {
    pub(crate) fn shelf_presets() -> [(&'static str, Self); 3] {
        [
            (
                tr!("桌面双层架", "Desktop shelf"),
                Self::new(540, 240, 360, 2, Finish::Chalk),
            ),
            (tr!("三层置物架", "Three shelves"), Self::default()),
            (
                tr!("落地书架", "Bookcase"),
                Self::new(920, 340, 1650, 5, Finish::Walnut),
            ),
        ]
    }

    // Only built-in presets choose new hardware. Never downsize a user's saved shafts.
    pub(crate) fn catalog_shelf(&self) -> Result<Project, String> {
        let get = |sku: &str| {
            CATALOG
                .iter()
                .find(|d| d.sku == sku)
                .ok_or_else(|| tr_format!("组件库缺少 {sku}", "Missing component {sku}"))
        };
        let shaft = get(if self.height <= 500 {
            "SHAFT-12-500"
        } else {
            "SHAFT-12-1000"
        })?;
        let base = get("ROUND-BASE-12-D52")?;
        let stop = get("LIMITER-D12-B10-OD30")?;
        let h = self.height as f32;
        let d = shaft.diameter();
        if base.diameter() != d || stop.diameter() != d {
            return Err(tr!("模板配件与光轴直径不匹配", "Incompatible shelf hardware").into());
        }
        self.build_shelf(
            d,
            |a, at| {
                let id = a.add(&shaft.sku, at + V::Y * (h * 0.5));
                a.get_mut(id).unwrap().size.y = h;
                let foot = a.add(&base.sku, at - V::Y * base.min.y);
                a.links.push(Link {
                    joint: foot,
                    port: 0,
                    shaft: id,
                });
                id
            },
            |a, face, sign| {
                let end = if sign > 0. { stop.min.y } else { stop.max.y };
                let id = a.add(&stop.sku, face - V::Y * end);
                a.get_mut(id).unwrap().material = Material::MatteBlack;
                id
            },
        )
    }

    // Retain the historical geometry and part IDs for older parametric documents.
    pub fn as_assembly(&self) -> Result<Project, String> {
        let d = self.diameter as f32;
        let h = self.height as f32;
        let collar = turned(tr!("轴环", "Collar"), d + 12., 14., d);
        let foot = turned(tr!("防滑脚垫", "Foot"), d + 14., 8., 0.);
        let cap = turned(tr!("顶部端盖", "Cap"), d + 1.2, 4., 0.);
        self.build_shelf(
            d,
            |a, base| {
                let shaft = a.add(
                    &format!("SHAFT-{}-1000", self.diameter),
                    base + V::Y * (h * 0.5 + 2.),
                );
                a.get_mut(shaft).unwrap().size.y = h - 12.;
                let bottom = turned_part(a, &foot, base + V::Y * 4.);
                let top = turned_part(a, &cap, base + V::Y * (h - 2.));
                for (fixed, moving) in [(bottom, shaft), (shaft, top)] {
                    a.surfaces.push(Surface {
                        fixed,
                        moving,
                        face: 3,
                        mate: 2,
                        gap: 0.,
                        pending: false,
                        nearest: true,
                    });
                }
                shaft
            },
            |a, face, sign| turned_part(a, &collar, face + V::Y * (sign * 7.)),
        )
    }

    fn build_shelf(
        &self,
        d: f32,
        upright: impl Fn(&mut Assembly, V) -> u32,
        stop: impl Fn(&mut Assembly, V, f32) -> u32,
    ) -> Result<Self, String> {
        let mut a = Assembly::default();
        let t = self.thickness as f32;
        let mut rods = vec![];
        for x in [-1., 1.] {
            for z in [-1., 1.] {
                let base = V::new(
                    x * (self.width as f32 * 0.5 - 36.),
                    0.,
                    z * (self.depth as f32 * 0.5 - 36.),
                );
                let shaft = upright(&mut a, base);
                rods.push((shaft, base));
            }
        }
        for &level in &self.levels {
            let y = level as f32;
            let panel = a.add("PANEL-001", V::Y * y);
            let p = a.get_mut(panel).unwrap();
            p.size = V::new(self.width as f32, t, self.depth as f32);
            p.material = self.finish.material();
            for (port, &(shaft, at)) in rods.iter().enumerate() {
                a.get_mut(panel).unwrap().bores.push(Bore {
                    id: port,
                    axis: 1,
                    at,
                    diameter: d,
                    depth: 0.,
                });
                a.links.push(Link {
                    joint: panel,
                    port,
                    shaft,
                });
                for sign in [-1., 1.] {
                    let joint = stop(&mut a, at + V::Y * (y + sign * t * 0.5), sign);
                    a.links.push(Link {
                        joint,
                        port: 0,
                        shaft,
                    });
                    let face = if sign > 0. { 3 } else { 2 };
                    a.surfaces.push(Surface {
                        fixed: panel,
                        moving: joint,
                        face,
                        mate: face ^ 1,
                        gap: 0.,
                        pending: false,
                        nearest: false,
                    });
                }
            }
        }
        for p in &mut a.parts {
            p.home = Some(p.pos);
        }
        if !a.valid() {
            return Err(tr!("转换失败，原层架已保留", "Cannot convert shelf").into());
        }
        Ok(Self::free(a))
    }
}
#[cfg(test)]
#[test]
fn shelf_conversion() {
    for diameter in [12, 16, 20, 25] {
        let p = Project {
            diameter,
            ..Default::default()
        };
        let q = p.as_assembly().unwrap();
        let a = q.assembly.as_ref().unwrap();
        assert_eq!(a.links.len(), 36);
        assert_eq!(a.parts.len(), 39);
        assert!(a.surfaces.iter().all(|s| s.current(a)));
        assert_eq!(q, decode(&encode(&q)).unwrap());
    }
}

#[cfg(test)]
#[test]
fn builtin_shelves_use_stock_hardware() {
    let example = decode(include_str!("../../examples/书架.axisframe")).unwrap();
    for (name, preset) in Project::shelf_presets()
        .into_iter()
        .chain([("可调尺寸的书架", example)])
    {
        let project = preset.catalog_shelf().unwrap();
        let a = project.assembly.as_ref().unwrap();
        let n = preset.levels.len();
        assert_eq!(a.parts.len(), 8 + 9 * n);
        assert_eq!(a.links.len(), 4 + 12 * n);
        assert_eq!(a.surfaces.len(), 8 * n);
        assert_eq!(a.stale_count(), 0);
        assert!(
            a.valid()
                && a.parts
                    .iter()
                    .all(|p| p.body.is_none() && CATALOG.iter().any(|d| d.sku == p.sku))
        );
        assert_eq!(
            a.parts
                .iter()
                .filter(|p| p.def().family == "fixed-ring-10" && a.host_rod(p.id).is_some())
                .count(),
            8 * n
        );
        let clashes = a.clashes();
        assert!(clashes.is_empty(), "{name} {clashes:?}");
        let (lo, hi) = a.extents(false);
        assert!(
            (hi - lo).distance(V::new(
                preset.width as f32,
                preset.height as f32,
                preset.depth as f32
            )) < 0.01
        );
        let mut levels = vec![];
        for p in a.parts.iter().filter(|p| p.def().panel()) {
            levels.push(p.pos.y as i32);
            assert_eq!(p.material, preset.finish.material());
            assert_eq!(p.bores.len(), 4);
            assert!(p.bores.iter().all(|b| b.diameter == 12.));
        }
        assert_eq!(levels, preset.levels);
        assert!(!project.csv().contains("轴环") && project.csv().contains("限位器"));
        assert_eq!(decode(&encode(&project)).unwrap(), project);
        if let Some(dir) = std::env::var_os("AXISFRAME_TOOLBAR_PREVIEW") {
            let dir = std::path::PathBuf::from(dir);
            fs::write(dir.join(format!("{name}.axisframe")), encode(&project)).unwrap();
            fs::write(
                dir.join(format!("{name}-baseline.axisframe")),
                encode(&preset.as_assembly().unwrap()),
            )
            .unwrap();
        }
    }
}
