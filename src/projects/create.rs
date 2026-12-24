use super::*;

enum Choice {
    Blank,
    Preset(Project),
    Local(PathBuf),
    Manage,
}

// Miniatures use the preset's actual shelf heights and proportions.
fn preset_card(ui: &mut Ui, title: &str, project: &Project) -> Response {
    let palette = crate::ui::Palette::of(ui);
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 145.), Sense::click());
    let hot = res.hovered() || res.has_focus();
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        10.,
        if hot { palette.tint } else { palette.soft },
        Stroke::new(1., if hot { palette.accent } else { palette.line }),
        StrokeKind::Inside,
    );
    let w = project.width as f32;
    let d = project.depth as f32;
    let h = project.height as f32;
    let scale = ((rect.width() - 32.) / (w + 0.56 * d)).min(78. / (h + 0.35 * d + 0.1 * w));
    let at = |x: f32, z: f32, y: f32| {
        rect.center_top()
            + vec2(0., 51.)
            + vec2(x + 0.56 * z, 0.1 * x - 0.35 * z - y + h * 0.5) * scale
    };
    let [r, g, b] = project
        .finish
        .material()
        .style()
        .1
        .map(|n| (n * 255.) as u8);
    let wood = Color32::from_rgb(r, g, b);
    let posts = |z: f32| {
        for x in [-w * 0.44, w * 0.44] {
            let base = at(x, z, 0.);
            let top = at(x, z, h);
            p.line_segment([base, top], Stroke::new(2., palette.muted));
            p.line_segment(
                [base - vec2(2., 0.), base + vec2(2., 0.)],
                Stroke::new(2., palette.muted),
            );
        }
    };
    posts(d * 0.38);
    for &level in &project.levels {
        let point = |x: f32, z: f32| at(x * w * 0.5, z * d * 0.5, level as f32);
        let corners = vec![
            point(-1., -1.),
            point(1., -1.),
            point(1., 1.),
            point(-1., 1.),
        ];
        p.line_segment(
            [corners[0], corners[1]],
            Stroke::new(3., wood.gamma_multiply(0.8)),
        );
        p.add(Shape::convex_polygon(
            corners,
            wood,
            Stroke::new(0.7, palette.muted),
        ));
    }
    posts(-d * 0.38);
    let text = |dy, s: &str, size, color| {
        p.text(
            rect.center_bottom() - vec2(0., dy),
            Align2::CENTER_CENTER,
            s,
            FontId::proportional(size),
            color,
        );
    };
    text(35., title, 14., palette.ink);
    text(
        15.,
        &format!(
            "{} × {} × {} mm",
            project.width, project.depth, project.height
        ),
        11.5,
        palette.muted,
    );
    res.on_hover_cursor(CursorIcon::PointingHand)
}

impl Studio {
    pub(crate) fn begin_create(&mut self) {
        // Only list files on open. Never read or replace a project before a choice.
        self.library.template_files = Some(
            folder("Templates")
                .and_then(|dir| manage::listed(&dir))
                .unwrap_or_default(),
        );
    }

    pub(crate) fn create_dialog(&mut self, ctx: &Context) {
        let Some(files) = &self.library.template_files else {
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
                ui.strong(tr!("内置模板", "Built-in templates"));
                ui.columns(3, |cols| {
                    for (col, (name, project)) in cols.iter_mut().zip(Project::shelf_presets()) {
                        if preset_card(col, name, &project).clicked() {
                            choice = Some(Choice::Preset(project));
                        }
                    }
                });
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
                        "在「工程」里存为个人模板后，就可以在这里使用。",
                        "Save a template from the Project menu to use it here."
                    ));
                } else {
                    for pair in files.chunks(2) {
                        ui.columns(2, |cols| {
                            for (col, path) in cols.iter_mut().zip(pair) {
                                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                                if col
                                    .add_sized(
                                        [col.available_width(), 34.],
                                        Button::new(name.as_ref()).truncate(),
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
            self.library.template_files = None;
            return;
        }
        let Some(choice) = choice else {
            return;
        };
        self.library.template_files = None;
        ctx.request_repaint();
        match choice {
            Choice::Blank => {
                if self.clear_ok() {
                    self.replace(Project::free(assembly::Assembly::default()), None);
                }
            }
            Choice::Preset(p) => self.open_preset(p),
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
