use super::*;
use glam::Quat;
use rotation::{Ring, Spin};
#[derive(Clone, Copy)]
pub(super) enum Handle {
    Edge(usize, f32),
    Slide(f32),
    End(f32),
    Spin(Spin),
    Scale,
    Box(bool),
    Axis(usize),
    Free,
    Pan,
    PanOrToggle(Option<u32>),
}
// Screen-space rotation rings use the camera basis at its focus.
pub(super) fn project_axis(view: &View, axis: V) -> Vec2 {
    view.projected_axis(view.perspective.map_or(V::ZERO, |v| v.0), axis)
        .0
        * 100.
}
// The same screen-space geometry drives painting and picking, irrespective of zoom.
#[derive(Clone, Copy)]
struct AxisArrow {
    axis: usize,
    center: Pos2,
    dir: Vec2,
    length: f32,
}
impl AxisArrow {
    fn at(self, offset: f32) -> Pos2 {
        self.center + self.dir * (self.length + offset)
    }
    fn hit(self, mouse: Pos2) -> bool {
        let delta = mouse - self.center;
        let along = delta.dot(self.dir) - self.length;
        let across = delta.dot(self.dir.rot90()).abs();
        ((-11.0..=12.).contains(&along) && across <= 10.)
            || self.at(20.).distance(mouse) < 9.
            || (delta.dot(self.dir) > 15. && along < 0. && across <= 4.)
    }
    fn paint(self, p: &Painter, active: bool, hot: bool) {
        let color = COLORS[self.axis];
        let stroke = if hot {
            4.
        } else if active {
            3.4
        } else {
            2.6
        };
        let size = if hot {
            1.18
        } else if active {
            1.08
        } else {
            1.
        };
        let side = self.dir.rot90() * 7.4 * size;
        let base = self.at(-6.5 * size);
        let points = [self.at(10. * size), base + side, base - side];
        let shaft = [self.center, self.at(-4.)];
        let border = Color32::from_black_alpha(155);
        p.line_segment(shaft, Stroke::new(stroke + 1.8, border));
        p.line_segment(shaft, Stroke::new(stroke, color));
        p.add(Shape::convex_polygon(
            points.to_vec(),
            color,
            Stroke::new(
                if active || hot { 1.6 } else { 1. },
                if active || hot { WHITE } else { border },
            ),
        ));
        let label = ["X", "Y", "Z"][self.axis];
        let font = FontId::proportional(if hot || active { 14. } else { 13. });
        let galley = p.layout_no_wrap(label.into(), font, Color32::PLACEHOLDER);
        let pos = self.at(20.) - galley.size() * 0.5;
        for offset in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            p.galley(pos + offset, galley.clone(), Color32::from_black_alpha(205));
        }
        p.galley(pos, galley, if hot || active { WHITE } else { color });
    }
}

fn arrows(v: &View, origin: V, tool: Tool, single: Option<&Part>) -> Vec<AxisArrow> {
    let center = v.project(origin);
    if tool != Tool::Move {
        return Vec::new();
    }
    // Keep short shaft ends, slide handles and board resize points accessible.
    let mut reserved = Vec::new();
    if let Some(part) = single {
        if part.def().rod() {
            for (_, tip, slide) in shaft_handles(v, part) {
                reserved.extend([tip, slide]);
            }
        } else if part.def().panel() {
            reserved.extend(edges(v, part).into_iter().map(|(_, _, at)| at));
        }
    }
    let mut result = Vec::new();
    for (axis, u) in AXES.iter().enumerate() {
        let delta = v.projected_axis(origin, *u).0 * 100.;
        if delta.length() <= v.scale * 9. {
            continue;
        }
        let dir = delta.normalized();
        let mut arrow = AxisArrow {
            axis,
            center,
            dir,
            length: 57.,
        };
        for length in [57., 39., 82., 106., 130., 154.] {
            arrow.length = length;
            if reserved
                .iter()
                .all(|pt| arrow.at(0.).distance(*pt) > 21. && arrow.at(20.).distance(*pt) > 20.)
            {
                break;
            }
        }
        reserved.extend([arrow.at(0.), arrow.at(20.)]);
        result.push(arrow);
    }
    result
}

fn hovered_axis(arrows: &[AxisArrow], pos: Pos2) -> Option<usize> {
    arrows
        .iter()
        .filter(|arrow| arrow.hit(pos))
        .min_by(|a, b| {
            a.at(0.)
                .distance_sq(pos)
                .total_cmp(&b.at(0.).distance_sq(pos))
        })
        .map(|arrow| arrow.axis)
}

fn shaft_handles(v: &View, p: &Part) -> Vec<(f32, Pos2, Pos2)> {
    let dir = p.axis(1);
    let screen = v.projected_axis(p.pos, dir).0 * 100.;
    if screen.length() < v.scale * 8. {
        return vec![];
    }
    let length = p.size.y * p.factor(1);
    [-1., 1.]
        .into_iter()
        .map(|sign| {
            let tip = v.project(p.pos + dir * (length * 0.5 * sign));
            let arrow = tip + screen.normalized() * sign * 24.;
            (sign, tip, arrow)
        })
        .collect()
}
fn edges(v: &View, p: &Part) -> Vec<(usize, f32, Pos2)> {
    let mut handles = Vec::new();
    if p.def().panel() {
        for k in [0, 2] {
            let axis = p.axis(k);
            if (v.projected_axis(p.pos, axis).0 * 100.).length() < v.scale * 8. {
                continue;
            }
            for sign in [-1., 1.] {
                handles.push((
                    k,
                    sign,
                    v.project(p.pos + axis * (sign * p.size[k] * p.factor(k) * 0.5)),
                ));
            }
        }
    }
    handles
}
pub(super) fn projected(v: &View, p: &Part) -> Rect {
    let (mid, half) = p.bounds();
    let mut r = Rect::NOTHING;
    for i in 0..8 {
        let sign = |k| if i & (1 << k) == 0 { 1. } else { -1. };
        r.extend_with(v.project(p.pos + p.q() * (mid + half * V::new(sign(0), sign(1), sign(2)))));
    }
    r
}
impl Bench {
    pub(super) fn begin(
        &mut self,
        a: &Assembly,
        view: &View,
        cam: Camera,
        pos: Pos2,
        button: PointerButton,
        mods: Modifiers,
    ) {
        if self.moving.is_some() || self.drop.is_some() {
            return;
        }
        let multi = mods.shift || mods.command;
        let mut action = self.mode.checked_sub(1).map_or(Handle::Free, Handle::Axis);
        let mut hit = None;
        if button != PointerButton::Primary {
            action = Handle::Pan;
        } else if (multi || mods.ctrl) && !self.edit.box_mode {
            action = Handle::PanOrToggle(if multi && !self.display.exploding() {
                view.hit(&self.visible(a), pos)
            } else {
                None
            });
        } else if self.display.exploding() {
            action = Handle::Free;
        } else if self.edit.box_mode {
            action = Handle::Box(multi);
        } else {
            if let Some(part) = self
                .active()
                .and_then(|id| a.get(id))
                .filter(|p| self.shown(p) && !p.locked)
            {
                let origin = a.pivot(&self.pick);
                let pivot = view.project(origin);
                match self.edit.tool {
                    Tool::Rotate => {
                        if !self.locked(a)
                            && let Some(ring) =
                                Ring::pick(view, pos - pivot, self.edit.rotation_axis)
                        {
                            self.edit.rotation_axis = ring.axis;
                            action = Handle::Spin(Spin::Ring(ring));
                            hit = Some(part.id);
                        }
                    }
                    Tool::Scale if pos.distance(pivot + vec2(55., -55.)) < 13. => {
                        action = Handle::Scale;
                        hit = Some(part.id);
                    }
                    Tool::Move => {
                        let axes = arrows(
                            view,
                            origin,
                            self.edit.tool,
                            (self.pick.len() == 1).then_some(part),
                        );
                        if let Some(k) = hovered_axis(&axes, pos) {
                            action = Handle::Axis(k);
                            hit = Some(part.id);
                        }
                        if self.pick.len() == 1 {
                            for (k, sign, end) in edges(view, part) {
                                if end.distance(pos) < 10. {
                                    action = Handle::Edge(k, sign);
                                    hit = Some(part.id);
                                }
                            }
                        }
                        if self.pick.len() == 1 && part.def().rod() {
                            for (sign, end, arrow) in shaft_handles(view, part) {
                                if end.distance(pos) < 9. {
                                    action = Handle::End(sign);
                                    hit = Some(part.id);
                                }
                                if arrow.distance(pos) < 12. {
                                    action = Handle::Slide(sign);
                                    hit = Some(part.id);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            if hit.is_none() {
                hit = view.hit(&self.visible(a), pos);
                if let Some(id) = hit {
                    if !self.pick.contains(&id) {
                        self.select(a, id, false);
                    }
                    if self.edit.tool == Tool::Scale {
                        action = Handle::Scale;
                    }
                    if self.edit.tool == Tool::Rotate {
                        action = Handle::Spin(Spin::Body(self.edit.rotation_axis));
                    }
                }
            }
        }
        if hit.is_some() {
            self.activate = Some(Pane::Props);
        }
        // Build once at pointer-down. Only expose the duplicate after the drag threshold.
        let duplicate =
            if mods.alt && hit.is_some() && matches!(action, Handle::Free | Handle::Axis(_)) {
                let mut scene = a.clone();
                match scene.paste(&a.subset(&self.pick), V::ZERO, None) {
                    Ok(ids) => Some((scene, ids)),
                    Err(e) => {
                        self.tip = e.into();
                        return;
                    }
                }
            } else {
                None
            };
        self.moving = Some(Drag {
            duplicate,
            from: pos,
            base: a.clone(),
            cam,
            id: hit,
            action,
            button,
        });
    }

    pub(super) fn motion(
        &mut self,
        a: &mut Assembly,
        view: &View,
        cam: &mut Camera,
        pos: Pos2,
        release: bool,
        snap: bool,
    ) {
        let Some(d) = self.moving.as_ref() else {
            return;
        };
        let delta = pos - d.from;
        if let Handle::PanOrToggle(target) = d.action {
            if delta.length() > 2. {
                cam.pan = d.cam.pan + delta;
            } else {
                *cam = d.cam;
                if release && let Some(id) = target {
                    self.select(a, id, true);
                    if !self.pick.is_empty() {
                        self.activate = Some(Pane::Props);
                    }
                }
            }
            return;
        }
        if matches!(d.action, Handle::Pan) {
            cam.pan = d.cam.pan + delta;
            return;
        }
        if let Handle::Box(add) = d.action {
            if release {
                let rect = Rect::from_two_pos(d.from, pos);
                let ids: Vec<_> = a
                    .parts
                    .iter()
                    .filter(|p| self.shown(p) && rect.intersects(projected(view, p)))
                    .map(|p| p.id)
                    .collect();
                if !add {
                    self.pick.clear();
                }
                if !ids.is_empty() {
                    self.activate = Some(Pane::Props);
                }
                for id in ids {
                    if !self.pick.contains(&id) {
                        self.select(a, id, true);
                    }
                }
                self.tip = tr_format!("已选 {} 个零件", "Selected {} parts", self.pick.len());
            }
            return;
        }
        let Some(id) = d.id else {
            if delta.length() < 2. && release {
                self.pick.clear();
                self.tip.clear();
                *cam = d.cam;
            } else {
                *cam = d.cam.orbit(delta, self.reverse_orbit);
                if release {
                    cam.align_near_axis();
                }
            }
            return;
        };
        *a = d.base.clone();
        if d.duplicate.is_none() && self.locked(a) {
            self.tip = tr!("已锁定，按 L 解锁", "Locked. L to unlock").into();
            return;
        }
        let click = delta.length() <= 2.;
        if click && !(release && matches!(d.action, Handle::Slide(_))) {
            if d.duplicate.is_some() {
                self.tip.clear();
            } else if release && matches!(d.action, Handle::Free) && self.pick.len() > 1 {
                // Keep a multi-selection for dragging, but a stationary click can pick
                // one independent part again immediately after breaking a group.
                self.select(a, id, false);
            }
            return;
        }
        let center = a.pivot(&self.pick);
        let pivot = view.project(center);
        self.tip.clear();
        match d.action {
            Handle::Edge(k, sign) => {
                let p = a.get(id).unwrap();
                let axis = p.axis(k);
                let factor = p.factor(k);
                let current = p.size[k] * factor;
                let travel =
                    view.axis_motion(p.pos + axis * (sign * current * 0.5), axis, delta) * sign;
                if p.def().family == "pegboard-600" {
                    self.tip = match a.drag_peg_edge(id, k, sign, travel / factor) {
                        Ok(()) => {
                            let p = a.get(id).unwrap();
                            tr_format!(
                                "洞洞板  {} × {} mm",
                                "Pegboard  {} × {} mm",
                                precision::mm_text(p.size.x * p.factor(0)),
                                precision::mm_text(p.size.z * p.factor(2))
                            )
                        }
                        Err(e) => e.into(),
                    };
                    return;
                }
                let length = snap_mm(current + travel, 50. * factor, 6000. * factor) / factor;
                let p = a.get_mut(id).unwrap();
                let pos = p.pos + axis * (sign * (length - p.size[k]) * factor * 0.5);
                if pos.abs().max_element() <= 20000. {
                    let shift = (length - p.size[k]) * sign * 0.5 * p.flip()[k];
                    for hole in &mut p.bores {
                        if hole.axis != k {
                            hole.at[k] -= shift;
                        }
                    }
                    p.size[k] = length;
                    p.pos = pos;
                    if !p.bores_valid() || !crate::scene::cuts_valid(p) {
                        *a = d.base.clone();
                        self.tip = tr!("请保留至少 2 mm 孔边距", "Keep 2 mm hole margins").into();
                        return;
                    }
                    self.tip = tr_format!(
                        "层板  {} × {} mm",
                        "Panel  {} × {} mm",
                        precision::mm_text(p.size.x * p.factor(0)),
                        precision::mm_text(p.size.z * p.factor(2))
                    );
                    a.prune();
                }
            }
            Handle::End(sign) | Handle::Slide(sign) => {
                let p = a.get(id).unwrap();
                let end = matches!(d.action, Handle::End(_)).then_some(sign);
                let mm = if click {
                    sign * self.edit.step
                } else {
                    view.axis_motion(
                        p.pos + p.axis(1) * (p.size.y * p.factor(1) * sign * 0.5),
                        p.axis(1),
                        delta,
                    )
                };
                // Compare to the snapped request: normal sub-mm rounding is not a stop.
                let requested = end.map_or(mm, |s| {
                    let length = p.size.y * p.factor(1);
                    ((length + s * mm).round() - length) * s
                });
                if let Some(actual) = a.shaft_motion(id, end, mm) {
                    let p = a.get(id).unwrap();
                    self.tip = if end.is_some() {
                        tr_format!(
                            "光轴长度  {} mm",
                            "Length  {} mm",
                            precision::mm_text(p.size.y * p.factor(1))
                        )
                    } else {
                        tr_format!("沿轴移动  {actual:+.1} mm", "Slide  {actual:+.1} mm")
                    };
                    if (actual - requested).abs() > 0.01 {
                        self.tip.push_str(tr!("  ·  已限位", "  ·  Limited"));
                    }
                }
            }
            Handle::Spin(spin) => {
                let (deg, _) = spin.degrees(d.from - pivot, pos - pivot);
                let rot = Quat::from_axis_angle(AXES[spin.axis()], deg.to_radians());
                let axis = ["X", "Y", "Z"][spin.axis()];
                let angle = deg.rem_euclid(360.);
                self.tip = if a.transform(&self.pick, V::ZERO, rot, 1.) {
                    tr_format!(
                        "绕 {axis} 轴旋转  {angle:.1}°",
                        "Rotate {axis}  {angle:.1}°"
                    )
                } else {
                    tr!("旋转超出范围", "Rotation out of range").into()
                };
            }
            Handle::Scale => {
                let factor = ((delta.x - delta.y) / 150.).exp().clamp(0.1, 10.);
                self.tip = if self.pick.len() > 1 {
                    match a.drag_resize(&self.pick, factor) {
                        Ok(()) => tr_format!(
                            "调整整体尺寸  {:.1}%",
                            "Resize assembly  {:.1}%",
                            factor * 100.
                        ),
                        Err(e) => e.into(),
                    }
                } else if a.transform(&self.pick, V::ZERO, Quat::IDENTITY, factor) {
                    tr_format!("等比缩放  {:.1}%", "Scale  {:.1}%", factor * 100.)
                } else {
                    tr!("缩放超出范围", "Scale out of range").into()
                };
            }
            Handle::Axis(_) | Handle::Free => {
                let axis = if let Handle::Axis(k) = d.action {
                    Some(AXES[k])
                } else {
                    None
                };
                let shift = axis.map_or_else(
                    || {
                        if view.perspective.is_none() {
                            return view.motion(delta);
                        }
                        let point = d.base.get(id).unwrap().pos;
                        view.on_plane(pos, point) - view.on_plane(d.from, point)
                    },
                    |v| v * view.axis_motion(center, v, delta),
                );
                if let Some((scene, copies)) = &d.duplicate {
                    *a = scene.clone();
                    if !a.transform(copies, shift, Quat::IDENTITY, 1.) {
                        *a = d.base.clone();
                        self.tip = tr!("超出位置限制，未复制", "Copy out of range").into();
                    } else {
                        self.tip = tr_format!(
                            "拖动复制  ·  {} 个零件",
                            "Duplicate  ·  {} parts",
                            copies.len()
                        );
                        if release {
                            self.pick = copies.clone();
                            self.edit.isolate.clear();
                        }
                    }
                    return;
                }
                let ids = a.move_set(&self.pick, self.linked);
                if snap
                    && ids.len() == 1
                    && let Some(shaft) = a.host_rod(id)
                {
                    let dir = shaft.axis(1);
                    let travel = if axis.is_some() {
                        shift.dot(dir)
                    } else if project_axis(view, dir).length() < 8. * view.scale {
                        0.
                    } else {
                        view.axis_motion(center, dir, delta)
                    };
                    self.tip = match a.slide_stop(id, travel, |p| self.shown(p)) {
                        Ok(true) => {
                            tr!("限位器已沿原光轴贴合层板", "Collar moved along its shaft").into()
                        }
                        Ok(false) => tr!("沿原光轴移动", "Sliding along host shaft").into(),
                        Err(e) => e.into(),
                    };
                    return;
                }
                if !a.transform(&ids, shift, Quat::IDENTITY, 1.) {
                    self.tip = tr!("包含锁定件或超出移动范围", "Locked or out of range").into();
                    return;
                }
                if snap && ids.len() > 1 {
                    let count = a.snap_selection(
                        &ids,
                        axis,
                        view.eye_at(center),
                        view.scale_at(center),
                        |p| self.shown(p),
                    );
                    if count > 0 {
                        self.tip = tr_format!(
                            "整体吸附  ·  {count} 处连接",
                            "Snapped together  ·  {count} connections"
                        );
                    }
                } else if snap {
                    let mut candidate = self.snap_scene(a);
                    if let Ok(links) = if axis.is_some() {
                        candidate.solve(id, &[], SNAP)
                    } else {
                        candidate.drag_snap(id, view.eye_at(center), view.scale_at(center))
                    } {
                        let at = candidate.get(id).unwrap().pos;
                        let correction = at - a.get(id).unwrap().pos;
                        if !axis.is_some_and(|v| correction.cross(v).length() > 0.02) {
                            a.get_mut(id).unwrap().pos = at;
                            a.links = candidate.links;
                            a.unresolved = candidate.unresolved;
                            a.axial = candidate.axial;
                            self.tip = tr_format!(
                                "已吸附  ·  {} 处连接",
                                "Snap  ·  {} connections",
                                links.len()
                            );
                        }
                    }
                    let mut contact = self.snap_scene(a);
                    if contact.snap_contact(id, axis) {
                        a.get_mut(id).unwrap().pos = contact.get(id).unwrap().pos;
                        a.surfaces = contact.surfaces;
                        a.links = contact.links;
                        a.unresolved = contact.unresolved;
                        a.axial = contact.axial;
                        self.tip = tr!("已贴在零件表面", "Snapped to surface").into();
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn paint_tool(&self, a: &Assembly, v: &View, p: &Painter, ctx: &Context) {
        if let Some(d) = &self.moving
            && matches!(d.action, Handle::Box(_))
            && let Some(pos) = ctx.pointer_latest_pos()
        {
            p.rect(
                Rect::from_two_pos(d.from, pos),
                2,
                Color32::from_rgba_unmultiplied(96, 195, 41, 32),
                Stroke::new(1., ACCENT),
                StrokeKind::Inside,
            );
        }
        let Some(part) = self
            .active()
            .and_then(|id| a.get(id))
            .filter(|p| self.shown(p))
        else {
            return;
        };
        let origin = a.pivot(&self.pick);
        let center = v.project(origin);
        let locked = self.locked(a);
        let single = (self.pick.len() == 1).then_some(part);
        let axes = if locked {
            Vec::new()
        } else {
            arrows(v, origin, self.edit.tool, single)
        };
        if self.show_tags
            && !matches!(
                self.moving.as_ref().map(|d| d.action),
                Some(Handle::Spin(_))
            )
            && let Some(part) = single
        {
            // Keep the part number outside the rings and clear of the active dial.
            let offset = if self.edit.tool == Tool::Rotate && !locked {
                vec2(
                    0.,
                    if center.y - 100. > v.rect.top() {
                        -100.
                    } else {
                        100.
                    },
                )
            } else if axes.is_empty() {
                vec2(0., -22.)
            } else {
                [
                    vec2(-36., -28.),
                    vec2(36., -28.),
                    vec2(-36., 28.),
                    vec2(36., 28.),
                ]
                .into_iter()
                .find(|d| {
                    p.clip_rect().contains(center + *d)
                        && axes.iter().all(|arrow| {
                            let along = d.dot(arrow.dir).clamp(0., arrow.length + 20.);
                            (*d - arrow.dir * along).length() > 26.
                        })
                })
                .unwrap_or(vec2(-36., -28.))
            };
            tag(p, center + offset, &part.label(), GREEN);
        }
        if locked {
            tag(p, center - vec2(0., 46.), tr!("已锁定", "Locked"), WHITE);
            return;
        }
        let dragging = match self.moving.as_ref().map(|d| d.action) {
            Some(Handle::Axis(k)) => Some(k),
            Some(Handle::Spin(spin)) => Some(spin.axis()),
            _ => None,
        };
        let hot = if self.moving.is_none() && !Popup::is_any_open(ctx) {
            ctx.pointer_hover_pos()
                .filter(|pos| p.clip_rect().contains(*pos))
                .and_then(|pos| {
                    if self.edit.tool == Tool::Rotate {
                        Ring::pick(v, pos - center, self.edit.rotation_axis).map(|r| r.axis)
                    } else {
                        hovered_axis(&axes, pos)
                    }
                })
        } else {
            None
        };
        if dragging.is_some() {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if hot.is_some() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        for arrow in axes {
            let active = self.mode == arrow.axis + 1;
            arrow.paint(p, active, dragging.or(hot) == Some(arrow.axis));
        }
        match self.edit.tool {
            Tool::Move => {
                if self.pick.len() == 1 {
                    for (_, _, edge) in edges(v, part) {
                        p.rect(
                            Rect::from_center_size(edge, Vec2::splat(12.)),
                            3,
                            Color32::from_rgb(242, 153, 32),
                            Stroke::new(1.5, WHITE),
                            StrokeKind::Inside,
                        );
                        if ctx
                            .pointer_hover_pos()
                            .is_some_and(|m| m.distance(edge) < 10.)
                        {
                            ctx.set_cursor_icon(CursorIcon::Grab);
                            tag(
                                p,
                                edge - vec2(0., 24.),
                                tr!(
                                    "拖动调整尺寸，对边固定",
                                    "Drag to resize from the opposite edge"
                                ),
                                WHITE,
                            );
                        }
                    }
                }
                if part.def().rod() && self.pick.len() == 1 {
                    for (_, tip, arrow) in shaft_handles(v, part) {
                        p.circle(
                            tip,
                            6.,
                            Color32::from_rgb(242, 153, 32),
                            Stroke::new(1.5, WHITE),
                        );
                        p.circle_filled(tip, 1.7, WHITE);
                        let dir = (arrow - tip).normalized();
                        p.arrow(
                            tip + dir * 10.,
                            dir * 19.,
                            Stroke::new(3., Color32::from_rgb(0, 158, 179)),
                        );
                        if let Some(mouse) = ctx.pointer_hover_pos().filter(|m| v.rect.contains(*m))
                            && (mouse.distance(tip) < 9. || mouse.distance(arrow) < 12.)
                        {
                            ctx.set_cursor_icon(CursorIcon::Grab);
                            tag(
                                p,
                                mouse - vec2(0., 24.),
                                if mouse.distance(tip) < 9. {
                                    tr!("拖动端面调长", "Drag end to resize")
                                } else {
                                    tr!(
                                        "点一下微调，拖动可沿光轴移动",
                                        "Click to step or drag to slide"
                                    )
                                },
                                WHITE,
                            );
                        }
                    }
                }
            }
            Tool::Rotate => {
                Ring::paint(v, origin, p, self.edit.rotation_axis, dragging.or(hot));
                if let Some(d) = &self.moving
                    && let Handle::Spin(spin) = d.action
                    && let Some(pos) = ctx.pointer_latest_pos()
                {
                    spin.dial(p, center, d.from, pos);
                } else if let Some(k) = hot {
                    tag(p, center, ["X", "Y", "Z"][k], COLORS[k]);
                }
            }
            Tool::Scale => {
                let to = center + vec2(55., -55.);
                p.line_segment([center, to], Stroke::new(2., ACCENT));
                p.rect_filled(Rect::from_center_size(to, Vec2::splat(14.)), 2, ACCENT);
            }
        }
    }
}

#[test]
fn off_center_isometric_drag_inverts_projection() {
    let v = Camera {
        pan: vec2(37., -16.),
        zoom: 1.2,
        ..Default::default()
    }
    .assembly_view(
        Rect::from_min_size(pos2(20., 45.), vec2(900., 680.)),
        V::new(32., 16., -40.),
        650.,
    );
    let point = V::new(-120., 115., 213.);
    for axis in AXES {
        let delta = v.project(point + axis * 118.) - v.project(point);
        assert!((v.axis_motion(point, axis, delta) - 118.).abs() < 0.01);
    }
    let delta = vec2(-41., 79.);
    assert!((v.project(point + v.motion(delta)) - v.project(point) - delta).length() < 0.01);
}
