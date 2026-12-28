// Backdrops are viewport preferences. They never affect model space or the camera.
use super::*;
use crate::ui::Palette;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Backdrop {
    Sofa,
    Blue,
    Sheer,
    Oak,
    #[default]
    #[serde(other)]
    Room,
}

const SCENES: [Backdrop; 4] = [
    Backdrop::Sofa,
    Backdrop::Blue,
    Backdrop::Sheer,
    Backdrop::Oak,
];

impl Backdrop {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Room => tr!("客厅", "Room"),
            Self::Sofa => tr!("沙发暖光", "Sofa"),
            Self::Blue => tr!("蓝调餐边", "Counter"),
            Self::Sheer => tr!("窗边柔光", "Window"),
            Self::Oak => tr!("午后原木", "Oak"),
        }
    }

    fn bytes(self, small: bool) -> &'static [u8] {
        macro_rules! asset {
            ($name:literal) => {
                if small {
                    include_bytes!(concat!("../../assets/backgrounds/", $name, "-small.webp"))
                } else {
                    include_bytes!(concat!("../../assets/backgrounds/", $name, ".webp"))
                }
            };
        }
        match self {
            Self::Room => include_bytes!("../../assets/room.png"),
            Self::Sofa => asset!("sofa"),
            Self::Blue => asset!("blue"),
            Self::Sheer => asset!("sheer"),
            Self::Oak => asset!("oak"),
        }
    }

    pub(super) fn load(self, ctx: &Context, small: bool) -> TextureHandle {
        let img = image::load_from_memory(self.bytes(small))
            .expect("embedded backdrop")
            .into_rgba8();
        texture(
            ctx,
            img,
            if small {
                "backdrop-preview"
            } else {
                "backdrop"
            },
        )
    }
}

// Use an aspect-preserving cover crop. On wide windows keep the photographed
// floor/table seam in the same part of the viewport. On narrow windows retain
// some of the defining furniture at the edges without moving it into the center.
pub(super) fn crop(canvas: Vec2, image: Vec2, scene: Option<Backdrop>) -> Rect {
    floor_crop(canvas, image, scene, 0.64)
}

pub(super) fn floor_crop(canvas: Vec2, image: Vec2, scene: Option<Backdrop>, limit: f32) -> Rect {
    if canvas.x <= 0. || canvas.y <= 0. {
        return Rect::ZERO;
    }
    let scale = canvas / image;
    let size = scale / scale.max_elem();
    let (horizontal, seam): (f32, f32) = match scene {
        Some(Backdrop::Sofa) => (0.28, 0.614),
        Some(Backdrop::Blue) => (0.72, 0.678),
        Some(Backdrop::Sheer) => (0.5, 0.655),
        Some(Backdrop::Oak) => (0.20, 0.692),
        _ => (0.5, 0.5),
    };
    // Lift the wall/floor seam above the rear feet without stretching the image.
    let size = if limit < 0.64 {
        size * ((1. - seam) / ((1. - limit) * size.y)).min(1.)
    } else {
        size
    };
    let y = (seam - size.y * seam.min(limit)).clamp(0., 1. - size.y);
    Rect::from_min_size(pos2((1. - size.x) * horizontal, y), size)
}

impl Bench {
    pub(crate) fn active_backdrop(&self) -> Option<Backdrop> {
        (self.room_bg && !self.photo_active).then_some(self.backdrop)
    }
    pub(crate) fn select_backdrop(&mut self, scene: Backdrop) {
        self.backdrop = scene;
        self.room_bg = true;
        self.photo_active = false;
    }

    pub(super) fn paint_room(&mut self, painter: &Painter, rect: Rect, limit: f32) {
        if let Some(photo) = self.photo.as_ref().filter(|_| self.photo_active) {
            painter.image(
                photo.id(),
                rect,
                crop(rect.size(), photo.size_vec2(), None),
                WHITE,
            );
            return;
        }
        // Only the chosen scene needs a full-size GPU texture.
        let scene = self.backdrop;
        if self.room.as_ref().map(|(s, _)| *s) != Some(scene) {
            self.room = Some((scene, scene.load(painter.ctx(), false)));
        }
        let (_, room) = self.room.as_ref().unwrap();
        painter.image(
            room.id(),
            rect,
            floor_crop(rect.size(), room.size_vec2(), Some(scene), limit),
            WHITE,
        );
    }

    pub(crate) fn scene_picker(&mut self, ui: &mut Ui) -> bool {
        if let Some(scene) = self.scene_tiles(ui, self.active_backdrop()) {
            self.select_backdrop(scene);
            return true;
        }
        false
    }
    pub(super) fn scene_tiles(
        &mut self,
        ui: &mut Ui,
        selected: Option<Backdrop>,
    ) -> Option<Backdrop> {
        let c = Palette::of(ui);
        let columns = if ui.available_width() >= 340. { 4 } else { 2 };
        let w = ((ui.available_width() + 6.) / columns as f32 - 6.).min(114.);
        let mut clicked = None;
        for (i, row) in SCENES.chunks(columns).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                for (j, &scene) in row.iter().enumerate() {
                    let active = selected == Some(scene);
                    let (rect, response) = ui.allocate_exact_size(vec2(w, 68.), Sense::click());
                    let image = self
                        .thumbnails
                        .get_or_insert_with(|| SCENES.map(|s| s.load(ui.ctx(), true)));
                    let thumb = &image[i * columns + j];
                    let p = ui.painter();
                    if active || response.hovered() {
                        p.rect_filled(rect, 6, if active { c.tint } else { c.soft });
                    }
                    let pic = Rect::from_min_size(rect.min + vec2(4., 4.), vec2(w - 8., 41.));
                    let uv = crop(pic.size(), thumb.size_vec2(), Some(scene));
                    p.add(epaint::RectShape::filled(pic, 4, WHITE).with_texture(thumb.id(), uv));
                    if active {
                        p.rect_stroke(rect, 6, Stroke::new(1.3, c.accent), StrokeKind::Inside);
                    }
                    p.text(
                        rect.center_bottom() - vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        scene.label(),
                        FontId::proportional(12.),
                        if active { c.accent } else { c.ink },
                    );
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        clicked = Some(scene);
                    }
                }
            });
        }
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backdrop_cover_never_stretches_or_loses_floor() {
        let image = vec2(1536., 1024.);
        for scene in SCENES {
            for canvas in [
                vec2(420., 850.),
                vec2(800., 800.),
                vec2(1536., 1024.),
                vec2(2560., 720.),
                vec2(3440., 680.),
            ] {
                let uv = crop(canvas, image, Some(scene));
                assert!(
                    uv.min.x >= 0. && uv.min.y >= 0. && uv.max.x <= 1.00001 && uv.max.y <= 1.00001
                );
                let zoom = canvas / (image * uv.size());
                assert!((zoom.x - zoom.y).abs() < 1e-4);
                let seam = match scene {
                    Backdrop::Sofa => 629.,
                    Backdrop::Blue => 694.,
                    Backdrop::Sheer => 671.,
                    Backdrop::Oak => 708.,
                    _ => unreachable!(),
                };
                let y = (seam / image.y - uv.min.y) / uv.height();
                assert!((0.60..0.70).contains(&y), "{scene:?} {canvas:?} {y}");
            }
        }
    }
}
