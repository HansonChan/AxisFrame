// Shared chrome for application dialogs. Keep processing and validation in each editor.
use crate::ui::{INK, Palette};
use eframe::egui::*;
use shadcn_egui::{Icon, components::icon::paint_icon, icons::lucide as ic};

#[derive(Clone, Copy, PartialEq)]
pub enum Dialog {
    Create,
    Updates,
    Array,
    Height,
    Size,
    Align,
    Group,
    Delete,
    Edit,
    Help,
    Drill,
    Check,
    Add,
    Import,
    Library,
}

#[derive(Clone, Copy)]
pub enum Footer {
    Apply(&'static str),
    OpenCopy(bool),
    Rename(bool),
    Delete,
    Cancel,
    Done,
    Close,
}
#[derive(PartialEq, Debug)]
pub enum Answer {
    Open,
    Cancel,
    Apply,
}

pub fn frame(dark: bool) -> Frame {
    let c = Palette::new(dark);
    Frame::new()
        .fill(c.panel)
        .stroke(Stroke::new(1., c.line))
        .corner_radius(15)
        .shadow(Shadow {
            offset: [0, 12],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 105 } else { 46 }),
        })
}

pub fn warning(ui: &mut Ui, text: impl Into<String>) {
    let dark = ui.visuals().dark_mode;
    ui.add(
        Label::new(
            RichText::new(text.into())
                .color(if dark {
                    Color32::from_rgb(255, 182, 140)
                } else {
                    Color32::from_rgb(155, 62, 21)
                })
                .size(13.),
        )
        .wrap(),
    );
}

pub fn hint(ui: &mut Ui, text: impl Into<String>) {
    ui.add(
        Label::new(
            RichText::new(text.into())
                .size(13.)
                .color(Palette::of(ui).muted),
        )
        .wrap(),
    );
}
pub fn number(ui: &mut Ui, name: &str, value: DragValue<'_>) -> Response {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        let label = (w * 0.28).clamp(65., 112.);
        let (r, _) = ui.allocate_exact_size(vec2(label, 32.), Sense::hover());
        ui.painter().text(
            r.left_center(),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(13.),
            Palette::of(ui).muted,
        );
        let r = ui.add_sized([(ui.available_width() - 42.).max(48.), 32.], value);
        hint(ui, "mm");
        r
    })
    .inner
}

pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let color = Color32::from_rgb(160, 245, 104);
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(text).strong().color(INK))
            .fill(color)
            .corner_radius(8)
            .min_size(vec2(84., 34.)),
    )
}

// A full-width target shared by pickers and the file manager. Secondary
// details are optional; filenames never push the trailing action off screen.
pub fn entry(ui: &mut Ui, name: &str, detail: Option<&str>, selected: bool) -> Response {
    let c = Palette::of(ui);
    let (r, res) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if detail.is_some() { 62. } else { 34. },
        ),
        Sense::click(),
    );
    let active = selected || res.hovered() || res.has_focus();
    let p = ui.painter();
    if active || detail.is_some() {
        p.rect_filled(r, 8, if active { c.tint } else { c.soft });
    }
    let color = if active { c.accent } else { c.ink };
    let left = r.left_center() + vec2(12., 0.);
    let text = |s: &str, dy: f32, size: f32, color| {
        let mut job =
            text::LayoutJob::simple_singleline(s.to_owned(), FontId::proportional(size), color);
        job.wrap = text::TextWrapping::truncate_at_width((r.width() - 52.).max(1.));
        let g = p.layout_job(job);
        p.galley(left + vec2(0., dy - g.size().y / 2.), g, color);
    };
    if let Some(info) = detail {
        text(name, -11., 14., color);
        text(info, 11., 12., c.muted);
    } else {
        text(name, 0., 13., color);
    }
    if detail.is_some() || selected {
        paint_icon(
            p,
            Rect::from_center_size(r.right_center() - vec2(21., 0.), Vec2::splat(16.)),
            if selected {
                &ic::CHECK
            } else {
                &ic::CHEVRON_RIGHT
            },
            if selected { c.accent } else { c.muted },
            1.8,
        );
    }
    res.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(name)
}

fn line(ui: &mut Ui, c: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1., c.line));
}

impl Dialog {
    fn design(self) -> (&'static str, f32, &'static Icon) {
        match self {
            Self::Create => ("create-project", 606., &ic::FILE_PLUS),
            Self::Updates => ("release-check", 450., &ic::CHECK),
            Self::Array => ("rectangular-array", 432., &ic::GRID_2_X_2),
            Self::Height => ("shelf-height", 420., &ic::RULER),
            Self::Size => ("selection-size", 420., &ic::RULER),
            Self::Align => ("smart-rack", 460., &ic::WAND_SPARKLES),
            Self::Group => ("rename-group", 400., &ic::GROUP),
            Self::Delete => ("delete-parts", 408., &ic::TRASH_2),
            Self::Edit => ("part-advanced", 560., &ic::SQUARE_PEN),
            Self::Help => ("assembly-help", 600., &ic::MOUSE_POINTER_2),
            Self::Drill => ("three-view-drilling", 956., &ic::DRILL),
            Self::Check => ("overlap-check", 600., &ic::SCAN_SEARCH),
            Self::Add => ("place-on-part", 480., &ic::BOXES),
            Self::Import => ("import-project", 540., &ic::FILE_PLUS),
            Self::Library => ("local-files", 672., &ic::FOLDER_OPEN),
        }
    }
    pub fn show(
        self,
        ctx: &Context,
        title: impl Into<String>,
        footer: Footer,
        body: impl FnOnce(&mut Ui),
    ) -> Answer {
        let (key, width, symbol) = self.design();
        let area = ctx.content_rect();
        let dark = ctx.global_style().visuals.dark_mode;
        let colors = Palette::new(dark);
        let danger = self == Self::Delete;
        let mut answer = Answer::Open;
        let modal = Modal::new(Id::new(key))
            .area(Modal::default_area(Id::new(key)).default_size(vec2(width, area.height() - 32.)))
            .frame(frame(dark))
            .backdrop_color(Color32::from_rgba_unmultiplied(
                10,
                15,
                22,
                if dark { 144 } else { 84 },
            ))
            .show(ctx, |ui| {
                ui.set_width(width.min(area.width() - 36.).max(240.));
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                Frame::new()
                    .inner_margin(Margin::symmetric(20, 15))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 11.;
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
                            let red = Color32::from_rgb(211, 56, 54);
                            ui.painter().rect_filled(
                                r,
                                10,
                                if danger {
                                    colors.panel.lerp_to_gamma(red, 0.14)
                                } else {
                                    colors.tint
                                },
                            );
                            paint_icon(
                                ui.painter(),
                                Rect::from_center_size(r.center(), Vec2::splat(19.)),
                                symbol,
                                if danger {
                                    if dark { Color32::LIGHT_RED } else { red }
                                } else {
                                    colors.accent
                                },
                                1.85,
                            );
                            let (title_rect, _) = ui.allocate_exact_size(
                                vec2((ui.available_width() - 42.).max(50.), 34.),
                                Sense::hover(),
                            );
                            let mut job = text::LayoutJob::simple_singleline(
                                title.into(),
                                FontId::proportional(17.),
                                colors.ink,
                            );
                            job.wrap = text::TextWrapping::truncate_at_width(title_rect.width());
                            let galley = ui.painter().layout_job(job);
                            ui.painter().galley(
                                title_rect.left_center() - vec2(0., galley.size().y / 2.),
                                galley,
                                colors.ink,
                            );
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                            if resp.hovered() || resp.has_focus() {
                                ui.painter().rect_filled(r, 8, colors.soft);
                            }
                            paint_icon(
                                ui.painter(),
                                Rect::from_center_size(r.center(), Vec2::splat(17.)),
                                &ic::X,
                                colors.muted,
                                1.9,
                            );
                            if resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(tr!("关闭", "Close"))
                                .clicked()
                            {
                                answer = Answer::Cancel;
                            }
                        });
                    });
                line(ui, &colors);
                Frame::new()
                    .inner_margin(Margin::symmetric(20, 16))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(8., 9.);
                        ui.spacing_mut().interact_size.y = 30.;
                        ui.spacing_mut().button_padding = vec2(10., 5.);
                        ui.visuals_mut().extreme_bg_color = colors.soft;
                        ui.visuals_mut().selection.stroke.color = colors.accent;
                        {
                            let w = &mut ui.visuals_mut().widgets.inactive;
                            w.corner_radius = CornerRadius::same(7);
                            w.bg_fill = colors.soft;
                        }
                        let limit = (area.height() - 206.).max(72.);
                        // Area starts with the previous frame's bounds. Give the scroll viewport
                        // the full budget now so fields and action buttons never drift into place.
                        ui.set_max_height(limit);
                        let fixed = match self {
                            Self::Edit => Some(620.),
                            Self::Drill => Some(512.),
                            Self::Help => Some(575.),
                            _ => None,
                        };
                        ScrollArea::vertical()
                            .id_salt(key)
                            .max_height(fixed.unwrap_or(limit).min(limit))
                            .min_scrolled_height(0.)
                            .auto_shrink([false, fixed.is_none()])
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                body(ui);
                            });
                    });
                line(ui, &colors);
                Frame::new()
                    .inner_margin(Margin::symmetric(20, 14))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), 34.),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                ui.spacing_mut().button_padding = vec2(15., 6.);
                                ui.spacing_mut().item_spacing.x = 10.;
                                let submit = match footer {
                                    Footer::Rename(enabled) => {
                                        primary(ui, tr!("确定", "Rename"), enabled).clicked()
                                    }
                                    Footer::OpenCopy(enabled) => {
                                        primary(ui, tr!("打开副本", "Open copy"), enabled).clicked()
                                    }
                                    Footer::Apply(t) => primary(ui, t, true).clicked(),
                                    Footer::Delete => ui
                                        .add(
                                            Button::new(
                                                RichText::new(tr!("确认删除", "Delete"))
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(Color32::from_rgb(197, 46, 48))
                                            .corner_radius(8)
                                            .min_size(vec2(84., 34.)),
                                        )
                                        .clicked(),
                                    Footer::Done => {
                                        primary(ui, tr!("完成", "Done"), true).clicked()
                                    }
                                    _ => false,
                                };
                                if submit {
                                    answer = Answer::Apply;
                                }
                                if !matches!(footer, Footer::Done) {
                                    let label = if matches!(footer, Footer::Close) {
                                        tr!("关闭", "Close")
                                    } else {
                                        tr!("取消", "Cancel")
                                    };
                                    if ui
                                        .add(
                                            Button::new(label)
                                                .corner_radius(8)
                                                .min_size(vec2(80., 34.))
                                                .stroke(Stroke::new(1., colors.line)),
                                        )
                                        .clicked()
                                    {
                                        answer = Answer::Cancel;
                                    }
                                }
                            },
                        );
                    });
            });
        #[cfg(test)]
        ctx.data_mut(|d| d.insert_temp(Id::new("dialog-bounds"), modal.response.rect));
        // Never lose a working draft through an accidental click on the canvas.
        if modal.response.should_close()
            || (modal.is_top_modal
                && !modal.any_popup_open
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
            || (modal.backdrop_response.clicked()
                && !modal.any_popup_open
                && !matches!(
                    self,
                    Self::Drill | Self::Group | Self::Align | Self::Size | Self::Library
                ))
        {
            answer = Answer::Cancel;
        }
        if answer != Answer::Open {
            ctx.request_repaint();
        }
        answer
    }
}
