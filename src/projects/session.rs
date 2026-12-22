// The index points at a normal, independently readable .axisframe file.
// Never write back into a template, a file from Recovery, or an external revision.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
struct LastSession {
    draft: String,
    source: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}
const INDEX: &str = "LastSession.json";
pub(crate) fn editable(path: &Path, root: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("axisframe"))
        && !["Recovery", "Templates", "Components", "Trash"]
            .iter()
            .any(|d| path.starts_with(root.join(d)))
        && !path.is_symlink()
}

struct Restored {
    project: Project,
    source: Option<PathBuf>,
    draft: PathBuf,
    title: Option<String>,
}
// Never reuse another computer's absolute paths after moving a portable copy.
fn index_source(root: &Path, path: &Path) -> Option<PathBuf> {
    if cfg!(feature = "portable") {
        Some(path.strip_prefix(root).ok()?.to_owned())
    } else {
        Some(path.to_owned())
    }
}
fn source_path(root: &Path, path: PathBuf) -> Option<PathBuf> {
    if cfg!(feature = "portable") {
        if !path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return None;
        }
        Some(root.join(path))
    } else {
        Some(path)
    }
}

fn latest(root: &Path) -> Option<Restored> {
    let dir = root.join("Recovery");
    if let Some(index) = fs::read(root.join(INDEX))
        .ok()
        .and_then(|data| serde_json::from_slice::<LastSession>(&data).ok())
        && Path::new(&index.draft).file_name().and_then(|n| n.to_str())
            == Some(index.draft.as_str())
    {
        let draft = dir.join(index.draft);
        let source = index
            .source
            .and_then(|p| source_path(root, p))
            .filter(|s| editable(s, root));
        let disk = source.as_deref().and_then(|s| model::read(s).ok());
        if let Ok(p) = model::read(&draft) {
            // A crash between the two atomic writes, or an outside edit, must
            // not bind an older snapshot to the wrong version of a user file.
            let matched = source.filter(|_| disk.as_ref() == Some(&p));
            let title = index
                .title
                .filter(|name| matched.is_none() && manage::dest(root, name).is_ok());
            return Some(Restored {
                project: p,
                source: matched,
                draft,
                title,
            });
        }
        if let Some(p) = disk {
            return Some(Restored {
                project: p,
                source,
                draft,
                title: None,
            });
        }
    }
    // 0.8.1 and earlier kept recovery files without a session index.
    manage::listed(&dir).ok()?.into_iter().find_map(|draft| {
        model::read(&draft).ok().map(|project| Restored {
            project,
            source: None,
            draft,
            title: None,
        })
    })
}

impl Studio {
    pub(crate) fn resume(&mut self) {
        let Some(Restored {
            project,
            source,
            draft,
            title,
        }) = self.session_dir.as_deref().and_then(latest)
        else {
            return;
        };
        self.set_project(project, source);
        self.library.draft_name = title;
        // Keep the previous launch's recovery file intact. Allocate a new
        // snapshot only when this session first changes the project.
        self.message = if self.path.is_some() {
            tr!("已恢复上次工程", "Last project restored")
        } else {
            tr!("已恢复本地草稿", "Local draft restored")
        }
        .into();
        if let Some(root) = self.session_dir.as_deref() {
            eprintln!("AxisFrame restored {:?} from {:?}", self.path, draft);
            if !draft.is_file() || !root.join(INDEX).is_file() {
                self.recovery();
            }
        }
    }

    pub(crate) fn recovery(&mut self) {
        if self.capture.is_some() {
            return;
        }
        let Some(root) = self.session_dir.clone() else {
            // Tests may opt into an isolated recovery path without touching user data.
            if let Some(path) = &self.library.recovery {
                let _ = atomic(path, &encode(&self.project));
            }
            return;
        };
        self.autosave_error = self.checkpoint(&root).err();
        if self.autosave_error.is_some() {
            self.message = tr!("自动保存失败，请另存为", "Autosave failed. Save As…").into();
        }
    }

    fn checkpoint(&mut self, root: &Path) -> Result<(), String> {
        if !self.project.valid() {
            return Err(tr!(
                "工程内容有误，已保留上次副本",
                "Invalid project. Previous copy retained."
            )
            .into());
        }
        let dir = root.join("Recovery");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let draft = self.library.recovery.get_or_insert_with(|| {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_micros();
            let name = self
                .path
                .as_deref()
                .and_then(Path::file_stem)
                .unwrap_or_default()
                .to_string_lossy();
            dir.join(format!(
                "{stamp}-{}-{}.axisframe",
                std::process::id(),
                name.chars().take(44).collect::<String>()
            ))
        });
        let data = encode(&self.project);
        atomic(draft, &data)?;
        let changed = self.project != self.saved;
        let mut conflict = false;
        if changed
            && let Some(path) = &self.path
            && (!editable(path, root) || model::read(path).as_ref() != Ok(&self.saved))
        {
            self.path = None;
            conflict = true;
        }
        let index = LastSession {
            draft: draft.file_name().unwrap().to_string_lossy().into_owned(),
            source: self.path.as_deref().and_then(|p| index_source(root, p)),
            title: self.library.draft_name.clone(),
        };
        let json = serde_json::to_string(&index).map_err(|e| e.to_string())?;
        if fs::read_to_string(root.join(INDEX)).ok().as_ref() != Some(&json) {
            atomic(&root.join(INDEX), &json)?;
        }
        if changed && let Some(path) = &self.path {
            atomic(path, &data)?;
        }
        self.saved = self.project.clone();
        self.message = if conflict {
            tr!(
                "原文件有变化，已另存本地草稿",
                "Source changed. Saved a local draft."
            )
        } else if self.path.is_some() {
            tr!("已自动保存", "Autosaved")
        } else {
            tr!("草稿已自动保存", "Draft autosaved")
        }
        .into();
        Ok(())
    }
}

#[cfg(all(test, feature = "portable"))]
#[test]
fn portable_move_restores_only_the_local_copy() {
    let base = std::env::temp_dir().join(format!("af-portable-{}", std::process::id()));
    let root = base.join("原位置/Data");
    let moved = base.join("移动后 Data");
    let file = root.join("Projects/test.axisframe");
    fs::create_dir_all(root.join("Projects")).unwrap();
    fs::create_dir_all(root.join("Recovery")).unwrap();
    let data = include_str!("../../examples/双层贯穿与间距.axisframe");
    fs::write(&file, data).unwrap();
    let index = LastSession {
        draft: "draft.axisframe".into(),
        source: index_source(&root, &file),
        title: None,
    };
    fs::write(root.join("Recovery").join(&index.draft), data).unwrap();
    fs::write(root.join(INDEX), serde_json::to_vec(&index).unwrap()).unwrap();
    fs::rename(&root, &moved).unwrap();
    assert_eq!(
        latest(&moved).unwrap().source,
        Some(moved.join("Projects/test.axisframe"))
    );
    assert_eq!(source_path(&moved, file.clone()), None);
    assert_eq!(index_source(&moved, &file), None);
    assert_eq!(source_path(&moved, "../test.axisframe".into()), None);
    fs::remove_file(moved.join("Projects/test.axisframe")).unwrap();
    assert!(latest(&moved).unwrap().source.is_none());
    fs::remove_dir_all(base).unwrap();
}
