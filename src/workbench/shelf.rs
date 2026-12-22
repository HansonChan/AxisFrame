use super::*;

pub(super) enum ShelfEdit {
    Array {
        count: [usize; 2],
        pitch: [f32; 2],
        reverse: [bool; 2],
    },
    Height {
        id: u32,
        mode: usize,
        floor: f32,
        gap: f32,
        support: usize,
        carry: bool,
    },
}
#[derive(Default)]
pub(super) struct Shelf {
    pub draft: Option<ShelfEdit>,
    error: Option<&'static str>,
    cache: Option<(Assembly, Vec<u32>, Suggestions)>,
    extra: f32,
}

impl Bench {
    pub(super) fn shelf_actions(&mut self, ui: &mut Ui, a: &Assembly) {
        let Some(p) = self.active().and_then(|i| a.get(i)) else {
            return;
        };
        let board = self.pick.len() == 1 && p.def().panel();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            if board
                && ui
                    .add_enabled(!p.locked, Button::new(tr!("打孔", "Drill")))
                    .clicked()
            {
                self.drill(p);
            }
            if board
                && p.axis(1).y.abs() > 0.99999
                && ui
                    .add_enabled(!p.locked, Button::new(tr!("层板定位", "Shelf height")))
                    .clicked()
            {
                self.open_height(a);
            }
            if button(ui, tr!("矩形排列", "Array"), false).clicked() {
                self.open_array(a);
            }
        });
    }
    pub(super) fn open_height(&mut self, a: &Assembly) {
        let Some(p) = self.active().and_then(|id| a.get(id)) else {
            return;
        };
        let floor = p.aabb().0.y;
        let (lower, stops, _) = a.level_refs(p.id, |q| self.shown(q));
        self.shelf.error = None;
        self.shelf.draft = Some(ShelfEdit::Height {
            id: p.id,
            mode: 0,
            floor,
            gap: lower.map_or(0., |(_, top)| (floor - top).max(0.)),
            support: stops.iter().rposition(|y| *y <= p.pos.y).unwrap_or(0),
            carry: true,
        });
    }
    pub(super) fn open_array(&mut self, a: &Assembly) {
        let Some(p) = self.active().and_then(|id| a.get(id)) else {
            return;
        };
        let span = a.selected_size(&self.pick);
        self.shelf.error = None;
        self.shelf.draft = Some(ShelfEdit::Array {
            count: [2, 2],
            pitch: [
                (span.x + 20.).max(100.).ceil(),
                (span.z + 20.).max(100.).ceil(),
            ],
            reverse: [p.pos.x > 0., p.pos.z > 0.],
        });
    }
    pub(super) fn shelf_dialog(&mut self, ctx: &Context, a: &mut Assembly) {
        let Some(mut draft) = self.shelf.draft.take() else {
            return;
        };
        let mut err = self.shelf.error;
        let response = match &mut draft {
            ShelfEdit::Array {
                count,
                pitch,
                reverse,
            } => {
                let size = a.selected_size(&self.pick);
                let response = Dialog::Array.show(ctx,tr!("矩形排列","Rectangular array"),Footer::Apply(tr!("创建排列","Create array")),|ui|{
                    dialog::hint(ui,tr!("选区作为第一组，数量包含原件。按世界坐标排列，保留组内连接。","The selection is the first set. World axes and internal connections stay fixed."));
                    for i in 0..2{
                        ui.push_id(i,|ui|{
                            ui.horizontal(|ui|{
                                ui.strong([tr!("横向 X","Across X"),tr!("纵深 Z","Depth Z")][i]);ui.add_space(14.);
                                ui.label(tr!("数量","Count"));
                                ui.add(DragValue::new(&mut count[i]).range(1..=300));
                                ui.checkbox(&mut reverse[i],tr!("反向","Reverse"));
                            });
                            ui.add_enabled_ui(count[i]>1,|ui|{
                                dialog::number(ui,tr!("中心距","Pitch"),DragValue::new(&mut pitch[i]).range(0.01..=40000.).max_decimals(2));
                            });
                        });
                    }
                    let span=vec2(pitch[0]*(count[0]-1) as f32,pitch[1]*(count[1]-1) as f32);
                    let extent=span+vec2(size.x,size.z);
                    let colors=crate::ui::Palette::of(ui);
                    let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),124.),Sense::hover());
                    let painter=ui.painter();
                    painter.rect_filled(r,8,colors.soft);
                    let k=((r.width()-26.)/extent.x).min(104./extent.y);
                    let n=count[0]*count[1];
                    if n<=300{
                        for x in 0..count[0]{for z in 0..count[1]{
                            let mut v=vec2(x as f32*pitch[0],z as f32*pitch[1])-span*0.5;
                            if reverse[0]{v.x*= -1.}
                            if reverse[1]{v.y*= -1.}
                            let rect=Rect::from_center_size(r.center()+v*k,(vec2(size.x,size.z)*k).max(Vec2::splat(3.)));
                            painter.rect(rect,2,if x+z==0{GREEN}else{colors.tint},Stroke::new(1.,colors.accent),StrokeKind::Inside);
                        }}
                    }
                    ui.label(tr_format!("俯视 · 共 {n} 组，新增 {} 件","Top view · {n} sets, {} new parts",(n-1)*self.pick.len()));
                    small(ui,tr_format!("总宽 {:.1} mm   总深 {:.1} mm","Width {:.1} mm   Depth {:.1} mm",extent.x,extent.y));
                    if a.parts.len()+(n-1)*self.pick.len()>300 || n==1{
                        dialog::warning(ui,tr!("至少两组，工程最多 300 件","At least two sets. Maximum 300 parts."));
                    }else if (count[0]>1 && pitch[0]<size.x)||(count[1]>1 && pitch[1]<size.z){
                        dialog::warning(ui,tr!("中心距小于选区尺寸，请检查重叠","Pitch is smaller than selection. Check overlap."));
                    }
                    if let Some(msg)=err{dialog::warning(ui,msg)}
                });
                if response == Answer::Apply {
                    let steps =
                        std::array::from_fn(|i| if reverse[i] { -pitch[i] } else { pitch[i] });
                    match a.rectangular(&self.pick, *count, steps) {
                        Ok(ids) => {
                            self.tip = tr_format!(
                                "已新增 {} 件，可撤销",
                                "Added {} parts. Undo available.",
                                ids.len() - self.pick.len()
                            );
                            self.pick = ids;
                            self.edit.isolate.clear();
                            self.fit(a);
                            return;
                        }
                        Err(e) => err = Some(e),
                    }
                }
                response
            }
            ShelfEdit::Height {
                id,
                mode,
                floor,
                gap,
                support,
                carry,
            } => {
                let Some(board) = a.get(*id) else { return };
                let (lower, stop, supports) = a.level_refs(*id, |p| self.shown(p));
                let (min, max) = board.aabb();
                let mut y = *floor;
                let response = Dialog::Height.show(
                    ctx,
                    tr_format!("层板定位 · {}", "Shelf height · {}", board.label()),
                    Footer::Apply(tr!("应用位置", "Apply position")),
                    |ui| {
                        dialog::hint(
                            ui,
                            tr!(
                                "以层板下表面为准，向上为正。",
                                "Measured to the underside. Positive is up."
                            ),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(mode, 0, tr!("距地面", "From ground"));
                            if lower.is_some() {
                                ui.selectable_value(mode, 1, tr!("层间净空", "Clear gap"));
                            }
                            if !stop.is_empty() {
                                ui.selectable_value(mode, 2, tr!("落在限位器上", "Rest on stops"));
                            }
                        });
                        y = match (*mode, lower, stop.get(*support)) {
                            (1, Some((base, top)), _) => {
                                small(
                                    ui,
                                    tr_format!(
                                        "下层 {} · 上表面 {:.2} mm",
                                        "Below {} · top {:.2} mm",
                                        a.get(base).unwrap().label(),
                                        top
                                    ),
                                );
                                dialog::number(
                                    ui,
                                    tr!("净空", "Clear gap"),
                                    DragValue::new(gap).range(0.0..=40000.).max_decimals(2),
                                );
                                top + *gap
                            }
                            (2, _, Some(top)) => {
                                ui.horizontal(|ui| {
                                    ui.label(tr!("限位器顶面", "Stop top"));
                                    ComboBox::from_id_salt("stop-height")
                                        .selected_text(format!("{top:.2} mm"))
                                        .show_ui(ui, |ui| {
                                            for (i, height) in stop.iter().enumerate() {
                                                ui.selectable_value(
                                                    support,
                                                    i,
                                                    format!("{height:.2} mm"),
                                                );
                                            }
                                        });
                                });
                                stop[*support]
                            }
                            _ => {
                                dialog::number(
                                    ui,
                                    tr!("底面离地", "Underside"),
                                    DragValue::new(floor)
                                        .range(-20000.0..=20000.)
                                        .max_decimals(2),
                                );
                                *floor
                            }
                        };
                        if *mode != 2 && !supports.is_empty() {
                            ui.checkbox(
                                carry,
                                tr_format!(
                                    "同步移动贴合的 {} 个限位器",
                                    "Move {} touching stops too",
                                    supports.len()
                                ),
                            );
                        }
                        ui.separator();
                        ui.label(tr_format!(
                            "底面 {y:.2} mm    顶面 {:.2} mm",
                            "Bottom {y:.2} mm    Top {:.2} mm",
                            y + max.y - min.y
                        ));
                        if let Some((_, t)) = lower {
                            small(
                                ui,
                                tr_format!(
                                    "与下层净距 {:.2} mm",
                                    "Clearance below {:.2} mm",
                                    y - t
                                ),
                            );
                        }
                        if let Some(msg) = err {
                            dialog::warning(ui, msg)
                        }
                    },
                );
                if response == Answer::Apply {
                    let follow = if *mode != 2 && *carry {
                        supports.as_slice()
                    } else {
                        &[]
                    };
                    match a.set_level(*id, y, follow) {
                        Ok(()) => {
                            self.tip =
                                tr_format!("层板底面离地 {y:.2} mm", "Shelf underside {y:.2} mm");
                            return;
                        }
                        Err(e) => err = Some(e),
                    }
                }
                response
            }
        };
        if response != Answer::Cancel {
            self.shelf.draft = Some(draft);
            self.shelf.error = err
        }
    }

    pub(super) fn shelf_prompt(&mut self, ui: &mut Ui, r: Rect, a: &mut Assembly) -> Rect {
        if self.moving.is_some()
            || self.drop.is_some()
            || self.display.exploding()
            || self.block_keys()
            || r.height() < 210.
        {
            return Rect::NOTHING;
        }
        if self
            .shelf
            .cache
            .as_ref()
            .is_none_or(|(old, iso, _)| old != a || *iso != self.edit.isolate)
        {
            let hints = a.suggestions(|p| !p.hidden && self.shown(p));
            self.shelf.cache = Some((a.clone(), self.edit.isolate.clone(), hints));
        }
        let hints = &self.shelf.cache.as_ref().unwrap().2;
        let n = hints.links.len();
        let m = hints.cuts.len();
        if n + m == 0 {
            return Rect::NOTHING;
        }
        let bar = Rect::from_min_size(
            r.left_top() + vec2(17., 73.),
            vec2((r.width() - 34.).min(530.), 32.),
        );
        ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
            docks::floating(ui)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if m > 0 {
                            let text = tr_format!("按光轴打孔 · {m} 处", "Drill {m} crossings");
                            if dialog::primary(ui, &text, true)
                                .on_hover_text(tr!(
                                    "为所有可见层板打通孔并连接，可一次撤销",
                                    "Drill and connect all visible shelves in one undoable step"
                                ))
                                .clicked()
                            {
                                self.tip = if a.drill_boards(&hints.cuts, self.shelf.extra) {
                                    tr_format!(
                                        "已打 {m} 个通孔并连接",
                                        "Drilled and connected {m} holes"
                                    )
                                } else {
                                    tr!(
                                        "未打孔，请检查孔径余量和孔边距",
                                        "No cuts. Check allowance and margins."
                                    )
                                    .into()
                                };
                            }
                            small(ui, tr!("孔径余量", "Add Ø"));
                            ui.add(
                                DragValue::new(&mut self.shelf.extra)
                                    .range(0.0..=2.0)
                                    .speed(0.1)
                                    .fixed_decimals(1),
                            )
                            .on_hover_text(tr!(
                                "孔径 = 光轴直径 + 余量，按实际加工要求设置",
                                "Hole diameter = shaft diameter + machining allowance"
                            ));
                            small(ui, "mm");
                        }
                        if n > 0
                            && button(
                                ui,
                                &tr_format!("连接全部 · {n} 处", "Connect all · {n}"),
                                false,
                            )
                            .on_hover_text(tr!(
                                "只连接已对准的可见零件，不改变位置",
                                "Link aligned visible parts without moving them"
                            ))
                            .clicked()
                        {
                            self.tip = if a.link_aligned(&hints.links) {
                                tr_format!("已连接 {n} 处", "Connected {n} matches")
                            } else {
                                tr!(
                                    "无法自动连接，请检查零件",
                                    "Could not connect. Check parts."
                                )
                                .into()
                            };
                        }
                    });
                })
                .response
                .rect
        })
        .inner
    }
}
