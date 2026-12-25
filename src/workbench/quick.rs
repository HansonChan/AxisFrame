use super::*;
use crate::ui::Palette;
use std::f32::consts::PI;

#[derive(Default)]
pub(super) struct Quick {
    preview: Option<Preview>,
    // Leave the last clicked button before previewing it again. A second
    // click without moving still turns exactly one more step.
    clicked: Option<Id>,
    touched: bool,
}

struct Preview {
    button: Id,
    rect: Rect,
    axis: TurnAxis,
    degrees: i32,
    original: Part,
    turned: Part,
}

impl Quick {
    pub(super) fn finish_frame(&mut self, ctx: &Context) {
        if !std::mem::take(&mut self.touched) {
            self.clicked = None;
            if self.preview.take().is_some() {
                ctx.request_repaint();
            }
        }
    }

    // Docks can paint in either order. Check the pointer as well as the
    // retained hover so leaving a button restores the scene immediately.
    pub(super) fn render(
        &self,
        ctx: &Context,
        scene: &mut Assembly,
        pick: &[u32],
        view: &View,
        wireframe: bool,
    ) -> bool {
        let Some(preview) = &self.preview else {
            return false;
        };
        if pick != [preview.original.id]
            || !ctx
                .pointer_hover_pos()
                .is_some_and(|p| preview.rect.contains(p))
            || ctx.input(|i| i.pointer.any_released())
        {
            return false;
        }
        let Some(part) = scene.get_mut(preview.original.id) else {
            return false;
        };
        if *part != preview.original {
            return false;
        }
        // A transparent copy is appended only to the transient GPU input.
        // ID zero cannot occur in a saved assembly or in the picking pass.
        let mut ghost = std::mem::replace(part, preview.turned.clone());
        if !wireframe {
            ghost.id = 0;
            ghost.material = Material::Acrylic;
            // Parallel projection leaves the silhouette unchanged. Bias depth
            // away from the new pose to avoid flicker on coplanar faces.
            ghost.pos -= view.eye * 0.15;
            scene.parts.push(ghost);
        }
        true
    }

    pub(super) fn overlay(&self, view: &View, painter: &Painter) {
        let Some(preview) = &self.preview else { return };
        let axis = preview.axis;
        let center = view.project(axis.origin);
        let (name, color) = style(axis);
        let dir = handles::project_axis(view, axis.direction);
        let bounds = handles::projected(view, &preview.turned);
        let limit = (painter.clip_rect().height() * 0.25).clamp(58., 185.);
        let r = (bounds.width().max(bounds.height()) * 0.56 + 18.).clamp(58., limit);
        ring(
            painter,
            center,
            dir,
            axis.direction.dot(view.eye),
            r,
            color,
            preview.degrees,
        );
        let label = if axis.shaft.is_some() {
            tr!("绕光轴", "Shaft")
        } else {
            name
        };
        let degrees = preview.degrees;
        let clip = painter.clip_rect();
        let pos = pos2(
            center.x.clamp(
                clip.left() + 65.,
                clip.right().max(clip.left() + 130.) - 65.,
            ),
            (center.y + r * 1.36 + 18.).min(clip.bottom() - 20.),
        );
        tag(
            painter,
            pos,
            &tr_format!(
                "预览 · {label} {degrees:+}°",
                "Preview · {label} {degrees:+}°"
            ),
            WHITE,
        );
    }
}

fn style(axis: TurnAxis) -> (&'static str, Color32) {
    let i = axis.direction.abs().max_position();
    if axis.direction[i].abs() > 0.99999 {
        (["X", "Y", "Z"][i], COLORS[i])
    } else {
        (tr!("轴", "S"), Color32::from_rgb(222, 141, 32))
    }
}

// The near side of a positive rotation travels along axis × eye. Use
// the same projected ellipse for the icon and the full-size guide.
fn ring(
    p: &Painter,
    center: Pos2,
    axis: Vec2,
    dot: f32,
    radius: f32,
    color: Color32,
    degrees: i32,
) {
    let big = radius > 30.;
    let width = if big { 2.8 } else { 1.8 };
    let head = if big { 14. } else { 5. };
    let outline = if big {
        Color32::from_black_alpha(155)
    } else {
        p.ctx().global_style().visuals.panel_fill
    };
    let dir = if axis.length_sq() > 1e-6 {
        axis.normalized()
    } else {
        Vec2::UP
    };
    let side = vec2(-dir.y, dir.x);
    let at = |t: f32| center + (side * t.sin() - dir * (t.cos() * dot)) * radius;
    let arrow = |tip: Pos2, tangent: Vec2| {
        let unit = tangent.normalized();
        let tail = tip - unit * head;
        let wing = unit.rot90() * (head * 0.54);
        p.add(Shape::convex_polygon(
            vec![tip, tail - wing, tail + wing],
            color,
            if big {
                Stroke::new(1.2, outline)
            } else {
                Stroke::NONE
            },
        ));
    };
    let arc = |from: f32, to: f32, near: bool| {
        let steps = if big { 48 } else { 20 };
        let points: Vec<_> = (0..=steps)
            .map(|i| at(from + (to - from) * i as f32 / steps as f32))
            .collect();
        if near {
            p.add(Shape::line(
                points.clone(),
                Stroke::new(width + 2., outline),
            ));
        }
        p.add(Shape::line(
            points,
            Stroke::new(
                width,
                if near {
                    color
                } else {
                    color.gamma_multiply(0.55)
                },
            ),
        ));
    };
    arc(PI * 0.5, PI * 1.5, false);
    if dot.abs() < 0.999 {
        let tip = center + dir * radius * 1.34;
        let line = [center - dir * radius * 1.24, tip - dir * (head * 0.55)];
        if big {
            p.line_segment(line, Stroke::new(width + 2., outline));
        }
        p.line_segment(line, Stroke::new(width, color));
        arrow(tip, dir);
    } else {
        p.circle_filled(center, width * 1.3, color);
    }
    let sign = (degrees as f32).signum();
    let end = sign * (1.06 - head * 0.65 / radius);
    arc(-sign * PI * 0.5, end, true);
    arrow(at(sign * 1.06), at(sign * 1.06) - at(end));
}

impl Bench {
    pub(super) fn single_turn_part(&self, a: &Assembly) -> Option<u32> {
        let [id] = self.pick.as_slice() else {
            return None;
        };
        let p = a.get(*id)?;
        (!p.def().panel() && self.shown(p)).then_some(*id)
    }

    pub(super) fn turn_controls(&mut self, ui: &mut Ui, a: &mut Assembly, id: u32, menu: bool) {
        let Some(p) = a.get(id) else { return };
        if p.locked || p.group.is_some() || self.display.exploding() {
            return;
        }
        let origin = p.pos;
        let axis = match a.quick_turn_axis(id) {
            Ok(axis) => axis,
            Err(msg) => {
                ui.label(RichText::new(msg).size(12.).color(Palette::of(ui).muted));
                return;
            }
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            if let Some(host) = axis {
                let label = a.get(host.shaft.unwrap()).unwrap().label();
                ui.label(
                    RichText::new(tr_format!("绕光轴旋转 · {label}", "Around shaft · {label}"))
                        .strong()
                        .size(13.),
                );
                self.turn_row(ui, a, id, host, menu);
            } else {
                ui.label(
                    RichText::new(tr!("快捷旋转", "Quick rotate"))
                        .strong()
                        .size(13.),
                );
                for direction in AXES {
                    self.turn_row(
                        ui,
                        a,
                        id,
                        TurnAxis {
                            origin,
                            direction,
                            shaft: None,
                        },
                        menu,
                    );
                }
            }
        });
    }

    fn turn_row(&mut self, ui: &mut Ui, a: &mut Assembly, id: u32, axis: TurnAxis, menu: bool) {
        let (label, color) = style(axis);
        let palette = Palette::of(ui);
        let (row, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), if menu { 32. } else { 37. }),
            Sense::hover(),
        );
        let mut sign = 1;
        let left = row.left() + 50.;
        let w = (row.width() - 50. - 12.) / 4.;
        for (i, degrees) in [-90, -45, 45, 90].into_iter().enumerate() {
            let r = Rect::from_center_size(
                pos2(left + (w + 4.) * i as f32 + w * 0.5, row.center().y),
                vec2(w, if menu { 27. } else { 30. }),
            );
            let button = ui.make_persistent_id(("part-turn", id, axis.shaft, label, degrees));
            let res = ui
                .interact(r, button, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            res.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, true, format!("{label} {degrees:+}°"))
            });
            let hover = res.hovered();
            let mut invalid = false;
            if hover || res.clicked() {
                self.quick.touched = true;
                sign = degrees;
                if self.quick.clicked != Some(button) {
                    self.quick.clicked = None;
                }
                // Cache a stationary hover. Recheck the live assembly on every
                // click even if the pointer never moved.
                let cached = self.quick.preview.as_ref().is_some_and(|v| {
                    v.button == button
                        && v.rect == r
                        && v.axis == axis
                        && a.get(id) == Some(&v.original)
                });
                if res.clicked() || (self.quick.clicked.is_none() && !cached) {
                    match a.turned_part(id, axis, degrees) {
                        Ok(part) if res.clicked() => {
                            *a.get_mut(id).unwrap() = part;
                            self.quick.preview = None;
                            self.quick.clicked = Some(button);
                            self.tip.clear();
                            if menu {
                                ui.close();
                            }
                            ui.ctx().request_repaint();
                        }
                        Ok(part) => {
                            ui.ctx().request_repaint();
                            self.quick.preview = Some(Preview {
                                button,
                                rect: r,
                                axis,
                                degrees,
                                original: a.get(id).unwrap().clone(),
                                turned: part,
                            });
                        }
                        Err(reason) => {
                            invalid = true;
                            self.quick.preview = None;
                            if res.clicked() {
                                self.tip = reason.into();
                            }
                            res.on_hover_text(reason);
                            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
                        }
                    }
                }
            }
            let fill = if hover && !invalid {
                palette.tint
            } else {
                palette.panel
            };
            let border = if hover && !invalid {
                palette.accent
            } else {
                palette.line
            };
            ui.painter()
                .rect(r, 5, fill, Stroke::new(1., border), StrokeKind::Inside);
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                format!("{degrees:+}°"),
                FontId::proportional(if w < 40. { 11. } else { 12.5 }),
                if invalid { palette.muted } else { palette.ink },
            );
        }
        let ink = if ui.visuals().dark_mode {
            color.lerp_to_gamma(WHITE, 0.24)
        } else {
            color.lerp_to_gamma(Color32::BLACK, 0.21)
        };
        ui.painter().text(
            row.left_center() + vec2(5., 0.),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.),
            ink,
        );
        let (eye, right) = orbit_basis(Camera::ISO.0, Camera::ISO.1);
        let dir = vec2(
            axis.direction.dot(right),
            -axis.direction.dot(eye.cross(right)),
        );
        ring(
            ui.painter(),
            row.left_center() + vec2(29., 0.),
            dir,
            axis.direction.dot(eye),
            if menu { 10.5 } else { 12. },
            color,
            sign,
        );
    }
}
