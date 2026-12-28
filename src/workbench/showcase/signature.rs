use super::*;
use shadcn_egui::{style::Weight, theme::family_for};

const CONTENT: f32 = 0.60;

// Same artwork and type family as the app header. Keep the full credit together
// as a single line even though its runs have different weights and tracking.
pub(super) fn paint(p: &Painter, r: Rect, logo: TextureId) {
    let width = r.width() * CONTENT;
    let inset = (width * 0.146).min(r.height() * 0.092);
    let center = r.center_bottom() - vec2(0., inset);
    let mut shade = Mesh::default();
    for (y, alpha) in [(2.24, 0), (1.57, 52), (1., 113), (0., 153)] {
        for x in [r.left(), r.right()] {
            shade.colored_vertex(
                pos2(x, r.bottom() - inset * y),
                Color32::from_black_alpha(alpha),
            );
        }
    }
    for i in [0, 2, 4] {
        shade.add_triangle(i, i + 1, i + 2);
        shade.add_triangle(i + 1, i + 3, i + 2);
    }
    p.add(Shape::mesh(shade));
    let mut line = text::LayoutJob::default();
    let base = width * 0.099;
    let icon = (base * 1.48).min(r.height() * 0.129);
    for (word, weight, height, gap, tracking, color) in [
        ("使用", Weight::Medium, 0.60, 0., 0.045, WHITE),
        ("AxisFrame", Weight::Bold, 1., 0.26, -0.035, WHITE),
        ("2.0", Weight::Semibold, 0.81, 0.14, -0.012, GREEN),
        ("设计", Weight::Medium, 0.60, 0.26, 0.045, WHITE),
    ] {
        line.append(
            word,
            gap * base,
            TextFormat {
                font_id: FontId::new(base * height, family_for(p.ctx(), weight)),
                extra_letter_spacing: tracking * base,
                valign: Align::Center,
                color,
                ..Default::default()
            },
        );
    }
    let title = p.layout_job(line);
    let indent = icon + base * 0.33;
    let x = center.x - (indent + title.size().x) * 0.5;
    let tile = Rect::from_center_size(pos2(x + icon * 0.5, center.y), Vec2::splat(icon));
    p.add(
        epaint::RectShape::filled(tile, (icon * 0.20).round() as u8, WHITE)
            .with_texture(logo, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))),
    );
    let at = pos2(x + indent, center.y - title.size().y * 0.5);
    p.galley_with_override_text_color(
        at + vec2(0., base * 0.045),
        title.clone(),
        Color32::from_black_alpha(96),
    );
    p.galley(at, title, WHITE);
}

// Keep the scene visible up to the top edge. The title borrows the active-tab
// underline and the dimension line uses the same end ticks as a drawing.
pub(super) fn heading(p: &Painter, r: Rect, preview: &Showcase) {
    let title = preview
        .title_on
        .then(|| preview.title.trim())
        .filter(|s| !s.is_empty());
    if title.is_none() && !preview.dims {
        return;
    }
    let unit = r.width().min(r.height());
    // Exported artwork should follow the backdrop, independent of the UI theme.
    let photo = preview.bg.is_some() && preview.scene_id.is_none();
    let dark = preview.bg.is_none() && preview.solid.intensity() < 0.48;
    let ink = if dark { WHITE } else { crate::ui::INK };
    let secondary = ink.gamma_multiply(0.82);
    let both = title.is_some() && preview.dims;
    let width = r.width() * CONTENT;
    let inline = both && r.width() > r.height();
    let stacked = both && !inline;
    let center = r.center_top() + vec2(0., r.height() * if stacked { 0.127 } else { 0.101 });
    let title_line = title.map(|text| {
        let layout = |size| {
            let mut line = text::LayoutJob::default();
            line.append(
                text,
                0.,
                TextFormat {
                    font_id: FontId::new(size, family_for(p.ctx(), Weight::Bold)),
                    color: ink,
                    extra_letter_spacing: size * 0.025,
                    ..Default::default()
                },
            );
            p.layout_job(line)
        };
        // Measure the actual glyphs so mixed CJK and Latin titles fit equally.
        let target = width * if inline { 0.46 } else { 0.97 };
        let em = 32.;
        let size = (target * em / layout(em).size().x.max(1.)).min(unit * 0.13);
        layout(size)
    });
    let dimensions = preview.dims.then(|| {
        let d = preview.limits.1 - preview.limits.0;
        let layout = |size| {
            let mut line = text::LayoutJob::default();
            let mut append = |label: &str, height, gap, weight| {
                line.append(
                    label,
                    size * gap,
                    TextFormat {
                        font_id: FontId::new(size * height, family_for(p.ctx(), weight)),
                        valign: Align::Center,
                        color: secondary,
                        ..Default::default()
                    },
                );
            };
            for (i, length) in [d.x, d.z, d.y].into_iter().enumerate() {
                if i > 0 {
                    append("×", 0.82, 0.32, Weight::Medium);
                }
                append(
                    &format!("{length:.0}"),
                    1.,
                    if i == 0 { 0. } else { 0.32 },
                    Weight::Semibold,
                );
            }
            append("mm", 0.82, 0.27, Weight::Medium);
            p.layout_job(line)
        };
        let target = width * if inline { 0.43 } else { 0.73 };
        let size = (target * 32. / layout(32.).size().x.max(1.)).min(unit * 0.068);
        layout(size)
    });
    let gap = title_line
        .as_ref()
        .map_or(0., |line| line.size().y * 0.39 + unit * 0.045);
    let (top, bottom) = if inline {
        (
            center - vec2(width * 0.26, 0.),
            center + vec2(width * 0.285, 0.),
        )
    } else if stacked {
        (center - vec2(0., gap * 0.36), center + vec2(0., gap * 0.64))
    } else {
        (center, center)
    };
    let tick_span = if inline { 0. } else { width * 0.135 };
    // Uploaded photos have no guaranteed empty area behind the lettering.
    if photo {
        let mut plate = Rect::NOTHING;
        if let Some(line) = &title_line {
            plate = Rect::from_center_size(top, line.size());
        }
        if let Some(line) = &dimensions {
            plate = plate.union(Rect::from_center_size(
                bottom,
                line.size() + vec2(tick_span * 2., 0.),
            ));
        }
        p.rect_filled(
            plate.expand2(vec2(unit * 0.027, unit * 0.012)),
            (unit * 0.018).round() as u8,
            Color32::from_white_alpha(220),
        );
    }
    if let Some(line) = title_line {
        let size = line.size();
        let mark = Rect::from_center_size(
            top + vec2(0., size.y * 0.323),
            vec2(size.x * 1.03, size.y * 0.113),
        );
        p.rect_filled(
            mark,
            (mark.height() * 0.34).round() as u8,
            if dark { ACCENT } else { GREEN },
        );
        p.galley(top - size * 0.5, line, ink);
    }
    if let Some(line) = dimensions {
        let half = line.size().x * 0.5;
        let stroke = Stroke::new((unit * 0.00165).max(0.75), ink.gamma_multiply(0.55));
        if inline {
            let x = center.x + width * 0.014;
            p.vline(x, center.y - unit * 0.032..=center.y + unit * 0.032, stroke);
        } else {
            let axis = bottom + vec2(0., line.size().y * 0.055);
            for side in [-1., 1.] {
                let end = axis + vec2(side * (half + tick_span), 0.);
                p.line_segment([end, axis + vec2(side * (half + unit * 0.016), 0.)], stroke);
                p.vline(end.x, end.y - unit * 0.009..=end.y + unit * 0.009, stroke);
            }
        }
        p.galley(bottom - line.size() * 0.5, line, secondary);
    }
}
