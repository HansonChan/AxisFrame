use super::*;
use crate::assembly::{Bore, plane_axes};
use rust_xlsxwriter::Image;

pub(super) fn sheets(a: &Assembly, book: &mut Workbook) -> Result<(), XlsxError> {
    let mut row = 0;
    if !a
        .parts
        .iter()
        .any(|p| p.def().panel() && (!p.bores.is_empty() || p.def().family == "pegboard-600"))
    {
        return Ok(());
    }
    let font = FontRef::try_from_slice(include_bytes!("../../assets/fonts/SourceHanSansCN-VF.ttf"))
        .map_err(|e| XlsxError::ParameterError(e.to_string()))?;
    let sheet = book.add_worksheet();
    sheet
        .set_name(tr!("打孔尺寸图", "Drilling plans"))?
        .set_column_width(0, 112)?;
    sheet.set_landscape().set_print_fit_to_pages(1, 0);
    for p in a.parts.iter().filter(|p| p.def().panel()) {
        let mut holes = p.bores.clone();
        if p.def().family == "pegboard-600" {
            holes.extend((0..p.peg_count()).map(|id| Bore {
                id,
                at: p.peg_at(id),
                axis: 1,
                diameter: p.grid.diameter,
                depth: 0.,
            }));
        }
        for k in [1, 2, 0] {
            let face = holes.iter().filter(|b| b.axis == k).collect::<Vec<_>>();
            if face.is_empty() {
                continue;
            }
            let png = plan(p, k, &face, &font)?;
            let img = Image::new_from_buffer(&png)?
                .set_scale_width(0.65)
                .set_scale_height(0.65);
            sheet.insert_image(row, 0, &img)?;
            for r in row..row + 20 {
                sheet.set_row_height_pixels(r, 24)?;
            }
            row += 20;
        }
    }
    Ok(())
}
fn plan(p: &Part, k: usize, face: &[&Bore], font: &FontRef<'_>) -> Result<Vec<u8>, XlsxError> {
    let mut img = RgbaImage::from_pixel(1200, 700, Rgba([255; 4]));
    let [u, v] = plane_axes(k);
    let (w, h) = (p.size[u], p.size[v]);
    let scale = (890. / w).min(408. / h);
    let (width, height) = (
        (w * scale).round().max(2.) as u32,
        (h * scale).round().max(2.) as u32,
    );
    let (x, y) = (630 - width / 2, 352 - height / 2);
    let ink = Rgba([49, 80, 78, 255]);
    let line = Rgba([169, 191, 193, 255]);
    let tint = Rgba([240, 247, 245, 255]);
    let head = tr_format!(
        "{}    {}    {w} × {h} mm    ·    {} 个孔",
        "{}    {}    {w} × {h} mm    ·    {} holes",
        p.label(),
        Bore::view(k),
        face.len()
    );
    label(&mut img, font, (44, 51), 38., 1100., &head);
    label(
        &mut img,
        font,
        (44, 91),
        25.,
        1110.,
        tr!(
            "从左上角量至孔心，横向向右，纵向向下。单位 mm。",
            "Measure from top left to hole centers, right and down, in mm."
        ),
    );
    for i in x..=x + width {
        for j in y..=y + height {
            img.put_pixel(
                i,
                j,
                if i == x || j == y || i == x + width || j == y + height {
                    ink
                } else {
                    tint
                },
            );
        }
    }
    let mut slots: [Vec<u32>; 2] = [vec![], vec![]];
    for b in face {
        let [left, top] = b.corner_offsets(p);
        let cx = x + (left * scale).round() as u32;
        let cy = y + (top * scale).round() as u32;
        let r = (b.diameter * scale * 0.5).round().clamp(2., 204.) as i32;
        if face.len() <= 24 {
            if slots[0].iter().all(|&a| a.abs_diff(cx) > 94) {
                for j in 140..y + height {
                    if j % 9 < 5 {
                        img.put_pixel(cx, j, line)
                    }
                }
                label(
                    &mut img,
                    font,
                    (cx - 30, 132),
                    23.,
                    92.,
                    &format!("{left:.2}"),
                );
                slots[0].push(cx);
            }
            if slots[1].iter().all(|&a| a.abs_diff(cy) > 28) {
                for i in x - 38..x + width {
                    if i % 9 < 5 {
                        img.put_pixel(i, cy, line)
                    }
                }
                label(
                    &mut img,
                    font,
                    (x - 135, cy + 7),
                    23.,
                    96.,
                    &format!("{top:.2}"),
                );
                slots[1].push(cy);
            }
        }
        for i in -r..=r {
            for j in -r..=r {
                if i * i + j * j <= r * r {
                    img.put_pixel(
                        (cx as i32 + i) as u32,
                        (cy as i32 + j) as u32,
                        if i * i + j * j >= (r - 2).pow(2) || i == 0 || j == 0 {
                            ink
                        } else {
                            Rgba([255; 4])
                        },
                    );
                }
            }
        }
        if face.len() <= 12 {
            label(
                &mut img,
                font,
                (cx + 6, cy + 23),
                21.,
                85.,
                &format!("H{}", p.port_number(b.id)),
            );
        }
    }
    let mut summary: Vec<_> = face.iter().map(|b| b.cut_label()).collect();
    summary.sort();
    summary.dedup();
    label(
        &mut img,
        font,
        (44, 611),
        27.,
        1100.,
        &summary.join("    ·    "),
    );
    let note = if p.scale != 1. || p.basis != glam::Mat3::IDENTITY {
        tr!(
            "缩放前局部尺寸，制作前须按孔位表的缩放比例复核。",
            "Local dimensions before scaling. Verify scale factors in the hole table."
        )
    } else {
        tr!(
            "示意图，完整孔号和尺寸见孔位表。制作前核对孔径余量。",
            "Diagram only. Check every dimension in the hole table and verify machining allowance."
        )
    };
    label(&mut img, font, (44, 658), 24., 1110., note);
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| XlsxError::ParameterError(e.to_string()))?;
    Ok(buf.into_inner())
}
