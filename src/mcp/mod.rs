// Local Agent integration. All project access stays on the existing Studio UI thread.
mod edit;
mod files;
mod tools;
mod transport;
mod ui;
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value as J, json};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use transport::Call;
type Res<T> = Result<T, String>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    enabled: bool,
    clients: BTreeMap<String, String>,
}
struct Pair {
    key: String,
    name: String,
    code: String,
    until: Instant,
}
struct Approval {
    call: Call,
    description: String,
    revision: u64,
    until: Instant,
}
struct Shot {
    call: Call,
    revision: u64,
    rect: Rect,
    requested: bool,
    until: Instant,
}
struct Preview {
    key: String,
    id: String,
    revision: u64,
    project: Project,
    pick: Vec<u32>,
    until: Instant,
}
#[derive(Default)]
pub(crate) struct Service {
    pub(super) canvas: Option<Rect>,
    #[cfg(test)]
    pub(crate) test_address: Option<String>,
    root: Option<PathBuf>,
    config: Config,
    server: Option<transport::Server>,
    pair: Option<Pair>,
    approval: Option<Approval>,
    shot: Option<Shot>,
    preview: Option<Preview>,
    rejected: Option<(String, Instant)>,
    last: Option<(String, Instant)>,
    log: VecDeque<String>,
    error: String,
    revision: u64,
    observed: Option<(Project, Option<PathBuf>, Vec<u32>)>,
}
impl Service {
    pub(crate) fn init(&mut self, root: Option<&Path>, ctx: &Context) {
        let Some(root) = root else { return };
        self.root = Some(root.to_owned());
        self.revision = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let config = root.join("MCP.json");
        if config.exists() {
            match std::fs::read(config)
                .map_err(|e| e.to_string())
                .and_then(|data| serde_json::from_slice(&data).map_err(|e| e.to_string()))
            {
                Ok(c) => self.config = c,
                Err(e) => {
                    self.error = e;
                    return;
                }
            }
        }
        if self.config.enabled {
            self.enable(ctx, true);
        }
    }
    fn root(&self) -> Res<&Path> {
        self.root
            .as_deref()
            .ok_or_else(|| "Local storage unavailable".into())
    }
    fn persist(&mut self) -> bool {
        let saved = self.root().and_then(|r| {
            atomic(
                &r.join("MCP.json"),
                &serde_json::to_string_pretty(&self.config).map_err(|e| e.to_string())?,
            )
        });
        if let Err(e) = saved {
            self.error = e;
            false
        } else {
            self.error.clear();
            true
        }
    }
    fn enable(&mut self, ctx: &Context, on: bool) {
        self.server = None;
        self.cancel();
        if on {
            let addr = transport::ADDRESS;
            #[cfg(test)]
            let addr = self.test_address.as_deref().unwrap_or(addr);
            match transport::start(ctx, addr) {
                Ok(s) => self.server = Some(s),
                Err(e) => {
                    self.error = e;
                    return;
                }
            }
        }
        self.config.enabled = on;
        if !self.persist() {
            self.server = None;
            self.config.enabled = false;
        }
    }
    fn cancel(&mut self) {
        self.pair = None;
        self.preview = None;
        self.observed = None;
        self.last = None;
        if let Some(a) = self.approval.take() {
            a.call.done(Err("Cancelled".into()))
        }
        if let Some(s) = self.shot.take() {
            s.call.done(Err("Cancelled".into()))
        }
    }
    fn observe(&mut self, app: &Studio) {
        if self.observed.as_ref().is_none_or(|(p, path, ids)| {
            p != &app.project || path != &app.path || ids != &app.bench.pick
        }) {
            self.revision += 1;
            self.observed = Some((
                app.project.clone(),
                app.path.clone(),
                app.bench.pick.clone(),
            ));
            self.preview = None;
        }
    }
    fn pair(&mut self, c: Call) {
        if self.config.clients.contains_key(&c.key) {
            return c.send(200, json!({"status":"paired"}));
        }
        if self
            .rejected
            .as_ref()
            .is_some_and(|(k, t)| *k == c.key && t.elapsed() < Duration::from_secs(120))
        {
            return c.send(403, json!({"status":"denied"}));
        }
        if self.pair.is_none() {
            if self.config.clients.len() >= 32 {
                return c.send(409, json!({"error":"Revoke unused pairings first"}));
            }
            let Some(name) = c.payload["name"].as_str().filter(|n| {
                !n.is_empty()
                    && n.chars().count() <= 40
                    && n.chars().all(|x| x.is_alphanumeric() || " -_.".contains(x))
            }) else {
                return c.send(400, json!({"error":"Invalid client name"}));
            };
            use ring::rand::{SecureRandom, SystemRandom};
            let mut bytes = [0; 4];
            if SystemRandom::new().fill(&mut bytes).is_err() {
                return c.send(500, J::Null);
            }
            let code = format!("{:06}", u32::from_le_bytes(bytes) % 1000000);
            self.pair = Some(Pair {
                key: c.key.clone(),
                name: name.to_string(),
                code,
                until: Instant::now() + Duration::from_secs(120),
            });
        }
        let p = self.pair.as_ref().unwrap();
        if p.key != c.key {
            return c.send(409, json!({"status":"busy"}));
        }
        c.send(200,json!({"status":"pending","code":p.code,"expires_in":p.until.saturating_duration_since(Instant::now()).as_secs()}))
    }
    fn handle(&mut self, app: &mut Studio, ctx: &Context, c: Call) {
        if c.reply.is_closed() {
            return;
        }
        if c.pair {
            if app.showcase.is_some()
                || self.approval.is_some()
                || self.shot.is_some()
                || self.preview.is_some()
                || app.bench.block_keys()
                || app.pending.is_some()
            {
                return c.send(409, json!({"status":"busy"}));
            }
            return self.pair(c);
        }
        let Some(client) = self.config.clients.get(&c.key).cloned() else {
            return c.send(401, json!({"error":"Pair in AxisFrame first"}));
        };
        self.last = Some((c.key.clone(), Instant::now()));
        let j = &c.payload;
        let id = j["id"].clone();
        let m = j["method"].as_str().unwrap_or("");
        let rpc_error = |code: i32, msg: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}});
        if j["jsonrpc"] != "2.0" || m.is_empty() {
            return c.send(200, rpc_error(-32600, "Invalid request"));
        }
        if j.get("id").is_none() {
            return c.send(202, J::Null);
        }
        let result = match m {
            "initialize" => {
                let version = j["params"]["protocolVersion"]
                    .as_str()
                    .filter(|v| matches!(*v, "2025-03-26" | "2025-06-18" | "2025-11-25"))
                    .unwrap_or("2025-11-25");
                json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"AxisFrame","version":env!("CARGO_PKG_VERSION")},"instructions":"Use get_scene first. Y up, mm and degrees. Pass expected_revision for writes. transaction preview then commit to apply one undoable batch. Never retry a timed-out edit without reading back."})
            }
            "ping" => json!({}),
            "tools/list" => tools::list(),
            "tools/call" => {
                let Some(name) = j["params"]["name"].as_str() else {
                    return c.send(200, rpc_error(-32602, "Missing tool name"));
                };
                let v = arguments(j);
                if app.showcase.is_some() && !preview_query(name) {
                    return c.done(Err(
                        "Read-only scene preview. Exit preview in AxisFrame first.".into(),
                    ));
                }
                if let Err(e) = tools::validate(name, &v) {
                    return c.done(Err(e));
                }
                if v.get("expected_revision").is_some() && v["expected_revision"] != self.revision {
                    return c.done(Err("Stale revision. Read get_scene again".into()));
                }
                if self.approval.is_some() || self.shot.is_some() || self.pair.is_some() {
                    return c.done(Err("Waiting for local user".into()));
                }
                if busy(app, ctx) && (!tools::readonly(name, &v) || name == "screenshot") {
                    return c.done(Err("Canvas busy. Finish local edit or close dialogs".into()));
                }
                if self.preview.as_ref().is_some_and(|p| p.key != c.key)
                    && (name == "screenshot" || !tools::readonly(name, &v))
                {
                    return c.done(Err("Another assistant is previewing".into()));
                }
                let prompt = match self
                    .root()
                    .and_then(|root| ui::permission(root, app, name, &v))
                {
                    Ok(prompt) => prompt,
                    Err(err) => return c.done(Err(err)),
                };
                if let Some(description) = prompt {
                    self.approval = Some(Approval {
                        call: c,
                        description,
                        revision: self.revision,
                        until: Instant::now() + Duration::from_secs(90),
                    });
                    return;
                }
                return self.run(app, ctx, c, false);
            }
            _ => return c.send(200, rpc_error(-32601, "Method not found")),
        };
        if m == "initialize" {
            self.record(format!("{client} · MCP"));
        }
        c.send(200, json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
    fn record(&mut self, message: String) {
        self.log.push_front(message);
        self.log.truncate(20);
    }
    fn run(&mut self, app: &mut Studio, ctx: &Context, c: Call, approved: bool) {
        if c.reply.is_closed() {
            return;
        }
        let Some(client) = self.config.clients.get(&c.key).cloned() else {
            return c.send(401, J::Null);
        };
        let name = c.payload["params"]["name"].as_str().unwrap_or("");
        let v = arguments(&c.payload);
        if name == "screenshot" {
            let Some(rect) = self.canvas else {
                return c.done(Err("Canvas hidden".into()));
            };
            self.shot = Some(Shot {
                call: c,
                revision: self.revision,
                rect,
                requested: false,
                until: Instant::now() + Duration::from_secs(6),
            });
            ctx.request_repaint();
            return;
        }
        let result = self.execute(app, &c.key, name, &v, approved);
        if result.as_ref().is_ok_and(|o| o.get("checkpoint").is_some()) && name != "project" {
            let action = tr!("画布已更新，可撤销", "Canvas updated. Undo available");
            app.bench.tip = format!("{client} · {action}");
        }
        self.observe(app);
        self.record(format!(
            "{client} · {name} · {}",
            if result.is_ok() { "✓" } else { "×" }
        ));
        ctx.request_repaint();
        c.done(result.map(|mut obj| {
            obj["revision"] = json!(self.revision);
            if let Some(e) = &app.autosave_error {
                obj["autosave_error"] = json!(e)
            }
            obj
        }))
    }
    fn execute(
        &mut self,
        app: &mut Studio,
        key: &str,
        name: &str,
        v: &J,
        approved: bool,
    ) -> Res<J> {
        if app.showcase.is_some() && !preview_query(name) {
            return Err("Read-only scene preview".into());
        }
        let root = self.root()?.to_owned();
        let action = v["action"].as_str().unwrap_or("");
        let preview_safe = tools::readonly(name, v)
            || matches!(name, "camera" | "display")
            || name == "transaction" && matches!(action, "commit" | "rollback");
        if self.preview.is_some() && !preview_safe {
            return Err("Commit or rollback the active preview first".into());
        }
        match name {
            "history" => match action {
                "list" => Ok(
                    json!({"undo":app.undo.len(),"redo":app.redo.len(),"checkpoints":files::names(&root,"MCP-History")?}),
                ),
                "undo" | "redo" => {
                    let redo = action == "redo";
                    if (if redo { &app.redo } else { &app.undo }).is_empty() {
                        return Err("No history in this direction".into());
                    }
                    let id = files::backup(&root, &app.project, app.project_name())?;
                    files::draft(app);
                    app.history(redo);
                    Ok(json!({"checkpoint":id,"undo":app.undo.len(),"redo":app.redo.len()}))
                }
                "restore" => {
                    let p = files::restore(&root, &edit::read::<String>(v, "checkpoint")?)?;
                    apply(&root, app, p, vec![])
                }
                _ => Err("Unknown history action".into()),
            },
            "project" => files::project(&root, app, v, approved),
            "export" => files::export(&root, app, v),
            "display" | "camera" => tools::viewport(app, name, v, self.canvas),
            "transaction" if matches!(action, "commit" | "rollback") => {
                let p = self
                    .preview
                    .as_ref()
                    .filter(|p| {
                        p.key == key && p.id == v["preview_id"] && p.revision == self.revision
                    })
                    .ok_or("Missing or stale preview")?;
                if action == "rollback" {
                    self.preview = None;
                    return Ok(json!({"rolled_back":true}));
                }
                let out = apply(&root, app, p.project.clone(), p.pick.clone())?;
                self.preview = None;
                Ok(out)
            }
            _ if tools::readonly(name, v) => tools::query(app, name, v),
            _ => {
                let mut p = app.project.clone();
                let a = p.assembly.as_mut().ok_or("No active assembly")?;
                let mut pick = app.bench.pick.clone();
                let mut results = vec![];
                if name == "transaction" {
                    if !matches!(action, "apply" | "preview") {
                        return Err("Use apply or preview".into());
                    }
                    let steps = v["steps"]
                        .as_array()
                        .filter(|s| !s.is_empty() && s.len() <= 64)
                        .ok_or("Expected 1..64 steps")?;
                    for (n, step) in steps.iter().enumerate() {
                        let tool = step["tool"].as_str().ok_or("Missing step tool")?;
                        let args = &step["arguments"];
                        tools::validate(tool, args)
                            .and_then(|()| edit::step(&mut app.bench, a, &mut pick, tool, args))
                            .map_err(|e| format!("Step {}: {e}", n + 1))?;
                        results.push(pick.clone());
                    }
                } else {
                    edit::step(&mut app.bench, a, &mut pick, name, v)?;
                }
                if !p.valid() {
                    return Err("Invalid project".into());
                }
                let mut out = if name == "transaction" && action == "preview" {
                    let mut obj = tools::describe(p.assembly.as_ref().unwrap(), &pick, false);
                    let id = files::stamp();
                    obj["preview_id"] = json!(id);
                    self.preview = Some(Preview {
                        key: key.into(),
                        id,
                        revision: self.revision,
                        project: p,
                        pick,
                        until: Instant::now() + Duration::from_secs(300),
                    });
                    obj
                } else {
                    apply(&root, app, p, pick)?
                };
                if !results.is_empty() {
                    out["step_selections"] = json!(results)
                }
                Ok(out)
            }
        }
    }
}
fn apply(root: &Path, app: &mut Studio, p: Project, pick: Vec<u32>) -> Res<J> {
    if !p.valid() || p.assembly.is_none() {
        return Err("Invalid assembly".into());
    }
    let mut out = tools::describe(p.assembly.as_ref().unwrap(), &pick, false);
    if p != app.project {
        out["checkpoint"] = json!(files::backup(root, &app.project, app.project_name())?);
        let first = app
            .project
            .assembly
            .as_ref()
            .is_none_or(|a| a.parts.is_empty());
        files::draft(app);
        app.pending = Some(std::mem::replace(&mut app.project, p));
        app.sync_status();
        app.commit();
        if first {
            app.bench.fit(app.project.assembly.as_ref().unwrap());
        }
    }
    app.bench.clear();
    app.bench.pick = pick;
    if !app.bench.pick.is_empty() {
        app.bench.activate = Some(Pane::Props);
    }
    out["undo"] = json!(app.undo.len());
    Ok(out)
}
fn arguments(j: &J) -> J {
    j["params"]
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}))
}
fn preview_query(name: &str) -> bool {
    matches!(
        name,
        "get_scene" | "get_selection" | "get_catalog" | "measure" | "inspect"
    )
}
fn busy(app: &Studio, ctx: &Context) -> bool {
    app.pending.is_some()
        || app.drag.is_some()
        || app.bench.block_keys()
        || app.bench.drop.is_some()
        || app.library.has_dialog()
        || app.library.renaming.is_some()
        || ctx.input(|i| i.pointer.any_down())
}
pub(crate) fn poll(app: &mut Studio, ctx: &Context) {
    if app.mcp.server.is_none() {
        return;
    }
    let mut s = std::mem::take(&mut app.mcp);
    if !s.config.clients.is_empty() {
        s.observe(app);
    }
    s.dialogs(app, ctx);
    for _ in 0..4 {
        let Some(c) = s
            .server
            .as_ref()
            .and_then(|server| server.rx.try_recv().ok())
        else {
            break;
        };
        s.handle(app, ctx, c);
        ctx.request_repaint();
    }
    app.mcp = s;
}
#[cfg(test)]
impl Service {
    pub(super) fn test_edit(&mut self, app: &mut Studio, tool: &str, v: &J) -> Res<J> {
        self.execute(app, "test", tool, v, false)
    }
}
