use super::*;

fn thickness_or_pitch(d: &Def) -> Option<f32> {
    match d.family.as_str() {
        "fixed-ring-10" => Some((d.max.y - d.min.y).round()),
        "para-10" => Some(d.ports[0].at.distance(d.ports[1].at).round()),
        _ => None,
    }
}

fn variant_for(current: &Def, diameter: f32, extra: Option<f32>) -> Option<&'static Def> {
    CATALOG
        .iter()
        .filter(|d| d.family == current.family && d.diameter() == diameter)
        .min_by_key(|d| {
            if current.rod() {
                (d.stock() - current.stock()).abs() as u32
            } else {
                (thickness_or_pitch(d).unwrap_or_default() - extra.unwrap_or_default()).abs() as u32
            }
        })
}

const GAP: f32 = 10.;
const UNIT: f32 = 30.;
const HEIGHT: f32 = 28.;

fn label_width(ui: &Ui) -> f32 {
    let w = ui.available_width();
    if crate::language::english() {
        (w * 0.32).clamp(70., 96.)
    } else {
        (w * 0.24).clamp(56., 84.)
    }
}

// Reserve the same left column even for short labels. The right column
// contains the complete control, including its optional, non-editable unit.
pub(super) fn row(ui: &mut Ui, name: &str, content: impl FnOnce(&mut Ui)) {
    let w = label_width(ui);
    let c = crate::ui::Palette::of(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.spacing_mut().interact_size.x = 22.;
        let (r, response) = ui.allocate_exact_size(vec2(w, HEIGHT), Sense::hover());
        if !name.is_empty() {
            let mut job =
                text::LayoutJob::simple_singleline(name.into(), FontId::proportional(12.), c.muted);
            job.wrap = text::TextWrapping::truncate_at_width(w);
            let galley = ui.painter().layout_job(job);
            if galley.elided {
                response.on_hover_text(name);
            }
            ui.painter().galley(
                r.right_center() - vec2(galley.size().x, galley.size().y * 0.5),
                galley,
                c.muted,
            );
        }
        ui.spacing_mut().item_spacing.x = 4.;
        ui.spacing_mut().interact_size.y = HEIGHT;
        ui.spacing_mut().button_padding = vec2(6., 4.);
        content(ui);
    });
}
fn unit(ui: &mut Ui, text: &str) {
    let c = crate::ui::Palette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(UNIT - 4., HEIGHT), Sense::hover());
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.),
        c.muted,
    );
}
fn number(ui: &mut Ui, name: &str, field: impl Widget, suffix: &str) -> bool {
    let mut changed = false;
    row(ui, name, |ui| {
        let response = ui.add_sized([(ui.available_width() - UNIT).max(38.), HEIGHT], field);
        changed = response.changed();
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("field", name)), response.rect.center()));
        response.on_hover_text(tr!(
            "左右拖动，或点击输入数值",
            "Drag or click to type a value"
        ));
        unit(ui, suffix);
    });
    changed
}

fn stock_field(ui: &mut Ui, title: &str, value: f32, options: impl Iterator<Item = f32>) -> f32 {
    let mut choices: Vec<_> = options.collect();
    choices.sort_by(f32::total_cmp);
    choices.dedup();
    let mut result = value;
    row(ui, title, |ui| {
        ComboBox::from_id_salt(title)
            .width(ui.available_width())
            .truncate()
            .selected_text(format!("{value} mm"))
            .show_ui(ui, |ui| {
                ui.spacing_mut().interact_size.y = HEIGHT;
                for v in choices {
                    ui.selectable_value(&mut result, v, format!("{v} mm"));
                }
            });
    });
    result
}

fn stock(ui: &mut Ui, p: &mut Part) {
    let current = p.def();
    let family = || CATALOG.iter().filter(|d| d.family == current.family);
    let title = match current.family.as_str() {
        "shaft-10" => tr!("直径", "Diameter"),
        "base-10" | "fixed-ring-10" => tr!("内径", "Inner Ø"),
        "sk10" => tr!("适用轴径", "Shaft Ø"),
        _ => tr!("孔径", "Hole Ø"),
    };
    let diameter = stock_field(ui, title, current.diameter(), family().map(Def::diameter));
    let Some(candidate) = variant_for(current, diameter, thickness_or_pitch(current)) else {
        return;
    };
    let next = if let Some(extra) = thickness_or_pitch(candidate) {
        let title = if current.family == "para-10" {
            tr!("孔距", "Hole spacing")
        } else {
            tr!("厚度", "Thickness")
        };
        let value = stock_field(
            ui,
            title,
            extra,
            family()
                .filter(|d| d.diameter() == diameter)
                .filter_map(thickness_or_pitch),
        );
        variant_for(candidate, diameter, Some(value)).unwrap_or(candidate)
    } else {
        candidate
    };
    if next.sku != p.sku {
        let length = p.size.y;
        p.set_sku(&next.sku);
        if current.rod() {
            p.size.y = length;
        }
    }
}

fn triplet(ui: &mut Ui, labels: [&str; 3], values: &mut [f32; 3], mins: [f32; 3]) {
    for i in 0..3 {
        number(
            ui,
            labels[i],
            DragValue::new(&mut values[i])
                .range(mins[i]..=6000.)
                .clamp_existing_to_range(false)
                .speed(0.5)
                .max_decimals(2)
                .custom_formatter(|v, _| precision::mm_text(v as f32)),
            "mm",
        );
    }
}

pub(super) fn pose(ui: &mut Ui, p: &mut Part) {
    ui.separator();
    let available = ui.available_width() - label_width(ui) - GAP - UNIT;
    let width = (available - 8.) / 3.;
    let axes = ["X", "Y", "Z"];
    let compact = width < 52.;
    if !compact {
        row(ui, "", |ui| {
            for (k, axis) in axes.iter().enumerate() {
                let (r, _) = ui.allocate_exact_size(vec2(width, 18.), Sense::hover());
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    *axis,
                    FontId::proportional(12.),
                    COLORS[k].lerp_to_gamma(crate::ui::Palette::of(ui).ink, 0.25),
                );
            }
        });
    }
    for (name, values, limit, suffix) in [
        (tr!("位置", "Position"), &mut p.pos, 20000., "mm"),
        (tr!("旋转", "Rotation"), &mut p.rot, 360., "°"),
    ] {
        fn field(v: &mut f32, limit: f32) -> DragValue<'_> {
            DragValue::new(v)
                .speed(0.5)
                .range(-limit..=limit)
                .max_decimals(2)
        }
        if compact {
            for k in 0..3 {
                number(
                    ui,
                    &format!("{} {}", name, axes[k]),
                    field(&mut values[k], limit),
                    suffix,
                );
            }
        } else {
            row(ui, name, |ui| {
                ui.spacing_mut().button_padding.x = 1.;
                ui.style_mut()
                    .text_styles
                    .insert(TextStyle::Monospace, FontId::monospace(11.));
                for k in 0..3 {
                    let resp = ui.add_sized([width, HEIGHT], field(&mut values[k], limit));
                    #[cfg(test)]
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(
                            Id::new(("field", format!("{} {}", name, axes[k]))),
                            resp.rect.center(),
                        )
                    });
                    resp.on_hover_text(format!("{name} {}  {suffix}", axes[k]));
                }
                unit(ui, suffix);
            });
        }
    }
}

pub(super) fn dimensions(ui: &mut Ui, p: &mut Part) {
    let d = p.def();
    if d.panel() {
        let factors = V::new(p.factor(0), p.factor(1), p.factor(2));
        let world = p.size * factors;
        let mut dims = [world.x, world.z, world.y];
        for ((label, min), value) in [
            (tr!("长度", "Length"), 50.),
            (tr!("宽度", "Width"), 50.),
            (tr!("厚度", "Thickness"), 1.),
        ]
        .into_iter()
        .zip(&mut dims)
        {
            number(
                ui,
                label,
                precision::size_input(value, min, 6000., ""),
                "mm",
            );
        }
        let edited = V::new(dims[0], dims[2], dims[1]);
        for k in 0..3 {
            if edited[k] != world[k] {
                p.size[k] = edited[k] / factors[k];
            }
        }
        if d.family == "pegboard-600" {
            ui.add_space(4.);
            ui.separator();
            ui.strong(tr!("规则孔阵", "Hole grid"));
            let mut dims = [p.grid.diameter, p.grid.pitch, p.grid.margin];
            triplet(
                ui,
                [
                    tr!("孔径", "Hole Ø"),
                    tr!("孔距", "Pitch"),
                    tr!("边距", "Margin"),
                ],
                &mut dims,
                [0.; 3],
            );
            [p.grid.diameter, p.grid.pitch, p.grid.margin] = dims;
            p.grid = p.grid.resolved(p.size);
            let (cols, rows) = p.peg_grid();
            row(ui, tr!("孔位", "Grid"), |ui| {
                small(
                    ui,
                    tr_format!(
                        "{cols} × {rows} · {} 孔",
                        "{cols} × {rows} · {} holes",
                        p.peg_count()
                    ),
                );
                if ui.small_button(tr!("默认孔位", "Reset grid")).clicked() {
                    p.grid = GridSpec::default();
                }
            });
        }
        return;
    }
    if CATALOG
        .iter()
        .filter(|v| v.family == d.family)
        .nth(1)
        .is_some()
    {
        stock(ui, p);
        if p.def().corner() {
            let size = p.size;
            row(ui, tr!("外形", "Body"), |ui| {
                ui.label(format!("{} × {} × {} mm", size.x, size.z, size.y));
            });
            row(ui, tr!("安装", "Fit"), |ui| {
                ui.label(tr!("中孔贯穿，两侧插入", "Through post, inset rails"));
            });
        }
    } else {
        if p.body.is_none() && (d.diameter() > 0. || d.family == "brake-caster-m8") {
            row(ui, tr!("规格", "Type"), |ui| {
                ui.label(size_label(d));
            });
        }
        // Fixed meshes keep their local geometry. Update the same transform used by ports and export.
        let raw = p.raw_bounds().1 * 2.;
        let before = [0, 1, 2].map(|k| raw[k] * p.factor(k));
        let mut dims = before;
        triplet(
            ui,
            [
                tr!("宽度", "Width"),
                tr!("长度", "Length"),
                tr!("高度", "Height"),
            ],
            &mut dims,
            [0.1; 3],
        );
        for k in 0..3 {
            if dims[k] != before[k] && raw[k] > 0. {
                let factor = (dims[k] / (raw[k] * p.scale)).clamp(0.01, 100.);
                *p.basis.col_mut(k) = p.basis.col(k).normalize() * factor;
            }
        }
    }
    if d.rod() {
        let factor = p.factor(1);
        let mut length = p.size.y * factor;
        if number(
            ui,
            tr!("长度", "Length"),
            precision::size_input(&mut length, 10. * factor, 6000. * factor, ""),
            "mm",
        ) {
            p.size.y = length / factor;
        }
        row(ui, tr!("方向", "Axis"), |ui| {
            let width = (ui.available_width() - 8.) / 3.;
            let c = crate::ui::Palette::of(ui);
            for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                let selected = p.axis(1).dot(AXES[i]).abs() > 0.9999;
                let btn = Button::new(RichText::new(*axis).color(if selected {
                    c.accent
                } else {
                    c.ink
                }))
                .selected(selected);
                if ui.add_sized([width, HEIGHT], btn).clicked() {
                    p.rot = [-V::Z * 90., V::ZERO, V::X * 90.][i];
                }
            }
        });
    }
    if d.swivel() {
        for (i, label) in [
            tr!("左侧角度", "Left angle"),
            tr!("右侧角度", "Right angle"),
        ]
        .iter()
        .enumerate()
        {
            number(
                ui,
                label,
                DragValue::new(&mut p.angles[i]).range(-180.0..=180.),
                "°",
            );
        }
    }
}

fn chip_name(ui: &Ui, name: &str) -> text::LayoutJob {
    let mut job = text::LayoutJob::default();
    job.append(
        name,
        21.,
        TextFormat {
            color: ui.visuals().text_color(),
            font_id: FontId::proportional(13.),
            ..Default::default()
        },
    );
    job
}

fn chip(ui: &Ui, rect: Rect, mat: Material) {
    let [r, g, b] = mat.style().1.map(|v| (v * 255.).round() as u8);
    let square = Rect::from_center_size(rect.left_center() + vec2(15., 0.), Vec2::splat(14.));
    ui.painter()
        .rect_filled(square, 4, Color32::from_rgb(r, g, b));
    ui.painter().rect_stroke(
        square,
        4,
        Stroke::new(1., crate::ui::Palette::of(ui).swatch_border),
        StrokeKind::Inside,
    );
}

pub(super) fn finishes(ui: &mut Ui, a: &mut Assembly, ids: &[u32]) {
    let Some(p) = ids.last().and_then(|&id| a.get(id)) else {
        return;
    };
    let panel = p.def().panel();
    if ids
        .iter()
        .any(|&id| a.get(id).is_none_or(|v| v.def().panel() != panel))
    {
        return;
    }
    let current = ids
        .iter()
        .all(|&id| a.get(id).is_some_and(|v| v.finish() == p.finish()))
        .then_some(p.finish());
    let locked = ids.iter().any(|&id| a.get(id).is_some_and(|v| v.locked));
    let mut choice = None;
    let label = if ids.len() > 1 {
        tr!("批量材质", "Finishes")
    } else {
        tr!("材质", "Finish")
    };
    row(ui, label, |ui| {
        let name = current.map_or(tr!("多种材质", "Mixed"), |m| m.style().0);
        let width = ui.available_width();
        let response = ui
            .add_enabled_ui(!locked, |ui| {
                ComboBox::from_id_salt("part-finish")
                    .width(width)
                    .truncate()
                    .height(300.)
                    .selected_text(chip_name(ui, name))
                    .show_ui(ui, |ui| {
                        ui.set_min_width(144.);
                        ui.spacing_mut().item_spacing.y = 2.;
                        for &mat in Material::choices(panel) {
                            let r = ui.selectable_label(
                                current == Some(mat),
                                chip_name(ui, mat.style().0),
                            );
                            chip(ui, r.rect, mat);
                            if r.clicked() {
                                choice = Some(mat);
                                ui.close();
                            }
                        }
                    })
                    .response
            })
            .inner;
        if let Some(mat) = current {
            chip(ui, response.rect, mat);
        }
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("tool", "选择材质")), response.rect.center()));
        response.on_disabled_hover_text(tr!("已锁定，按 L 解锁", "Locked · L to unlock"));
    });
    if let Some(mat) = choice {
        for id in ids {
            if let Some(part) = a.get_mut(*id)
                && part.finish() != mat
            {
                part.material = mat;
            }
        }
    }
}

#[test]
fn all_stock_sizes_reachable() {
    for d in CATALOG.iter().filter(|d| {
        CATALOG
            .iter()
            .filter(|q| q.family == d.family)
            .nth(1)
            .is_some()
    }) {
        assert_eq!(
            variant_for(d, d.diameter(), thickness_or_pitch(d))
                .unwrap()
                .sku,
            d.sku
        );
    }
}
