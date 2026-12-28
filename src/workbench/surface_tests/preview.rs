// Offscreen regression preview. No window, event loop or desktop capture.
use super::*;
pub(super) fn render(
    rs: &egui_wgpu::RenderState,
    ctx: &Context,
    output: FullOutput,
) -> image::RgbaImage {
    crate::gpu::read_pixels(rs, ctx, output, [1408, 896]).unwrap()
}

#[test]
fn metal_readback_axis_arrows() {
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Studio::new(&cc);
    app.bench.pick = vec![1];
    app.dims = false;
    let mut pointer = pos2(30., 30.);
    let mut trigger = None;
    let mut targets = std::collections::HashMap::new();
    let panels = std::env::var_os("AXISFRAME_TOOLBAR_PREVIEW").is_some();
    let dark_preview = panels && std::env::var_os("AXISFRAME_DARK_PREVIEW").is_some();
    if dark_preview {
        ctx.set_theme(ThemePreference::Dark);
    }
    // Let the switch finish sliding before reading the on/off previews.
    let frames = (0..if panels { 182 } else { 17 })
        .flat_map(|i| std::iter::repeat_n(i, if i == 90 || i == 87 { 16 } else { 1 }));
    for idx in frames {
        if idx == 136 {
            Popup::close_all(&ctx);
            pointer = pos2(30., 30.);

            app.bench.room_bg = false;
            app.grid = true;
            app.cam = Camera {
                zoom: 0.32,
                pan: vec2(110., -34.),
                ..Default::default()
            };
            app.bench.pick = vec![1];
            app.bench.activate = Some(Pane::Props);
        }
        if idx == 142 {
            app.cam = Camera {
                tilt: 1.565,
                zoom: 0.03,
                pan: vec2(140., 90.),
                ..Default::default()
            };
        }
        if idx == 147 {
            app.cam = Camera {
                tilt: 0.78,
                zoom: 5.,
                pan: vec2(-110., 120.),
                ..Default::default()
            };
        }
        if idx == 151 {
            app.cam = Camera::default();
        }
        if idx == 156 {
            app.grid = false;
        }
        if idx == 54 {
            app.bench.edit.drill = None;
            app.project
                .assembly
                .as_mut()
                .unwrap()
                .get_mut(1)
                .unwrap()
                .material = Material::AcrylicKleinBlue;
        }
        if idx == 58 {
            app.bench.activate = Some(Pane::Props);
        }
        if idx == 62 {
            app.replace(
                Project {
                    finish: Finish::AcrylicOrange,
                    ..Default::default()
                }
                .catalog_shelf()
                .unwrap(),
                None,
            );
        }
        if idx == 162 {
            Popup::close_all(&ctx);
            pointer = pos2(30., 30.);
            ctx.set_theme(ThemePreference::Dark);
        }
        if idx == 30 {
            let mut scene = Assembly::default();
            let first = scene.add("PANEL-001", V::ZERO);
            scene.add("PANEL-001", V::new(120., 3., 50.));
            scene.add("SHAFT-10-500", V::new(45., 0., 35.));
            app.replace(Project::free(scene), None);
            app.bench.pick = vec![first];
        }
        if idx == 46 {
            app.bench.display.check_open = false;
            let part = app.project.assembly.as_ref().unwrap().parts[0].clone();
            app.bench.drill(&part);
        }
        if idx == 34 {
            app.bench
                .check_overlap(app.project.assembly.as_ref().unwrap());
        }
        if idx == 17 {
            Popup::close_all(&ctx);
            pointer = pos2(30., 30.);
            app.bench.pick = vec![1, 3];
            app.bench.activate = Some(Pane::Props);
        }
        if idx == 21 {
            app.bench.activate = Some(Pane::Props);
            app.bench.pick = vec![1];
        }
        if idx == 25 {
            app.bench.activate = Some(Pane::List);
        }
        if idx == 3 {
            app.bench.edit.tool = Tool::Rotate;
        }
        if idx == 4 {
            app.bench.edit.tool = Tool::Move;
            pointer = trigger.expect("移动");
        }
        if idx == 70 || idx == 172 {
            Popup::close_all(&ctx);
            if !dark_preview {
                ctx.set_theme(ThemePreference::Light);
            }
            app.replace(Project::free(Assembly::demo()), None);
            if idx == 172 {
                app.bench.pick = vec![1, 3];
            }
            app.cam = Camera {
                yaw: 0.,
                tilt: 0.,
                ..Default::default()
            };
        }
        if idx == 80 || idx == 86 {
            Popup::close_all(&ctx);
        }
        if idx == 86 {
            app.bench.wireframe = true;
        }
        if idx == 89 {
            app.bench.wireframe = false;
            app.bench.show_tags = true;
        }
        if idx == 92 {
            app.bench.show_tags = false;
        }
        let mut events = vec![];
        match idx {
            86 => pointer = targets["实体"],
            89 => pointer = targets["线框"],
            92 => {
                Popup::close_all(&ctx);
                pointer = pos2(30., 30.);
            }
            94 => pointer = targets["展示"],
            105 => pointer = targets["操作"],
            115 => {
                Popup::close_all(&ctx);
                pointer = targets["未命名工程"];
            }
            117 | 118 => events.push(Event::PointerButton {
                pos: pointer,
                button: PointerButton::Primary,
                pressed: idx == 117,
                modifiers: Modifiers::NONE,
            }),
            125 => events.push(Event::Key {
                key: Key::Escape,
                physical_key: None,
                modifiers: Modifiers::NONE,
                pressed: true,
                repeat: false,
            }),
            168 => pointer = targets["展示"],
            _ => {}
        }
        if matches!(idx, 73 | 80 | 175) {
            let r = ctx
                .data(|d| d.get_temp::<Rect>(Id::new("test-canvas")))
                .unwrap();
            let view = app
                .bench
                .canvas_view(app.cam, r, app.project.assembly.as_ref().unwrap());
            pointer = if idx != 80 {
                view.project(app.project.assembly.as_ref().unwrap().get(1).unwrap().pos)
            } else {
                r.left_top() + vec2(80., 158.)
            };
        }
        events.push(Event::PointerMoved(pointer));
        if matches!(idx, 74 | 75 | 81 | 82 | 176 | 177) {
            events.push(Event::PointerButton {
                pos: pointer,
                button: PointerButton::Secondary,
                pressed: matches!(idx, 74 | 81 | 176),
                modifiers: Modifiers::NONE,
            });
        }
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
        if matches!(idx, 85 | 88 | 93) {
            for item in &output.shapes {
                if let Shape::Text(t) = &item.shape {
                    targets.insert(t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5);
                }
            }
        }
        if idx == 2 {
            trigger = output.shapes.iter().find_map(|item| match &item.shape {
                Shape::Text(t) if t.galley.text() == "移动" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            });
        }
        if idx == 16 {
            assert!(
                output
                    .shapes
                    .iter()
                    .any(|item| matches!(&item.shape, Shape::Text(t) if t.galley.text() == "旋转"))
            );
        }
        let img = render(&rs, &ctx, output);
        if idx < 2 {
            continue;
        }
        if idx == 2 || idx == 3 {
            let viewport = ctx
                .data(|d| d.get_temp::<Rect>(Id::new("test-canvas")))
                .unwrap();
            let at = app
                .bench
                .canvas_view(app.cam, viewport, app.project.assembly.as_ref().unwrap())
                .project(app.project.assembly.as_ref().unwrap().get(1).unwrap().pos);
            let crop =
                image::imageops::crop_imm(&img, at.x as u32 - 100, at.y as u32 - 100, 200, 200)
                    .to_image();
            for color in COLORS {
                let n = crop
                    .pixels()
                    .filter(|px| {
                        px.0[..3]
                            .iter()
                            .zip(color.to_array())
                            .all(|(a, b)| a.abs_diff(b) < 6)
                    })
                    .count();
                assert!(n > 35, "Axis {color:?} has only {n} matching pixels");
            }
        }
        if let Some(dir) = std::env::var_os("AXISFRAME_TOOLBAR_PREVIEW") {
            let name = match idx {
                2 => "move.png",
                3 => "rotate.png",
                16 => "hover.png",
                20 => "pair.png",
                24 => "props.png",
                29 => "list.png",
                33 => "drill.png",
                45 => "overlap.png",
                53 => "holes.png",
                57 => "blue.png",
                61 => "board-details.png",
                65 => "shelf.png",
                103 => "display.png",
                114 => "actions.png",
                124 => "title.png",
                167 => "dark.png",
                171 => "dark-display.png",
                141 => "grid-isometric.png",
                146 => "grid-wide.png",
                150 => "grid-close.png",
                155 => "inspector.png",
                161 => "grid-off.png",
                79 => "part-menu.png",
                181 => "multi-menu.png",
                85 => "blank-menu.png",
                88 => "wire.png",
                91 => "tags.png",
                93 => "tags-off.png",
                _ => continue,
            };
            img.save(std::path::PathBuf::from(dir).join(name)).unwrap();
        }
    }
}

#[test]
fn metal_grid_reaches_view_edges_and_disables_cleanly() {
    let ctx = Context::default();
    let rs = render_state();
    let mut renderer = crate::gpu::Renderer::new(rs.clone());
    let canvas = Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.));
    let project = Project::free(Assembly::default());
    for (zoom, tilt) in [(0.03, 1.55), (35., 0.6), (0.32, Camera::ISO.1), (3., 0.73)] {
        let view = Camera {
            zoom,
            tilt,
            pan: vec2(158., -49.),
            ..Default::default()
        }
        .assembly_view(canvas, V::ZERO, 950.);
        for enabled in [true, false] {
            let id = renderer.draw(&project, None, &view, 1., enabled, false);
            let raw = RawInput {
                screen_rect: Some(canvas),
                ..Default::default()
            };
            let output = ctx.run_ui(raw, |ui| {
                ui.painter().rect_filled(canvas, 0, WHITE);
                ui.painter().image(
                    id,
                    canvas,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    WHITE,
                );
            });
            let img = render(&rs, &ctx, output);
            for x in [0, 1280] {
                for y in [0, 768] {
                    let sample = image::imageops::crop_imm(&img, x, y, 128, 128);
                    let count = sample.to_image().pixels().filter(|p| p[0] < 251).count();
                    if enabled {
                        assert!(
                            count > 50,
                            "grid missing at {x},{y} zoom={zoom}, ink={count}"
                        );
                    } else {
                        assert_eq!(count, 0, "grid still visible");
                    }
                }
            }
        }
    }
}

#[test]
fn metal_dialog_gallery() {
    let Some(dir) = std::env::var_os("AXISFRAME_DIALOG_PREVIEW") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let rs = render_state();
    let mut bad = vec![];
    for (size, dark, english, variant) in [
        (vec2(1190., 720.), false, false, "light"),
        (vec2(1408., 896.), true, false, "dark"),
        (vec2(1190., 720.), false, true, "en"),
    ] {
        let ctx = Context::default();
        let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
        cc.wgpu_render_state = Some(rs.clone());
        let mut app = Studio::new(&cc);
        app.english = english;
        if dark {
            ctx.set_theme(ThemePreference::Dark);
        }
        for key in [
            "drill",
            "pegboard",
            "peg-holes",
            "size",
            "delete",
            "rename",
            "help",
            "add",
            "check",
            "advanced",
            "align",
            "create",
            "settings",
            "templates",
            "backups",
            "updates",
            "library",
            "import",
            "groups",
            "array",
            "level",
            "prompt",
        ] {
            app.replace(Project::free(Assembly::demo()), None);
            app.bench.pick = vec![1, 3];
            let a = app.project.assembly.as_mut().unwrap();
            let b = &mut app.bench;
            match key {
                "array" => {
                    *a = Assembly::default();
                    b.pick.clear();
                    for (sku, y) in [
                        ("SHAFT-10-500", 250.),
                        ("ROUND-BASE-10-D49", 10.),
                        ("LIMITER-D10-B10-OD30", 51.),
                        ("LIMITER-D10-B10-OD30", 441.),
                    ] {
                        b.pick.push(a.add(sku, V::new(-260., y, -110.)));
                    }
                    assert!(a.link_aligned(&a.suggestions(|_| true).links));
                    b.open_array(a);
                    if let Some(shelf::ShelfEdit::Array { pitch, .. }) = &mut b.shelf.draft {
                        *pitch = [520., 220.];
                    }
                }
                "level" | "prompt" => {
                    *a = Assembly::default();
                    a.add("SHAFT-10-500", V::Y * 250.);
                    a.add("LIMITER-D10-B10-OD30", V::Y * 441.);
                    a.add("PANEL-001", V::Y * 65.);
                    let i = a.add("PANEL-001", V::Y * 455.);
                    b.pick = vec![i];
                    b.fit(a);
                    if key == "level" {
                        b.open_height(a);
                    }
                }
                "pegboard" | "peg-holes" => {
                    *a = Assembly::default();
                    let id = a.add("PEGBOARD-600-450-P25", V::ZERO);
                    b.pick = vec![id];
                    b.activate = Some(Pane::Props);
                    b.fit(a);
                    if key == "peg-holes" {
                        let mut drill = super::super::drill::Drill::new(a.get(id).unwrap());
                        drill.mounting_corners();
                        b.edit.drill = Some(drill);
                    }
                }
                "drill" => {
                    let mut p = Project::default().catalog_shelf().unwrap();
                    let panel = p.assembly.as_mut().unwrap().get_mut(9).unwrap();
                    b.edit.drill = Some(super::super::drill::Drill::new(panel));
                }
                "size" => {
                    let v = a.selected_size(&b.pick);
                    b.edit.resize = Some(super::super::edit::Resize {
                        original: v,
                        target: v,
                        uniform: false,
                        error: None,
                    });
                }
                "delete" => b.edit.confirm_delete = true,
                "rename" | "groups" => {
                    b.group(a, true);
                    if key == "rename" {
                        b.rename_group(a);
                    }
                }
                "help" => b.edit.help = true,
                "add" => b.edit.picker = Some((1, V::ZERO, String::new())),
                "check" => {
                    a.add("PANEL-001", V::ZERO);
                    a.add("PANEL-001", V::ZERO);
                    b.check_overlap(a);
                }
                "advanced" => b.edit.advanced = true,
                "align" => b.open_alignment(a),
                "create" => app.begin_create(),
                "settings" => app.open_settings(crate::projects::settings::Section::General),
                "templates" => app.open_settings(crate::projects::settings::Section::Templates),
                "backups" => app.open_settings(crate::projects::settings::Section::Backup),
                "updates" => app.open_settings(crate::projects::settings::Section::Updates),
                "library" => app.show_templates(),
                "import" => app.import_backup("tests/fixtures/legacy.json".into()),
                _ => unreachable!(),
            }
            ctx.data_mut(|d| d.remove::<Rect>(Id::new("dialog-bounds")));
            for i in 0..6 {
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
                let img = render(&rs, &ctx, output);
                if i == 5 {
                    let bounds = ctx.data(|d| d.get_temp::<Rect>(Id::new("dialog-bounds")));
                    if !matches!(key, "groups" | "prompt" | "pegboard") {
                        let rect = bounds.unwrap();
                        println!("{key} {dark} {rect:?}");
                        if !Rect::from_min_size(Pos2::ZERO, size)
                            .shrink(5.)
                            .contains_rect(rect)
                        {
                            bad.push((key, rect));
                        }
                    }
                    let screen =
                        image::imageops::crop_imm(&img, 0, 0, size.x as u32, size.y as u32);
                    screen
                        .to_image()
                        .save(dir.join(format!("{key}-{variant}.png")))
                        .unwrap();
                }
            }
        }
    }
    crate::language::set(false);
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn metal_rotation_dial_is_only_visible_while_dragging() {
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Studio::new(&cc);
    app.bench.pick = vec![1];
    app.bench.edit.tool = Tool::Rotate;
    app.dims = false;
    let mut frame = |events: Vec<Event>| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
        let snapped = output.shapes.iter().any(|item| matches!(&item.shape,Shape::Text(t) if t.galley.text().contains("45.0° · 已吸附")));
        let img = render(&rs, &ctx, output);
        let rect = ctx
            .data(|d| d.get_temp::<Rect>(Id::new("test-canvas")))
            .unwrap();
        let view = app
            .bench
            .canvas_view(app.cam, rect, app.project.assembly.as_ref().unwrap());
        let pivot = app.project.assembly.as_ref().unwrap().get(1).unwrap().pos;
        (view, pivot, img, snapped)
    };
    frame(vec![]);
    let (view, pivot, _, idle) = frame(vec![]);
    assert!(!idle);
    let center = view.project(pivot);
    let eye = view.eye;
    let side = handles::project_axis(&view, V::Y.cross(eye)).normalized() * 75.;
    let front = -side.rot90() * eye.y;
    let from = center + front;
    let to = center + (front + side) * std::f32::consts::FRAC_1_SQRT_2;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(from)]);
    frame(vec![button(from, true)]);
    let (_, _, img, snapped) = frame(vec![Event::PointerMoved(to)]);
    if let Some(dir) = std::env::var_os("AXISFRAME_TOOLBAR_PREVIEW") {
        img.save(std::path::Path::new(&dir).join("rotate-drag.png"))
            .unwrap();
    }
    assert!(snapped);
    assert!(!frame(vec![button(to, false)]).3);
}

#[test]
fn metal_corner_add_three_axes() {
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Studio::new(&cc);
    let mut a = Assembly::default();
    let j = a.add("CORNER-3-10", V::ZERO);
    for step in 0..=3 {
        if step > 0 {
            app.bench.pick = vec![j];
            app.bench.axis = step - 1;
            app.bench.insert(&mut a, "SHAFT-10-500", true);
            assert_eq!(a.links.len(), step);
            assert!(a.valid(), "failed to seat shaft {step}");
            // The library remembers the last custom length for this SKU.
            let s = a.parts.last_mut().unwrap();
            if step != 2 {
                s.pos += s.pos.normalize() * ((50. - s.size.y) * 0.5);
            }
            s.size.y = 50.;
            assert!(a.valid(), "shaft {step} lost contact");
            assert!(a.clashes().is_empty(), "shaft {step}: {:?}", a.clashes());
        }
        if step != 0 && step != 3 {
            continue;
        }
        let Some(dir) = std::env::var_os("AXISFRAME_CORNER_PREVIEW") else {
            continue;
        };
        let dir = std::path::Path::new(&dir);
        let project = Project::free(a.clone());
        if step == 3 {
            std::fs::write(dir.join("corner.axisframe"), encode(&project)).unwrap();
        }
        app.replace(project, None);
        app.bench.fit(&a);
        app.bench.activate = Some(Pane::Props);
        app.bench.filter = 3;
        app.bench.pick.clear();
        app.bench.room_bg = false;
        app.dims = false;
        app.cam.yaw = -0.72;
        app.cam.tilt = 0.56;
        app.cam.zoom = if step == 0 { 1.9 } else { 1.25 };
        for idx in 0..5 {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.))),
                ..Default::default()
            };
            let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
            let image = render(&rs, &ctx, output);
            if idx == 4 {
                image.save(dir.join(format!("corner-{step}.png"))).unwrap();
            }
        }
    }
}

#[test]
fn metal_two_part_gap_overlay() {
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Studio::new(&cc);
    let mut a = Assembly::default();
    for pos in [V::ZERO, V::new(260., 115.5, 186.)] {
        let id = a.add("PANEL-001", pos);
        a.get_mut(id).unwrap().size = V::new(200., 18., 140.);
    }
    let third = a.add("SHAFT-10-500", V::X * 350.);
    a.get_mut(third).unwrap().hidden = true;
    app.replace(Project::free(a), None);
    app.bench.activate = Some(Pane::Props);
    let tilt = app.cam.tilt;
    let mut previous = vec![];
    for (ids, dims, name, yaw, elevation, zoom) in [
        (vec![1, 2], false, "gap", -0.6, tilt, 1.1),
        (vec![2, 1], true, "guides", -0.6, tilt, 1.1),
        (vec![1, 2], false, "front", 0., 0., 1.1),
        (vec![1, 2], false, "top", 0., 1.565, 0.15),
        (vec![1, third], true, "", -0.6, tilt, 1.1),
        (vec![1, 2, third], true, "", -0.6, tilt, 1.1),
        (vec![], false, "", -0.6, tilt, 1.1),
    ] {
        let expected = !name.is_empty();
        app.cam.yaw = yaw;
        app.cam.tilt = elevation;
        app.cam.zoom = zoom;
        app.bench.pick = ids;
        app.dims = dims;
        for i in 0..3 {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.))),
                ..Default::default()
            };
            let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
            if i == 2 {
                let mut labels = vec![];
                for name in ["X 60 mm", "Y 97.5 mm", "Z 46 mm"] {
                    let found = output.shapes.iter().find_map(|s| match &s.shape {
                        Shape::Text(t) if t.galley.text() == name => {
                            Some(Rect::from_min_size(t.pos, t.galley.size()))
                        }
                        _ => None,
                    });
                    assert_eq!(found.is_some(), expected, "{name}");
                    if let Some(rect) = found {
                        let canvas = ctx
                            .data(|d| d.get_temp::<Rect>(Id::new("test-canvas")))
                            .unwrap();
                        assert!(
                            canvas.contains_rect(rect) && rect.bottom() < canvas.bottom() - 70.
                        );
                        assert!(
                            labels
                                .iter()
                                .all(|other| !rect.expand(8.).intersects(*other))
                        );
                        labels.push(rect);
                    }
                }
                if name == "guides" {
                    assert_eq!(
                        labels, previous,
                        "swapping parts should not move the rulers"
                    );
                } else if expected {
                    assert_ne!(labels, previous, "rulers must follow the camera");
                }
                previous = labels;
            }
            if expected && let Some(dir) = std::env::var_os("AXISFRAME_GAP_PREVIEW") {
                let img = render(&rs, &ctx, output);
                if i == 2 {
                    img.save(std::path::Path::new(&dir).join(format!("{name}.png")))
                        .unwrap();
                }
            }
        }
    }
}

#[test]
fn metal_header_labels_survive_theme_switch() {
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Studio::new(&cc);
    let mut settings = Pos2::ZERO;
    let mut bars = vec![];
    for (name, theme, hover) in [
        ("light", ThemePreference::Light, false),
        ("dark", ThemePreference::Dark, false),
        ("hover", ThemePreference::Dark, true),
        ("back", ThemePreference::Light, false),
    ] {
        ctx.set_theme(theme);
        for i in 0..12 {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.))),
                events: vec![Event::PointerMoved(if hover {
                    settings
                } else {
                    pos2(2., 2.)
                })],
                ..Default::default()
            };
            let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
            if let Some(center) = output.shapes.iter().find_map(|item| match &item.shape {
                Shape::Text(t) if t.galley.text() == "设置" => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            }) {
                settings = center;
            }
            let img = render(&rs, &ctx, output);
            if i == 11 {
                let bar = image::imageops::crop_imm(&img, 0, 0, 1408, 62).to_image();
                if let Some(dir) = std::env::var_os("AXISFRAME_HEADER_PREVIEW") {
                    bar.save(std::path::PathBuf::from(dir).join(format!("{name}.png")))
                        .unwrap();
                }
                bars.push(bar);
            }
        }
    }
    // The label strings can be correct while their glyphs sample an old font atlas.
    // Compare the actual ink inside the settings label, including its hovered state.
    assert_ne!(settings, Pos2::ZERO);
    let mask = |idx: usize| {
        image::imageops::crop_imm(
            &bars[idx],
            settings.x as u32 - 13,
            settings.y as u32 - 7,
            26,
            14,
        )
        .to_image()
        .pixels()
        .map(|p| if idx == 0 { p[1] < 128 } else { p[1] > 143 })
        .collect::<Vec<_>>()
    };
    let original = mask(0);
    assert!(original.iter().filter(|&&p| p).count() > 30);
    for idx in [1, 2] {
        let changed = mask(idx)
            .iter()
            .zip(&original)
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed < 30, "Settings glyphs changed in {changed} pixels");
    }
    assert!(bars[0] == bars[3], "Header changed after switching back");
}

#[test]
fn metal_quick_turn_gallery() {
    let ctx = Context::default();
    let rs = render_state();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Studio::new(&cc);
    for (host, shaft) in [(false, false), (true, false), (false, true)] {
        let mut a = Assembly::default();
        let id = if shaft {
            a.add("SHAFT-10-500", V::ZERO)
        } else if host {
            let rod = a.add("SHAFT-10-500", V::ZERO);
            let joint = a.add("EQUAL-CROSS-10-10", V::X * 7.5);
            a.solve(joint, &[rod], SNAP).unwrap();
            joint
        } else {
            a.add("CORNER-3-10", V::ZERO)
        };
        app.replace(Project::free(a.clone()), None);
        app.bench.room_bg = false;
        app.bench.pick = vec![id];
        app.bench.activate = Some(Pane::Props);
        app.dims = false;
        app.cam.zoom = if host {
            4.2
        } else if shaft {
            0.85
        } else {
            1.45
        };
        ctx.set_theme(if host {
            ThemePreference::Dark
        } else {
            ThemePreference::Light
        });
        let mut target = Pos2::ZERO;
        for frame in 0..9 {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1408., 896.))),
                events: match frame {
                    4 => vec![Event::PointerMoved(target)],
                    7 => vec![Event::PointerMoved(pos2(1., 1.))],
                    _ => vec![],
                },
                ..Default::default()
            };
            let output = ctx.run_ui(raw, |ui| app.ui(ui, &mut eframe::Frame::_new_kittest()));
            let labels: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = &s.shape {
                        Some((t.galley.text(), t.pos + t.galley.size() * 0.5))
                    } else {
                        None
                    }
                })
                .collect();
            if frame == 3 {
                let buttons: Vec<_> = labels
                    .iter()
                    .filter(|(name, _)| *name == if host { "-45°" } else { "+90°" })
                    .collect();
                assert_eq!(buttons.len(), if host { 1 } else { 3 });
                target = buttons[usize::from(!host && !shaft)].1;
            }
            if frame == 6 || frame == 8 {
                assert_eq!(
                    labels.iter().any(|(text, _)| text.starts_with("预览 ·")),
                    frame == 6
                );
            }
            let image = render(&rs, &ctx, output);
            if frame == 6
                && let Some(dir) = std::env::var_os("AXISFRAME_TOOLBAR_PREVIEW")
            {
                image
                    .save(std::path::PathBuf::from(dir).join(if shaft {
                        "turn-rod.png"
                    } else if host {
                        "turn-shaft.png"
                    } else {
                        "turn-xyz.png"
                    }))
                    .unwrap();
            }
            assert_eq!(app.project.assembly.as_ref(), Some(&a));
            assert!(app.undo.is_empty());
        }
    }
}

#[test]
fn metal_showcase_share_and_read_only() {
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
    h.click("创建");
    h.tick(vec![]);
    h.click("三层置物架");
    for _ in 0..4 {
        h.tick(vec![]);
    }
    let root = std::env::temp_dir().join(format!("axisframe-share-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    h.app.session_dir = Some(root.clone());
    h.app.library.draft_name = Some("三层置物架".into());
    h.app.bench.pick = vec![1];
    h.app.bench.select_backdrop(Backdrop::Oak);
    h.app.bench.display.background = Color32::from_rgb(32, 35, 38);
    h.tick(vec![]);
    let project = h.app.project.clone();
    let cam = h.app.cam;
    let history = h.app.undo.len();
    h.click("预览");
    h.tick(vec![]);
    assert!(h.app.showcase.is_some());
    assert!(h.labels.contains_key("使用AxisFrame2.0设计"));
    let capture = std::env::var_os("AXISFRAME_SHARE_PREVIEW").is_some();
    h.click("沙发暖光");
    h.tick(vec![]);
    if capture {
        h.ctx
            .data_mut(|d| d.insert_temp(Id::new("mcp-save"), "share-preview"));
        h.tick(vec![]);
    }
    h.click("自动旋转");
    h.tick(vec![]);
    h.click("暂停旋转");
    h.tick(vec![]);
    h.click("推荐");
    h.click("隐藏面板");
    h.tick(vec![]);
    assert!(!h.labels.contains_key("导出"));
    h.key(Key::Escape, Modifiers::NONE);
    h.tick(vec![]);
    assert!(h.labels.contains_key("导出"));
    // Cancelling the folder picker must write nothing.
    h.click("导出");
    assert!(!h.labels.contains_key("图片已保存"));
    let folder = root.join("自选目录");
    std::fs::create_dir(&folder).unwrap();
    let key = Id::new("preview-export-folder");
    h.ctx.data_mut(|d| d.insert_temp(key, folder.clone()));
    let mut saved = Vec::new();
    for (ratio, dims, name) in [
        ("3:4", (1440, 1920), "portrait"),
        ("1:1", (1600, 1600), "square"),
        ("9:16", (1080, 1920), "story"),
        ("16:9", (1920, 1080), "landscape"),
    ] {
        if ratio == "3:4" {
            h.click("显示标题");
            h.click("显示整体尺寸");
        }
        if ratio == "9:16" {
            h.click("纯色");
        }
        if ratio == "16:9" {
            h.click("沙发暖光");
        }
        h.click(ratio);
        h.tick(vec![]);
        h.click("导出");
        h.tick(vec![]);
        assert!(h.labels.contains_key("图片已保存"), "{:?}", h.labels.keys());
        let new: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|p| p.unwrap().path())
            .filter(|p| !saved.contains(p))
            .collect();
        assert_eq!(new.len(), 1);
        let img = image::open(&new[0]).unwrap().into_rgba8();
        assert_eq!(img.dimensions(), dims);
        let y = dims.1 - (dims.0 as f32 * 0.0876).min(dims.1 as f32 * 0.092) as u32;
        let mut accent = 0;
        let mut white = 0;
        for x in dims.0 / 5..dims.0 * 4 / 5 {
            for j in y - 15..y + 15 {
                let pixel = img.get_pixel(x, j);
                accent += usize::from(pixel[1] > 205 && pixel[0] < 190 && pixel[2] < 150);
                white += usize::from(pixel[0] > 210);
            }
        }
        assert!(accent > 60 && white > 700, "{ratio}: {accent}, {white}");
        // The top and bottom artwork should span about three fifths of the
        // exported frame. Count the green underline and the bright footer ink.
        let mut underline = (dims.0, 0);
        let mut footer = (dims.0, 0);
        for (x, j, pixel) in img.enumerate_pixels() {
            if j < dims.1 / 5 && pixel[1] > pixel[0].saturating_add(50) && pixel[1] > 110 {
                underline.0 = underline.0.min(x);
                underline.1 = underline.1.max(x);
            }
            if j.abs_diff(y) < 15 && pixel[0] > 235 && pixel[1] > 235 && pixel[2] > 235 {
                footer.0 = footer.0.min(x);
                footer.1 = footer.1.max(x);
            }
        }
        let span = |(a, b): (u32, u32)| b.saturating_sub(a) as f32 / dims.0 as f32;
        assert!(
            (0.56..0.64).contains(&span(footer)),
            "{ratio} footer {footer:?}"
        );
        // Landscape places the title and dimensions beside each other.
        let expected = if ratio == "16:9" {
            0.25..0.31
        } else {
            0.56..0.64
        };
        assert!(
            expected.contains(&span(underline)),
            "{ratio} title {underline:?}"
        );
        if ratio == "9:16" {
            // A solid background stays flat even when both labels are present.
            for y in [0, dims.1 / 10, dims.1 / 4] {
                assert_eq!(img.get_pixel(0, y).0, [32, 35, 38, 255]);
            }
            assert!(
                img.rows()
                    .take((dims.1 / 5) as usize)
                    .flatten()
                    .any(|p| p[0] > 240)
            );
        }
        if capture {
            std::fs::create_dir_all("qa/share").unwrap();
            std::fs::copy(&new[0], format!("qa/share/{name}.png")).unwrap();
        }
        saved.extend(new);
    }
    if capture {
        h.ctx.set_theme(ThemePreference::Dark);
        h.tick(vec![]);
        h.ctx
            .data_mut(|d| d.insert_temp(Id::new("mcp-save"), "share-saved"));
        h.tick(vec![]);
    }
    h.click("3:4");
    h.click("自动旋转");
    h.tick(vec![]);
    h.click("导出");
    h.tick(vec![]);
    assert!(
        h.labels.contains_key("导出循环视频"),
        "{:?}",
        h.labels.keys()
    );
    if capture {
        h.ctx
            .data_mut(|d| d.insert_temp(Id::new("mcp-save"), "loop-menu"));
        h.tick(vec![]);
    }
    h.click("导出循环视频");
    h.tick(vec![]);
    assert!(h.labels.contains_key("取消导出"), "{:?}", h.labels.keys());
    h.click("取消导出");
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.tick(vec![]);
        if h.labels.contains_key("已取消导出") {
            break;
        }
    }
    assert!(h.labels.contains_key("已取消导出"), "{:?}", h.labels.keys());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 4);
    h.click("导出");
    h.tick(vec![]);
    h.click("导出图片");
    h.tick(vec![]);
    assert!(h.labels.contains_key("图片已保存") && h.labels.contains_key("暂停旋转"));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 5);
    if std::env::var_os("AXISFRAME_LOOP_EXPORT").is_some() {
        std::fs::create_dir_all("qa/loop").unwrap();
        for (ratio, size, name) in [
            ("3:4", (1080, 1440), "AxisFrame"),
            ("1:1", (1080, 1080), "square"),
            ("9:16", (1080, 1920), "story"),
            ("16:9", (1920, 1080), "landscape"),
        ] {
            h.click(ratio);
            h.tick(vec![]);
            assert!(h.labels.contains_key("暂停旋转"));
            h.click("导出");
            h.tick(vec![]);
            h.click("导出循环视频");
            let start = std::time::Instant::now();
            loop {
                h.tick(vec![]);
                if h.labels.contains_key("视频已保存") {
                    break;
                }
                assert!(
                    h.labels.contains_key("取消导出") && start.elapsed().as_secs() < 180,
                    "{:?}",
                    h.labels.keys()
                );
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            assert!(!h.labels.contains_key("复制图片"));
            let path = std::fs::read_dir(&folder)
                .unwrap()
                .map(|p| p.unwrap().path())
                .find(|p| p.extension().is_some_and(|e| e == "mp4"))
                .unwrap();
            let movie = mp4::read_mp4(std::fs::File::open(&path).unwrap()).unwrap();
            let track = &movie.tracks()[&1];
            assert_eq!((track.width(), track.height()), size);
            assert_eq!(track.sample_count(), 600);
            assert_eq!(movie.duration(), std::time::Duration::from_secs(20));
            drop(movie);
            std::fs::copy(&path, format!("qa/loop/{name}.mp4")).unwrap();
            std::fs::remove_file(path).unwrap();
        }
        h.ctx
            .data_mut(|d| d.insert_temp(Id::new("mcp-save"), "loop-saved"));
        h.tick(vec![]);
    }
    h.drag(pos2(550., 440.), pos2(630., 460.), false);
    h.key(Key::Delete, Modifiers::NONE);
    h.key(Key::Z, Modifiers::COMMAND);
    let mut svc = std::mem::take(&mut h.app.mcp);
    svc.init(Some(&root), &h.ctx);
    assert!(
        svc.test_edit(
            &mut h.app,
            "add_parts",
            &serde_json::json!({"parts":[{"sku":"SHAFT-10-500"}]})
        )
        .unwrap_err()
        .contains("Read-only")
    );
    h.app.mcp = svc;
    h.key(Key::Escape, Modifiers::NONE);
    h.tick(vec![]);
    assert!(h.app.showcase.is_none());
    assert_eq!(h.app.project, project);
    assert_eq!(h.app.bench.pick, [1]);
    assert_eq!(cam.yaw, h.app.cam.yaw);
    assert_eq!(h.app.undo.len(), history);
    assert_eq!(h.app.bench.active_backdrop(), Some(Backdrop::Oak));
    h.ctx
        .data_mut(|d| d.insert_temp(key, folder.join("missing")));
    h.click("预览");
    h.tick(vec![]);
    h.click("导出");
    h.tick(vec![]);
    assert!(h.labels.contains_key("导出目录不可用"));
    assert!(!h.labels.contains_key("图片已保存"));
    h.click("退出预览");
    h.tick(vec![]);
    assert!(h.app.showcase.is_none());
    assert_eq!(h.app.project, project);
    std::fs::remove_dir_all(root).unwrap();
}
