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
    reference: Option<HoleOrigin>,
    editing_origin: Option<HoleOrigin>,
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
fn rounded(n: f32) -> f32 {
    (n * 10.).round() / 10.
}
impl Drill {
    pub(super) fn new(p: &Part) -> Self {
        let first = p.bores.first();
        Self {
            solid: false,
            angles: vec2(-Camera::ISO.0, Camera::ISO.1),
            cache: None,
            part: p.clone(),
            projected: vec![],
            axis: first.map_or(1, |h| h.axis),
            selected: first.map(|h| h.id),
            reference: None,
            editing_origin: None,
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
    fn select(&mut self, id: Option<usize>) {
        if self.selected != id {
            self.reference = None;
            self.editing_origin = None;
            self.selected = id;
        }
    }
    fn origin(&self, h: &Bore) -> HoleOrigin {
        self.reference
            .or(self.editing_origin)
            .unwrap_or_else(|| h.nearest_corner())
    }
    fn switch(&mut self, k: usize) {
        self.solid = false;
        self.axis = k;
        self.select(self.part.bores.iter().find(|h| h.axis == k).map(|h| h.id));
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
        if !self.part.cross_drill && self.part.hits_grid(&h) {
            self.error = tr!(
                "与原有孔阵相交，请移动安装孔，或在「更多设置」中允许孔相交。",
                "Overlaps the grid. Move the hole or allow overlaps in More options."
            )
            .into();
            return;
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
        self.select(Some(id));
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
    pub(super) fn mounting_corners(&mut self) {
        let mut next = self.part.clone();
        for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            let Some(id) = (next.first_hole()..next.first_hole() + MAX_BORES)
                .find(|i| !next.bores.iter().any(|b| b.id == *i))
            else {
                self.error = tr!("安装孔数量超出上限", "Too many mounting holes").into();
                return;
            };
            let hole = Bore {
                id,
                axis: 1,
                depth: 0.,
                diameter: 6.,
                at: V::new(
                    x * (next.size.x * 0.5 - 12.),
                    0.,
                    z * (next.size.z * 0.5 - 12.),
                ),
            };
            if next.hits_grid(&hole)
                || next.bores.iter().any(|b| {
                    b.axis == 1
                        && b.at.distance(hole.at) < (b.diameter + hole.diameter) * 0.5 + 0.01
                })
            {
                self.error = tr!(
                    "四角已有孔或空间不足，请手动选择孔位。",
                    "Corners occupied. Place mounting holes manually."
                )
                .into();
                return;
            }
            next.bores.push(hole);
        }
        if !next.bores_valid() {
            self.error = tr!(
                "四角孔与已有孔冲突，请手动选择孔位。",
                "Conflicting holes. Place mounting holes manually."
            )
            .into();
            return;
        }
        self.part = next;
        self.select(self.part.bores.last().map(|b| b.id));
        self.error.clear();
    }
    fn add_shaft(&mut self, s: &Part) -> bool {
        let Some(hole) = self.part.projected_bore(s, self.axis) else {
            return false;
        };
        self.select(Some(hole.id));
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
    fn preview(&mut self, ui: &mut Ui, reverse_orbit: bool) {
        let (r, res) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.ctx().content_rect().height() - 410.).clamp(274., 370.),
            ),
            Sense::drag(),
        );
        if res.dragged_by(PointerButton::Primary) {
            self.angles = orbit_angles(
                self.angles,
                res.drag_delta(),
                reverse_orbit,
                Vec2::splat(0.012),
            );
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
            let (eye, right) = orbit_basis(self.angles.x, self.angles.y);
            tex.set(
                preview::render_oriented(verts.clone(), 831, 498, eye, right),
                TextureOptions::LINEAR,
            );
            *last = self.angles;
        }
        painter.image(
            tex.id(),
            Rect::from_center_size(r.center() + self.pan, {
                let size = tex.size_vec2();
                size * (r.size() / size).min_elem() * self.zoom
            }),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
    }
    fn drawing(&mut self, ui: &mut Ui, reverse_orbit: bool) {
        if self.solid {
            return self.preview(ui, reverse_orbit);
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
        let scale = ((r.width() - 110.) / size.x).min((r.height() - 76.) / size.y) * self.zoom;
        let center = r.center() + self.pan;
        let sign = Bore::view_sign(self.axis);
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
            self.dragging = Some((h.id, screen(h.at) - at));
            self.select(Some(h.id));
        } else if res.clicked()
            && let Some(at) = res.interact_pointer_pos()
        {
            if let Some(h) = find(at) {
                self.select(Some(h.id));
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
        let dark = ui.visuals().dark_mode;
        let c = crate::ui::Palette::of(ui);
        let guide = if dark { c.accent } else { ACCENT };
        let outline = if dark { c.muted } else { INK };
        pen.rect_filled(
            r,
            8,
            if dark {
                Color32::from_rgb(22, 25, 28)
            } else {
                LIGHT
            },
        );
        pen.rect(
            face,
            1,
            if dark {
                c.soft
            } else {
                Color32::from_rgb(248, 244, 235)
            },
            Stroke::new(1.3, outline),
            StrokeKind::Inside,
        );
        let cross = Stroke::new(
            1.,
            if dark {
                Color32::from_gray(87)
            } else {
                Color32::from_rgb(187, 184, 170)
            },
        );
        pen.line_segment([face.center_top(), face.center_bottom()], cross);
        pen.line_segment([face.left_center(), face.right_center()], cross);
        pen.text(
            r.left_top() + vec2(10., 4.),
            Align2::LEFT_TOP,
            format!(
                "{}  ·  {} {:.1} × {} {:.1} mm",
                names()[self.axis],
                AX[u],
                size.x,
                AX[v],
                size.y
            ),
            FontId::proportional(12.),
            if dark { c.ink } else { Color32::from_gray(94) },
        );
        // The stock grid is a read-only reference; only mounting holes are editable.
        if self.part.def().family == "pegboard-600" {
            let radius = self.part.grid.diameter * scale * 0.5;
            let (cols, rows) = self.part.peg_grid();
            let n = [rows, cols * rows, cols][self.axis];
            for i in 0..n {
                let at = screen(self.part.peg_at(if self.axis == 2 { i * rows } else { i }));
                if self.axis == 1 {
                    if r.expand(radius).contains(at) {
                        pen.circle_filled(at, radius.max(0.7), cross.color);
                    }
                } else {
                    pen.rect_filled(
                        Rect::from_center_size(at, vec2(2. * radius, face.height())),
                        0,
                        cross.color,
                    );
                }
            }
        }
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
                    if dark {
                        Color32::from_white_alpha(38)
                    } else {
                        Color32::from_black_alpha(24)
                    },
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
                } else if dark {
                    c.panel
                } else {
                    WHITE
                },
                Stroke::new(1.4, if active { guide } else { outline }),
            );
            if active {
                for d in [Vec2::X, Vec2::Y] {
                    pen.line_segment([at - d * 6., at + d * 6.], Stroke::new(1., ACCENT));
                }
                let origin = self.origin(h);
                if let HoleOrigin::Corner { right, bottom } = origin {
                    let [x, y] = origin.offsets(h, &self.part);
                    let corner = pos2(
                        if right { face.right() } else { face.left() },
                        if bottom { face.bottom() } else { face.top() },
                    );
                    let stroke = Stroke::new(1.4, guide);
                    let a = pos2(corner.x, at.y);
                    let b = pos2(at.x, corner.y);
                    for edge in [a, b] {
                        pen.line_segment([edge, at], stroke);
                        pen.circle_filled(edge, 2.6, guide);
                    }
                    pen.circle_filled(corner, 3.5, guide);
                    let [dx, dy] = origin.directions();
                    let label = |pt: Pos2, n: f32| {
                        let text = format!("{n:.1}");
                        let font = FontId::proportional(12.);
                        pen.text(pt, Align2::CENTER_CENTER, text, font, guide);
                    };
                    label(pos2((at.x + corner.x) * 0.5, corner.y - dy * 10.), x);
                    label(pos2(corner.x - dx * 27., (at.y + corner.y) * 0.5), y);
                }
                let direction = if at.y > center.y { -1. } else { 1. };
                tag(
                    &pen,
                    at + vec2(0., direction * (radius + 16.)),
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
        if self.part.def().family == "pegboard-600" {
            ui.strong(tr_format!(
                "安装孔 {count}   ·   原有孔阵 {} 孔",
                "Mounting: {count}  ·  Grid: {}",
                self.part.peg_count()
            ));
        } else {
            ui.strong(tr_format!(
                "加工孔   {count} / {MAX_BORES}",
                "Holes   {count} / {MAX_BORES}"
            ));
        }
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
                        self.select(Some(h.id));
                    }
                }
            });
        ui.add_space(6.);
        if let Some(i) = self.index() {
            let mut h = self.part.bores[i].clone();
            let sign = Bore::view_sign(self.axis);
            let automatic = tr_format!("自动 · {}", "Auto · {}", self.origin(&h).label());
            let caption = self.reference.map_or(automatic, |r| {
                tr_format!("从{}量起", "Origin · {}", r.label())
            });
            ComboBox::from_id_salt("drill-reference")
                .width(ui.available_width())
                .selected_text(caption)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.reference,
                        None,
                        tr!("自动选最近的角", "Nearest corner"),
                    );
                    for r in [
                        HoleOrigin::TOP_LEFT,
                        HoleOrigin::Corner {
                            right: true,
                            bottom: false,
                        },
                        HoleOrigin::Corner {
                            right: false,
                            bottom: true,
                        },
                        HoleOrigin::Corner {
                            right: true,
                            bottom: true,
                        },
                        HoleOrigin::Center,
                    ] {
                        ui.selectable_value(&mut self.reference, Some(r), r.label());
                    }
                });
            let origin = self.origin(&h);
            let offsets = origin.offsets(&h, &self.part);
            let [mut horizontal, mut vertical] = offsets;
            let [xlabel, ylabel] = origin.labels();
            ui.add_space(6.);
            dialog::number(
                ui,
                tr!("孔径", "Diameter"),
                DragValue::new(&mut h.diameter).speed(0.1).fixed_decimals(1),
            );
            // Do not reverse the input direction in the middle of one gesture.
            self.editing_origin = None;
            for (label, n) in [(xlabel, &mut horizontal), (ylabel, &mut vertical)] {
                let field = dialog::number(
                    ui,
                    label,
                    DragValue::new(n)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .update_while_editing(false),
                );
                if field.dragged() || field.has_focus() {
                    self.editing_origin = Some(origin);
                }
            }
            let [dx, dy] = origin.directions();
            h.at[u] += (horizontal - offsets[0]) * dx;
            h.at[v] += (vertical - offsets[1]) * dy * sign;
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
                self.select(None);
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
        reverse_orbit: bool,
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
                    self.angles=vec2(-Camera::ISO.0, Camera::ISO.1);
                    self.zoom = 1.;
                    self.pan = Vec2::ZERO;
                }
                if self.part.def().family == "pegboard-600" && self.axis == 1
                    && ui.button(tr!("四角打孔", "Corner holes"))
                        .on_hover_text(tr!("四个 Ø6 mm 通孔，孔心距两侧板边各 12 mm，可逐孔调整。", "Four Ø6 mm through holes, 12 mm from both edges. Edit each hole as needed.")).clicked() {
                    self.mounting_corners();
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
                    self.drawing(ui,reverse_orbit);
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
            if self.error.is_empty() && self.part.def().family == "pegboard-600" {
                small(ui,tr!("灰色为原有孔阵。点击板面添加安装孔，孔边距板边至少 2 mm。","Gray marks the original grid. Click to add mounting holes. Keep 2 mm clear of edges."));
            }else if self.error.is_empty(){
                small(ui,tr!("孔径和孔边到零件边缘的距离都不能小于 2 mm。改孔后请检查光轴连接。","Minimum diameter and edge clearance 2 mm. Check connections after editing."));
            }else{
                dialog::warning(ui,&self.error);
            }
        });
        if answer == Answer::Apply {
            let mut next = a.clone();
            if let Some(p) = next.get_mut(self.part.id).filter(|p| p.can_drill()) {
                if !self.part.cross_drill && self.part.bores.iter().any(|h| self.part.hits_grid(h))
                {
                    self.error = tr!(
                        "安装孔与原有孔阵相交，请检查孔位。",
                        "A mounting hole intersects the grid. Check its position."
                    )
                    .into();
                    return false;
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_corner_follows_visible_edges_on_all_three_faces() {
        let mut p = Part::new(1, "PANEL-001", V::ZERO);
        p.size = V::new(600., 40., 300.);
        for axis in [1, 2, 0] {
            let mut d = Drill::new(&p);
            d.switch(axis);
            let [u, v] = plane_axes(axis);
            for sx in [-1., 1.] {
                for sy in [-1., 1.] {
                    let down = if axis == 1 { sy } else { -sy };
                    d.add(vec2(
                        (p.size[u] / 2. - 9.) * sx,
                        (p.size[v] / 2. - 10.) * down,
                    ));
                    let h = &d.part.bores[d.index().unwrap()];
                    let corner = HoleOrigin::Corner {
                        right: sx > 0.,
                        bottom: sy > 0.,
                    };
                    assert_eq!(d.origin(h), corner);
                    assert_eq!(h.plan_origin(&p), corner);
                    assert_eq!(corner.offsets(h, &p), [9., 10.]);
                    d.reference = Some(HoleOrigin::Center);
                    assert_eq!(d.origin(h), HoleOrigin::Center);
                }
            }
            assert_eq!(d.part.bores.len(), 4);
        }
    }

    #[test]
    fn nearest_corner_handles_ties_and_projected_holes() {
        let mut p = Part::new(1, "PANEL-001", V::ZERO);
        p.size = V::new(600., 18., 300.);
        let mut d = Drill::new(&p);
        d.add(Vec2::ZERO);
        assert_eq!(d.origin(&d.part.bores[0]), HoleOrigin::TOP_LEFT);
        d.reference = Some(HoleOrigin::TOP_LEFT);
        let shaft = Part::new(2, "SHAFT-10-500", V::new(270., 0., 110.));
        assert!(d.add_shaft(&shaft));
        let h = &d.part.bores[d.index().unwrap()];
        assert_eq!(
            d.origin(h),
            HoleOrigin::Corner {
                right: true,
                bottom: true
            }
        );
        assert_eq!(d.origin(h).offsets(h, &p), [30., 40.]);
    }
}

#[test]
fn drill_preview_does_not_flip_across_vertical() {
    let vertices = part_vertices(Part::new(1, "PANEL-001", V::ZERO));
    for pole in [-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2] {
        let mut angles = vec2(-0.57, pole - 0.012);
        let mut previous = None;
        for _ in 0..3 {
            let (eye, right) = orbit_basis(angles.x, angles.y);
            let up = eye.cross(right);
            if let Some(last) = previous {
                assert!(up.dot(last) > 0.999);
            }
            let img = preview::render_oriented(vertices.clone(), 130, 90, eye, right);
            assert!(img.pixels.iter().any(|px| px.a() > 0));
            previous = Some(up);
            angles = orbit_angles(angles, vec2(0., -1.), false, Vec2::splat(0.012));
        }
        assert!(angles.y > pole);
    }
}
