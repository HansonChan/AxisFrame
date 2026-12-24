use super::*;
use crate::ui::Palette;
use glam::Quat;

pub(super) fn trigger(ui: &mut Ui, kind: ToolbarMenu, label: &str, open: bool) -> Response {
    let c = Palette::of(ui);
    let title = match kind {
        ToolbarMenu::Camera => tr!("视图", "View"),
        ToolbarMenu::Render => tr!("模式", "Mode"),
        ToolbarMenu::Background => tr!("背景", "BG"),
        ToolbarMenu::Selection => tr!("选择", "Select"),
        _ => "3D",
    };
    let w = ui
        .data(|d| d.get_temp::<f32>(ui.id().with("menu-width")))
        .unwrap_or(94.);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 32.), Sense::click());
    let p = ui.painter().with_clip_rect(r);
    p.rect_filled(
        r,
        4,
        if open {
            c.tint
        } else if resp.hovered() {
            c.line
        } else {
            c.soft
        },
    );
    let mut x = r.left() + 6.;
    let font = FontId::proportional(12.);
    let value = p.layout_no_wrap(label.to_owned(), font, c.ink);
    let caption = p.layout_no_wrap(title.to_owned(), FontId::proportional(10.5), c.muted);
    if caption.size().x + value.size().x + 30. <= w {
        let advance = caption.size().x + 5.;
        p.galley(
            pos2(x, r.center().y - caption.size().y / 2.),
            caption,
            c.muted,
        );
        x += advance;
    }
    p.galley(pos2(x, r.center().y - value.size().y / 2.), value, c.ink);
    let at = r.right_center() - vec2(10., 0.);
    let dy = if open { -2. } else { 2. };
    p.line(
        vec![at + vec2(-4., -dy), at + vec2(0., dy), at + vec2(4., -dy)],
        Stroke::new(1.4, c.muted),
    );
    resp
}

fn row(
    ui: &mut Ui,
    label: &str,
    image: Option<&Icon>,
    key: &str,
    enabled: bool,
    active: bool,
) -> bool {
    let c = Palette::of(ui);
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 31.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    if active || (response.hovered() && enabled) {
        p.rect_filled(r, 3, if active { c.tint } else { c.soft });
    }
    let ink = if !enabled {
        c.muted.gamma_multiply(0.55)
    } else if active {
        c.accent
    } else if label == tr!("删除组件", "Delete part") {
        Color32::from_rgb(213, 69, 63)
    } else {
        c.ink
    };
    let mut at = r.left_center() + vec2(9., 0.);
    if let Some(i) = image {
        icon(p, at + vec2(7., 0.), i, 14., ink);
        at.x += 23.;
    }
    p.text(
        at,
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        ink,
    );
    if !key.is_empty() {
        p.text(
            r.right_center() - vec2(9., 0.),
            Align2::RIGHT_CENTER,
            key,
            FontId::proportional(11.),
            if enabled { c.muted } else { ink },
        );
    }
    if enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        ui.close();
        return true;
    }
    false
}
impl Bench {
    pub(super) fn primary_menus(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        a: &mut Assembly,
        cam: &mut Camera,
    ) {
        let wide = r.width() >= 590.;
        let w = ((r.width() - if wide { 245. } else { 150. }) / 5.).clamp(
            52.,
            if crate::language::english() {
                122.
            } else {
                100.
            },
        );
        ui.data_mut(|d| d.insert_temp(ui.id().with("menu-width"), w));
        let align = tr!("智能对齐", "Align");
        let enabled =
            !self.display.exploding() && a.parts.iter().any(|p| self.shown(p) && !p.locked);
        if if wide {
            ui.add_enabled(
                enabled,
                Btn::new(align)
                    .icon(&ic::WAND_SPARKLES)
                    .variant(Variant::Ghost)
                    .size(Size::Sm),
            )
            .clicked()
        } else {
            tool(ui, align, &ic::WAND_SPARKLES, enabled)
        } {
            self.open_alignment(a);
        }
        let exploded = self.display.exploding();
        let label = if exploded {
            tr!("复原", "Restore")
        } else {
            tr!("爆炸图", "Explode")
        };
        if if wide {
            ui.add(
                Btn::new(label)
                    .icon(&ic::LAYERS)
                    .size(Size::Sm)
                    .variant(Variant::Ghost),
            )
            .clicked()
        } else {
            tool(ui, label, &ic::LAYERS, true)
        } {
            if exploded {
                self.display.restore();
            } else {
                self.display.exploded = 0.65;
            }
            self.fit(a);
        }
        let views = [
            (tr!("顶视", "Top"), 0., 1.5706),
            (tr!("正视", "Front"), 0., 0.),
            (tr!("侧视", "Side"), std::f32::consts::FRAC_PI_2, 0.),
        ];
        let aligned = views.iter().position(|&(_, yaw, tilt)| {
            (cam.tilt - tilt).abs() < 0.001 && (cam.yaw - yaw).abs() < 0.001
        });
        let view = if cam.perspective {
            tr!("透视", "Perspective")
        } else {
            aligned.map_or(tr!("平行", "Parallel"), |i| views[i].0)
        };
        toolbar_menu(ui, ToolbarMenu::Camera, view, |ui| {
            // Switching projection preserves the viewing angle, focus, pan and zoom.
            for (label, perspective) in [
                (tr!("平行投影", "Parallel projection"), false),
                (tr!("透视投影", "Perspective projection"), true),
            ] {
                if row(ui, label, None, "", true, cam.perspective == perspective) {
                    cam.perspective = perspective;
                }
            }
            ui.separator();
            for (i, (label, yaw, tilt)) in views.into_iter().enumerate() {
                if row(
                    ui,
                    label,
                    None,
                    "",
                    true,
                    !cam.perspective && aligned == Some(i),
                ) {
                    *cam = Camera {
                        yaw,
                        tilt,
                        ..Default::default()
                    };
                    self.fit(a);
                }
            }
        });
        let wire = tr!("线框", "Wireframe");
        let solid = tr!("实体", "Solid");
        let mode = if self.wireframe { wire } else { solid };
        toolbar_menu(ui, ToolbarMenu::Render, mode, |ui| {
            for (label, wireframe) in [(wire, true), (solid, false)] {
                if row(ui, label, None, "", true, self.wireframe == wireframe) {
                    self.wireframe = wireframe;
                }
            }
            ui.separator();
            let label = tr!("标签", "Tags");
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 32.),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.add_space(8.);
                    let switch = ui.add(Switch::new(&mut self.show_tags));
                    #[cfg(test)]
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(Id::new(("tool", "标签开关")), switch.rect.center())
                    });
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click());
                    resp.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), label)
                    });
                    switch.labelled_by(resp.id);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.show_tags ^= true;
                        ui.ctx().request_repaint();
                    }
                    ui.painter().text(
                        r.left_center() + vec2(9., 0.),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(12.5),
                        Palette::of(ui).ink,
                    );
                },
            );
        });
        let colors = [
            (tr!("黑", "Black"), Color32::BLACK),
            (tr!("灰", "Gray"), Color32::from_rgb(241, 243, 245)),
            (tr!("白", "White"), WHITE),
        ];
        let bg = if self.room_bg {
            if self.photo_active {
                tr!("照片", "Photo")
            } else {
                tr!("客厅", "Room")
            }
        } else {
            colors
                .iter()
                .find(|(_, c)| *c == self.display.background)
                .map_or(tr!("自定", "Custom"), |v| v.0)
        };
        toolbar_menu(ui, ToolbarMenu::Background, bg, |ui| {
            for (label, color) in colors {
                let (r, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click());
                let c = Palette::of(ui);
                let p = ui.painter();
                if response.hovered() || bg == label {
                    p.rect_filled(r, 5, if bg == label { c.tint } else { c.soft });
                }
                let sample =
                    Rect::from_center_size(r.left_center() + vec2(16., 0.), Vec2::splat(14.));
                p.rect_filled(sample, 3, color);
                p.rect_stroke(sample, 3, Stroke::new(1., c.line), StrokeKind::Inside);
                p.text(
                    r.left_center() + vec2(32., 0.),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.5),
                    c.ink,
                );
                if bg == label {
                    icon(
                        p,
                        r.right_center() - vec2(16., 0.),
                        &ic::CHECK,
                        14.,
                        c.accent,
                    );
                }
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    ui.close();
                    self.room_bg = false;
                    self.photo_active = false;
                    self.display.background = color;
                }
            }
            ui.separator();
            if row(
                ui,
                tr!("客厅", "Room"),
                Some(&ic::SOFA),
                "",
                true,
                self.room_bg && !self.photo_active,
            ) {
                self.room_bg = true;
                self.photo_active = false;
            }
            if row(
                ui,
                tr!("上传照片", "Choose photo"),
                Some(&ic::IMAGE),
                "",
                true,
                self.photo_active && self.room_bg,
            ) && let Some(path) = rfd::FileDialog::new()
                .add_filter(tr!("图片", "Images"), &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                let result = std::fs::read(path)
                    .map_err(|e| e.to_string())
                    .and_then(|data| presentation::decode_reference(&data));
                match result {
                    Ok(img) => {
                        self.photo = Some(texture(ui.ctx(), img, "canvas-photo"));
                        self.room_bg = true;
                        self.photo_active = true;
                    }
                    Err(e) => self.tip = e,
                }
            }
        });
        let choices = [
            (tr!("点击", "Click"), &ic::MOUSE_POINTER_2, "V"),
            (tr!("框选", "Box"), &ic::SCAN_SEARCH, "B"),
        ];
        toolbar_menu(
            ui,
            ToolbarMenu::Selection,
            choices[self.edit.box_mode as usize].0,
            |ui| {
                for (i, (label, image, key)) in choices.into_iter().enumerate() {
                    if row(
                        ui,
                        label,
                        Some(image),
                        key,
                        true,
                        self.edit.box_mode == (i == 1),
                    ) {
                        self.edit.box_mode = i == 1;
                        self.tip.clear();
                    }
                }
            },
        );
        let moves = [
            (Tool::Move, tr!("移动", "Move"), "G"),
            (Tool::Rotate, tr!("旋转", "Rotate"), "R"),
            (Tool::Scale, tr!("缩放", "Scale"), "S"),
        ];
        toolbar_menu(
            ui,
            ToolbarMenu::Motion,
            moves[self.edit.tool as usize].1,
            |ui| {
                for (tool, label, key) in moves {
                    if row(ui, label, None, key, true, self.edit.tool == tool) {
                        self.edit.tool = tool;
                        self.mode = 0;
                        self.tip.clear();
                    }
                }
            },
        );
    }
}

fn heading(ui: &mut Ui, name: &str, code: &str) {
    let c = Palette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
    ui.painter().text(
        r.left_center() + vec2(8., 0.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(11.),
        c.muted,
    );
    ui.painter().text(
        r.right_center() - vec2(8., 0.),
        Align2::RIGHT_CENTER,
        code,
        FontId::monospace(11.),
        c.ink,
    );
    ui.separator();
}
fn item(ui: &mut Ui, name: &str, image: &Icon, key: &str, on: bool) -> bool {
    row(ui, name, Some(image), key, on, false)
}
impl Bench {
    fn paste_row(&mut self, ui: &mut Ui, a: &mut Assembly) {
        if item(
            ui,
            tr!("粘贴", "Paste"),
            &ic::CLIPBOARD_PASTE,
            "⌘V",
            !self.edit.clipboard.parts.is_empty(),
        ) {
            self.paste_parts(a, true, None);
        }
    }
    pub(in crate::workbench) fn blank_menu(
        &mut self,
        ui: &mut Ui,
        a: &mut Assembly,
        cam: &mut Camera,
        snap: bool,
    ) -> bool {
        heading(ui, tr!("画布操作", "Canvas actions"), "3D");
        if item(
            ui,
            tr!("全选可见零件", "Select all visible"),
            &ic::SCAN_SEARCH,
            "⌘A",
            true,
        ) {
            self.select_visible(a);
            if !self.pick.is_empty() {
                self.activate = Some(Pane::Props);
            }
        }
        if item(
            ui,
            tr!("清除选择", "Clear selection"),
            &ic::MOUSE_POINTER_2,
            "",
            !self.pick.is_empty(),
        ) {
            self.pick.clear();
        }
        self.paste_row(ui, a);
        if item(ui, tr!("框选", "Box select"), &ic::SCAN_SEARCH, "B", true) {
            self.edit.box_mode = true;
            self.tip.clear();
        }
        ui.separator();
        if item(
            ui,
            tr!("显示全部零件", "Show all parts"),
            &ic::EYE,
            "",
            true,
        ) {
            self.hide(a, true);
        }
        if item(
            ui,
            tr!("恢复默认视图", "Reset view"),
            &ic::ROTATE_CCW,
            "",
            true,
        ) {
            *cam = Camera::default();
            self.fit(a);
        }
        ui.separator();
        for (label, image, sku) in [
            (tr!("光轴杆件", "Shaft rod"), &ic::LAYERS, START[0]),
            (tr!("层板", "Shelf panel"), &ic::GRID_3_X_3, "PANEL-001"),
            (
                tr!("十字型连接件", "Cross connector"),
                &ic::TARGET,
                START[1],
            ),
        ] {
            if item(ui, label, image, "", true) {
                self.insert(a, sku, snap);
            }
        }
        ui.separator();
        item(ui, tr!("保存项目", "Save project"), &ic::SAVE, "⌘S", true)
    }
    pub(in crate::workbench) fn quick_rotate(&self, ui: &mut Ui, a: &mut Assembly, can_edit: bool) {
        for (i, axis) in AXES.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.add_sized([22., 28.], Label::new(["X", "Y", "Z"][i]));
                let width = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
                for deg in [-90_f32, -45., 45., 90.] {
                    let (r, res) = ui.allocate_exact_size(
                        vec2(width, 27.),
                        if can_edit {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    res.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Button,
                            can_edit,
                            format!("{} {deg:+}°", ["X", "Y", "Z"][i]),
                        )
                    });
                    let c = Palette::of(ui);
                    let color = if can_edit {
                        c.ink
                    } else {
                        c.muted.gamma_multiply(0.5)
                    };
                    ui.painter().rect(
                        r,
                        3,
                        if res.hovered() && can_edit {
                            c.tint
                        } else {
                            c.panel
                        },
                        Stroke::new(1., c.line),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        format!("{deg:+}°"),
                        FontId::proportional(12.),
                        color,
                    );
                    if can_edit && res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        a.transform(
                            &self.pick,
                            V::ZERO,
                            Quat::from_axis_angle(*axis, deg.to_radians()),
                            1.,
                        );
                        ui.close();
                    }
                }
            });
            ui.add_space(4.);
        }
    }

    fn alignment_menu(&mut self, ui: &mut Ui, a: &mut Assembly) -> bool {
        let Some(anchor) = self.active().and_then(|id| a.get(id)) else {
            return false;
        };
        let reference = if let Some(g) = anchor.group {
            tr_format!("编组 {g}", "Group {g}")
        } else {
            anchor.label()
        };
        let groups = self.selected_groups(a);
        let enabled = !a.parts.iter().any(|p| {
            p.locked
                && p.id != anchor.id
                && !(p.group.is_some() && p.group == anchor.group)
                && (self.pick.contains(&p.id) || p.group.is_some_and(|g| groups.contains(&g)))
        });
        heading(ui, tr!("对齐到最后所选", "Align to last"), &reference);
        ui.add_space(3.);
        let mut request = None;
        for (axis, labels) in [
            [
                tr!("左对齐", "Left"),
                tr!("X 居中", "Center X"),
                tr!("右对齐", "Right"),
            ],
            [
                tr!("底对齐", "Bottom"),
                tr!("Y 居中", "Center Y"),
                tr!("顶对齐", "Top"),
            ],
            [
                tr!("后对齐", "Back"),
                tr!("Z 居中", "Center Z"),
                tr!("前对齐", "Front"),
            ],
        ]
        .into_iter()
        .enumerate()
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.add_sized([18., 28.], Label::new(["X", "Y", "Z"][axis]));
                let w = (ui.available_width() - 8.) / 3.;
                for (edge, label) in labels.into_iter().enumerate() {
                    let c = Palette::of(ui);
                    let response = ui.add_enabled(
                        enabled,
                        Button::new(RichText::new(label).size(12.))
                            .stroke(Stroke::new(1., c.line))
                            .min_size(vec2(w, 26.))
                            .corner_radius(4),
                    );
                    if response
                        .on_disabled_hover_text(tr!(
                            "请先解锁要移动的零件",
                            "Unlock moving parts first"
                        ))
                        .clicked()
                    {
                        request = Some((axis, edge, label));
                    }
                }
            });
            ui.add_space(2.);
        }
        if let Some((axis, edge, label)) = request {
            let before = a.links.len();
            self.tip = match a.align_selection(&self.pick, axis, edge) {
                Ok(()) if a.links.len() < before => tr_format!(
                    "已对齐，{} 处连接需检查",
                    "Aligned · check {} connections",
                    before - a.links.len()
                ),
                Ok(()) => tr_format!(
                    "{label}  ·  基准 {reference}",
                    "{label}  ·  Reference {reference}"
                ),
                Err(msg) => msg.into(),
            };
            ui.close();
            return true;
        }
        if groups.is_empty()
            && self.shaft_selection(a)
            && item(
                ui,
                tr!("对齐并等长", "Match shaft ends"),
                &ic::RULER,
                "",
                true,
            )
        {
            self.match_shafts(a);
            return true;
        }
        ui.separator();
        false
    }
    pub(in crate::workbench) fn part_menu(
        &mut self,
        ui: &mut Ui,
        a: &mut Assembly,
        cam: &Camera,
        id: u32,
        point: V,
    ) {
        let Some(part) = a.get(id) else {
            ui.close();
            return;
        };
        let unlocked = !part.locked;
        heading(ui, tr!("组件操作", "Part actions"), &part.label());
        let can_edit = !self.locked(a);
        let (join, split, locked) = self.group_options(a);
        if join && self.alignment_menu(ui, a) {
            return;
        }
        if join
            && item(
                ui,
                tr!("编组", "Group"),
                &ic::GROUP,
                "⌘G",
                can_edit && !locked,
            )
        {
            self.group(a, true);
            return;
        }
        if split && item(ui, tr!("解除编组", "Ungroup"), &ic::UNLINK, "⇧⌘G", !locked) {
            self.group(a, false);
            return;
        }
        if self.editable_group(a).is_some()
            && item(
                ui,
                tr!("重命名编组", "Rename group"),
                &ic::PENCIL,
                "F2",
                true,
            )
        {
            self.rename_group(a);
            return;
        }
        let horizontal = if cam.yaw.cos().abs() >= cam.yaw.sin().abs() {
            0
        } else {
            2
        };
        if item(
            ui,
            tr!("在此添加组件", "Add component here"),
            &ic::PLUS,
            "",
            true,
        ) {
            self.edit.picker = Some((id, point, String::new()));
        }
        if item(
            ui,
            tr!("镜像复制", "Mirror duplicate"),
            &ic::FLIP_HORIZONTAL_2,
            if horizontal == 0 { "X" } else { "Z" },
            true,
        ) {
            self.paste_parts(a, false, Some(horizontal));
        }
        ui.separator();
        ui.add_space(3.);
        small(ui, tr!("快捷旋转", "Quick rotate"));
        ui.add_space(4.);
        self.quick_rotate(ui, a, can_edit);
        for (label, axis, image) in [
            (
                tr!("左右翻转", "Flip horizontally"),
                horizontal,
                &ic::FLIP_HORIZONTAL_2,
            ),
            (tr!("上下翻转", "Flip vertically"), 1, &ic::FLIP_VERTICAL_2),
        ] {
            if item(ui, label, image, "", can_edit) {
                self.flip_or_reset(a, axis);
            }
        }
        ui.separator();
        if item(ui, tr!("复制", "Copy"), &ic::COPY, "⌘C", true) {
            self.copy_parts(a, ui.ctx());
        }
        self.paste_row(ui, a);
        if item(
            ui,
            tr!("自动修复连接", "Repair connections"),
            &ic::WAND_SPARKLES,
            "",
            unlocked && a.needs_repair(id),
        ) {
            a.resolve_for(Some(id));
            self.tip = if a.needs_repair(id) {
                tr!("仍有连接需要检查", "Some connections need review")
            } else {
                tr!("已修复连接", "Connections restored")
            }
            .into();
        }
        if item(
            ui,
            tr!("重置变换", "Reset transform"),
            &ic::ROTATE_CCW,
            "",
            unlocked,
        ) {
            self.pick = vec![id];
            self.flip_or_reset(a, 4);
        }
        if item(
            ui,
            tr!("删除组件", "Delete part"),
            &ic::TRASH_2,
            "",
            unlocked,
        ) {
            self.pick = vec![id];
            self.request_delete(a);
        }
    }
    pub(super) fn pick_here(&mut self, ctx: &Context, a: &mut Assembly, snap: bool) {
        let Some((anchor, point, query)) = &mut self.edit.picker else {
            return;
        };
        let (anchor, point) = (*anchor, *point);
        let mut add = None;
        let response = Dialog::Add.show(
            ctx,
            tr!("在此添加组件", "Add component here"),
            Footer::Cancel,
            |ui| {
                search(ui, query, tr!("查找组件或规格", "Find a component or size"));
                ui.horizontal(|ui| {
                    ui.label(tr!("光轴方向", "Shaft axis"));
                    for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                        ui.selectable_value(&mut self.axis, k, name);
                    }
                });
                let q = query.trim().to_lowercase();
                let mut any = false;
                ScrollArea::vertical()
                    .id_salt("add-list")
                    .max_height(352.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for sku in START {
                            let d = lookup(sku).unwrap();
                            let matches = |p: &Def| {
                                p.corner_alias(&q)
                                    || format!(
                                        "{} {} {} {}",
                                        p.name,
                                        p.english_title(),
                                        p.sku,
                                        size_label(p)
                                    )
                                    .to_lowercase()
                                    .contains(&q)
                            };
                            let variants: Vec<_> = CATALOG
                                .iter()
                                .filter(|p| p.family == d.family && matches(p))
                                .collect();
                            if variants.is_empty() {
                                continue;
                            }
                            any = true;
                            ui.horizontal(|ui| {
                                let def = if matches(d) { d } else { variants[0] };
                                let width = ui.available_width()
                                    - if variants.len() > 1 { 114. } else { 0. };
                                let row = ui
                                    .allocate_ui_with_layout(
                                        vec2(width, 58.),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(width);
                                            dialog::entry(
                                                ui,
                                                d.title(),
                                                Some(&size_label(def)),
                                                false,
                                            )
                                        },
                                    )
                                    .inner;
                                #[cfg(test)]
                                ui.ctx().data_mut(|data| {
                                    data.insert_temp(Id::new(("picker", sku)), row.rect.center())
                                });
                                if row.clicked() {
                                    add = Some(def);
                                    ui.close();
                                }
                                if variants.len() > 1 {
                                    ui.menu_button(tr!("选择规格", "Sizes"), |ui| {
                                        crate::ui::menu_panel(ui, 158.);
                                        ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                                            for part in variants {
                                                if ui.button(size_label(part)).clicked() {
                                                    add = Some(part);
                                                    ui.close();
                                                }
                                            }
                                        });
                                    });
                                }
                            });
                        }
                        if !any {
                            dialog::hint(
                                ui,
                                tr!(
                                    "没有匹配的组件，请试试其他名称或规格。",
                                    "No matches. Try another name or size."
                                ),
                            );
                        }
                    });
            },
        );
        if response == Answer::Cancel || add.is_some() {
            self.edit.picker = None;
        }
        if let Some(def) = add
            && a.get(anchor).is_some()
            && self.capacity(a, &def.sku)
        {
            self.pick = vec![anchor];
            let id = self.place(a, &def.sku, point);
            let mut connected = false;
            if snap {
                let mut candidate = self.snap_scene(a);
                if candidate.solve(id, &[anchor], SNAP).is_ok() {
                    let p = a.get_mut(id).unwrap();
                    p.pos = candidate.get(id).unwrap().pos;
                    p.home = Some(p.pos);
                    a.links = candidate.links;
                    a.unresolved = candidate.unresolved;
                    a.axial = candidate.axial;
                    connected = true;
                } else {
                    connected = self.settle(a, id, None);
                }
            }
            self.edit.isolate.clear();
            self.select(a, id, false);
            self.activate = Some(Pane::Props);
            self.tip = if connected {
                tr!("已吸附并建立连接", "Snapped and connected")
            } else {
                tr!("已在点选位置添加组件", "Placed at the chosen point")
            }
            .into();
        }
    }
}
