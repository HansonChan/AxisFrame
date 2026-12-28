#[path = "menus.rs"]
mod menus;
use super::*;
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use shadcn_egui::{
    Icon,
    components::{
        button::{Button as Btn, ButtonSize as Size, ButtonVariant as Variant},
        icon::paint_icon,
        input::Input,
        switch::Switch,
    },
    icons::lucide as ic,
};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Pane {
    Library,
    View,
    Tree,
    Props,
    List,
}
use Pane::*;
pub(crate) type Docks = DockState<Pane>;

fn layout(width: f32, free: bool) -> Docks {
    let mut dock = DockState::new(vec![View]);
    let tree = dock.main_surface_mut();
    let [center, _] = tree.split_right(
        NodeIndex::root(),
        1. - 312. / width,
        if free {
            vec![Tree, Props, List]
        } else {
            vec![Props, List]
        },
    );
    tree.split_left(center, 270. / (width - 292.), vec![Library]);
    dock
}
fn dock_style(ui: &Ui) -> egui_dock::Style {
    let colors = crate::ui::Palette::of(ui);
    let mut s = egui_dock::Style::from_egui(ui.style());
    s.separator.width = 1.;
    s.separator.extra_interact_width = 6.;
    s.separator.color_idle = colors.line;
    s.separator.color_hovered = colors.accent;
    s.separator.color_dragged = GREEN;
    s.tab_bar.bg_fill = colors.panel;
    s.tab_bar.height = 42.;
    s.tab_bar.hline_color = colors.line;
    s.tab_bar.inner_margin = Margin::symmetric(9, 0);
    s.tab_bar.corner_radius = CornerRadius::ZERO;
    s.tab.tab_body.inner_margin = Margin::ZERO;
    s.tab.tab_body.bg_fill = colors.panel;
    s.tab.tab_body.stroke = Stroke::NONE;
    s.tab.tab_body.corner_radius = CornerRadius::ZERO;
    s.tab.minimum_width = Some(76.);
    s.tab.spacing = 4.;
    s.tab.hline_below_active_tab_name = false;
    for tab in [
        &mut s.tab.active,
        &mut s.tab.focused,
        &mut s.tab.hovered,
        &mut s.tab.inactive,
    ] {
        tab.corner_radius = CornerRadius::ZERO;
        tab.outline_color = colors.panel;
        tab.text_color = colors.ink;
        tab.bg_fill = colors.panel;
    }
    s.tab.inactive.text_color = colors.muted;
    s.tab.hovered.bg_fill = colors.soft;
    s
}
pub(super) fn icon(p: &Painter, c: Pos2, i: &Icon, size: f32, color: Color32) {
    paint_icon(
        p,
        Rect::from_center_size(c, Vec2::splat(size)),
        i,
        color,
        1.8,
    )
}
fn action(ui: &mut Ui, t: &str, i: &Icon, v: Variant) -> bool {
    ui.add(Btn::new(t).size(Size::Sm).variant(v).icon(i))
        .clicked()
}
fn tool(ui: &mut Ui, t: &str, i: &Icon, enabled: bool) -> bool {
    let r = ui.add(
        Btn::new(t)
            .size(Size::IconSm)
            .variant(Variant::Ghost)
            .enabled(enabled)
            .icon(i),
    );
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new(("tool", t)), r.rect.center()));
    r.on_hover_text(t).clicked()
}
pub(super) fn mark(ui: &mut Ui, logo: &TextureHandle) {
    let colors = crate::ui::Palette::of(ui);
    ui.add(
        Image::new(logo)
            .fit_to_exact_size(Vec2::splat(46.))
            .corner_radius(8),
    );
    ui.add_space(2.);
    let family = shadcn_egui::theme::family_for(ui.ctx(), shadcn_egui::style::Weight::Semibold);
    ui.label(
        RichText::new("AxisFrame")
            .family(family)
            .size(19.)
            .color(colors.ink),
    );
    ui.label(RichText::new("2.0").size(12.).color(colors.muted));
}

#[derive(PartialEq, Debug)]
enum SaveAction {
    Save,
    SaveAs,
}
fn save_control(ui: &mut Ui) -> Option<SaveAction> {
    let (r, _) = ui.allocate_exact_size(vec2(100., 33.), Sense::hover());
    let split = r.right() - 28.;
    let primary = ui.interact(r.with_max_x(split), ui.id().with("save"), Sense::click());
    let arrow = ui.interact(
        r.with_min_x(split),
        ui.id().with("save-options"),
        Sense::click(),
    );
    primary.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr!("保存", "Save")));
    arrow.widget_info(|| {
        WidgetInfo::labeled(WidgetType::Button, true, tr!("保存选项", "Save options"))
    });
    #[cfg(test)]
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            Id::new(("tool", tr!("保存选项", "Save options"))),
            arrow.rect.center(),
        )
    });
    let p = ui.painter();
    p.rect_filled(r, 8, INK);
    for res in [&primary, &arrow] {
        if res.hovered() || res.has_focus() {
            p.with_clip_rect(res.rect)
                .rect_filled(r, 8, Color32::from_gray(61));
        }
    }
    p.vline(
        split,
        r.shrink(8.).y_range(),
        Stroke::new(1., Color32::from_white_alpha(85)),
    );
    icon(
        p,
        primary.rect.center() - vec2(17., 0.),
        &ic::SAVE,
        15.,
        WHITE,
    );
    p.text(
        primary.rect.center() + vec2(8., 0.),
        Align2::CENTER_CENTER,
        tr!("保存", "Save"),
        FontId::proportional(13.),
        WHITE,
    );
    icon(p, arrow.rect.center(), &ic::CHEVRON_DOWN, 15., WHITE);
    let mut action = None;
    if primary
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr!("保存当前工程  ⌘S", "Save project  ⌘S"))
        .clicked()
    {
        action = Some(SaveAction::Save);
    }
    let arrow = arrow
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr!("另存为…  ⇧⌘S", "Save as…  ⇧⌘S"));
    Popup::menu(&arrow)
        .align(RectAlign::BOTTOM_END)
        .gap(6.)
        .width(168.)
        .show(|ui| {
            crate::ui::menu_panel(ui, 154.);
            if ui
                .add(Button::new(tr!("另存为…", "Save as…")).shortcut_text("⇧⌘S"))
                .clicked()
            {
                ui.close();
                action = Some(SaveAction::SaveAs);
            }
        });
    action
}
impl Studio {
    pub fn work_header(&mut self, root: &mut Ui) {
        let colors = crate::ui::Palette::of(root);
        Panel::top("header")
            .exact_size(62.)
            .frame(
                Frame::new()
                    .fill(colors.panel)
                    .inner_margin(Margin::symmetric(17, 0)),
            )
            .show_inside(root, |ui| {
                ui.horizontal_centered(|ui| {
                    mark(ui, &self.bench.logo);
                    ui.add_space(10.);
                    divider(ui);
                    ui.add_space(6.);
                    if action(ui, tr!("创建", "New"), &ic::FILE_PLUS, Variant::Ghost) {
                        self.begin_create();
                        ui.ctx().request_repaint();
                    }
                    if action(ui, tr!("打开", "Open"), &ic::FOLDER_OPEN, Variant::Ghost)
                        && let Some(path) = crate::projects::open_dialog().pick_file()
                    {
                        self.load(path);
                    }
                    if action(ui, tr!("设置", "Settings"), &ic::SETTINGS, Variant::Ghost) {
                        self.open_settings(crate::projects::settings::Section::General);
                        ui.ctx().request_repaint();
                    }
                    divider(ui);
                    if tool(ui, tr!("撤销", "Undo"), &ic::UNDO_2, !self.undo.is_empty()) {
                        self.history(false);
                    }
                    if tool(ui, tr!("重做", "Redo"), &ic::REDO_2, !self.redo.is_empty()) {
                        self.history(true);
                    }
                    let middle = ui.max_rect().center().x;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(action) = save_control(ui) {
                            self.save(action == SaveAction::SaveAs);
                        }
                        self.export_menu(ui);
                        if ui
                            .add_enabled(
                                !self.bench.block_keys()
                                    && self.pending.is_none()
                                    && self.library.renaming.is_none()
                                    && self.project.assembly.as_ref().is_some_and(|a| {
                                        a.parts.iter().any(|p| self.bench.shown(p))
                                    }),
                                Btn::new(tr!("预览", "Preview"))
                                    .size(Size::Sm)
                                    .variant(Variant::Outline)
                                    .icon(&ic::EYE),
                            )
                            .on_hover_text(tr!(
                                "只读预览，导出图片或循环视频",
                                "Preview and export an image or looping video"
                            ))
                            .clicked()
                        {
                            self.begin_preview(ui.ctx());
                        }
                        if let Some(a) = &self.project.assembly
                            && ui
                                .add(
                                    Btn::new(tr!("检查零件重叠", "Check overlaps"))
                                        .size(Size::Sm)
                                        .variant(Variant::Outline)
                                        .icon(&ic::SCAN_SEARCH),
                                )
                                .on_hover_text(tr!(
                                    "检查所有零件是否占用了同一块空间，包括隐藏的零件。",
                                    "Check all parts, including hidden ones."
                                ))
                                .clicked()
                        {
                            self.bench.check_overlap(a);
                        }
                        {
                            divider(ui);
                            if tool(ui, tr!("重置布局", "Reset layout"), &ic::COLUMNS_3, true) {
                                self.docks = None;
                                self.bench.solo = false;
                            }
                            if tool(
                                ui,
                                tr!("专注视图", "Focus mode"),
                                &if self.bench.solo {
                                    ic::MINIMIZE_2
                                } else {
                                    ic::MAXIMIZE_2
                                },
                                true,
                            ) {
                                self.bench.solo ^= true;
                            }
                        }
                        let free = ui.available_rect_before_wrap();
                        self.header_title(ui, free, middle);
                    });
                });
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().bottom(),
                    Stroke::new(1., colors.line),
                );
            });
    }
    fn header_title(&mut self, ui: &mut Ui, free: Rect, middle: f32) {
        let c = crate::ui::Palette::of(ui);
        let width = free.width().clamp(0., 268.);
        if width < 24. {
            return;
        }
        let center = pos2(
            middle.clamp(
                free.left() + width * 0.5,
                (free.right() - width * 0.5).max(free.left() + width * 0.5),
            ),
            free.center().y,
        );
        let area = Rect::from_center_size(center, vec2(width, 32.));
        let id = ui.make_persistent_id("project-name");
        let font = FontId::proportional(14.);
        if let Some(edit) = &mut self.library.renaming {
            let mut out = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(area)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        TextEdit::singleline(&mut edit.text)
                            .id(id)
                            .font(font)
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(8, 6))
                            .horizontal_align(Align::Center)
                            .show(ui)
                    },
                )
                .inner;
            if edit.focus {
                edit.focus = false;
                out.response.request_focus();
                out.state
                    .cursor
                    .set_char_range(Some(text::CCursorRange::two(
                        text::CCursor::new(0),
                        text::CCursor::new(edit.text.chars().count()),
                    )));
                out.state.store(ui.ctx(), id);
            }
            if out.response.changed() {
                edit.error = None
            }
            if let Some(error) = &edit.error {
                Tooltip::always_open(
                    ui.ctx().clone(),
                    ui.layer_id(),
                    id.with("error"),
                    out.response.rect,
                )
                .show(|ui| {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                });
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.library.renaming = None;
            } else if out.response.lost_focus() || out.response.clicked_elsewhere() {
                self.finish_rename();
            }
            return;
        }
        let name = self.project_name().unwrap_or(tr!("未命名工程", "Untitled"));
        let mut title = name.to_owned();
        if self.project != self.saved {
            title.push_str("  •")
        }
        let mut job = text::LayoutJob::simple_singleline(title, font, c.ink);
        job.wrap = text::TextWrapping::truncate_at_width((width - 40.).max(0.));
        let galley = ui.painter().layout_job(job);
        let rect = Rect::from_center_size(center, vec2((galley.size().x + 40.).min(width), 32.));
        let response = ui
            .interact(rect, id.with("button"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter().with_clip_rect(rect);
        if response.hovered() {
            p.rect_filled(rect, 7, c.soft);
        }
        if width > 42. {
            p.galley(
                rect.left_center() + vec2(9., -galley.size().y / 2.),
                galley,
                c.ink,
            );
        }
        let pen = rect.right_center() - vec2(15., 0.);
        icon(
            &p,
            pen,
            &ic::PENCIL,
            14.,
            if response.hovered() {
                c.accent
            } else {
                c.muted
            },
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("tool", "重命名工程")), pen));
        if response
            .on_hover_text(tr_format!("重命名「{name}」", "Rename “{name}”"))
            .clicked()
        {
            self.library.renaming = Some(crate::projects::Rename {
                text: name.to_owned(),
                focus: true,
                error: None,
            });
            ui.ctx().request_repaint();
        }
    }
    pub fn workspace(&mut self, root: &mut Ui, renaming: bool) {
        let colors = crate::ui::Palette::of(root);
        let ctx = root.ctx().clone();
        let a = self.project.assembly.as_mut().unwrap();
        let b = &mut self.bench;
        b.pick.retain(|id| a.get(*id).is_some());
        b.reference_window(&ctx, a);
        if !renaming && self.library.renaming.is_none() {
            if b.display.exploding() {
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    b.display.restore();
                    b.fit(a);
                }
            } else {
                b.shortcuts(&ctx, a, &mut self.cam);
            }
        }
        b.pick_here(&ctx, a, self.snap);
        b.dialogs(&ctx, a);
        b.overlap_dialog(&ctx, a, &mut self.cam);
        let hint = match b.edit.tool {
            _ if b.edit.box_mode => tr!(
                "拖出选框选择零件    ·    Shift 追加    ·    Esc 取消",
                "Drag to select   ·   Shift adds   ·   Esc cancels"
            ),
            Tool::Rotate => tr!(
                "拖动红、绿、蓝圆环绕 X、Y、Z 轴旋转    ·    每 45° 吸附",
                "Drag the red, green or blue ring to rotate around X, Y or Z   ·   Snap every 45°"
            ),
            Tool::Scale if b.pick.len() > 1 => tr!(
                "拖动方块调整可变方向，保留零件规格    ·    G 返回移动",
                "Drag to resize available spans with fixed hardware   ·   G to move"
            ),
            Tool::Scale => tr!(
                "拖动方块等比缩放    ·    G 返回移动",
                "Drag to scale   ·   G to move"
            ),
            Tool::Move => {
                tr!(
                    "Shift 多选    ·    回车连接    ·    F1 帮助",
                    "Shift Multi-select    ·    Enter Connect    ·    F1 Help"
                )
            }
        };
        Panel::bottom("status")
            .exact_size(31.)
            .frame(
                Frame::new()
                    .fill(colors.panel)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show_inside(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(9.), Sense::hover());
                    Self::save_status(ui, r.center(), &self.message, self.autosave_error.as_ref());
                    ui.add_space(14.);
                    small(ui, if b.tip.is_empty() { hint } else { &b.tip });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let counts = tr_format!(
                            "{} 件  ·  {} 处连接  ·  毫米",
                            "{} parts  ·  {} connections  ·  mm",
                            a.parts.len(),
                            a.relation_count()
                        );
                        small(ui, counts);
                    });
                });
            });
        self.show_docks(root);
        self.bench.quick.finish_frame(&ctx);
    }
    pub(crate) fn show_docks(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        let free = self.project.assembly.is_some();
        if !self.library.has_dialog()
            && !self.bench.block_keys()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.bench.solo = false;
        }
        if self.bench.solo {
            if free {
                self.canvas(root)
            } else {
                self.viewport(root)
            }
            return;
        }
        let slot = if free {
            &mut self.docks
        } else {
            &mut self.shelf_docks
        };
        let mut dock = slot
            .take()
            .unwrap_or_else(|| layout(root.available_width(), free));
        DockArea::new(&mut dock)
            .id(Id::new(("workspace", free)))
            .style(dock_style(root))
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .tab_context_menus(false)
            .show_inside(root, self);
        if let Some(t) = self.bench.activate.take()
            && let Some(path) = dock.find_tab(&t)
        {
            let _ = dock.set_active_tab(path);
            ctx.request_repaint();
        }
        if ctx.input(|i| i.pointer.any_released()) {
            self.bench.drop = None;
        }
        if free {
            self.docks = Some(dock)
        } else {
            self.shelf_docks = Some(dock)
        }
    }
}
impl TabViewer for Studio {
    type Tab = Pane;
    fn title(&mut self, tab: &mut Pane) -> WidgetText {
        let shelf = self.project.assembly.is_none();
        RichText::new(match tab {
            Library if shelf => tr!("层架结构", "Structure"),
            View if shelf => tr!("层架视图", "Shelf"),
            Props if shelf => tr!("尺寸与材质", "Design"),
            List if shelf => tr!("零件清单", "Parts"),
            Library => tr!("组件库", "Library"),
            View => tr!("装配视图", "Assembly"),
            Tree => tr!("零件列表", "Objects"),
            Props => tr!("属性", "Details"),
            List => tr!("清单", "Parts list"),
        })
        .size(13.5)
        .strong()
        .into()
    }
    fn is_closeable(&self, _: &Pane) -> bool {
        false
    }
    fn scroll_bars(&self, _: &Pane) -> [bool; 2] {
        [false, false]
    }
    fn on_tab_button(&mut self, tab: &mut Pane, r: &Response) {
        r.ctx
            .data_mut(|d| d.insert_temp(Id::new(("dock-title", *tab)), r.rect));
        r.clone()
            .on_hover_text(tr!("拖动标签可调整面板位置", "Drag to dock"));
    }
    fn ui(&mut self, ui: &mut Ui, tab: &mut Pane) {
        let colors = crate::ui::Palette::of(ui);
        let rect = ui.max_rect();
        if let Some(title) = ui
            .ctx()
            .data(|d| d.get_temp::<Rect>(Id::new(("dock-title", *tab))))
        {
            let p = ui
                .ctx()
                .layer_painter(ui.layer_id())
                .with_clip_rect(rect.expand2(vec2(0., 41.)));
            p.hline(
                (title.left() + 9.)..=(title.right() - 9.),
                rect.top() - 1.5,
                Stroke::new(2.5, Color32::from_rgb(126, 213, 69)),
            );
        }
        ui.set_clip_rect(ui.clip_rect().intersect(rect));
        ui.painter()
            .hline(rect.x_range(), rect.top(), Stroke::new(1., colors.line));
        if *tab == View {
            if self.project.assembly.is_some() {
                self.canvas(ui)
            } else {
                self.viewport(ui)
            }
            return;
        }
        Frame::new().inner_margin(14).show(ui, |ui| {
            let Some(a) = self.project.assembly.as_mut() else {
                if *tab == Library {
                    self.tree(ui)
                } else {
                    self.properties(ui, *tab == List)
                }
                return;
            };
            if self.bench.display.exploding() && *tab != List {
                ui.label(tr!("拆开预览中", "Separated parts"));
                if ui.button(tr!("返回编辑", "Edit assembly")).clicked() {
                    self.bench.display.restore();
                    self.bench.fit(a);
                }
                return;
            }
            match tab {
                Library => self.bench.catalog(ui, a, self.snap),
                Tree | Props => self.bench.inspector(ui, a, *tab),
                List => {
                    let items = a.bom();
                    let total = a.parts.len();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr!("零件清单", "Parts list"))
                                .strong()
                                .size(14.),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.export_menu(ui)
                        });
                    });
                    small(
                        ui,
                        tr_format!(
                            "{} 种规格  ·  {total} 件",
                            "{} types  ·  {total} parts",
                            items.len()
                        ),
                    );
                    let a = self.project.assembly.as_mut().unwrap();
                    let b = &mut self.bench;
                    if b.edit.locate {
                        b.bom_query.clear();
                    }
                    search(
                        ui,
                        &mut b.bom_query,
                        tr!("搜索名称、规格或材质", "Filter name, size or finish"),
                    );
                    let query = b.bom_query.to_lowercase();
                    let selected: std::collections::BTreeSet<_> = b
                        .pick
                        .iter()
                        .filter_map(|&id| a.get(id))
                        .map(Part::spec)
                        .collect();
                    let mut locate = std::mem::take(&mut b.edit.locate);
                    ui.horizontal(|ui| {
                        small(ui, tr!("名称与规格", "Description"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            small(ui, tr!("数量", "Qty"))
                        });
                    });
                    ui.separator();
                    let h = (ui.available_height() * 0.64).max(80.);
                    ScrollArea::vertical()
                        .id_salt("bill")
                        .max_height(h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let names: std::collections::HashMap<_, _> = a
                                .parts
                                .iter()
                                .map(|p| {
                                    (
                                        p.spec(),
                                        (p.title().to_owned(), p.sku.clone(), size_label(p.def())),
                                    )
                                })
                                .collect();
                            let mut count = 0;
                            for (s, n) in items {
                                let Some((name, code, description)) = names.get(&s) else {
                                    continue;
                                };
                                let detail = s.strip_prefix(name).unwrap_or(&s).trim_start();
                                let detail = if let Some(rest) = detail.strip_prefix(code) {
                                    format!("{description}{rest}")
                                } else {
                                    detail.to_owned()
                                };
                                let detail = if let Some((base, holes)) =
                                    detail.split_once(tr!("  孔位 ", "  Holes "))
                                {
                                    tr_format!(
                                        "{base} · {} 个孔",
                                        "{base} · {} holes",
                                        holes.split('；').count()
                                    )
                                } else {
                                    detail
                                };
                                if !s.to_lowercase().contains(&query)
                                    && !detail.to_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                count += 1;
                                let active = selected.contains(&s);
                                let width = ui.available_width();

                                let mut job = text::LayoutJob::default();
                                job.wrap.max_width = (width - 52.).max(48.);
                                job.append(
                                    name,
                                    0.,
                                    TextFormat::simple(FontId::proportional(13.5), colors.ink),
                                );
                                job.append(
                                    &format!("\n{detail}"),
                                    0.,
                                    TextFormat::simple(FontId::proportional(11.5), colors.muted),
                                );
                                let galley = ui.painter().layout_job(job);
                                let (r, row) = ui.allocate_exact_size(
                                    vec2(width, (galley.size().y + 17.).max(43.)),
                                    Sense::click(),
                                );
                                if active || row.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        6,
                                        if active { colors.tint } else { colors.soft },
                                    );
                                }
                                ui.painter().galley(
                                    r.left_center() + vec2(6., -galley.size().y / 2.),
                                    galley,
                                    colors.ink,
                                );
                                ui.painter().text(
                                    r.right_center() - vec2(7., 0.),
                                    Align2::RIGHT_CENTER,
                                    n,
                                    FontId::proportional(14.),
                                    colors.accent,
                                );
                                ui.painter().hline(
                                    r.x_range(),
                                    r.bottom() + 1.,
                                    Stroke::new(1., colors.line),
                                );
                                let row = row
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(&s);
                                #[cfg(test)]
                                ui.ctx()
                                    .data_mut(|d| d.insert_temp(Id::new(("tool", &s)), r.center()));
                                if active && locate {
                                    row.scroll_to_me(Some(Align::Center));
                                    locate = false;
                                }
                                if row.clicked() && !b.display.exploding() {
                                    b.pick.clear();
                                    for p in &a.parts {
                                        if p.spec() == s && b.shown(p) && !b.pick.contains(&p.id) {
                                            b.select(a, p.id, true);
                                        }
                                    }
                                    if b.pick.is_empty() {
                                        b.tip = tr!(
                                            "对应零件当前不可见",
                                            "Matching parts hidden or isolated"
                                        )
                                        .into();
                                    } else {
                                        b.activate = Some(Props);
                                    }
                                }
                            }
                            if count == 0 {
                                small(ui, tr!("没有匹配的规格", "No matching parts"));
                            }
                        });
                    ui.add_space(6.);
                    small(
                        ui,
                        tr!(
                            "制作前请核对尺寸和零件间距",
                            "Check sizes and gaps before making parts"
                        ),
                    );
                    ui.separator();
                    ScrollArea::vertical().id_salt("checks").show(ui, |ui| {
                        CollapsingHeader::new(tr!("尺寸、重量与支撑", "Size, weight and support"))
                            .id_salt("analysis")
                            .show(ui, |ui| {
                                ui.add_enabled_ui(!b.display.exploding(), |ui| b.analysis(ui, a));
                            });
                    });
                }
                View => unreachable!(),
            }
        });
    }
}
fn divider(ui: &mut Ui) {
    let colors = crate::ui::Palette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(9., 19.), Sense::hover());
    ui.painter()
        .vline(r.center().x, r.y_range(), Stroke::new(1., colors.line));
}
fn search(ui: &mut Ui, query: &mut String, hint: &'static str) {
    let w = ui.available_width();
    ui.add(Input::new(query).hint(hint).max_width(w).id_salt(hint));
    ui.add_space(5.);
}
fn segment(ui: &mut Ui, current: &mut usize, items: &[&str]) {
    let colors = crate::ui::Palette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
    ui.painter().rect_filled(r, 8, colors.soft);
    let w = (r.width() - 6.) / items.len() as f32;
    for (k, t) in items.iter().enumerate() {
        let q = Rect::from_min_size(r.min + vec2(3. + k as f32 * w, 3.), vec2(w, 26.));
        let res = ui
            .interact(q, ui.id().with(("filter", k)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if res.clicked() {
            *current = k;
        }
        let on = k == *current;
        if on {
            ui.painter().rect(
                q,
                6,
                colors.panel,
                Stroke::new(1., colors.line),
                StrokeKind::Inside,
            );
        }
        ui.painter().text(
            q.center(),
            Align2::CENTER_CENTER,
            t,
            FontId::proportional(12.),
            if on || res.hovered() {
                colors.ink
            } else {
                colors.muted
            },
        );
    }
}
impl Bench {
    fn catalog(&mut self, ui: &mut Ui, a: &mut Assembly, snap: bool) {
        let colors = crate::ui::Palette::of(ui);
        search(
            ui,
            &mut self.query,
            tr!("搜索组件、用途或型号", "Name, use or SKU"),
        );
        segment(
            ui,
            &mut self.filter,
            &[
                tr!("全部", "All"),
                tr!("光轴", "Rods"),
                tr!("板材", "Boards"),
                tr!("连接件", "Joints"),
            ],
        );
        ui.add_space(3.);
        ui.horizontal(|ui| {
            self.component_menu(ui, a);
            small(ui, tr!("方向", "Axis"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for k in [2, 1, 0] {
                    if button(ui, ["X", "Y", "Z"][k], self.axis == k).clicked() {
                        self.axis = k;
                    }
                }
            });
        });
        ui.add_space(4.);
        let q = self.query.trim().to_uppercase();
        let mut filtered: Vec<_> = START
            .iter()
            .enumerate()
            .filter_map(|(idx, sku)| {
                let d = lookup(sku)?;
                if self.filter != 0 && self.filter != [0, 1, 3, 2][d.class()] {
                    return None;
                }
                let family: Vec<_> = CATALOG.iter().filter(|k| k.family == d.family).collect();
                let d = if q.is_empty()
                    || d.english_title().to_uppercase().contains(&q)
                    || d.name.to_uppercase().contains(&q)
                    || (d.family == "fixed-ring-10" && "轴向限位".contains(&q))
                    || d.corner_alias(&q)
                    || d.usage()
                        .iter()
                        .any(|(zh, en)| zh.contains(&q) || en.to_uppercase().contains(&q))
                {
                    d
                } else {
                    family
                        .iter()
                        .copied()
                        .find(|k| k.sku.to_uppercase().contains(&q))?
                };
                Some((idx, d, family.len()))
            })
            .collect();
        filtered.sort_by_key(|(_, d, _)| [0, 1, 3, 2][d.class()]);
        ScrollArea::vertical()
            .id_salt("catalog")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered.is_empty() {
                    small(ui, tr!("没有匹配的组件", "No matching parts"));
                }
                let cols = ((ui.available_width() + 8.) / 100.).floor().clamp(1., 5.) as usize;
                let width = (ui.available_width() + 8.) / cols as f32 - 8.;
                for row in filtered.chunks(cols) {
                    let (line, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 126.), Sense::hover());
                    for (col, &(idx, d, n)) in row.iter().enumerate() {
                        let r = Rect::from_min_size(
                            line.min + vec2(col as f32 * (width + 8.), 0.),
                            vec2(width, 125.),
                        );
                        let res =
                            ui.interact(r, ui.id().with(d.sku.as_str()), Sense::click_and_drag());
                        let p = ui.painter();
                        let current = self
                            .active()
                            .and_then(|i| a.get(i))
                            .is_some_and(|v| v.def().family == d.family);
                        let hot = current || res.hovered() || res.dragged();
                        p.rect(
                            r,
                            9,
                            if hot { colors.tint } else { colors.soft },
                            Stroke::new(1., if hot { GREEN } else { colors.line }),
                            StrokeKind::Inside,
                        );
                        let center = r.center_top() + vec2(0., 35.);
                        let w = (width - 18.).min(95.);
                        p.image(
                            self.images[idx].id(),
                            Rect::from_center_size(center, vec2(w, w * 204. / 336.)),
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            WHITE,
                        );
                        p.text(
                            r.center_top() + vec2(0., 76.),
                            Align2::CENTER_CENTER,
                            d.title(),
                            FontId::proportional(if width < 102. { 11. } else { 12.5 }),
                            colors.ink,
                        );
                        p.text(
                            r.center_top() + vec2(0., 94.),
                            Align2::CENTER_CENTER,
                            d.usage_label(0),
                            FontId::proportional(if width < 108. { 10. } else { 11. }),
                            colors.accent,
                        );
                        let previous = self.previous_stock(a, &d.sku);
                        let detail = if let Some(p) = previous.filter(|_| d.panel()) {
                            format!("{}×{}×{}", p.size.x, p.size.z, p.size.y)
                        } else if let Some(p) = previous.filter(|_| d.rod()) {
                            format!("Ø{} × {} mm", d.diameter(), p.size.y)
                        } else if d.panel() {
                            tr!("尺寸可调", "Adjustable").to_owned()
                        } else if d.review {
                            tr!("请核对尺寸", "Verify dimensions").to_owned()
                        } else if d.rod() {
                            format!("Ø{} × {} mm", d.diameter(), d.stock())
                        } else if n > 1 {
                            tr_format!("Ø{}   ·   {} 款", "Ø{}   ·   {} sizes", d.diameter(), n)
                        } else {
                            tr!("标准规格", "Standard").to_owned()
                        };
                        p.text(
                            r.center_top() + vec2(0., 110.),
                            Align2::CENTER_CENTER,
                            detail,
                            FontId::proportional(10.5),
                            colors.muted,
                        );
                        res.clone().on_hover_text(format!(
                            "{}\n{}\n{}",
                            d.title(),
                            (0..d.usage().len())
                                .map(|i| d.usage_label(i))
                                .collect::<Vec<_>>()
                                .join(" · "),
                            if d.panel() {
                                tr!(
                                    "添加后可在属性中修改长宽厚度和打孔",
                                    "Adjust dimensions and drill in Properties"
                                )
                            } else {
                                tr!("右键选择规格", "Right-click to choose size")
                            }
                        ));
                        if n > 1 {
                            res.context_menu(|ui| {
                                ui.strong(d.title());
                                ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                                    for variant in CATALOG.iter().filter(|k| k.family == d.family) {
                                        if ui
                                            .selectable_label(
                                                variant.sku == d.sku,
                                                size_label(variant),
                                            )
                                            .clicked()
                                        {
                                            self.insert(a, &variant.sku, snap);
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        }
                        if res.clicked() {
                            self.insert(a, &d.sku, snap);
                        }
                        if res.drag_started_by(PointerButton::Primary)
                            || (res.is_pointer_button_down_on()
                                && ui.input(|i| i.pointer.primary_pressed()))
                        {
                            self.drop = Some(d.sku.clone());
                        }
                        res.on_hover_cursor(CursorIcon::Grab)
                            .on_hover_text(tr_format!(
                                "{}  ·  单击添加或拖入视图",
                                "{}  ·  Click or drag into the view",
                                d.title()
                            ));
                    }
                }
            });
    }
    fn inspector(&mut self, ui: &mut Ui, a: &mut Assembly, tab: Pane) {
        let active = self.active().filter(|&i| a.get(i).is_some());
        let colors = crate::ui::Palette::of(ui);
        let n = self.pick.len();
        ui.spacing_mut().item_spacing.y = 6.;
        if tab == Props {
            let Some(id) = active else {
                title(ui, tr!("零件属性", "Part properties"));
                ui.add_space(8.);
                small(
                    ui,
                    tr!(
                        "先在画布或零件列表中选择零件，再在这里编辑属性。",
                        "Select a part on the canvas or in the list to edit its properties."
                    ),
                );
                if button(ui, tr!("浏览零件列表", "Browse parts"), false).clicked() {
                    self.activate = Some(Tree);
                }
                return;
            };
            let part = a.get(id).unwrap();
            let label = part.label();
            let title = part.title().to_owned();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let width = (ui.available_width() - 102.).max(50.);
                ui.allocate_ui_with_layout(
                    vec2(width, 30.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if n > 1 {
                            ui.label(
                                RichText::new(tr_format!("已选 {n} 件", "{n} selected"))
                                    .color(colors.accent)
                                    .strong(),
                            );
                        } else {
                            ui.label(RichText::new(label).color(colors.accent).strong());
                            ui.add(Label::new(RichText::new(title).size(14.).strong()).truncate());
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !self.locked(a) && tool(ui, tr!("删除", "Delete"), &ic::TRASH_2, true) {
                        self.request_delete(a);
                    }
                    if tool(ui, tr!("复制", "Duplicate"), &ic::COPY, true) {
                        self.duplicate(a);
                    }
                    if tool(ui, tr!("取消选择", "Deselect"), &ic::X, true) {
                        self.clear();
                    }
                });
            });
            if self.active() != Some(id) {
                return;
            }
            ScrollArea::vertical()
                .id_salt(("part-details", &self.pick))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    self.selection_panel(ui, a);
                    // Pair controls can switch the active part during this frame.
                    if self.active() != Some(id) || a.get(id).is_none() {
                        return;
                    }
                    ui.add_space(4.);
                    ui.horizontal(|ui| {
                        let locked = a.get(id).is_some_and(|part| part.locked);
                        let (r, _) = ui.allocate_exact_size(vec2(15., 15.), Sense::hover());
                        icon(
                            ui.painter(),
                            r.center(),
                            &ic::SQUARE_PEN,
                            15.,
                            ui.visuals().text_color(),
                        );
                        let label = if locked {
                            tr!("属性已锁定", "Properties locked")
                        } else {
                            tr!("编辑属性", "Edit properties")
                        };
                        ui.label(RichText::new(label).strong().size(13.));
                        if n > 1 {
                            small(ui, a.get(id).unwrap().label());
                        }
                    });
                    self.edit_fields(ui, a, id, properties);
                    part_fields::finishes(ui, a, &self.pick);
                    self.edit_fields(ui, a, id, part_fields::pose);
                    part_fields::row(ui, "", |ui| {
                        if ui
                            .add_sized(
                                [ui.available_width(), 28.],
                                Button::new(tr!("高级编辑…", "Advanced editing…")),
                            )
                            .clicked()
                        {
                            self.edit.advanced = true;
                        }
                    });
                    let connected = a.links.iter().filter(|l| l.has(id)).count()
                        + a.surfaces
                            .iter()
                            .filter(|s| s.has(id) && s.current(a))
                            .count();
                    let stale = a.unresolved.iter().any(|l| l.has(id))
                        || a.axial.iter().any(|r| r.link.has(id) && !r.current(a))
                        || a.surfaces.iter().any(|s| s.has(id) && !s.current(a));
                    ui.add_space(8.);
                    ui.separator();
                    part_fields::row(ui, tr!("预估重量", "Est. weight"), |ui| {
                        ui.label(format!("{:.2} kg", a.get(id).unwrap().mass()));
                    });
                    part_fields::row(ui, tr!("连接", "Connections"), |ui| {
                        if stale {
                            ui.colored_label(
                                crate::ui::Palette::of(ui).warning,
                                tr!("有连接待检查", "Check connections"),
                            );
                        } else if connected == 0 {
                            ui.label(tr!("未连接", "None"));
                        } else {
                            ui.label(tr_format!("{connected} 处", "{connected}"));
                        }
                    });
                });
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr!("全部零件", "All parts"))
                    .strong()
                    .size(14.),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                small(
                    ui,
                    tr_format!(
                        "{} 件  ·  {} 处连接",
                        "{} parts  ·  {} connections",
                        a.parts.len(),
                        a.relation_count()
                    ),
                );
            });
        });
        search(
            ui,
            &mut self.tree_query,
            tr!("查找零件或编号", "Find part or ID"),
        );
        if !a.parts.is_empty() {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        a.parts.iter().any(|p| self.shown(p)),
                        Button::new(tr!("全选可见零件", "Select all visible"))
                            .small()
                            .frame(false),
                    )
                    .clicked()
                {
                    self.select_visible(a);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if n > 0 {
                        if button(ui, tr!("查看属性", "Properties"), false).clicked() {
                            self.activate = Some(Props);
                        }
                        small(ui, tr_format!("已选 {n} 件", "{n} selected"));
                    } else {
                        small(ui, tr!("双击查看属性", "Double-click for details"));
                    }
                });
            });
        }
        let q = self.tree_query.trim().to_uppercase();
        let mut count = 0;
        ScrollArea::vertical()
            .id_salt("parts")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if a.parts.is_empty() {
                    small(
                        ui,
                        tr!("从组件库拖入第一个零件", "Drag a part from the library"),
                    );
                }
                self.group_list(ui, a, &q);
                for (k, name) in [
                    (1, tr!("光轴", "Shafts")),
                    (2, tr!("连接件", "Joints")),
                    (3, tr!("板材", "Boards")),
                ] {
                    let list: Vec<_> = a
                        .parts
                        .iter()
                        .filter(|p| {
                            p.def().class() == k
                                && format!("{} {} {} {}", p.label(), p.sku, p.title(), p.group_name)
                                    .to_uppercase()
                                    .contains(&q)
                        })
                        .collect();
                    if list.is_empty() {
                        continue;
                    }
                    count += list.len();
                    let width = ui.available_width();
                    CollapsingHeader::new(
                        RichText::new(format!("{name}    {}", list.len()))
                            .size(13.)
                            .strong(),
                    )
                    .id_salt(k)
                    .open((!q.is_empty()).then_some(true))
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        for p in list {
                            let (r, res) = ui.allocate_exact_size(
                                vec2((width - 23.).max(80.), 32.),
                                Sense::click(),
                            );
                            let painter = ui.painter();
                            let picked = self.pick.contains(&p.id);
                            if picked || res.hovered() {
                                painter.rect_filled(
                                    r,
                                    6,
                                    if picked { colors.tint } else { colors.soft },
                                );
                            }
                            let x = r.left_center();
                            icon(
                                painter,
                                x + vec2(13., 0.),
                                if !self.shown(p) {
                                    &ic::EYE_OFF
                                } else if p.locked {
                                    &ic::LOCK
                                } else if p.group.is_some() {
                                    &ic::GROUP
                                } else {
                                    &[ic::CYLINDER, ic::BOX, ic::LAYERS][k - 1]
                                },
                                15.,
                                if picked { colors.accent } else { colors.muted },
                            );
                            painter.text(
                                x + vec2(28., 0.),
                                Align2::LEFT_CENTER,
                                p.label(),
                                FontId::proportional(11.5),
                                colors.muted,
                            );
                            let name = if p.group_name.is_empty() {
                                p.title().to_owned()
                            } else {
                                format!("{} / {}", p.group_name, p.title())
                            };
                            let mut job = text::LayoutJob::simple_singleline(
                                name.clone(),
                                FontId::proportional(12.5),
                                colors.ink,
                            );
                            job.wrap =
                                text::TextWrapping::truncate_at_width((r.width() - 114.).max(24.));
                            let galley = painter.layout_job(job);
                            painter.galley(
                                x + vec2(74., -galley.size().y * 0.5),
                                galley,
                                colors.ink,
                            );
                            let n = a.links.iter().filter(|l| l.has(p.id)).count()
                                + a.surfaces
                                    .iter()
                                    .filter(|s| s.has(p.id) && s.current(a))
                                    .count();
                            if a.unresolved.iter().any(|l| l.has(p.id))
                                || a.axial.iter().any(|r| r.link.has(p.id) && !r.current(a))
                                || a.surfaces.iter().any(|s| s.has(p.id) && !s.current(a))
                            {
                                painter.text(
                                    r.right_center() - vec2(6., 0.),
                                    Align2::RIGHT_CENTER,
                                    tr!("需检查", "Check"),
                                    FontId::proportional(11.5),
                                    colors.warning,
                                );
                            } else if n > 0 && r.width() > 193. {
                                icon(
                                    painter,
                                    r.right_center() - vec2(24., 0.),
                                    &ic::LINK_2,
                                    14.,
                                    colors.accent,
                                );
                                painter.text(
                                    r.right_center() - vec2(6., 0.),
                                    Align2::RIGHT_CENTER,
                                    n,
                                    FontId::proportional(11.5),
                                    colors.accent,
                                );
                            }
                            if res.double_clicked() {
                                self.select(a, p.id, false);
                                if p.group.is_some() {
                                    self.rename_group(a);
                                }
                                self.activate = Some(Props);
                            } else if res.clicked() {
                                self.select(
                                    a,
                                    p.id,
                                    ui.input(|i| i.modifiers.shift || i.modifiers.command),
                                );
                            }
                            res.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(
                                tr_format!(
                                    "{}  ·  双击编辑  {}",
                                    "{}  ·  Double-click to edit  {}",
                                    name,
                                    p.group.map_or(String::new(), |g| tr_format!(
                                        "编组 {g}",
                                        "Group {g}"
                                    ))
                                ),
                            );
                        }
                    });
                    ui.add_space(5.);
                }
                if count == 0 && !a.parts.is_empty() {
                    small(ui, tr!("没有匹配的零件", "No matching parts"));
                }
            });
    }
    // One scroll area for the whole inspector. The action block only takes
    // the height of the controls that apply to the current selection.
    fn selection_panel(&mut self, ui: &mut Ui, a: &mut Assembly) {
        let colors = crate::ui::Palette::of(ui);
        Frame::new()
            .fill(colors.panel.lerp_to_gamma(colors.tint, 0.48))
            .stroke(Stroke::new(
                1.,
                colors.line.lerp_to_gamma(colors.accent, 0.23),
            ))
            .corner_radius(10)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 5.;
                if let Some(id) = self.single_turn_part(a)
                    && !self.locked(a)
                    && a.get(id).unwrap().group.is_none()
                {
                    self.turn_controls(ui, a, id, false);
                    ui.separator();
                }
                self.group_controls(ui, a);
                self.part_tools(ui, a);
                self.connect_control(ui, a);
                if self.pick.len() == 2 || self.shaft_selection(a) {
                    ui.separator();
                    self.shaft_action(ui, a);
                }
                self.pair_actions(ui, a);
            });
    }
    fn group_controls(&mut self, ui: &mut Ui, a: &mut Assembly) {
        let (join, split, locked) = self.group_options(a);
        if locked || self.locked(a) || (!join && !split) {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if join
                && ui
                    .add(
                        Btn::new(tr!("编组", "Group"))
                            .icon(&ic::GROUP)
                            .variant(Variant::Outline)
                            .size(Size::Sm),
                    )
                    .on_hover_text("⌘G")
                    .clicked()
            {
                self.group(a, true);
            }
            if split
                && ui
                    .add(
                        Btn::new(tr!("解除编组", "Ungroup"))
                            .icon(&ic::UNLINK)
                            .variant(Variant::Outline)
                            .size(Size::Sm),
                    )
                    .on_hover_text("⇧⌘G")
                    .clicked()
            {
                self.group(a, false);
            }
            self.size_control(ui, a);
        });
    }
    fn group_list(&mut self, ui: &mut Ui, a: &mut Assembly, query: &str) {
        let mut groups = std::collections::BTreeMap::new();
        for p in &a.parts {
            if let Some(g) = p.group {
                let (_, _, count) = groups.entry(g).or_insert_with(|| {
                    (
                        p.id,
                        if p.group_name.is_empty() {
                            tr_format!("编组 {g}", "Group {g}")
                        } else {
                            p.group_name.clone()
                        },
                        0,
                    )
                });
                *count += 1;
            }
        }
        if groups.is_empty() {
            return;
        }
        let selected = self.selected_groups(a);
        CollapsingHeader::new(tr!("我的编组", "My groups"))
            .id_salt("user-groups")
            .default_open(true)
            .show(ui, |ui| {
                for (g, (id, name, n)) in groups {
                    if !name.to_uppercase().contains(query) {
                        continue;
                    }
                    ui.push_id(g, |ui| {
                        ui.horizontal(|ui| {
                            let row = ui.add_sized(
                                [(ui.available_width() - 68.).max(60.), 28.],
                                Button::selectable(
                                    selected.contains(&g),
                                    format!("{name}  ·  {n}"),
                                )
                                .truncate(),
                            );
                            if row.clicked() {
                                self.select(
                                    a,
                                    id,
                                    ui.input(|i| i.modifiers.shift || i.modifiers.command),
                                );
                            }
                            if row.double_clicked() {
                                self.select(a, id, false);
                                self.rename_group(a);
                            }
                            let enabled = !a.parts.iter().any(|p| p.group == Some(g) && p.locked);
                            if tool(ui, tr!("重命名编组", "Rename group"), &ic::PENCIL, enabled)
                            {
                                self.select(a, id, false);
                                self.rename_group(a);
                            }
                            if tool(ui, tr!("解除编组", "Ungroup"), &ic::UNLINK, enabled) {
                                self.select(a, id, false);
                                self.group(a, false);
                            }
                        })
                    });
                }
            });
    }
    fn size_control(&mut self, ui: &mut Ui, a: &Assembly) {
        if self.pick.len() < 2 {
            return;
        }
        if ui
            .add(
                Btn::new(tr!("整体尺寸", "Overall size"))
                    .icon(&ic::RULER)
                    .size(Size::Sm)
                    .variant(Variant::Outline),
            )
            .clicked()
        {
            let size = a.selected_size(&self.pick);
            self.edit.resize = Some(edit::Resize {
                original: size,
                target: size,
                uniform: false,
                error: None,
            });
        }
    }
    fn edit_fields(
        &mut self,
        ui: &mut Ui,
        a: &mut Assembly,
        id: u32,
        fields: fn(&mut Ui, &mut Part),
    ) {
        if let Some(p) = a.get_mut(id) {
            let old = p.clone();
            ui.add_enabled_ui(!p.locked, |ui| fields(ui, p));
            if *p != old && p.def().family == "pegboard-600" {
                if p.peg_count() > 1600 {
                    *p = old;
                    self.tip = tr!(
                        "孔阵超过 1600 孔，请先增大孔距",
                        "More than 1600 grid holes. Increase pitch first."
                    )
                    .into();
                    return;
                }
                if (p.size != old.size || p.grid != old.grid)
                    && !p.cross_drill
                    && p.bores.iter().any(|h| p.hits_grid(h))
                {
                    *p = old;
                    self.tip = tr!(
                        "新孔阵与安装孔相交，已保留原尺寸",
                        "Grid overlaps a mounting hole. Dimensions unchanged."
                    )
                    .into();
                    return;
                }
            }
            if *p != old
                && (!p.bores_valid() || !p.extended_valid() || !crate::scene::cuts_valid(p))
            {
                *p = old.clone();
                self.tip = tr!(
                    "尺寸已还原，请检查孔深和孔位，板边至少留 2 mm",
                    "Size restored. Check depth and keep at least 2 mm to the edge."
                )
                .into();
            }
            if *p != old {
                let n = a.links.len();
                a.prune();
                self.tip = if n != a.links.len() {
                    tr!(
                        "连接已失效，请打开「操作」里的「高级编辑」检查",
                        "Check invalid connections in Details"
                    )
                    .into()
                } else {
                    String::new()
                };
            }
        }
    }
    pub(super) fn advanced_controls(&mut self, ui: &mut Ui, a: &mut Assembly, id: u32) {
        if let Some(p) = a.get(id)
            && let Some(g) = p.group
        {
            let mut name = p.group_name.clone();
            let unlocked = !self.locked(a);
            if ui
                .add_enabled(
                    unlocked,
                    TextEdit::singleline(&mut name)
                        .id_salt(("group", g))
                        .char_limit(64)
                        .hint_text(tr!("输入组名", "Group name")),
                )
                .changed()
            {
                for part in a.parts.iter_mut().filter(|x| x.group == Some(g)) {
                    part.group_name.clone_from(&name);
                }
            }
        }
        section(ui, tr!("连接详情", "Connections"));
        self.relations(ui, a, id);
        if !a.links.iter().any(|l| l.has(id))
            && !a.surfaces.iter().any(|s| s.has(id))
            && !a.unresolved.iter().any(|l| l.has(id))
        {
            small(ui, tr!("暂无连接", "No connections"));
        }
        let mut remove = None;
        for (i, l) in a.links.iter().enumerate().filter(|(_, l)| l.has(id)) {
            let peer = if l.joint == id { l.shaft } else { l.joint };
            ui.horizontal(|ui| {
                small(
                    ui,
                    tr_format!(
                        "{}   ·   孔 {}",
                        "{}   ·   Hole {}",
                        a.get(peer).unwrap().label(),
                        a.get(l.joint).unwrap().port_number(l.port)
                    ),
                );
                if ui
                    .add_enabled(
                        !a.get(id).unwrap().locked,
                        Button::new(tr!("断开", "Detach")),
                    )
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            a.links.remove(i);
            a.clean_axial();
            self.tip = tr!("已断开指定连接", "Disconnected").into();
        }
        section(ui, tr!("尺寸、位置和方向", "Size and transform"));
        let old = a.get(id).unwrap().clone();
        if let Some(g) = old.group {
            small(
                ui,
                tr_format!(
                    "编组 {g}  ·  {} 个零件",
                    "Group {g}  ·  {} parts",
                    self.pick.len()
                ),
            );
            small(
                ui,
                tr!(
                    "在画布上移动整组，在这里修改单个零件",
                    "Canvas tools affect the group. Fields edit this part."
                ),
            );
        }
        self.edit_fields(ui, a, id, advanced_properties);
        if old.def().rod() {
            ui.separator();
            ui.horizontal(|ui| {
                small(ui, tr!("每次移动", "Step"));
                ui.add(
                    DragValue::new(&mut self.edit.step)
                        .range(0.1..=1000.)
                        .suffix(" mm"),
                );
                for dir in [-1., 1.] {
                    if ui
                        .add_enabled(!old.locked, Button::new(if dir < 0. { "−" } else { "+" }))
                        .clicked()
                        && let Some(mm) = a.shaft_motion(id, None, dir * self.edit.step)
                    {
                        self.tip = tr_format!("沿轴移动  {mm:+.1} mm", "Slide  {mm:+.1} mm");
                    }
                }
            });
        }
        if old.locked && ui.button(tr!("解锁零件  L", "Unlock  L")).clicked() {
            self.toggle_lock(a);
        }
        section(ui, tr!("零件操作", "Part actions"));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr!("在清单中查看", "Show in parts list"))
                .clicked()
            {
                self.activate = Some(List);
                self.edit.locate = true;
            }
            if ui.button(tr!("导出组件 GLB", "Export part GLB")).clicked() {
                self.export_glb(a.get(id).unwrap());
            }
        });
    }
    fn part_tools(&mut self, ui: &mut Ui, a: &mut Assembly) {
        let Some(id) = self.active() else { return };
        ui.horizontal_wrapped(|ui| {
            let Some(part) = a.get(id) else { return };
            ui.spacing_mut().item_spacing.x = 4.;
            if self.pick.len() == 1 && part.can_drill() {
                if ui
                    .add(
                        Btn::new(tr!("打孔", "Drill"))
                            .size(Size::Sm)
                            .icon(&ic::DRILL)
                            .variant(Variant::Outline),
                    )
                    .on_hover_text(tr_format!("{} 个加工孔", "{} holes", part.bores.len()))
                    .clicked()
                {
                    self.drill(part);
                }
                if part.def().shelf_board()
                    && part.axis(1).y.abs() > 0.99999
                    && ui
                        .add(
                            Btn::new(tr!("层板定位", "Shelf height"))
                                .size(Size::Sm)
                                .variant(Variant::Outline),
                        )
                        .clicked()
                {
                    self.open_height(a);
                }
            }
            if a.parts.len() + self.pick.len() <= 300
                && ui
                    .add(
                        Btn::new(tr!("矩形排列", "Array"))
                            .size(Size::Sm)
                            .variant(Variant::Outline),
                    )
                    .clicked()
            {
                self.open_array(a);
            }
            let attached = a.links.iter().any(|l| l.has(id))
                || a.surfaces.iter().any(|s| s.has(id))
                || a.unresolved.iter().any(|l| l.has(id));
            if self.pick.len() == 1
                && attached
                && !self.locked(a)
                && action(ui, tr!("断开", "Detach"), &ic::UNLINK, Variant::Outline)
            {
                a.unresolved.retain(|l| !l.has(id));
                a.links.retain(|l| !l.has(id));
                a.clean_axial();
                a.surfaces.retain(|s| !s.has(id));
                self.edit.pair = super::precision::Pair::default();
                self.tip = tr!("已断开连接", "Disconnected").into();
            }
        });
    }
    fn can_connect(&mut self, a: &Assembly) -> bool {
        if self.moving.is_none() && self.selected_links(a).next().is_some() {
            return true;
        }
        let Some((&id, targets)) = self.pick.split_last() else {
            return false;
        };
        let Some(moving) = a.get(id).filter(|p| !p.locked && p.group.is_none()) else {
            return false;
        };
        if targets.is_empty() {
            return false;
        }
        let face = |p: &Part| !p.def().rod() && !p.def().stem();
        if let [fixed] = targets
            && face(moving)
            && a.get(*fixed).is_some_and(face)
        {
            return !a
                .surfaces
                .iter()
                .any(|s| s.has(id) && s.has(*fixed) && s.current(a));
        }
        targets
            .iter()
            .any(|&target| !a.links.iter().any(|l| l.has(id) && l.has(target)))
            && targets.iter().all(|&target| {
                a.get(target)
                    .is_some_and(|p| a.compatible_target(moving, p))
            })
    }
    fn connect_control(&mut self, ui: &mut Ui, a: &mut Assembly) {
        let crosses = |x, y| self.pick.contains(&x) != self.pick.contains(&y);
        let linked = !self.locked(a)
            && (a.links.iter().any(|l| crosses(l.joint, l.shaft))
                || a.surfaces
                    .iter()
                    .any(|s| crosses(s.fixed, s.moving) && s.current(a)));
        let connect = self.can_connect(a);
        if !linked && !connect {
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.;
            if linked {
                ui.add(Switch::new(&mut self.linked))
                    .on_hover_text(tr!("带着相连的零件一起移动", "Move linked parts"));
                small(ui, tr!("一起移动", "Linked"));
            }
            if !connect {
                return;
            }
            let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::click());
            let hot = res.hovered();
            let p = ui.painter();
            p.rect_filled(
                r,
                8,
                if hot {
                    Color32::from_rgb(139, 231, 79)
                } else {
                    GREEN
                },
            );
            icon(p, r.center() - vec2(36., 0.), &ic::WAYPOINTS, 17., INK);
            p.text(
                r.center() + vec2(12., 0.),
                Align2::CENTER_CENTER,
                tr!("智能连接", "Connect"),
                FontId::proportional(13.5),
                INK,
            );
            if res
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tr!("回车连接", "Press Enter to connect"))
                .clicked()
            {
                self.connect(a);
            }
        });
    }
    fn pair_actions(&mut self, ui: &mut Ui, a: &mut Assembly) {
        if let [first, last] = self.pick.as_slice()
            && let Some((fixed, moving)) = a.get(*first).zip(a.get(*last))
        {
            let [x, y, z] = (moving.pos - fixed.pos)
                .abs()
                .to_array()
                .map(super::precision::mm_text);
            small(
                ui,
                tr_format!(
                    "中心偏移   X {x}   Y {y}   Z {z} mm",
                    "Center offsets   X {x}   Y {y}   Z {z} mm"
                ),
            );
            let can_swap = !fixed.locked && fixed.group.is_none();
            let can_move = !moving.locked && moving.group.is_none();
            if !can_move && !can_swap {
                self.edit.pair = super::precision::Pair::default();
                return;
            }
            ui.horizontal(|ui| {
                small(ui, tr_format!("固定 {}", "Fixed {}", fixed.label()));
                if can_swap
                    && tool(
                        ui,
                        tr!("换一个零件移动", "Swap fixed part"),
                        &ic::ARROW_LEFT_RIGHT,
                        true,
                    )
                {
                    self.pick.reverse();
                    self.tip = tr!("已切换要移动的零件", "Fixed part swapped").into();
                }
                small(ui, tr_format!("移动 {}", "Move {}", moving.label()));
            });
            if !can_move {
                return;
            }
        }
        self.surface_controls(ui, a);
    }
    fn shaft_action(&mut self, ui: &mut Ui, a: &mut Assembly) {
        if !self.shaft_selection(a) {
            return;
        }
        let last = a.get(self.active().unwrap()).unwrap();
        let reference_label = last.label();
        let mm = last.size.y * last.factor(1);
        let dir = last.axis(1);
        let overlap = self.pick.iter().enumerate().any(|(i, &x)| {
            self.pick[..i].iter().any(|&y| {
                (a.get(x).unwrap().pos - a.get(y).unwrap().pos)
                    .cross(dir)
                    .length()
                    < 0.01
            })
        });
        ui.horizontal_wrapped(|ui| {
            let hit = ui
                .add(
                    Button::new(
                        RichText::new(tr!("对齐并等长", "Match shaft ends"))
                            .strong()
                            .color(crate::ui::Palette::of(ui).accent),
                    )
                    .fill(crate::ui::Palette::of(ui).tint),
                )
                .on_hover_text(tr!(
                    "按最后选中的光轴对齐两端，保留横向位置。",
                    "Match the last shaft without changing lateral spacing."
                ))
                .clicked();
            small(
                ui,
                tr_format!(
                    "按 {} 对齐 · {mm:.1} mm",
                    "Ref {} · {mm:.1} mm",
                    reference_label
                ),
            );
            if hit {
                self.match_shafts(a);
            }
        });
        if overlap {
            ui.colored_label(
                crate::ui::Palette::of(ui).warning,
                tr!(
                    "这几根光轴在同一直线上，对齐后会重叠",
                    "Collinear shafts will overlap"
                ),
            );
        }
    }
}
fn section(ui: &mut Ui, label: &str) {
    ui.add_space(7.);
    ui.separator();
    ui.add_space(3.);
    ui.label(RichText::new(label).strong().size(13.));
}
pub(super) fn floating(ui: &Ui) -> Frame {
    let colors = crate::ui::Palette::of(ui);
    Frame::new()
        .fill(colors.panel)
        .stroke(Stroke::new(1., colors.line))
        .corner_radius(11)
        .inner_margin(5)
        .shadow(Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(20),
        })
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ToolbarMenu {
    Camera,
    Render,
    Background,
    Selection,
    Actions,
    Motion,
    Display,
}
impl ToolbarMenu {
    fn id(self, ui: &Ui) -> Id {
        ui.make_persistent_id(("assembly-toolbar", self))
    }
}

// Use egui's menu stack so the canvas and global shortcuts respect an open
// menu. Only toolbar entries can replace one another on hover.
fn toolbar_menu(ui: &mut Ui, kind: ToolbarMenu, label: &str, content: impl FnOnce(&mut Ui)) {
    use ToolbarMenu::*;
    use containers::menu::MenuState;
    let id = kind.id(ui);
    let ctx = ui.ctx().clone();
    let open = Popup::is_id_open(&ctx, id);
    let response = if matches!(kind, Actions | Display) {
        ui.add(Button::new(label).selected(open))
    } else {
        menus::trigger(ui, kind, label, open)
    }
    .on_hover_cursor(CursorIcon::PointingHand);
    let over = response.hovered();
    // Hover is suppressed by egui during a drag. Remember the physical entry
    // so releasing a dragged part on this button won't open the menu.
    let within = response.contains_pointer();
    let (now, pressed, released) =
        ctx.input(|i| (i.time, i.pointer.any_down(), i.pointer.any_released()));
    let entered = ctx.data_mut(|data| {
        let was_over = data.get_temp::<bool>(id.with("over")).unwrap_or(false);
        data.insert_temp(id.with("over"), within);
        over && !was_over && !released
    });
    if !open
        && (entered || response.clicked())
        && !pressed
        && (!Popup::is_any_open(&ctx)
            || [
                Camera, Render, Background, Selection, Motion, Actions, Display,
            ]
            .iter()
            .any(|k| Popup::is_id_open(&ctx, k.id(ui))))
    {
        Popup::open_id(&ctx, id);
        ctx.request_repaint();
    }
    // A click on the trigger must never toggle the hover menu closed.
    let behavior = if over {
        PopupCloseBehavior::IgnoreClicks
    } else if matches!(kind, Display | Render) {
        PopupCloseBehavior::CloseOnClickOutside
    } else {
        PopupCloseBehavior::CloseOnClick
    };
    let Some(menu) = Popup::menu(&response)
        .id(id)
        .open_memory(None)
        .close_behavior(behavior)
        .gap(5.)
        .frame(floating(ui).corner_radius(9).inner_margin(7))
        .show(|ui| {
            if !matches!(kind, Actions | Display) {
                ui.set_width(148.);
                ui.spacing_mut().item_spacing.y = 3.;
            }
            content(ui)
        })
    else {
        return;
    };
    let child =
        MenuState::from_id(&ctx, id, |m| m.open_item).and_then(|child| ctx.read_response(child));
    let inside = ctx.pointer_hover_pos().is_some_and(|pos| {
        menu.response.rect.expand(3.).contains(pos)
            || child.is_some_and(|child| child.rect.expand(4.).contains(pos))
    });
    // Bridge the gap to a submenu, including diagonal pointer paths. Do not
    // interrupt dragging the exploded-view slider or a colour control.
    let timer = id.with("leave");
    if over || inside || pressed {
        ctx.data_mut(|data| data.remove::<f64>(timer));
    } else {
        let left = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(timer, || now));
        let remaining = (if matches!(kind, Actions | Display) {
            0.16
        } else {
            0.055
        }) - (now - left);
        if remaining <= 0. {
            Popup::close_id(&ctx, id);
            ctx.data_mut(|data| data.remove::<f64>(timer));
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        }
    }
}
pub(super) fn menu_switch(ui: &mut Ui, label: &str, glyph: Option<&Icon>, value: &mut bool) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 32.),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.add_space(8.);
            let switch = ui.add(Switch::new(value));
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    Id::new(("tool", format!("{label}开关"))),
                    switch.rect.center(),
                )
            });
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), label));
            switch.labelled_by(resp.id);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *value ^= true;
                ui.ctx().request_repaint();
            }
            let ink = crate::ui::Palette::of(ui).ink;
            if let Some(i) = glyph {
                icon(ui.painter(), r.left_center() + vec2(17., 0.), i, 16., ink);
            }
            ui.painter().text(
                r.left_center() + vec2(if glyph.is_some() { 35. } else { 9. }, 0.),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                ink,
            );
        },
    );
}

fn toggle(ui: &mut Ui, t: &str, i: &Icon, on: &mut bool) {
    let colors = crate::ui::Palette::of(ui);
    let (res, click) = ui.allocate_exact_size(Vec2::splat(31.), Sense::click());
    if click.clicked() {
        *on ^= true;
    }
    if *on || click.hovered() {
        ui.painter()
            .rect_filled(res, 7, if *on { colors.tint } else { colors.soft });
    }
    icon(
        ui.painter(),
        res.center(),
        i,
        16.,
        if *on { colors.accent } else { colors.ink },
    );
    click
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(t);
}
impl Bench {
    pub(super) fn controls(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        a: &mut Assembly,
        cam: &mut Camera,
        [snap, grid, dims]: [&mut bool; 3],
    ) -> [Rect; 3] {
        let bar = Rect::from_min_size(r.left_top() + vec2(17., 17.), vec2(r.width() - 34., 46.));
        let mut top = Rect::NOTHING;
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                top = floating(ui)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            self.primary_menus(ui, r, a, cam);
                        });
                    })
                    .response
                    .rect;
            },
        );
        let zoom = Rect::from_min_size(r.right_bottom() - vec2(438., 61.), vec2(423., 46.));
        let bottom = ui.scope_builder(UiBuilder::new().max_rect(zoom).layout(Layout::left_to_right(Align::Center)),|ui|{
            ui.spacing_mut().item_spacing.x=2.;
            floating(ui).show(ui,|ui|{
                ui.horizontal(|ui|{
                            toolbar_menu(ui,ToolbarMenu::Actions,tr!("操作","Actions"), |ui| self.actions(ui, a, cam));
                            divider(ui);
                            toggle(
                                ui,
                                tr!("智能吸附  ·  拖动中按 Option 暂停，按住再拖复制","Snap  ·  Option before drag copies, during drag suspends snapping"),
                                &ic::MAGNET,
                                snap,
                            );
                            toggle(ui, tr!("显示连接点","Connection points"), &ic::CIRCLE_DOT, &mut self.port_view);
                            toggle(ui, tr!("网格","Grid"), &ic::GRID_2_X_2, grid);
                            toggle(ui, tr!("标注尺寸","Dimensions"), &ic::RULER, dims);
                            toolbar_menu(ui,ToolbarMenu::Display,tr!("展示","View"),|ui| self.display_menu(ui,a));
                            divider(ui);
                                if tool(ui, tr!("缩小", "Zoom out"), &ic::MINUS, true) {
                                    cam.zoom = (cam.zoom / 1.2).max(0.03);
                                }
                                if ui
                                    .add_sized(
                                        [49., 27.],
                                        Button::new(format!("{:.0}%", cam.zoom * 100.))
                                            .frame(false),
                                    )
                                    .on_hover_text(tr!("恢复 100%", "Reset zoom"))
                                    .clicked()
                                {
                                    cam.zoom = 1.;
                                    cam.pan = Vec2::ZERO;
                                }
                                if tool(ui, tr!("放大", "Zoom in"), &ic::PLUS, true) {
                                    cam.zoom = (cam.zoom * 1.2).min(35.);
                                }
                                divider(ui);
                                if tool(ui, tr!("适配全图", "Fit all"), &ic::SCAN, true) {
                                    self.fit_canvas(a, cam, r);
                                    ui.ctx().request_repaint();
                                }
                            });
                        })
                        .response
                        .rect
                },
            )
            .inner;
        [top, bottom, self.shelf_prompt(ui, r, a)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Exercise actual pointer hit targets without opening a native save dialog.
    #[test]
    fn split_save_dispatches_distinct_actions() {
        let ctx = Context::default();
        crate::configure(&ctx);
        let mut labels = std::collections::HashMap::new();
        let mut draw = |events: Vec<Event>| {
            let mut result = None;
            let frame = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 300.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        result = save_control(ui);
                    });
                },
            );
            labels.clear();
            for shape in frame.shapes {
                if let Shape::Text(t) = shape.shape {
                    labels.insert(t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5);
                }
            }
            (result, labels.clone())
        };
        let click = |pos| {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    pressed: true,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                },
                Event::PointerButton {
                    pos,
                    pressed: false,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        draw(vec![]);
        let (_, initial) = draw(vec![]);
        assert!(!initial.contains_key("另存为…"));
        let save = initial["保存"];
        draw(vec![Event::PointerMoved(save)]);
        assert_eq!(draw(click(save)).0, Some(SaveAction::Save));
        let menu = ctx.data(|d| d.get_temp::<Pos2>(Id::new(("tool", "保存选项"))).unwrap());
        draw(vec![Event::PointerMoved(menu)]);
        assert_eq!(draw(click(menu)).0, None);
        draw(vec![]);
        let (_, popup) = draw(vec![]);
        let copy = popup["另存为…"];
        draw(vec![Event::PointerMoved(copy)]);
        assert_eq!(draw(click(copy)).0, Some(SaveAction::SaveAs));
    }
}
