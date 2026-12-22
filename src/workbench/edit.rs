use super::*;
use glam::Quat;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Tool {
    #[default]
    Move,
    Rotate,
    Scale,
}
pub(super) struct Resize {
    pub original: V,
    pub target: V,
    pub uniform: bool,
    pub error: Option<&'static str>,
}
#[derive(Default)]
pub(super) struct Editor {
    pub(super) drill: Option<super::drill::Drill>,
    pub(super) pair: super::precision::Pair,
    pub tool: Tool,
    pub box_mode: bool,
    pub picker: Option<(u32, V, String)>,
    pub rotation_axis: usize,
    pub isolate: Vec<u32>,
    pub step: f32,
    pub(super) clipboard: Assembly,
    pub(super) paste_count: u32,
    pub resize: Option<Resize>,
    pub rack: Option<V>,
    pub locate: bool,
    pub rename: Option<(u32, String, bool)>,
    pub help: bool,
    pub advanced: bool,
    pub confirm_delete: bool,
}

const VIEWS: [(f32, f32); 4] = [
    (0.57, 0.39),
    (0., 0.),
    (std::f32::consts::FRAC_PI_2, 0.),
    (0., 1.5706),
];

impl Bench {
    pub(super) fn shown(&self, p: &Part) -> bool {
        self.display
            .revealing
            .is_some_and(|ids| self.pick == ids && ids.contains(&p.id))
            || (!p.hidden && (self.edit.isolate.is_empty() || self.edit.isolate.contains(&p.id)))
    }
    pub(super) fn visible(&self, a: &Assembly) -> Assembly {
        let mut v = a.clone();
        v.parts.retain(|p| self.shown(p));
        // Only the rendered copy reveals a hidden part during inspection.
        for p in &mut v.parts {
            p.hidden = false;
        }
        v.surfaces.retain(|s| {
            v.parts.iter().any(|p| p.id == s.fixed) && v.parts.iter().any(|p| p.id == s.moving)
        });
        v.unresolved.retain(|l| {
            v.parts.iter().any(|p| p.id == l.shaft) && v.parts.iter().any(|p| p.id == l.joint)
        });
        v.links.retain(|l| {
            v.parts.iter().any(|p| p.id == l.shaft) && v.parts.iter().any(|p| p.id == l.joint)
        });
        v.clean_axial();
        v
    }
    pub(crate) fn select_visible(&mut self, a: &Assembly) {
        self.pick = a
            .parts
            .iter()
            .filter(|p| self.shown(p))
            .map(|p| p.id)
            .collect();
        self.tip.clear();
    }
    pub(super) fn select(&mut self, a: &Assembly, id: u32, multi: bool) {
        let Some(p) = a.get(id) else { return };
        if !multi {
            self.pick.clear();
        }
        let toggle = self.pick.contains(&id);
        let member = |q: &Part| q.id == id || (p.group.is_some() && q.group == p.group);
        self.pick.retain(|i| !a.get(*i).is_some_and(member));
        if !toggle {
            self.pick.extend(
                a.parts
                    .iter()
                    .filter(|q| q.id != id && member(q))
                    .map(|q| q.id),
            );
            self.pick.push(id);
        }
        self.tip.clear();
    }
    pub(super) fn locked(&self, a: &Assembly) -> bool {
        self.pick
            .iter()
            .any(|id| a.get(*id).is_some_and(|p| p.locked))
    }
    pub(super) fn selected_groups(&self, a: &Assembly) -> std::collections::BTreeSet<u32> {
        self.pick
            .iter()
            .filter_map(|&id| a.get(id)?.group)
            .collect()
    }
    pub(super) fn group_options(&self, a: &Assembly) -> (bool, bool, bool) {
        let groups = self.selected_groups(a);
        let loose = self
            .pick
            .iter()
            .filter(|&&id| a.get(id).is_some_and(|p| p.group.is_none()))
            .count();
        let locked = a
            .parts
            .iter()
            .any(|p| p.locked && p.group.is_some_and(|g| groups.contains(&g)));
        (groups.len() + loose >= 2, !groups.is_empty(), locked)
    }
    pub(super) fn group(&mut self, a: &mut Assembly, join: bool) {
        let (can_join, can_split, locked) = self.group_options(a);
        if locked || (join && self.locked(a)) {
            self.tip = tr!("请先解锁组内零件", "Unlock the parts first").into();
            return;
        }
        if join && !can_join {
            self.tip = tr!(
                "请选择至少两个独立零件或编组",
                "Select at least two parts or groups"
            )
            .into();
            return;
        }
        if !join && !can_split {
            self.tip = tr!("请选择要解除的编组", "Select a group to ungroup").into();
            return;
        }
        // Box selection and search can return only part of a group. Always edit the whole group.
        let groups = self.selected_groups(a);
        let mut members: Vec<_> = a
            .parts
            .iter()
            .filter(|p| p.group.is_some_and(|g| groups.contains(&g)) && !self.pick.contains(&p.id))
            .map(|p| p.id)
            .collect();
        members.extend_from_slice(&self.pick);
        let id = a
            .parts
            .iter()
            .flat_map(Part::groups)
            .max()
            .unwrap_or_default()
            + 1;
        if join
            && (id >= 1_000_000
                || a.parts
                    .iter()
                    .any(|p| members.contains(&p.id) && p.subgroups.len() >= 32))
        {
            self.tip = tr!("组层级或数量达到上限", "Group limit reached").into();
            return;
        }
        self.pick = members;
        for p in &mut a.parts {
            if self.pick.contains(&p.id) {
                if join {
                    if let Some(g) = p.group {
                        p.subgroups.push((g, std::mem::take(&mut p.group_name)));
                    }
                    p.group = Some(id);
                } else if let Some((g, name)) = p.subgroups.pop() {
                    p.group = Some(g);
                    p.group_name = name;
                } else {
                    p.group = None;
                    p.group_name.clear();
                }
            }
        }
        self.tip = if join {
            tr_format!(
                "编组 {id}  ·  {} 个零件",
                "Group {id}  ·  {} parts",
                self.pick.len()
            )
        } else {
            tr!(
                "已解除编组，零件仍处于多选状态",
                "Ungrouped. Parts remain selected."
            )
            .into()
        };
    }
    pub(super) fn toggle_lock(&mut self, a: &mut Assembly) {
        let lock = !self.locked(a);
        for p in &mut a.parts {
            if self.pick.contains(&p.id) {
                p.locked = lock;
            }
        }
        self.tip = if lock {
            tr!("已锁定", "Locked")
        } else {
            tr!("已解锁", "Unlocked")
        }
        .into();
    }
    pub(super) fn hide(&mut self, a: &mut Assembly, all: bool) {
        self.display.revealing = None;
        let hide = !all
            && self
                .pick
                .iter()
                .any(|id| a.get(*id).is_some_and(|p| !p.hidden));
        for p in &mut a.parts {
            if all || self.pick.contains(&p.id) {
                p.hidden = hide;
            }
        }
        self.edit.isolate.clear();
        self.tip = if hide {
            tr!("已隐藏，⇧H 显示全部", "Hidden. ⇧H shows all")
        } else {
            tr!("已显示", "Visible")
        }
        .into();
        if hide {
            self.pick.clear();
        }
    }
    fn isolate(&mut self, a: &Assembly) {
        if self.edit.isolate.is_empty() {
            self.edit.isolate = self
                .pick
                .iter()
                .copied()
                .filter(|id| a.get(*id).is_some_and(|p| !p.hidden))
                .collect();
            self.tip = tr!("只看所选  ·  Esc 退出", "Isolated  ·  Esc to exit").into();
        } else {
            self.edit.isolate.clear();
            self.tip.clear();
        }
    }
    pub(super) fn copy_parts(&mut self, a: &Assembly, ctx: &Context) {
        if self.pick.is_empty() {
            return;
        }
        self.edit.clipboard = a.subset(&self.pick);
        self.edit.paste_count = 0;
        if let Ok(json) = serde_json::to_string(&self.edit.clipboard) {
            ctx.copy_text(format!("AxisFrame/parts/1\n{json}"));
        }
        self.tip = tr_format!("已复制 {} 个零件", "Copied {} parts", self.pick.len());
    }
    pub(super) fn paste_parts(&mut self, a: &mut Assembly, clip: bool, mirror: Option<usize>) {
        let source = if clip {
            self.edit.clipboard.clone()
        } else {
            a.subset(&self.pick)
        };
        let offset = 50.
            * if clip {
                (self.edit.paste_count + 1) as f32
            } else {
                1.
            };
        let shift = if source.parts.iter().any(|p| p.pos.x + offset > 20000.) {
            -offset
        } else {
            offset
        };
        match a.paste(&source, V::X * shift, mirror) {
            Ok(ids) => {
                if clip {
                    self.edit.paste_count += 1;
                }
                self.edit.isolate.clear();
                self.pick = ids;
                self.tip = tr_format!("已创建 {} 个副本", "Created {} copies", self.pick.len());
            }
            Err(e) => self.tip = e.into(),
        }
    }
    pub(super) fn duplicate(&mut self, a: &mut Assembly) {
        self.paste_parts(a, false, None)
    }
    pub(super) fn request_delete(&mut self, a: &Assembly) {
        if self.locked(a) {
            self.tip = tr!("选区包含锁定零件，请先解锁", "Unlock selected parts first").into();
        } else {
            self.edit.confirm_delete = !self.pick.is_empty();
        }
    }
    pub(super) fn shortcuts(&mut self, ctx: &Context, a: &mut Assembly, cam: &mut Camera) {
        if self.edit.picker.is_some()
            || self.shelf.draft.is_some()
            || self.edit.resize.is_some()
            || self.edit.rack.is_some()
            || self.edit.rename.is_some()
            || self.edit.drill.is_some()
            || self.edit.confirm_delete
            || self.edit.help
            || self.edit.advanced
            || self.display.check_open
            || self.moving.is_some()
            || ctx.text_edit_focused()
            || Popup::is_any_open(ctx)
        {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        let mut copied = false;
        let mut pasted = false;
        for e in events {
            match e {
                Event::Copy if !copied => {
                    self.copy_parts(a, ctx);
                    copied = true;
                }
                Event::Paste(text) if !pasted => {
                    if text.len() <= 2_000_000
                        && let Some(json) = text.strip_prefix("AxisFrame/parts/1\n")
                        && let Ok(clip) = serde_json::from_str::<Assembly>(json)
                        && clip.valid()
                    {
                        if clip != self.edit.clipboard {
                            self.edit.clipboard = clip;
                            self.edit.paste_count = 0;
                        }
                        self.paste_parts(a, true, None);
                    }
                    pasted = true;
                }
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers: m,
                    ..
                } => {
                    if m.command || m.ctrl {
                        match key {
                            Key::A => {
                                self.select_visible(a);
                            }
                            Key::C if !copied => {
                                self.copy_parts(a, ctx);
                                copied = true;
                            }
                            Key::V if !pasted => {
                                self.paste_parts(a, true, None);
                                pasted = true;
                            }
                            Key::D => self.duplicate(a),
                            Key::G => self.group(a, !m.shift),
                            _ => {}
                        }
                        continue;
                    }
                    if m.alt {
                        continue;
                    }
                    match key {
                        Key::Delete | Key::Backspace => self.request_delete(a),
                        Key::D => self.duplicate(a),
                        Key::H => self.hide(a, m.shift),
                        Key::L => self.toggle_lock(a),
                        Key::I => self.isolate(a),
                        Key::B => {
                            self.tip.clear();
                            self.edit.box_mode = true
                        }
                        Key::V => self.edit.box_mode = false,
                        Key::G => {
                            self.edit.tool = Tool::Move;
                            self.mode = 0;
                        }
                        Key::R => {
                            self.tip.clear();
                            self.edit.tool = Tool::Rotate
                        }
                        Key::S => {
                            self.tip.clear();
                            self.edit.tool = Tool::Scale
                        }
                        Key::X | Key::Y | Key::Z if self.edit.tool == Tool::Rotate => {
                            self.edit.rotation_axis = match key {
                                Key::X => 0,
                                Key::Y => 1,
                                _ => 2,
                            }
                        }
                        Key::F1 => self.edit.help = true,
                        Key::F2 => self.rename_group(a),
                        Key::Num0 | Key::Num1 | Key::Num2 | Key::Num3 => {
                            let (yaw, tilt) = VIEWS[match key {
                                Key::Num1 => 1,
                                Key::Num2 => 2,
                                Key::Num3 => 3,
                                _ => 0,
                            }];
                            *cam = Camera {
                                perspective: key == Key::Num0,
                                yaw,
                                tilt,
                                ..Default::default()
                            };
                            self.fit(a);
                        }
                        Key::Enter => self.connect(a),
                        Key::Escape => {
                            self.clear();
                            self.solo = false;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn editable_group(&self, a: &Assembly) -> Option<u32> {
        let group = a.get(self.active()?)?.group?;
        (!a.parts.iter().any(|p| p.group == Some(group) && p.locked)
            && self
                .pick
                .iter()
                .all(|&id| a.get(id).and_then(|p| p.group) == Some(group)))
        .then_some(group)
    }
    pub(super) fn rename_group(&mut self, a: &Assembly) {
        if let Some(group) = self.editable_group(a) {
            let name = &a.get(self.active().unwrap()).unwrap().group_name;
            self.edit.rename = Some((
                group,
                if name.is_empty() {
                    tr_format!("编组 {group}", "Group {group}")
                } else {
                    name.clone()
                },
                true,
            ));
        }
    }
    pub(super) fn shaft_selection(&self, a: &Assembly) -> bool {
        self.pick.len() >= 2
            && self
                .pick
                .iter()
                .all(|&id| a.get(id).is_some_and(|p| p.def().rod() && self.shown(p)))
    }
    pub(super) fn match_shafts(&mut self, a: &mut Assembly) {
        self.tip = match a.align_shafts(&self.pick) {
            Ok(mm) => tr_format!(
                "{} 根光轴已对齐 · {mm:.1} mm",
                "{} shafts aligned · {mm:.1} mm",
                self.pick.len()
            ),
            Err(e) => e.into(),
        };
    }
    pub(super) fn flip_or_reset(&self, a: &mut Assembly, axis: usize) {
        for id in &self.pick {
            let p = a.get_mut(*id).unwrap();
            match axis {
                0 => p.mirror = !p.mirror,
                1 => p.flip_y = !p.flip_y,
                2 => p.flip_z = !p.flip_z,
                _ => {
                    if axis == 4 {
                        p.pos = p.home.unwrap_or(V::ZERO);
                    }
                    p.rot = V::ZERO;
                    p.scale = 1.;
                    p.basis = glam::Mat3::IDENTITY;
                    p.mirror = false;
                    p.flip_y = false;
                    p.flip_z = false;
                }
            }
        }
        a.prune();
    }
    pub(super) fn actions(&mut self, ui: &mut Ui, a: &mut Assembly, cam: &Camera) {
        crate::ui::menu_panel(ui, 208.);
        let active = !self.pick.is_empty();
        let locked = self.locked(a);
        let can_edit = active && !locked;
        let named = |ui: &mut Ui, t: &str, on: bool| {
            if !on {
                return false;
            }
            let button = if let Some((name, key)) = t.split_once("  ") {
                Button::new(name).shortcut_text(key.trim())
            } else {
                Button::new(t)
            };
            let hit = ui
                .add(button)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked();
            if hit {
                ui.close();
            }
            hit
        };
        if self.shaft_selection(a) && named(ui, tr!("对齐并等长", "Match shaft ends"), true) {
            self.match_shafts(a);
        }
        if named(ui, tr!("在清单中查看", "Show in parts list"), active) {
            self.edit.locate = true;
            self.activate = Some(Pane::List);
        }
        if let Some(p) = self.active().and_then(|id| a.get(id))
            && named(ui, tr!("打孔", "Drill"), !p.locked)
        {
            self.drill(p);
        }
        if active {
            ui.separator();
        }
        if named(
            ui,
            tr!("全选可见零件    ⌘A", "Select all visible    ⌘A"),
            true,
        ) {
            self.select_visible(a);
        }
        if named(ui, tr!("复制    ⌘C", "Copy    ⌘C"), active) {
            self.copy_parts(a, ui.ctx());
        }
        if named(
            ui,
            tr!("粘贴    ⌘V", "Paste    ⌘V"),
            !self.edit.clipboard.parts.is_empty(),
        ) {
            self.paste_parts(a, true, None);
        }
        if named(ui, tr!("创建副本    ⌘D", "Duplicate    ⌘D"), active) {
            self.duplicate(a);
        }
        if named(ui, tr!("矩形排列", "Array"), active) {
            self.open_array(a);
        }
        let horizontal = if cam.yaw.cos().abs() >= cam.yaw.sin().abs() {
            0
        } else {
            2
        };
        ui.separator();
        ui.menu_button(tr!("指定方向", "Axis controls"), |ui| {
            crate::ui::menu_panel(ui, 196.);
            for (i, name) in [
                tr!("自由移动", "Move freely"),
                tr!("沿 X 轴", "Move X"),
                tr!("沿 Y 轴", "Move Y"),
                tr!("沿 Z 轴", "Move Z"),
            ]
            .into_iter()
            .enumerate()
            {
                if ui
                    .selectable_label(self.edit.tool == Tool::Move && self.mode == i, name)
                    .clicked()
                {
                    self.edit.tool = Tool::Move;
                    self.mode = i;
                    ui.close();
                }
            }
            ui.separator();
            for (i, name) in [
                tr!("绕 X 旋转", "Rotate X"),
                tr!("绕 Y 旋转", "Rotate Y"),
                tr!("绕 Z 旋转", "Rotate Z"),
            ]
            .into_iter()
            .enumerate()
            {
                if ui
                    .selectable_label(
                        self.edit.tool == Tool::Rotate && self.edit.rotation_axis == i,
                        name,
                    )
                    .clicked()
                {
                    self.edit.tool = Tool::Rotate;
                    self.edit.rotation_axis = i;
                    ui.close();
                }
            }
        });
        if active {
            ui.menu_button(tr!("翻转与旋转", "Flip and rotate"), |ui| {
                crate::ui::menu_panel(ui, 196.);
                if named(
                    ui,
                    if horizontal == 0 {
                        tr!("镜像复制  X", "Mirror copy  X")
                    } else {
                        tr!("镜像复制  Z", "Mirror copy  Z")
                    },
                    active,
                ) {
                    self.paste_parts(a, false, Some(horizontal));
                }
                if can_edit {
                    ui.separator();
                    for (i, axis) in AXES.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(["X", "Y", "Z"][i]);
                            for deg in [-90_f32, 90.] {
                                if ui.button(format!("{deg:+}°")).clicked() {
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
                    }
                    ui.separator();
                    for (title, axis) in [
                        (tr!("水平翻转", "Flip horizontally"), horizontal),
                        (tr!("垂直翻转", "Flip vertically"), 1),
                        (tr!("重置旋转与缩放", "Reset rotation and scale"), 3),
                        (tr!("还原位置、方向和大小", "Reset transform"), 4),
                    ] {
                        if ui.button(title).clicked() {
                            self.flip_or_reset(a, axis);
                            ui.close();
                        }
                    }
                }
            });
        }

        let (join, split, locked) = self.group_options(a);
        if join || split {
            ui.menu_button(tr!("分组管理", "Groups"), |ui| {
                crate::ui::menu_panel(ui, 196.);
                if named(
                    ui,
                    tr!("编组    ⌘G", "Group    ⌘G"),
                    can_edit && join && !locked,
                ) {
                    self.group(a, true);
                }
                if named(
                    ui,
                    tr!("解除编组    ⇧⌘G", "Ungroup    ⇧⌘G"),
                    split && !locked,
                ) {
                    self.group(a, false);
                }
                if named(
                    ui,
                    tr!("重命名编组  F2", "Rename group  F2"),
                    self.editable_group(a).is_some(),
                ) {
                    self.rename_group(a);
                }
            });
        }
        if active || !self.edit.isolate.is_empty() {
            ui.menu_button(tr!("显示与锁定", "Visibility and locking"), |ui| {
                crate::ui::menu_panel(ui, 196.);
                if named(
                    ui,
                    if locked {
                        tr!("解锁    L", "Unlock    L")
                    } else {
                        tr!("锁定    L", "Lock    L")
                    },
                    active,
                ) {
                    self.toggle_lock(a);
                }
                if named(
                    ui,
                    if self
                        .pick
                        .iter()
                        .any(|id| a.get(*id).is_some_and(|p| p.hidden))
                    {
                        tr!("显示所选    H", "Show selected    H")
                    } else {
                        tr!("隐藏所选    H", "Hide selected    H")
                    },
                    active,
                ) {
                    self.hide(a, false);
                }
                if named(
                    ui,
                    if self.edit.isolate.is_empty() {
                        tr!("只看所选    I", "Isolate    I")
                    } else {
                        tr!("退出单独查看    I", "Exit isolation    I")
                    },
                    active || !self.edit.isolate.is_empty(),
                ) {
                    self.isolate(a);
                }
            });
        }
        if named(
            ui,
            tr!("显示全部    ⇧H", "Show all    ⇧H"),
            a.parts.iter().any(|p| p.hidden) || !self.edit.isolate.is_empty(),
        ) {
            self.hide(a, true);
        }
        if named(
            ui,
            tr!("换一个零件移动", "Swap fixed part"),
            self.pick.len() == 2,
        ) {
            self.pick.reverse();
            self.tip = tr!("已切换要移动的零件", "Fixed part swapped").into();
        }
        if named(ui, tr!("删除所选", "Delete selected"), can_edit) {
            self.request_delete(a);
        }
        ui.separator();
        if active && named(ui, tr!("高级编辑…", "Advanced editing…"), true) {
            self.edit.advanced = true;
        }
        if named(
            ui,
            tr!("整架智能对齐…", "Align rack…"),
            a.parts.iter().any(|p| self.shown(p)),
        ) {
            self.open_alignment(a);
        }
        if named(ui, tr!("操作说明    F1", "Shortcuts    F1"), true) {
            self.edit.help = true;
        }
    }
    pub(super) fn open_alignment(&mut self, a: &Assembly) {
        let (lo, hi) = self.visible(a).extents(false);
        self.edit.rack = Some(
            ((hi - lo) / 10.)
                .round()
                .clamp(V::splat(10.), V::splat(1200.))
                * 10.,
        );
    }
    pub(super) fn dialogs(&mut self, ctx: &Context, a: &mut Assembly) {
        self.shelf_dialog(ctx, a);
        if let Some(size) = &mut self.edit.resize {
            let n = self.pick.len();
            let response = Dialog::Size.show(
                ctx,
                tr_format!("整体尺寸 · 已选 {n} 件", "Overall size · {n} parts"),
                Footer::Apply(tr!("应用尺寸", "Apply size")),
                |ui| {
                    dialog::hint(
                        ui,
                        tr!(
                            "只调整所选零件，底面中心保持不动。",
                            "Only the selection changes. Base center stays fixed."
                        ),
                    );
                    if ui
                        .checkbox(&mut size.uniform, tr!("等比缩放", "Keep proportions"))
                        .changed()
                        && size.uniform
                    {
                        size.target = size.original * (size.target.x / size.original.x);
                    }
                    for (i, label) in [
                        tr!("宽度", "Width"),
                        tr!("高度", "Height"),
                        tr!("深度", "Depth"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let field = dialog::number(
                            ui,
                            label,
                            DragValue::new(&mut size.target[i])
                                .range(0.01..=60000.)
                                .max_decimals(2),
                        );
                        #[cfg(test)]
                        ctx.data_mut(|d| {
                            d.insert_temp(Id::new(("overall", i)), field.rect.center())
                        });
                        if field.changed() {
                            size.error = None;
                            if size.uniform {
                                size.target = size.original * (size.target[i] / size.original[i]);
                            }
                        }
                    }
                    if !size.uniform {
                        dialog::warning(
                            ui,
                            tr!(
                                "分别调整可能使圆孔变成椭圆。",
                                "Nonuniform scaling may make holes oval."
                            ),
                        );
                    }
                    if let Some(error) = size.error {
                        dialog::warning(ui, error);
                    }
                },
            );
            match response {
                Answer::Apply => match a.resize_selection(&self.pick, size.target) {
                    Ok(()) => {
                        self.tip = tr_format!("已调整 {n} 件零件", "Resized {n} parts");
                        self.edit.resize = None;
                    }
                    Err(e) => size.error = Some(e),
                },
                Answer::Cancel => self.edit.resize = None,
                Answer::Open => {}
            }
            return;
        }
        if self.edit.advanced {
            if let Some(id) = self.active().filter(|&id| a.get(id).is_some()) {
                let p = a.get(id).unwrap();
                let heading = tr_format!(
                    "高级编辑 · {}  {}",
                    "Advanced editing · {}  {}",
                    p.label(),
                    p.title()
                );
                self.edit.advanced = Dialog::Edit.show(ctx, heading, Footer::Done, |ui| {
                    dialog::hint(
                        ui,
                        tr!(
                            "修改即时生效，可用 ⌘Z 撤销。",
                            "Changes apply immediately. Use ⌘Z to undo."
                        ),
                    );
                    self.advanced_controls(ui, a, id);
                }) == Answer::Open
                    && self.edit.drill.is_none();
            } else {
                self.edit.advanced = false;
            }
            return;
        }
        if let Some(mut frame) = self.edit.rack {
            let response=Dialog::Align.show(ctx,tr!("整架智能对齐","Align rack"),Footer::Apply(tr!("对齐并连接","Align and connect")),|ui|{
                dialog::hint(ui,tr!("按 10 mm 网格整理可见散件。已编组、锁定或连接的零件保持原位，光轴长度不变。","Align loose parts to a 10 mm grid. Keep groups, locks, connections and shaft lengths."));
                for (i,label) in [tr!("宽度 X","Width X"),tr!("高度 Y","Height Y"),tr!("深度 Z","Depth Z")].into_iter().enumerate(){
                    dialog::number(ui,label,DragValue::new(&mut frame[i]).range(100.0..=12000.).speed(10.));
                }
            });
            self.edit.rack = (response == Answer::Open).then_some(frame);
            let apply = response == Answer::Apply;
            if apply {
                let visible = self.visible(a);
                self.tip = match a.align_rack(frame, &visible) {
                    Ok((moved, links, kept)) => {
                        self.fit(a);
                        tr_format!(
                            "已移动 {moved} 件 · 新增 {links} 个连接 · 保留 {kept} 件",
                            "Moved {moved} · New links {links} · Preserved {kept}"
                        )
                    }
                    Err(msg) => msg.into(),
                };
            }
            return;
        }
        if let Some((group, name, focus)) = &mut self.edit.rename {
            let mut enter = false;
            let response = Dialog::Group.show(
                ctx,
                tr!("重命名编组", "Rename group"),
                Footer::Rename(!name.trim().is_empty()),
                |ui| {
                    ui.label(tr!("编组名称", "Group name"));
                    let mut field = TextEdit::singleline(name)
                        .char_limit(64)
                        .hint_text(tr!("请输入编组名称", "Enter a group name"))
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 8))
                        .show(ui);
                    if std::mem::take(focus) {
                        field.response.request_focus();
                        field
                            .state
                            .cursor
                            .set_char_range(Some(text::CCursorRange::two(
                                text::CCursor::default(),
                                text::CCursor::new(name.chars().count()),
                            )));
                        field.state.store(ctx, field.response.id);
                    }
                    enter = field.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                },
            );
            if response == Answer::Cancel {
                self.edit.rename = None;
            } else if (response == Answer::Apply || enter) && !name.trim().is_empty() {
                if !a.parts.iter().any(|p| p.group == Some(*group) && p.locked) {
                    for p in a.parts.iter_mut().filter(|p| p.group == Some(*group)) {
                        p.group_name = name.trim().into();
                    }
                }
                self.edit.rename = None;
            }
            return;
        }
        if let Some(editor) = &mut self.edit.drill {
            if editor.show(ctx, a, &mut self.tip, &self.edit.isolate) {
                self.edit.drill = None;
            }
            return;
        }
        if self.edit.confirm_delete {
            let response = Dialog::Delete.show(
                ctx,
                tr_format!(
                    "删除选中的 {} 个零件？",
                    "Delete {} selected parts?",
                    self.pick.len()
                ),
                Footer::Delete,
                |ui| {
                    dialog::hint(
                        ui,
                        tr!(
                            "与这些零件相关的连接也会解除。删除后可按 ⌘Z 撤销。",
                            "Their connections will also be removed. Use ⌘Z to undo."
                        ),
                    );
                },
            );
            if response == Answer::Apply && !self.locked(a) {
                self.delete(a);
                self.edit.isolate.clear();
            }
            self.edit.confirm_delete = response == Answer::Open;
            return;
        }
        if self.edit.help {
            let response = Dialog::Help.show(
                ctx,
                tr!("操作说明", "Assembly shortcuts"),
                Footer::Close,
                |ui| {
                    let c = crate::ui::Palette::of(ui);
                    ui.spacing_mut().item_spacing.y = 6.;
                    for (keys, action) in [
                        ("F2", tr!("重命名编组", "Rename group")),
                        (
                            "V / B / ⌘A",
                            tr!(
                                "点选 / 框选 / 全选可见零件",
                                "Select / Box select / Select visible"
                            ),
                        ),
                        (
                            tr!("Shift + 点击", "Shift + click"),
                            tr!(
                                "选中或取消选择，最后选中的零件会移动",
                                "Toggle selection. Last selected part moves."
                            ),
                        ),
                        (
                            tr!("Option + 拖动", "Option + drag"),
                            tr!(
                                "先按住再拖可复制，拖动中按住可暂停吸附",
                                "Before drag to copy, during drag to suspend snap"
                            ),
                        ),
                        (
                            "G / R / S",
                            tr!("移动 / 旋转 / 等比缩放", "Move / Rotate / Scale"),
                        ),
                        (
                            tr!("R 后选择 X、Y、Z", "R then X, Y or Z"),
                            tr!(
                                "拖动轴箭头或圆环，靠近 45° 吸附",
                                "Drag an axis arrow or ring. Snaps every 45°."
                            ),
                        ),
                        (
                            tr!("光轴端点", "Shaft ends"),
                            tr!(
                                "拖橙点调长，点按或拖动青色箭头沿轴移动",
                                "Drag orange points to resize, cyan arrows to slide"
                            ),
                        ),
                        (
                            tr!("层板边缘", "Panel edges"),
                            tr!(
                                "拖橙色方块调整长宽，另一边固定",
                                "Drag orange squares to resize from the opposite edge"
                            ),
                        ),
                        (
                            "⌘C / ⌘V / D",
                            tr!("复制 / 粘贴 / 创建副本", "Copy / Paste / Duplicate"),
                        ),
                        ("⌘G / ⇧⌘G", tr!("编组 / 解除编组", "Group / Ungroup")),
                        (
                            "H / ⇧H / L",
                            tr!(
                                "隐藏所选 / 显示全部 / 锁定或解锁",
                                "Hide / Show all / Lock or unlock"
                            ),
                        ),
                        (
                            "I / Esc",
                            tr!(
                                "只看所选 / 退出单独查看或取消操作",
                                "Isolate / Exit or cancel"
                            ),
                        ),
                        (
                            "0 / 1 / 2 / 3",
                            tr!(
                                "透视 / 正面 / 侧面 / 俯视",
                                "Perspective / Front / Side / Top"
                            ),
                        ),
                        (
                            tr!("右键 / 右键拖动", "Right-click / drag"),
                            tr!(
                                "操作菜单 / 平移视图（也可 Shift + 左拖）",
                                "Actions / Pan (also Shift + left drag)"
                            ),
                        ),
                        (
                            tr!("F / 回车", "F / Enter"),
                            tr!(
                                "聚焦所选或全图 / 智能连接",
                                "Focus selection or fit all / Connect"
                            ),
                        ),
                        ("⌘Z / ⇧⌘Z", tr!("撤销 / 重做", "Undo / Redo")),
                    ] {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                vec2(152., 26.),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_min_width(152.);
                                    Frame::new()
                                        .fill(c.soft)
                                        .corner_radius(6)
                                        .inner_margin(Margin::symmetric(8, 4))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(keys).size(12.).strong());
                                        });
                                },
                            );
                            ui.add(Label::new(action).wrap());
                        });
                    }
                },
            );
            if response == Answer::Cancel {
                self.edit.help = false;
            }
        }
    }
}
#[cfg(test)]
#[test]
fn nested_groups_keep_names_and_remap() {
    let mut b = Bench::new(&Context::default());
    let mut a = Assembly::default();
    for n in 0..3 {
        a.add("PANEL-001", V::Y * (n as f32 * 30.));
    }
    b.pick = vec![1, 2];
    b.group(&mut a, true);
    for p in &mut a.parts[..2] {
        p.group_name = "内层".into();
    }
    b.select(&a, 3, true);
    b.group(&mut a, true);
    for p in &mut a.parts {
        p.group_name = "外层".into();
    }
    let p = Project::free(a);
    let mut a = decode(&encode(&p)).unwrap().assembly.unwrap();
    b.pick = a.paste(&a.clone(), V::X * 1000., None).unwrap();
    b.group(&mut a, false);
    assert_ne!(a.parts[3].group, a.parts[0].group);
    assert_eq!(a.parts[3].group_name, "内层");
    assert_eq!(a.parts[3].group, a.parts[4].group);
    assert!(a.parts[5].group.is_none());
    assert_eq!(a.parts[0].group_name, "外层");
    assert!(a.valid());
}

#[test]
fn group_edits_respect_locked_members_and_preserve_connections() {
    let mut b = Bench::new(&Context::default());
    let mut a = Assembly::demo();
    let initial = a.clone();
    b.pick = vec![1, 2];
    b.group(&mut a, true);
    a.get_mut(2).unwrap().locked = true;
    b.pick = vec![1];
    let locked = a.clone();
    b.group(&mut a, false);
    assert_eq!(a, locked);
    b.pick = vec![1, 3];
    b.group(&mut a, true);
    assert_eq!(a, locked);
    a.get_mut(2).unwrap().locked = false;
    b.group(&mut a, false);
    assert_eq!(a, initial);
}
