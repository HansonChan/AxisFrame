use super::*;
use std::path::Path;
const DIRS: [&str; 5] = ["Projects", "Templates", "Components", "Recovery", "Trash"];
#[derive(Default)]
pub(super) struct Manager {
    tab: usize,
    files: Vec<PathBuf>,
    selected: Option<PathBuf>,
    name: String,
    search: String,
    message: String,
}
pub(super) fn listed(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = vec![];
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let f = entry.map_err(|e| e.to_string())?;
        if f.file_type().map_err(|e| e.to_string())?.is_file()
            && f.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("axisframe"))
        {
            files.push(f.path());
        }
    }
    files.sort_by_cached_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
    Ok(files)
}
pub(super) fn dest(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.len() > 210
        || name.contains(['/', ':', '\\'])
        || name.chars().any(char::is_control)
    {
        return Err(tr!("名称无效或过长", "Invalid or long name").into());
    }
    Ok(dir.join(format!("{name}.axisframe")))
}
// Same volume, exclusive destination. Never replace an existing entry.
pub(super) fn move_entry(from: &Path, to: &Path) -> Result<(), String> {
    if !from.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(tr!("源文件不可用", "Missing file").into());
    }
    fs::hard_link(from, to).map_err(|e| e.to_string())?;
    fs::remove_file(from).map_err(|e| e.to_string())
}
fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn trash_name(tab: usize, p: &Path) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros();
    format!("{tab}-{now}-{}", stem(p))
}
fn restore(p: &Path) -> Option<(usize, &str)> {
    let mut fields = p.file_stem()?.to_str()?.splitn(3, '-');
    let tab = fields.next()?.parse().ok()?;
    fields.next()?.parse::<u128>().ok()?;
    (tab < 4).then_some((tab, fields.next()?))
}
fn save_new(dir: &Path, name: &str, p: &Project) -> Result<(), String> {
    let file = dest(dir, name)?;
    let temp = dir.join(format!(
        ".new-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    atomic(&temp, &encode(p))?;
    let result = fs::hard_link(&temp, file).map_err(|e| e.to_string());
    let _ = fs::remove_file(&temp);
    result
}
impl Manager {
    fn refresh(&mut self) {
        self.selected = None;
        self.files.clear();
        self.name.clear();
        self.search.clear();
        self.message.clear();
        match folder(DIRS[self.tab]).and_then(|path| listed(&path)) {
            Ok(v) => self.files = v,
            Err(e) => self.message = e,
        }
    }
    fn actions(&mut self, ui: &mut Ui, app: &Studio) -> Result<Option<Project>, String> {
        let c = crate::ui::Palette::of(ui);
        ui.horizontal_wrapped(|ui| {
            for (i, label) in [
                tr!("工程", "Projects"),
                tr!("模板", "Templates"),
                tr!("组件", "Parts"),
                tr!("自动保存", "Recovery"),
                tr!("回收站", "Trash"),
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_value(&mut self.tab, i, *label).clicked() {
                    self.refresh();
                }
            }
        });
        ui.horizontal(|ui| {
            let r = ui.add_sized(
                [ui.available_width() - 100., 32.],
                TextEdit::singleline(&mut self.search)
                    .hint_text(tr!("搜索名称", "Search by name"))
                    .margin(Margin::symmetric(9, 6)),
            );
            if r.changed() {
                self.selected = None;
                self.name.clear();
                self.message.clear();
            }
            if ui.button(tr!("刷新", "Refresh")).clicked() {
                self.refresh();
            }
        });
        let search = self.search.to_lowercase();
        let mut open = false;
        Frame::new()
            .stroke(Stroke::new(1., c.line))
            .corner_radius(9)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                ScrollArea::vertical()
                    .id_salt(("files", self.tab))
                    .max_height((ui.ctx().content_rect().height() - 455.).clamp(140., 278.))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut any = false;
                        for file in &self.files {
                            let title = stem(file);
                            if !title.to_lowercase().contains(&search) {
                                continue;
                            }
                            any = true;
                            let row = dialog::entry(
                                ui,
                                &title,
                                None,
                                self.selected.as_ref() == Some(file),
                            );
                            if row.clicked() {
                                open = row.double_clicked();
                                self.selected = Some(file.clone());
                                self.name = if self.tab == 4 {
                                    restore(file).map_or(title, |(_, name)| name.into())
                                } else {
                                    title
                                };
                                self.message.clear();
                            }
                        }
                        if !any {
                            ui.vertical_centered(|ui| {
                                ui.add_space(55.);
                                dialog::hint(
                                    ui,
                                    if search.is_empty() {
                                        tr!("这里还没有文件", "No files here yet")
                                    } else {
                                        tr!("没有找到匹配的文件", "No matching files")
                                    },
                                );
                            });
                        }
                    });
            });
        let dir = folder(DIRS[self.tab])?;
        ui.add_enabled_ui(self.tab == 0 || self.selected.is_some(), |ui| {
            ui.horizontal(|ui| {
                ui.label(tr!("名称", "Name"));
                ui.add(
                    TextEdit::singleline(&mut self.name)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(9, 6)),
                );
            });
        });
        ui.horizontal_wrapped(|ui| -> Result<_, String> {
            if self.tab == 0
                && ui
                    .button(tr!("保存当前工程副本", "Save current copy"))
                    .clicked()
            {
                save_new(&dir, &self.name, &app.project)?;
                self.refresh();
            }
            if let Some(p) = self.selected.clone() {
                if open {
                    return model::read(&p).map(Some);
                }
                let protected =
                    [app.path.as_ref(), app.library.recovery.as_ref()].contains(&Some(&p));
                if protected {
                    ui.label(tr!("当前文件受保护", "Current file protected"));
                } else if self.tab == 4 {
                    if ui.button(tr!("还原", "Restore")).clicked() {
                        let (tab, _) = restore(&p).ok_or(tr!("无法识别来源", "Unknown source"))?;
                        move_entry(&p, &dest(&folder(DIRS[tab])?, &self.name)?)?;
                        self.tab = tab;
                        self.refresh();
                    }
                } else {
                    if ui
                        .add_enabled(
                            !self.name.trim().is_empty() && self.name.trim() != stem(&p),
                            Button::new(tr!("重命名", "Rename")),
                        )
                        .clicked()
                    {
                        move_entry(&p, &dest(&dir, &self.name)?)?;
                        self.refresh();
                    }
                    if ui
                        .add(Button::new(
                            RichText::new(tr!("移入回收站", "Move to trash")).color(
                                if ui.visuals().dark_mode {
                                    Color32::LIGHT_RED
                                } else {
                                    Color32::from_rgb(178, 46, 46)
                                },
                            ),
                        ))
                        .clicked()
                    {
                        move_entry(
                            &p,
                            &folder("Trash")?
                                .join(format!("{}.axisframe", trash_name(self.tab, &p))),
                        )?;
                        self.refresh();
                    }
                }
            }
            if ui
                .button(tr!("备份全部本地文件…", "Back up library…"))
                .clicked()
            {
                let mut files = vec![];
                for kind in &DIRS[..4] {
                    files.extend(listed(&folder(kind)?)?);
                }
                let text = native_backup(&files)?;
                if let Some(path) = FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .set_file_name("AxisFrame-library.json")
                    .save_file()
                {
                    atomic(&path, &text)?;
                    self.message = tr_format!("已备份 {} 份", "Backed up {} files", files.len());
                }
            }
            Ok(None)
        })
        .inner
    }
}
impl Studio {
    pub(crate) fn manage(&mut self, ctx: &Context) -> bool {
        let Some(mut m) = self.library.manager.take() else {
            return false;
        };
        let mut open = None;
        let response = Dialog::Library.show(
            ctx,
            tr!("管理本机文件", "Local library"),
            Footer::OpenCopy(m.selected.is_some()),
            |ui| {
                match m.actions(ui, self) {
                    Ok(p) => open = p,
                    Err(e) => m.message = e,
                }
                if !m.message.is_empty() {
                    dialog::hint(ui, &m.message);
                }
            },
        );
        if response == Answer::Apply
            && let Some(path) = &m.selected
        {
            match model::read(path) {
                Ok(p) => open = Some(p),
                Err(e) => m.message = e,
            }
        }
        if let Some(p) = open {
            self.detached(p, tr!("已打开独立副本", "Opened a copy").into());
        } else if response != Answer::Cancel {
            self.library.manager = Some(m);
        }
        if self.library.manager.is_none() {
            ctx.request_repaint();
        }
        true
    }
    pub(crate) fn show_templates(&mut self) {
        let mut m = Manager {
            tab: 1,
            ..Default::default()
        };
        m.refresh();
        self.library.manager = Some(m);
    }
    pub(super) fn show_manager(&mut self) {
        let mut m = Manager::default();
        m.refresh();
        self.library.manager = Some(m);
    }
}
#[cfg(test)]
#[test]
fn local_library_roundtrip() {
    let dir = std::env::temp_dir().join(format!(
        "axis-library-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let p = Project::default();
    save_new(&dir, "第一份", &p).unwrap();
    assert!(save_new(&dir, "第一份", &p).is_err());
    assert!(dest(&dir, "../escape").is_err());
    let file = listed(&dir).unwrap().remove(0);
    let renamed = dest(&dir, "第二份").unwrap();
    move_entry(&file, &renamed).unwrap();
    let bin = dest(&dir, &trash_name(1, &renamed)).unwrap();
    move_entry(&renamed, &bin).unwrap();
    assert_eq!(restore(&bin), Some((1, "第二份")));
    move_entry(&bin, &renamed).unwrap();
    assert_eq!(model::read(&renamed).unwrap(), p);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(test)]
#[test]
fn migrate_saved_template_snapshots() {
    let Some(file) = std::env::var_os("AXISFRAME_TEMPLATE_BACKUP") else {
        return;
    };
    let out = PathBuf::from(std::env::var_os("AXISFRAME_TEMPLATE_OUTPUT").unwrap());
    let data = fs::read_to_string(file).unwrap();
    let source: serde_json::Value = serde_json::from_str(&data).unwrap();
    let imported = legacy::import(&data).unwrap();
    assert_eq!(imported.len(), source["projects"].as_array().unwrap().len());
    for (i, item) in imported.into_iter().enumerate() {
        let item = item.unwrap();
        let s = &source["projects"][i]["snapshot"];
        let a = item.project.assembly.as_ref().unwrap();
        println!(
            "{} parts={} links={} surfaces={} stale={} reference={} {:?}",
            item.name,
            a.parts.len(),
            a.links.len(),
            a.surfaces.len(),
            a.stale_count(),
            a.reference.is_some(),
            item.warnings
        );
        assert_eq!(
            a.parts.len() + s["deletedIds"].as_array().unwrap().len(),
            31 + s["addedParts"].as_array().unwrap().len()
        );
        assert!(a.valid() && a.parts.iter().all(|p| p.body.is_none()));
        save_new(&out, &item.name, &item.project).unwrap();
        assert_eq!(
            model::read(&dest(&out, &item.name).unwrap()).unwrap(),
            item.project
        );
    }
}
