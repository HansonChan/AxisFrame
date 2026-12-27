use super::*;
use edit::{axis, ids_for, opt};

const SPECS: &[(&str, &str, &str)] = &[
    (
        "get_scene",
        "Read the active project, revision, connections, world XYZ (mm, Y up), Euler XYZ degrees, view and selection. Pass ids to filter, ports:true for world port axes.",
        "ids ports",
    ),
    (
        "get_selection",
        "Selected parts and sizes, optionally including ports.",
        "ports",
    ),
    (
        "get_catalog",
        "Available SKUs, templates, materials. Optional search by name or sku.",
        "query",
    ),
    (
        "project",
        "action: list | new (optional template) | open | save | save_as | delete. Use a plain name without extension in local Projects. New projects and new saves run directly. Listing, opening, overwriting and deleting existing projects require confirmation.",
        "action name template",
    ),
    (
        "select",
        "Replace selection using ids, all:true, or ids:[] to clear. Other edits default to selection.",
        "ids all",
    ),
    (
        "add_parts",
        "parts: array of {sku,position:[x,y,z],rotation:[x,y,z],length,width,thickness,diameter,material,grid,angles,hidden,locked}. Only sku required. Shaft along local Y. Board X length, Z width. Returns selected ids.",
        "parts",
    ),
    (
        "edit_parts",
        "action: set | replace (sku) | copy (delta) | mirror (axis) | delete. Dimensions in mm. angles: two swivel angles. grid: {pitch,margin,diameter} for pegboards.",
        "ids all action sku length width thickness diameter material grid angles locked hidden delta axis",
    ),
    (
        "transform",
        "delta or position of pivot. degrees with axis x/y/z, [x,y,z] direction or shaft (automatic or supply shaft id). Optional pivot world point, local:true, linked:true. rotation sets absolute XYZ Euler for one part.",
        "ids all delta position pivot degrees axis local linked shaft rotation",
    ),
    (
        "resize",
        "Resize whole selection to world size [X,Y,Z] mm. Preserve fittings, rod diameter and corner references.",
        "ids all size",
    ),
    (
        "align",
        "action: min | center | max relative to last id, or distribute centers along axis, or shafts (match parallel shaft ends).",
        "ids all action axis",
    ),
    (
        "connect",
        "action: snap | solve (targets, radius) | link (optional links [{joint,port,shaft}]) | disconnect | level (bottom) | face (face,mate indices -X,+X,-Y,+Y,-Z,+Z) | gap (mm) | axial (link, datum shaft-start/shaft-center/shaft-end, offset). For face/gap ids=[fixed,moving].",
        "ids all action targets radius links bottom face mate gap link datum offset",
    ),
    (
        "drill",
        "Boards only. action: add | corners | edit | remove | from_shafts (shafts, clearance). axis defaults y. at:[u,v] local mm in ZY/XZ/XY for X/Y/Z. Relative to center, or give corner 0..3 (--,+-,-+,++) for inward offsets. diameter, depth (0 through), hole id for edit/remove.",
        "ids all action axis at corner diameter depth hole shafts clearance",
    ),
    (
        "group",
        "action: join | ungroup. Optional name.",
        "ids all action name",
    ),
    (
        "array",
        "Rectangular XZ copies. counts:[nx,nz], step:[x,z] spacing mm.",
        "ids all counts step",
    ),
    (
        "measure",
        "Exactly two ids for closest points, distance, XYZ gaps, center delta and axis angles. Local axis/other_axis default y.",
        "ids axis other_axis",
    ),
    (
        "camera",
        "view: front/back/top/bottom/left/right/iso/fit/selection. Optional yaw, tilt, orbit:[yaw,tilt] degrees, zoom factor, pan:[x,y] points.",
        "view yaw tilt orbit zoom pan",
    ),
    (
        "display",
        "Toggle grid, dimensions, snap, wireframe, labels, gaps, ports, room. background:[r,g,b], explode 0..1.",
        "grid dimensions snap wireframe labels gaps ports room background explode",
    ),
    (
        "inspect",
        "Report overlaps, missing holes, pending and suggested connections, parts list.",
        "",
    ),
    (
        "screenshot",
        "Capture just the active canvas as PNG with local permission.",
        "",
    ),
    (
        "export",
        "Export a new local file directly. Existing exports are never overwritten. format: xlsx | csv | glb | png (drawing) | axisframe. Optional ids filter. Plain name.",
        "format name ids",
    ),
    (
        "transaction",
        "action: apply or preview with steps:[{tool,arguments}]. Canvas edits only, up to 64. Omit ids for prior selection. commit or rollback with preview_id. One undo per batch.",
        "action steps preview_id",
    ),
    (
        "history",
        "action: list | undo | redo | restore (checkpoint). Document edits only. Undo a batch once. Disk exports and camera changes are separate.",
        "action checkpoint",
    ),
];
pub(super) fn readonly(name: &str, args: &J) -> bool {
    matches!(
        name,
        "get_scene" | "get_selection" | "get_catalog" | "measure" | "inspect" | "screenshot"
    ) || (name == "history" || name == "project") && args["action"] == "list"
}
fn schema(key: &str) -> J {
    match key {
        "ids" | "shafts" | "targets" | "counts" | "background" => {
            json!({"type":"array","items":{"type":"integer"}})
        }
        "position" | "rotation" | "delta" | "size" | "pivot" | "pan" | "orbit" | "at"
        | "angles" | "step" => json!({"type":"array","items":{"type":"number"}}),
        "parts" | "links" | "steps" => json!({"type":"array","items":{"type":"object"}}),
        "degrees" | "diameter" | "thickness" | "width" | "length" | "gap" | "bottom" | "radius"
        | "offset" | "depth" | "clearance" | "yaw" | "tilt" | "zoom" | "explode" => {
            json!({"type":"number"})
        }
        "all" | "locked" | "hidden" | "linked" | "local" | "wireframe" | "dimensions"
        | "labels" | "gaps" | "snap" | "ports" | "room" => json!({"type":"boolean"}),
        "axis" => {
            json!({"oneOf":[{"type":"string"},{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}]})
        }
        "link" => json!({"type":"object"}),
        "shaft" | "hole" | "corner" | "face" | "mate" | "expected_revision" => {
            json!({"type":"integer"})
        }
        _ => json!({"type":"string"}),
    }
}
pub(super) fn list() -> J {
    let mut tools = vec![];
    for &(name, description, keys) in SPECS {
        let mut props = json!({"expected_revision":schema("expected_revision")});
        for key in keys.split_whitespace() {
            props[key] = match (name, key) {
                ("display", "grid") => json!({"type":"boolean"}),
                (_, "grid") => json!({"type":"object"}),
                ("transaction", "steps") => json!({"type":"array","minItems":1,"maxItems":64,
                    "items":{"type":"object","required":["tool","arguments"],"properties":{
                        "tool":{"type":"string","enum":["select","add_parts","edit_parts","transform","resize","align","connect","drill","group","array"]},
                        "arguments":{"type":"object"}}}}),
                _ => schema(key),
            };
        }
        let required: &[&str] = match name {
            "transaction" | "project" | "history" | "connect" | "align" | "drill" | "group" => {
                &["action"]
            }
            "export" => &["format"],
            "add_parts" => &["parts"],
            "resize" => &["size"],
            "array" => &["counts", "step"],
            _ => &[],
        };
        tools.push(json!({"name":name,"description":description,
            "inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}));
    }
    json!({"tools":tools})
}
pub(super) fn validate(name: &str, v: &J) -> Res<()> {
    let (_, _, keys) = SPECS.iter().find(|s| s.0 == name).ok_or("Unknown tool")?;
    for (k, value) in v.as_object().ok_or("Expected object")? {
        if value.is_null() {
            return Err(format!("Remove null field {k}"));
        }
        if k == "name"
            && !value.as_str().is_some_and(|s| {
                s.len() <= 128
                    && s.chars()
                        .all(|c| c.is_alphanumeric() || " -_()".contains(c))
            })
        {
            return Err("Use a plain name".into());
        }
        if k == "format"
            && !matches!(
                value.as_str(),
                Some("xlsx" | "csv" | "png" | "axisframe" | "glb")
            )
        {
            return Err("Unknown format".into());
        }
        if k != "expected_revision" && !keys.split_whitespace().any(|s| s == k) {
            return Err(format!("Unexpected argument {k}"));
        }
    }
    Ok(())
}
fn part(p: &Part, ports: bool) -> J {
    let mut obj = json!({"id":p.id,"label":p.label(),"name":p.title(),"sku":p.sku,"position":p.pos,"rotation":p.rot,"size":p.size,"material":p.finish(),"angles":p.angles,"holes":p.bores,"group":p.group,"group_name":p.group_name,"locked":p.locked,"hidden":p.hidden,"basis":p.basis,"scale":p.scale,"mirror":[p.mirror,p.flip_y,p.flip_z]});
    if p.def().family == "pegboard-600" {
        obj["grid"] = json!(p.grid)
    }
    if ports {
        obj["ports"] = J::Array(
            p.port_ids()
                .map(|k| {
                    let (at, dir) = p.port(k);
                    json!({"port":k,"at":at,"direction":dir})
                })
                .collect(),
        );
    }
    obj
}
pub(super) fn describe(a: &Assembly, ids: &[u32], ports: bool) -> J {
    let mut obj = json!({"selection":ids,"parts":a.parts.iter().filter(|p|ids.contains(&p.id)).map(|p|part(p,ports)).collect::<Vec<_>>()});
    if !ids.is_empty() {
        obj["size"] = json!(a.selected_size(ids))
    }
    obj
}
pub(super) fn query(app: &Studio, name: &str, v: &J) -> Res<J> {
    let a = app.project.assembly.as_ref().ok_or("No active assembly")?;
    let selection = &app.bench.pick;
    match name {
        "get_catalog" => {
            let search = opt(v, "query", String::new())?.to_lowercase();
            let items:Vec<_>=CATALOG.iter().filter(|d|format!("{} {} {}",d.sku,d.title(),d.english_title()).to_lowercase().contains(&search)).map(|d|json!({"sku":d.sku,"title":d.title(),"family":d.family,"size":Part::new(1,&d.sku,V::ZERO).size,"ports":d.ports.len()})).collect();
            Ok(
                json!({"catalog":items,"board_materials":Material::choices(true),"metal_materials":Material::choices(false),"templates":files::TEMPLATES}),
            )
        }
        "get_selection" => Ok(describe(a, selection, opt(v, "ports", false)?)),
        "get_scene" => {
            let ids = ids_for(a, v, &a.parts.iter().map(|p| p.id).collect::<Vec<_>>())?;
            let mut obj = describe(a, &ids, opt(v, "ports", false)?);
            obj["document"] = json!(if app.path.is_some() { "file" } else { "draft" });
            obj["selection"] = json!(selection);
            obj["name"] = json!(app.project_name());
            obj["dirty"] = json!(app.project != app.saved);
            obj["links"] = json!(a.links);
            obj["surfaces"] = json!(a.surfaces);
            obj["axial"] = json!(a.axial);
            obj["view"] = view(app);
            Ok(obj)
        }
        "measure" => {
            let ids = ids_for(a, v, selection)?;
            if ids.len() != 2 {
                return Err("Select exactly two parts".into());
            }
            let (p, q) = (a.get(ids[0]).unwrap(), a.get(ids[1]).unwrap());
            let pa = p
                .axis(if v.get("axis").is_some() {
                    axis(&v["axis"])?
                } else {
                    1
                })
                .normalize();
            let qa = q
                .axis(if v.get("other_axis").is_some() {
                    axis(&v["other_axis"])?
                } else {
                    1
                })
                .normalize();
            let angle = pa.dot(qa).clamp(-1., 1.).acos().to_degrees();
            let d = spatial::distance(p, q);
            let (x, y) = p.gap_points(q);
            Ok(
                json!({"distance":d.mm,"closest":[d.a,d.b],"gaps":(x-y).abs(),"delta":q.pos-p.pos,"center_distance":q.pos.distance(p.pos),"angle":angle,"acute_angle":angle.min(180.-angle),"overlap":d.clash}),
            )
        }
        "inspect" => {
            let s = a.suggestions(|_| true);
            Ok(
                json!({"overlaps":a.clashes().iter().map(|(i,j,k)|json!({"ids":[i,j],"kind":format!("{k:?}")})).collect::<Vec<_>>(),"missing_holes":s.cuts,"suggested":s.links,"unresolved":a.unresolved,"parts_list":a.bom(),"pending_surfaces":a.surfaces.iter().filter(|s|!s.current(a)).collect::<Vec<_>>(),"pending_axial":a.axial.iter().filter(|s|!s.current(a)).collect::<Vec<_>>()}),
            )
        }
        _ => Err("Unknown query".into()),
    }
}
fn view(app: &Studio) -> J {
    let c = app.cam;
    let b = &app.bench;
    let (bg, room) = b.background();
    json!({"yaw":c.yaw.to_degrees(),"tilt":c.tilt.to_degrees(),"zoom":c.zoom,"pan":[c.pan.x,c.pan.y],"grid":app.grid,"dimensions":app.dims,"snap":app.snap,"wireframe":b.wireframe,"labels":b.show_tags,"gaps":b.show_gaps,"ports":b.port_view,"room":room,"background":bg,"explode":b.display.exploded})
}
pub(super) fn viewport(app: &mut Studio, name: &str, v: &J, canvas: Option<Rect>) -> Res<J> {
    let a = app.project.assembly.as_ref().ok_or("No assembly")?;
    let b = &mut app.bench;
    if name == "camera" {
        let mut c = app.cam;
        let preset = opt(v, "view", String::new())?;
        use std::f32::consts::{FRAC_PI_2 as H, PI};
        (c.yaw, c.tilt) = match preset.as_str() {
            "front" => (0., 0.),
            "back" => (PI, 0.),
            "left" => (-H, 0.),
            "right" => (H, 0.),
            "top" => (0., 1.5706),
            "bottom" => (0., -1.5706),
            "iso" => Camera::ISO,
            "" | "fit" | "selection" => (c.yaw, c.tilt),
            _ => return Err("Unknown view".into()),
        };
        let [x, y] = opt(v, "orbit", [0_f32; 2])?;
        c.yaw = opt(v, "yaw", c.yaw.to_degrees())?.to_radians() + x.to_radians();
        c.tilt = opt(v, "tilt", c.tilt.to_degrees())?.to_radians() + y.to_radians();
        let zoom = opt(v, "zoom", if preset == "fit" { 1. } else { c.zoom })?;
        let [x, y] = opt(
            v,
            "pan",
            if preset == "fit" {
                [0.; 2]
            } else {
                [c.pan.x, c.pan.y]
            },
        )?;
        if !(0.01..=100.).contains(&zoom)
            || ![x, y, c.yaw, c.tilt].iter().all(|x| x.abs() < 100000.)
        {
            return Err("Invalid view".into());
        }
        if preset == "fit" {
            b.fit_canvas(a, &mut c, canvas.ok_or("Canvas hidden")?);
        } else if preset == "selection" {
            if b.pick.is_empty() {
                return Err("Empty selection".into());
            }
            b.focus_selection(a);
            c.pan = Vec2::ZERO;
        }
        if preset != "fit" || v.get("zoom").is_some() {
            c.zoom = zoom;
        }
        if preset != "selection" || v.get("pan").is_some() {
            c.pan = vec2(x, y);
        }
        app.cam = c;
    } else {
        let (rgb, room) = b.background();
        let bg = opt(v, "background", rgb)?;
        let room = opt(v, "room", room && v.get("background").is_none())?;
        let amount = opt(v, "explode", b.display.exploded)?;
        if !(0.0..=1.).contains(&amount) {
            return Err("explode must be in 0..1".into());
        }
        let flags = [
            ("grid", app.grid),
            ("dimensions", app.dims),
            ("snap", app.snap),
            ("wireframe", b.wireframe),
            ("labels", b.show_tags),
            ("gaps", b.show_gaps),
            ("ports", b.port_view),
        ]
        .map(|(s, x)| opt(v, s, x));
        let [grid, dims, snap, wire, tags, gaps, ports] = flags;
        (
            app.grid,
            app.dims,
            app.snap,
            b.wireframe,
            b.show_tags,
            b.show_gaps,
            b.port_view,
        ) = (grid?, dims?, snap?, wire?, tags?, gaps?, ports?);
        b.set_background(bg, room);
        b.display.exploded = amount;
    }
    Ok(view(app))
}
