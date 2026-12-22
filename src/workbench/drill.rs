use super::*;
use crate::assembly::Link;

pub(super) struct Drill {
    solid: bool,
    angles: Vec2,
    cache: Option<(Part, Vec<Vertex>, Vec2, TextureHandle)>,
    part: Part,
    projected: Vec<Link>,
    axis: usize,
    selected: Option<usize>,
    reference: usize,
    zoom: f32,
    pan: Vec2,
    dragging: Option<(usize, Vec2)>,
    error: String,
}
fn names() -> [&'static str; 3] {
    [
        tr!("侧视", "Side"),
        tr!("俯视", "Top"),
        tr!("正视", "Front"),
    ]
}
const AX: [&str; 3] = ["X", "Y", "Z"];
fn references() -> [&'static str; 5] {
    [
        tr!("左上角", "Top left"),
        tr!("右上角", "Top right"),
        tr!("左下角", "Bottom left"),
        tr!("右下角", "Bottom right"),
        tr!("中心", "Center"),
    ]
}
fn rounded(n: f32) -> f32 {
    (n * 10.).round() / 10.
}
impl Drill {
    pub(super) fn new(p: &Part) -> Self {
        let first = p.bores.first();
        Self {
            solid: false,
            angles: vec2(-0.57, 0.39),
            cache: None,
            part: {
                let mut copy = p.clone();
                if !p.def().panel() {
                    copy.size = p.raw_bounds().1 * 2.;
                }
                copy
            },
            projected: vec![],
            axis: first.map_or(1, |h| h.axis),
            selected: first.map(|h| h.id),
            reference: 0,
            zoom: 1.,
            pan: Vec2::ZERO,
            dragging: None,
            error: String::new(),
        }
    }
    fn index(&self) -> Option<usize> {
        self.part
            .bores
            .iter()
            .position(|h| Some(h.id) == self.selected)
    }
    fn switch(&mut self, k: usize) {
        self.solid = false;
        self.axis = k;
        self.selected = self.part.bores.iter().find(|h| h.axis == k).map(|h| h.id);
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.error.clear();
    }
    fn edit(&mut self, mut h: Bore) {
        let [u, v] = plane_axes(self.axis);
        let max = (self.part.size[u].min(self.part.size[v]) - 4.).max(0.);
        if max < 2. {
            self.error = tr!(
                "此面过窄，孔两侧各需留 2 mm",
                "Face too narrow for 2 mm margins"
            )
            .into();
            return;
        }
        h.diameter = rounded(h.diameter).clamp(2., max);
        for k in [u, v] {
            let lim = ((self.part.size[k] - h.diameter) * 0.5 - 2.).max(0.);
            h.at[k] = rounded(h.at[k]).clamp(-lim, lim);
        }
        let mut next = self.part.clone();
        let id = h.id;
        if let Some(old) = next.bores.iter_mut().find(|b| b.id == id) {
            *old = h;
        } else {
            next.bores.push(h);
        }
        if !next.bores_valid() {
            self.error = tr!(
                "孔位相交，请换位置或减小孔径",
                "Overlapping holes. Move or shrink the hole."
            )
            .into();
            return;
        }
        self.part = next;
        self.selected = Some(id);
        self.error.clear();
    }
    fn add(&mut self, xy: Vec2) {
        let [u, v] = plane_axes(self.axis);
        let Some(id) = (self.part.first_hole()..self.part.first_hole() + MAX_BORES)
            .find(|i| !self.part.bores.iter().any(|b| b.id == *i))
        else {
            self.error = tr!("单件最多 256 个孔", "Limit of 256 holes per part").into();
            return;
        };
        let mut at = V::ZERO;
        at[u] = xy.x;
        at[v] = xy.y;
        let diameter = self.index().map_or(10., |i| self.part.bores[i].diameter);
        self.edit(Bore {
            depth: 0.,
            id,
            axis: self.axis,
            at,
            diameter,
        });
    }
    fn add_shaft(&mut self, s: &Part) -> bool {
        let Some(hole) = self.part.projected_bore(s, self.axis) else {
            return false;
        };
        self.selected = Some(hole.id);
        self.projected.push(Link {
            joint: self.part.id,
            port: hole.id,
            shaft: s.id,
        });
        self.part.bores.push(hole);
        true
    }
    pub(super) fn from_report(board: &Part, shafts: &[u32], a: &Assembly) -> Self {
        let mut drill = Self::new(board);
        drill.switch(1);
        for s in shafts.iter().filter_map(|&id| a.get(id)) {
            drill.add_shaft(s);
        }
        if drill.projected.len() != shafts.len() {
            drill.error = tr!(
                "部分孔位太近，请先调整光轴位置。",
                "Some holes are too close. Adjust the shafts first."
            )
            .into();
        }
        drill
    }
    fn project_shafts(&mut self, a: &Assembly, isolate: &[u32]) {
        let start = self.projected.len();
        for s in a.parts.iter().filter(|s| {
            !s.hidden && (isolate.is_empty() || isolate.contains(&s.id)) && s.def().rod()
        }) {
            self.add_shaft(s);
        }
        self.error = if self.projected.len() == start {
            tr!(
                "没有垂直穿过当前面且能新增通孔的可见光轴",
                "No visible perpendicular shaft can add a new hole here"
            )
            .into()
        } else {
            String::new()
        };
    }
    #[cfg(test)]
    pub(super) fn has_solid(&self) -> bool {
        self.solid
            && self
                .cache
                .as_ref()
                .is_some_and(|(_, v, _, _)| !v.is_empty())
    }
    fn preview(&mut self, ui: &mut Ui) {
        let (r, res) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.ctx().content_rect().height() - 410.).clamp(274., 370.),
            ),
            Sense::drag(),
        );
        if res.dragged_by(PointerButton::Primary) {
            self.angles += res.drag_delta() * vec2(-0.012, 0.012);
            self.angles.y = self.angles.y.clamp(-1.565, 1.565);
        }
        if res.hovered() {
            self.zoom = (self.zoom
                * ui.input(|i| (i.smooth_scroll_delta.y * 0.005).exp() * i.zoom_delta()))
            .clamp(0.5, 8.);
        }
        if res.dragged_by(PointerButton::Secondary) {
            self.pan += res.drag_delta();
        }
        if self.cache.as_ref().is_none_or(|c| c.0 != self.part) {
            let mut local = self.part.clone();
            local.pos = V::ZERO;
            local.rot = V::ZERO;
            let vertices = part_vertices(local);
            let tex = ui.ctx().load_texture(
                "drill-3d",
                ColorImage::filled([1, 1], Color32::TRANSPARENT),
                TextureOptions::LINEAR,
            );
            self.cache = Some((self.part.clone(), vertices, Vec2::INFINITY, tex));
        }
        let (_, verts, last, tex) = self.cache.as_mut().unwrap();
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 6, crate::ui::Palette::of(ui).soft);
        if verts.is_empty() {
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                tr!(
                    "无法生成实体，请检查孔位",
                    "Cannot build solid. Check holes."
                ),
                FontId::proportional(14.),
                ui.visuals().text_color(),
            );
            return;
        }
        if *last != self.angles {
            let (s, c) = self.angles.x.sin_cos();
            let (v, t) = self.angles.y.sin_cos();
            tex.set(
                preview::render(verts.clone(), 831, 498, V::new(s * t, v, c * t)),
                TextureOptions::LINEAR,
            );
            *last = self.angles;
        }
        painter.image(
            tex.id(),
            Rect::from_center_size(r.center() + self.pan, r.size() * self.zoom),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
    }
    fn drawing(&mut self, ui: &mut Ui) {
        if self.solid {
            return self.preview(ui);
        }
        let (r, res) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.ctx().content_rect().height() - 410.).clamp(274., 370.),
            ),
            Sense::click_and_drag(),
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("drill-plane"), r));
        let [u, v] = plane_axes(self.axis);
        let size = vec2(self.part.size[u], self.part.size[v]);
        if res.hovered() {
            let factor = ui.input(|i| (i.smooth_scroll_delta.y * 0.005).exp() * i.zoom_delta());
            let z = (self.zoom * factor).clamp(1., 100.);
            if let Some(pt) = res.hover_pos() {
                self.pan += (self.pan - (pt - r.center())) * (z / self.zoom - 1.);
            }
            self.zoom = z;
        }
        if res.dragged_by(PointerButton::Secondary) {
            self.pan += res.drag_delta();
        }
        let scale = ((r.width() - 74.) / size.x).min((r.height() - 76.) / size.y) * self.zoom;
        let center = r.center() + self.pan;
        let sign = if self.axis == 1 { 1. } else { -1. };
        let screen = |at: V| center + vec2(at[u], at[v] * sign) * scale;
        let local = |at: Pos2| (at - center) / scale * vec2(1., sign);
        let face = Rect::from_center_size(center, size * scale);
        let find = |at: Pos2| {
            self.part
                .bores
                .iter()
                .filter(|h| {
                    h.axis == self.axis
                        && screen(h.at).distance(at) < (h.diameter * scale * 0.5 + 4.).max(9.)
                })
                .min_by(|a, b| {
                    screen(a.at)
                        .distance(at)
                        .total_cmp(&screen(b.at).distance(at))
                })
        };
        if res.drag_started_by(PointerButton::Primary)
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
            && let Some(h) = find(at)
        {
            self.selected = Some(h.id);
            self.dragging = Some((h.id, screen(h.at) - at));
        }
        if res.clicked()
            && let Some(at) = res.interact_pointer_pos()
        {
            if let Some(h) = find(at) {
                self.selected = Some(h.id);
            } else if face.expand(3.).contains(at) {
                self.add(local(at));
            }
        }
        if let Some((id, off)) = self.dragging
            && let Some(at) = res.interact_pointer_pos()
            && let Some(mut h) = self.part.bores.iter().find(|b| b.id == id).cloned()
        {
            let xy = local(at + off);
            h.at[u] = xy.x;
            h.at[v] = xy.y;
            self.edit(h);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.dragging = None;
        }
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 8, LIGHT);
        pen.rect(
            face,
            1,
            Color32::from_rgb(248, 244, 235),
            Stroke::new(1.3, INK),
            StrokeKind::Inside,
        );
        if self.part.def().family != "panel" {
            let mut raw = self.part.clone();
            raw.bores.clear();
            raw.pos = V::ZERO;
            raw.rot = V::ZERO;
            raw.scale = 1.;
            raw.basis = glam::Mat3::IDENTITY;
            raw.mirror = false;
            raw.flip_y = false;
            raw.flip_z = false;
            let mid = raw.raw_bounds().0;
            let verts = crate::scene::part_vertices(raw);
            for tri in verts.chunks_exact(3).step_by((verts.len() / 45000).max(1)) {
                let points = [0, 1, 2].map(|i| screen(V::from(tri[i].pos) - mid));
                pen.add(Shape::convex_polygon(
                    points.to_vec(),
                    Color32::from_gray(203),
                    Stroke::NONE,
                ));
            }
            for (i, port) in self.part.ports().iter().enumerate() {
                let rot = self.part.joint_q(i);
                if (rot * port.axis)[self.axis].abs() > 0.99 {
                    pen.circle_stroke(
                        screen(rot * port.at - mid),
                        port.dia * 0.5 * scale,
                        Stroke::new(1.5, Color32::from_rgb(45, 102, 165)),
                    );
                }
            }
        }
        let cross = Stroke::new(1., Color32::from_rgb(187, 184, 170));
        pen.line_segment([face.center_top(), face.center_bottom()], cross);
        pen.line_segment([face.left_center(), face.right_center()], cross);
        pen.text(
            face.center_top() - vec2(0., 7.),
            Align2::CENTER_BOTTOM,
            format!("{}   {:.1} mm", AX[u], size.x),
            FontId::proportional(12.),
            INK,
        );
        pen.text(
            r.left_top() + vec2(12., 10.),
            Align2::LEFT_TOP,
            tr_format!(
                "{}  ·  沿 {} 加工",
                "{}  ·  Drill {}",
                names()[self.axis],
                AX[self.axis]
            ),
            FontId::proportional(12.),
            Color32::from_gray(94),
        );
        for h in &self.part.bores {
            let at = screen(h.at);
            let radius = h.diameter * scale * 0.5;
            if h.axis != self.axis {
                let length = if h.depth == 0. {
                    self.part.size[h.axis]
                } else {
                    h.depth.abs()
                };
                let mut mid = h.at;
                mid[h.axis] = if h.depth == 0. {
                    0.
                } else {
                    h.depth.signum() * (self.part.size[h.axis] - length) * 0.5
                };
                let at = screen(mid);
                let band = if h.axis == u {
                    vec2(length * scale, radius * 2.)
                } else {
                    vec2(radius * 2., length * scale)
                };
                pen.rect_filled(
                    Rect::from_center_size(at, band),
                    0,
                    Color32::from_black_alpha(24),
                );
                continue;
            }
            let active = Some(h.id) == self.selected;
            pen.circle(
                at,
                radius.max(2.),
                if active {
                    GREEN
                } else if h.depth != 0. {
                    Color32::from_rgb(246, 200, 138)
                } else {
                    WHITE
                },
                Stroke::new(1.4, if active { ACCENT } else { INK }),
            );
            if active {
                for d in [Vec2::X, Vec2::Y] {
                    pen.line_segment([at - d * 6., at + d * 6.], Stroke::new(1., ACCENT));
                }
                tag(
                    &pen,
                    at - vec2(0., radius + 16.),
                    &format!("H{}  Ø{:.1}", h.id - self.part.first_hole() + 1, h.diameter),
                    GREEN,
                );
            }
        }
        if res.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }
    fn fields(&mut self, ui: &mut Ui) {
        let [u, v] = plane_axes(self.axis);
        let size = self.part.size;
        let count = self.part.bores.len();
        ui.strong(tr_format!(
            "加工孔   {count} / {MAX_BORES}",
            "Holes   {count} / {MAX_BORES}"
        ));
        ui.add_space(5.);
        ComboBox::from_id_salt("drill-hole")
            .width(ui.available_width())
            .selected_text(self.selected.map_or(
                tr!("选择已有孔", "Select hole").into(),
                |id| {
                    format!(
                        "H{}   ·   {}",
                        id - self.part.first_hole() + 1,
                        names()[self.axis]
                    )
                },
            ))
            .show_ui(ui, |ui| {
                for h in self.part.bores.clone() {
                    if ui
                        .selectable_label(
                            Some(h.id) == self.selected,
                            format!(
                                "H{}   {}   Ø{:.1}",
                                h.id - self.part.first_hole() + 1,
                                names()[h.axis],
                                h.diameter
                            ),
                        )
                        .clicked()
                    {
                        self.switch(h.axis);
                        self.selected = Some(h.id);
                    }
                }
            });
        ui.add_space(6.);
        if let Some(i) = self.index() {
            let mut h = self.part.bores[i].clone();
            let sign = if self.axis == 1 { 1. } else { -1. };
            ComboBox::from_id_salt("drill-reference")
                .width(ui.available_width())
                .selected_text(tr_format!(
                    "从{}量起",
                    "Origin   {}",
                    references()[self.reference]
                ))
                .show_ui(ui, |ui| {
                    for (i, t) in references().iter().enumerate() {
                        ui.selectable_value(&mut self.reference, i, *t);
                    }
                });
            let origin = |k: usize, rev: bool| {
                if self.reference == 4 {
                    (0., 1.)
                } else if rev {
                    (size[k] * 0.5, -1.)
                } else {
                    (-size[k] * 0.5, 1.)
                }
            };
            let (x, dx) = origin(u, matches!(self.reference, 1 | 3));
            let (y, dy) = origin(v, matches!(self.reference, 2 | 3));
            let mut horizontal = (h.at[u] - x) * dx;
            let mut vertical = (h.at[v] * sign - y) * dy;
            ui.add_space(6.);
            for (label, n) in [
                (tr!("孔径", "Diameter"), &mut h.diameter),
                (tr!("横向", "Across"), &mut horizontal),
                (tr!("纵向", "Down"), &mut vertical),
            ] {
                dialog::number(ui, label, DragValue::new(n).speed(0.1).fixed_decimals(1));
            }
            if horizontal != (h.at[u] - x) * dx {
                h.at[u] = x + dx * horizontal;
            }
            if vertical != (h.at[v] * sign - y) * dy {
                h.at[v] = (y + dy * vertical) * sign;
            }
            if !ui.ctx().text_edit_focused() {
                let delta = ui.input(|i| {
                    vec2(
                        (i.key_pressed(Key::ArrowRight) as i32
                            - i.key_pressed(Key::ArrowLeft) as i32) as f32,
                        (i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32)
                            as f32,
                    ) * if i.modifiers.shift { 10. } else { 1. }
                });
                h.at[u] += delta.x;
                h.at[v] += delta.y * sign;
            }
            ui.horizontal(|ui| {
                let mut blind = h.depth != 0.;
                if ui
                    .add_enabled(
                        size[h.axis] > 0.11,
                        Checkbox::new(&mut blind, tr!("不打穿", "Set depth")),
                    )
                    .changed()
                {
                    h.depth = if blind { size[h.axis] * 0.5 } else { 0. };
                }
                if blind {
                    let mut depth = h.depth.abs();
                    ui.add(
                        DragValue::new(&mut depth)
                            .speed(0.1)
                            .range(0.1..=size[h.axis] - 0.01),
                    );
                    small(ui, "mm");
                    h.depth = depth * h.depth.signum();
                    if ui
                        .small_button(if h.depth > 0. {
                            "+ → −"
                        } else {
                            "− → +"
                        })
                        .clicked()
                    {
                        h.depth = -h.depth;
                    }
                }
            });
            if h != self.part.bores[i] {
                self.edit(h);
            }
            let h = &self.part.bores[i];
            let w = (size[u] - h.diameter) * 0.5;
            let d = (size[v] - h.diameter) * 0.5;
            ui.separator();
            small(ui, tr!("孔边到零件边缘  /  mm", "Margins   /   mm"));
            ui.label(tr_format!(
                "左 {:.1}     右 {:.1}",
                "L {:.1}     R {:.1}",
                w + h.at[u],
                w - h.at[u]
            ));
            ui.label(tr_format!(
                "上 {:.1}     下 {:.1}",
                "T {:.1}     B {:.1}",
                d + h.at[v] * sign,
                d - h.at[v] * sign
            ));
            if ui.button(tr!("删除此孔", "Delete hole")).clicked() {
                let old = self.part.bores.remove(i);
                self.projected.retain(|l| l.port != old.id);
                self.selected = None;
                self.error.clear();
            }
        } else {
            ui.label(format!("{} × {} mm", size[u], size[v]));
            ui.label(tr!(
                "点击轮廓放置孔，也可先在中心添加，再输入精确坐标。",
                "Click the part or add a center hole, then enter coordinates."
            ));
        }
    }
    pub(super) fn show(
        &mut self,
        ctx: &Context,
        a: &mut Assembly,
        tip: &mut String,
        isolate: &[u32],
    ) -> bool {
        let title = tr_format!("打孔 · {}", "Drill · {}", self.part.label());
        let answer=Dialog::Drill.show(ctx,title,Footer::Apply(tr!("应用打孔","Apply")),|ui|{
            ui.spacing_mut().item_spacing=vec2(7.,7.);
            ui.horizontal_wrapped(|ui| {
                for k in [1, 2, 0] {
                    if button(ui, names()[k], !self.solid && self.axis == k).clicked() {
                        self.switch(k);
                    }
                }
                if button(ui,tr!("3D 预览","3D preview"),self.solid).clicked(){
                    self.solid = !self.solid;
                    self.zoom=1.;
                    self.pan=Vec2::ZERO;
                    self.dragging=None;
                }
                if ui.button(tr!("查看全图", "Fit")).clicked() {
                    self.angles=vec2(-0.57,0.39);
                    self.zoom = 1.;
                    self.pan = Vec2::ZERO;
                }
                if ui.button(tr!("在中心打孔", "Center hole")).clicked() {
                    self.add(Vec2::ZERO);
                }
                if ui
                    .button(tr!("按光轴打孔", "From shafts"))
                    .on_hover_text(tr!(
                        "按垂直穿过这一面的可见光轴打孔，孔径与光轴相同，应用后自动连接",
                        "Match through shafts normal to this face. Apply to connect."
                    ))
                    .clicked()
                {
                    self.project_shafts(a,isolate);
                }
                ui.menu_button(tr!("更多设置", "More options"), |ui| {
                    crate::ui::menu_panel(ui, 196.);
                    ui.checkbox(&mut self.part.cross_drill, tr!("允许孔相交", "Allow overlapping holes"));
                    if self.part.basis != glam::Mat3::IDENTITY || self.part.round_bores {
                        ui.checkbox(&mut self.part.round_bores, tr!("缩放时保持圆孔", "Keep holes round"))
                            .on_hover_text(tr!("单独拉伸某个方向时，孔仍是圆形。等比缩放时孔径会一起变化。", "Keep holes round when stretching one side. Scaling all sides also changes the diameter."));
                    }
                });
            });
            ui.separator();
            let width=ui.available_width()-295.;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(width);
                    self.drawing(ui);
                    let gesture=if self.solid{tr!("拖动旋转 · 右键平移","Drag to orbit · Right-drag to pan")}else{tr!("滚动缩放 · 右键平移 · 拖孔移动","Scroll to zoom · Right-drag to pan · Drag a hole")};
                    small(ui,tr_format!("{gesture}    ·    缩放 {:.2} 倍","{gesture}    ·    Scale {:.2}",self.part.scale));
                    if !self.projected.is_empty(){
                        let n=self.projected.len();
                        ui.strong(tr_format!("已按光轴预览 {n} 个孔","{n} projected holes"));
                    }
                });
                ui.add_space(6.);
                let c=crate::ui::Palette::of(ui);
                Frame::new().stroke(Stroke::new(1.,c.line)).corner_radius(10).inner_margin(12).show(ui, |ui| {
                    ui.spacing_mut().item_spacing=vec2(6.,5.);
                    ui.vertical(|ui|{ui.set_width(244.);self.fields(ui);});
                });
            });
            if self.error.is_empty(){
                small(ui,tr!("孔径和孔边到零件边缘的距离都不能小于 2 mm。改孔后请检查光轴连接。","Minimum diameter and edge clearance 2 mm. Check connections after editing."));
            }else{
                dialog::warning(ui,&self.error);
            }
        });
        if answer == Answer::Apply {
            let mut next = a.clone();
            if let Some(p) = next.get_mut(self.part.id).filter(|p| !p.locked) {
                if !self.part.bores_valid() || !crate::scene::cuts_valid(&self.part) {
                    self.error = tr!(
                        "打孔失败，请检查孔是否在零件上、是否重合，或减少孔数",
                        "No solid cut, duplicate hole or mesh too complex"
                    )
                    .into();
                    return false;
                }
                p.bores = self.part.bores.clone();
                p.round_bores = self.part.round_bores;
                p.cross_drill = self.part.cross_drill;
                if !p.def().panel() {
                    p.size = self.part.size;
                }
                next.prune();
                for l in &self.projected {
                    if next.correction(l).is_some_and(|d| d.length() < 0.025) {
                        let mut trial = next.clone();
                        trial.links.push(l.clone());
                        trial.prune();
                        if trial.links.contains(l) {
                            next = trial;
                        }
                    }
                }
                if next.valid() {
                    *tip = tr_format!(
                        "已应用 {} 个加工孔",
                        "Applied {} holes",
                        self.part.bores.len()
                    );
                    *a = next;
                    return true;
                } else {
                    self.error = tr!(
                        "无法应用，请检查孔位或工程容量",
                        "Check hole geometry and project capacity"
                    )
                    .into();
                }
            }
        }
        answer == Answer::Cancel
    }
}
