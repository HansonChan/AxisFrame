use super::*;

pub(super) fn hover(h: &mut Harness, label: &str) {
    let point = *h
        .labels
        .get(label)
        .unwrap_or_else(|| panic!("no label {label}"));
    h.tick(vec![Event::PointerMoved(point)]);
    h.tick(vec![]);
    h.tick(vec![]);
}

#[test]
fn metal_toolbar_hover_switch_choose_dismiss() {
    let mut h = studio();
    let a = h.a().clone();
    hover(&mut h, "自由");
    assert!(h.labels.contains_key("正视"));
    hover(&mut h, "实体");
    assert!(!h.labels.contains_key("正视"));
    h.click("线框");
    assert!(h.app.bench.wireframe);
    hover(&mut h, "线框");
    h.click("标签");
    assert!(h.app.bench.show_tags && h.app.bench.wireframe);
    hover(&mut h, "客厅");
    assert!(h.labels.contains_key("上传照片"));
    hover(&mut h, "移动");
    assert!(!h.labels.contains_key("上传照片"));
    h.click("旋转");
    assert!(h.app.bench.edit.tool == Tool::Rotate);
    hover(&mut h, "操作");
    hover(&mut h, "指定方向");
    hover(&mut h, "沿 Z 轴");
    // Staying in the dropdown for longer than the exit delay keeps it open.
    for _ in 0..15 {
        h.tick(vec![]);
    }
    assert!(Popup::is_any_open(&h.ctx));
    h.click("沿 Z 轴");
    assert_eq!(h.app.bench.mode, 3);
    assert!(!Popup::is_any_open(&h.ctx));
    hover(&mut h, "展示");
    assert!(h.labels.contains_key("客厅背景"));
    h.tick(vec![Event::PointerMoved(pos2(640., 530.))]);
    assert!(Popup::is_any_open(&h.ctx));
    for _ in 0..15 {
        h.tick(vec![]);
    }
    assert!(!Popup::is_any_open(&h.ctx));
    hover(&mut h, "自由");
    h.key(Key::Escape, Modifiers::NONE);
    assert!(!Popup::is_any_open(&h.ctx));
    hover(&mut h, "展示");
    hover(&mut h, "自由");
    h.click("正视");
    assert_eq!(h.app.cam.yaw, 0.);
    assert_eq!(h.app.cam.tilt, 0.);
    hover(&mut h, "点击");
    assert!(Popup::is_any_open(&h.ctx));
    assert!(!h.app.bench.edit.box_mode);
    h.click("框选");
    assert!(h.app.bench.edit.box_mode);
    h.key(Key::R, Modifiers::NONE);
    h.key(Key::V, Modifiers::NONE);
    assert!(!h.app.bench.edit.box_mode && h.app.bench.edit.tool == Tool::Rotate);
    assert_eq!(h.a(), &a);
}

#[test]
fn metal_toolbar_submenus_and_drag_guard() {
    let mut h = studio();
    h.click("R-001");
    hover(&mut h, "操作");
    hover(&mut h, "翻转与旋转");
    hover(&mut h, "垂直翻转");
    for _ in 0..15 {
        h.tick(vec![]);
    }
    assert!(h.labels.contains_key("垂直翻转"));
    h.key(Key::Escape, Modifiers::NONE);
    let scene = h.a().clone();
    let from = h.labels["精密光轴"];
    let to = h.labels["展示"];
    h.drag(from, to, false);
    assert_eq!(h.a(), &scene);
    assert!(!h.labels.contains_key("客厅背景"));
    hover(&mut h, "操作");
    hover(&mut h, "展示");
    assert!(h.labels.contains_key("客厅背景"));
    hover(&mut h, "自定");
    assert!(h.labels.contains_key("客厅背景"));
}

#[test]
fn metal_arrow_tips_constrain_drag_and_undo() {
    for (k, axis) in AXES.iter().enumerate() {
        let mut h = studio();
        let mut a = Assembly::default();
        let id = a.add("SHAFT-10-500", V::ZERO);
        h.app.replace(Project::free(a.clone()), None);
        h.app.bench.pick = vec![id];
        h.tick(vec![]);
        h.tick(vec![]);
        let view = h.view();
        let origin = view.project(V::ZERO);
        let dir = handles::project_axis(&view, *axis).normalized();
        let at = origin + dir * 65.;
        h.drag(at, at + dir * 24. + dir.rot90() * 12., false);
        let moved = h.a().get(id).unwrap().pos;
        assert!(
            moved[k] > 1. && moved.cross(*axis).length() < 0.001,
            "{k} {moved:?}"
        );
        assert_eq!(h.a().get(id).unwrap().size, a.get(id).unwrap().size);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &a);
    }
}

#[test]
fn metal_overlap_button_focus_and_recheck() {
    let mut h = studio();
    h.size = vec2(1190., 720.);
    let mut a = Assembly::default();
    let x = a.add("PANEL-001", V::ZERO);
    let y = a.add("PANEL-001", V::X * 60.);
    a.get_mut(y).unwrap().hidden = true;
    h.app.replace(Project::free(a.clone()), None);
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("P-001");
    h.click("属性");
    assert!(h.labels.contains_key("打孔"));
    h.click("检查零件重叠");
    for _ in 0..24 {
        h.tick(vec![]);
        if h.labels.contains_key("查看位置") {
            break;
        }
    }
    h.tick(vec![]);
    h.tick(vec![]);
    assert!(h.labels.contains_key("发现 1 组零件可能重叠"));
    h.click("查看位置");
    assert_eq!(h.app.bench.pick, vec![y, x]);
    assert_eq!(h.app.bench.visible(h.a()).parts.len(), 2);
    assert_eq!(h.a(), &a);
    assert!(h.app.undo.is_empty());
    h.key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app.bench.visible(h.a()).parts.len(), 1);
    h.app
        .project
        .assembly
        .as_mut()
        .unwrap()
        .get_mut(y)
        .unwrap()
        .pos
        .x = 1500.;
    h.click("检查零件重叠");
    for _ in 0..24 {
        h.tick(vec![]);
        if h.labels.contains_key("没有发现零件重叠") {
            break;
        }
    }
    assert!(h.labels.contains_key("没有发现零件重叠"));
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("关闭");
    assert!(!h.app.bench.display.check_open);
}
#[test]
fn metal_right_click_preserves_blank_selection_and_targets_one_part() {
    let mut h = studio();
    h.key(Key::Num1, Modifiers::NONE);
    h.key(Key::A, Modifiers::COMMAND);
    let r = h.view().rect;
    let empty = r.left_top() + vec2(46., 153.);
    let pt = h.view().project(h.a().get(1).unwrap().pos);
    h.right(empty);
    assert!(h.labels.contains_key("画布操作") && !h.labels.contains_key("组件操作"));
    assert_eq!(h.app.bench.pick.len(), 10);
    h.click("清除选择");
    assert!(h.app.bench.pick.is_empty());
    h.key(Key::A, Modifiers::COMMAND);
    h.right(pt);
    assert!(h.labels.contains_key("组件操作") && h.labels.contains_key("快捷旋转"));
    assert_eq!(h.app.bench.pick.len(), 10);
    h.click("编组");
    assert!(h.a().parts.iter().all(|p| p.group.is_some()));
    h.right(pt);
    h.click("解除编组");
    assert!(h.a().parts.iter().all(|p| p.group.is_none()));
    h.drag(pt, pt, false);
    assert_eq!(h.app.bench.pick, vec![1]);
    h.right(empty);
    h.click("清除选择");
    h.right(pt);
    assert_eq!(h.app.bench.pick, vec![1]);
    let assembled = h.a().clone();
    h.click("+90°");
    assert_eq!(h.a(), &assembled);
    assert!(h.app.bench.tip.contains("断开"));
    h.key(Key::Escape, Modifiers::NONE);
    h.right(pt);
    h.click("复制");
    h.right(empty);
    h.click("粘贴");
    assert_eq!(h.a().parts.len(), 11);
    h.right(empty);
    h.click("十字型连接件");
    assert_eq!(h.a().parts.len(), 12);
}
#[test]
fn metal_anchored_picker_uses_hit_depth() {
    let mut h = studio();
    h.app.snap = false;
    h.key(Key::Num1, Modifiers::NONE);
    let pos = h.view().project(h.a().get(1).unwrap().pos) + vec2(0., 18.);
    let (id, point) = h.view().hit_point(h.a(), pos).unwrap();
    h.right(pos);
    h.click("在此添加组件");
    for _ in 0..3 {
        h.tick(vec![]);
    }
    assert_eq!(h.app.bench.edit.picker.as_ref().unwrap().0, id);
    let target = h.labels["精密光轴"];
    // The library and the picker show the same part. Hit the modal's own row.
    let at = h
        .ctx
        .data(|d| d.get_temp::<Pos2>(Id::new(("picker", START[0]))))
        .unwrap_or(target);
    h.drag(at, at, false);
    assert!(h.app.bench.edit.picker.is_none());
    assert_eq!(h.a().parts.len(), 11);
    assert!(h.a().parts.last().unwrap().pos.distance(point) < 0.01);
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a().parts.len(), 10);
}
#[test]
fn metal_template_resize_is_one_undo_step() {
    let mut h = studio();
    h.click("创建");
    h.tick(vec![]);
    h.click("三层置物架");
    for _ in 0..3 {
        h.tick(vec![]);
    }
    let old = h.a().clone();
    let pick = h.app.bench.pick.clone();
    let before = old.selected_size(&pick);
    h.click("属性");
    h.click("整体尺寸");
    for _ in 0..3 {
        h.tick(vec![]);
    }
    let field = h
        .ctx
        .data(|d| d.get_temp::<Pos2>(Id::new(("overall", 0usize))).unwrap());
    h.drag(field, field + vec2(64., 0.), false);
    assert_eq!(&old, h.a());
    h.click("应用尺寸");
    let ratio = h.a().selected_size(&pick) / before;
    assert!(
        ratio.x > 1. && (ratio.y - 1.).abs() < 0.0001 && (ratio.z - 1.).abs() < 0.0001,
        "{ratio:?} {:?}",
        h.app.bench.edit.resize.as_ref().and_then(|s| s.error)
    );
    let dx = h.a().selected_size(&pick).x - before.x;
    for (p, q) in old.parts.iter().zip(&h.a().parts) {
        assert_eq!((p.scale, p.basis, p.rot), (q.scale, q.basis, q.rot));
        if p.def().panel() {
            assert!((q.size.x - p.size.x - dx).abs() < 0.001);
            assert_eq!((p.size.y, p.size.z), (q.size.y, q.size.z));
            for (b, c) in p.bores.iter().zip(&q.bores) {
                assert_eq!(b.diameter, c.diameter);
                assert_eq!(c.nearest_corner().offsets(c, q), [36., 36.]);
            }
        } else {
            assert_eq!(p.size, q.size);
            assert!(((p.pos.x - q.pos.x).abs() - dx * 0.5).abs() < 0.001);
        }
    }
    assert_eq!(h.a().links, old.links);
    assert_eq!(h.a().stale_count(), 0);
    assert_eq!(h.app.undo.len(), 1);
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &old);
}

#[test]
fn metal_check_board_preview_apply_and_undo() {
    let mut h = studio();
    let mut a = Assembly::default();
    let panel = a.add("PANEL-001", V::ZERO);
    a.add("SHAFT-10-500", V::X * 50.);
    a.add("SHAFT-10-500", V::X * (-50.));
    h.app.replace(Project::free(a.clone()), None);
    for _ in 0..3 {
        h.tick(vec![]);
    }
    h.click("检查零件重叠");
    for _ in 0..35 {
        h.tick(vec![]);
        if h.labels.contains_key("预览打孔") {
            break;
        }
    }
    h.tick(vec![]);
    h.tick(vec![]);
    assert!(h.labels.contains_key("1 块板需要打孔，共 2 处"));
    assert!(!h.labels.contains_key("目前无需调整。"));
    h.click("预览打孔");
    for _ in 0..4 {
        h.tick(vec![]);
    }
    assert_eq!(h.a(), &a);
    assert!(h.labels.contains_key("已按光轴预览 2 个孔"));
    h.click("应用打孔");
    assert_eq!(h.a().get(panel).unwrap().bores.len(), 2);
    assert_eq!(h.a().links.len(), 2);
    assert!(h.a().clashes().is_empty());
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &a);
}

#[test]
fn metal_display_palette_room_and_preview() {
    let mut h = studio();
    hover(&mut h, "展示");
    for (label, color) in [
        ("深灰", Color32::from_gray(56)),
        ("白", Color32::WHITE),
        ("浅灰", Color32::from_rgb(241, 243, 245)),
    ] {
        h.click(label);
        assert!(!h.app.bench.room_bg);
        assert_eq!(h.app.bench.display.background, color);
    }
    h.click("客厅背景");
    assert!(h.app.bench.room_bg);
    h.click("拆开预览");
    h.tick(vec![]);
    assert!(h.labels.contains_key("还原装配"));
    h.click("还原装配");
    assert!(!h.app.bench.display.exploding());
    h.click("拆开预览");
    h.tick(vec![]);
    assert!(!h.labels.contains_key("还原装配"));
    assert!(h.labels.contains_key("选择参考图…"));
}

#[test]
fn metal_gap_switch_persists_without_changing_dimensions_or_selection() {
    let mut h = studio();
    let path = std::env::temp_dir().join(format!("axisframe-gap-{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{"english":false,"dark":false,"rgb":[32,48,60],"room":true}"#,
    )
    .unwrap();
    h.app.restore_preferences(&h.ctx, path.clone());
    let mut a = Assembly::default();
    a.add("PANEL-001", V::ZERO);
    a.add("PANEL-001", V::Y * 88.);
    let project = Project::free(a);
    h.app.replace(project.clone(), None);
    h.app.bench.pick = vec![1, 2];
    h.app.dims = true;
    h.tick(vec![]);
    h.tick(vec![]);
    hover(&mut h, "展示");
    assert!(h.labels.contains_key("Y 76 mm"));
    h.click("显示间距开关");
    assert!(!h.labels.contains_key("Y 76 mm") && !h.labels.contains_key("X 0   ·   Z 0 mm"));
    assert!(h.app.dims && h.labels.contains_key("H  100"));
    assert_eq!(h.app.bench.pick, [1, 2]);
    assert_eq!(h.app.project, project);
    assert!(h.app.undo.is_empty());

    let mut reopened = studio();
    reopened
        .app
        .restore_preferences(&reopened.ctx, path.clone());
    reopened.app.replace(project, None);
    reopened.app.bench.pick = vec![1, 2];
    reopened.app.dims = false;
    reopened.tick(vec![]);
    reopened.tick(vec![]);
    assert!(!reopened.app.bench.show_gaps && !reopened.labels.contains_key("Y 76 mm"));
    hover(&mut reopened, "展示");
    reopened.click("显示间距");
    assert!(reopened.labels.contains_key("Y 76 mm"));
    assert!(!reopened.app.dims);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn metal_tags_switch_is_independent_of_mode_and_selection() {
    let mut h = studio();
    let original = h.app.project.clone();
    h.app.bench.solo = true;
    h.app.bench.pick = vec![1];
    for _ in 0..4 {
        h.tick(vec![]);
    }
    assert!(!h.labels.contains_key("R-001"));
    hover(&mut h, "实体");
    h.click("标签");
    assert!(h.app.bench.show_tags && !h.app.gpu.wireframe);
    assert!(h.labels.contains_key("R-001") && h.labels.contains_key("R-003"));
    h.click("标签开关");
    assert!(!h.app.bench.show_tags && !h.app.gpu.wireframe);
    assert!(!h.labels.contains_key("R-001") && !h.labels.contains_key("R-003"));
    h.click("标签");
    h.click("线框");
    assert!(h.app.bench.show_tags && h.app.gpu.wireframe);
    h.app.bench.pick = vec![1, 3];
    hover(&mut h, "线框");
    assert!(h.labels.contains_key("R-001") && h.labels.contains_key("R-003"));
    h.click("标签");
    assert!(!h.app.bench.show_tags && h.app.gpu.wireframe);
    assert!(!h.labels.contains_key("R-001") && !h.labels.contains_key("R-003"));
    assert_eq!(h.app.bench.pick, vec![1, 3]);
    assert_eq!(h.app.project, original);
    assert!(h.app.undo.is_empty());
}

#[test]
fn metal_public_templates_are_independent_assemblies() {
    let mut h = studio();
    h.size = vec2(1190., 720.);
    for (name, file, count) in [
        (
            "洞洞板支架",
            include_str!("../../../assets/templates/洞洞板支架.axisframe"),
            17,
        ),
        (
            "大行自行车架",
            include_str!("../../../assets/templates/大行自行车架.axisframe"),
            41,
        ),
    ] {
        let expected = decode(file).unwrap();
        for attempt in 0..2 {
            h.click("创建");
            h.tick(vec![]);
            assert!(h.labels.contains_key("公共模板"));
            assert_eq!(h.labels["洞洞板支架"].y, h.labels["大行自行车架"].y);
            assert_eq!(h.labels["洞洞板支架"].y, h.labels["三层置物架"].y);
            h.click(name);
            h.tick(vec![]);
            assert!(!h.app.library.has_dialog());
            assert!(h.app.path.is_none() && h.app.undo.is_empty());
            assert_eq!(h.app.project, expected);
            assert!(h.a().reference.is_none() && h.a().valid());
            assert_eq!(h.a().parts.len(), count);
            assert_eq!(h.app.bench.pick.len(), count);
            assert_eq!(decode(&encode(&h.app.project)).unwrap(), expected);
            if attempt == 0 {
                // Simulate saving a changed copy, then create from the same template again.
                h.app.project.assembly.as_mut().unwrap().parts[0].locked ^= true;
                h.app.saved = h.app.project.clone();
                assert_ne!(h.app.project, expected);
            }
        }
    }
}

#[test]
fn metal_stock_and_local_templates_open_as_copies() {
    for (name, p) in Project::shelf_presets() {
        let mut h = studio();
        h.click("创建");
        h.tick(vec![]);
        h.click(name);
        h.tick(vec![]);
        assert_eq!(h.app.project, p.catalog_shelf().unwrap());
        assert_eq!(h.app.bench.pick.len(), h.a().parts.len());
        assert!(h.app.path.is_none());
    }
    let Some(dir) = std::env::var_os("AXISFRAME_TEST_LOCAL_TEMPLATES") else {
        return;
    };
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "axisframe") {
            continue;
        }
        let mut h = studio();
        let data = std::fs::read(&path).unwrap();
        let expected = crate::model::read(&path).unwrap();
        h.click("创建");
        h.tick(vec![]);
        let name = path.file_stem().unwrap().to_str().unwrap();
        let personal = format!("{name}（个人）");
        h.click(if h.labels.contains_key(&personal) {
            &personal
        } else {
            name
        });
        h.tick(vec![]);
        h.tick(vec![]);
        assert_eq!(h.app.project, expected);
        assert!(h.app.path.is_none());
        assert_eq!(std::fs::read(&path).unwrap(), data);
    }
}

#[test]
fn metal_group_buttons_reopen_ungroup_and_undo() {
    let mut h = studio();
    h.size = vec2(1190., 720.);
    h.app.bench.pick = vec![1, 3];
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("属性");
    h.click("编组");
    let g = h.a().get(1).unwrap().group.unwrap();
    assert_eq!(h.a().get(3).unwrap().group, Some(g));
    h.tick(vec![]);
    h.click("零件列表");
    assert!(h.labels.contains_key("我的编组"));
    let saved = crate::model::encode(&h.app.project);
    h.app.replace(crate::model::decode(&saved).unwrap(), None);
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("R-001");
    assert_eq!(h.app.bench.pick.len(), 2);
    h.click("属性");
    h.tick(vec![]);
    h.click("解除编组");
    assert!(h.a().parts.iter().all(|p| p.group.is_none()));
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a().get(3).unwrap().group, Some(g));
    h.app.bench.pick = vec![1];
    h.key(Key::G, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(h.a().parts.iter().all(|p| p.group.is_none()));
}

#[test]
fn metal_dialog_blocks_canvas_and_cancels_drafts() {
    let mut h = studio();
    h.size = vec2(1190., 720.);
    h.app.bench.pick = vec![1, 3];
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("属性");
    h.click("整体尺寸");
    h.tick(vec![]);
    h.tick(vec![]);
    let old = h.a().clone();
    let pos = pos2(65., 240.);
    h.drag(pos, pos, false);
    assert!(h.app.bench.edit.resize.is_some());
    h.key(Key::Backspace, Modifiers::NONE);
    assert_eq!(h.a(), &old);
    assert!(!h.app.bench.edit.confirm_delete);
    h.key(Key::Escape, Modifiers::NONE);
    assert!(h.app.bench.edit.resize.is_none());
    h.app.show_templates();
    h.tick(vec![]);
    h.tick(vec![]);
    h.key(Key::G, Modifiers::COMMAND);
    assert_eq!(h.a(), &old);
    h.key(Key::Escape, Modifiers::NONE);
    assert!(!h.app.library.has_dialog());
}

#[test]
fn metal_shelf_flow() {
    let mut h = studio();
    let mut a = Assembly::default();
    let mut ids = vec![];
    for (sku, y) in [
        ("SHAFT-10-500", 250.),
        ("ROUND-BASE-10-D49", 10.),
        ("LIMITER-D10-B10-OD30", 51.),
        ("LIMITER-D10-B10-OD30", 441.),
    ] {
        ids.push(a.add(sku, V::new(-260., y, -110.)));
    }
    h.app.replace(Project::free(a.clone()), None);
    h.app.bench.pick = ids;
    let settle = |h: &mut Harness| {
        for _ in 0..5 {
            h.tick(vec![])
        }
    };
    settle(&mut h);
    h.click("连接全部 · 3 处");
    assert_eq!(h.a().links.len(), 3);
    assert_eq!(h.a().parts, a.parts);
    h.click("属性");
    h.click("矩形排列");
    settle(&mut h);
    let Some(shelf::ShelfEdit::Array { pitch, .. }) = &mut h.app.bench.shelf.draft else {
        panic!()
    };
    *pitch = [520., 220.];
    settle(&mut h);
    h.click("创建排列");
    settle(&mut h);
    assert_eq!(h.a().links.len(), 12);
    assert_eq!(h.a().parts.len(), 16);
    let mut a = h.a().clone();
    let low = a.add("PANEL-001", V::Y * 80.);
    a.get_mut(low).unwrap().size = V::new(600., 18., 300.);
    h.app.bench.pick = vec![low];
    h.app.bench.insert(&mut a, "PANEL-001", false);
    let high = h.app.bench.pick[0];
    assert_eq!(a.get(high).unwrap().size, a.get(low).unwrap().size);
    a.get_mut(high).unwrap().pos.y = 455.;
    h.app.replace(Project::free(a), None);
    h.app.bench.pick = vec![low];
    h.app.bench.activate = Some(Pane::Props);
    settle(&mut h);
    h.click("层板定位");
    settle(&mut h);
    h.click("落在限位器上");
    h.click("应用位置");
    settle(&mut h);
    assert_eq!(h.a().get(low).unwrap().pos.y, 65.);
    let before = h.a().clone();
    h.click("按光轴打孔 · 8 处");
    settle(&mut h);
    assert_eq!(h.a().links.len(), 20);
    assert!(h.a().clashes().is_empty());
    assert!(h.a().valid());
    let complete = h.a().clone();
    let (below, _, rings) = complete.level_refs(high, |_| true);
    assert_eq!(below, Some((low, 74.)));
    assert_eq!(rings.len(), 4);
    assert_eq!(complete.get(high).unwrap().aabb().0.y - 74., 372.);
    let project = Project::free(complete.clone());
    assert_eq!(
        crate::model::decode(&crate::model::encode(&project)).unwrap(),
        project
    );
    let csv = project.csv();
    assert!(csv.contains("距左 40 mm，距上 40 mm"));
    assert!(!csv.contains("Δ"));
    let bytes = crate::export::workbook(&complete).unwrap();
    if let Some(dir) = std::env::var_os("AXISFRAME_SHELF_TEST") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::write(dir.join("rack.xlsx"), bytes).unwrap();
        std::fs::write(dir.join("rack.csv"), csv).unwrap();
        std::fs::write(dir.join("rack.axisframe"), crate::model::encode(&project)).unwrap();
    }
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &before);
    h.app.replace(project, None);
    h.app.bench.pick = vec![high];
    h.app.bench.activate = Some(Pane::Props);
    settle(&mut h);
    h.click("层板定位");
    settle(&mut h);
    h.click("层间净空");
    if let Some(shelf::ShelfEdit::Height { mode, gap, .. }) = &mut h.app.bench.shelf.draft {
        assert_eq!(*mode, 1);
        assert_eq!(*gap, 372.);
        *gap = 342.;
    } else {
        panic!()
    }
    settle(&mut h);
    h.click("应用位置");
    settle(&mut h);
    assert_eq!(h.a().get(high).unwrap().pos.y, 425.);
    assert_eq!(h.a().links.len(), 20);
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &complete);
    let mut shifted = complete.clone();
    shifted.set_level(high, 416., &rings).unwrap();
    assert!(
        rings
            .iter()
            .all(|&r| (shifted.get(r).unwrap().aabb().1.y - 416.).abs() < 0.01)
    );
    assert_eq!(shifted.links.len(), 20);
    assert!(shifted.clashes().is_empty());
    shifted.get_mut(rings[0]).unwrap().locked = true;
    let old = shifted.clone();
    assert!(shifted.set_level(high, 410., &rings).is_err());
    assert_eq!(shifted, old);
}

#[test]
fn metal_rotate_selection_about_shared_center_with_each_ring() {
    let mut h = studio();
    let mut scene = Assembly::default();
    let offset = V::new(110., 0., 55.);
    let left = scene.add("SHAFT-10-500", -offset);
    let right = scene.add("SHAFT-10-500", offset);
    h.app.replace(Project::free(scene.clone()), None);
    h.tick(vec![]);
    h.key(Key::Num1, Modifiers::NONE);
    for (axis, from, to) in [
        (0, vec2(0., -29.), vec2(0., 30.)),
        (1, vec2(-29., 0.), vec2(30., 0.)),
        (2, vec2(53., 53.), vec2(75., 0.)),
    ] {
        // Undo clears the selection and returns to Move.
        h.app.bench.pick = vec![left, right];
        h.key(Key::R, Modifiers::NONE);
        let center = h.view().project(V::ZERO);
        h.drag(center + from, center + to, false);
        assert_eq!(h.app.bench.edit.rotation_axis, axis);
        let q = glam::Quat::from_axis_angle(AXES[axis], std::f32::consts::FRAC_PI_4);
        for id in [left, right] {
            let part = h.a().get(id).unwrap();
            assert!(
                part.pos.distance(q * scene.get(id).unwrap().pos) < 0.01,
                "axis {axis}: {:?}",
                part.pos
            );
            assert!(part.q().dot(q).abs() > 0.9999);
        }
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &scene);
    }
}

#[test]
fn metal_quick_rotate_half_steps_in_both_menus() {
    let mut h = studio();
    h.key(Key::Num1, Modifiers::NONE);
    let mut before = Assembly::default();
    before.add("SHAFT-10-500", V::ZERO);
    h.app.replace(Project::free(before.clone()), None);
    h.tick(vec![]);
    h.tick(vec![]);
    let pt = h.view().project(V::Y * 60.);
    for (label, degrees) in [("-45°", -45_f32), ("+45°", 45.)] {
        h.right(pt);
        let buttons = ["-90°", "-45°", "+45°", "+90°"].map(|text| h.labels[text]);
        for pair in buttons.windows(2) {
            assert!(pair[1].x - pair[0].x > 34. && (pair[1].y - pair[0].y).abs() < 1.);
        }
        h.click(label);
        let q = glam::Quat::from_rotation_x(degrees.to_radians());
        assert!(h.a().get(1).unwrap().q().dot(q).abs() > 0.9999);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &before);
    }
    h.click("零件列表");
    h.tick(vec![]);
    h.click("R-001");
    hover(&mut h, "操作");
    hover(&mut h, "翻转与旋转");
    h.click("+45°");
    assert!(
        h.a()
            .get(1)
            .unwrap()
            .q()
            .dot(glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_4))
            .abs()
            > 0.9999
    );
}

#[test]
fn metal_free_view_shortcuts_and_reset() {
    let mut h = studio();
    let project = h.app.project.clone();
    let angles = |h: &Harness| (h.app.cam.yaw, h.app.cam.tilt);
    assert_eq!(angles(&h), Camera::ISO);
    let start = h.view().rect.left_center() + vec2(58., 0.);
    h.drag(start, start + vec2(36., 18.), false);
    assert_ne!(angles(&h), Camera::ISO);
    hover(&mut h, "自由");
    assert!(!h.labels.contains_key("透视投影"));
    assert!(!h.labels.contains_key("等轴测"));
    h.click("重置视角");
    assert_eq!(angles(&h), Camera::ISO);
    hover(&mut h, "自由");
    h.click("正视");
    assert_eq!(angles(&h), (0., 0.));
    h.key(Key::Num0, Modifiers::NONE);
    assert_eq!(angles(&h), Camera::ISO);
    assert_eq!(h.app.project, project);
    assert!(h.app.undo.is_empty());
    h.key(Key::Num3, Modifiers::NONE);
    h.app.replace(Project::free(Assembly::demo()), None);
    assert_eq!(angles(&h), Camera::ISO);
}

#[test]
fn metal_fit_button_fills_canvas_at_current_angle() {
    let mut h = studio();
    let mut a = Assembly::default();
    let id = a.add("SHAFT-10-500", V::ZERO);
    a.get_mut(id).unwrap().rot.z = 90.;
    let hidden = a.add("PANEL-001", V::X * 7000.);
    a.get_mut(hidden).unwrap().hidden = true;
    h.app.replace(Project::free(a.clone()), None);
    h.app.bench.pick = vec![id];
    for (size, zoom) in [(vec2(1190., 720.), 5.64), (vec2(1680., 920.), 1.)] {
        h.size = size;
        h.app.cam = Camera {
            yaw: 0.,
            tilt: 0.,
            zoom,
            pan: vec2(135., -70.),
        };
        for _ in 0..4 {
            h.tick(vec![]);
        }
        h.click("适配全图");
        let v = h.view();
        let fitted = handles::projected(&v, a.get(id).unwrap());
        eprintln!(
            "Fit test {:?} -> zoom {} pan {:?}, projected {:?} canvas {:?}",
            size, h.app.cam.zoom, h.app.cam.pan, fitted, v.rect
        );
        assert!(fitted.center().distance(v.rect.center()) < 4.);
        assert!(fitted.width() > v.rect.width() * 0.82 && fitted.width() < v.rect.width());
        assert_eq!((h.app.cam.yaw, h.app.cam.tilt), (0., 0.));
        assert_eq!(h.app.bench.pick, vec![id]);
        assert_eq!(h.a(), &a);
        assert!(h.app.undo.is_empty());
    }
}

#[test]
fn metal_create_chooser_keeps_project_until_choice() {
    let mut h = studio();
    h.size = vec2(1190., 720.);
    h.click("R-001");
    let original = h.app.project.clone();
    let initial = h.app.bench.pick.clone();
    let path = h.app.path.clone();
    for escape in [false, true] {
        assert!(!h.labels.contains_key("从模板创建"));
        h.click("创建");
        h.tick(vec![]);
        assert!(h.app.library.creating());
        assert!(h.labels.contains_key("空白工程"));
        for (name, _) in Project::shelf_presets() {
            assert!(h.labels.contains_key(name));
        }
        h.key(Key::Backspace, Modifiers::NONE);
        assert!(!h.app.bench.edit.confirm_delete);
        if escape {
            h.key(Key::Escape, Modifiers::NONE);
        } else {
            h.click("取消");
        }
        h.tick(vec![]);
        assert!(!h.app.library.has_dialog());
        assert_eq!(h.app.project, original);
        assert_eq!(h.app.path, path);
        assert_eq!(h.app.bench.pick, initial);
        assert!(h.app.undo.is_empty());
    }
    h.click("创建");
    h.tick(vec![]);
    h.click("空白工程");
    h.tick(vec![]);
    assert!(!h.app.library.has_dialog() && h.a().parts.is_empty());
    assert!(h.app.path.is_none());
}

#[test]
fn metal_group_drag_snap_and_undo() {
    let mut h = studio();
    let mut scene = Assembly::default();
    let rod = scene.add("SHAFT-10-500", -V::X * 100.);
    let base = scene.add("ROUND-BASE-10-D49", V::new(-100., -230., 0.));
    scene.solve(base, &[rod], SNAP).unwrap();
    for p in &mut scene.parts {
        p.group = Some(1);
    }
    let target = scene.add("LIMITER-D10-B10-OD30", V::new(100., 50., 0.));
    h.app.replace(Project::free(scene.clone()), None);
    h.tick(vec![]);
    h.key(Key::Num1, Modifiers::NONE);
    for snap in [false, true] {
        h.app.snap = snap;
        let v = h.view();
        let from = v.project(V::new(-100., 140., 0.));
        let to = v.project(V::new(95., 140., 0.));
        h.drag(from, to, false);
        assert_eq!(
            h.a().links.len(),
            if snap { 2 } else { 1 },
            "{}",
            h.app.bench.tip
        );
        assert_eq!(h.a().get(target), scene.get(target));
        for id in [rod, base] {
            let delta = h.a().get(id).unwrap().pos - scene.get(id).unwrap().pos;
            assert!(
                delta.abs_diff_eq(V::X * if snap { 200. } else { 195. }, 0.1),
                "{delta:?}"
            );
        }
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &scene);
    }
}

#[test]
fn metal_multi_context_align_to_last_and_undo() {
    let mut h = studio();
    let mut scene = Assembly::default();
    let first = scene.add("SHAFT-10-500", V::new(-130., -60., 15.));
    let last = scene.add("SHAFT-10-500", V::new(90., 20., 5.));
    scene.get_mut(last).unwrap().size.y = 300.;
    h.app.replace(Project::free(scene.clone()), None);
    h.tick(vec![]);
    h.key(Key::Num1, Modifiers::NONE);
    h.key(Key::A, Modifiers::COMMAND);
    let pt = h.view().project(scene.get(first).unwrap().pos);
    h.right(pt);
    for label in [
        "左对齐",
        "X 居中",
        "右对齐",
        "底对齐",
        "Y 居中",
        "顶对齐",
        "后对齐",
        "Z 居中",
        "前对齐",
        "对齐并等长",
    ] {
        assert!(h.labels.contains_key(label), "{label}");
    }
    h.click("顶对齐");
    assert_eq!(h.a().get(last), scene.get(last));
    assert_eq!(h.a().get(first).unwrap().pos, V::new(-130., -80., 15.));
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &scene);
}

#[test]
fn metal_dark_menu_and_dialog_roundtrip() {
    let mut h = studio();
    let original = h.app.project.clone();
    let bg = h.app.bench.background();
    for (button, dark) in [("深色", true), ("浅色", false)] {
        h.click("设置");
        h.tick(vec![]);
        h.tick(vec![]);
        h.click(button);
        h.tick(vec![]);
        assert_eq!(h.ctx.global_style().visuals.dark_mode, dark);
        h.click("关闭");
        h.tick(vec![]);
        for (item, option) in [
            ("自由", "正视"),
            ("实体", "标签"),
            ("客厅", "上传照片"),
            ("点击", "框选"),
            ("移动", "旋转"),
            ("操作", "指定方向"),
            ("展示", "显示间距"),
        ] {
            hover(&mut h, item);
            assert!(h.labels.contains_key(option), "{item} / {option}");
        }
        assert!(h.labels.contains_key(if dark { "默认" } else { "浅灰" }));
        h.key(Key::Escape, Modifiers::NONE);
        h.click("创建");
        h.tick(vec![]);
        h.tick(vec![]);
        assert!(h.labels.contains_key("公共模板"));
        h.click("取消");
        h.tick(vec![]);
        assert_eq!(h.app.bench.background(), bg);
        assert_eq!(h.app.project, original);
    }
}

#[test]
fn metal_resize_handle_preserves_corner_and_three_shaft_bores() {
    let mut h = studio();
    let mut a = Assembly::default();
    let corner = a.add("CORNER-3-10", V::ZERO);
    let x = a.add("SHAFT-10-500", -V::X * 260.);
    a.get_mut(x).unwrap().rot.z = -90.;
    let y = a.add("SHAFT-10-500", V::Y * 240.);
    let z = a.add("SHAFT-10-500", V::Z * 260.);
    a.get_mut(z).unwrap().rot.x = 90.;
    assert_eq!(
        a.solve(corner, &[x, y, z], crate::assembly::SNAP)
            .unwrap()
            .len(),
        3
    );
    let pick = vec![corner, x, y, z];
    let before = a.selected_size(&pick);
    h.app.project = Project::free(a.clone());
    h.app.bench.pick = pick.clone();
    h.app.bench.fit(&a);
    h.tick(vec![]);
    h.key(Key::S, Modifiers::NONE);
    let handle = h.view().project(a.pivot(&pick)) + vec2(55., -55.);
    h.drag(handle, handle + vec2(15., -15.), false);
    let ratio = h.a().selected_size(&pick) / before;
    assert!(
        ratio.x > 1. && ratio.max_element() - ratio.min_element() < 0.0001,
        "{ratio:?} {}",
        h.app.bench.tip
    );
    assert_eq!(h.a().links, a.links);
    assert!(h.a().valid());
    for (p, q) in a.parts.iter().zip(&h.a().parts) {
        assert_eq!(p.linear(), q.linear());
        if p.def().rod() {
            assert!(q.size.y > p.size.y);
            assert_eq!((q.size.x, q.size.z), (10., 10.));
        } else {
            assert_eq!(p.size, q.size);
        }
    }
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a(), &a);
}

#[test]
fn metal_orbit_direction_switch_and_restore() {
    let mut h = studio();
    let path = std::env::temp_dir().join(format!("axisframe-orbit-{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{"english":false,"dark":false,"rgb":[32,48,60],"room":true}"#,
    )
    .unwrap();
    h.app.restore_preferences(&h.ctx, path.clone());
    assert!(!h.app.bench.reverse_orbit);
    let mut a = Assembly::default();
    a.add("PANEL-001", V::ZERO);
    let project = Project::free(a);
    h.app.replace(project.clone(), None);
    h.tick(vec![]);
    h.tick(vec![]);
    let start = h.view().rect.left_center() + vec2(58., 0.);
    let end = start + vec2(36., 18.);
    let before = h.app.cam;
    h.drag(start, end, false);
    let after = h.app.cam;
    assert!((after.yaw - before.yaw + 36. * 0.008).abs() < 1e-5);
    assert!((after.tilt - before.tilt + 18. * 0.007).abs() < 1e-5);
    assert_eq!((after.zoom, after.pan), (before.zoom, before.pan));
    let switch = |h: &mut Harness, option| {
        h.click("设置");
        h.tick(vec![]);
        h.tick(vec![]);
        assert!(h.labels.contains_key("视角转动方向"));
        h.click(option);
        h.click("关闭");
        h.tick(vec![]);
    };
    switch(&mut h, "反向（旧版）");
    assert!(h.app.bench.reverse_orbit);
    assert_eq!((h.app.cam.yaw, h.app.cam.tilt), (after.yaw, after.tilt));
    h.drag(start, end, false);
    assert!((h.app.cam.yaw - before.yaw).abs() < 1e-5);
    assert!((h.app.cam.tilt - before.tilt).abs() < 1e-5);
    assert_eq!(h.app.project, project);
    assert!(h.app.undo.is_empty());

    let mut reopened = studio();
    reopened
        .app
        .restore_preferences(&reopened.ctx, path.clone());
    assert!(reopened.app.bench.reverse_orbit);
    switch(&mut reopened, "正向（默认）");
    h.app.restore_preferences(&h.ctx, path.clone());
    assert!(!h.app.bench.reverse_orbit);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn metal_free_orbit_crosses_both_poles_and_keeps_parallel_scale() {
    let mut h = studio();
    assert!(h.view().perspective.is_some());
    hover(&mut h, "自由");
    h.click("自由视角自然透视");
    h.key(Key::Escape, Modifiers::NONE);
    assert!(h.view().perspective.is_none());
    let project = h.app.project.clone();
    let from = h.view().rect.left_center() + vec2(58., 0.);
    let step = std::f32::consts::FRAC_PI_4;
    for reverse in [false, true] {
        h.app.bench.reverse_orbit = reverse;
        h.key(Key::Num3, Modifiers::NONE);
        let initial = h.view();
        let mut last = initial.eye;
        for _ in 0..16 {
            h.drag(from, from - vec2(0., step / 0.007), false);
            let v = h.view();
            assert!((last.dot(v.eye) - step.cos()).abs() < 0.001);
            assert_eq!(last.cross(v.eye).x > 0., reverse);
            assert!(v.m.is_finite());
            assert!(v.project(V::X * 100.).x > v.project(V::ZERO).x);
            let segment = |p| v.project(p + V::X * 100.) - v.project(p);
            assert!((segment(v.eye * 450.) - segment(-v.eye * 450.)).length() < 0.01);
            last = v.eye;
        }
        assert!(last.distance(initial.eye) < 0.001);
        assert!(h.labels.contains_key("顶视"));
    }
    assert_eq!(h.app.project, project);
    assert!(h.app.undo.is_empty());
}

#[test]
fn metal_orbit_keeps_angle_when_pointer_leaves_window() {
    let mut h = studio();
    let from = h.view().rect.left_center() + vec2(58., 0.);
    h.tick(vec![Event::PointerMoved(from)]);
    h.tick(vec![Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    let initial = h.view().eye;
    h.tick(vec![Event::PointerMoved(from - vec2(0., 180.))]);
    let moved = h.view().eye;
    assert!(moved.distance(initial) > 0.5);
    h.tick(vec![Event::PointerGone]);
    assert!(h.app.bench.moving.is_none());
    assert!(moved.distance(h.view().eye) < 0.001);
}

#[test]
fn metal_backdrop_picker_preserves_model_and_preferences() {
    let mut h = studio();
    let path = std::env::temp_dir().join(format!("axisframe-scene-{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{"english":false,"dark":false,"rgb":[32,48,60],"room":true}"#,
    )
    .unwrap();
    h.app.restore_preferences(&h.ctx, path.clone());
    assert_eq!(h.app.bench.active_backdrop(), Some(Backdrop::Room));
    let initial = h.app.project.clone();
    let camera = h.app.cam;
    h.app.bench.pick = vec![1];
    for (old, scene) in [
        ("客厅", Backdrop::Sofa),
        ("沙发暖光", Backdrop::Blue),
        ("蓝调餐边", Backdrop::Sheer),
        ("窗边柔光", Backdrop::Oak),
    ] {
        hover(&mut h, old);
        assert!(h.labels.contains_key("上传照片"));
        h.click(scene.label());
        h.tick(vec![]);
        let (shown, img) = h.app.bench.room.as_ref().unwrap();
        assert_eq!((*shown, img.size()), (scene, [1536, 1024]));
        assert_eq!(h.app.bench.active_backdrop(), Some(scene));
        assert_eq!(h.app.bench.pick, [1]);
        assert_eq!(h.app.cam.zoom, camera.zoom);
        assert_eq!(h.app.cam.pan, camera.pan);
    }
    hover(&mut h, "展示");
    h.click("沙发暖光");
    assert_eq!(h.app.bench.active_backdrop(), Some(Backdrop::Sofa));
    h.click("客厅背景");
    assert_eq!(h.app.bench.active_backdrop(), Some(Backdrop::Room));
    Popup::close_all(&h.ctx);
    h.tick(vec![]);
    h.click("设置");
    h.tick(vec![]);
    h.click("蓝调餐边");
    h.tick(vec![]);
    assert_eq!(h.app.bench.active_backdrop(), Some(Backdrop::Blue));
    assert_eq!(h.app.project, initial);
    assert!(h.app.undo.is_empty());
    let mut reopened = studio();
    reopened
        .app
        .restore_preferences(&reopened.ctx, path.clone());
    assert_eq!(reopened.app.bench.active_backdrop(), Some(Backdrop::Blue));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn metal_natural_camera_pick_and_drag_at_two_depths() {
    let mut h = studio();
    let mut a = Assembly::default();
    let near = a.add("SHAFT-12-500", V::new(-140., 250., 240.));
    let far = a.add("SHAFT-12-500", V::new(140., 250., -240.));
    h.app.bench.fit(&a);
    h.app.bench.pick.clear();
    h.app.project = Project::free(a);
    h.app.snap = false;
    h.app.cam = Camera {
        yaw: 0.,
        tilt: 0.36,
        pan: vec2(18., -13.),
        zoom: 1.05,
    };
    h.tick(vec![]);
    for id in [near, far] {
        let v = h.view();
        assert!(v.perspective.is_some());
        let start = v.project(h.a().get(id).unwrap().pos);
        assert_eq!(v.hit(h.a(), start), Some(id));
        let end = start + vec2(28., 21.);
        h.drag(start, end, false);
        assert_eq!(h.app.bench.pick, [id]);
        assert!(h.view().project(h.a().get(id).unwrap().pos).distance(end) < 1.);
    }
    for key in [Key::Num1, Key::Num2, Key::Num3] {
        h.key(key, Modifiers::NONE);
        assert!(h.view().perspective.is_none());
    }
}
