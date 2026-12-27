use super::*;
use crate::assembly::Link;
use glam::Quat;
use serde::de::DeserializeOwned;

pub(super) fn read<T: DeserializeOwned>(v: &J, key: &str) -> Res<T> {
    serde_json::from_value(v[key].clone()).map_err(|e| format!("{key}: {e}"))
}
pub(super) fn opt<T: DeserializeOwned>(v: &J, key: &str, default: T) -> Res<T> {
    if v.get(key).is_none() {
        Ok(default)
    } else {
        read(v, key)
    }
}
pub(super) fn axis(v: &J) -> Res<usize> {
    match v.as_str() {
        Some("x" | "X") => Ok(0),
        Some("y" | "Y") => Ok(1),
        Some("z" | "Z") => Ok(2),
        _ => Err("axis must be x, y or z".into()),
    }
}
pub(super) fn ids_for(a: &Assembly, v: &J, selected: &[u32]) -> Res<Vec<u32>> {
    if v.get("ids").is_some() && opt(v, "all", false)? {
        return Err("Use either ids or all, never both".into());
    }
    let ids = if opt(v, "all", false)? {
        a.parts.iter().map(|p| p.id).collect()
    } else {
        opt(v, "ids", selected.to_vec())?
    };
    if ids.len() > 300
        || ids
            .iter()
            .enumerate()
            .any(|(i, id)| a.get(*id).is_none() || ids[..i].contains(id))
    {
        return Err("Unknown or duplicate part id".into());
    }
    Ok(ids)
}
fn catalog(s: &str) -> Res<&'static Def> {
    CATALOG
        .iter()
        .find(|d| d.sku == s)
        .ok_or_else(|| format!("Unknown sku: {s}"))
}
fn props(p: &mut Part, v: &J) -> Res<()> {
    let panel = p.def().panel();
    let rod = p.def().rod();
    if v.get("diameter").is_some() {
        let d: f32 = read(v, "diameter")?;
        let def = CATALOG
            .iter()
            .find(|x| x.rod() && x.diameter() == d)
            .filter(|_| rod)
            .ok_or("Unsupported shaft diameter")?;
        let len = p.size.y;
        p.set_sku(&def.sku);
        p.size.y = len;
    }
    if panel {
        p.size = V::new(
            opt(v, "length", p.size.x)?,
            opt(v, "thickness", p.size.y)?,
            opt(v, "width", p.size.z)?,
        );
        if !p.size.is_finite() || p.size.min_element() < 1. || p.size.max_element() > 6000. {
            return Err("Invalid board size".into());
        }
        if p.def().family == "pegboard-600" {
            p.grid = opt(v, "grid", p.grid.resolved(p.size))?;
            if !p.grid.pitch.is_finite() || p.grid.pitch < 1. || p.grid != p.grid.resolved(p.size) {
                return Err("Invalid pegboard grid".into());
            }
        }
    } else {
        if v.get("width").is_some()
            || v.get("thickness").is_some()
            || (!rod && v.get("length").is_some())
        {
            return Err("Connector sizes are fixed. Only boards and shafts can be resized".into());
        }
        if rod {
            p.size.y = opt(v, "length", p.size.y)?;
        }
    }
    if v.get("grid").is_some() && p.def().family != "pegboard-600" {
        return Err("Not a pegboard".into());
    }
    if v.get("angles").is_some() && !p.def().swivel() {
        return Err("Not a swivel".into());
    }
    p.angles = opt(v, "angles", p.angles)?;
    p.material = opt(v, "material", p.material)?;
    p.hidden = opt(v, "hidden", p.hidden)?;
    p.locked = opt(v, "locked", p.locked)?;
    Ok(())
}
fn turn(a: &mut Assembly, ids: &[u32], v: &J) -> Res<()> {
    let center = a.pivot(ids);
    if v.get("rotation").is_some() && v.get("degrees").is_some() {
        return Err("Specify rotation or degrees".into());
    }
    let mut origin = opt(v, "pivot", center)?;
    let mut shift = opt(v, "delta", V::ZERO)?;
    if v.get("position").is_some() {
        if v.get("delta").is_some() {
            return Err("Use position or delta".into());
        }
        shift = read::<V>(v, "position")? - center;
    }
    let mut q = Quat::IDENTITY;
    if v.get("degrees").is_some() {
        let degrees: f32 = read(v, "degrees")?;
        if !degrees.is_finite() || degrees.abs() > 36000. {
            return Err("Invalid angle".into());
        }
        let dir = match v["axis"].as_str() {
            Some("shaft") => {
                if let Some(s) = v.get("shaft") {
                    let p = a
                        .get(serde_json::from_value(s.clone()).map_err(|_| "Invalid shaft id")?)
                        .filter(|x| x.def().rod())
                        .ok_or("Unknown shaft")?;
                    origin = p.pos;
                    p.axis(1)
                } else {
                    if ids.len() != 1 {
                        return Err("Specify shaft id".into());
                    }
                    let t = a.quick_turn_axis(ids[0])?.ok_or("No unique shaft")?;
                    origin = t.origin;
                    t.direction
                }
            }
            Some(_) => {
                let k = axis(&v["axis"])?;
                if opt(v, "local", false)? {
                    a.get(ids[0]).unwrap().axis(k)
                } else {
                    V::AXES[k]
                }
            }
            None => read(v, "axis")?,
        };
        q = Quat::from_axis_angle(
            dir.try_normalize().ok_or("Invalid rotation axis")?,
            degrees.to_radians(),
        );
        shift += origin + q * (center - origin) - center;
    } else if v.get("rotation").is_some() {
        if ids.len() != 1 {
            return Err("Absolute Euler rotation needs one part".into());
        }
        let r = read::<V>(v, "rotation")? * std::f32::consts::PI / 180.;
        q = Quat::from_euler(glam::EulerRot::XYZ, r.x, r.y, r.z)
            * a.get(ids[0]).unwrap().q().inverse();
    } else if v.get("position").is_none() && v.get("delta").is_none() {
        return Err("Missing transform".into());
    }
    if !a.transform(ids, shift, q, 1.) {
        return Err("Transform blocked".into());
    }
    Ok(())
}
fn drill(a: &mut Assembly, ids: &[u32], v: &J, action: &str) -> Res<()> {
    if action == "from_shafts" {
        let shafts: Vec<u32> = read(v, "shafts")?;
        if shafts.is_empty()
            || shafts.len() > 300
            || shafts
                .iter()
                .any(|&i| !a.get(i).is_some_and(|p| p.def().rod()))
        {
            return Err("Select valid shafts".into());
        }
        let cuts: Vec<_> = ids
            .iter()
            .flat_map(|&i| shafts.iter().map(move |&s| (i, s)))
            .collect();
        if !a.drill_boards(&cuts, opt(v, "clearance", 0.)?) {
            return Err("Cannot drill all shaft holes".into());
        }
    } else {
        for &i in ids {
            let p = a
                .get_mut(i)
                .filter(|p| p.can_drill())
                .ok_or("Only boards can be drilled")?;
            let mut h = match action {
                "add" | "corners" => Bore {
                    id: 0,
                    axis: 1,
                    at: V::ZERO,
                    depth: 0.,
                    diameter: read(v, "diameter")?,
                },
                "edit" | "remove" => {
                    let id: usize = read(v, "hole")?;
                    let j = p
                        .bores
                        .iter()
                        .position(|h| h.id == id)
                        .ok_or("Unknown hole")?;
                    let h = p.bores.remove(j);
                    if action == "remove" {
                        continue;
                    }
                    h
                }
                _ => return Err("Unknown drill action".into()),
            };
            if v.get("axis").is_some() {
                h.axis = axis(&v["axis"])?;
            }
            h.diameter = opt(v, "diameter", h.diameter)?;
            h.depth = opt(v, "depth", h.depth)?;
            let [x, y] = plane_axes(h.axis);
            let [u, w] = if action == "edit" {
                opt(v, "at", [h.at[x], h.at[y]])?
            } else {
                read(v, "at")?
            };
            let mut points = vec![[u, w]];
            if action == "corners" || v.get("corner").is_some() {
                let dx = p.size[x] * 0.5 - u;
                let dy = p.size[y] * 0.5 - w;
                if u < 0. || w < 0. || dx < 0. || dy < 0. {
                    return Err("Invalid corner offsets".into());
                }
                points = vec![[-dx, -dy], [dx, -dy], [-dx, dy], [dx, dy]];
                if action != "corners" {
                    let n: usize = read(v, "corner")?;
                    points = vec![*points.get(n).ok_or("Corner 0..3")?]
                }
            }
            for [u, w] in points {
                if action != "edit" {
                    h.id = (p.first_hole()..p.first_hole() + MAX_BORES)
                        .find(|id| p.bores.iter().all(|b| b.id != *id))
                        .ok_or("Hole limit")?;
                }
                h.at = V::ZERO;
                h.at[x] = u;
                h.at[y] = w;
                p.bores.push(h.clone());
            }
        }
    }
    for &i in ids {
        let p = a.get(i).ok_or("Missing board")?;
        if !p.bores_valid() || !cuts_valid(p) {
            return Err("Invalid or overlapping holes".into());
        }
    }
    Ok(())
}
fn connect(a: &mut Assembly, ids: &[u32], v: &J, action: &str) -> Res<()> {
    let first = ids[0];
    match action {
        "snap" => {
            if a.snap_selection(ids, None, V::Z, 1., |p| !p.hidden) == 0 {
                return Err("No snap target".into());
            }
        }
        "solve" => {
            let targets: Vec<u32> = read(v, "targets")?;
            if targets.is_empty() || targets.iter().any(|i| a.get(*i).is_none() || *i == first) {
                return Err("Invalid targets".into());
            }
            let radius = opt(v, "radius", SNAP)?;
            if !radius.is_finite() || !(0.0..=6000.).contains(&radius) {
                return Err("Invalid radius".into());
            }
            a.solve(first, &targets, radius)?;
        }
        "link" => {
            let links: Vec<Link> = if v.get("links").is_some() {
                read(v, "links")?
            } else {
                a.suggestions(|_| true)
                    .links
                    .into_iter()
                    .filter(|l| ids.contains(&l.joint) || ids.contains(&l.shaft))
                    .collect()
            };
            if links.is_empty()
                || links.iter().any(|l| {
                    !a.get(l.joint)
                        .is_some_and(|p| p.port_ids().any(|i| i == l.port))
                        || a.get(l.shaft).is_none()
                })
                || !a.link_aligned(&links)
            {
                return Err("No matching aligned ports".into());
            }
        }
        "disconnect" => {
            if ids.iter().any(|&id| a.get(id).is_some_and(|p| p.locked)) {
                return Err("Unlock parts before disconnecting".into());
            }
            let target: Option<Link> = opt(v, "link", None)?;
            if let Some(l) = &target {
                if !ids.iter().any(|id| l.has(*id)) || !a.links.contains(l) {
                    return Err("Unknown link for selection".into());
                }
                a.links.retain(|x| x != l);
                a.axial.retain(|r| r.link != *l);
                return Ok(());
            }
            let matches = |l: &Link| ids.iter().any(|id| l.has(*id));
            a.links.retain(|l| !matches(l));
            a.unresolved.retain(|l| !matches(l));
            a.axial.retain(|r| !matches(&r.link));
            a.surfaces
                .retain(|s| !ids.contains(&s.fixed) && !ids.contains(&s.moving));
        }
        "level" => a.set_level(first, read(v, "bottom")?, &ids[1..])?,
        "gap" | "face" if ids.len() == 2 => {
            let gap = opt(v, "gap", 0.)?;
            if action == "gap" {
                a.nearest_gap(first, ids[1], gap)?
            } else {
                let face = read(v, "face")?;
                let mate = opt(v, "mate", 0)?;
                if face > 5 || mate > 5 {
                    return Err("Face 0..5".into());
                }
                a.apply_surface(
                    &Surface {
                        fixed: first,
                        moving: ids[1],
                        gap,
                        face,
                        mate,
                        nearest: false,
                        pending: false,
                    },
                    v.get("mate").is_none(),
                    true,
                )?;
            }
        }
        "axial" => {
            let link = read(v, "link")?;
            if !a.links.contains(&link) {
                return Err("Unknown link".into());
            }
            a.solve_axial(Axial {
                link,
                moving: first,
                datum: read(v, "datum")?,
                offset: read(v, "offset")?,
                pending: false,
                note: String::new(),
                residual: 0.,
            })?;
        }
        _ => return Err("Invalid connection action or selection".into()),
    }
    Ok(())
}
pub(super) fn step(
    b: &mut Bench,
    a: &mut Assembly,
    pick: &mut Vec<u32>,
    tool: &str,
    v: &J,
) -> Res<()> {
    let action = v["action"].as_str().unwrap_or("set");
    if tool == "select" && v.get("ids").is_none() && v.get("all").is_none() {
        return Err("Specify ids or all".into());
    }
    let mut ids = ids_for(a, v, pick)?;
    if ids.is_empty() && !matches!(tool, "add_parts" | "select") {
        return Err("Select parts first".into());
    }
    let old = a.clone();
    match tool {
        "select" => {}
        "add_parts" => {
            let parts = v["parts"].as_array().ok_or("Missing parts")?;
            if parts.is_empty() || parts.len() + a.parts.len() > 300 {
                return Err("Add 1..300 parts within scene limit".into());
            }
            ids.clear();
            for part in parts {
                if part.as_object().is_none_or(|fields|fields.keys().any(|k|!"sku position rotation length width thickness diameter material grid angles hidden locked".split_whitespace().any(|f|k==f))){return Err("Unknown part property".into())}
                let sku = read::<String>(part, "sku")?;
                catalog(&sku)?;
                let id = a.add(&sku, opt(part, "position", V::ZERO)?);
                let p = a.get_mut(id).ok_or("Cannot add")?;
                p.rot = opt(part, "rotation", V::ZERO)?;
                props(p, part)?;
                ids.push(id);
            }
        }
        "edit_parts" => match action {
            "delete" => {
                for &id in &ids {
                    a.remove(id)
                }
                ids.clear();
            }
            "copy" | "mirror" => {
                let mirror = if action == "mirror" {
                    Some(axis(&v["axis"])?)
                } else {
                    None
                };
                ids = a.paste(&a.subset(&ids), opt(v, "delta", V::ZERO)?, mirror)?;
            }
            "set" | "replace" => {
                for &i in &ids {
                    let p = a.get_mut(i).unwrap();
                    if action == "replace" {
                        let sku = read::<String>(v, "sku")?;
                        let d = catalog(&sku)?;
                        if p.body.is_some()
                            || d.panel() != p.def().panel()
                            || d.rod() != p.def().rod()
                        {
                            return Err("Incompatible replacement".into());
                        }
                        let size = p.size;
                        p.set_sku(&sku);
                        if d.panel() {
                            p.size = size;
                            p.grid = Default::default()
                        } else if d.rod() {
                            p.size.y = size.y;
                        }
                    }
                    props(p, v)?;
                }
            }
            _ => return Err("Unknown edit action".into()),
        },
        "transform" => {
            ids = a.move_set(&ids, opt(v, "linked", false)?);
            if ids.is_empty() {
                return Err("Cannot move selection".into());
            }
            turn(a, &ids, v)?;
        }
        "resize" => a.resize_selection(&ids, read(v, "size")?)?,
        "align" => {
            if action == "shafts" {
                a.align_shafts(&ids)?;
            } else {
                let k = axis(&v["axis"])?;
                if action == "distribute" {
                    if ids.len() < 3 || ids.iter().any(|&i| a.get(i).unwrap().group.is_some()) {
                        return Err("Select at least 3 ungrouped parts".into());
                    }
                    let pos = |i: &u32| a.get(*i).unwrap().pos[k];
                    ids.sort_by(|x, y| pos(x).total_cmp(&pos(y)));
                    let start = pos(&ids[0]);
                    let spacing = (pos(ids.last().unwrap()) - start) / (ids.len() - 1) as f32;
                    for (n, &i) in ids.iter().enumerate().skip(1).take(ids.len() - 2) {
                        a.get_mut(i).unwrap().pos[k] = start + n as f32 * spacing;
                    }
                } else {
                    let edge = match action {
                        "min" => 0,
                        "center" => 1,
                        "max" => 2,
                        _ => return Err("Use min, center, max, shafts or distribute".into()),
                    };
                    a.align_selection(&ids, k, edge)?
                }
            }
        }
        "connect" => connect(a, &ids, v, action)?,
        "drill" => drill(a, &ids, v, action)?,
        "array" => ids = a.rectangular(&ids, read(v, "counts")?, read(v, "step")?)?,
        "group" => {
            if !matches!(action, "join" | "ungroup") {
                return Err("Use join or ungroup".into());
            }
            std::mem::swap(&mut b.pick, &mut ids);
            let tip = std::mem::take(&mut b.tip);
            b.group(a, action == "join");
            std::mem::swap(&mut b.pick, &mut ids);
            let result = std::mem::replace(&mut b.tip, tip);
            if *a == old {
                return Err(result);
            }
            if let Some(name) = v
                .get("name")
                .and_then(J::as_str)
                .filter(|_| action == "join")
            {
                if name.chars().count() > 64 {
                    return Err("Group name too long".into());
                }
                for p in &mut a.parts {
                    if ids.contains(&p.id) {
                        p.group_name = name.into();
                    }
                }
            }
        }
        _ => return Err("Only canvas edits allowed in transaction".into()),
    }
    for locked in old.parts.iter().filter(|p| p.locked) {
        let mut allowed = locked.clone();
        if tool == "edit_parts" && action == "set" && v["locked"] == false {
            allowed.locked = false;
        }
        if !matches!(a.get(locked.id),Some(p) if p==locked||p==&allowed) {
            return Err(format!("Part {} is locked", locked.id));
        }
    }
    a.prune();
    if !a.valid() {
        return Err("Invalid dimensions, material, position, holes or connection".into());
    }
    if !(tool == "connect" && action == "disconnect" || tool == "edit_parts" && action == "delete")
    {
        let broken = old.links.iter().any(|l| !a.links.contains(l))
            || old.axial.iter().any(|r| {
                r.current(&old) && !a.axial.iter().any(|s| s.link == r.link && s.current(a))
            })
            || old.surfaces.iter().any(|r| {
                r.current(&old)
                    && !a
                        .surfaces
                        .iter()
                        .any(|s| s.fixed == r.fixed && s.moving == r.moving && s.current(a))
            });
        if broken {
            return Err(
                "Would break connections. Move linked parts or disconnect explicitly first".into(),
            );
        }
    }
    *pick = ids;
    Ok(())
}
