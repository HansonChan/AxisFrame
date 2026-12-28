use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

type Analysis = (Assembly, Report, [(V, V); 2]);
type Scan = (Assembly, Findings);
#[derive(Default)]
struct Findings {
    collisions: Vec<(u32, u32, Overlap)>,
    boards: std::collections::BTreeMap<u32, Vec<u32>>,
}
impl Findings {
    fn scan(a: &Assembly) -> Self {
        let mut result = Self::default();
        for (x, y, issue) in a.clashes() {
            if issue == Overlap::NeedsHole {
                result.boards.entry(x).or_default().push(y);
            } else {
                result.collisions.push((x, y, issue));
            }
        }
        result
    }
}
pub(super) struct DisplayOptions {
    pub background: Color32,
    pub exploded: f32,
    preview: bool,
    reference: Option<TextureHandle>,
    source: Option<std::sync::Arc<String>>,
    show_reference: bool,
    resize_axis: usize,
    target: f32,
    visible_only: bool,
    pub(super) check_open: bool,
    pub(super) revealing: Option<[u32; 2]>,
    scan: Option<Scan>,
    job: Option<std::sync::mpsc::Receiver<Scan>>,
    analysis: Option<Analysis>,
}
impl DisplayOptions {
    pub(super) fn exploding(&self) -> bool {
        self.preview || self.exploded > 0.
    }
    pub(super) fn restore(&mut self) {
        self.exploded = 0.;
        self.preview = false;
    }
}
impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            background: Color32::from_rgb(241, 243, 245),
            exploded: 0.,
            preview: false,
            reference: None,
            source: None,
            show_reference: false,
            resize_axis: 0,
            target: 0.,
            visible_only: true,
            check_open: false,
            revealing: None,
            scan: None,
            job: None,
            analysis: None,
        }
    }
}
pub(super) fn decode_reference(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 << 20);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| {
        tr!(
            "图片损坏或过大，请使用 8192 像素以内的 PNG、WebP 或 JPEG 文件",
            "Use a valid PNG, WebP or JPEG up to 8192 pixels"
        )
    })?;
    Ok(img.thumbnail(1800, 1800).into_rgba8())
}
fn read_reference(path: &std::path::Path) -> Result<String, String> {
    if path.metadata().map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err(tr!("图片超过 32 MB", "Image exceeds 32 MB").into());
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let img = decode_reference(&data)?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let encoded = STANDARD.encode(if data.len() <= out.get_ref().len() {
        &data
    } else {
        out.get_ref()
    });
    if encoded.len() > 6 * 1024 * 1024 {
        return Err(tr!(
            "图片压缩后仍过大，请选择更小的图片",
            "Choose a smaller image"
        )
        .into());
    }
    Ok(encoded)
}
impl Bench {
    pub(crate) fn embed_reference(
        &mut self,
        a: &mut Assembly,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let data = read_reference(path)?;
        a.reference = Some(std::sync::Arc::new(data));
        self.display.show_reference = true;
        self.tip = tr!("参考图已嵌入工程", "Reference embedded").into();
        Ok(())
    }
    pub(super) fn display_menu(&mut self, ui: &mut Ui, a: &mut Assembly) {
        use shadcn_egui::icons::lucide as ic;
        crate::ui::menu_panel(ui, 232.);
        ui.set_width(232.);
        let c = crate::ui::Palette::of(ui);
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
        ui.painter().text(
            head.left_center() + vec2(9., 0.),
            Align2::LEFT_CENTER,
            tr!("画布背景", "Background"),
            FontId::proportional(11.5),
            c.muted,
        );
        let presets = [
            (
                if ui.visuals().dark_mode {
                    tr!("默认", "Auto")
                } else {
                    tr!("浅灰", "Gray")
                },
                Color32::from_rgb(241, 243, 245),
            ),
            (tr!("白", "White"), WHITE),
            (tr!("深灰", "Dark"), Color32::from_gray(56)),
        ];
        let custom = !presets
            .iter()
            .any(|(_, color)| *color == self.display.background);
        let picker = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for (label, color) in presets {
                    let selected = !self.room_bg && self.display.background == color;
                    if swatch(
                        ui,
                        label,
                        Some(crate::ui::Palette::canvas_color(ui, color)),
                        selected,
                    )
                    .clicked()
                    {
                        self.room_bg = false;
                        self.photo_active = false;
                        self.display.background = color;
                    }
                }
                swatch(
                    ui,
                    tr!("自定", "Custom"),
                    custom.then_some(self.display.background),
                    custom && !self.room_bg,
                )
            })
            .inner;
        containers::menu::SubMenu::new().show(ui, &picker, |ui| {
            let mut shown = crate::ui::Palette::canvas_color(ui, self.display.background);
            if color_picker::color_picker_color32(ui, &mut shown, color_picker::Alpha::Opaque) {
                self.display.background = shown;
                self.room_bg = false;
                self.photo_active = false;
            }
        });
        ui.add_space(3.);
        let room = self.active_backdrop() == Some(Backdrop::Room);
        if view_row(ui, &ic::SOFA, tr!("客厅背景", "Room"), room, None) {
            if room {
                self.room_bg = false;
            } else {
                self.select_backdrop(Backdrop::Room);
            }
        }
        self.scene_picker(ui);
        ui.separator();
        docks::menu_switch(
            ui,
            tr!("显示间距", "Show gaps"),
            Some(&ic::RULER),
            &mut self.show_gaps,
        );
        let id = ui.make_persistent_id("split-preview");
        let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if view_row(
            ui,
            &ic::BOXES,
            tr!("拆开预览", "Preview separated parts"),
            self.display.exploding(),
            Some(open),
        ) {
            open = !open;
            ui.data_mut(|d| d.insert_temp(id, open));
        }
        if open {
            let old = self.display.exploded;
            let mut percent = old * 100.;
            if ui
                .add(
                    Slider::new(&mut percent, 0.0..=100.)
                        .suffix("%")
                        .fixed_decimals(0),
                )
                .changed()
            {
                self.display.preview = true;
                self.display.exploded = percent / 100.;
            }
            if ui.button(tr!("还原装配", "Reset view")).clicked() {
                self.display.restore();
            }
            if old != self.display.exploded {
                self.fit(a);
            }
        }
        ui.separator();
        if view_row(
            ui,
            &ic::IMAGE,
            tr!("选择参考图…", "Choose reference…"),
            false,
            None,
        ) {
            ui.close();
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(tr!("图片", "Image"), &["png", "webp", "jpeg", "jpg"])
                .pick_file()
                && let Err(e) = self.embed_reference(a, &path)
            {
                self.tip = e;
            }
        }
        if a.reference.is_some() {
            if view_row(
                ui,
                &ic::EYE,
                tr!("显示参考图", "Show reference"),
                self.display.show_reference,
                None,
            ) {
                self.display.show_reference ^= true;
            }
            if view_row(
                ui,
                &ic::TRASH_2,
                tr!("移除参考图", "Remove reference"),
                false,
                None,
            ) {
                a.reference = None;
            }
        }
    }
    pub(super) fn reference_window(&mut self, ctx: &Context, a: &Assembly) {
        if self.display.source != a.reference {
            self.display.source = a.reference.clone();
            self.display.reference = None;
            if let Some(source) = &a.reference {
                match STANDARD
                    .decode(source.as_str())
                    .map_err(|_| tr!("无效的内嵌参考图", "Invalid reference image").into())
                    .and_then(|bytes| decode_reference(&bytes))
                {
                    Ok(img) => {
                        self.display.reference = Some(texture(ctx, img, "reference"));
                        self.display.show_reference = true;
                    }
                    Err(e) => self.tip = e,
                }
            }
        }

        if let Some(tex) = &self.display.reference {
            Window::new(tr!("参考图", "Reference"))
                .frame(dialog::frame(ctx.global_style().visuals.dark_mode).inner_margin(12))
                .default_size(vec2(320., 280.))
                .open(&mut self.display.show_reference)
                .resizable(true)
                .show(ctx, |ui| {
                    let size = ui.available_size();
                    ui.add(egui_image(tex, size));
                });
        }
    }
    pub(super) fn displayed(&self, a: &Assembly) -> Assembly {
        let mut scene = self.visible(a);
        if self.display.exploding() {
            let (min, max) = scene.bounds();
            let mid = (max + min) * 0.5;
            for p in &mut scene.parts {
                let delta = p.pos + p.q() * p.bounds().0 - mid;
                p.pos +=
                    delta.normalize_or_zero() * self.display.exploded * (max - min).length() * 0.32;
            }
        }
        scene
    }
    pub(super) fn check_overlap(&mut self, a: &Assembly) {
        self.display.check_open = true;
        if self.display.job.is_some() {
            return;
        }
        self.display.scan = None;
        let (tx, rx) = std::sync::mpsc::channel();
        self.display.job = Some(rx);
        let snapshot = a.clone();
        std::thread::spawn(move || {
            let result = Findings::scan(&snapshot);
            let _ = tx.send((snapshot, result));
        });
    }

    pub(super) fn overlap_dialog(&mut self, ctx: &Context, a: &Assembly, cam: &mut Camera) {
        if self.display.revealing.is_some_and(|ids| self.pick != ids) {
            self.display.revealing = None;
        }
        if !self.display.check_open {
            return;
        }
        if let Some(job) = &self.display.job {
            match job.try_recv() {
                Ok((checked, pairs)) => {
                    self.display.job = None;
                    if &checked == a {
                        self.display.scan = Some((checked, pairs));
                    } else {
                        self.check_overlap(a);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50))
                }
                Err(_) => self.display.job = None,
            }
        }
        let mut locate = None;
        let mut preview = None;
        let mut retry = false;
        let response=Dialog::Check.show(ctx,tr!("检查零件重叠","Check for overlaps"),Footer::Close,|ui|{
            let total=a.parts.len();
            if total<2 {
                ui.label(tr!("至少放入两个零件后，才能检查它们是否重叠。","Add at least two parts to check for overlaps."));
                return;
            }
            if self.display.job.is_some() {
                ui.horizontal(|ui|{ui.spinner();ui.label(tr_format!("正在检查 {total} 个零件…","Checking {total} parts…"));});
                return;
            }
            let Some((checked,report))=&self.display.scan else{
                ui.label(tr!("检查未完成，工程没有改动。","Check interrupted. Your project is unchanged."));
                retry=button(ui,tr!("重新检查","Try again"),false).clicked();
                return;
            };
            if checked!=a {retry=true;return;}
            let colors=crate::ui::Palette::of(ui);
            let hidden=a.parts.iter().filter(|p| !self.shown(p)).count();
            let scope=if hidden>0 {tr_format!("已检查 {total} 个零件，包含 {hidden} 个当前不可见的零件。","Checked {total} parts, including {hidden} out of view.")}
            else {tr_format!("已检查全部 {total} 个零件。","Checked all {total} parts.")};
            let pairs=&report.collisions;
            let count=pairs.len();
            let holes:usize=report.boards.values().map(Vec::len).sum();
            if count==0{
                ui.label(RichText::new(tr!("没有发现零件重叠","No overlaps found")).strong().color(colors.accent));
            }else{
                dialog::warning(ui,tr_format!("发现 {count} 组零件可能重叠","{count} possible overlaps"));
            }
            small(ui,scope);
            if holes>0{
                let boards=report.boards.len();
                ui.separator();
                ui.strong(tr_format!("{boards} 块板需要打孔，共 {holes} 处","{holes} holes needed on {boards} boards"));
                small(ui,tr!("光轴穿过板材的位置单独列出。预览后点「应用打孔」才会修改工程。","Shaft crossings are listed separately. Preview and apply to drill."));
                let height=if count==0 {0.4}else{0.14};
                ScrollArea::vertical().id_salt("drill-results").max_height((ctx.content_rect().height()*height).min(290.)).show(ui,|ui|{
                    for (&id,shafts) in &report.boards {
                        let Some(board)=a.get(id) else{continue;};
                        let n=shafts.len();
                        ui.push_id(id,|ui|ui.horizontal_wrapped(|ui|{
                            ui.strong(board.label());
                            ui.label(tr_format!("{n} 个孔","{n} holes"));
                            if board.hidden || shafts.iter().any(|&i|a.get(i).is_some_and(|p|!self.shown(p))){
                                small(ui,tr!("含不可见零件","Includes hidden parts"));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                if board.locked{small(ui,tr!("请先解锁板材","Unlock the board first"));}
                                else if button(ui,tr!("预览打孔","Preview holes"),true).clicked(){preview=Some((id,shafts.clone()));}
                                if button(ui,tr!("查看位置","Show"),false).clicked(){locate=Some([id,shafts[0]]);}
                            });
                        }));
                    }
                });
                if count==0{return;}
            }else if count==0{
                ui.label(tr!("目前无需调整。","No changes needed."));
                return;
            }
            ui.separator();
            ui.strong(tr!("需要检查的零件","Parts to check"));
            small(ui,tr!("点「查看位置」放大检查。若光轴碰到孔壁，请检查孔径、深度和位置。","Choose Show to inspect. Check alignment, diameter and depth where a shaft hits the wall."));
            // Keep the virtual row height identical to its allocated rectangle
            // so long reports scroll to the last pair without skipping entries.
            const ROW:f32=68.;
            ScrollArea::vertical().id_salt("overlap-results").max_height((ctx.content_rect().height()*if holes>0{0.25}else{0.43}).min(374.)).show_rows(ui,ROW,pairs.len(),|ui,rows|{
                for i in rows {
                    let (x,y,issue)=pairs[i];
                    let (Some(left),Some(right))=(a.get(x),a.get(y)) else {continue;};
                    let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),ROW),Sense::hover());
                    ui.painter().text(r.left_center()+vec2(17.,0.),Align2::CENTER_CENTER,i+1,FontId::proportional(12.),colors.muted);
                    for (p,dy) in [(left,-20.),(right,1.)]{
                        let at=r.left_center()+vec2(40.,dy);
                        ui.painter().text(at,Align2::LEFT_CENTER,p.label(),FontId::proportional(12.),colors.muted);
                        let name=if self.shown(p) {p.title().to_owned()}else{tr_format!("已隐藏 · {}","Hidden · {}",p.title())};
                        let mut job=text::LayoutJob::simple_singleline(name,FontId::proportional(13.),colors.ink);
                        job.wrap=text::TextWrapping::truncate_at_width(r.width()-205.);
                        let galley=ui.painter().layout_job(job);
                        ui.painter().galley(at+vec2(64.,-galley.size().y/2.),galley,colors.ink);
                    }
                    let hint=if issue==Overlap::CheckHole{tr!("检查光轴位置、孔径和孔深","Check shaft alignment and hole size")}else{tr!("移开其中一件或调整尺寸","Move or resize one part")};
                    ui.painter().text(r.left_center()+vec2(40.,22.),Align2::LEFT_CENTER,hint,FontId::proportional(11.5),colors.muted);
                    ui.scope_builder(UiBuilder::new().id_salt((x,y)).max_rect(r).layout(Layout::right_to_left(Align::Center)),|ui|{
                        if button(ui,tr!("查看位置","Show"),false).clicked(){locate=Some([x,y]);}
                    });
                    ui.painter().hline(r.x_range(),r.bottom()+3.,Stroke::new(1.,colors.line));
                }
            });
            small(ui,tr!("调整后，再点顶部的「检查零件重叠」。","Check again from the top bar after making changes."));
        });
        if let Some((id, shafts)) = preview
            && let Some(board) = a.get(id).filter(|p| p.can_drill())
        {
            self.display.check_open = false;
            self.display.restore();
            self.edit.drill = Some(super::drill::Drill::from_report(board, &shafts, a));
            self.pick = vec![id];
            self.activate = Some(Pane::Tree);
            ctx.request_repaint();
        } else if let Some(pair) = locate {
            self.display.check_open = false;
            self.display.restore();
            self.edit.tool = Tool::Move;
            self.edit.box_mode = false;
            self.pick = pair.to_vec();
            self.display.revealing = Some(pair);
            self.tree_query.clear();
            self.activate = Some(Pane::Tree);
            cam.pan = Vec2::ZERO;
            cam.zoom = 1.;
            self.focus_selection(a);
            self.tip = tr!(
                "已放大这两个零件 · 拖动空白处旋转查看 · Esc 取消选择",
                "Showing both parts · Drag to orbit · Esc to deselect"
            )
            .into();
        } else if response == Answer::Cancel {
            self.display.check_open = false;
        } else if retry {
            self.check_overlap(a);
            ctx.request_repaint();
        }
    }

    pub(super) fn analysis(&mut self, ui: &mut Ui, a: &mut Assembly) {
        if a.parts.is_empty() {
            ui.label(tr!(
                "从组件库拖入第一个零件",
                "Drag a part from the library"
            ));
            return;
        }
        if self
            .display
            .analysis
            .as_ref()
            .is_none_or(|(old, _, _)| old != a)
        {
            self.display.analysis =
                Some((a.clone(), a.report(), [a.extents(false), a.extents(true)]));
        }
        let (_, report, sizes) = self.display.analysis.as_ref().unwrap();
        let report = report.clone();
        let (lo, hi) = sizes[usize::from(self.display.visible_only)];
        let stale = a.stale_count();
        if stale > 0
            && ui
                .button(tr_format!("尝试修复 {stale} 处连接", "Re-solve · {stale}"))
                .on_hover_text(tr!(
                    "按记录顺序逐个尝试。保留冲突项，可一次撤销。",
                    "Try recorded order. Leave conflicts pending. Undo in one step."
                ))
                .clicked()
        {
            let remaining = a.resolve_pending();
            self.tip = tr_format!(
                "已修复 {} 处连接，还有 {remaining} 处需要检查",
                "Restored {}, {remaining} pending",
                stale - remaining
            );
            ui.ctx().request_repaint();
            return;
        }
        let size = hi - lo;
        ui.strong(tr_format!(
            "{} 件　预估 {:.2} kg",
            "{} parts   ~{:.2} kg",
            a.parts.len(),
            report.mass
        ));
        small(
            ui,
            tr_format!(
                "宽 {}  高 {}  深 {} mm",
                "W {}  H {}  D {} mm",
                precision::mm_text(size.x),
                precision::mm_text(size.y),
                precision::mm_text(size.z)
            ),
        );
        ui.collapsing(tr!("整个工程的尺寸", "Whole project size"), |ui| {
            if ui
                .checkbox(
                    &mut self.display.visible_only,
                    tr!("仅显示可见零件", "Exclude hidden parts"),
                )
                .changed()
            {
                self.display.target = 0.;
            }

            ui.horizontal(|ui| {
                for (i, label) in [tr!("宽", "W"), tr!("高", "H"), tr!("深", "D")]
                    .iter()
                    .enumerate()
                {
                    if ui
                        .selectable_value(&mut self.display.resize_axis, i, *label)
                        .changed()
                    {
                        self.display.target = size[i];
                    }
                }
            });
            if self.display.target == 0. {
                self.display.target = size[self.display.resize_axis];
            }
            ui.horizontal(|ui| {
                ui.add(
                    precision::size_input(&mut self.display.target,1.,60000.," mm"),
                );
                if ui.button(tr!("只改一个方向", "One axis")).clicked() {
                    self.tip = match a.resize_axis(
                        self.display.resize_axis,
                        self.display.target,
                        self.display.visible_only,
                    ) {
                        Ok(()) => {
                            self.fit(a);
                            tr!("已按选定轴调整", "Resized along selected axis").into()
                        }
                        Err(e) => e.into(),
                    };
                }
                if ui
                    .add_enabled(
                        !self.display.visible_only,
                        Button::new(tr!("按比例调整", "Resize")),
                    )
                    .clicked()
                {
                    self.tip = match a.resize_all(self.display.resize_axis, self.display.target) {
                        Ok(()) => {
                            self.fit(a);
                            tr!("已调整整体尺寸", "Assembly resized").into()
                        }
                        Err(e) => e.into(),
                    };
                }
            });
            small(
                ui,
                tr!(
                    "底面中心固定，保留连接件尺寸、轴径、板厚和孔边距。按比例调整包含隐藏件。",
                    "Keep hardware, shaft diameters, panel thickness and hole offsets. Proportional resize includes hidden parts."
                ),
            );
        });
        ui.collapsing(tr!("重心与支撑","Balance and supports"),|ui|{
            let [metal,wood,acrylic]=report.materials;
            ui.label(tr_format!("金属 {metal:.2} · 木板 {wood:.2} · 亚克力 {acrylic:.2} kg","Metal {metal:.2} · Wood {wood:.2} · Acrylic {acrylic:.2} kg"));
            ui.label(if report.disconnected{tr!("有未连接的独立部件","Disconnected components")}else{tr!("所有零件已连在一起","Connected assembly")});
            if !report.deficient.is_empty(){ui.label(tr_format!("支撑少于两处 · {}","Fewer than two supports · {}",report.deficient.join("、")));}
            let c=report.center;
            ui.label(tr_format!("重心 XYZ  ·  {:.1} / {:.1} / {:.1} mm","Center XYZ  ·  {:.1} / {:.1} / {:.1} mm",c.x,c.y,c.z));
            ui.label(match report.margin{
                Some(m) if m>0.=>tr_format!("重心落在支撑范围内 · 距边缘 {m:.1} mm","Inside base · {m:.1} mm margin"),
                Some(m)=>tr_format!("可能翻倒 · 超出 {:.1} mm","Tipping risk · {:.1} mm outside",-m),
                None=>tr!("支撑点不足，无法判断","Insufficient contact points").into(),
            });
            if report.unsupported.is_empty(){ui.label(tr!("所有零件都有支撑","All parts have a support path"));}else{ui.label(tr_format!("未找到支撑的零件 · {}","No support path · {}",report.unsupported.join("、")));}
            if !report.approximated.is_empty(){ui.label(tr_format!("按外形估算重量 · {}","Weight estimated from outer dimensionss · {}",report.approximated.join(", ")));}
            ui.collapsing(tr!("各落地零件分担的重量","Self-weight by support"),|ui|{for (label,load) in &report.reactions{ui.label(format!("{label}   {load:.2} N"));}});
            small(ui,tr!("按零件接触和连接情况估算，包含隐藏零件，只计算架子本身的重量。不能作为承重依据。","Self-weight shared across shortest support paths, including hidden parts. Excludes external loads. No load rating."));
        });
    }
}
fn egui_image(tex: &TextureHandle, size: Vec2) -> Image<'_> {
    Image::new(tex)
        .fit_to_exact_size(tex.size_vec2() * (size / tex.size_vec2()).min_elem().max(0.01))
}

fn swatch(ui: &mut Ui, label: &str, color: Option<Color32>, active: bool) -> Response {
    let c = crate::ui::Palette::of(ui);
    let (r, response) = ui.allocate_exact_size(vec2(55., 54.), Sense::click());
    let p = ui.painter();
    if active || response.hovered() {
        p.rect_filled(r, 6, if active { c.tint } else { c.soft });
    }
    let sample = Rect::from_center_size(r.center_top() + vec2(0., 17.), vec2(36., 20.));
    if let Some(color) = color {
        p.rect_filled(sample, 5, color);
        p.rect_stroke(
            sample,
            5,
            Stroke::new(1., c.swatch_border),
            StrokeKind::Inside,
        );
        if active {
            docks::icon(
                p,
                sample.center(),
                &shadcn_egui::icons::lucide::CHECK,
                14.,
                if color.intensity() > 0.5 {
                    Color32::BLACK
                } else {
                    WHITE
                },
            );
        }
    } else {
        for (x, rgb) in [
            (-9., [255, 146, 108]),
            (0., [139, 212, 133]),
            (9., [118, 160, 247]),
        ] {
            p.circle_filled(
                sample.center() + vec2(x, 0.),
                7.,
                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            );
        }
    }
    p.text(
        r.center_bottom() - vec2(0., 14.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        if active { c.accent } else { c.ink },
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}
fn view_row(
    ui: &mut Ui,
    i: &shadcn_egui::Icon,
    label: &str,
    active: bool,
    expanded: Option<bool>,
) -> bool {
    use shadcn_egui::icons::lucide as ic;
    let c = crate::ui::Palette::of(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    let p = ui.painter();
    if resp.hovered() || active {
        p.rect_filled(r, 6, if active { c.tint } else { c.soft });
    }
    let ink = if active { c.accent } else { c.ink };
    docks::icon(p, r.left_center() + vec2(17., 0.), i, 16., ink);
    p.text(
        r.left_center() + vec2(35., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        ink,
    );
    if expanded.is_some() || active {
        let mark = match expanded {
            Some(true) => &ic::CHEVRON_DOWN,
            Some(false) => &ic::CHEVRON_RIGHT,
            None => &ic::CHECK,
        };
        docks::icon(p, r.right_center() - vec2(17., 0.), mark, 15., ink);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
