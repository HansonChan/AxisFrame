// Match the original App.tsx getPartBasePosition / buildVisibleShaftSegments
// and projectSchema.ts, without executing original code or touching its storage.
use super::*;
use crate::assembly::*;
use glam::{EulerRot, Quat, Vec3 as V};
use serde_json::Value;
use std::collections::BTreeMap;
pub struct Imported {
    pub name: String,
    pub project: Project,
    pub warnings: Vec<String>,
}
fn num(v: &Value, key: &str, default: f32) -> f32 {
    v[key].as_f64().map_or(default, |v| v as f32)
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn contains(values: &Value, id: &str) -> bool {
    list(values).iter().any(|s| s.as_str() == Some(id))
}
fn degrees(q: Quat) -> V {
    let (x, y, z) = q.to_euler(EulerRot::XYZ);
    V::new(x, y, z) * 180. / std::f32::consts::PI
}
fn feature(v: &Value) -> Option<usize> {
    [
        "face:x-", "face:x+", "face:y-", "face:y+", "face:z-", "face:z+",
    ]
    .iter()
    .position(|t| Some(*t) == v.as_str())
}
fn convert(data: &Value) -> Result<Imported, String> {
    let s = data.get("snapshot").unwrap_or(data);
    if !s["dimensions"].is_object() || !s["addedParts"].is_array() {
        return Err(tr!("缺少旧版工程快照", "Missing project snapshot").into());
    }
    let mut a = Assembly::default();
    if list(&s["preciseAssemblyRelations"]).len() > 1800
        || list(&s["addedParts"]).len() > 5000
        || list(&s["assemblyConnections"]).len() > 16000
    {
        return Err(tr!("工程记录过多", "Too many project records").into());
    }
    let mut warnings = Vec::new();
    let mut ids = BTreeMap::new();
    let dims = &s["dimensions"];
    let w = num(dims, "width", 900.);
    let h = num(dims, "height", 800.);
    let d = num(dims, "depth", 350.);
    let node = |i: usize| {
        V::new(
            if [0, 3].contains(&(i % 4)) {
                -0.5 * w
            } else {
                0.5 * w
            },
            10. + (i / 4) as f32 * h * 0.5,
            if i % 4 < 2 { -0.5 * d } else { 0.5 * d },
        )
    };
    let mut parts = Vec::new();
    if s.get("deletedIds").is_some() {
        for i in 0..16 {
            let (l, r) = if i < 12 {
                (node(i), node((i / 4) * 4 + (i + 1) % 4))
            } else {
                (node(i - 12), node(i - 4))
            };
            parts.push((
                format!("R-{:03}", i + 1),
                "rod",
                &Value::Null,
                (l + r) * 0.5,
                r - l,
            ));
        }
        for i in 0..12 {
            parts.push((
                format!("J-{:03}", i + 1),
                "joint",
                &Value::Null,
                node(i),
                V::ZERO,
            ));
        }
        for i in 0..3 {
            parts.push((
                format!("P-{:03}", i + 1),
                "panel",
                &Value::Null,
                V::Y * (26. + i as f32 * h * 0.5),
                V::ZERO,
            ));
        }
    }
    let mut counts = [0; 3];
    let anchors = parts.len();
    for item in list(&s["addedParts"]) {
        let kind = item["kind"]
            .as_str()
            .ok_or(tr!("缺少零件类型", "Missing part type"))?;
        let (k, base) = match kind {
            "rod" => (0, V::new(0., h * 0.5 + 55., counts[0] as f32 * 25.)),
            "panel" => (1, V::Y * (h * 0.5 + 48. + counts[1] as f32 * 32.)),
            "joint" => (2, V::Y * (h * 0.5 + 40. + counts[2] as f32 * 35.)),
            _ => return Err(tr!("未知组件类型", "Unknown part type").into()),
        };
        counts[k] += 1;
        parts.push((
            item["id"]
                .as_str()
                .ok_or(tr!("缺少零件编号", "Missing part ID"))?
                .to_owned(),
            kind,
            &item["libraryPart"],
            base,
            V::ZERO,
        ));
    }
    for (index, (key, kind, lib, base, rod)) in parts.into_iter().enumerate() {
        if contains(&s["deletedIds"], &key) {
            continue;
        }
        if ids.contains_key(&key) {
            return Err(tr!("重复的零件编号", "Duplicate part ID").into());
        }
        let t = &s["transforms"][&key];
        let pos = base + V::new(num(t, "x", 0.), num(t, "y", 0.), num(t, "z", 0.));
        let mut sku = lib["model"].as_str().unwrap_or("PANEL-001").to_owned();
        let retired = matches!(
            lib["id"].as_str(),
            Some("lib-cross-10" | "lib-cross-split-10")
        ) || matches!(sku.as_str(), "CROSS-10-10-M1" | "CROSS-SPLIT-10-10");
        if kind == "rod" {
            let diameter = num(t, "sizeY", num(&lib["shaftParameters"], "diameter", 10.));
            sku = format!("SHAFT-{diameter}-1000");
        } else if kind == "joint" && (retired || lib.is_null()) {
            sku = "EQUAL-CROSS-10-10".into();
            warnings.push(
                tr!(
                    "无法识别的连接件已替换为直径 10 mm 的十字夹，请核对尺寸",
                    "Generic or retired nodes use the legacy Ø10 cross clamp. Check the SKU."
                )
                .into(),
            );
        } else if kind == "panel"
            && (lib["pegboardParameters"].is_object() || sku.starts_with("PEGBOARD-"))
        {
            sku = "PEGBOARD-600-450-P25".into();
        } else if kind == "panel" && lookup(&sku).is_none() {
            warnings.push(tr_format!(
                "{key} 按普通层板导入",
                "{key} imported as standard panel"
            ));
            sku = "PANEL-001".into();
        }
        let body = if kind == "joint"
            && !retired
            && (lib["model"].is_null() && !lib.is_null()
                || lookup(&sku).is_none()
                || sku == "CUSTOM-MESH"
                || lib["modelAssetUrl"]
                    .as_str()
                    .is_some_and(|url| url.starts_with("data:")))
        {
            let mesh = mesh::legacy(lib).map_err(|e| format!("{key} / {sku} · {e}"))?;
            sku = "CUSTOM-MESH".into();
            Some(mesh)
        } else {
            None
        };
        let def = lookup(&sku).ok_or_else(|| {
            tr_format!("{key} 暂不支持型号 {sku}", "{key} unsupported model {sku}")
        })?;
        if (kind == "rod") != def.rod() || (kind == "panel") != def.panel() {
            return Err(tr_format!(
                "{key} 型号与类别不符",
                "{key} model type mismatch"
            ));
        }
        let id = a.add(&sku, pos);
        let p = a.get_mut(id).unwrap();
        p.template_anchor = index < anchors;
        if let Some(body) = body {
            p.body = Some(body.into());
            p.size = p.raw_bounds().1 * 2.;
        }
        let scale = V::new(
            num(t, "scaleX", 1.),
            num(t, "scaleY", 1.),
            num(t, "scaleZ", 1.),
        );
        p.mirror = scale.x < 0.;
        p.flip_y = scale.y < 0.;
        p.flip_z = scale.z < 0.;
        if scale.abs().max_element() - scale.abs().min_element() > 0.0001 {
            p.basis = glam::Mat3::from_diagonal(scale.abs());
        } else {
            p.scale = scale.x.abs();
        }
        p.rot = V::new(num(t, "rotX", 0.), num(t, "rotY", 0.), num(t, "rotZ", 0.)) % 360.;
        p.hidden = contains(&s["hiddenIds"], &key);
        p.locked = contains(&s["lockedIds"], &key);
        let mut groups = list(&s["userGroups"])
            .iter()
            .enumerate()
            .filter(|(_, g)| contains(&g["partIds"], &key))
            .collect::<Vec<_>>();
        groups.sort_by_key(|(_, g)| list(&g["partIds"]).len());
        for (i, g) in groups {
            if let Some(id) = p.group {
                p.subgroups.push((id, std::mem::take(&mut p.group_name)));
            }
            p.group = Some(i as u32 + 1);
            p.group_name = g["name"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(64)
                .collect();
        }
        p.material = serde_json::from_value(s["materials"][&key].clone()).unwrap_or_default();
        if def.rod() {
            let dir = if rod == V::ZERO {
                if lib.is_null() { V::X } else { V::Z }
            } else {
                rod.normalize()
            };
            let length = if rod != V::ZERO {
                rod.length()
            } else {
                num(
                    &lib["shaftParameters"],
                    "length",
                    num(&lib["dimensions"], "length", 300.),
                )
            };
            p.size.y = length * num(t, "sizeX", 100.) / 100.;
            let local = Quat::from_rotation_arc(V::Y, dir);
            if p.basis != glam::Mat3::IDENTITY || p.flip() != V::ONE {
                let r = glam::Mat3::from_quat(local);
                p.basis = r.transpose()
                    * p.basis
                    * glam::Mat3::from_diagonal(p.flip())
                    * r
                    * glam::Mat3::from_diagonal(p.flip());
            }
            p.rot = degrees(p.q() * local);
        } else if def.panel() {
            let dims = &lib["dimensions"];
            // Legacy defaultTransforms.P applies when neither the instance nor the stock record supplies dimensions.
            let default = V::new((w - 20.).max(100.), 8., (d - 15.).max(100.));
            p.size = V::new(
                num(t, "sizeX", num(dims, "width", default.x)),
                num(t, "sizeY", num(dims, "height", default.y)),
                num(t, "sizeZ", num(dims, "length", default.z)),
            );
            if s["materials"][&key].is_null() {
                p.material = serde_json::from_value(lib["defaultPanelMaterial"].clone())
                    .unwrap_or_else(|_| {
                        if def.family == "pegboard-600" {
                            Material::Oak
                        } else {
                            Material::Acrylic
                        }
                    });
            }
            if def.family == "pegboard-600" {
                let params = &lib["pegboardParameters"];
                p.grid = GridSpec {
                    diameter: num(params, "holeDiameter", 6.),
                    pitch: num(params, "holePitch", 25.),
                    margin: num(params, "edgeMargin", 25.),
                }
                .resolved(p.size);
            }
            for (id, hole) in list(&s["panelCutouts"][&key]).iter().enumerate() {
                p.bores.push(Bore {
                    depth: 0.,
                    id,
                    axis: 1,
                    at: V::new(
                        num(hole, "xMm", 0.) - p.size.x / 2.,
                        0.,
                        num(hole, "zMm", 0.) - p.size.z / 2.,
                    ),
                    diameter: num(hole, "diameterMm", 10.),
                });
            }
            if let Some(params) = lib
                .get("cornerHolePanelParameters")
                .filter(|v| v.is_object())
            {
                let x = p.size.x * 0.5 - num(params, "holeInsetX", 0.);
                let z = p.size.z * 0.5 - num(params, "holeInsetZ", 0.);
                for (x, z) in [(-x, -z), (x, -z), (x, z), (-x, z)] {
                    p.bores.push(Bore {
                        depth: 0.,
                        id: p.bores.len(),
                        axis: 1,
                        at: V::new(x, 0., z),
                        diameter: num(params, "holeDiameter", 0.),
                    });
                }
                warnings.push(tr_format!(
                    "{key} 四角孔已转为可编辑通孔",
                    "{key} corner holes converted to editable bores"
                ));
            }
            if !p.bores_valid() {
                return Err(tr_format!(
                    "{key} 的孔位越界、相交或类型不受支持",
                    "{key} invalid or intersecting holes"
                ));
            }
        }
        ids.insert(key, id);
        if a.parts.len() > 300 {
            return Err(tr!("超过 300 个零件", "More than 300 parts").into());
        }
    }
    let id = |value: &Value| ids.get(value.as_str()?).copied();
    if !a.valid() {
        return Err(tr!(
            "旧版零件超出尺寸或数量限制",
            "Unsupported dimensions or part count"
        )
        .into());
    }
    let link_for =
        |a: &Assembly, connector: &Value, shaft: &Value, feature: &Value| -> Option<Link> {
            let key = connector.as_str()?;
            let joint = id(connector)?;
            let shaft = id(shaft)?;
            let part = a.get(joint)?;
            let old = feature.as_str()?;
            let other = a.get(shaft)?;
            if !(other.def().rod() || other.def().stem()) || part.def().stem() || joint == shaft {
                return None;
            }
            let port = if part.def().family == "panel" {
                list(&s["panelCutouts"][key])
                    .iter()
                    .position(|h| h["id"] == old)
                    .or_else(|| {
                        let corner = old
                            .strip_prefix("CORNER-")?
                            .parse::<usize>()
                            .ok()?
                            .checked_sub(1)?;
                        let index = list(&s["panelCutouts"][key]).len() + corner.min(4);
                        (index < part.bores.len()).then_some(index)
                    })
            } else if part.def().family == "pegboard-600" {
                let (cols, rows) = part.peg_grid();
                old.strip_prefix("PEG-")
                    .and_then(|v| v.parse::<usize>().ok())
                    .and_then(|v| v.checked_sub(1))
                    .filter(|i| *i < rows * cols)
                    .map(|i| (i % cols) * rows + i / cols)
            } else {
                part.ports().iter().position(|p| p.id == old)
            }?;
            Some(Link { joint, port, shaft })
        };
    let mut skipped = 0;
    for link in list(&s["assemblyConnections"]) {
        if let Some(l) = link_for(&a, &link["connectorId"], &link["shaftId"], &link["portId"]) {
            a.links.push(l);
        } else {
            skipped += 1;
        }
    }
    let original = a.links.len();
    a.prune();
    skipped += original - a.links.len() - a.unresolved.len();
    if skipped > 0 {
        warnings.push(tr_format!(
            "{skipped} 处连接缺少连接点或重复",
            "{skipped} links missing connection points or duplicated"
        ));
    }
    for r in list(&s["preciseAssemblyRelations"]) {
        let f = &r["fixedPartId"];
        let m = &r["movingPartId"];
        let ff = &r["fixedFeatureId"];
        let mf = &r["movingFeatureId"];
        let pending = r["status"] == "invalid" || r["status"] == "warning";
        let mut restore = || -> Option<()> {
            let (fixed, moving) = id(f).zip(id(m))?;
            if fixed == moving {
                return None;
            }
            let kind = r["type"].as_str()?;
            if matches!(kind, "surface-contact" | "surface-gap") {
                let (face, mate) = feature(ff).zip(feature(mf))?;
                let gap = num(r, "gapMm", 0.);
                if a.surfaces.iter().any(|s| {
                    s.key()
                        == (Surface {
                            fixed,
                            moving,
                            face,
                            mate,
                            gap,
                            nearest: false,
                            pending,
                        })
                        .key()
                }) || !(0.0..=40000.).contains(&gap)
                    || a.get(fixed)?.def().rod()
                    || a.get(moving)?.def().rod()
                {
                    return None;
                }
                a.surfaces.push(Surface {
                    nearest: false,
                    fixed,
                    moving,
                    face,
                    mate,
                    pending,
                    gap,
                });
                return Some(());
            }
            let (joint, shaft, bore, axis) =
                if a.get(fixed)?.def().rod() || a.get(fixed)?.def().stem() {
                    (m, f, mf, ff)
                } else {
                    (f, m, ff, mf)
                };
            let link = link_for(&a, joint, shaft, bore)?;
            let target = a.get(link.shaft)?;
            let thread = target.def().stem();
            if thread {
                if kind != "thread-bore" || axis.as_str()? != target.ports().first()?.id {
                    return None;
                }
            } else if kind != "shaft-bore" || axis != "shaft-axis" {
                return None;
            }
            let datum = if r["axialReference"].is_null() {
                Datum::Preserve
            } else {
                serde_json::from_value(r["axialReference"].clone()).ok()?
            };
            let offset = num(r, "axialOffsetMm", 0.);
            let residual = num(r, "residualMm", 0.);
            if (thread && datum != Datum::Preserve)
                || !offset.is_finite()
                || offset < 0.
                || !residual.is_finite()
                || a.axial.len() >= 900
                || a.axial.iter().any(|v| v.link == link)
            {
                return None;
            }
            if !a.links.contains(&link) && !a.unresolved.contains(&link) {
                // Backups can have only the precise relation. Reuse the same
                // occupancy and geometry checks, without moving either endpoint.
                let mut test = a.clone();
                if pending {
                    test.unresolved.push(link.clone());
                } else {
                    test.links.push(link.clone());
                }
                test.prune();
                if !test.valid()
                    || (!test.links.contains(&link) && !test.unresolved.contains(&link))
                    || a.unresolved.iter().any(|l| !test.unresolved.contains(l))
                {
                    return None;
                }
                a = test;
            }
            a.axial.push(Axial {
                link,
                moving,
                datum,
                offset,
                pending,
                residual,
                note: r["message"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(512)
                    .collect(),
            });
            Some(())
        };
        if restore().is_none() {
            let name = r["id"]
                .as_str()
                .unwrap_or("?")
                .chars()
                .take(100)
                .collect::<String>();
            warnings.push(tr_format!(
                "连接 {name} 的零件或设置不匹配，已跳过",
                "Skipped {name}: check endpoints, type and values"
            ));
        }
    }
    let stale = a.unresolved.len()
        + a.axial
            .iter()
            .filter(|r| a.links.contains(&r.link) && !r.current(&a))
            .count()
        + a.surfaces.iter().filter(|r| !r.current(&a)).count();
    if stale > 0 {
        warnings.push(tr_format!(
            "有 {stale} 处连接需要修复，零件位置未变",
            "{stale} connections need repair. Positions preserved."
        ));
    }
    if !a.valid() {
        return Err(tr!("旧工程的零件连接有误", "Invalid legacy relations").into());
    }
    if let Some(url) = s["referenceImageDataUrl"].as_str() {
        if let Some((prefix, data)) = url.split_once(",")
            && prefix.starts_with("data:image/")
            && prefix.ends_with(";base64")
            && data.len() <= 6 * 1024 * 1024
        {
            a.reference = Some(std::sync::Arc::new(data.to_string()));
        } else {
            warnings.push(tr!("参考图需重新选择", "Select the reference image again").into());
        }
    }
    warnings.sort();
    warnings.dedup();
    Ok(Imported {
        name: data["name"]
            .as_str()
            .unwrap_or(tr!("导入工程", "Imported project"))
            .chars()
            .take(64)
            .collect(),
        project: Project::free(a),
        warnings,
    })
}
pub fn import(text: &str) -> Result<Vec<Result<Imported, String>>, String> {
    let data: Value = serde_json::from_str(text)
        .map_err(|_| tr!("无法读取备份内容，请检查文件格式", "Cannot parse JSON"))?;
    let native = |name: &str, value: &Value| -> Result<Imported, String> {
        Ok(Imported {
            name: name.chars().take(64).collect(),
            project: super::decode(&value.to_string())?,
            warnings: vec![],
        })
    };
    if data["format"] == "axisframe-studio" {
        return Ok(vec![native(tr!("导入工程", "Imported project"), &data)]);
    }
    if data["format"] == "axisframe-studio-backup" {
        let entries = list(&data["projects"]);
        if data["version"] != 1 || entries.is_empty() || entries.len() > 256 {
            return Err(tr!("无效的 2.0 备份", "Invalid 2.0 backup").into());
        }
        return Ok(entries
            .iter()
            .map(|e| native(e["name"].as_str().unwrap_or("AxisFrame"), &e["document"]))
            .collect());
    }
    if data["schema"] == "axisframe-project-backup" {
        if !matches!(data["schemaVersion"].as_u64(), Some(1 | 2)) {
            return Err(tr!("不支持的旧版备份版本", "Unsupported backup version").into());
        }
        let projects = list(&data["projects"]);
        if projects.len() > 256 {
            return Err(tr!("一次最多导入 256 个工程", "Import at most 256 projects").into());
        }
        if projects.is_empty() {
            return Err(tr!("备份中没有工程", "Empty backup").into());
        }
        Ok(projects.iter().map(convert).collect())
    } else {
        Ok(vec![convert(&data)])
    }
}

#[cfg(test)]
#[test]
fn old_examples() {
    let projects = import(include_str!("../../tests/fixtures/legacy.json")).unwrap();
    assert_eq!(projects.len(), 4);
    for item in &projects {
        match item {
            Ok(p) => {
                let a = p.project.assembly.as_ref().unwrap();
                println!(
                    "{} {} links {} {:?}",
                    p.name,
                    a.parts.len(),
                    a.links.len(),
                    p.warnings
                )
            }
            Err(e) => println!("error: {e}"),
        }
    }
    for (item, (n, links, stale, reference)) in projects.into_iter().zip([
        (41, 0, 1, false),
        (52, 4, 1, false),
        (17, 1, 1, true),
        (9, 5, 0, true),
    ]) {
        let p = item.unwrap().project;
        let a = p.assembly.as_ref().unwrap();
        assert_eq!(
            (
                a.parts.len(),
                a.links.len(),
                a.unresolved.len(),
                a.reference.is_some()
            ),
            (n, links, stale, reference)
        );
        assert_eq!(super::decode(&super::encode(&p)).unwrap(), p);
    }
}

#[cfg(test)]
#[test]
fn restore_actual_legacy_constraints() {
    let mut raw: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/legacy.json")).unwrap();
    let project = &mut raw["projects"][1];
    let mut a = convert(project).unwrap().project.assembly.unwrap();
    assert_eq!((a.axial.len(), a.surfaces.len()), (2, 2));
    for r in &a.axial {
        println!(
            "restored {:?}, measured {:?}, active {}",
            r,
            r.position(&a),
            r.current(&a)
        );
    }
    for s in &a.surfaces {
        println!("restored {:?}, mesh {:?}", s, s.measure(&a));
    }
    if let Some(dir) = std::env::var_os("AXISFRAME_SAMPLE_OUTPUT") {
        let path = std::path::PathBuf::from(dir).join("双层置物架-约束恢复.axisframe");
        let sample = Project::free(a.clone());
        std::fs::write(&path, super::encode(&sample)).unwrap();
        assert_eq!(super::read(&path).unwrap(), sample);
    }
    let r = a.axial[0].clone();
    assert!(r.pending && !r.current(&a) && r.offset == 46.2 && r.moving == r.link.joint);
    assert!(a.axial[1].current(&a) && a.axial[1].moving == a.axial[1].link.shaft);
    assert!(a.surfaces.iter().all(|s| s.current(&a)));
    project["snapshot"]["preciseAssemblyRelations"] = serde_json::json!([]);
    let baseline = convert(project).unwrap().project.assembly.unwrap();
    assert_eq!(baseline.parts, a.parts);
    let before = a.get(r.moving).unwrap().clone();
    a.solve_axial(Axial {
        datum: Datum::ShaftStart,
        ..r.clone()
    })
    .unwrap();
    let solved = a.axial.last().unwrap();
    assert!(solved.current(&a));
    assert!((solved.position(&a).unwrap().0 - 46.2).abs() < 0.002);
    assert_eq!(a.get(r.moving).unwrap().rot, before.rot);
    assert_eq!(a.host_rod(r.moving).unwrap().id, r.link.shaft);
    assert!(
        a.parts
            .iter()
            .all(|p| p.id == r.moving || Some(p) == baseline.get(p.id))
    );
    let p = Project::free(a);
    let json = super::encode(&p);
    assert_eq!(super::decode(&json).unwrap(), p);
}
#[cfg(test)]
#[test]
fn precise_only_and_bad_feature() {
    let mut raw: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/legacy.json")).unwrap();
    let snap = &mut raw["projects"][1]["snapshot"];
    snap["assemblyConnections"] = serde_json::json!([]);
    snap["preciseAssemblyRelations"][1]["status"] = "invalid".into();
    let mut a = convert(snap).unwrap().project.assembly.unwrap();
    assert_eq!((a.axial.len(), a.surfaces.len()), (2, 2));
    assert_eq!(a.unresolved, vec![a.axial[0].link.clone()]);
    assert!(!a.surfaces[0].current(&a));
    let s = a.surfaces[0].clone();
    a.set_surface(s.fixed, s.moving, s.gap, Some((s.face, s.mate)))
        .unwrap();
    assert!(a.surface_pair(s.fixed, s.moving).unwrap().current(&a));
    snap["preciseAssemblyRelations"][0]["movingFeatureId"] = "missing".into();
    let imported = convert(snap).unwrap();
    assert_eq!(imported.project.assembly.unwrap().axial.len(), 1);
    assert!(
        imported
            .warnings
            .iter()
            .any(|s| s.contains("REL-SHAFT-J-049"))
    );
}

#[cfg(test)]
#[test]
fn thread_only_backup_and_custom_grid() {
    use serde_json::json;
    let snap = json!({
        "dimensions":{},
        "addedParts":[
            {"id":"b","kind":"joint","libraryPart":{"model":"EQUAL-CROSS-8-8"}},
            {"id":"w","kind":"joint","libraryPart":{"model":"CASTER-BRAKE-2IN-M8"}},
            {"id":"p","kind":"panel","libraryPart":{"model":"PEGBOARD-600-450-P25",
                "pegboardParameters":{"holePitch":32,"edgeMargin":16,"holeDiameter":8}}},
            {"id":"r","kind":"rod","libraryPart":{"shaftParameters":{"diameter":8,"length":500}}}
        ],
        "transforms":{"p":{"sizeX":256,"sizeZ":160},"r":{"rotX":-90}},
        "preciseAssemblyRelations":[
          {"type":"thread-bore","fixedPartId":"b","movingPartId":"w","fixedFeatureId":"P1-Y","movingFeatureId":"THREAD-M8","status":"warning","residualMm":0.2},
          {"type":"shaft-bore","fixedPartId":"p","movingPartId":"r","fixedFeatureId":"PEG-2","movingFeatureId":"shaft-axis","status":"invalid","axialReference":"shaft-end","axialOffsetMm":23}
        ]
    });
    let mut a = convert(&snap).unwrap().project.assembly.unwrap();
    assert_eq!(a.axial.len(), 2);
    let p = a.get(3).unwrap();
    assert_eq!(p.size, V::new(256., 8., 160.));
    assert_eq!(p.peg_grid(), (8, 5));
    assert!(p.spec().contains("Ø8"));
    assert_eq!(p.peg_at(5), V::new(-80., 0., -64.));
    assert_eq!(a.axial[1].link.port, 5);
    if let Some(dir) = std::env::var_os("AXISFRAME_SAMPLE_OUTPUT") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::write(dir.join("grid.xlsx"), crate::export::workbook(&a).unwrap()).unwrap();
        std::fs::write(dir.join("grid.glb"), crate::scene::component_glb(p)).unwrap();
    }
    for r in a.axial.clone() {
        a.solve_axial(r).unwrap();
    }
    assert!(a.axial.iter().all(|r| r.current(&a)) && a.valid());
    let p = Project::free(a);
    let text = super::encode(&p);
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["version"], 4);
    assert_eq!(super::decode(&text).unwrap(), p);
}
#[cfg(test)]
#[test]
fn nested_custom_backup() {
    let data = serde_json::json!({"dimensions":{},"addedParts":[{"id":"my","kind":"joint","libraryPart":{"model":"my-clamp","name":"Fixture","dimensions":{"width":200,"height":30,"length":80},"geometry":{"primitives":[{"shape":"box","size":[2,1,1]}],"ports":[{"position":[0,0,0],"axis":"x","diameter":10,"id":"X"}]}}}],
 "transforms":{"my":{"scaleX":1.25,"scaleZ":0.5}},"userGroups":[{"name":"inside","partIds":["my"]},{"name":"outside","partIds":["my","absent"]}]});
    let p = convert(&data).unwrap().project;
    let a = p.assembly.as_ref().unwrap();
    let part = &a.parts[0];
    assert_eq!(
        (
            part.title(),
            part.group_name.as_str(),
            part.subgroups[0].1.as_str()
        ),
        ("Fixture", "outside", "inside")
    );
    assert_eq!(part.ports()[0].id, "X");
    let (l, h) = a.extents(false);
    assert_eq!(h - l, V::new(250., 30., 40.));
    assert_eq!(p, decode(&encode(&p)).unwrap());
}

#[test]
fn retired_clamps_and_parametric_pegboard_restore_without_losing_grid() {
    let legacy = serde_json::json!({
        "dimensions":{},"addedParts":[
            {"id":"j","kind":"joint","libraryPart":{"model":"CROSS-SPLIT-10-10"}},
            {"id":"g","kind":"panel","libraryPart":{"model":"PEGBOARD-256-160-P32-D8","dimensions":{"width":256,"height":9,"length":160},"pegboardParameters":{"holePitch":32,"holeDiameter":8,"edgeMargin":16}}},
            {"id":"s","kind":"panel","libraryPart":{"model":"PANEL-001","defaultPanelMaterial":"acrylicGreen","dimensions":{"width":720,"height":14,"length":260}}}
        ]
    });
    let p = convert(&legacy).unwrap().project;
    let a = p.assembly.as_ref().unwrap();
    assert_eq!(a.parts[0].sku, "EQUAL-CROSS-10-10");
    assert_eq!(a.parts[1].peg_grid(), (8, 5));
    assert_eq!(a.parts[1].size, V::new(256., 9., 160.));
    assert_eq!(a.parts[2].size, V::new(720., 14., 260.));
    assert_eq!(a.parts[2].finish(), Material::AcrylicGreen);
    assert_eq!(p, super::decode(&super::encode(&p)).unwrap());
}

#[test]
fn panel_finish_defaults_and_overrides() {
    let raw = serde_json::json!({"dimensions":{},"addedParts":[
        {"id":"P-001","kind":"panel"},
        {"id":"P-002","kind":"panel","libraryPart":{"model":"PANEL-001","defaultPanelMaterial":"oak"}},
        {"id":"P-003","kind":"panel","libraryPart":{"model":"PANEL-001","defaultPanelMaterial":"walnut"}}
    ],"materials":{"P-002":"acrylicKleinBlue"}});
    let a = convert(&raw).unwrap().project.assembly.unwrap();
    assert_eq!(
        a.parts.iter().map(Part::finish).collect::<Vec<_>>(),
        [
            Material::Acrylic,
            Material::AcrylicKleinBlue,
            Material::Walnut
        ]
    );
}
