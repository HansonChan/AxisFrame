mod drawing;
use crate::{
    assembly::{Assembly, Part},
    scene::preview,
};
use ab_glyph::{Font, FontRef, ScaleFont, point};
use image::{Rgba, RgbaImage};
use rust_xlsxwriter::{Color, Format, Workbook, XlsxError};
use std::collections::BTreeMap;
fn items(a: &Assembly) -> BTreeMap<String, (&Part, u32)> {
    let mut groups = BTreeMap::new();
    for p in &a.parts {
        groups.entry(p.spec()).or_insert((p, 0)).1 += 1;
    }
    groups
}
pub fn workbook(a: &Assembly) -> Result<Vec<u8>, XlsxError> {
    let mut book = Workbook::new();
    let head = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x20262a))
        .set_font_color(Color::White);
    let sheet = book.add_worksheet();
    sheet
        .set_name(tr!("采购汇总", "Procurement"))?
        .set_freeze_panes(1, 0)?;
    for (col, (name, w)) in [
        (tr!("规格与材质（含缩放）", "Specification and finish"), 65),
        (tr!("数量", "Qty"), 9),
        (tr!("估重 kg", "Est. kg"), 13),
        (tr!("单价", "Unit cost"), 13),
        (tr!("小计", "Amount"), 14),
    ]
    .into_iter()
    .enumerate()
    {
        sheet
            .write_with_format(0, col as u16, name, &head)?
            .set_column_width(col as u16, w)?;
    }
    let wrap = Format::new().set_text_wrap();
    let groups = items(a);
    let mass: f32 = groups
        .values()
        .map(|(p, n)| (p.mass() * *n as f32 * 1000.).round())
        .sum::<f32>()
        / 1000.;
    let total = groups.len() as u32 + 1;
    for (i, (name, (p, n))) in groups.into_iter().enumerate() {
        let row = i as u32 + 1;
        let r = row + 1;
        sheet
            .set_row_height(
                row,
                (18. * (name.chars().count().div_ceil(34) as f64)).min(390.),
            )?
            .write_with_format(row, 0, name, &wrap)?
            .write(row, 1, n)?
            .write(row, 2, (p.mass() * n as f32 * 1000.).round() / 1000.)?
            .write_formula(row, 4, format!("=B{r}*D{r}").as_str())?;
    }
    sheet.write(
        total,
        0,
        tr!("总计 · 请自行填写单价", "Total · enter unit costs"),
    )?;
    if total > 1 {
        for (col, letter) in [(1, "B"), (2, "C"), (4, "E")] {
            sheet.write_formula(
                total,
                col,
                format!("=SUM({letter}2:{letter}{total})").as_str(),
            )?;
        }
    }
    if total > 1 {
        sheet
            .set_formula_result(total, 1, a.parts.len().to_string())
            .set_formula_result(total, 2, mass.to_string());
    }
    let sheet = book.add_worksheet();
    sheet
        .set_name(tr!("零件明细", "Parts"))?
        .set_freeze_panes(1, 0)?;
    for (i, label) in [
        tr!("编号", "Part ID"),
        tr!("型号", "SKU"),
        tr!("规格", "Description"),
        tr!("估重 kg", "Est. kg"),
        tr!("中心 X", "Origin X"),
        tr!("中心 Y", "Origin Y"),
        tr!("中心 Z", "Origin Z"),
    ]
    .iter()
    .enumerate()
    {
        sheet
            .write_with_format(0, i as u16, *label, &head)?
            .set_column_width(i as u16, [13, 30, 60, 14, 14, 14, 14][i])?;
    }
    for (i, p) in a.parts.iter().enumerate() {
        let r = i as u32 + 1;
        sheet
            .set_row_height(
                r,
                (18. * (p.spec().chars().count().div_ceil(31) as f64)).min(390.),
            )?
            .write(r, 0, p.label())?
            .write(r, 1, &p.sku)?
            .write_with_format(r, 2, p.spec(), &wrap)?
            .write(r, 3, p.mass())?;
        for k in 0..3 {
            sheet.write(r, k as u16 + 4, p.pos[k])?;
        }
    }
    let sheet = book.add_worksheet();
    sheet
        .set_name(tr!("孔位 mm", "Holes mm"))?
        .set_freeze_panes(1, 0)?;
    for (i, s) in [
        tr!("板件", "Panel"),
        tr!("孔号", "Hole ID"),
        tr!("轴向", "Axis"),
        tr!("局部 X", "Local X"),
        tr!("局部 Y", "Local Y"),
        tr!("局部 Z", "Local Z"),
        tr!("直径", "Diameter"),
        tr!("整体缩放比例", "Scale"),
        tr!("入口侧及深度 ±mm", "Signed depth"),
        "X ×",
        "Y ×",
        "Z ×",
        tr!("视图", "View"),
        tr!("横向 mm", "Across mm"),
        tr!("纵向 mm", "Vertical mm"),
        tr!("加工方式", "Cut"),
        tr!("测量基准", "Reference"),
    ]
    .iter()
    .enumerate()
    {
        sheet
            .write_with_format(0, i as u16, *s, &head)?
            .set_column_width(i as u16, if i >= 15 { 42 } else { 14 })?;
    }
    let mut row = 1;
    for p in a
        .parts
        .iter()
        .filter(|p| p.def().panel() || !p.bores.is_empty())
    {
        let count = if p.def().family == "pegboard-600" {
            p.peg_count()
        } else {
            0
        };
        for id in (0..count).chain(p.bores.iter().map(|h| h.id)) {
            let (pt, axis, dia) = if let Some(b) = p.bores.iter().find(|b| b.id == id) {
                (b.at, b.axis, b.diameter)
            } else {
                (p.peg_at(id), 1, p.grid.diameter)
            };
            sheet
                .write(row, 0, p.label())?
                .write(row, 1, p.port_number(id) as u32)?
                .write(row, 2, ["X", "Y", "Z"][axis])?
                .write(row, 3, pt.x)?
                .write(row, 4, pt.y)?
                .write(row, 5, pt.z)?
                .write(row, 6, dia)?
                .write(row, 7, p.scale)?
                .write(
                    row,
                    8,
                    p.bores.iter().find(|b| b.id == id).map_or(0., |h| h.depth),
                )?
                .write(row, 9, p.factor(0))?
                .write(row, 10, p.factor(1))?
                .write(row, 11, p.factor(2))?;
            let h = crate::assembly::Bore {
                id,
                axis,
                at: pt,
                diameter: dia,
                depth: p.bores.iter().find(|b| b.id == id).map_or(0., |h| h.depth),
            };
            let origin = h.plan_origin(p);
            let [across, vertical] = origin.offsets(&h, p);
            sheet
                .write(row, 12, crate::assembly::Bore::view(axis))?
                .write(row, 13, across)?
                .write(row, 14, vertical)?
                .write(
                    row,
                    15,
                    if count == 0 {
                        h.cut_label()
                    } else if id >= p.first_hole() {
                        tr_format!(
                            "安装孔 H{} · {}",
                            "Mount H{} · {}",
                            p.port_number(id),
                            h.cut_label()
                        )
                    } else {
                        tr_format!("孔阵 · {}", "Grid · {}", h.cut_label())
                    },
                )?
                .write(
                    row,
                    16,
                    tr_format!(
                        "{}至孔心（缩放前）",
                        "{} to center (unscaled)",
                        origin.label()
                    ),
                )?;
            row += 1;
        }
    }
    drawing::sheets(a, &mut book)?;
    book.save_to_buffer()
}

fn label(
    img: &mut RgbaImage,
    font: &FontRef<'_>,
    at: (u32, u32),
    size: f32,
    width: f32,
    text: &str,
) {
    let f = font.as_scaled(size);
    let (x, y) = at;
    let mut pen = x as f32;
    let mut chars = text.chars().peekable();
    while let Some(mut ch) = chars.next() {
        let last = chars.peek().is_some()
            && pen + f.h_advance(f.glyph_id(ch)) + f.h_advance(f.glyph_id('…')) > x as f32 + width;
        if last {
            ch = '…'
        }
        let mut glyph = f.scaled_glyph(ch);
        glyph.position = point(pen, y as f32);
        pen += f.h_advance(glyph.id);
        if let Some(shape) = f.outline_glyph(glyph) {
            let lo = shape.px_bounds().min;
            shape.draw(|i, j, t| {
                if let Some(px) =
                    img.get_pixel_mut_checked((lo.x + i as f32) as u32, (lo.y + j as f32) as u32)
                {
                    for (v, c) in px.0.iter_mut().zip([22., 30., 34.]) {
                        *v = (*v as f32 * (1. - t) + c * t) as u8;
                    }
                }
            });
        }
        if last {
            break;
        }
    }
}
pub fn layout(a: &Assembly) -> Result<Vec<u8>, String> {
    let font = FontRef::try_from_slice(include_bytes!("../assets/fonts/SourceHanSansCN-VF.ttf"))
        .map_err(|_| tr!("无法读取思源字体", "Could not load Source Han Sans"))?;
    let groups = items(a);
    let cols = if groups.len() <= 12 {
        3
    } else {
        (4..=15)
            .find(|&n| (groups.len() as u32).div_ceil(n) * 345 + 220 <= n * 400 * 4 / 3)
            .unwrap_or(15)
    };
    let w = (400u32 * cols).next_multiple_of(3);
    let h = w * 4 / 3;
    let mut img = RgbaImage::from_pixel(w, h, Rgba([255; 4]));
    let hero = h - (groups.len() as u32).div_ceil(cols) * 345 - 220;
    if hero > 120 && !a.parts.is_empty() {
        let icon = preview::assembly_image(a, (w - 140) as usize, (hero - 80) as usize);
        for (j, c) in icon.pixels.iter().enumerate() {
            if c.a() > 0 {
                img.put_pixel(
                    70 + j as u32 % (w - 140),
                    168 + j as u32 / (w - 140),
                    Rgba(c.to_array()),
                );
            }
        }
    }
    let mark = crate::artwork::logo(88);
    image::imageops::overlay(&mut img, &mark, 32, 30);
    label(
        &mut img,
        &font,
        (144, 94),
        58.,
        700.,
        tr!("AxisFrame  /  零件排布", "AxisFrame  /  Parts layout"),
    );
    label(
        &mut img,
        &font,
        (w - 342, 90),
        36.,
        320.,
        &tr_format!(
            "{} 种规格   {} 件",
            "{} groups   {} parts",
            groups.len(),
            a.parts.len()
        ),
    );
    for (i, (_, (p, count))) in groups.into_iter().enumerate() {
        let x = 24 + i as u32 % cols * 400;
        let y = 144 + hero + i as u32 / cols * 345;
        for yy in y..y + 320 {
            for xx in x..x + 352 {
                img.put_pixel(xx, yy, Rgba([246, 248, 249, 255]));
            }
        }
        let icon = preview::part_image(p);
        for (j, c) in icon.pixels.iter().enumerate() {
            if c.a() > 0 {
                img.put_pixel(
                    x + 8 + j as u32 % 336,
                    y + 6 + j as u32 / 336,
                    Rgba(c.to_array()),
                );
            }
        }
        label(&mut img, &font, (x + 16, y + 246), 30., 238., p.title());
        label(
            &mut img,
            &font,
            (x + 266, y + 246),
            28.,
            82.,
            &format!("×{count}"),
        );
        let spec = p.spec();
        label(
            &mut img,
            &font,
            (x + 16, y + 277),
            22.,
            323.,
            spec.trim_start_matches(p.title()).trim(),
        );
        label(
            &mut img,
            &font,
            (x + 16, y + 305),
            20.,
            323.,
            &tr_format!(
                "{}  ·  {}  ·  {:.3} kg / 件",
                "{}  ·  {}  ·  {:.3} kg each",
                p.label(),
                p.finish().style().0,
                p.mass()
            ),
        );
    }
    label(
        &mut img,
        &font,
        (32, h - 32),
        24.,
        w as f32 - 64.,
        tr!(
            "按规格汇总，示意图非等比例。编号为同规格首件，完整尺寸与孔位见采购表格。",
            "Grouped by specification. Illustrations are not to scale. See the workbook for dimensions and holes."
        ),
    );
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}
#[cfg(test)]
#[test]
fn export_sample() {
    let p = crate::model::decode(include_str!("../examples/双层贯穿与间距.axisframe")).unwrap();
    let a = p.assembly.unwrap();
    let png = layout(&a).unwrap();
    let book = workbook(&a).unwrap();
    assert!(book.starts_with(b"PK"));
    assert_eq!(image::load_from_memory(&png).unwrap().width(), 1200);
    if let Some(dir) = std::env::var_os("AXISFRAME_SAMPLE_OUTPUT") {
        let path = std::path::PathBuf::from(dir);
        for (name, bytes) in [
            ("parts.png", png),
            ("parts.xlsx", book),
            ("board.glb", crate::scene::component_glb(&a.parts[0])),
        ] {
            std::fs::write(path.join(name), bytes).unwrap();
        }
    }
}

impl crate::Studio {
    pub fn export_menu(&mut self, ui: &mut eframe::egui::Ui) {
        ui.menu_button(tr!("导出清单", "Export"), |ui| {
            crate::ui::menu_panel(ui, 188.);
            if ui.button(tr!("零件清单  CSV", "Parts list  CSV")).clicked() {
                ui.close();
                self.csv();
            }
            if let Some(a) = &self.project.assembly {
                for (name, ext) in [
                    (tr!("采购表格  Excel", "Procurement  Excel"), "xlsx"),
                    (tr!("零件排布图  PNG", "Parts layout  PNG"), "png"),
                ] {
                    if ui
                        .add_enabled(!a.parts.is_empty(), eframe::egui::Button::new(name))
                        .clicked()
                    {
                        ui.close();
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(name, &[ext])
                            .set_file_name(format!(
                                "{}-{}.{ext}",
                                self.project_name().unwrap_or("AxisFrame"),
                                name.split_whitespace().next().unwrap_or("Parts")
                            ))
                            .save_file()
                        {
                            let bytes = if ext == "xlsx" {
                                workbook(a).map_err(|e| e.to_string())
                            } else {
                                layout(a)
                            };
                            match bytes.and_then(|b| crate::model::atomic_bytes(&path, &b)) {
                                Ok(()) => {
                                    self.message = tr_format!("已导出 {name}", "Exported {name}")
                                }
                                Err(e) => self.error(e),
                            }
                            return;
                        }
                    }
                }
            }
        });
    }
}

#[cfg(test)]
#[test]
fn verify_saved_shelf_export() {
    let Some(input) = std::env::var_os("AXISFRAME_VERIFY_RACK") else {
        return;
    };
    let dir = std::path::PathBuf::from(std::env::var_os("AXISFRAME_SHELF_TEST").unwrap());
    let p = crate::model::decode(&std::fs::read_to_string(input).unwrap()).unwrap();
    let a = p.assembly.as_ref().unwrap();
    assert_eq!(a.parts.len(), 18);
    assert_eq!(a.links.len(), 20);
    assert!(a.clashes().is_empty());
    assert!(a.suggestions(|_| true).cuts.is_empty());
    let mut shifted = a.clone();
    let high = a
        .parts
        .iter()
        .find(|p| p.def().panel() && p.pos.y > 300.)
        .unwrap();
    let (_, _, stops) = a.level_refs(high.id, |_| true);
    assert_eq!(stops.len(), 4);
    shifted.set_level(high.id, 416., &stops).unwrap();
    assert!(shifted.clashes().is_empty());
    assert_eq!(shifted.links.len(), 20);
    std::fs::write(dir.join("saved.xlsx"), workbook(a).unwrap()).unwrap();
    std::fs::write(dir.join("saved.csv"), p.csv()).unwrap();
}
