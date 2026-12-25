// GitHub supplies only the version. Never navigate to an arbitrary URL in a response.
use super::*;
use crate::dialog;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckError {
    Limited,
    Unavailable,
    Invalid,
}
type Check = Result<Option<Version>, CheckError>;

fn compare_tag(tag: &str, current: &str) -> Check {
    let version =
        Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| CheckError::Invalid)?;
    let local = Version::parse(current).map_err(|_| CheckError::Invalid)?;
    Ok((version.pre.is_empty() && version.cmp_precedence(&local).is_gt()).then_some(version))
}

fn newer(json: &str, current: &str) -> Check {
    let release: Release = serde_json::from_str(json).map_err(|_| CheckError::Invalid)?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    compare_tag(release.tag_name.trim(), current)
}

fn api_release(agent: &ureq::Agent) -> Check {
    let mut res = agent
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| CheckError::Unavailable)?;
    if !res.status().is_success() {
        let headers = res.headers();
        let limited = res.status() == 429
            || (res.status() == 403
                && (headers
                    .get("x-ratelimit-remaining")
                    .is_some_and(|n| n == "0")
                    || headers.contains_key("retry-after")));
        return Err(if limited {
            CheckError::Limited
        } else {
            CheckError::Unavailable
        });
    }
    let json = res
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .map_err(|_| CheckError::Invalid)?;
    newer(&json, CURRENT)
}

// Read only the tag from GitHub's own latest-release redirect. Never fetch
// its destination or use it as a download link.
fn redirect_version(location: &str, current: &str) -> Check {
    let path = location
        .strip_prefix("https://github.com")
        .unwrap_or(location);
    let tag = path
        .strip_prefix("/HansonChan/AxisFrame/releases/tag/")
        .ok_or(CheckError::Invalid)?;
    compare_tag(tag, current)
}

fn web_release(agent: &ureq::Agent) -> Check {
    let res = agent
        .head(RELEASES)
        .call()
        .map_err(|_| CheckError::Unavailable)?;
    if !matches!(res.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return Err(CheckError::Unavailable);
    }
    let location = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .ok_or(CheckError::Invalid)?;
    redirect_version(location, CURRENT)
}

fn fetch() -> Check {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("AxisFrame-Desktop")
        .build()
        .into();
    api_release(&agent).or_else(|reason| {
        #[cfg(test)]
        eprintln!("GitHub API: {reason:?}, checking official release redirect");
        web_release(&agent).map_err(|_| reason)
    })
}

#[derive(Default)]
pub(crate) struct Updates {
    checked: bool,
    pub disabled: bool,
    next: Option<Instant>,
    pending: Option<Receiver<Check>>,
    available: Option<Version>,
    dismissed: Option<Version>,
    failure: Option<CheckError>,
    #[cfg(test)]
    pub fixture: Option<Check>,
}

impl Updates {
    fn start(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        self.next = Some(Instant::now() + INTERVAL);
        self.failure = None;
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

    pub fn poll(&mut self, ctx: &Context, automatic: bool) {
        if automatic && !self.disabled && self.next.is_none_or(|t| Instant::now() >= t) {
            self.start(ctx);
        }
        // A banner changes the viewport height. Defer it until the drag ends.
        if self.pending.is_some() && ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        if let Some(receiver) = &self.pending {
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Disconnected) => Err(CheckError::Unavailable),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_secs(1));
                    return;
                }
            };
            self.pending = None;
            self.checked = true;
            match result {
                Ok(version) => self.available = version,
                Err(e) => self.failure = Some(e),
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
        if self.disabled || self.dismissed.as_ref() == Some(version) {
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

    pub fn version_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(tr_format!(
                "当前版本  v{CURRENT}",
                "Installed version  v{CURRENT}"
            ));
            if self.pending.is_none() {
                let label = if self.failure.is_some() {
                    tr!("重新检查", "Retry")
                } else {
                    tr!("检查更新", "Check for updates")
                };
                if ui.button(label).clicked() {
                    self.start(ui.ctx());
                    ui.ctx().request_repaint();
                }
            }
        });
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr!(
                    "正在检查 GitHub 上的正式版…",
                    "Checking GitHub releases…"
                ));
            });
        } else if let Some(error) = self.failure {
            let message = match error {
                CheckError::Limited => tr!(
                    "GitHub 暂时限制了检查次数，请稍后重试。",
                    "GitHub's request limit was reached. Try again later."
                ),
                CheckError::Unavailable => tr!(
                    "暂时无法连接 GitHub，请检查网络后重试。",
                    "Cannot reach GitHub. Check your connection and retry."
                ),
                CheckError::Invalid => tr!(
                    "无法识别版本号，请到发布页核对。",
                    "Could not read the version. Check the release page."
                ),
            };
            dialog::warning(ui, message);
            ui.hyperlink_to(tr!("打开 GitHub 发布页", "Open GitHub releases"), RELEASES);
        } else if let Some(version) = &self.available {
            ui.strong(tr_format!(
                "发现新版本  v{version}",
                "AxisFrame v{version} is available"
            ));
            if dialog::primary(
                ui,
                tr!("查看更新并下载", "View release and downloads"),
                true,
            )
            .clicked()
            {
                ui.ctx().open_url(OpenUrl::new_tab(RELEASES));
                self.dismissed = Some(version.clone());
            }
        } else if self.checked {
            ui.label(tr!("目前没有可用更新", "No updates available"));
        }
    }

    pub fn preferences_panel(&mut self, ui: &mut Ui) {
        let mut enabled = !self.disabled;
        if ui
            .checkbox(
                &mut enabled,
                tr!("自动检查更新", "Automatically check for updates"),
            )
            .changed()
        {
            self.disabled = !enabled;
        }
        dialog::hint(
            ui,
            tr!(
                "启动时和运行期间每 24 小时检查一次。只查询 GitHub 正式版，不上传工程，不自动安装。",
                "Checks GitHub at startup and every 24 hours while running. No project data is sent. Updates are never installed automatically."
            ),
        );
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
    fn release_redirect_is_repo_scoped_and_stable_only() {
        let path = "/HansonChan/AxisFrame/releases/tag/";
        for base in ["", "https://github.com"] {
            let prefix = format!("{base}{path}");
            assert_eq!(
                redirect_version(&format!("{prefix}v0.9.0"), "0.8.18"),
                Ok(Some(Version::new(0, 9, 0)))
            );
            for tag in ["v0.8.18", "v0.8.17", "v0.9.0-rc.1"] {
                assert_eq!(
                    redirect_version(&format!("{prefix}{tag}"), "0.8.18"),
                    Ok(None)
                );
            }
        }
        for url in [
            "https://example.org/HansonChan/AxisFrame/releases/tag/v8.0.0",
            "https://github.com/other/repo/releases/tag/v8.0.0",
            "https://github.com.example.org/HansonChan/AxisFrame/releases/tag/v8.0.0",
            "/login",
            "/HansonChan/AxisFrame/releases/tag/v8.0.0?next=bad",
            "/HansonChan/AxisFrame/releases/tag/",
        ] {
            assert_eq!(redirect_version(url, "0.8.18"), Err(CheckError::Invalid));
        }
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
        updates.fixture = Some(Err(CheckError::Limited));
        updates.poll(&ctx, true);
        assert!(updates.fixture.is_some());
        updates.next = Some(Instant::now());
        updates.poll(&ctx, true);
        assert_eq!(updates.failure, Some(CheckError::Limited));
        assert!(updates.checked);
    }
    #[test]
    #[ignore = "live GitHub network request"]
    fn live_github_release() {
        assert!(fetch().is_ok());
    }
}
