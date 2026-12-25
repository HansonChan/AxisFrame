use super::*;

fn single(sku: &str) -> Harness {
    let mut h = studio();
    let mut a = Assembly::default();
    let id = a.add(sku, V::ZERO);
    h.app.replace(Project::free(a), None);
    h.app.bench.pick = vec![id];
    h.app.bench.activate = Some(Pane::Props);
    for _ in 0..4 {
        h.tick(vec![]);
    }
    h
}
fn choose_finish(h: &mut Harness, name: &str) {
    h.click("选择材质");
    for _ in 0..3 {
        h.tick(vec![]);
    }
    h.click(name);
    h.tick(vec![]);
}
fn edit(h: &mut Harness, label: &str) {
    let start = h
        .ctx
        .data(|d| d.get_temp::<Pos2>(Id::new(("field", label))).unwrap());
    h.drag(start, start + vec2(18., 0.), false);
}
#[test]
fn metal_panel_dimensions_and_acrylic_options() {
    let mut h = single("PANEL-001");
    for (k, label) in [(0, "长度"), (2, "宽度"), (1, "厚度")] {
        let old = h.a().parts[0].size;
        edit(&mut h, label);
        let new = h.a().parts[0].size;
        assert!(new[k] > old[k], "{label} {old:?} {new:?}");
        assert!((0..3).all(|j| j == k || new[j] == old[j]));
    }
    for finish in Finish::ALL {
        let mat = finish.material();
        choose_finish(&mut h, mat.style().0);
        assert_eq!(h.a().parts[0].finish(), mat);
        assert_eq!(decode(&encode(&h.app.project)).unwrap(), h.app.project);
        assert!(h.app.project.csv().contains(mat.style().0));
    }
    h.click("属性");
    h.tick(vec![]);
    choose_finish(&mut h, "克莱因蓝亚克力");
    assert_eq!(h.a().parts[0].finish(), Material::AcrylicKleinBlue);
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a().parts[0].finish(), Material::Graphite);
}
#[test]
fn metal_material_batch_edit_and_locked_part() {
    let mut h = studio();
    let mut a = Assembly::default();
    let x = a.add("PANEL-001", V::ZERO);
    let y = a.add("PANEL-001", V::Y * 80.);
    h.app.replace(Project::free(a), None);
    h.app.bench.pick = vec![x, y];
    h.app.bench.activate = Some(Pane::Props);
    for _ in 0..4 {
        h.tick(vec![]);
    }
    choose_finish(&mut h, "橙色亚克力");
    assert!(
        h.a()
            .parts
            .iter()
            .all(|p| p.finish() == Material::AcrylicOrange)
    );
    h.key(Key::L, Modifiers::NONE);
    h.click("选择材质");
    assert!(!h.labels.contains_key("绿色亚克力"));
    assert!(
        h.a()
            .parts
            .iter()
            .all(|p| p.locked && p.finish() == Material::AcrylicOrange)
    );
}
#[test]
fn metal_shelf_acrylic_render_and_convert() {
    let mut h = studio();
    h.click("创建");
    h.tick(vec![]);
    h.click("三层置物架");
    h.app.bench.pick = h
        .a()
        .parts
        .iter()
        .filter(|p| p.def().panel())
        .map(|p| p.id)
        .collect();
    h.app.bench.activate = Some(Pane::Props);
    for _ in 0..4 {
        h.tick(vec![]);
    }
    for f in Finish::ALL {
        let mat = f.material();
        choose_finish(&mut h, mat.style().0);
        let p = &h.app.project;
        assert_eq!(decode(&encode(p)).unwrap(), *p);
        assert!(p.csv().contains(mat.style().0));
        assert!(
            h.a()
                .parts
                .iter()
                .filter(|p| p.def().panel())
                .all(|p| p.finish() == mat)
        );
    }
}
#[test]
fn metal_diameter_keeps_custom_length_and_fixed_mesh_resizes() {
    let mut h = single("SHAFT-10-500");
    h.app.project.assembly.as_mut().unwrap().parts[0].size.y = 376.;
    h.tick(vec![]);
    h.click("10 mm");
    h.tick(vec![]);
    h.click("12 mm");
    assert_eq!(h.a().parts[0].size, V::new(12., 376., 12.));
    let mut h = single("SINGLE-BORE-CLAMP-10");
    let before = h.a().parts[0].bounds().1;
    edit(&mut h, "宽度");
    let after = h.a().parts[0].bounds().1;
    assert!(after.x > before.x && after.y == before.y && after.z == before.z);
    assert!(h.a().valid());
}
#[test]
fn metal_properties_keep_actions_compact_at_multiple_sizes() {
    let mut h = single("PANEL-001");
    for size in [vec2(1190., 720.), vec2(1440., 880.), vec2(1680., 1050.)] {
        h.size = size;
        for _ in 0..3 {
            h.tick(vec![]);
        }
        assert!(!h.labels.contains_key("全部零件"));
        let rows = ["打孔", "编辑属性", "厚度", "材质"].map(|k| h.labels[k].y);
        assert!(rows.windows(2).all(|w| w[0] < w[1]), "{size:?} {rows:?}");
        assert!(rows[1] - rows[0] < 100., "{size:?} {rows:?}");
        choose_finish(&mut h, "绿色亚克力");
        assert_eq!(h.a().parts[0].finish(), Material::AcrylicGreen);
        choose_finish(&mut h, "透明亚克力");
        assert_eq!(h.a().parts[0].finish(), Material::Acrylic);
    }
}

#[test]
fn metal_inspector_units_and_axis_fields() {
    let mut h = single("SHAFT-10-500");
    h.click("属性");
    for _ in 0..4 {
        h.tick(vec![]);
    }
    assert!(h.labels.contains_key("10 mm") && h.labels.contains_key("mm"));
    assert!(!h.labels.contains_key("500 mm"));
    for label in ["直径", "方向", "材质", "位置", "旋转", "连接"] {
        assert!(
            (h.labels[label].x - h.labels["长度"].x).abs() < 1.0,
            "{label}"
        );
    }
    let before = h.a().parts[0].size.y;
    edit(&mut h, "长度");
    assert!(h.a().parts[0].size.y > before);
    edit(&mut h, "位置 X");
    assert!(h.a().parts[0].pos.x > 0.);
    edit(&mut h, "旋转 Z");
    assert!(h.a().parts[0].rot.z > 0.);
    choose_finish(&mut h, "哑黑色");
    assert_eq!(h.a().parts[0].finish(), Material::MatteBlack);
}

#[test]
fn metal_canvas_pick_opens_properties_and_filters_actions() {
    let mut h = studio();
    for sku in [
        "SHAFT-10-500",
        "ROUND-BASE-10-D49",
        "PEGBOARD-600-450-P25",
        "PANEL-001",
    ] {
        let mut a = Assembly::default();
        let id = a.add(sku, V::ZERO);
        h.app.replace(Project::free(a), None);
        for _ in 0..3 {
            h.tick(vec![]);
        }
        assert!(h.labels.contains_key("全部零件"));
        let pt = h.view().project(V::ZERO);
        h.drag(pt, pt, false);
        assert_eq!(h.app.bench.pick, vec![id], "{sku}");
        assert!(h.labels.contains_key("编辑属性"), "{sku}");
        for label in ["打孔", "层板定位"] {
            assert_eq!(
                h.labels.contains_key(label),
                sku == "PANEL-001" || (label == "打孔" && sku == "PEGBOARD-600-450-P25"),
                "{sku} {label}"
            );
        }
        for label in [
            "断开",
            "一起移动",
            "智能连接",
            "对齐并等长",
            "设置间距",
            "编组",
            "整体尺寸",
        ] {
            assert!(!h.labels.contains_key(label), "{sku} {label}");
        }
        h.click("零件列表");
        h.tick(vec![]);
        h.drag(pt, pt, false);
        assert!(h.labels.contains_key("编辑属性"), "reselect {sku}");
    }
    h.key(Key::L, Modifiers::NONE);
    h.tick(vec![]);
    assert!(h.labels.contains_key("属性已锁定"));
    assert!(!h.labels.contains_key("打孔") && !h.labels.contains_key("层板定位"));
}

#[test]
fn metal_canvas_box_select_from_bom() {
    let mut h = studio();
    let mut a = Assembly::default();
    a.add("PANEL-001", V::ZERO);
    a.add("PANEL-001", V::Y * 40.);
    h.app.replace(Project::free(a), None);
    for _ in 0..3 {
        h.tick(vec![]);
    }
    h.click("清单");
    h.app.bench.edit.box_mode = true;
    let pt = h.view().project(V::ZERO);
    h.drag(pt - vec2(70., 70.), pt + vec2(70., 70.), false);
    assert_eq!(h.app.bench.pick.len(), 2);
    assert!(h.labels.contains_key("设置间距") && h.labels.contains_key("编辑属性"));
    assert!(!h.labels.contains_key("打孔") && !h.labels.contains_key("层板定位"));
}

#[test]
fn metal_corner_from_catalog_and_change_diameter() {
    let mut h = studio();
    h.app.replace(Project::free(Assembly::default()), None);
    h.app.bench.query = "转角连接件".into();
    for _ in 0..4 {
        h.tick(vec![])
    }
    h.click("三孔直角连接件");
    assert_eq!(h.a().parts[0].sku, "CORNER-3-10");
    h.click("属性");
    h.tick(vec![]);
    h.click("10 mm");
    for _ in 0..3 {
        h.tick(vec![])
    }
    h.click("12 mm");
    assert_eq!(h.a().parts[0].sku, "CORNER-3-12");
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a().parts[0].sku, "CORNER-3-10");
}

#[test]
fn metal_pegboard_resize_drill_and_export() {
    let mut h = single("PEGBOARD-600-450-P25");
    h.ctx.set_theme(ThemePreference::Dark);
    h.tick(vec![]);
    assert!(h.labels.contains_key("打孔") && !h.labels.contains_key("层板定位"));
    for (axis, label) in [(0, "长度"), (2, "宽度"), (1, "厚度")] {
        let old = h.a().parts[0].size;
        edit(&mut h, label);
        let new = h.a().parts[0].size;
        assert!(new[axis] > old[axis], "{label}");
        assert!((0..3).all(|i| i == axis || old[i] == new[i]));
    }
    let before = h.a().parts[0].clone();
    h.click("打孔");
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("四角打孔");
    assert!(h.labels.contains_key("自动 · 右下角"));
    h.click("3D 预览");
    h.tick(vec![]);
    assert!(h.app.bench.edit.drill.as_ref().unwrap().has_solid());
    h.click("应用打孔");
    let p = &h.a().parts[0];
    assert_eq!(p.bores.len(), 4);
    assert_eq!(p.peg_grid(), before.peg_grid());
    for b in &p.bores {
        assert!(b.id >= 2000 && !p.hits_grid(b));
        assert_eq!(b.plan_origin(p).offsets(b, p), [12., 12.]);
        assert!(spatial::ray(p, b.at + V::Y * 100., -V::Y).is_none());
    }
    assert!(spatial::ray(p, p.peg_at(0) + V::Y * 100., -V::Y).is_none());
    assert!(spatial::ray(p, p.peg_at(0) + V::X * 10. + V::Y * 100., -V::Y).is_some());
    assert_eq!(decode(&encode(&h.app.project)).unwrap(), h.app.project);
    let sheet = crate::export::workbook(h.a()).unwrap();
    if let Some(dir) = std::env::var_os("AXISFRAME_PEG_PREVIEW") {
        std::fs::write(std::path::PathBuf::from(dir).join("mounts.xlsx"), sheet).unwrap();
    }
    h.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(h.a().parts[0], before);
}

#[test]
fn metal_pegboard_resize_each_edge_keeps_mounts_and_opposite_edge() {
    let mut h = single("PEGBOARD-600-450-P25");
    h.click("打孔");
    h.tick(vec![]);
    h.tick(vec![]);
    h.click("四角打孔");
    h.click("应用打孔");
    h.key(Key::Num3, Modifiers::NONE);
    h.tick(vec![]);
    let before = h.a().clone();
    let p = &before.parts[0];
    assert_eq!(p.bores.len(), 4);
    for (k, sign, delta) in [
        (0, 1., 50.3),
        (0, -1., -49.8),
        (2, 1., -50.2),
        (2, -1., 49.7),
    ] {
        if h.app.bench.pick.is_empty() {
            let inside = h.view().project(p.pos + V::new(32., 0., 32.));
            h.drag(inside, inside, false);
            h.tick(vec![]);
        }
        assert_eq!(h.app.bench.pick, vec![p.id]);
        let v = h.view();
        let axis = p.axis(k) * sign;
        let edge = p.pos + axis * p.size[k] * 0.5;
        let from = v.project(edge);
        let to = v.project(edge + axis * delta);
        assert!(v.rect.contains(from), "{k} {sign} {from:?} {:?}", v.rect);
        h.drag(from, to, false);
        let q = &h.a().parts[0];
        assert!(
            q.size[k] == (p.size[k] + delta).round(),
            "{k} {sign} {:?} -> {:?} {}",
            p.size,
            q.size,
            h.app.bench.tip
        );
        assert!(
            (q.pos - axis * q.size[k] * 0.5).abs_diff_eq(p.pos - axis * p.size[k] * 0.5, 0.001)
        );
        assert_eq!(q.size[2 - k], p.size[2 - k]);
        assert_eq!(q.size.y, p.size.y);
        assert_eq!(q.grid, p.grid);
        assert_ne!(q.peg_count(), p.peg_count());
        for b in &q.bores {
            assert_eq!(b.diameter, 6.);
            assert!(!q.hits_grid(b));
            for mm in b.nearest_corner().offsets(b, q) {
                assert!((mm - 12.).abs() < 0.001);
            }
        }
        assert!(h.a().valid());
        assert_eq!(decode(&encode(&h.app.project)).unwrap(), h.app.project);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &before);
    }
}

#[test]
fn metal_mm_snap_uses_world_length_and_keeps_typed_decimals() {
    for (sku, k, view) in [
        ("PANEL-001", 0, Key::Num3),
        ("PEGBOARD-600-450-P25", 0, Key::Num3),
        ("SHAFT-10-500", 1, Key::Num1),
    ] {
        let mut h = single(sku);
        let field = |h: &Harness| {
            h.ctx
                .data(|d| d.get_temp::<Pos2>(Id::new(("field", "长度"))).unwrap())
        };
        let at = field(&h);
        h.drag(at, at, false);
        h.tick(vec![Event::Text("501.25".into())]);
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.a().parts[0].size[k], 501.25, "{sku}");
        let at = field(&h);
        h.drag(at, at + vec2(17.3, 0.), false);
        let n = h.a().parts[0].size[k];
        assert!(n > 501.25 && n == n.round(), "{sku} {n}");
        h.tick(vec![]);
        assert!(h.labels.contains_key(&n.to_string()), "{sku} {n}");
        let mut a = h.a().clone();
        a.parts[0].scale = 1.25;
        a.parts[0].size[k] = 400.25;
        h.app.replace(Project::free(a), None);
        h.app.bench.pick = vec![1];
        h.key(view, Modifiers::NONE);
        h.tick(vec![]);
        let p = &h.a().parts[0];
        let dir = -p.axis(k);
        let half = p.size[k] * p.factor(k) * 0.5;
        let start = p.pos + dir * half;
        let fixed = p.pos - dir * half;
        let v = h.view();
        h.drag(v.project(start), v.project(start + dir * 23.36), false);
        let q = &h.a().parts[0];
        let length = q.size[k] * q.factor(k);
        assert!(
            (length - 524.).abs() < 0.001,
            "{sku}: {length} {}",
            h.app.bench.tip
        );
        assert!((q.pos - dir * length * 0.5).abs_diff_eq(fixed, 0.001));
        assert!(!h.app.bench.tip.contains("限位"));
        assert_eq!(decode(&encode(&h.app.project)).unwrap(), h.app.project);
    }
}

#[test]
fn metal_quick_turn_preview_click_repeat_and_undo() {
    for sku in ["CORNER-3-10", "SHAFT-10-500"] {
        let mut h = single(sku);
        let base = h.a().clone();
        assert!(h.labels["快捷旋转"].y < h.labels["编辑属性"].y);
        for (i, name) in ["X", "Y", "Z"].iter().enumerate() {
            for degrees in [-90, -45, 45, 90] {
                let at = pos2(h.labels[&format!("{degrees:+}°")].x, h.labels[*name].y);
                h.tick(vec![Event::PointerMoved(at)]);
                h.tick(vec![]);
                assert!(
                    h.labels
                        .contains_key(&format!("预览 · {name} {degrees:+}°")),
                    "{name} {degrees} {at:?}"
                );
                assert_eq!(h.a(), &base);
                assert!(h.app.undo.is_empty());
                h.tick(vec![Event::PointerMoved(pos2(2., 2.))]);
                assert!(!h.labels.keys().any(|s| s.starts_with("预览 ·")));
                h.drag(at, at, false);
                let expected = glam::Quat::from_axis_angle(AXES[i], (degrees as f32).to_radians());
                assert!(h.a().parts[0].q().dot(expected).abs() > 0.99999);
                assert_eq!(h.app.undo.len(), 1);
                assert!(!h.labels.keys().any(|s| s.starts_with("预览 ·")));
                h.drag(at, at, false);
                assert!(h.a().parts[0].q().dot(expected * expected).abs() > 0.99999);
                h.key(Key::Z, Modifiers::COMMAND);
                assert!(h.a().parts[0].q().dot(expected).abs() > 0.99999);
                h.key(Key::Z, Modifiers::COMMAND);
                assert_eq!(h.a(), &base);
                h.app.bench.pick = vec![1];
                h.tick(vec![]);
                h.tick(vec![]);
            }
        }
    }
}

#[test]
fn metal_quick_turn_shaft_in_properties_and_both_menus() {
    let mut h = studio();
    let mut a = Assembly::default();
    let rod = a.add("SHAFT-10-500", V::ZERO);
    let joint = a.add("EQUAL-CROSS-10-10", V::X * 7.5);
    a.solve(joint, &[rod], SNAP).unwrap();
    h.app.replace(Project::free(a.clone()), None);
    h.app.bench.pick = vec![joint];
    h.app.bench.activate = Some(Pane::Props);
    h.app.cam.zoom = 3.;
    for _ in 0..4 {
        h.tick(vec![]);
    }
    let label = "绕光轴旋转 · R-001";
    assert!(h.labels.contains_key(label));
    super::toolbar::hover(&mut h, "+90°");
    assert!(h.labels.contains_key("预览 · 绕光轴 +90°"));
    assert_eq!(h.a(), &a);
    h.click("+90°");
    assert!(h.a().get(joint).unwrap().pos.distance(-V::Z * 7.5) < 0.001);
    assert_eq!(h.a().links, a.links);
    h.key(Key::Z, Modifiers::COMMAND);
    h.click("零件列表");
    h.tick(vec![]);
    let point = h.view().project(V::X * 11.);
    h.right(point);
    assert!(h.labels.contains_key(label));
    super::toolbar::hover(&mut h, "-45°");
    assert!(h.labels.contains_key("预览 · 绕光轴 -45°"));
    h.click("-45°");
    assert_eq!(h.a().links, a.links);
    assert!(!Popup::is_any_open(&h.ctx));
    super::toolbar::hover(&mut h, "操作");
    super::toolbar::hover(&mut h, "翻转与旋转");
    assert!(h.labels.contains_key(label));
    h.click("+45°");
    assert_eq!(h.a().links, a.links);
    assert!(h.a().get(joint).unwrap().pos.distance(V::X * 7.5) < 0.001);
    assert!(h.a().valid());
}

#[test]
fn metal_quick_turn_hidden_for_panels_and_locked_parts() {
    for sku in ["SHAFT-10-500", "PANEL-001", "PEGBOARD-600-450-P25", "SK10"] {
        let mut h = single(sku);
        if matches!(sku, "SK10" | "SHAFT-10-500") {
            h.key(Key::L, Modifiers::NONE);
        }
        h.tick(vec![]);
        assert!(!h.labels.contains_key("快捷旋转"), "{sku}");
    }
}
