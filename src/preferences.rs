// Keep application appearance separate from project data, recovery and undo.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Appearance {
    pub english: bool,
    pub dark: bool,
    #[serde(default)]
    pub updates_disabled: bool,
    pub rgb: [u8; 3],
    pub room: bool,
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
            dark: ctx.global_style().visuals.dark_mode,
            rgb,
            room,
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
            language::set(self.english);
            self.bench.set_background(saved.rgb, saved.room);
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
