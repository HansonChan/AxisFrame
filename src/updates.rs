// GitHub supplies only the version. Never navigate to an arbitrary URL in a response.
use super::*;
use crate::dialog::{self, Answer, Dialog, Footer};
use semver::Version;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/HansonChan/AxisFrame/releases/latest";
const RELEASES: &str = "https://github.com/HansonChan/AxisFrame/releases/latest";
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn newer(json: &str, current: &str) -> Result<Option<Version>, ()> {
    let release: Release = serde_json::from_str(json).map_err(|_| ())?;
    let tag = release.tag_name.trim();
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| ())?;
    let local = Version::parse(current).map_err(|_| ())?;
    if release.draft || release.prerelease || !version.pre.is_empty() {
        return Ok(None);
    }
    Ok(version.cmp_precedence(&local).is_gt().then_some(version))
}

fn fetch() -> Result<Option<Version>, ()> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .user_agent("AxisFrame-Desktop")
        .build()
        .into();
    let mut res = agent
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| ())?;
    if !res.status().is_success() {
        return Err(());
    }
    let json = res
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .map_err(|_| ())?;
    newer(&json, CURRENT)
}

#[derive(Default)]
pub(crate) struct Updates {
    pub open: bool,
    pub disabled: bool,
    next: Option<Instant>,
    pending: Option<Receiver<Result<Option<Version>, ()>>>,
    available: Option<Version>,
    dismissed: Option<Version>,
    failed: bool,
    #[cfg(test)]
    pub fixture: Option<Result<Option<Version>, ()>>,
}

impl Updates {
    fn start(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        self.next = Some(Instant::now() + INTERVAL);
        self.failed = false;
        let (send, recv) = mpsc::channel();
        self.pending = Some(recv);
        #[cfg(test)]
        if let Some(result) = self.fixture.take() {
            let _ = send.send(result);
            return;
        }
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let _ = send.send(fetch());
                ctx.request_repaint();
            });
    }

    pub fn manual(&mut self, ctx: &Context) {
        self.open = true;
        self.start(ctx);
    }

    pub fn poll(&mut self, ctx: &Context, automatic: bool) {
        if automatic && !self.disabled && self.next.is_none_or(|t| Instant::now() >= t) {
            self.start(ctx);
        }
        // A banner changes the viewport height. Defer it until the drag ends.
        if self.pending.is_some() && !self.open && ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if let Some(receiver) = &self.pending {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Disconnected) => Err(()),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_secs(1));
                    return;
                }
            };
            self.pending = None;
            match result {
                Ok(version) => self.available = version,
                Err(()) => self.failed = true,
            }
        }
        if automatic
            && !self.disabled
            && let Some(next) = self.next
        {
            ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
        }
    }

    pub fn notice(&mut self, root: &mut Ui) {
        let Some(version) = &self.available else {
            return;
        };
        if self.disabled || self.open || self.dismissed.as_ref() == Some(version) {
            return;
        }
        let colors = crate::ui::Palette::of(root);
        Panel::top("release-banner")
            .exact_size(38.)
            .frame(
                Frame::new()
                    .fill(colors.soft)
                    .inner_margin(Margin::symmetric(18, 0)),
            )
            .show_inside(root, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.strong(tr_format!(
                        "发现新版本  v{version}",
                        "AxisFrame v{version} is available"
                    ));
                    if ui.button(tr!("查看更新", "View release")).clicked() {
                        ui.ctx().open_url(OpenUrl::new_tab(RELEASES));
                        self.dismissed = Some(version.clone());
                    }
                    if ui.button(tr!("稍后提醒", "Remind me later")).clicked() {
                        self.dismissed = Some(version.clone());
                    }
                });
            });
    }

    pub fn dialog(&mut self, ctx: &Context) {
        if !self.open {
            return;
        }
        let mut retry = false;
        let result = Dialog::Updates.show(
            ctx,
            tr!("检查更新", "Check for updates"),
            Footer::Close,
            |ui| {
                ui.label(tr_format!("当前版本  v{CURRENT}", "Installed version  v{CURRENT}"));
                if self.pending.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr!("正在检查 GitHub 上的正式版…", "Checking GitHub releases…"));
                    });
                } else if self.failed {
                    dialog::warning(ui, tr!(
                        "暂时无法连接 GitHub 或读取版本，请稍后重试。",
                        "Could not check GitHub releases. Please try again later."
                    ));
                    retry = ui.button(tr!("重新检查", "Retry")).clicked();
                } else if let Some(version) = &self.available {
                    ui.strong(tr_format!("发现新版本  v{version}", "AxisFrame v{version} is available"));
                    if dialog::primary(ui, tr!("查看更新并下载", "View release and downloads"), true).clicked() {
                        ctx.open_url(OpenUrl::new_tab(RELEASES));
                    }
                } else {
                    ui.label(tr!("目前没有可用更新", "No updates available"));
                }
                ui.separator();
                let mut enabled = !self.disabled;
                if ui.checkbox(&mut enabled, tr!("自动检查更新", "Automatically check for updates")).changed() {
                    self.disabled = !enabled;
                }
                dialog::hint(ui, tr!(
                    "启动时和运行期间每 24 小时检查一次。只查询 GitHub 正式版，不上传工程，不自动安装。",
                    "Checks GitHub at startup and every 24 hours while running. No project data is sent. Updates are never installed automatically."
                ));
            },
        );
        if retry {
            self.start(ctx);
        }
        if result != Answer::Open {
            self.open = false;
            self.dismissed = self.available.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn response(tag: &str) -> String {
        serde_json::json!({"tag_name":tag,"draft":false,"prerelease":false}).to_string()
    }
    #[test]
    fn stable_versions_only() {
        for newer_tag in ["v0.8.18", "0.9.0", "v0.10.0", "v2.0.0"] {
            assert!(newer(&response(newer_tag), "0.8.17").unwrap().is_some());
        }
        for tag in ["0.8.9", "v0.8.17", "v0.8.17+build", "v0.9.0-beta.1"] {
            assert_eq!(newer(&response(tag), "0.8.17"), Ok(None));
        }
        for key in ["draft", "prerelease"] {
            let mut v: serde_json::Value = serde_json::from_str(&response("v2.0.0")).unwrap();
            v[key] = true.into();
            assert_eq!(newer(&v.to_string(), CURRENT), Ok(None));
        }
        assert!(newer("{}", CURRENT).is_err());
        assert!(newer(&response("bad url"), CURRENT).is_err());
    }
    #[test]
    fn respects_automatic_setting_and_time_window() {
        let ctx = Context::default();
        let mut updates = Updates {
            disabled: true,
            fixture: Some(Ok(None)),
            ..Default::default()
        };
        updates.poll(&ctx, true);
        assert!(updates.fixture.is_some());
        updates.disabled = false;
        updates.poll(&ctx, true);
        assert!(updates.fixture.is_none());
        updates.fixture = Some(Err(()));
        updates.poll(&ctx, true);
        assert!(updates.fixture.is_some());
        updates.next = Some(Instant::now());
        updates.poll(&ctx, true);
        assert!(updates.failed);
        assert!(!updates.open);
    }
    #[test]
    #[ignore = "live GitHub network request"]
    fn live_github_release() {
        assert!(fetch().is_ok());
    }
}
