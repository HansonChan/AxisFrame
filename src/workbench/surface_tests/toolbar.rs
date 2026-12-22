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
    hover(&mut h, "透视");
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
    hover(&mut h, "透视");
    h.key(Key::Escape, Modifiers::NONE);
    assert!(!Popup::is_any_open(&h.ctx));
    hover(&mut h, "展示");
    hover(&mut h, "透视");
    h.click("正视");
    assert!(!h.app.cam.perspective);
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
        let dir = handles::project_axis(&view, V::ZERO, *axis).normalized();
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
    h.click("+90°");
    assert!((h.a().get(1).unwrap().q() * V::Y).dot(V::Z) > 0.999);
    h.key(Key::Z, Modifiers::COMMAND);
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
    h.click("从模板创建");
    h.click("三层置物架");
    for _ in 0..3 {
        h.tick(vec![]);
    }
    let old = h.a().clone();
    let pick = h.app.bench.pick.clone();
    let before = old.selected_size(&pick);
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
        ratio.x > 1. && ratio.max_element() - ratio.min_element() < 0.001,
        "{ratio:?} {:?}",
        h.app.bench.edit.resize.as_ref().and_then(|s| s.error)
    );
    assert_eq!(h.a().links.len(), old.links.len());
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
fn metal_stock_and_local_templates_open_as_copies() {
    for (name, p) in Project::shelf_presets() {
        let mut h = studio();
        h.click("从模板创建");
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
        h.click("从模板创建");
        h.click(path.file_stem().unwrap().to_str().unwrap());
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
    h.click("编组");
    let g = h.a().get(1).unwrap().group.unwrap();
    assert_eq!(h.a().get(3).unwrap().group, Some(g));
    h.tick(vec![]);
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
