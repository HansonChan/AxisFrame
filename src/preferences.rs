// Keep application appearance separate from project data, recovery and undo.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Appearance {
    pub english: bool,
    pub dark: bool,
    #[serde(default)]
    pub updates_disabled: bool,
    #[serde(default = "default_on")]
    pub show_gaps: bool,
    #[serde(default = "default_on")]
    pub natural: bool,
    #[serde(default)]
    pub reverse_orbit: bool,
    pub rgb: [u8; 3],
    pub room: bool,
    #[serde(default)]
    pub backdrop: crate::workbench::Backdrop,
}
// Existing installations showed the rulers automatically.
fn default_on() -> bool {
    true
}
pub(crate) struct Preferences {
    file: PathBuf,
    saved: Appearance,
}
impl Studio {
    fn appearance(&self, ctx: &Context) -> Appearance {
        let (rgb, room) = self.bench.background();
        Appearance {
            english: self.english,
            updates_disabled: self.updates.disabled,
            show_gaps: self.bench.show_gaps,
            natural: self.bench.natural,
            reverse_orbit: self.bench.reverse_orbit,
            dark: ctx.global_style().visuals.dark_mode,
            rgb,
            room,
            backdrop: self.bench.backdrop,
        }
    }
    pub(crate) fn restore_preferences(&mut self, ctx: &Context, file: PathBuf) {
        let mut saved = self.appearance(ctx);
        if let Ok(bytes) = std::fs::read(&file)
            && let Ok(settings) = serde_json::from_slice::<Appearance>(&bytes)
        {
            saved = settings;
            self.english = saved.english;
            self.updates.disabled = saved.updates_disabled;
            self.bench.show_gaps = saved.show_gaps;
            self.bench.natural = saved.natural;
            self.bench.reverse_orbit = saved.reverse_orbit;
            language::set(self.english);
            self.bench.set_background(saved.rgb, saved.room);
            self.bench.backdrop = saved.backdrop;
            ctx.set_theme(if saved.dark {
                ThemePreference::Dark
            } else {
                ThemePreference::Light
            });
            self.sync_status();
        }
        self.preferences = Some(Preferences { file, saved });
    }
    pub(crate) fn save_preferences(&mut self, ctx: &Context) {
        if self.preferences.is_none() {
            return;
        }
        let value = self.appearance(ctx);
        if let Some(p) = &mut self.preferences
            && p.saved != value
        {
            // Do not retry failed writes every frame.
            p.saved = value;
            if let Err(e) = atomic(&p.file, &serde_json::to_string(&value).unwrap()) {
                self.message =
                    tr_format!("外观偏好未保存 · {e}", "Could not save appearance · {e}");
            }
        }
    }
}
