use super::*;

fn single(sku: &str) -> Harness {
    let mut h = studio();
    let mut a = Assembly::default();
    let id = a.add(sku, V::ZERO);
    h.app.replace(Project::free(a), None);
    h.app.bench.pick = vec![id];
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
    h.click("从模板创建");
    h.click("三层置物架");
    h.app.bench.pick = h
        .a()
        .parts
        .iter()
        .filter(|p| p.def().panel())
        .map(|p| p.id)
        .collect();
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
fn metal_operations_occupy_half_at_multiple_sizes() {
    let mut h = single("PANEL-001");
    for size in [vec2(1190., 720.), vec2(1440., 880.), vec2(1680., 1050.)] {
        h.size = size;
        for _ in 0..3 {
            h.tick(vec![]);
        }
        let window = h
            .ctx
            .data(|d| d.get_temp::<Rect>(Id::new("selection-window")).unwrap());
        let split = h.labels["全部零件"].y;
        let top = h.labels["零件列表"].y + 23.;
        assert!(
            (split - ((size.y - 30. + top) / 2.)).abs() < 32.,
            "{size:?} {window:?} {split}"
        );
        let green = h.labels["材质"];
        assert!(
            window.contains(green) && h.labels["打孔"].y < h.labels["厚度"].y,
            "{size:?} window {window:?} green {green:?} split {split}"
        );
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
