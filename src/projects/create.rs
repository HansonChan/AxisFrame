use super::*;

enum Choice {
    Blank,
    Preset(Project),
    Local(PathBuf),
    Manage,
}

pub(super) struct Chooser {
    personal: Vec<PathBuf>,
    public: [(&'static str, Result<Project, String>); 5],
}

pub(crate) fn public_templates() -> [(&'static str, Result<Project, String>); 5] {
    let [(desk, two), (rack, three), (books, five)] = Project::shelf_presets();
    [
        (
            tr!("洞洞板支架", "Pegboard stand"),
            decode(include_str!("../../assets/templates/洞洞板支架.axisframe")),
        ),
        (
            tr!("大行自行车架", "Dahon bike rack"),
            decode(include_str!(
                "../../assets/templates/大行自行车架.axisframe"
            )),
        ),
        (rack, three.catalog_shelf()),
        (desk, two.catalog_shelf()),
        (books, five.catalog_shelf()),
    ]
}

// The catalogue is bundled with the app. Cache only its thumbnails, never an editable project.
fn preset_card(ui: &mut Ui, title: &str, assembly: &assembly::Assembly) -> Response {
    let key = Id::new(("public-template", title));
    let cached = ui
        .ctx()
        .data(|d| d.get_temp::<(TextureHandle, String)>(key));
    let (texture, dimensions) = cached.unwrap_or_else(|| {
        let (lo, hi) = assembly.extents(true);
        let size = hi - lo;
        let dimensions = format!("{:.0} × {:.0} × {:.0} mm", size.x, size.z, size.y);
        // A vertical pegboard faces along X, so look at its mounting frame, not its edge.
        let image = if size.z > size.x {
            preview::render(
                assembly_batches(assembly, None, &mut Vec::new()),
                336,
                172,
                glam::Vec3::new(1., 0.28, 0.38).normalize(),
            )
        } else {
            preview::assembly_image(assembly, 336, 172)
        };
        let thumb = ui.ctx().load_texture(title, image, TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|d| d.insert_temp(key, (thumb.clone(), dimensions.clone())));
        (thumb, dimensions)
    });
    let palette = crate::ui::Palette::of(ui);
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 127.), Sense::click());
    let hot = res.hovered() || res.has_focus();
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        10.,
        if hot { palette.tint } else { palette.soft },
        Stroke::new(1., if hot { palette.accent } else { palette.line }),
        StrokeKind::Inside,
    );
    let w = (rect.width() - 12.).min(158.);
    p.image(
        texture.id(),
        Rect::from_center_size(
            rect.center_top() + vec2(0., 43.),
            vec2(w, w * texture.aspect_ratio().recip()),
        ),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    let text = |dy, s: &str, size, color| {
        p.text(
            rect.center_bottom() - vec2(0., dy),
            Align2::CENTER_CENTER,
            s,
            FontId::proportional(size),
            color,
        );
    };
    text(33., title, 14., palette.ink);
    text(14., &dimensions, 11.5, palette.muted);
    res.on_hover_cursor(CursorIcon::PointingHand)
}

impl Studio {
    pub(crate) fn begin_create(&mut self) {
        self.library.chooser = Some(Chooser {
            personal: folder("Templates")
                .and_then(|dir| manage::listed(&dir))
                .unwrap_or_default(),
            public: public_templates(),
        });
    }

    pub(crate) fn create_dialog(&mut self, ctx: &Context) {
        let Some(chooser) = &self.library.chooser else {
            return;
        };
        let mut choice = None;
        let answer = Dialog::Create.show(
            ctx,
            tr!("创建工程", "New project"),
            Footer::Cancel,
            |ui| {
                if dialog::entry(
                    ui,
                    tr!("空白工程", "Blank project"),
                    Some(tr!(
                        "从空画布开始，自由添加零件",
                        "Start with an empty canvas"
                    )),
                    false,
                )
                .clicked()
                {
                    choice = Some(Choice::Blank);
                }
                ui.add_space(4.);
                ui.strong(tr!("公共模板", "Public templates"));
                for row in chooser.public.chunks(3) {
                    ui.columns(row.len(), |cols| {
                        for (col, (name, result)) in cols.iter_mut().zip(row) {
                            match result {
                                Ok(project) => {
                                    if let Some(assembly) = project.assembly.as_ref()
                                        && preset_card(col, name, assembly).clicked()
                                    {
                                        choice = Some(Choice::Preset(project.clone()));
                                    }
                                }
                                Err(e) => dialog::warning(col, e),
                            }
                        }
                    });
                }
                let files = &chooser.personal;
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    ui.strong(tr!("我的模板", "My templates"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.link(tr!("管理模板", "Manage templates")).clicked() {
                            choice = Some(Choice::Manage);
                        }
                    });
                });
                if files.is_empty() {
                    ui.weak(tr!(
                        "在「设置 → 模板与示例」中存为个人模板后，就可以在这里使用。",
                        "Save a template in Settings → Templates & examples to use it here."
                    ));
                } else {
                    for pair in files.chunks(2) {
                        ui.columns(2, |cols| {
                            for (col, path) in cols.iter_mut().zip(pair) {
                                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                                let label =
                                    if chooser.public.iter().any(|(title, _)| *title == name) {
                                        tr_format!("{name}（个人）", "{name} (personal)")
                                    } else {
                                        name.to_string()
                                    };
                                if col
                                    .add_sized(
                                        [col.available_width(), 34.],
                                        Button::new(label).truncate(),
                                    )
                                    .on_hover_text(name.as_ref())
                                    .clicked()
                                {
                                    choice = Some(Choice::Local(path.clone()));
                                }
                            }
                        });
                    }
                }
            },
        );
        if answer == Answer::Cancel {
            self.library.chooser = None;
            return;
        }
        let Some(choice) = choice else {
            return;
        };
        self.library.chooser = None;
        ctx.request_repaint();
        match choice {
            Choice::Blank => {
                if self.clear_ok() {
                    self.replace(Project::free(assembly::Assembly::default()), None);
                }
            }
            Choice::Preset(p) => self.open_public_assembly(p),
            Choice::Manage => self.show_templates(),
            Choice::Local(path) => match model::read(&path) {
                Ok(p) => {
                    let count = p.assembly.as_ref().map_or(0, |a| a.stale_count());
                    let msg = if count == 0 {
                        tr!("已打开独立副本", "Opened a copy").into()
                    } else {
                        tr_format!(
                            "有 {count} 处连接需要检查，零件位置已保留",
                            "Check {count} connections. Part positions preserved."
                        )
                    };
                    self.detached(p, msg);
                }
                Err(e) => self.error(e),
            },
        }
    }
}
