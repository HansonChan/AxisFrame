use super::*;
use std::{fs, path::PathBuf};
struct Storage(PathBuf);
impl Storage {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "af-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(dir.join("Recovery")).unwrap();
        Self(dir)
    }
    fn start(&self) -> Harness {
        let mut h = studio();
        h.app.session_dir = Some(self.0.clone());
        h.app.resume();
        h.tick(vec![]);
        h.tick(vec![]);
        h
    }
}
impl Drop for Storage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn metal_match_shafts_autosave_restart_undo() {
    let dir = Storage::new();
    let mut a = Assembly::default();
    let x = a.add("SHAFT-10-500", V::Y * 70.);
    let y = a.add("SHAFT-10-500", V::X * 80.);
    a.get_mut(y).unwrap().size.y = 387.;
    let mut h = dir.start();
    h.app.replace(Project::free(a.clone()), None);
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("R-001");
    let pt = h.labels["R-002"];
    h.drag(pt, pt, true);
    h.click("属性");
    h.click("对齐并等长");
    assert_eq!(h.a().get(x).unwrap().size.y, 387.);
    assert_eq!(h.a().get(x).unwrap().pos, V::ZERO);
    assert_eq!(h.app.undo.len(), 1);
    let r = dir.start();
    assert_eq!(r.app.project, h.app.project);
    assert!(r.app.path.is_none());
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &a);
    assert_eq!(dir.start().a(), &a);
}
#[test]
fn metal_autosave_named_and_external_conflict() {
    let dir = Storage::new();
    let f = dir.0.join("工程.axisframe");
    let p = Project::default().as_assembly().unwrap();
    atomic(&f, &encode(&p)).unwrap();
    let mut h = dir.start();
    h.app.load(f.clone());
    h.app.pending = Some(p.clone());
    h.app.project.width = 990;
    h.app.commit();
    assert_eq!(read(&f).unwrap().width, 990);
    let mut h = dir.start();
    assert_eq!(h.app.path.as_ref(), Some(&f));
    assert_eq!(h.app.project.width, 990);
    atomic(&f, &encode(&p)).unwrap();
    h.app.pending = Some(h.app.project.clone());
    h.app.project.width = 1100;
    h.app.on_exit();
    assert_eq!(read(&f).unwrap(), p);
    let mut r = dir.start();
    assert!(r.app.path.is_none());
    assert_eq!(r.app.project.width, 1100);
    r.app.replace(Project::free(Assembly::default()), None);
    assert!(dir.start().a().parts.is_empty());
}
#[test]
fn metal_resume_legacy_template_and_io_failure() {
    let dir = Storage::new();
    let f = dir.0.join("Recovery/legacy.axisframe");
    let p = Project::default();
    atomic(&f, &encode(&p)).unwrap();
    atomic(&dir.0.join("Recovery/broken.axisframe"), "broken").unwrap();
    let mut h = dir.start();
    assert_eq!(h.app.project, p.as_assembly().unwrap());
    let tpl = dir.0.join("Templates/shelf.axisframe");
    fs::create_dir_all(tpl.parent().unwrap()).unwrap();
    atomic(&tpl, &encode(&p)).unwrap();
    h.app.load(tpl.clone());
    assert!(h.app.path.is_none());
    assert_eq!(h.a().parts.len(), 39);
    h.app.pending = Some(h.app.project.clone());
    h.app.project.width = 880;
    h.app.commit();
    assert_eq!(read(&tpl).unwrap(), p);
    assert_eq!(read(&f).unwrap(), p);
    h.app.session_dir = Some(f);
    h.app.pending = Some(h.app.project.clone());
    h.app.project.width = 910;
    h.app.commit();
    assert!(h.app.autosave_error.is_some());
    assert_ne!(h.app.project, h.app.saved);
    assert_eq!(dir.start().app.project.width, 880);
}

#[test]
fn metal_rename_draft_inline_resume_cancel_and_blur() {
    let dir = Storage::new();
    let mut h = dir.start();
    h.size = vec2(1190., 720.);
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("未命名工程");
    h.tick(vec![Event::Text("我的书架".into())]);
    h.key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app.project_name(), Some("我的书架"));
    assert_eq!(h.app.suggested_filename(), "我的书架.axisframe");
    assert!(h.app.path.is_none());
    let mut h = dir.start();
    assert_eq!(h.app.project_name(), Some("我的书架"));
    h.click("重命名工程");
    h.tick(vec![Event::Text("取消改名".into())]);
    h.key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app.project_name(), Some("我的书架"));
    h.click("我的书架");
    h.tick(vec![Event::Text("新名字.axisframe".into())]);
    h.drag(pos2(7., 15.), pos2(7., 15.), false);
    assert_eq!(h.app.project_name(), Some("新名字"));
    h.app.replace(Project::free(Assembly::default()), None);
    assert_eq!(h.app.project_name(), None);
}
#[test]
fn metal_rename_file_retains_data_and_checks_conflicts() {
    let dir = Storage::new();
    let mut h = dir.start();
    let f = dir.0.join("文件.axisframe");
    let to = dir.0.join("移动架.axisframe");
    let conflict = dir.0.join("同名.axisframe");
    let p = Project::default().as_assembly().unwrap();
    atomic(&f, &encode(&p)).unwrap();
    atomic(&conflict, "keep").unwrap();
    h.app.load(f.clone());
    h.tick(vec![]);
    h.tick(vec![]);
    for bad in ["同名", "../路径", "  "] {
        h.click("文件");
        h.tick(vec![Event::Text(bad.into())]);
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.app.library.renaming.as_ref().unwrap().error.is_some());
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(fs::read_to_string(&conflict).unwrap(), "keep");
        assert!(f.is_file());
    }
    h.click("重命名工程");
    h.tick(vec![Event::Text("移动架".into())]);
    h.key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app.path.as_ref(), Some(&to));
    assert!(!f.exists());
    assert_eq!(crate::model::read(&to).unwrap(), p);
    h.app.pending = Some(h.app.project.clone());
    h.app.project.width = 987;
    h.app.commit();
    assert_eq!(crate::model::read(&to).unwrap(), h.app.project);
    assert_eq!(dir.start().app.path, Some(to.clone()));
    atomic(&to, &encode(&p)).unwrap();
    h.click("移动架");
    h.tick(vec![Event::Text("冲突".into())]);
    h.key(Key::Enter, Modifiers::NONE);
    assert!(h.app.library.renaming.as_ref().unwrap().error.is_some());
    assert_eq!(crate::model::read(&to).unwrap(), p);
}
