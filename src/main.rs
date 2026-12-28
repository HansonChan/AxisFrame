#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[macro_use]
mod language;
mod artwork;
mod assembly;
mod brand;
mod dialog;
mod export;
#[cfg(target_os = "macos")]
mod finder;
mod gesture;
mod workbench;
use gesture::Gesture;
mod gpu;
mod model;
mod preferences;
mod projects;
mod scene;
mod ui;
mod updates;
use eframe::egui::*;
use model::*;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use scene::*;
use std::path::PathBuf;

struct Studio {
    showcase: Option<workbench::Showcase>,
    mcp: workbench::mcp::Service,
    updates: updates::Updates,
    session_dir: Option<PathBuf>,
    autosave_error: Option<String>,
    preferences: Option<preferences::Preferences>,
    english: bool,
    library: projects::Library,
    docks: Option<workbench::Docks>,
    bench: workbench::Bench,
    gpu: gpu::Renderer,
    project: Project,
    saved: Project,
    path: Option<PathBuf>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    pending: Option<Project>,
    selected: Option<usize>,
    cam: Camera,
    drag: Option<Gesture>,
    grid: bool,
    dims: bool,
    snap: bool,
    shelf_docks: Option<workbench::Docks>,
    message: String,
    capture: Option<PathBuf>,
    frame: u32,
}
fn confirm(text: &str) -> bool {
    let discard = tr!("放弃修改", "Discard changes");
    MessageDialog::new()
        .set_title(tr!("放弃未保存的修改？", "Discard unsaved changes?"))
        .set_description(text)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(MessageButtons::OkCancelCustom(
            tr!("继续编辑", "Keep editing").into(),
            discard.into(),
        ))
        .show()
        == MessageDialogResult::Custom(discard.into())
}
fn file_dialog() -> FileDialog {
    projects::project_dialog().add_filter("AxisFrame 2.0", &["axisframe"])
}
static SOURCE_HAN: shadcn_egui::FontFiles = shadcn_egui::FontFiles {
    name: "source-han-sans-cn",
    kind: shadcn_egui::FontKind::Sans,
    source: shadcn_egui::FontSource::Variable {
        data: include_bytes!("../assets/fonts/SourceHanSansCN-VF.ttf"),
        wght: 250.0..=900.0,
    },
    y_offset_factor: 0.,
    license: include_str!("../assets/fonts/SourceHanSans-LICENSE.txt"),
};
fn configure(ctx: &Context) {
    ctx.set_theme(ThemePreference::Light);
    shadcn_egui::Theme::vega()
        .fonts(&SOURCE_HAN, None)
        .apply(ctx);
    // egui rebuilds the font atlas when text options change, but shadcn-egui
    // caches glyph UVs across frames. Keep rasterization stable across themes.
    let text_options = Visuals::light().text_options;
    for theme in [Theme::Light, Theme::Dark] {
        let colors = ui::Palette::new(theme == Theme::Dark);
        ctx.set_visuals_of(
            theme,
            if theme == Theme::Light {
                Visuals::light()
            } else {
                Visuals::dark()
            },
        );
        ctx.style_mut_of(theme, |s| {
            s.visuals.text_options = text_options;
            s.visuals.override_text_color = Some(colors.ink);
            s.visuals.panel_fill = colors.panel;
            s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., colors.line);
            if theme == Theme::Dark {
                s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(88, 97, 106);
                s.visuals.widgets.inactive.fg_stroke = Stroke::new(1.5, colors.ink);
                s.visuals.widgets.hovered.bg_fill = colors.tint;
                s.visuals.widgets.hovered.fg_stroke.color = colors.accent;
            }
            s.visuals.widgets.inactive.weak_bg_fill = colors.soft;
            s.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
            s.visuals.widgets.hovered.weak_bg_fill = colors.tint;
            s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., colors.accent);
            s.visuals.selection.bg_fill = colors.tint;
            s.spacing.item_spacing = vec2(6., 6.);
            s.spacing.interact_size.y = 28.;
            s.spacing.button_padding = vec2(9., 5.);
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(13.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(13.));
        });
    }
}
impl Studio {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure(&cc.egui_ctx);
        let rs = cc.wgpu_render_state.clone().unwrap();
        eprintln!("AxisFrame • {:?}", rs.adapter.get_info());
        let demo = Project::free(assembly::Assembly::demo());
        let mut app = Self {
            showcase: None,
            updates: Default::default(),
            session_dir: None,
            mcp: Default::default(),
            autosave_error: None,
            preferences: None,
            docks: None,
            english: std::env::var_os("AXISFRAME_CAPTURE").is_some()
                && std::env::var("AXISFRAME_CAPTURE_VIEW").is_ok_and(|v| v == "english"),
            library: Default::default(),
            bench: workbench::Bench::new(&cc.egui_ctx),
            gpu: gpu::Renderer::new(rs),
            project: demo.clone(),
            saved: demo,
            path: None,
            undo: vec![],
            redo: vec![],
            pending: None,
            selected: None,
            cam: Camera::default(),
            drag: None,
            grid: true,
            dims: true,
            snap: true,
            shelf_docks: None,
            message: tr!("就绪", "Ready").into(),
            capture: std::env::var_os("AXISFRAME_CAPTURE").map(Into::into),
            frame: 0,
        };
        language::set(app.english);
        if !cfg!(test) && app.capture.is_none() {
            match projects::folder("") {
                Ok(dir) => {
                    app.restore_preferences(&cc.egui_ctx, dir.join("Appearance.json"));
                    app.session_dir = Some(dir);
                }
                Err(error) => app.autosave_error = Some(error),
            }
        }
        #[cfg(target_os = "macos")]
        finder::attach(&cc.egui_ctx);
        let startup = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|v| v.is_file());
        #[cfg(target_os = "macos")]
        let startup = finder::take().or(startup);
        if let Some(path) = startup {
            app.load(path);
        } else {
            app.resume();
        }
        if app.capture.is_some()
            && let Ok(view) = std::env::var("AXISFRAME_CAPTURE_VIEW")
            && let Some(a) = &app.project.assembly
        {
            app.bench.capture_view(a, &view);
            if view == "dark" {
                cc.egui_ctx.set_theme(ThemePreference::Dark);
            }
        }
        if !cfg!(test) && app.capture.is_none() {
            app.mcp.init(app.session_dir.as_deref(), &cc.egui_ctx);
        }
        app
    }
    fn clear_ok(&self) -> bool {
        self.project == self.saved
            || confirm(tr!(
                "继续编辑可返回工程保存，放弃后最近的修改会丢失。",
                "Keep editing to return to the project and save your work."
            ))
    }
    fn replace(&mut self, p: Project, path: Option<PathBuf>) {
        self.set_project(p, path);
        self.recovery();
    }
    fn set_project(&mut self, p: Project, path: Option<PathBuf>) {
        if self.session_dir.is_some() {
            self.autosave_error = None;
        }
        // Legacy shelves are input templates. Never autosave the expanded parts over their source.
        let (p, path) = if p.assembly.is_none() {
            match p.as_assembly() {
                Ok(parts) => (parts, None),
                Err(e) => {
                    self.error(e);
                    return;
                }
            }
        } else {
            (p, path)
        };
        self.library = Default::default();
        self.bench.reset(&p);
        self.project = p.clone();
        self.saved = p;
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.pending = None;
        self.cam = Camera::default();
        self.selected = None;
        self.drag = None;
        self.message = tr!("就绪", "Ready").into();
    }
    fn dropped(&mut self, path: PathBuf) {
        if self.bench.block_keys() || !self.library.imports.is_empty() {
            return;
        }
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "glb" | "stl" | "png" | "webp" | "jpg" | "jpeg"
        ) {
            self.load(path);
            return;
        }
        let old = self.project.clone();
        let Some(a) = self.project.assembly.as_mut() else {
            self.message = tr!("请先打开工程", "Open a project first").into();
            return;
        };
        let result = if matches!(ext.as_str(), "glb" | "stl") {
            mesh::read(&path).and_then(|parts| self.bench.insert_component(a, &parts))
        } else {
            self.bench.embed_reference(a, &path)
        };
        match result {
            Err(e) => self.bench.tip = e,
            Ok(()) if self.project != old => {
                self.pending.get_or_insert(old);
                self.sync_status();
                self.commit();
            }
            Ok(()) => {}
        }
    }
    fn load(&mut self, path: PathBuf) {
        if path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("json"))
        {
            return self.import_backup(path);
        }
        match model::read(&path) {
            Ok(p) => {
                if self.clear_ok() {
                    let source = self
                        .session_dir
                        .as_ref()
                        .is_none_or(|root| projects::session::editable(&path, root))
                        .then_some(path);
                    let legacy = p.assembly.is_none();
                    self.replace(p, source);
                    self.message = if legacy {
                        tr!(
                            "已作为模板打开，原文件保持不变",
                            "Opened as a template. Original preserved."
                        )
                    } else {
                        tr!("工程已打开", "Project opened")
                    }
                    .into()
                }
            }
            Err(e) => self.error(e),
        }
    }
    fn error(&mut self, text: String) {
        self.message = tr!("操作失败", "Action failed").into();
        MessageDialog::new()
            .set_title(tr!("操作未完成", "Could not complete this action"))
            .set_buttons(MessageButtons::OkCustom(tr!("关闭", "Close").into()))
            .set_level(rfd::MessageLevel::Error)
            .set_description(text)
            .show();
    }
    fn save(&mut self, copy: bool) {
        if !self.finish_rename() {
            return;
        }
        let current = if copy { None } else { self.path.clone() };
        let filename = self.suggested_filename();
        if let Some(path) = current.or_else(|| file_dialog().set_file_name(filename).save_file()) {
            match atomic(&path, &encode(&self.project)) {
                Err(e) => self.error(e),
                Ok(()) => {
                    self.saved = self.project.clone();
                    self.path = Some(path);
                    self.library.draft_name = None;
                    self.library.recovery = None;
                    self.recovery();
                    self.message = tr!("工程已保存", "Project saved").into();
                }
            }
        }
    }
    fn csv(&mut self) {
        if let Some(path) = FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name(format!(
                "{}-{}.csv",
                self.project_name().unwrap_or("AxisFrame"),
                tr!("零件清单", "Parts list")
            ))
            .save_file()
        {
            match atomic(&path, &self.project.csv()) {
                Ok(()) => self.message = tr!("清单已导出", "Parts list exported").into(),
                Err(e) => self.error(e),
            }
        }
    }
    fn commit(&mut self) {
        if let Some(p) = self.pending.take().filter(|p| p != &self.project) {
            if self.undo.len() >= 100 {
                self.undo.remove(0);
            }
            self.undo.push(p);
            self.redo.clear();
            self.recovery();
        }
    }
    fn history(&mut self, redo: bool) {
        self.commit();
        let (a, b) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(p) = a.pop() {
            b.push(std::mem::replace(&mut self.project, p));
            self.selected = None;
            self.drag = None;
            self.bench.clear();
            self.sync_status();
            self.recovery();
        }
    }
    fn sync_status(&mut self) {
        self.message = if self.project != self.saved {
            tr!("已修改", "Modified")
        } else if self.path.is_some() {
            tr!("已保存", "Saved")
        } else {
            tr!("就绪", "Ready")
        }
        .into();
    }
    fn keys(&mut self, ctx: &Context) {
        let shortcut = |m, k| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        if shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save(true)
        } else if shortcut(Modifiers::COMMAND, Key::S) {
            self.save(false)
        }
        if shortcut(Modifiers::COMMAND, Key::O)
            && let Some(f) = projects::open_dialog().pick_file()
        {
            self.load(f)
        }
        if ctx.text_edit_focused() {
            return;
        }
        if shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
            self.history(true)
        } else if shortcut(Modifiers::COMMAND, Key::Z) {
            self.history(false)
        }
        if shortcut(Modifiers::NONE, Key::F) {
            if let Some(a) = &self.project.assembly {
                self.cam.pan = Vec2::ZERO;
                self.cam.zoom = 1.;
                self.bench.focus_selection(a);
            } else {
                self.cam = Camera::default();
            }
        }
        if self.project.assembly.is_none() && shortcut(Modifiers::NONE, Key::Escape) {
            self.selected = None;
        }
    }
    fn capture(&mut self, ctx: &Context) {
        if let Some(path) = self.capture.clone() {
            self.frame += 1;
            #[cfg(target_os = "macos")]
            if self.frame == 4 {
                brand::capture_app_icon();
            }
            if [5, 20, 48].contains(&self.frame) {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let mut enc = png::Encoder::new(
                    std::fs::File::create(path).unwrap(),
                    image.width() as u32,
                    image.height() as u32,
                );
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()
                    .unwrap()
                    .write_image_data(bytemuck::cast_slice(&image.pixels))
                    .unwrap();
                self.capture = None;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if self.frame < 120 {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            } else {
                eprintln!("Unable to read back the GPU frame");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
impl eframe::App for Studio {
    fn on_exit(&mut self) {
        self.commit();
    }
    fn ui(&mut self, root: &mut Ui, _: &mut eframe::Frame) {
        language::set(self.english);
        let ctx = &root.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.commit();
            if self.autosave_error.is_some() {
                self.recovery();
            }
            if !self.clear_ok() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        self.updates
            .poll(ctx, !cfg!(test) && self.capture.is_none());
        // Preview gets its own input path. Never forward a gesture to the editor.
        if self.showcase.is_some() {
            workbench::mcp::poll(self, ctx);
            self.show_preview(root);
            return;
        }
        if !self.library.has_dialog() && !self.mcp.blocked() && !self.bench.block_keys() {
            let file = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
            #[cfg(target_os = "macos")]
            let file = file.or_else(|| {
                if self.pending.is_some() || self.drag.is_some() || ctx.egui_is_using_pointer() {
                    return None;
                }
                finder::take().filter(|p| self.path.as_ref() != Some(p))
            });
            if let Some(file) = file {
                self.dropped(file);
            }
        }
        let file_overlay = self.library.has_dialog() || self.mcp.blocked();
        if file_overlay {
            root.visuals_mut().disabled_alpha = 1.;
            root.disable();
        }
        let renaming = self.library.renaming.is_some();
        if !file_overlay && renaming && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S))
        {
            self.save(ctx.input(|i| i.modifiers.shift));
        } else if !file_overlay && !renaming && !self.bench.block_keys() {
            self.keys(ctx);
        }
        self.work_header(root);
        self.updates.notice(root);
        let old = self.project.clone();
        if self.project.assembly.is_some() {
            self.workspace(root, renaming || file_overlay);
        } else {
            self.status(root);
            self.show_docks(root);
        }
        if self.project != old {
            self.pending.get_or_insert(old);
            self.sync_status();
            ctx.request_repaint();
        }
        if !ctx.input(|i| i.pointer.any_down()) {
            self.commit();
            self.save_preferences(ctx);
        }
        if self.library.creating() {
            self.create_dialog(ctx);
        } else if self.settings_open() {
            self.settings_dialog(ctx);
        } else if file_overlay && !self.library.imports.is_empty() {
            self.import_picker(ctx);
            if self.library.imports.is_empty() {
                ctx.request_repaint();
            }
        }
        workbench::mcp::poll(self, ctx);
        self.capture(ctx);
    }
}
fn native_options(exe: Option<&std::path::Path>) -> eframe::NativeOptions {
    let mut options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("AxisFrame 2.0")
            .with_icon(brand::viewport_icon(exe))
            .with_inner_size([1440., 880.])
            .with_min_inner_size([1190., 720.]),
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        })),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = if cfg!(target_os = "macos") {
            wgpu::Backends::METAL
        } else {
            wgpu::Backends::DX12 | wgpu::Backends::VULKAN
        };
    }
    options
}
fn main() -> eframe::Result {
    #[cfg(feature = "portable")]
    {
        let check = std::env::args_os()
            .nth(1)
            .is_some_and(|a| a == "--check-portable");
        if let Err(error) = projects::check_data() {
            if !check {
                MessageDialog::new().set_level(rfd::MessageLevel::Error)
                    .set_title("AxisFrame 2.0 Portable")
                    .set_description(format!("请将整个 ZIP 解压到可写文件夹后再运行。\nExtract the ZIP into a writable folder before launching.\n{error}")).show();
            }
            std::process::exit(1);
        }
        if check {
            return Ok(());
        }
    }
    #[cfg(target_os = "macos")]
    let _documents = finder::install();
    let options = native_options(std::env::current_exe().ok().as_deref());
    eframe::run_native(
        "AxisFrame 2.0",
        options,
        Box::new(|cc| Ok(Box::new(Studio::new(cc)))),
    )
}
