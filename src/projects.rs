use crate::dialog::{self, Answer, Dialog, Footer};
pub(crate) mod create;
mod manage;
pub(crate) mod session;
pub(crate) mod settings;
use super::*;
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
pub struct Library {
    settings: Option<settings::Settings>,
    chooser: Option<create::Chooser>,
    pub draft_name: Option<String>,
    pub renaming: Option<Rename>,

    pub imports: Vec<Result<legacy::Imported, String>>,
    pub recovery: Option<PathBuf>,
}
impl Library {
    pub(crate) fn creating(&self) -> bool {
        self.chooser.is_some()
    }
    pub(crate) fn has_dialog(&self) -> bool {
        self.creating() || self.settings.is_some() || !self.imports.is_empty()
    }
}
pub fn folder(kind: &str) -> Result<PathBuf, String> {
    #[cfg(feature = "portable")]
    let root = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("Data");
    #[cfg(all(windows, not(feature = "portable")))]
    let root = PathBuf::from(
        std::env::var_os("LOCALAPPDATA")
            .ok_or(tr!("无法定位本地应用目录", "Local app data unavailable"))?,
    )
    .join("AxisFrame 2.0");
    #[cfg(not(any(windows, feature = "portable")))]
    let root = PathBuf::from(
        std::env::var_os("HOME").ok_or(tr!("无法定位用户目录", "Home folder unavailable"))?,
    )
    .join("Library/Application Support/AxisFrame 2.0");
    let path = root.join(kind);
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    Ok(path)
}
#[cfg(feature = "portable")]
pub fn check_data() -> Result<(), String> {
    let dir = folder("Projects")?;
    let probe = dir.join(format!(".write-{}", std::process::id()));
    let file = fs::File::create_new(&probe).map_err(|e| e.to_string())?;
    drop(file);
    fs::remove_file(probe).map_err(|e| e.to_string())
}

pub fn project_dialog() -> FileDialog {
    let dialog = FileDialog::new();
    #[cfg(feature = "portable")]
    if let Ok(dir) = folder("Projects") {
        return dialog.set_directory(dir);
    }
    dialog
}

pub fn open_dialog() -> FileDialog {
    project_dialog().add_filter(
        tr!("AxisFrame 工程或旧版备份", "AxisFrame or legacy JSON"),
        &["axisframe", "json"],
    )
}
impl Studio {
    pub(crate) fn open_preset(&mut self, preset: Project) {
        match preset.catalog_shelf() {
            Ok(project) => self.open_public_assembly(project),
            Err(e) => self.error(e),
        }
    }

    fn open_public_assembly(&mut self, project: Project) {
        if self.clear_ok() {
            self.replace(project, None);
            let a = self.project.assembly.as_ref().unwrap();
            self.bench.select_visible(a);
            let count = a.stale_count();
            if count > 0 {
                self.message = tr_format!(
                    "有 {count} 处连接需要检查，零件位置已保留",
                    "Check {count} connections. Part positions preserved."
                );
            }
        }
    }

    pub fn import_backup(&mut self, path: PathBuf) {
        let result = (|| {
            if fs::metadata(&path).map_err(|e| e.to_string())?.len() > 128 * 1024 * 1024 {
                return Err(tr!("旧版备份超过 128 MB", "Backup exceeds 128 MB").into());
            }
            legacy::import(&fs::read_to_string(path).map_err(|e| e.to_string())?)
        })();
        match result {
            Ok(items) => self.library.imports = items,
            Err(e) => self.error(e),
        }
    }
    fn detached(&mut self, p: Project, msg: String) {
        if self.clear_ok() {
            self.replace(p, None);
            if self.session_dir.is_none() {
                self.saved = if self.project.assembly.is_some() {
                    Project::default()
                } else {
                    Project::free(assembly::Assembly::default())
                };
            }
            self.message = msg;
        }
    }
    pub fn import_picker(&mut self, ctx: &Context) {
        let mut opened = false;
        let response = Dialog::Import.show(
            ctx,
            tr!("导入工程", "Import projects"),
            Footer::Cancel,
            |ui| opened = self.import_choices(ui),
        );
        if !opened && response == Answer::Cancel {
            self.library.imports.clear();
        }
    }

    fn import_choices(&mut self, ui: &mut Ui) -> bool {
        let mut pick = None;
        dialog::hint(
            ui,
            tr!(
                "选择工程打开副本，原文件会保留。",
                "Choose a project to open a copy. The original is preserved."
            ),
        );
        for (index, item) in self.library.imports.iter().enumerate() {
            match item {
                Ok(p) => {
                    let empty = assembly::Assembly::default();
                    let a = p.project.assembly.as_ref().unwrap_or(&empty);
                    let count = p.project.bom().iter().map(|(_, n)| n).sum::<usize>();
                    let info = tr_format!(
                        "{count} 件零件    ·    {} 处光轴连接    ·    {} 处表面间距",
                        "{count} parts    ·    {} shaft connections    ·    {} gaps",
                        a.links.len(),
                        a.surfaces.len()
                    );
                    ui.push_id(index, |ui| {
                        if dialog::entry(ui, &p.name, Some(&info), false).clicked() {
                            pick = Some(index);
                        }
                    });
                    for warning in &p.warnings {
                        dialog::warning(ui, warning);
                    }
                }
                Err(e) => {
                    ui.label(tr_format!(
                        "第 {} 项无法转换 · {e}",
                        "Project {} unavailable · {e}",
                        index + 1
                    ));
                }
            }
        }
        if let Some(index) = pick {
            let item = self.library.imports.swap_remove(index).unwrap();
            self.library.imports.clear();
            self.detached(
                item.project,
                tr_format!(
                    "已导入 {} · 请另存为新工程",
                    "Imported {} · save a new copy",
                    item.name
                ),
            );
            return true;
        }
        false
    }
}

// Backups are explicit selections of native files, never a scan of browser data.
fn native_backup(files: &[PathBuf]) -> Result<String, String> {
    if files.is_empty() || files.len() > 256 {
        return Err(tr!("请选择 1–256 个工程", "Select 1–256 projects").into());
    }
    let mut size = 0;
    let mut entries = vec![];
    for path in files {
        let p = model::read(path)?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let entry = serde_json::json!({"name":name,"document":serde_json::from_str::<serde_json::Value>(&encode(&p)).unwrap()});
        size += entry.to_string().len();
        if size > 127 * 1024 * 1024 {
            return Err(tr!(
                "备份过大，请分批选择",
                "Backup too large. Select fewer projects."
            )
            .into());
        }
        entries.push(entry);
    }
    Ok(
        serde_json::json!({"format":"axisframe-studio-backup","version":1,"projects":entries})
            .to_string(),
    )
}
pub struct Rename {
    pub text: String,
    pub error: Option<String>,
    pub focus: bool,
}

impl Studio {
    pub(crate) fn project_name(&self) -> Option<&str> {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem()?.to_str())
            .or(self.library.draft_name.as_deref())
    }
    pub(crate) fn suggested_filename(&self) -> String {
        format!("{}.axisframe", self.project_name().unwrap_or("AxisFrame"))
    }
    pub(crate) fn finish_rename(&mut self) -> bool {
        let Some(mut edit) = self.library.renaming.take() else {
            return true;
        };
        let input = edit.text.trim();
        let name = input.strip_suffix(".axisframe").unwrap_or(input).trim();
        if self.project_name().unwrap_or(tr!("未命名工程", "Untitled")) == input {
            return true;
        }
        if let Err(e) = self.rename_project(name) {
            edit.error = Some(e);
            edit.focus = true;
            self.library.renaming = Some(edit);
            return false;
        }
        self.recovery();
        true
    }
    fn rename_project(&mut self, name: &str) -> Result<(), String> {
        let file = manage::dest(std::path::Path::new(""), name)?;
        if let Some(old) = self.path.as_ref() {
            let to = old.with_file_name(file);
            if to == *old {
                return Ok(());
            }
            if !session::editable(
                old,
                self.session_dir
                    .as_deref()
                    .unwrap_or(std::path::Path::new("")),
            ) || model::read(old).as_ref() != Ok(&self.saved)
            {
                return Err(tr!("原文件有变化，请另存为", "File changed. Use Save As.").into());
            }
            if to.try_exists().unwrap_or(true) {
                return Err(tr!("已有同名文件，请换个名字", "Name already in use").into());
            }
            manage::move_entry(old, &to)?;
            self.path = Some(to);
        } else {
            self.library.draft_name = Some(name.to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn native_backup_round_trip() {
    let files = [
        "examples/书架.axisframe",
        "examples/双层贯穿与间距.axisframe",
    ]
    .map(PathBuf::from);
    let data = native_backup(&files).unwrap();
    let projects = legacy::import(&data).unwrap();
    assert_eq!(projects.len(), 2);
    for (entry, path) in projects.into_iter().zip(files) {
        let p = model::read(&path).unwrap();
        assert_eq!(entry.unwrap().project, p);
        assert_eq!(
            legacy::import(&encode(&p))
                .unwrap()
                .remove(0)
                .unwrap()
                .project,
            p
        );
    }
}
