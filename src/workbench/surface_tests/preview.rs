// Offscreen regression preview. No window, event loop or desktop capture.
use super::*;
use wgpu as w;

fn render(rs: &egui_wgpu::RenderState, ctx: &Context, output: FullOutput) -> image::RgbaImage {
    let device = &rs.device;
    let queue = &rs.queue;
    let mut renderer = rs.renderer.write();
    for (id, delta) in &output.textures_delta.set {
        renderer.update_texture(device, queue, *id, delta);
    }
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [1408, 896],
        pixels_per_point: output.pixels_per_point,
    };
    let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
    let mut encoder = device.create_command_encoder(&Default::default());
    let buffers = renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
    let [width, height] = screen.size_in_pixels;
    let size = w::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&w::TextureDescriptor {
        label: Some("Toolbar test"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: rs.target_format,
        usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    {
        let pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations {
                    load: w::LoadOp::Clear(w::Color::BLACK),
                    store: w::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    }
    // Width is a multiple of 64 pixels so the row needs no padding.
    let read = device.create_buffer(&w::BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        w::TexelCopyBufferInfo {
            buffer: &read,
            layout: w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        size,
    );
    queue.submit(buffers.into_iter().chain([encoder.finish()]));
    read.slice(..).map_async(w::MapMode::Read, |r| r.unwrap());
    device.poll(w::PollType::wait_indefinitely()).unwrap();
    let mut pixels = read.slice(..).get_mapped_range().to_vec();
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    for id in &output.textures_delta.free {
        renderer.free_texture(id);
    }
    image::RgbaImage::from_raw(width, height, pixels).unwrap()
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
                perspective: true,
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
            app.cam = Camera {
                perspective: true,
                ..Default::default()
            };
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
            ctx.set_theme(ThemePreference::Light);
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
            let view = app.cam.assembly_view(r, app.bench.focus, app.bench.span);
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
                .cam
                .assembly_view(viewport, app.bench.focus, app.bench.span)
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
                141 => "grid-perspective.png",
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
    for (perspective, zoom, tilt) in [
        (false, 0.03, 1.55),
        (false, 35., 0.6),
        (true, 0.32, 0.47),
        (true, 3., 0.73),
    ] {
        let view = Camera {
            perspective,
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
                for y in [if perspective { 640 } else { 0 }, 768] {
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
            "drill", "size", "delete", "rename", "help", "add", "check", "advanced", "align",
            "create", "library", "import", "groups", "array", "level", "prompt",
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
                        uniform: true,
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
                    if key != "groups" && key != "prompt" {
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
        let view = app.cam.assembly_view(rect, app.bench.focus, app.bench.span);
        let pivot = app.project.assembly.as_ref().unwrap().get(1).unwrap().pos;
        (view, pivot, img, snapped)
    };
    frame(vec![]);
    let (view, pivot, _, idle) = frame(vec![]);
    assert!(!idle);
    let center = view.project(pivot);
    let eye = view.eye_at(pivot);
    let side = handles::project_axis(&view, pivot, V::Y.cross(eye)).normalized() * 75.;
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
