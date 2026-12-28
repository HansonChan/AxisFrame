use super::*;
use crate::ui::Palette;
use shadcn_egui::{Icon, components::icon::paint_icon, icons::lucide as ic};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    General,
    Files,
    Templates,
    Backup,
    Mcp,
    Updates,
}

pub(super) struct Settings {
    section: Section,
    manager: Option<manage::Manager>,
    feedback: String,
}

impl Studio {
    pub(crate) fn open_settings(&mut self, section: Section) {
        self.library.settings = Some(Settings {
            section,
            manager: None,
            feedback: String::new(),
        });
    }

    pub(crate) fn show_templates(&mut self) {
        self.open_settings(Section::Files);
        self.library.settings.as_mut().unwrap().manager = Some(manage::Manager::new(1));
    }

    pub(crate) fn close_mcp_settings(&mut self) {
        if self
            .library
            .settings
            .as_ref()
            .is_some_and(|s| s.section == Section::Mcp)
        {
            self.library.settings = None;
        }
    }

    pub(crate) fn settings_open(&self) -> bool {
        self.library.settings.is_some()
    }

    pub(crate) fn settings_dialog(&mut self, ctx: &Context) {
        let Some(mut state) = self.library.settings.take() else {
            return;
        };
        let mut opened = false;
        let response = Dialog::Settings.show(ctx, tr!("设置", "Settings"), Footer::Close, |ui| {
            let c = Palette::of(ui);
            let bounds = ui.available_rect_before_wrap();
            let x = bounds.left() + if self.english { 204. } else { 184. };
            let mut nav = bounds;
            nav.max.x = x - 16.;
            ui.scope_builder(UiBuilder::new().max_rect(nav), |ui| {
                ui.spacing_mut().item_spacing.y = 5.;
                for (section, label, icon) in [
                    (
                        Section::General,
                        tr!("常规", "General"),
                        &ic::SLIDERS_HORIZONTAL,
                    ),
                    (
                        Section::Files,
                        tr!("本机文件", "Local files"),
                        &ic::FOLDER_OPEN,
                    ),
                    (
                        Section::Templates,
                        tr!("模板与示例", "Templates & examples"),
                        &ic::LAYOUT_TEMPLATE,
                    ),
                    (
                        Section::Backup,
                        tr!("备份与恢复", "Backup & recovery"),
                        &ic::HISTORY,
                    ),
                    (Section::Mcp, "MCP", &ic::PLUG),
                    (
                        Section::Updates,
                        tr!("软件更新", "Updates"),
                        &ic::CIRCLE_ARROW_UP,
                    ),
                ] {
                    if nav_item(ui, icon, label, section == state.section)
                        && section != state.section
                    {
                        if state.section == Section::Backup {
                            self.library.imports.clear();
                        }
                        state.section = section;
                        state.feedback.clear();
                    }
                }
            });
            ui.painter()
                .vline(x, bounds.y_range(), Stroke::new(1., c.line));
            let mut content = bounds;
            content.min.x = x + 24.;
            content.max.x -= 4.;
            ui.scope_builder(
                UiBuilder::new().max_rect(content).id_salt(state.section),
                |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 10.;
                            match state.section {
                                Section::General => self.general_settings(ui),
                                Section::Files => {
                                    heading(ui, tr!("管理本机文件", "Manage local files"));
                                    let manager = state
                                        .manager
                                        .get_or_insert_with(|| manage::Manager::new(0));
                                    if let Some(project) = manager.panel(ui, self) {
                                        self.detached(
                                            project,
                                            tr!("已打开独立副本", "Opened a copy").into(),
                                        );
                                        opened = true;
                                    }
                                }
                                Section::Templates => {
                                    opened = self.template_settings(ui, &mut state)
                                }
                                Section::Backup => {
                                    opened = self.backup_settings(ui, &mut state.feedback)
                                }
                                Section::Mcp => self.mcp_settings(ui),
                                Section::Updates => {
                                    heading(ui, tr!("版本与更新", "Version & updates"));
                                    card(ui, |ui| self.updates.version_panel(ui));
                                    ui.add_space(12.);
                                    heading(ui, tr!("更新提醒", "Update notifications"));
                                    card(ui, |ui| self.updates.preferences_panel(ui));
                                }
                            }
                            if !state.feedback.is_empty() {
                                dialog::hint(ui, &state.feedback);
                            }
                        });
                },
            );
            ui.advance_cursor_after_rect(bounds);
        });
        if !opened && response == Answer::Open {
            self.library.settings = Some(state);
        } else {
            if state.section == Section::Backup {
                self.library.imports.clear();
            }
            ctx.request_repaint();
        }
    }

    fn general_settings(&mut self, ui: &mut Ui) {
        heading(ui, tr!("语言与外观", "Language & appearance"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                field(ui, tr!("界面语言", "Language"));
                let mut english = self.english;
                choice(ui, &mut english, false, "简体中文");
                choice(ui, &mut english, true, "English");
                if english != self.english {
                    self.english = english;
                    crate::language::set(english);
                    self.bench.reset_labels();
                    self.sync_status();
                    ui.ctx().request_repaint();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                field(ui, tr!("界面主题", "Theme"));
                let mut dark = ui.visuals().dark_mode;
                choice(ui, &mut dark, false, tr!("浅色", "Light mode"));
                choice(ui, &mut dark, true, tr!("深色", "Dark mode"));
                if dark != ui.visuals().dark_mode {
                    ui.ctx().set_theme(if dark {
                        ThemePreference::Dark
                    } else {
                        ThemePreference::Light
                    });
                }
            });
        });
        ui.add_space(12.);
        heading(ui, tr!("画布", "Canvas"));
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 7.;
            ui.horizontal(|ui| {
                field(ui, tr!("视角转动方向", "Orbit direction"));
                let reverse = &mut self.bench.reverse_orbit;
                choice(ui, reverse, false, tr!("正向（默认）", "Normal (default)"));
                choice(ui, reverse, true, tr!("反向（旧版）", "Reverse (legacy)"));
            });
            ui.separator();
            let (mut rgb, mut room) = self.bench.background();
            ui.horizontal(|ui| {
                field(ui, tr!("背景样式", "Style"));
                let mut living =
                    self.bench.active_backdrop() == Some(crate::workbench::Backdrop::Room);
                if choice(ui, &mut living, true, tr!("客厅背景", "Room")) {
                    self.bench.select_backdrop(crate::workbench::Backdrop::Room);
                    room = true;
                }
                choice(ui, &mut room, false, tr!("纯色", "Solid color"));
            });
            ui.separator();
            ui.horizontal(|ui| {
                field(ui, tr!("背景颜色", "Color"));
                for (color, name) in [
                    (
                        [241, 243, 245],
                        if ui.visuals().dark_mode {
                            tr!("默认", "Auto")
                        } else {
                            tr!("浅灰", "Gray")
                        },
                    ),
                    ([255; 3], tr!("白色", "White")),
                    ([56; 3], tr!("深灰", "Dark gray")),
                ] {
                    let selected = !room && rgb == color;
                    let (rect, res) = ui.allocate_exact_size(vec2(44., 31.), Sense::click());
                    let c = Palette::of(ui);
                    ui.painter().rect_filled(
                        rect.shrink(3.),
                        5,
                        Palette::canvas_color(ui, Color32::from_rgb(color[0], color[1], color[2])),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        7,
                        Stroke::new(
                            1.5,
                            if selected || res.hovered() {
                                c.accent
                            } else {
                                c.swatch_border
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    if res
                        .on_hover_text(name)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        rgb = color;
                        room = false;
                    }
                }
                ui.add_space(4.);
                let [r, g, b, _] =
                    Palette::canvas_color(ui, Color32::from_rgb(rgb[0], rgb[1], rgb[2])).to_array();
                let mut shown = [r, g, b];
                if ui.color_edit_button_srgb(&mut shown).changed() {
                    rgb = shown;
                    room = false;
                }
                dialog::hint(ui, tr!("自定义", "Custom"));
            });
            if (rgb, room) != self.bench.background() {
                self.bench.set_background(rgb, room);
            }
            ui.separator();
            ui.horizontal(|ui| {
                field(ui, tr!("家居场景", "Home scenes"));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    self.bench.scene_picker(ui);
                });
            });
        });
        dialog::hint(
            ui,
            tr!(
                "更改立即生效，重新打开软件时保留。",
                "Changes take effect immediately and persist across sessions."
            ),
        );
    }

    fn template_settings(&mut self, ui: &mut Ui, state: &mut Settings) -> bool {
        heading(ui, tr!("个人模板", "My templates"));
        let pick = ui
            .horizontal(|ui| {
                if ui
                    .button(tr!("存为个人模板…", "Save as template…"))
                    .clicked()
                {
                    match folder("Templates") {
                        Ok(dir) => {
                            if let Some(path) = file_dialog()
                                .set_directory(dir)
                                .set_file_name(tr!("模板.axisframe", "Template.axisframe"))
                                .save_file()
                            {
                                match atomic(&path, &encode(&self.project)) {
                                    Ok(()) => {
                                        state.feedback = tr!("已存为模板", "Template saved").into();
                                        state.manager = None;
                                    }
                                    Err(e) => self.error(e),
                                }
                            }
                        }
                        Err(e) => self.error(e),
                    }
                }
                ui.button(tr!("使用个人模板…", "Use template…")).clicked()
            })
            .inner;
        if pick && self.pick_copy("Templates") {
            return true;
        }
        ui.add_space(8.);
        heading(ui, tr!("示例工程", "Examples"));
        dialog::hint(
            ui,
            tr!(
                "点击示例打开独立副本，原文件会保留。",
                "Select an example to open a separate copy."
            ),
        );
        for (label, data, bookcase) in [
            (
                tr!("层板与圆座", "Machined board and base"),
                include_str!("../../examples/交孔盲孔与圆座.axisframe"),
                false,
            ),
            (
                tr!("双层板间距", "Two panels and a shaft"),
                include_str!("../../examples/双层贯穿与间距.axisframe"),
                false,
            ),
            (
                tr!("用十字夹连接两根光轴", "Cross clamp exercise"),
                include_str!("../../examples/十字夹双轴练习.axisframe"),
                false,
            ),
            (
                tr!("两个圆座的间距", "Offset circular bases"),
                include_str!("../../examples/错位圆座-曲面间距.axisframe"),
                false,
            ),
            (
                tr!("修复旧置物架连接", "Repair an older rack"),
                include_str!("../../examples/双层置物架-约束恢复.axisframe"),
                false,
            ),
            (
                tr!("可调尺寸的书架", "Bookcase"),
                include_str!("../../examples/书架.axisframe"),
                true,
            ),
        ] {
            if example(ui, label) {
                match decode(data) {
                    Ok(p) if bookcase => self.open_preset(p),
                    Ok(p) => self.detached(p, tr_format!("示例 · {label}", "Example · {label}")),
                    Err(e) => {
                        self.error(e);
                        return false;
                    }
                }
                return true;
            }
        }
        false
    }

    fn pick_copy(&mut self, kind: &str) -> bool {
        let dir = match folder(kind) {
            Ok(d) => d,
            Err(e) => {
                self.error(e);
                return false;
            }
        };
        let Some(path) = file_dialog().set_directory(dir).pick_file() else {
            return false;
        };
        match model::read(&path) {
            Ok(p) => {
                self.detached(p, tr!("已载入独立副本", "Copy loaded").into());
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }

    fn backup_settings(&mut self, ui: &mut Ui, feedback: &mut String) -> bool {
        if !self.library.imports.is_empty() {
            if ui
                .button(tr!("返回备份与恢复", "Back to backup & recovery"))
                .clicked()
            {
                self.library.imports.clear();
                return false;
            }
            return self.import_choices(ui);
        }
        heading(ui, tr!("工程备份", "Project backups"));
        for (kind, title, description) in [
            (
                Backup::Current,
                tr!("备份当前工程…", "Back up project…"),
                tr!(
                    "将当前内容保存为 JSON 文件",
                    "Save the current project as JSON"
                ),
            ),
            (
                Backup::Selected,
                tr!("备份多个工程…", "Back up projects…"),
                tr!(
                    "选择几个工程，合并为一份备份",
                    "Combine selected projects into one backup"
                ),
            ),
            (
                Backup::All,
                tr!("备份全部本地文件…", "Back up library…"),
                tr!(
                    "包括工程、模板、组件和自动保存的草稿，不含回收站",
                    "Include projects, templates, parts and drafts, excluding trash"
                ),
            ),
        ] {
            if dialog::entry(ui, title, Some(description), false).clicked() {
                match self.export_backup(kind) {
                    Ok(true) => *feedback = tr!("已保存备份", "Backup saved").into(),
                    Ok(false) => {}
                    Err(e) => self.error(e),
                }
            }
        }
        ui.add_space(10.);
        heading(ui, tr!("恢复工程", "Recovery"));
        if dialog::entry(
            ui,
            tr!("找回自动保存的草稿…", "Recover autosave…"),
            Some(tr!(
                "以副本打开，不覆盖原工程",
                "Open a copy without overwriting the original"
            )),
            false,
        )
        .clicked()
        {
            return self.pick_copy("Recovery");
        }
        if dialog::entry(
            ui,
            tr!("从 JSON 备份恢复…", "Restore from JSON…"),
            Some(tr!(
                "选择备份文件，再选择要打开的工程副本",
                "Choose a backup, then open a project as a copy"
            )),
            false,
        )
        .clicked()
            && let Some(path) = project_dialog().add_filter("JSON", &["json"]).pick_file()
        {
            feedback.clear();
            self.import_backup(path);
            ui.ctx().request_repaint();
        }
        false
    }

    fn export_backup(&self, kind: Backup) -> Result<bool, String> {
        let (name, text) = match kind {
            Backup::Current => ("AxisFrame.json", encode(&self.project)),
            Backup::Selected => {
                let Some(files) = file_dialog().pick_files() else {
                    return Ok(false);
                };
                ("AxisFrame-backup.json", native_backup(&files)?)
            }
            Backup::All => (
                "AxisFrame-library.json",
                native_backup(&manage::library_files()?)?,
            ),
        };
        let Some(path) = FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(name)
            .save_file()
        else {
            return Ok(false);
        };
        atomic(&path, &text)?;
        Ok(true)
    }
}
enum Backup {
    Current,
    Selected,
    All,
}

pub(crate) fn heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(16.)
            .strong()
            .color(Palette::of(ui).ink),
    );
}
pub(crate) fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let c = Palette::of(ui);
    Frame::new()
        .stroke(Stroke::new(1., c.line))
        .corner_radius(10)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 12.;
            body(ui);
        });
}
fn field(ui: &mut Ui, label: &str) {
    ui.add_sized([120., 34.], Label::new(label).halign(Align::LEFT));
}
fn choice(ui: &mut Ui, value: &mut bool, option: bool, name: &str) -> bool {
    let c = Palette::of(ui);
    let selected = *value == option;
    let b = Button::new(RichText::new(name).color(if selected { c.accent } else { c.ink }))
        .fill(if selected { c.tint } else { c.soft })
        .corner_radius(7)
        .min_size(vec2(112., 34.));
    let clicked = ui.add(b).clicked();
    if clicked {
        *value = option;
    }
    clicked
}
fn nav_item(ui: &mut Ui, icon: &Icon, name: &str, selected: bool) -> bool {
    let c = Palette::of(ui);
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
    let ink = if selected { c.accent } else { c.ink };
    let p = ui.painter();
    if selected || res.hovered() || res.has_focus() {
        p.rect_filled(rect, 8, if selected { c.tint } else { c.soft });
    }
    paint_icon(
        p,
        Rect::from_center_size(rect.left_center() + vec2(20., 0.), Vec2::splat(17.)),
        icon,
        ink,
        1.8,
    );
    p.text(
        rect.left_center() + vec2(38., 0.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.),
        ink,
    );
    res.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn example(ui: &mut Ui, label: &str) -> bool {
    let c = Palette::of(ui);
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
    let p = ui.painter();
    p.rect_filled(
        rect,
        7,
        if res.hovered() || res.has_focus() {
            c.tint
        } else {
            c.soft
        },
    );
    p.text(
        rect.left_center() + vec2(12., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        c.ink,
    );
    paint_icon(
        p,
        Rect::from_center_size(rect.right_center() - vec2(19., 0.), Vec2::splat(15.)),
        &ic::CHEVRON_RIGHT,
        c.muted,
        1.7,
    );
    res.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
