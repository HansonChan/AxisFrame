// Exercise the product UI without a window or access to the user's files.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "uses uv and the official MCP Python client against a temporary local server"]
fn metal_mcp_client() {
    use std::{
        fs,
        process::Command,
        time::{Duration, Instant},
    };
    let root = std::env::temp_dir().join(format!("axis-mcp-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    ctx.data_mut(|d| d.insert_temp(Id::new("mcp-readback"), rs));
    let mut h = Harness {
        ctx,
        app: Studio::new(&cc),
        labels: Default::default(),
        size: vec2(1408., 896.),
    };
    h.tick(vec![]);
    h.tick(vec![]);
    h.app.session_dir = Some(root.clone());
    h.app.replace(Project::free(Assembly::default()), None);
    h.app.mcp.test_address = Some(addr.clone());
    h.app.mcp.init(Some(&root), &h.ctx);
    h.click("设置");
    h.tick(vec![]);
    h.click("MCP");
    h.tick(vec![]);
    h.click("开启服务");
    h.tick(vec![]);
    assert!(
        h.labels.contains_key("复制接入说明"),
        "{:?}",
        h.labels.keys()
    );
    h.ctx
        .data_mut(|d| d.insert_temp(Id::new("mcp-save"), "settings"));
    h.tick(vec![]);
    let mut proc = Command::new("uv")
        .args([
            "run",
            "--offline",
            "--with",
            "mcp==2.3.0",
            "python",
            "-u",
            "scripts/mcp_smoke.py",
            &addr,
        ])
        .arg(&root)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut approvals = 0;
    let mut sensitive = 0;
    let mut renders = 0;
    loop {
        h.tick(vec![]);
        if let Some(status) = proc.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if start.elapsed() > Duration::from_secs(100) {
            let _ = proc.kill();
            panic!("MCP timeout {:?}", h.labels.keys());
        }
        if h.labels.contains_key("确认配对") && root.join("code").exists() {
            h.tick(vec![]);
            h.tick(vec![]);
            let code = fs::read_to_string(root.join("code")).unwrap();
            assert!(h.labels.contains_key(&code));
            h.ctx
                .data_mut(|d| d.insert_temp(Id::new("mcp-save"), "pair"));
            h.tick(vec![]);
            h.click("确认配对");
            h.tick(vec![]);
            h.tick(vec![]);
            assert!(!h.app.settings_open());
            approvals += 1;
        } else if h.labels.contains_key("仅允许这次") {
            sensitive += 1;
            h.tick(vec![]);
            h.tick(vec![]);
            if root.join("deny").exists() {
                h.click("拒绝");
            } else {
                h.click("仅允许这次");
            }
        } else if root.join("undo").exists() {
            fs::remove_file(root.join("undo")).unwrap();
            let mods = Modifiers::COMMAND;
            h.tick(vec![Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: mods,
            }]);
            h.tick(vec![Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: mods,
            }]);
            assert!(h.a().parts.is_empty());
            fs::write(root.join("undone"), "ok").unwrap();
        } else if let Some(image) = h
            .ctx
            .data_mut(|d| d.remove_temp::<std::sync::Arc<ColorImage>>(Id::new("mcp-image")))
        {
            renders += 1;
            h.tick(vec![Event::Screenshot {
                viewport_id: ViewportId::ROOT,
                user_data: Default::default(),
                image,
            }]);
        } else if root.join("restart").exists() {
            fs::remove_file(root.join("restart")).unwrap();
            let latest = h.app.project.clone();
            h.app.mcp = Default::default();
            h.app.project = Project::free(Assembly::default());
            h.app.resume();
            assert_eq!(h.app.project, latest);
            h.app.mcp.test_address = Some(addr.clone());
            h.app.mcp.init(Some(&root), &h.ctx);
            h.tick(vec![]);
            fs::write(root.join("ready"), "ok").unwrap();
        } else if root.join("revoke").exists() {
            fs::remove_file(root.join("revoke")).unwrap();
            h.click("设置");
            h.tick(vec![]);
            h.click("MCP");
            h.tick(vec![]);
            h.click("取消配对");
            h.tick(vec![]);
            fs::write(root.join("revoked"), "ok").unwrap();
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    assert_eq!(approvals, 1);
    assert_eq!(
        sensitive, 5,
        "two restores, overwrite denial, screenshot, opening another file"
    );
    assert_eq!(renders, 1);
    drop(h);
    fs::remove_dir_all(root).unwrap();
}

fn mcp_frame(ctx: &Context, rs: &egui_wgpu::RenderState, result: &FullOutput) {
    let shot = result.viewport_output.values().any(|o| {
        o.commands
            .iter()
            .any(|c| matches!(c, ViewportCommand::Screenshot(_)))
    });
    let save = ctx.data_mut(|d| d.remove_temp::<&'static str>(Id::new("mcp-save")));
    if shot || save.is_some() {
        let frame = preview::render(rs, ctx, result.clone());
        if let Some(name) = save {
            std::fs::create_dir_all("qa/mcp-service").unwrap();
            frame.save(format!("qa/mcp-service/{name}.png")).unwrap();
        }
        if shot {
            let image = ColorImage::from_rgba_unmultiplied([1408, 896], &frame);
            ctx.data_mut(|d| d.insert_temp(Id::new("mcp-image"), std::sync::Arc::new(image)));
        }
    } else {
        let mut r = rs.renderer.write();
        for (id, delta) in &result.textures_delta.set {
            r.update_texture(&rs.device, &rs.queue, *id, delta);
        }
        for id in &result.textures_delta.free {
            r.free_texture(id);
        }
    }
}

#[test]
fn metal_mcp_settings_and_denied_edits() {
    use serde_json::json;
    use std::fs;
    let root = std::env::temp_dir().join(format!("axis-mcp-ui-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mut h = studio();
    h.app.mcp.init(Some(&root), &h.ctx);
    h.click("设置");
    h.tick(vec![]);
    h.click("MCP");
    h.tick(vec![]);
    assert!(h.labels.contains_key("开启服务"));
    assert!(!root.join("MCP.json").exists());
    h.click("关闭");
    h.tick(vec![]);
    let initial = h.app.project.clone();
    let mut service = std::mem::take(&mut h.app.mcp);
    let steps = json!({"action":"apply","steps":[
        {"tool":"add_parts","arguments":{"parts":[{"sku":"SHAFT-10-500"}]}},
        {"tool":"transform","arguments":{"ids":[99999],"degrees":45,"axis":"x"}}]});
    assert!(
        service
            .test_edit(&mut h.app, "transaction", &steps)
            .is_err()
    );
    assert_eq!(h.app.project, initial);
    assert!(h.app.undo.is_empty());
    let args = json!({"parts":[{"sku":"SHAFT-10-500"}]});
    let inserted = service.test_edit(&mut h.app, "add_parts", &args).unwrap();
    assert_ne!(h.app.project, initial);
    assert_eq!(h.app.undo.len(), 1);
    assert!(inserted["checkpoint"].is_string());
    h.app.history(false);
    assert_eq!(h.app.project, initial);
    h.app.history(true);
    assert_ne!(h.app.project, initial);
    h.app.mcp = service;
    h.click("设置");
    h.tick(vec![]);
    h.click("MCP");
    h.tick(vec![]);
    h.click("查看恢复点");
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("恢复到画布");
    h.tick(vec![]);
    assert_eq!(h.app.project, initial);
    fs::remove_dir_all(root).unwrap();
}
