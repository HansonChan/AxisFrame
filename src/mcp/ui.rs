use super::*;
use crate::projects::settings::{card, heading};
const URL: &str = "http://127.0.0.1:8765/mcp";
const PAIR: &str = "http://127.0.0.1:8765/pair";

fn help() -> String {
    let text = tr!(
        "请连接本机 AxisFrame。使用 Streamable HTTP，地址为 {url}。首次连接请在本机用安全随机数生成 32 字节密钥（64 位十六进制），存入系统钥匙串，后续复用。所有请求都携带 Authorization: Bearer <密钥>，不要把密钥发到聊天、命令行参数或日志。直接向 {pair} POST JSON {body}（用你的名字），告诉我返回的 code，等我在 AxisFrame 确认。每 3 秒用同一个密钥查询配对状态，超过 120 秒或被拒绝就停止。paired 后接入 MCP，调用 get_scene 告诉我工程名称。修改前先读取 revision，多步操作用 transaction，一次提交。",
        "Connect to local AxisFrame via Streamable HTTP at {url}. Generate 32 secure random bytes locally as 64 hex characters once and reuse via the OS keychain. Send Authorization: Bearer <secret> on every request. Never expose secrets in chat, command arguments or logs. POST JSON {body} with your name to {pair}. Show me the code for local approval. Repeat with the same key every 3 seconds until paired, denied or 120 seconds elapse. Once paired use MCP get_scene to report the project name. Read revision before edits and batch changes in a transaction."
    );
    text.replace("{url}", URL)
        .replace("{pair}", PAIR)
        .replace("{body}", r#"{"name":"Codex"}"#)
}
pub(super) fn permission(root: &Path, app: &Studio, name: &str, v: &J) -> Res<Option<String>> {
    let current = app.project_name().unwrap_or("AxisFrame");
    let action = v["action"].as_str().unwrap_or("");
    let file = v["name"].as_str().unwrap_or(current);
    let (label, target) = match (name, action) {
        ("screenshot", _) => (
            tr!("截取并发送当前画布", "Capture and share this canvas"),
            current,
        ),
        ("project", "open") => (tr!("打开本机工程", "Open local project"), file),
        ("project", "save" | "save_as") => {
            let name = files::project_name(app, v)?;
            if action == "save_as" && v.get("name").is_none() {
                return Err("Specify name".into());
            }
            if !files::project_file(root, &name)?
                .try_exists()
                .map_err(|e| e.to_string())?
            {
                return Ok(None);
            }
            let label = tr!(
                "覆盖同名工程，原版本将保留在恢复点中",
                "Replace existing project and keep a checkpoint"
            );
            return Ok(Some(format!("{label} · {name}")));
        }
        ("project", "delete") => (tr!("将工程移到回收站", "Move project to trash"), file),
        ("project", "list") => {
            return Ok(Some(tr!("读取本机工程列表", "List local projects").into()));
        }
        ("history", "restore") => (
            tr!("从恢复点替换当前画布", "Restore canvas from checkpoint"),
            v["checkpoint"].as_str().unwrap_or(""),
        ),
        _ => return Ok(None),
    };
    Ok(Some(format!("{label} · {target}")))
}
impl Studio {
    pub(crate) fn mcp_settings(&mut self, ui: &mut Ui) {
        let mut s = std::mem::take(&mut self.mcp);
        let ctx = ui.ctx().clone();
        heading(ui, tr!("连接 AI 助手", "Connect an AI assistant"));
        card(ui, |ui| {
            let on = s.server.is_some();
            ui.horizontal(|ui| {
                ui.strong(if on {
                    tr!("本机服务已开启", "Local service running")
                } else {
                    tr!("本机服务已关闭", "Local service off")
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button(if on {
                            tr!("关闭服务", "Stop service")
                        } else {
                            tr!("开启服务", "Start service")
                        })
                        .clicked()
                    {
                        s.enable(&ctx, !on);
                    }
                });
            });
            ui.weak(tr!(
                "仅限本机。关闭服务立即停止调用，保留配对。",
                "This computer only. Stopping disconnects all clients and retains pairings."
            ));
            if !s.error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &s.error);
            }
        });
        if s.server.is_some() {
            heading(
                ui,
                tr!(
                    "把接入说明发给你的助手",
                    "Send setup instructions to your assistant"
                ),
            );
            card(ui, |ui| {
                ui.label(tr!("复制说明给助手，在这里核对请求码并确认。说明不含密钥，重启后无需重新配对。","Copy the instructions, then match the code here. No secret is copied. Pairing survives restarts."));
                ui.monospace(URL);
                ui.vertical(|ui| {
                    if ui
                        .add(
                            Button::new(
                                RichText::new(tr!("复制接入说明", "Copy setup instructions"))
                                    .color(Color32::BLACK),
                            )
                            .fill(Color32::from_rgb(155, 240, 94))
                            .min_size(vec2(126., 34.)),
                        )
                        .clicked()
                    {
                        ctx.copy_text(help());
                        s.record(tr!("已复制接入说明", "Instructions copied").into());
                    }
                    if s.log
                        .front()
                        .is_some_and(|m| m == tr!("已复制接入说明", "Instructions copied"))
                    {
                        ui.weak(tr!(
                            "已复制，确认配对后自动返回画布",
                            "Copied. Pairing returns you to the canvas."
                        ));
                    }
                    ui.collapsing(tr!("查看帮助", "Help"), |ui| {
                        ui.label(help());
                    });
                });
            });
        }
        if !s.config.clients.is_empty() {
            heading(ui, tr!("已授权的助手", "Paired assistants"));
            card(ui, |ui| {
                for (key, name) in s.config.clients.clone() {
                    ui.horizontal(|ui| {
                        ui.strong(&name);
                        ui.weak(
                            if s.last.as_ref().is_some_and(|(k, t)| {
                                *k == key && t.elapsed() < Duration::from_secs(60)
                            }) {
                                tr!("刚刚使用", "Recently active")
                            } else {
                                tr!("已配对", "Paired")
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(tr!("取消配对", "Revoke")).clicked() {
                                s.config.clients.remove(&key);
                                s.cancel();
                                s.persist();
                            }
                        });
                    });
                }
                ui.weak(tr!("配对后可直接新建、编辑、保存新文件和导出。可随时取消配对。","Paired assistants can create and edit projects, save new files and export. Revoke anytime."));
            });
        }
        heading(ui, tr!("撤销与恢复", "Undo & recovery"));
        card(ui, |ui| {
            ui.label(tr!("每批编辑可一次撤销。修改已保存的工程时会先转为草稿，原文件保留。最近 30 个恢复点可在重启后使用。","Undo each batch in one step. Edits to saved projects use a draft. The last 30 checkpoints survive restarts."));
            if let Some(root) = s.root.clone() {
                ui.collapsing(tr!("查看恢复点", "View checkpoints"), |ui| {
                    let entries = files::names(&root, "MCP-History").unwrap_or_default();
                    if entries.is_empty() {
                        ui.weak(tr!("暂无恢复点", "No checkpoints yet"));
                    }
                    for (n, id) in entries.iter().enumerate() {
                        ui.push_id(id, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button(tr!("恢复到画布", "Restore canvas")).clicked() {
                                    match files::restore(&root, id)
                                        .and_then(|p| apply(&root, self, p, vec![]))
                                    {
                                        Ok(_) => {
                                            s.record(
                                                tr!("已恢复，可撤销", "Restored. Undo available.")
                                                    .into(),
                                            );
                                            s.error.clear();
                                        }
                                        Err(e) => s.error = e,
                                    }
                                }
                                let mut fields = id.splitn(3, '-');
                                let secs = fields
                                    .next()
                                    .unwrap_or_default()
                                    .parse::<u128>()
                                    .unwrap_or_default()
                                    / 1_000_000_000;
                                let count = fields.next().unwrap_or_default();
                                let title = fields.next().unwrap_or_default();
                                let elapsed = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default()
                                    .as_secs()
                                    .saturating_sub(secs as u64);
                                let time = if elapsed < 60 {
                                    format!("{} {}", elapsed, tr!("秒前", "s ago"))
                                } else {
                                    format!("{} {}", elapsed / 60, tr!("分钟前", "min ago"))
                                };
                                ui.label(format!(
                                    "#{} · {title} · {count} {} · {time}",
                                    n + 1,
                                    tr!("件", "parts")
                                ));
                            })
                        });
                    }
                });
            }
        });
        if !s.log.is_empty() {
            ui.collapsing(tr!("最近操作", "Recent activity"), |ui| {
                for msg in &s.log {
                    ui.label(msg);
                }
            });
        }
        self.mcp = s;
    }
}
impl Service {
    pub(crate) fn blocked(&self) -> bool {
        self.pair.is_some()
            || self.approval.is_some()
            || self.preview.is_some()
            || self.shot.is_some()
    }
    pub(crate) fn candidate(&self) -> Option<&Assembly> {
        self.preview.as_ref()?.project.assembly.as_ref()
    }
    pub(super) fn dialogs(&mut self, app: &mut Studio, ctx: &Context) {
        if let Some(mut shot) = self.shot.take() {
            if shot.revision != self.revision
                || shot.until < Instant::now()
                || self.canvas != Some(shot.rect)
                || app.library.has_dialog()
            {
                shot.call
                    .done(Err("Capture expired or canvas changed".into()))
            } else if shot.requested
                && let Some(image) = ctx.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                })
            {
                shot.call
                    .done(files::screenshot(&image, shot.rect, ctx.pixels_per_point()));
            } else {
                if !shot.requested {
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                    shot.requested = true;
                }
                self.shot = Some(shot);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            return;
        }
        if let Some(p) = &self.pair {
            let mut approve = false;
            let mut deny = false;
            let modal = Modal::new(Id::new("axis-pair"))
                .frame(dialog::frame(ctx.global_style().visuals.dark_mode).inner_margin(22));
            let popup=modal.show(ctx,|ui|{
 ui.set_width(410.);ui.spacing_mut().item_spacing.y=12.;
 heading(ui,tr!("允许助手连接 AxisFrame 吗？","Allow access to AxisFrame?"));
 ui.label(tr!("请核对助手名称和请求码。如果不是你发起的连接，请拒绝。","Verify the name and code. Reject unexpected requests."));
 card(ui,|ui|{ui.strong(&p.name);ui.label(RichText::new(&p.code).monospace().size(28.));});
 let details=tr!(
                     "配对后可持续新建工程、读取和编辑画布、保存新文件及导出。切换工程后仍有效。助手可能把内容发送到云端模型。可在设置中取消配对。",
                     "Allows reading and editing the canvas, creating projects, saving new files and exporting across sessions. Your assistant may share data with a cloud model. Revoke anytime in Settings."
                 );
                 ui.label(details);
 ui.weak(tr!("截图、读取其他工程、恢复、覆盖和删除仍需确认。","Screenshots, access to other projects, restores, replacements and deletion require confirmation."));
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 approve=ui.add(Button::new(RichText::new(tr!("确认配对","Approve pairing")).color(Color32::BLACK)).fill(Color32::from_rgb(155,240,94)).min_size(vec2(104.,34.))).clicked();
 deny=ui.add_sized([80.,34.],Button::new(tr!("拒绝","Reject"))).clicked();
 });
 });
            let expired = p.until <= Instant::now();
            if expired || deny || popup.should_close() || approve {
                let p = self.pair.take().unwrap();
                if approve && !expired {
                    self.config.clients.insert(p.key.clone(), p.name);
                    if !self.persist() {
                        self.config.clients.remove(&p.key);
                    } else {
                        app.close_mcp_settings();
                    }
                } else {
                    self.rejected = Some((p.key, Instant::now()));
                }
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
            return;
        }
        if let Some(a) = &self.approval {
            let mut yes = false;
            let mut no = false;
            let popup = Modal::new(Id::new("axis-permission"))
                .frame(dialog::frame(ctx.global_style().visuals.dark_mode).inner_margin(22))
                .show(ctx, |ui| {
                    ui.set_width(400.);
                    ui.spacing_mut().item_spacing.y = 12.;
                    heading(ui, tr!("允许这次操作吗？", "Allow this action?"));
                    if let Some(client) = self.config.clients.get(&a.call.key) {
                        ui.strong(client);
                    }
                    ui.label(&a.description);
                    ui.horizontal(|ui| {
                        no = ui.button(tr!("拒绝", "Reject")).clicked();
                        yes = ui.button(tr!("仅允许这次", "Allow once")).clicked();
                    });
                });
            if a.until < Instant::now()
                || a.revision != self.revision
                || a.call.reply.is_closed()
                || popup.should_close()
                || no
            {
                self.approval
                    .take()
                    .unwrap()
                    .call
                    .done(Err("Denied, expired or canvas changed".into()));
            } else if yes {
                let a = self.approval.take().unwrap();
                self.run(app, ctx, a.call, true);
            }
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        if let Some(p) = &self.preview {
            let mut cancel = p.until < Instant::now() || ctx.input(|i| i.key_pressed(Key::Escape));
            Area::new(Id::new("axis-preview"))
                .anchor(Align2::CENTER_TOP, [0., 62.])
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(tr!("助手预览 · 尚未应用", "Preview · not applied"));
                            if ui.button(tr!("取消预览", "Discard")).clicked() {
                                cancel = true;
                            }
                        })
                    });
                });
            if cancel {
                self.preview = None;
                ctx.request_repaint();
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
}
