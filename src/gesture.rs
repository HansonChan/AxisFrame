use crate::{
    model::Project,
    scene::{Camera, View},
};
use eframe::egui::{Event, PointerButton, Pos2};

#[derive(Clone, Copy)]
pub struct Gesture {
    button: PointerButton,
    start: Pos2,
    camera: Camera,
    layer: Option<(usize, i32)>,
    scale: f32,
}
impl Gesture {
    pub fn press(
        view: &View,
        cam: Camera,
        p: &Project,
        button: PointerButton,
        pos: Pos2,
    ) -> Option<Self> {
        if !view.rect.contains(pos) {
            return None;
        }
        let layer = if button == PointerButton::Primary {
            view.pick(p, pos).map(|k| (k, p.levels[k]))
        } else {
            None
        };
        Some(Self {
            button,
            start: pos,
            camera: cam,
            layer,
            scale: view.scale,
        })
    }
    pub fn is_layer(self) -> bool {
        self.layer.is_some() && self.camera.can_drag_layer()
    }
    // Pointer motion and release may be delivered together. Always apply the final position.
    pub fn update(
        self,
        event: &Event,
        p: &mut Project,
        cam: &mut Camera,
        selected: &mut Option<usize>,
        snap: bool,
        reverse_orbit: bool,
    ) -> bool {
        let (pos, done) = match event {
            Event::PointerMoved(pos) => (*pos, false),
            Event::PointerButton {
                pos,
                pressed: false,
                button,
                ..
            } if *button == self.button => (*pos, true),
            Event::PointerGone | Event::WindowFocused(false) => return true,
            _ => return false,
        };
        let delta = pos - self.start;
        if self.button != PointerButton::Primary {
            cam.pan = self.camera.pan + delta;
            return done;
        }
        if delta.length() < 2.0 && done {
            *selected = self.layer.map(|v| v.0);
            return true;
        }
        if let Some((k, y)) = self.layer.filter(|_| self.is_layer()) {
            if k >= p.levels.len() {
                return true;
            }
            *selected = Some(k);
            if delta.y.abs() >= 2. {
                let target = y as f32 - delta.y / (self.scale * self.camera.tilt.cos());
                let step = if snap { 10. } else { 1. };
                p.move_to(k, ((target / step).round() * step) as i32);
            } else {
                p.move_to(k, y);
            }
        } else {
            *cam = self.camera.orbit(delta, reverse_orbit);
        }
        done
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, Rect, vec2};
    #[test]
    fn fast_drag_release() {
        let mut p = Project::default();
        let mut cam = Camera::default();
        let mut sel = None;
        let v = cam.view(Rect::from_min_size(Pos2::ZERO, vec2(860., 700.)), &p);
        let g = Gesture::press(&v, cam, &p, PointerButton::Primary, v.rect.center()).unwrap();
        let release = Event::PointerButton {
            pos: v.rect.center() + vec2(0., 52.),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        };
        assert!(g.update(&release, &mut p, &mut cam, &mut sel, true, false));
        assert_eq!(sel, Some(1));
        assert!(p.levels[1] < 410);
        assert_eq!(p.levels[1] % 10, 0);
        assert_eq!(p.levels[0], 55);
        assert_eq!(p.levels[2], 765);
    }
    #[test]
    fn orbit_and_pan() {
        let mut p = Project::default();
        let mut cam = Camera::default();
        let mut sel = None;
        let v = cam.view(Rect::from_min_size(Pos2::ZERO, vec2(860., 700.)), &p);
        for button in [PointerButton::Primary, PointerButton::Secondary] {
            let g = Gesture::press(&v, cam, &p, button, Pos2::ZERO).unwrap();
            g.update(
                &Event::PointerMoved(Pos2::new(40., 20.)),
                &mut p,
                &mut cam,
                &mut sel,
                true,
                false,
            );
        }
        assert!(cam.yaw < Camera::default().yaw);
        assert!(cam.tilt < Camera::default().tilt);
        assert_eq!(cam.pan, vec2(40., 20.));
        assert_eq!(p, Project::default());
    }
}
