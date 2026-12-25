use super::*;
use glam::Vec3;
pub const INK: Color32 = Color32::from_rgb(26, 29, 32);
pub const BLUE: Color32 = Color32::from_rgb(48, 105, 27);
pub const LINE: Color32 = Color32::from_rgb(226, 229, 230);
pub const SOFT: Color32 = Color32::from_rgb(243, 245, 246);
pub const TINT: Color32 = Color32::from_rgb(225, 248, 211);
const MUTED: Color32 = Color32::from_rgb(101, 116, 139);
const WHITE: Color32 = Color32::WHITE;

pub struct Palette {
    pub ink: Color32,
    pub panel: Color32,
    pub line: Color32,
    pub soft: Color32,
    pub accent: Color32,
    pub muted: Color32,
    pub tint: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub swatch_border: Color32,
}
impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                ink: Color32::from_gray(239),
                panel: Color32::from_rgb(31, 34, 37),
                line: Color32::from_gray(66),
                soft: Color32::from_rgb(44, 48, 52),
                accent: Color32::from_rgb(157, 231, 109),
                muted: Color32::from_gray(179),
                tint: Color32::from_rgb(48, 75, 38),
                warning: Color32::from_rgb(255, 182, 140),
                danger: Color32::from_rgb(255, 145, 140),
                swatch_border: Color32::from_white_alpha(90),
            }
        } else {
            Self {
                ink: INK,
                panel: WHITE,
                line: LINE,
                soft: SOFT,
                accent: BLUE,
                muted: MUTED,
                tint: TINT,
                warning: Color32::from_rgb(155, 62, 21),
                danger: Color32::from_rgb(178, 46, 46),
                swatch_border: Color32::from_black_alpha(42),
            }
        }
    }
    // The default gray follows the theme. Keep the stored preference unchanged.
    pub fn canvas_color(ui: &Ui, color: Color32) -> Color32 {
        if ui.visuals().dark_mode && color == Color32::from_rgb(241, 243, 245) {
            Color32::from_rgb(42, 47, 52)
        } else {
            color
        }
    }
    pub fn of(ui: &Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }
}
// Apply inside the popup only. Nested egui menus reset their button padding.
pub(crate) fn menu_panel(ui: &mut Ui, width: f32) {
    let c = Palette::of(ui);
    ui.set_min_width(width);
    let style = ui.style_mut();
    style.spacing.item_spacing.y = 3.;
    style.spacing.button_padding = vec2(10., 5.);
    style.spacing.interact_size.y = 31.;
    style.visuals.widgets.hovered.weak_bg_fill = c.soft;
    style.visuals.widgets.open.weak_bg_fill = c.tint;
    style.visuals.widgets.active.weak_bg_fill = c.tint;
    style.visuals.selection.bg_fill = c.tint;
    style.visuals.selection.stroke.color = c.accent;
}
fn label(ui: &mut Ui, t: &str) {
    let colors = Palette::of(ui);
    ui.label(RichText::new(t).size(12.).color(colors.muted));
}
fn title(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).size(15.).strong());
}
fn rule(ui: &mut Ui) {
    ui.add_space(6.);
    ui.separator();
    ui.add_space(6.);
}
fn block(ui: &mut Ui, t: &str, on: bool) -> bool {
    let colors = Palette::of(ui);
    let b = Button::new(RichText::new(t).color(if on { colors.accent } else { colors.ink }))
        .fill(if on { colors.tint } else { colors.soft })
        .corner_radius(6);
    ui.add_sized([ui.available_width(), 31.], b).clicked()
}
fn field(ui: &mut Ui, name: &str, value: &mut i32, range: std::ops::RangeInclusive<i32>) {
    ui.horizontal(|ui| {
        ui.add_sized([72., 28.], Label::new(name).halign(Align::Min));
        ui.add_sized(
            [ui.available_width() - 32., 28.],
            DragValue::new(value).range(range).speed(1.),
        )
        .on_hover_text(tr!("左右拖动，或单击输入数值", "Drag or click to type"));
        label(ui, "mm");
    });
}
fn layer_icon(p: &Painter, o: Pos2, s: f32, c: Color32) {
    let q = |x: f32, y: f32| o + vec2(x, y) * s;
    p.add(Shape::closed_line(
        vec![q(-1., -0.3), q(0., -0.85), q(1., -0.3), q(0., 0.25)],
        Stroke::new(1.6, c),
    ));
    p.add(Shape::line(
        vec![q(-1., 0.24), q(0., 0.8), q(1., 0.24)],
        Stroke::new(1.6, c),
    ));
}
fn row(ui: &mut Ui, t: &str, right: &str, active: bool) -> bool {
    let colors = Palette::of(ui);
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 33.), Sense::click());
    let c = if active { colors.accent } else { colors.ink };
    let p = ui.painter();
    if active || res.hovered() {
        p.rect_filled(r, 6, if active { colors.tint } else { colors.soft });
    }
    layer_icon(
        p,
        r.left_center() + vec2(16., 0.),
        6.5,
        if active { colors.accent } else { colors.muted },
    );
    p.text(
        r.left_center() + vec2(33., 0.),
        Align2::LEFT_CENTER,
        t,
        FontId::proportional(13.),
        c,
    );
    p.text(
        r.right_center() - vec2(9., 0.),
        Align2::RIGHT_CENTER,
        right,
        FontId::proportional(12.),
        if active { colors.accent } else { colors.muted },
    );
    res.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
impl Studio {
    pub(crate) fn save_status(ui: &mut Ui, at: Pos2, message: &str, failed: Option<&String>) {
        let color = if failed.is_some() {
            Palette::of(ui).warning
        } else {
            Color32::from_rgb(85, 181, 64)
        };
        ui.painter().circle_filled(at, 3.5, color);
        if let Some(e) = failed {
            ui.colored_label(
                color,
                tr!("自动保存异常，请另存为", "Autosave failed. Save As…"),
            )
            .on_hover_text(e);
        } else {
            ui.label(
                RichText::new(message)
                    .size(11.5)
                    .color(Palette::of(ui).muted),
            );
        }
    }
    pub fn status(&self, root: &mut Ui) {
        let colors = Palette::of(root);
        Panel::bottom("status").exact_size(29.).frame(Frame::new().fill(colors.panel).inner_margin(Margin::symmetric(16,0))).show_inside(root,|ui|{
        ui.horizontal_centered(|ui|{
            let (r,_)=ui.allocate_exact_size(vec2(8.,8.),Sense::hover());Self::save_status(ui,r.center(),&self.message,self.autosave_error.as_ref());ui.add_space(14.);label(ui,tr!("拖动层板调高度    ·    滚轮缩放    ·    F 复位","Drag a shelf to adjust height    ·    Scroll to zoom    ·    F to reset"));
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{label(ui,"mm");});
        });
    });
    }
    pub fn tree(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().id_salt("left").show(ui, |ui| {
            if row(
                ui,
                tr!("整体层架", "Shelf assembly"),
                &tr_format!("{} 层", "{} shelves", self.project.levels.len()),
                self.selected.is_none(),
            ) {
                self.selected = None
            }
            ui.add_space(5.);
            label(ui, tr!("层板   /   中心高度", "Shelves   /   Height"));
            for (i, y) in self.project.levels.iter().enumerate().rev() {
                if row(
                    ui,
                    &tr_format!("层板 {:02}", "Shelf {:02}", i + 1),
                    &format!("{y} mm"),
                    self.selected == Some(i),
                ) {
                    self.selected = Some(i);
                }
            }
            ui.add_space(7.);
            for (name, val) in [
                (tr!("竖向光轴", "Uprights"), 4),
                (
                    tr!("固定轴环", "Shaft collars"),
                    self.project.levels.len() * 8,
                ),
                (tr!("脚垫及端盖", "Feet and caps"), 8),
            ] {
                ui.horizontal(|ui| {
                    label(ui, name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        label(ui, &format!("× {val}"));
                    });
                });
            }
            rule(ui);
            title(ui, tr!("快速方案", "Presets"));
            ui.add_space(4.);
            for (name, preset) in Project::shelf_presets() {
                if block(ui, name, false) {
                    self.open_preset(preset);
                }
            }
        });
    }
    pub fn properties(&mut self, ui: &mut Ui, list: bool) {
        let colors = Palette::of(ui);
        ScrollArea::vertical().id_salt("right").show(ui, |ui| {
            let p = &mut self.project;
            if list {
                title(ui, tr!("材料与数量", "Parts and quantities"));
                label(
                    ui,
                    &tr_format!(
                        "{} 件   ·   {}",
                        "{} pcs   ·   {}",
                        p.bom().iter().map(|v| v.1).sum::<usize>(),
                        p.finish.label()
                    ),
                );
                for (item, n) in p.bom() {
                    rule(ui);
                    ui.horizontal(|ui| {
                        ui.label(item);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.colored_label(colors.accent, format!("× {n}"));
                        });
                    });
                }
                rule(ui);
                label(
                    ui,
                    tr!(
                        "用量仅供参考，制作前请核对承重和尺寸。",
                        "Estimates only. Verify load and tolerances."
                    ),
                );
                return;
            }
            title(ui, tr!("整体尺寸", "Overall size"));
            ui.add_space(4.);
            field(ui, tr!("宽度", "Width"), &mut p.width, 300..=1800);
            field(ui, tr!("深度", "Depth"), &mut p.depth, 200..=900);
            let mut h = p.height;
            field(ui, tr!("高度", "Height"), &mut h, p.min_height()..=2000);
            if h != p.height {
                p.resize(h)
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [72., 26.],
                    Label::new(tr!("光轴直径", "Shaft Ø")).halign(Align::Min),
                );
                ComboBox::from_id_salt("dia")
                    .width(118.)
                    .selected_text(format!("Ø {} mm", p.diameter))
                    .show_ui(ui, |ui| {
                        for d in [12, 16, 20, 25] {
                            ui.selectable_value(&mut p.diameter, d, format!("Ø {d} mm"));
                        }
                    });
            });
            rule(ui);
            title(ui, tr!("层板布局", "Layout"));
            ui.horizontal(|ui| {
                ui.add_sized(
                    [72., 28.],
                    Label::new(tr!("层数", "Shelves")).halign(Align::Min),
                );
                let n = p.levels.len();
                if ui.add_enabled(n > 1, Button::new("−")).clicked() {
                    p.distribute(n - 1);
                    self.selected = None;
                }
                ui.add_sized([36., 28.], Label::new(format!("{n}")));
                if ui
                    .add_enabled(n < p.capacity(), Button::new("＋"))
                    .clicked()
                {
                    p.distribute(n + 1);
                    self.selected = None;
                }
            });
            field(ui, tr!("板厚", "Thickness"), &mut p.thickness, 12..=30);
            if let Some(i) = self.selected {
                let range = p.range(i);
                field(
                    ui,
                    &tr_format!("第 {} 层高度", "Shelf {} height", i + 1),
                    &mut p.levels[i],
                    range,
                );
            } else {
                label(
                    ui,
                    tr!("选中层板可单独编辑高度", "Select a shelf to edit height"),
                );
            }
            if block(ui, tr!("等距分布", "Distribute evenly"), false) {
                p.distribute(p.levels.len());
            }
            ui.horizontal(|ui| {
                ui.add(shadcn_egui::components::switch::Switch::new(&mut self.snap));
                ui.label(tr!("按 10 mm 吸附", "Snap to 10 mm"));
            });
            rule(ui);
            title(ui, tr!("层板材质", "Panel finish"));
            ui.add_space(4.);
            if let Some(f) = finish_grid(ui, Some(p.finish.material()), true) {
                p.finish = f;
            }
        });
    }
}
/// Use the same finishes, in the same order, in both design modes.
pub(crate) fn finish_grid(
    ui: &mut Ui,
    current: Option<assembly::Material>,
    shelf: bool,
) -> Option<Finish> {
    let colors = Palette::of(ui);
    let mut picked = None;
    let gap = 4.;
    let columns = if ui.available_width() < 196. { 1 } else { 2 };
    let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
    let compact = width < 117.;
    let text_left = if compact { 20. } else { 28. };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in Finish::ALL.chunks(columns) {
            ui.horizontal(|ui| {
                for &finish in row {
                    let mat = finish.material();
                    let selected = current == Some(mat);
                    let (name, rgb, _) = mat.style();
                    let (name, rgb) = if shelf {
                        (finish.label(), finish.rgb())
                    } else {
                        (name, rgb.map(|v| (v * 255.).round() as u8))
                    };
                    let (r, response) = ui.allocate_exact_size(vec2(width, 26.), Sense::click());
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::SelectableLabel,
                            ui.is_enabled(),
                            selected,
                            name,
                        )
                    });
                    let painter = ui.painter();
                    let hot = response.hovered() || response.has_focus();
                    painter.rect_filled(
                        r,
                        6,
                        if selected {
                            colors.tint
                        } else if hot {
                            colors.soft
                        } else {
                            colors.panel
                        },
                    );
                    painter.rect_stroke(
                        r,
                        6,
                        Stroke::new(
                            if selected { 1.6 } else { 1. },
                            if selected || hot {
                                colors.accent
                            } else {
                                colors.line
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    let chip = Rect::from_center_size(
                        r.left_center() + vec2(text_left * 0.53, 0.),
                        Vec2::splat(if compact { 11. } else { 15. }),
                    );
                    painter.rect_filled(chip, 4, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                    painter.rect_stroke(
                        chip,
                        4,
                        Stroke::new(1., colors.swatch_border),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        r.left_center() + vec2(text_left, 0.),
                        Align2::LEFT_CENTER,
                        name,
                        FontId::proportional(if compact { 10.5 } else { 12. }),
                        if selected { colors.accent } else { colors.ink },
                    );
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        picked = Some(finish);
                    }
                }
            });
        }
    });
    picked
}
fn dimension(p: &Painter, a: Pos2, b: Pos2, normal: Vec2, n: i32) {
    if a.distance(b) < 65. {
        return;
    }
    let u = a + normal * 28.;
    let v = b + normal * 28.;
    let s = Stroke::new(1., Color32::from_rgb(140, 155, 175));
    p.line_segment([a + normal * 6., u + normal * 5.], s);
    p.line_segment([b + normal * 6., v + normal * 5.], s);
    p.line_segment([u, v], s);
    for k in [u, v] {
        p.circle_filled(k, 2.3, MUTED);
    }
    let mid = u.lerp(v, 0.5);
    p.rect_filled(Rect::from_center_size(mid, vec2(65., 21.)), 5, WHITE);
    p.text(
        mid,
        Align2::CENTER_CENTER,
        format!("{n} mm"),
        FontId::proportional(12.),
        INK,
    );
}
fn dimensions(p: &Painter, v: &View, project: &Project) {
    let x = project.width as f32 * 0.5 * v.eye.x.signum();
    let z = project.depth as f32 * 0.5 * v.eye.z.signum();
    let h = project.height as f32;
    let a = v.project(Vec3::new(-x, 0., z));
    let b = v.project(Vec3::new(x, 0., z));
    let c = v.project(Vec3::new(x, 0., -z));
    let perp = |a: Pos2, b: Pos2| {
        let d = b - a;
        vec2(-d.y, d.x).normalized() * d.x.signum()
    };
    if v.eye.z.abs() > 0.1 {
        dimension(p, a, b, perp(a, b), project.width);
    }
    if v.eye.x.abs() > 0.1 {
        dimension(p, b, c, perp(b, c), project.depth);
    }
    let (lo, hi) = if a.x < c.x {
        (a, v.project(Vec3::new(-x, h, z)))
    } else {
        (c, v.project(Vec3::new(x, h, -z)))
    };
    dimension(p, lo, hi, vec2(-1., 0.), project.height);
}
impl Studio {
    pub fn viewport(&mut self, root: &mut Ui) {
        let colors = Palette::of(root);
        let ctx = root.ctx().clone();
        Frame::new().fill(colors.soft).show(root, |ui| {
            ui.add_space(12.);
            ui.horizontal(|ui| {
                ui.add_space(10.);
                for (name, yaw, tilt) in [
                    (tr!("正视", "Front"), 0., 0.),
                    (tr!("侧视", "Side"), std::f32::consts::FRAC_PI_2, 0.),
                    (tr!("俯视", "Top"), 0., 1.5706),
                ] {
                    let active = self.cam.aligned(yaw, tilt);
                    if ui
                        .add(
                            Button::new(RichText::new(name).color(if active {
                                colors.accent
                            } else {
                                colors.ink
                            }))
                            .fill(colors.panel),
                        )
                        .clicked()
                    {
                        self.cam = Camera {
                            yaw,
                            tilt,
                            ..Default::default()
                        };
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(10.);
                    if ui
                        .add(Button::new(tr!("复位", "Reset")).fill(colors.panel))
                        .clicked()
                    {
                        self.cam = Camera::default();
                    }
                    ui.label(tr!("网格", "Grid"));
                    ui.add(shadcn_egui::components::switch::Switch::new(&mut self.grid));
                    ui.label(tr!("尺寸", "Dimensions"));
                    ui.add(shadcn_egui::components::switch::Switch::new(&mut self.dims));
                });
            });
            let (r, res) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
            let view = self.cam.view(r, &self.project);
            let events = ctx.input(|i| i.events.clone());
            for e in &events {
                if let Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } = e
                    && ctx.layer_id_at(*pos) == Some(ui.layer_id())
                {
                    self.drag = Gesture::press(&view, self.cam, &self.project, *button, *pos);
                }
                if let Some(g) = self.drag
                    && g.update(
                        e,
                        &mut self.project,
                        &mut self.cam,
                        &mut self.selected,
                        self.snap,
                        self.bench.reverse_orbit,
                    )
                {
                    self.drag = None;
                }
            }
            if !ctx.text_edit_focused()
                && let Some(k) = self.selected
            {
                let delta = ctx.input(|i| {
                    (i.num_presses(Key::ArrowUp) as i32 - i.num_presses(Key::ArrowDown) as i32)
                        * if i.modifiers.shift { 10 } else { 1 }
                });
                if delta != 0 {
                    self.project.move_to(k, self.project.levels[k] + delta);
                }
            }
            if res.hovered() {
                let factor =
                    ctx.input(|i| (i.smooth_scroll_delta.y * 0.003).exp() * i.zoom_delta());
                self.cam.zoom = (self.cam.zoom * factor).clamp(0.35, 5.);
                let over = res
                    .hover_pos()
                    .and_then(|pos| view.pick(&self.project, pos));
                ctx.set_cursor_icon(
                    if self.drag.is_some_and(Gesture::is_layer)
                        || over.is_some() && self.cam.can_drag_layer()
                    {
                        CursorIcon::ResizeVertical
                    } else if res.dragged() {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    },
                );
            }
            let view = self.cam.view(r, &self.project);
            let tex = self.gpu.draw(
                &self.project,
                self.selected,
                &view,
                ctx.pixels_per_point(),
                self.grid,
                false,
            );
            let painter = ui.painter_at(r);
            painter.image(tex, r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), WHITE);
            if self.dims {
                dimensions(&painter, &view, &self.project);
            }
            let label = if let Some(i) = self.selected {
                tr_format!(
                    "层板 {:02}   ·   高度 {} mm",
                    "Shelf {:02}   ·   Height {} mm",
                    i + 1,
                    self.project.levels[i]
                )
            } else {
                format!(
                    "{} × {} × {} mm",
                    self.project.width, self.project.depth, self.project.height
                )
            };
            painter.text(
                r.left_bottom() + vec2(18., -17.),
                Align2::LEFT_BOTTOM,
                label,
                FontId::proportional(12.),
                colors.muted,
            );
            painter.text(
                r.right_bottom() - vec2(18., 17.),
                Align2::RIGHT_BOTTOM,
                format!("{:.0}%", self.cam.zoom * 100.),
                FontId::proportional(12.),
                colors.muted,
            );
        });
    }
}
