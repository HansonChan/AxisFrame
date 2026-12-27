use super::*;
use edit::{ids_for, opt, read};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};
pub(super) const TEMPLATES: [&str; 5] =
    ["pegboard", "dahon", "three-tier", "two-tier", "five-tier"];
pub(super) fn stamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}
fn dir(root: &Path, kind: &str) -> Res<PathBuf> {
    let d = root.join(kind);
    if d.is_symlink() {
        return Err("Linked directories are not allowed".into());
    }
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}
fn leaf(root: &Path, kind: &str, name: &str, ext: &str) -> Res<PathBuf> {
    if name.is_empty()
        || name.len() > 128
        || name.trim() != name
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || " -_()".contains(c))
    {
        return Err("Use a plain file name without extension or path".into());
    }
    let path = dir(root, kind)?.join(format!("{name}.{ext}"));
    if path.is_symlink() || path.exists() && !path.is_file() {
        return Err("Unsafe file".into());
    }
    Ok(path)
}
pub(super) fn names(root: &Path, kind: &str) -> Res<Vec<String>> {
    let mut items = fs::read_dir(dir(root, kind)?)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            if !e.file_type().ok()?.is_file() {
                return None;
            }
            let name = e
                .file_name()
                .into_string()
                .ok()?
                .strip_suffix(".axisframe")?
                .to_string();
            if kind == "MCP-History"
                && !name.split_once('-').is_some_and(|(time, _)| {
                    time.len() >= 19 && time.bytes().all(|x| x.is_ascii_digit())
                })
            {
                return None;
            }
            Some(name)
        })
        .collect::<Vec<_>>();
    items.sort_unstable_by(|x, y| y.cmp(x));
    Ok(items)
}
pub(super) fn backup(root: &Path, p: &Project, title: Option<&str>) -> Res<String> {
    let title = title
        .unwrap_or("AxisFrame")
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
        .take(20)
        .collect::<String>();
    let id = format!(
        "{}-{}-{}",
        stamp(),
        p.assembly.as_ref().map_or(0, |a| a.parts.len()),
        title.trim()
    );
    let path = leaf(root, "MCP-History", &id, "axisframe")?;
    let data = encode(p);
    if !p.valid() || decode(&data).is_err() {
        return Err("Could not verify recovery point".into());
    }
    atomic(&path, &data)?;
    for old in names(root, "MCP-History")?.iter().skip(30) {
        if let Ok(file) = leaf(root, "MCP-History", old, "axisframe") {
            let _ = fs::remove_file(file);
        }
    }
    Ok(id)
}
pub(super) fn restore(root: &Path, id: &str) -> Res<Project> {
    crate::model::read(&leaf(root, "MCP-History", id, "axisframe")?)
}
pub(super) fn draft(app: &mut Studio) {
    // Standard recovery normally writes through to the original file.
    if app.path.is_some() {
        app.library.draft_name = app.project_name().map(str::to_owned);
        app.path = None;
        app.library.recovery = None;
    }
}
// Shared by the permission check and the writer so the dialog always names
// the actual destination, including the implicit name used by Save.
pub(super) fn project_name(app: &Studio, v: &J) -> Res<String> {
    opt(
        v,
        "name",
        if v["action"] == "save" {
            app.project_name().unwrap_or("AxisFrame").to_owned()
        } else {
            "AxisFrame".to_owned()
        },
    )
}
pub(super) fn project_file(root: &Path, name: &str) -> Res<PathBuf> {
    leaf(root, "Projects", name, "axisframe")
}

// Publish only to an unused name. A file arriving between the initial
// existence check and the write must never be silently overwritten.
fn create_file(path: &Path, data: &[u8]) -> Res<()> {
    use std::io::Write;
    let mut file = fs::File::create_new(path).map_err(|e| e.to_string())?;
    if let Err(err) = file.write_all(data).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(err.to_string());
    }
    Ok(())
}
pub(super) fn project(root: &Path, app: &mut Studio, v: &J, approved: bool) -> Res<J> {
    let action = read::<String>(v, "action")?;
    let name = project_name(app, v)?;
    if action == "list" {
        return Ok(json!({"projects":names(root,"Projects")?,"templates":TEMPLATES}));
    }
    let target = project_file(root, &name)?;
    match action.as_str() {
        "open" | "new" => {
            let (p, path) = if action == "open" {
                if v.get("name").is_none() {
                    return Err("Specify project name".into());
                }
                (crate::model::read(&target)?, Some(target))
            } else if let Some(t) = v.get("template") {
                let i = TEMPLATES
                    .iter()
                    .position(|&s| s == t)
                    .ok_or("Unknown template")?;
                (
                    crate::projects::create::public_templates()
                        .into_iter()
                        .nth(i)
                        .unwrap()
                        .1?,
                    None,
                )
            } else {
                (Project::free(Assembly::default()), None)
            };
            let id = backup(root, &app.project, app.project_name())?;
            app.replace(p, path);
            if action == "new" && v.get("name").is_some() {
                app.library.draft_name = Some(name);
                app.recovery();
            }
            return Ok(
                json!({"name":app.project_name(),"checkpoint":id,"parts":app.project.assembly.as_ref().map(|a|a.parts.len())}),
            );
        }
        "save" | "save_as" => {
            if action == "save_as" && v.get("name").is_none() {
                return Err("Specify name".into());
            }
            let data = encode(&app.project);
            if target.exists() {
                if !approved {
                    return Err(
                        "The destination now exists. Choose a new name or confirm replacement"
                            .into(),
                    );
                }
                let previous = crate::model::read(&target)?;
                backup(root, &previous, Some(&name))?;
                atomic(&target, &data)?;
            } else {
                create_file(&target, data.as_bytes())?;
            }
            app.path = Some(target);
            app.saved = app.project.clone();
            app.library.draft_name = None;
            app.recovery();
        }
        "delete" => {
            if v.get("name").is_none() || app.path.as_ref() == Some(&target) {
                return Err("Specify a non-active project".into());
            }
            let previous = crate::model::read(&target)?;
            let id = backup(root, &previous, Some(&name))?;
            let trash = dir(root, "Trash")?.join(format!("{id}-{name}.axisframe"));
            fs::rename(target, trash).map_err(|e| e.to_string())?;
            return Ok(json!({"moved_to_trash":name,"checkpoint":id}));
        }
        _ => return Err("Unknown project action".into()),
    }
    Ok(json!({"saved":name}))
}
pub(super) fn export(root: &Path, app: &Studio, v: &J) -> Res<J> {
    let format = read::<String>(v, "format")?;
    if !matches!(
        format.as_str(),
        "xlsx" | "csv" | "png" | "axisframe" | "glb"
    ) {
        return Err("Unknown format".into());
    }
    let name = opt(
        v,
        "name",
        app.project_name().unwrap_or("AxisFrame").to_string(),
    )?;
    let file = leaf(root, "Exports", &name, &format)?;
    let a = app.project.assembly.as_ref().ok_or("No assembly")?;
    let ids = ids_for(a, v, &a.parts.iter().map(|p| p.id).collect::<Vec<_>>())?;
    if ids.is_empty() {
        return Err("No parts to export".into());
    }
    let sub = a.subset(&ids);
    let bytes = match format.as_str() {
        "xlsx" => crate::export::workbook(&sub).map_err(|e| e.to_string())?,
        "csv" => Project::free(sub).csv().into_bytes(),
        "png" => crate::export::layout(&sub)?,
        "axisframe" => encode(&Project::free(sub)).into_bytes(),
        "glb" => assembly_glb(&sub)?,
        _ => unreachable!(),
    };
    if file.exists() {
        return Err("Export exists. Choose a new name".into());
    }
    create_file(&file, &bytes)?;
    Ok(json!({"file":format!("Exports/{name}.{format}"),"bytes":bytes.len()}))
}
pub(super) fn screenshot(image: &ColorImage, r: Rect, scale: f32) -> Res<J> {
    use base64::Engine;
    if !r.is_positive()
        || r.min.x < 0.
        || r.min.y < 0.
        || r.max.x * scale > image.width() as f32
        || r.max.y * scale > image.height() as f32
    {
        return Err("Canvas changed. Retry".into());
    }
    let crop = image.region(&r, Some(scale));
    let mut bytes = vec![];
    let mut enc = png::Encoder::new(&mut bytes, crop.width() as u32, crop.height() as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .map_err(|e| e.to_string())?
        .write_image_data(bytemuck::cast_slice(&crop.pixels))
        .map_err(|e| e.to_string())?;
    Ok(
        json!({"width":crop.width(),"height":crop.height(),"png":base64::engine::general_purpose::STANDARD.encode(bytes)}),
    )
}

// Compose the native single-part export into separate, movable glTF nodes.
// Keep each part's material (especially the translucent panels) and mm-to-m scale.
fn assembly_glb(a: &Assembly) -> Res<Vec<u8>> {
    use gltf::binary::{Glb, Header};
    let mut bin = Vec::new();
    let mut nodes = vec![];
    let mut meshes = vec![];
    let mut views = vec![];
    let mut accessors = vec![];
    let mut materials = vec![];
    for (n, p) in a.parts.iter().enumerate() {
        let bytes = component_glb(p);
        let glb = Glb::from_slice(&bytes).map_err(|e| e.to_string())?;
        let doc: J = serde_json::from_slice(&glb.json).map_err(|e| e.to_string())?;
        let mut view = doc["bufferViews"][0].clone();
        view["byteOffset"] = json!(bin.len());
        views.push(view);
        let first = accessors.len();
        for mut accessor in read::<Vec<J>>(&doc, "accessors")? {
            accessor["bufferView"] = json!(n);
            accessors.push(accessor);
        }
        let mut mesh = doc["meshes"][0].clone();
        mesh["primitives"][0]["material"] = json!(n);
        mesh["primitives"][0]["attributes"] =
            json!({"POSITION":first,"NORMAL":first+1,"COLOR_0":first+2});
        meshes.push(mesh);
        materials.push(doc["materials"][0].clone());
        nodes.push(json!({"mesh":n,"name":p.label(),"translation":p.pos*0.001,"rotation":p.q().to_array()}));
        let payload = glb.bin.ok_or("Missing mesh")?;
        if bin.len() + payload.len() > 256 * 1024 * 1024 {
            return Err("Export exceeds 256 MB. Select fewer parts".into());
        }
        bin.extend_from_slice(&payload);
    }
    let doc = json!({"asset":{"version":"2.0","generator":"AxisFrame 2.0"},"scene":0,"scenes":[{"nodes":(0..nodes.len()).collect::<Vec<_>>()}],"nodes":nodes,"meshes":meshes,"accessors":accessors,"bufferViews":views,"materials":materials,"buffers":[{"byteLength":bin.len()}]});
    let data = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    let glb = Glb {
        header: Header {
            magic: *b"glTF",
            version: 2,
            length: (28 + data.len().next_multiple_of(4) + bin.len()) as u32,
        },
        json: data.into(),
        bin: Some(bin.into()),
    };
    glb.to_vec().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assembly_export_preserves_nodes_and_materials() {
        let mut a = Assembly::default();
        a.add("SHAFT-10-500", V::ZERO);
        let i = a.add("PANEL-001", V::Y * 500.);
        a.get_mut(i).unwrap().material = Material::Acrylic;
        let bytes = assembly_glb(&a).unwrap();
        let parsed = gltf::Gltf::from_slice(&bytes).unwrap();
        assert_eq!(parsed.nodes().count(), 2);
        assert_eq!(parsed.materials().count(), 2);
        assert_eq!(
            parsed.nodes().nth(1).unwrap().transform().decomposed().0,
            [0., 0.5, 0.]
        );
    }
    #[test]
    fn new_file_never_replaces_a_concurrent_save() {
        let path = std::env::temp_dir().join(format!("axis-create-{}", stamp()));
        create_file(&path, b"original").unwrap();
        assert!(create_file(&path, b"replacement").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn paths_and_checkpoint_rotation() {
        let r = std::env::temp_dir().join(format!("axis-checkpoint-{}", stamp()));
        std::fs::create_dir(&r).unwrap();
        for invalid in ["../x", "/tmp/demo", "", r"C:\data", "x.txt", " a", " x\n"] {
            assert!(leaf(&r, "Projects", invalid, "axisframe").is_err());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&r, r.join("Projects")).unwrap();
            assert!(leaf(&r, "Projects", "other", "axisframe").is_err());
        }
        let p = Project::free(Assembly::default());
        let first = backup(&r, &p, Some("测试架")).unwrap();
        for _ in 0..30 {
            backup(&r, &p, Some("测试架")).unwrap();
        }
        let list = names(&r, "MCP-History").unwrap();
        assert_eq!(list.len(), 30);
        assert!(!list.contains(&first));
        assert_eq!(restore(&r, &list[0]).unwrap(), p);
        std::fs::remove_dir_all(r).unwrap();
    }
}
