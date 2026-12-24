use super::*;

#[derive(Default)]
pub(super) struct Pair {
    ids: Option<(u32, u32)>,
    gap: f32,
    nearest: bool,
    ignore_path: bool,
    keep: bool,
    faces: Option<(usize, usize)>,
}
impl Bench {
    pub(super) fn drill(&mut self, p: &Part) {
        if self.pick == [p.id] && p.can_drill() {
            self.edit.drill = Some(super::drill::Drill::new(p));
        }
    }
    pub(super) fn surface_controls(&mut self, ui: &mut Ui, a: &mut Assembly) {
        let [fixed, moving] = self.pick.as_slice() else {
            self.edit.pair = Pair::default();
            return;
        };
        let (x, y) = (*fixed, *moving);
        let Some((f, m)) = a.get(x).zip(a.get(y)) else {
            return;
        };
        let rods = f.def().rod() || m.def().rod();
        let pair = &mut self.edit.pair;
        if pair.ids != Some((x, y)) {
            let old = a.surface_pair(x, y);
            *pair = Pair {
                ids: Some((x, y)),
                nearest: rods || old.is_some_and(|s| s.nearest),
                ignore_path: false,
                keep: a.surfaces.iter().filter(|r| r.has(x) && r.has(y)).count() > 1,
                gap: old.map_or(10., |s| s.gap),
                faces: old.filter(|s| !s.nearest).map(|s| {
                    if s.fixed == x {
                        (s.face, s.mate)
                    } else {
                        (s.mate, s.face)
                    }
                }),
            };
        }
        let d = spatial::distance(f, m);
        if d.clash
            && let Some(issue) = Overlap::between(f, m)
        {
            let hint = match issue {
                Overlap::NeedsHole => tr!(
                    "层板需要打孔，选中层板后点「打孔 → 按光轴打孔」。",
                    "Drill the board using Drill → From shafts."
                ),
                Overlap::CheckHole => tr!(
                    "请检查光轴是否对准孔，孔径和深度是否足够。",
                    "Check shaft alignment, hole diameter and depth."
                ),
                Overlap::Solid => tr!("两个零件可能重叠", "Parts may overlap"),
            };
            ui.colored_label(Color32::from_rgb(204, 94, 26), hint);
        } else {
            small(
                ui,
                tr_format!("最近相距 {:.3} mm", "Minimum distance {:.3} mm", d.mm),
            );
        }
        let mut request = None;
        let mut align = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if ui
                .button(tr!("贴在一起", "Bring together"))
                .on_hover_text(tr!(
                    "保持第一件不动，把第二件移到紧贴它的位置",
                    "Keep the first part fixed and close the gap"
                ))
                .clicked()
            {
                request = Some(0.);
            }
            let response = ui.add_sized(
                [80., 25.],
                DragValue::new(&mut pair.gap)
                    .range(0.0..=40000.)
                    .speed(0.1)
                    .max_decimals(3)
                    .suffix(" mm"),
            );
            if ui.button(tr!("设置间距", "Set gap")).clicked()
                || (response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                request = Some(pair.gap);
            }
        });
        CollapsingHeader::new(tr!("更多对齐选项", "More alignment options"))
            .id_salt(("alignment", x, y))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled(
                        !rods,
                        Checkbox::new(&mut pair.nearest, tr!("按最近两点测量", "Nearest")),
                    );
                    ui.checkbox(
                        &mut pair.ignore_path,
                        tr!("允许穿过其他零件", "Skip path check"),
                    );
                });
                if a.surface_pair(x, y).is_some() {
                    ui.checkbox(&mut pair.keep, tr!("保留其他贴合设置", "Keep other faces"));
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    if !pair.nearest {
                        ComboBox::from_id_salt("face-pair")
                            .width(92.)
                            .selected_text(
                                pair.faces
                                    .map_or(tr!("自动方向", "Auto axis").into(), |(i, j)| {
                                        format!("{} / {}", FACES[i], FACES[j])
                                    }),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut pair.faces,
                                    None,
                                    tr!("自动方向", "Auto axis"),
                                );
                                for (i, _) in FACES.iter().enumerate() {
                                    for (j, _) in FACES.iter().enumerate() {
                                        let s = Surface {
                                            nearest: false,
                                            fixed: x,
                                            moving: y,
                                            face: i,
                                            mate: j,
                                            pending: false,
                                            gap: 0.,
                                        };
                                        if let Some((_, gap)) = s.measure(a) {
                                            ui.selectable_value(
                                                &mut pair.faces,
                                                Some((i, j)),
                                                format!(
                                                    "{} / {}   {:.2} mm",
                                                    FACES[i], FACES[j], gap
                                                ),
                                            );
                                        }
                                    }
                                }
                            });
                    }
                    small(ui, tr!("对齐", "Align"));
                    for (i, label) in ["X", "Y", "Z"].iter().enumerate() {
                        if ui
                            .small_button(*label)
                            .on_hover_text(tr!(
                                "让两个零件的中心沿这个方向对齐",
                                "Align world coordinates"
                            ))
                            .clicked()
                        {
                            align = Some(i);
                        }
                    }
                });
            });
        if let Some(k) = align {
            let shift = AXES[k] * (f.pos[k] - m.pos[k]);
            self.tip = if m.group.is_none() && a.transform(&[y], shift, glam::Quat::IDENTITY, 1.) {
                tr!("已沿所选方向对齐", "Coordinates aligned")
            } else {
                tr!("请先解锁或取消编组", "Unlock or ungroup first")
            }
            .into();
        }
        if let Some(gap) = request {
            let (face, mate) = pair.faces.unwrap_or_default();
            let s = Surface {
                fixed: x,
                moving: y,
                gap,
                face,
                mate,
                pending: false,
                nearest: pair.nearest,
            };
            self.tip = match a.apply_with_options(
                &s,
                pair.faces.is_none(),
                !pair.ignore_path,
                pair.keep,
            ) {
                Ok(()) => {
                    let s = a.surface_pair(x, y).unwrap();
                    pair.faces = (!s.nearest).then_some((s.face, s.mate));
                    pair.gap = gap;
                    tr_format!("已设定  {}", "Set  {}", s.label())
                }
                Err(e) => e,
            };
        }
    }
    fn axial_controls(&mut self, ui: &mut Ui, a: &mut Assembly, id: u32) {
        let mut apply = None;
        let mut detach = None;
        for l in a.links.iter().chain(&a.unresolved).filter(|l| l.has(id)) {
            let stored = a.axial.iter().find(|r| r.link == *l);
            let shaft = a.get(l.shaft).unwrap();
            if stored.is_none() && (!shaft.def().rod() || !a.links.contains(l)) {
                continue;
            }
            let mut base = stored.cloned().unwrap_or_else(|| Axial {
                link: l.clone(),
                moving: id,
                datum: Datum::Preserve,
                offset: 0.,
                pending: false,
                note: String::new(),
                residual: 0.,
            });
            let measured = base.position(a);
            if stored.is_none()
                && let Some((pos, _)) = measured
            {
                base.offset = pos.max(0.);
            }
            let stale = !base.current(a);
            let name = if shaft.def().stem() {
                tr!("螺纹连接", "Thread connection")
            } else {
                tr!("沿光轴调位置", "Position along shaft")
            };
            let state = if stale {
                tr!("需要修复", "Check")
            } else {
                base.datum.label()
            };
            let joint = a.get(l.joint).unwrap();
            let title = format!(
                "{name} · {} / {}   {state}",
                joint.label(),
                joint.port_number(l.port)
            );
            let key = ui.make_persistent_id(("axial", id, l.joint, l.port, l.shaft));
            CollapsingHeader::new(title)
                .id_salt(key)
                .default_open(stored.is_some() && stale)
                .show(ui, |ui| {
                    let mut draft = ui.data(|d| d.get_temp::<(Axial, Axial)>(key))
                        .filter(|(old, _)| old == &base)
                        .map_or_else(|| base.clone(), |(_, draft)| draft);
                    ui.horizontal_wrapped(|ui| {
                        let fixed = a.get(draft.fixed()).unwrap().label();
                        let moving = a.get(draft.moving).unwrap().label();
                        small(ui, tr_format!("固定 {fixed} → 移动 {moving}", "Fixed {fixed} → Move {moving}"));
                        if ui.small_button(tr!("换一个零件移动", "Swap")).clicked() {
                            draft.moving = draft.fixed();
                        }
                    });
                    if let Some((pos, len)) = measured {
                        small(ui, tr_format!(
                            "距起点 {pos:.3}  ·  距终点 {:.3} mm",
                            "Start {pos:.3}  ·  End {:.3} mm", len-pos
                        ));
                        ui.horizontal_wrapped(|ui| {
                            ComboBox::from_id_salt(key.with("datum"))
                                .width(92.)
                                .selected_text(draft.datum.label())
                                .show_ui(ui, |ui| {
                                    for v in [Datum::Preserve, Datum::ShaftStart, Datum::ShaftCenter, Datum::ShaftEnd] {
                                        ui.selectable_value(&mut draft.datum, v, v.label());
                                    }
                                });
                            if matches!(draft.datum, Datum::ShaftStart | Datum::ShaftEnd) {
                                ui.add(DragValue::new(&mut draft.offset)
                                    .speed(0.1).range(0.0..=60000.).max_decimals(3).suffix(" mm"));
                            }
                        });
                        if stored.is_some() && base.datum == Datum::Preserve {
                            small(ui, tr_format!(
                                "原来记录的距离 {}（保持原位时不用）",
                                "Stored offset {} (ignored in Keep)", base.offset
                            ));
                        }
                    }
                    if stale && !base.note.is_empty() {
                        small(ui, &base.note);
                    }
                    if base.pending && base.residual != 0. {
                        small(ui, tr_format!("原来的位置误差 {:.3} mm", "Original position error {:.3} mm", base.residual));
                    }
                    if let Some(d) = draft.shift(a) {
                        small(ui, tr_format!("将移动 {:.3} mm", "Move {:.3} mm", d.length()));
                    } else {
                        small(ui, tr!("请检查孔径、方向和移动距离", "Check diameter, axis and offset range"));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr!("应用位置", "Apply position")).clicked() {
                            apply = Some(draft.clone());
                        }
                        if base.pending && base.datum == Datum::Preserve && draft.datum == Datum::Preserve
                            && measured.is_some()
                            && ui.button(tr!("使用原来的距离", "Use saved distance"))
                                .on_hover_text(tr!(
                                    "把备份中的数值当作到起点的毫米数，请先确认单位",
                                    "Interpret the stored number as mm from start. Check units first."
                                )).clicked()
                        {
                            draft.datum = Datum::ShaftStart;
                            draft.offset = base.offset;
                        }
                        if stored.is_some() && base.datum==Datum::Preserve && draft.datum==Datum::Preserve && base.offset<=100.
 && let Some((_,len))=measured && ui.button(tr!("按长度百分比移动","Use as percent")).on_hover_text(tr!("按光轴全长的百分比计算，请先查看移动距离","Convert percent of shaft length. Check preview.")).clicked(){
 draft.datum=Datum::ShaftStart;draft.offset=len*base.offset/100.;
}
                        if stored.is_some() && ui.button(tr!("取消位置设置", "Clear position")).clicked() {
                            detach = Some(l.clone());
                        }
                    });
                    if base == draft || apply.as_ref().is_some_and(|r| r.link == *l) || detach.as_ref() == Some(l) {
                        ui.data_mut(|d| d.remove::<(Axial, Axial)>(key));
                    } else {
                        ui.data_mut(|d| d.insert_temp(key, (base, draft)));
                    }
                });
        }
        if let Some(draft) = apply {
            self.tip = match a.solve_axial(draft) {
                Ok(()) => tr!("位置已更新", "Position updated").into(),
                Err(e) => e.into(),
            };
        } else if let Some(link) = detach {
            a.axial.retain(|r| r.link != link);
            self.tip = tr!(
                "已取消位置设置，光轴仍保持连接",
                "Position cleared. Parts stay connected."
            )
            .into();
        }
    }
    pub(super) fn relations(&mut self, ui: &mut Ui, a: &mut Assembly, id: u32) {
        self.axial_controls(ui, a, id);
        let mut retry = None;
        let mut discard = None;
        for (i, l) in a.unresolved.iter().enumerate().filter(|(_, l)| l.has(id)) {
            ui.separator();
            let peer = if id == l.joint { l.shaft } else { l.joint };
            ui.label(tr_format!(
                "{} · 孔 {} 需要修复",
                "{} · Hole {} needs repair",
                a.get(peer).unwrap().label(),
                a.get(l.joint).unwrap().port_number(l.port)
            ));
            if let Some(d) = a.correction(l) {
                small(
                    ui,
                    tr_format!("偏差 {:.3} mm", "Error {:.3} mm", d.length()),
                );
            } else {
                small(ui, tr!("请检查孔径和光轴方向", "Check diameter and axis"));
            }
            ui.horizontal(|ui| {
                if ui.button(tr!("移动这个零件", "Move this")).clicked() {
                    retry = Some((l.clone(), id));
                }
                if ui.button(tr!("移动另一个", "Move other")).clicked() {
                    retry = Some((l.clone(), peer));
                }
                if ui.button(tr!("断开", "Detach")).clicked() {
                    discard = Some(i);
                }
            });
        }
        if let Some((l, moving)) = retry {
            self.tip = match a.reconnect(&l, moving) {
                Ok(()) => tr!("光轴连接已恢复", "Connection restored").into(),
                Err(e) => e.into(),
            };
        } else if let Some(i) = discard {
            a.unresolved.remove(i);
            a.clean_axial();
        }
        let mut remove = None;
        let mut solve = None;
        for (i, s) in a.surfaces.iter().enumerate().filter(|(_, s)| s.has(id)) {
            ui.separator();
            let status = if s.current(a) {
                tr!("已连接", "Connected")
            } else {
                tr!("需要修复", "Needs repair")
            };
            let f = a.get(s.fixed).unwrap();
            let m = a.get(s.moving).unwrap();
            small(ui, format!("{} → {}   {status}", f.label(), m.label()));
            ui.label(s.label());
            if let Some((_, d)) = s.measure(a) {
                small(
                    ui,
                    tr_format!(
                        "实测 {d:.3}   偏差 {:+.3} mm",
                        "Gap {d:.3}   Error {:+.3} mm",
                        d - s.gap
                    ),
                );
            } else {
                small(
                    ui,
                    tr!(
                        "两个表面不再相对或重叠",
                        "Faces no longer oppose or overlap"
                    ),
                );
            }
            ui.horizontal(|ui| {
                if ui.button(tr!("编辑间距", "Edit gap")).clicked() {
                    self.pick = vec![s.fixed, s.moving];
                    self.edit.pair = Pair {
                        ids: Some((s.fixed, s.moving)),
                        faces: (!s.nearest).then_some((s.face, s.mate)),
                        gap: s.gap,
                        nearest: s.nearest,
                        keep: true,
                        ignore_path: false,
                    };
                }
                if ui.button(tr!("重新连接", "Reconnect")).clicked() {
                    solve = Some(s.clone());
                }
                if ui.button(tr!("断开", "Detach")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            a.surfaces.remove(i);
            self.edit.pair = Pair::default();
            self.tip = tr!("已取消表面间距设置", "Gap setting removed").into();
        }
        if let Some(s) = solve {
            self.tip = match a.apply_surface(&s, false, true) {
                Ok(()) => tr!("已恢复表面间距设置", "Gap restored").into(),
                Err(e) => e,
            };
        }
    }
    pub(super) fn export_glb(&mut self, p: &Part) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("GLB", &["glb"])
            .set_file_name(format!("{}.glb", p.label()))
            .save_file()
        {
            self.tip = match atomic_bytes(&path, &component_glb(p)) {
                Ok(()) => tr!("组件 GLB 已导出", "GLB exported").into(),
                Err(e) => e,
            };
        }
    }
    pub(crate) fn capture_view(&mut self, a: &Assembly, name: &str) {
        if let Some(p) = a.parts.iter().find(|p| p.def().family == "panel") {
            self.pick = vec![p.id];
            self.activate = Some(Pane::Props);
            if name == "list" {
                self.activate = Some(Pane::List);
            }
            if name == "explode" {
                self.display.exploded = 0.7;
                self.fit(a);
            }
            if name == "drill" {
                self.drill(p);
            }
            if matches!(name, "pair" | "english")
                && let Some(s) = a.surfaces.first()
            {
                self.pick = vec![s.fixed, s.moving];
            }
        }
    }
}
