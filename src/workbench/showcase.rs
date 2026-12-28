// The preview owns a visible snapshot, not a second editable project.
mod picture;
mod signature;
mod video;
use super::*;
use crate::ui::Palette;
use picture::FORMATS;
use shadcn_egui::{
    components::button::{Button as Btn, ButtonSize as Size, ButtonVariant as Variant},
    icons::lucide as ic,
};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(crate) struct Showcase {
    job: Option<std::sync::Arc<video::Job>>,
    scene: Project,
    limits: (V, V),
    floor_parts: Vec<(V, V)>,
    cam: Camera,
    natural: bool,
    spin: bool,
    turntable: bool,
    scroll_to_result: bool,
    format: usize,
    title_on: bool,
    title: String,
    dims: bool,
    scene_id: Option<Backdrop>,
    bg: Option<TextureHandle>,
    solid: Color32,
    last: Option<Result<PathBuf, String>>,
    immersive: bool,
}

impl Studio {
    pub(super) fn begin_preview(&mut self, ctx: &Context) {
        let Some(a) = self.project.assembly.as_ref() else {
            return;
        };
        let a = self.bench.visible(a);
        if a.parts.is_empty()
            || self.mcp.blocked()
            || self.library.has_dialog()
            || self.bench.block_keys()
        {
            return;
        }
        let b = &self.bench;
        let scene_id = b.active_backdrop();
        let bg = if let Some(id) = scene_id {
            Some(
                b.room
                    .as_ref()
                    .filter(|(s, _)| *s == id)
                    .map_or_else(|| id.load(ctx, false), |(_, tex)| tex.clone()),
            )
        } else if b.room_bg {
            b.photo.clone()
        } else {
            None
        };
        // Compute mesh bounds once per snapshot, including for assemblies larger
        // than the shared geometry cache. Only the feet need contact shadows.
        let mut floor_parts: Vec<_> = a.parts.iter().map(Part::world_bounds).collect();
        let limits = floor_parts
            .iter()
            .copied()
            .reduce(|(lo, hi), (min, max)| (lo.min(min), hi.max(max)))
            .unwrap();
        floor_parts.retain(|(min, _)| min.y - limits.0.y <= 0.5);
        self.showcase = Some(Showcase {
            job: None,
            limits,
            floor_parts,
            scene: Project::free(a),
            cam: Camera {
                yaw: 0.47,
                tilt: 0.235,
                ..Default::default()
            },
            natural: b.natural,
            spin: false,
            turntable: false,
            scroll_to_result: false,
            format: 0,
            title_on: false,
            title: self
                .project_name()
                .unwrap_or(tr!("我的设计", "My design"))
                .chars()
                .take(18)
                .collect(),
            dims: false,
            bg,
            scene_id,
            solid: b.display.background,
            last: None,
            immersive: false,
        });
        Popup::close_all(ctx);
        ctx.request_repaint();
    }

    pub(crate) fn show_preview(&mut self, root: &mut Ui) {
        let mut state = self.showcase.take().unwrap();
        let ctx = root.ctx().clone();
        let colors = Palette::of(root);
        let mut exit = false;
        let mut export = None;
        if let Some(result) = state.job.as_ref().and_then(|j| j.poll()) {
            state.job = None;
            state.last = Some(result);
            state.scroll_to_result = true;
        }
        let busy = state.job.is_some();
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if escape && state.immersive {
            state.immersive = false;
        } else if escape && !busy {
            exit = true;
        }
        if !state.immersive {
            Panel::top("showcase-header")
                .exact_size(62.)
                .frame(
                    Frame::new()
                        .fill(colors.panel)
                        .inner_margin(Margin::symmetric(17, 0)),
                )
                .show_inside(root, |ui| {
                    ui.horizontal_centered(|ui| {
                        docks::mark(ui, &self.bench.logo);
                        ui.add_space(12.);
                        ui.separator();
                        ui.add_space(8.);
                        ui.label(
                            RichText::new(tr!("场景预览", "Scene preview"))
                                .strong()
                                .size(15.),
                        );
                        ui.label(
                            RichText::new(tr!("只读", "Read only"))
                                .color(colors.accent)
                                .size(12.),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let button = ui.add_enabled(
                                !busy,
                                Button::new(
                                    RichText::new(tr!("导出", "Export")).color(INK).strong(),
                                )
                                .fill(GREEN)
                                .min_size(vec2(94., 35.))
                                .corner_radius(8),
                            );
                            if state.spin {
                                Popup::menu(&button)
                                    .align(RectAlign::BOTTOM_END)
                                    .gap(6.)
                                    .show(|ui| {
                                        crate::ui::menu_panel(ui, 188.);
                                        for (movie, label) in [
                                            (false, tr!("导出图片", "Export image")),
                                            (true, tr!("导出循环视频", "Export loop video")),
                                        ] {
                                            let suffix = if movie { "MP4" } else { "PNG" };
                                            if ui
                                                .add_sized(
                                                    [182., 34.],
                                                    Button::new(label).shortcut_text(suffix),
                                                )
                                                .clicked()
                                            {
                                                export = Some(movie);
                                                ui.close();
                                            }
                                        }
                                        small(
                                            ui,
                                            tr!(
                                                "视频 20 秒 · 30 帧/秒 · 一整圈",
                                                "Video · 20 s · 30 fps · 360°"
                                            ),
                                        );
                                    });
                            } else if button.clicked() {
                                export = Some(false);
                            }
                            exit |= ui
                                .add_enabled(
                                    !busy,
                                    Btn::new(tr!("退出预览", "Exit preview"))
                                        .variant(Variant::Outline)
                                        .size(Size::Sm)
                                        .icon(&ic::ARROW_LEFT),
                                )
                                .clicked();
                            let free = ui.available_rect_before_wrap();
                            ui.painter().with_clip_rect(free).text(
                                free.center(),
                                Align2::CENTER_CENTER,
                                self.project_name().unwrap_or(tr!("未命名工程", "Untitled")),
                                FontId::proportional(13.),
                                colors.muted,
                            );
                        });
                    });
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        ui.max_rect().bottom(),
                        Stroke::new(1., colors.line),
                    );
                });
            Panel::right("showcase-options")
                .resizable(false)
                .exact_size(296.)
                .frame(
                    Frame::new()
                        .fill(colors.panel)
                        .inner_margin(Margin::symmetric(18, 16)),
                )
                .show_inside(root, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| state.options(ui, &mut self.bench));
                });
        }
        let output = export.and_then(|movie| choose_directory(&ctx).map(|dir| (movie, dir)));
        if let Some((true, dir)) = &output {
            state.last = None;
            state.scroll_to_result = true;
            match video::Job::start(state.clone(), self, &ctx, dir) {
                Ok(job) => state.job = Some(job),
                Err(e) => state.last = Some(Err(e)),
            }
        }
        CentralPanel::default()
            .frame(Frame::new().fill(colors.soft))
            .show_inside(root, |ui| {
                let area = ui.max_rect();
                let bar = area.center_bottom() - vec2(0., 34.);
                let stage =
                    Rect::from_min_max(area.min + vec2(22., 20.), area.max - vec2(22., 68.));
                let size = state.size();
                let rect =
                    Rect::from_center_size(stage.center(), size * (stage.size() / size).min_elem());
                Area::new(Id::new("showcase-bar"))
                    .pivot(Align2::CENTER_CENTER)
                    .fixed_pos(bar)
                    .movable(false)
                    .show(ui.ctx(), |ui| state.controls(ui));
                let response = ui
                    .interact(stage, Id::new("showcase-canvas"), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::Grab);
                state.navigate(&response, rect, self.bench.reverse_orbit);
                ui.painter().rect_filled(rect.expand(1.), 0, colors.line);
                state.draw(
                    self,
                    ui.painter(),
                    rect,
                    output
                        .as_ref()
                        .and_then(|(video, dir)| (!video).then_some(dir.as_path())),
                );
            });
        if !exit {
            self.showcase = Some(state)
        } else {
            ctx.request_repaint();
        }
    }
}

impl Showcase {
    fn reset(&mut self) {
        self.cam.zoom = 1.;
        self.turntable = false;
        self.cam.pan = Vec2::ZERO;
        self.spin = false;
    }
    fn zoom(&mut self, f: f32, origin: Vec2) {
        let z = (self.cam.zoom * f).clamp(0.15, 8.);
        self.cam.pan = origin + (self.cam.pan - origin) * (z / self.cam.zoom);
        self.cam.zoom = z;
        self.spin = false;
    }
    fn navigate(&mut self, response: &Response, frame: Rect, reverse: bool) {
        let ctx = &response.ctx;
        if response.double_clicked() {
            self.reset();
        }
        if response.dragged() {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            self.spin = false;
            if response.dragged_by(PointerButton::Primary) {
                self.cam = self.cam.orbit(response.drag_delta(), reverse);
            } else {
                self.cam.pan += response.drag_delta() / frame.size();
            }
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.cam.align_near_axis();
        }
        if response.hovered() {
            let factor = ctx.input(|i| (i.smooth_scroll_delta.y * 0.003).exp() * i.zoom_delta());
            if (factor - 1.).abs() > 1e-5 {
                let pos = response.hover_pos().unwrap_or(frame.center());
                let center = self.view().project((self.limits.0 + self.limits.1) * 0.5);
                let offset = center.to_vec2() / self.size() - Vec2::splat(0.5) - self.cam.pan;
                self.zoom(factor, (pos - frame.center()) / frame.size() - offset);
            }
        }
        if self.spin {
            self.cam.yaw = (self.cam.yaw
                + ctx.input(|i| i.stable_dt.min(0.1)) * std::f32::consts::TAU
                    / video::SECONDS as f32)
                % std::f32::consts::TAU;
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
    fn controls(&mut self, ui: &mut Ui) {
        let colors = Palette::of(ui);
        Frame::new()
            .fill(colors.panel)
            .stroke(Stroke::new(1., colors.line))
            .corner_radius(12)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("−").clicked() {
                        self.zoom(1. / 1.2, Vec2::ZERO);
                    }
                    ui.label(format!("{:.0}%", self.cam.zoom * 100.));
                    if ui.button("＋").clicked() {
                        self.zoom(1.2, Vec2::ZERO);
                    }
                    ui.separator();
                    if ui.button(tr!("适配画面", "Fit")).clicked() {
                        self.reset();
                    }
                    let spin = if self.spin {
                        tr!("暂停旋转", "Pause")
                    } else {
                        tr!("自动旋转", "Auto rotate")
                    };
                    if ui.add(Button::new(spin).selected(self.spin)).clicked() {
                        self.spin = !self.spin;
                        self.turntable = true;
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            self.job.is_none(),
                            Button::new(if self.immersive {
                                tr!("显示面板", "Show panel")
                            } else {
                                tr!("隐藏面板", "Hide panel")
                            }),
                        )
                        .clicked()
                    {
                        self.immersive = !self.immersive;
                    }
                });
            });
    }
    fn options(&mut self, ui: &mut Ui, b: &mut Bench) {
        let colors = Palette::of(ui);
        let heading = |ui: &mut Ui, label: &str| {
            ui.label(RichText::new(label).strong().size(14.));
            ui.add_space(3.);
        };
        let sep = |ui: &mut Ui| {
            ui.add_space(6.);
            ui.separator();
            ui.add_space(6.);
        };
        if std::mem::take(&mut self.scroll_to_result) {
            ui.scroll_to_cursor(Some(Align::TOP));
        }
        if let Some(job) = &self.job {
            job.status(ui);
            sep(ui);
        }
        if let Some(last) = &self.last {
            match last {
                Ok(path) => {
                    let video = path.extension().is_some_and(|ext| ext == "mp4");
                    ui.label(
                        RichText::new(if video {
                            tr!("视频已保存", "Video saved")
                        } else {
                            tr!("图片已保存", "Image saved")
                        })
                        .strong()
                        .color(colors.accent),
                    );
                    ui.label(
                        RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .size(12.)
                            .color(colors.muted),
                    )
                    .on_hover_text(path.display().to_string());
                    let mut error = None;
                    ui.horizontal(|ui| {
                        if ui.button(tr!("打开目录", "Open folder")).clicked()
                            && let Err(e) = reveal(path)
                        {
                            error = Some(e.to_string());
                        }
                        if !video && ui.button(tr!("复制图片", "Copy image")).clicked() {
                            match image::open(path) {
                                Ok(img) => {
                                    let rgba = img.into_rgba8();
                                    ui.ctx().copy_image(ColorImage::from_rgba_unmultiplied(
                                        [rgba.width() as usize, rgba.height() as usize],
                                        rgba.as_raw(),
                                    ));
                                }
                                Err(e) => error = Some(e.to_string()),
                            }
                        }
                    });
                    if let Some(err) = error {
                        self.last = Some(Err(err));
                    }
                }
                Err(e) => {
                    ui.colored_label(colors.danger, e);
                }
            }
            sep(ui);
        }
        heading(ui, tr!("场景背景", "Background"));
        if let Some(scene) = b.scene_tiles(ui, self.scene_id) {
            self.select(ui.ctx(), scene);
        }
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.scene_id == Some(Backdrop::Room), tr!("客厅", "Room"))
                .clicked()
            {
                self.select(ui.ctx(), Backdrop::Room);
            }
            if ui
                .selectable_label(self.bg.is_none(), tr!("纯色", "Solid"))
                .clicked()
            {
                self.bg = None;
                self.scene_id = None;
            }
            if b.photo.is_some()
                && ui
                    .selectable_label(
                        self.bg.is_some() && self.scene_id.is_none(),
                        tr!("照片", "Photo"),
                    )
                    .clicked()
            {
                self.scene_id = None;
                self.bg = b.photo.clone();
            }
            if self.bg.is_none() {
                color_picker::color_edit_button_srgba(
                    ui,
                    &mut self.solid,
                    color_picker::Alpha::Opaque,
                );
            }
        });
        sep(ui);
        heading(ui, tr!("画面比例", "Aspect ratio"));
        ui.horizontal(|ui| {
            for (i, (ratio, _)) in FORMATS.iter().enumerate() {
                if ui
                    .add(
                        Button::new(*ratio)
                            .selected(self.format == i)
                            .min_size(vec2(52., 30.)),
                    )
                    .clicked()
                {
                    self.format = i;
                    self.cam.zoom = 1.;
                    self.cam.pan = Vec2::ZERO;
                    self.turntable = self.spin;
                }
            }
        });
        let [w, h] = FORMATS[self.format].1;
        small(ui, format!("PNG   ·   {w} × {h} px"));
        if self.spin {
            let [w, h] = video::SIZES[self.format];
            small(ui, format!("MP4   ·   {w} × {h} px   ·   20 s"));
        } else {
            small(
                ui,
                tr!(
                    "开启自动旋转可导出循环视频",
                    "Turn on auto rotate to export a loop"
                ),
            );
        }
        sep(ui);
        heading(ui, tr!("视角", "View"));
        ui.horizontal(|ui| {
            for (label, value) in [
                (tr!("自然透视", "Perspective"), true),
                (tr!("平行投影", "Parallel"), false),
            ] {
                if ui
                    .add_sized(
                        [ui.available_width().min(122.), 30.],
                        Button::new(label).selected(self.natural == value),
                    )
                    .clicked()
                {
                    self.natural = value;
                }
            }
        });
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            use std::f32::consts::FRAC_PI_2;
            for (label, (yaw, tilt), natural) in [
                (tr!("推荐", "Default"), (0.47, 0.235), true),
                (tr!("正面", "Front"), (0., 0.), false),
                (tr!("侧面", "Side"), (FRAC_PI_2, 0.), false),
                (tr!("俯视", "Top"), (0., FRAC_PI_2), false),
                (tr!("等轴测", "Iso"), Camera::ISO, false),
            ] {
                if ui
                    .add(Button::new(label).selected(self.cam.aligned(yaw, tilt)))
                    .clicked()
                {
                    self.natural = natural;
                    self.cam.yaw = yaw;
                    self.cam.tilt = tilt;
                    self.reset();
                }
            }
        });
        sep(ui);
        heading(ui, tr!("封面排版", "Cover"));
        docks::menu_switch(ui, tr!("显示标题", "Show title"), None, &mut self.title_on);
        if self.title_on {
            ui.add(
                TextEdit::singleline(&mut self.title)
                    .char_limit(18)
                    .desired_width(ui.available_width()),
            );
        }
        docks::menu_switch(
            ui,
            tr!("显示整体尺寸", "Show dimensions"),
            None,
            &mut self.dims,
        );
        if self.dims {
            small(ui, tr!("宽 × 深 × 高", "Width × depth × height"));
        }
        sep(ui);
        small(
            ui,
            tr!(
                "拖动旋转 · 右键平移 · 滚轮缩放",
                "Drag to orbit · Right-drag to pan · Scroll to zoom"
            ),
        );
        small(
            ui,
            tr!(
                "双击适配画面 · Esc 退出预览",
                "Double-click to fit · Esc to exit"
            ),
        );
    }
    fn select(&mut self, ctx: &Context, scene: Backdrop) {
        if self.scene_id != Some(scene) {
            self.scene_id = Some(scene);
            self.bg = Some(scene.load(ctx, false));
        }
    }
}
fn reveal(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()?;
    #[cfg(windows)]
    std::process::Command::new("explorer.exe")
        .arg(path.parent().unwrap_or(path))
        .spawn()?;
    #[cfg(not(any(windows, target_os = "macos")))]
    std::process::Command::new("xdg-open")
        .arg(path.parent().unwrap_or(path))
        .spawn()?;
    Ok(())
}

fn choose_directory(_ctx: &Context) -> Option<PathBuf> {
    #[cfg(test)]
    {
        _ctx.data(|d| d.get_temp::<PathBuf>(Id::new("preview-export-folder")))
    }
    #[cfg(not(test))]
    {
        rfd::FileDialog::new()
            .set_title(tr!("选择导出目录", "Choose export folder"))
            .pick_folder()
    }
}
