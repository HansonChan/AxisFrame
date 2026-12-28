use crate::dialog::{self, Answer, Dialog, Footer};
mod backgrounds;
pub(crate) use backgrounds::Backdrop;
mod components;
mod docks;
mod drill;
mod edit;
mod handles;
mod lens;
#[path = "mcp/mod.rs"]
pub(crate) mod mcp;
mod part_fields;
mod precision;
mod presentation;
mod quick;
mod rotation;
mod shelf;
mod showcase;
use crate::{Studio, assembly::*, model::*, scene::*};
pub(crate) use docks::Docks;
use docks::Pane;
use edit::{Editor, Tool};
use eframe::egui::*;
use glam::Vec3 as V;
use handles::Handle;
pub(crate) use showcase::Showcase;
const INK: Color32 = Color32::from_rgb(17, 19, 21);
const GREEN: Color32 = Color32::from_rgb(160, 245, 104);
const ACCENT: Color32 = Color32::from_rgb(61, 128, 30);
const LIGHT: Color32 = Color32::from_rgb(238, 241, 243);

const WHITE: Color32 = Color32::WHITE;
const START: [&str; 14] = [
    "SHAFT-10-500",
    "EQUAL-CROSS-10-10",
    "EQUAL-T-10-10",
    "CORNER-3-10",
    "PARA-10-10-C15",
    "EQUAL-SWIVEL-10-10",
    "ROUND-BASE-10-D49",
    "SK10",
    "LIMITER-D10-B10-OD30",
    "SINGLE-BORE-CLAMP-10",
    "SHF10",
    "CASTER-BRAKE-2IN-M8",
    "PANEL-001",
    "PEGBOARD-600-450-P25",
];
const AXES: [V; 3] = [V::X, V::Y, V::Z];
const COLORS: [Color32; 3] = [
    Color32::from_rgb(226, 83, 69),
    Color32::from_rgb(72, 183, 85),
    Color32::from_rgb(56, 139, 232),
];
fn texture(ctx: &Context, img: image::RgbaImage, name: &str) -> TextureHandle {
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}
fn button(ui: &mut Ui, t: &str, on: bool) -> Response {
    use shadcn_egui::components::button::{Button as Control, ButtonSize, ButtonVariant};
    ui.add(Control::new(t).size(ButtonSize::Xs).variant(if on {
        ButtonVariant::Default
    } else {
        ButtonVariant::Outline
    }))
}
fn small(ui: &mut Ui, s: impl Into<String>) {
    ui.label(
        RichText::new(s)
            .size(11.5)
            .color(crate::ui::Palette::of(ui).muted),
    );
}
fn title(ui: &mut Ui, t: &str) {
    ui.label(
        RichText::new(t)
            .strong()
            .size(17.)
            .color(crate::ui::Palette::of(ui).ink),
    );
}
fn tag(p: &Painter, at: Pos2, s: &str, color: Color32) {
    let font = FontId::proportional(11.5);
    let g = p.layout_no_wrap(s.into(), font, color);
    let r = Rect::from_center_size(at, g.size() + vec2(13., 8.));
    p.rect_filled(r, 3, INK.gamma_multiply(0.9));
    p.galley(at - g.size() * 0.5, g, color);
}
struct Drag {
    from: Pos2,
    base: Assembly,
    duplicate: Option<(Assembly, Vec<u32>)>,
    cam: Camera,
    id: Option<u32>,
    action: Handle,
    button: PointerButton,
}
pub struct Bench {
    shelf: shelf::Shelf,
    edit: Editor,
    quick: quick::Quick,
    activate: Option<Pane>,
    logo: TextureHandle,
    room: Option<(Backdrop, TextureHandle)>,
    thumbnails: Option<[TextureHandle; 4]>,
    pub(crate) backdrop: Backdrop,
    images: Vec<TextureHandle>,
    solo: bool,
    widgets: [Rect; 3],
    filter: usize,
    query: String,
    tree_query: String,
    bom_query: String,

    display: presentation::DisplayOptions,
    room_bg: bool,
    pub(crate) natural: bool,
    photo: Option<TextureHandle>,
    photo_active: bool,
    wireframe: bool,
    show_tags: bool,
    pub(crate) show_gaps: bool,
    pub(crate) reverse_orbit: bool,
    pick: Vec<u32>,
    moving: Option<Drag>,
    drop: Option<String>,
    focus: V,
    span: f32,
    mode: usize,
    linked: bool,
    pub(crate) tip: String,
    axis: usize,
    port_view: bool,
}
impl Bench {
    pub fn new(ctx: &Context) -> Self {
        Self {
            shelf: Default::default(),
            quick: Default::default(),
            edit: Editor {
                step: 1.,
                rotation_axis: 1,
                ..Editor::default()
            },
            activate: None,
            logo: texture(ctx, crate::artwork::logo(140), "official-mark"),
            room: None,
            thumbnails: None,
            backdrop: Backdrop::Room,
            images: START
                .iter()
                .map(|sku| ctx.load_texture(*sku, preview::thumbnail(sku), TextureOptions::LINEAR))
                .collect(),
            solo: false,
            widgets: [Rect::NOTHING; 3],
            filter: 0,
            query: String::new(),
            tree_query: String::new(),
            bom_query: String::new(),

            display: Default::default(),
            room_bg: true,
            natural: true,
            photo: None,
            photo_active: false,
            wireframe: false,
            show_tags: false,
            show_gaps: true,
            reverse_orbit: false,
            pick: vec![],
            moving: None,
            drop: None,
            focus: V::ZERO,
            span: 600.,
            mode: 0,
            linked: false,
            tip: String::new(),
            axis: 1,
            port_view: true,
        }
    }
    pub(crate) fn background(&self) -> ([u8; 3], bool) {
        let [r, g, b, _] = self.display.background.to_array();
        ([r, g, b], self.room_bg)
    }
    pub(crate) fn set_background(&mut self, [r, g, b]: [u8; 3], room: bool) {
        self.display.background = Color32::from_rgb(r, g, b);
        self.room_bg = room;
        self.photo_active = false;
    }
    pub fn reset_labels(&mut self) {
        self.tip.clear();
        self.query.clear();
        self.tree_query.clear();
        self.bom_query.clear();
    }
    pub fn reset(&mut self, p: &Project) {
        self.clear();
        self.shelf = Default::default();
        let background = self.display.background;
        self.display = Default::default();
        self.display.background = background;
        self.activate = Some(Pane::Tree);
        self.solo = false;
        self.tip.clear();
        self.tree_query.clear();
        self.bom_query.clear();
        if let Some(a) = &p.assembly {
            self.fit(a);
        }
    }
    pub fn clear(&mut self) {
        self.quick = Default::default();
        self.edit.tool = Tool::Move;
        self.edit.isolate.clear();
        self.edit.box_mode = false;
        self.edit.picker = None;
        self.edit.resize = None;
        self.shelf.draft = None;
        self.edit.rack = None;
        self.edit.rename = None;
        self.edit.locate = false;
        self.edit.confirm_delete = false;
        self.edit.help = false;
        self.edit.advanced = false;
        self.display.revealing = None;
        self.edit.drill = None;
        self.edit.pair = precision::Pair::default();
        self.moving = None;
        self.pick.clear();
        self.drop = None;
        self.tip.clear();
    }
    pub(crate) fn block_keys(&self) -> bool {
        self.edit.picker.is_some()
            || self.shelf.draft.is_some()
            || self.edit.resize.is_some()
            || self.edit.rack.is_some()
            || self.edit.rename.is_some()
            || self.edit.drill.is_some()
            || self.edit.help
            || self.edit.advanced
            || self.display.check_open
            || self.edit.confirm_delete
            || self.moving.is_some()
    }
    pub(crate) fn fit(&mut self, a: &Assembly) {
        self.frame_scene(&self.displayed(a));
    }
    // Frame in screen space: the same assembly can have very different
    // footprints in front, top and oblique views. Keep the camera orientation.
    fn fit_canvas(&mut self, a: &Assembly, cam: &mut Camera, r: Rect) {
        let scene = self.displayed(a);
        self.frame_scene(&scene);
        cam.zoom = 1.;
        cam.pan = Vec2::ZERO;
        if scene.parts.is_empty() {
            self.tip = tr!("当前没有可见零件", "No visible parts").into();
            return;
        }
        // Leave the floating toolbars and orientation marker clear.
        let available = (r.size() - vec2(80., 202.)).max(r.size() * 0.45);
        let view = self.canvas_view(*cam, r, &scene);
        let bounds = scene.parts.iter().fold(Rect::NOTHING, |rect, part| {
            rect.union(handles::projected(&view, part))
        });
        let ratio = available / bounds.size().max(Vec2::splat(0.001));
        cam.zoom = ratio.x.min(ratio.y).clamp(0.03, 35.);
        cam.pan = (r.center() - bounds.center()) * cam.zoom;
        self.tip = tr_format!(
            "已居中显示全部 {} 件可见零件",
            "Fitted {} visible parts",
            scene.parts.len()
        );
    }
    pub(crate) fn focus_selection(&mut self, a: &Assembly) {
        let mut scene = self.displayed(a);
        if scene.parts.iter().any(|p| self.pick.contains(&p.id)) {
            scene.parts.retain(|p| self.pick.contains(&p.id));
        }
        self.frame_scene(&scene);
    }
    fn frame_scene(&mut self, a: &Assembly) {
        let (min, max) = a.extents(false);
        self.focus = (min + max) * 0.5;
        self.span = if a.parts.is_empty() {
            600.
        } else {
            (max - min).length().max(125.)
        };
    }
    fn active(&self) -> Option<u32> {
        self.pick.last().copied()
    }
    fn snap_scene(&self, a: &Assembly) -> Assembly {
        let mut next = a.clone();
        for p in &mut next.parts {
            p.hidden = !self.shown(p);
        }
        next
    }
    fn delete(&mut self, a: &mut Assembly) {
        for id in self.pick.drain(..) {
            a.remove(id);
        }
        self.tip = tr!("零件及其连接已移除", "Parts and connections removed").into();
    }
    fn connect(&mut self, a: &mut Assembly) {
        if !self.pick.is_empty() {
            let links: Vec<_> = self.selected_links(a).cloned().collect();
            if !links.is_empty() && a.link_aligned(&links) {
                self.tip = tr_format!("已原位连接 {} 处", "Linked {} in place", links.len());
                return;
            }
        }
        if let Some(id) = self.active() {
            if self.pick.len() == 2
                && self.pick.iter().all(|id| {
                    a.get(*id)
                        .is_some_and(|p| !p.def().rod() && !p.def().stem())
                })
            {
                self.tip = match a.apply_surface(
                    &Surface {
                        fixed: self.pick[0],
                        moving: id,
                        face: 0,
                        mate: 1,
                        nearest: false,
                        pending: false,
                        gap: 0.,
                    },
                    true,
                    true,
                ) {
                    Ok(()) => tr!("两个零件已贴在一起", "Faces mated").into(),
                    Err(e) => e,
                };
                self.edit.pair = precision::Pair::default();
                return;
            }
            if self.pick.len() < 2 {
                self.tip = tr!(
                    "请先选择固定件，再按 Shift 选移动件",
                    "Pick a fixed part, then Shift-click the moving part"
                )
                .into();
                return;
            }
            if a.get(id).is_some_and(|p| p.group.is_some()) {
                self.tip = tr!("请先取消移动件的编组", "Ungroup the moving part first").into();
                return;
            }
            let targets = &self.pick[..self.pick.len() - 1];
            let mut wanted = targets.to_vec();
            // Explicitly connecting a second port may not silently detach the first.
            for l in a.links.iter().filter(|l| l.has(id)) {
                let peer = if l.joint == id { l.shaft } else { l.joint };
                if !wanted.contains(&peer) {
                    wanted.push(peer);
                }
            }
            let mut candidate = self.snap_scene(a);
            self.tip = match candidate.solve(id, &wanted, 70000.) {
                Ok(links) => {
                    a.get_mut(id).unwrap().pos = candidate.get(id).unwrap().pos;
                    a.links = candidate.links;
                    a.unresolved = candidate.unresolved;
                    a.axial = candidate.axial;
                    tr_format!(
                        "智能连接成功  ·  {} 处连接",
                        "Connected  ·  {} connections",
                        links.len()
                    )
                }
                Err(e) => e.into(),
            };
        } else {
            self.tip = tr!(
                "先选保持不动的零件，再按住 Shift 选要移动的零件",
                "Pick a fixed part, then Shift-click the moving part"
            )
            .into();
        }
    }
    fn capacity(&mut self, a: &Assembly, sku: &str) -> bool {
        if a.parts.len() >= 300
            || (sku == "PEGBOARD-600-450-P25"
                && a.parts.iter().filter(|p| p.sku == sku).count() >= 8)
        {
            self.tip = tr!("零件数量已达上限", "Scene limit reached").into();
            return false;
        }
        true
    }
    fn insert(&mut self, a: &mut Assembly, sku: &str, snap: bool) {
        if !self.capacity(a, sku) {
            return;
        }
        let center = self
            .active()
            .and_then(|id| a.get(id))
            .filter(|p| self.shown(p))
            .map_or(self.focus, |p| p.pos);
        let d = lookup(sku).unwrap();
        let point = if d.panel() {
            let mut point = V::Y * (center.y + 30.);
            if let Some(p) = self
                .active()
                .and_then(|i| a.get(i))
                .filter(|p| p.def().panel())
            {
                point.x = p.pos.x;
                point.z = p.pos.z;
            } else {
                let mut rods = a
                    .parts
                    .iter()
                    .filter(|p| {
                        self.pick.contains(&p.id) && p.def().rod() && p.axis(1).y.abs() > 0.99999
                    })
                    .map(|p| p.pos);
                if let (Some(x), Some(z)) = (rods.next(), rods.next()) {
                    let (min, max) =
                        rods.fold((x.min(z), x.max(z)), |(l, h), p| (l.min(p), h.max(p)));
                    point = (min + max) * 0.5 + V::Y * 30.;
                }
            }
            point
        } else if d.rod() {
            center + V::X * 100.
        } else {
            center + V::Z * 50.
        };
        let id = self.place(a, sku, point);
        // With a matching corner selected, a click seeds the new shaft at
        // its free socket. Pointer drops continue to use the normal snap radius.
        let corner_mate = snap
            && self.active().is_some_and(|other| {
                let Some(peer) = a.get(other).filter(|p| self.shown(p)) else {
                    return false;
                };
                ((d.corner() && peer.def().rod()) || (peer.def().corner() && d.rod()))
                    && a.solve(id, &[other], f32::INFINITY).is_ok()
            });
        if corner_mate {
            let part = a.get_mut(id).unwrap();
            part.home = Some(part.pos);
        }
        let attached = corner_mate || (snap && self.settle(a, id, None));
        self.edit.isolate.clear();
        self.select(a, id, false);
        self.activate = Some(Pane::Props);
        if attached {
            self.tip = tr!("已吸附并建立连接", "Snapped and connected").into();
        }
    }
    fn settle(&self, a: &mut Assembly, id: u32, view: Option<&View>) -> bool {
        let mut candidate = self.snap_scene(a);
        let connected = if let Some(v) = view {
            {
                let point = a.get(id).unwrap().pos;
                candidate.drag_snap(id, v.eye_at(point), v.scale_at(point))
            }
        } else {
            candidate.solve(id, &[], SNAP)
        }
        .is_ok();
        let contact = candidate.snap_contact(id, None);
        if connected || contact {
            let p = a.get_mut(id).unwrap();
            p.pos = candidate.get(id).unwrap().pos;
            p.home = Some(p.pos);
            a.links = candidate.links;
            a.surfaces = candidate.surfaces;
            a.unresolved = candidate.unresolved;
            a.axial = candidate.axial;
        }
        connected || contact
    }
    fn previous_stock<'a>(&self, a: &'a Assembly, sku: &str) -> Option<&'a Part> {
        self.active()
            .and_then(|i| a.get(i))
            .filter(|p| p.sku == sku && self.shown(p))
            .or_else(|| a.parts.iter().rev().find(|p| p.sku == sku && self.shown(p)))
    }
    fn place(&self, a: &mut Assembly, sku: &str, pos: V) -> u32 {
        let anchor = self
            .active()
            .and_then(|i| a.get(i))
            .filter(|p| self.shown(p))
            .map_or(V::ZERO, |p| p.rot);
        let previous = self
            .previous_stock(a, sku)
            .map(|p| (p.size, p.material, p.grid));
        let id = a.add(sku, pos.clamp(V::splat(-20000.), V::splat(20000.)));
        let p = a.get_mut(id).unwrap();
        p.home = Some(p.pos);
        if p.def().rod() {
            p.rot = match self.axis {
                0 => V::Z * (-90.),
                2 => V::X * 90.,
                _ => V::ZERO,
            };
        }
        if p.def().panel() {
            p.rot.y = anchor.y;
            if p.def().family == "pegboard-600" {
                p.rot.x = 90.;
            } else {
                p.material = Material::Acrylic;
            }
        } else if !p.def().rod() {
            p.rot = anchor;
        }
        if let Some((size, material, grid)) = previous {
            if p.def().panel() || p.def().rod() {
                p.size = size;
                p.grid = grid;
            }
            p.material = material;
        }
        id
    }
    fn placement(
        &self,
        a: &Assembly,
        sku: &str,
        pos: Pos2,
        view: &View,
        snap: bool,
    ) -> (Assembly, u32) {
        let mut scene = a.clone();
        let point = view.on_plane(pos, self.focus);
        let id = self.place(&mut scene, sku, point);
        if sku == "PANEL-001" {
            let p = scene.get_mut(id).unwrap();
            p.pos.y = (p.pos.y + p.size.y * 0.5).min(20000.);
            p.home = Some(p.pos);
        }
        if snap {
            self.settle(&mut scene, id, Some(view));
        }
        (scene, id)
    }
}
// Labels describe the part, while file formats and procurement exports keep the exact code.
fn size_label(d: &Def) -> String {
    let dia = d.diameter();
    match d.family.as_str() {
        "shaft-10" => tr_format!(
            "直径 {dia} mm · 长 {} mm",
            "Ø{dia} mm · {} mm long",
            d.stock()
        ),
        "para-10" => {
            let pitch = d.ports[0].at.distance(d.ports[1].at);
            tr_format!(
                "孔径 {dia} mm · 孔距 {pitch} mm",
                "Ø{dia} mm · Pitch {pitch} mm"
            )
        }
        "fixed-ring-10" => {
            let width = (d.max.y - d.min.y).round();
            tr_format!(
                "内径 {dia} mm · 厚 {width} mm",
                "Hole {dia} mm · Width {width} mm"
            )
        }
        _ if d.corner() => d.corner_spec(),
        "brake-caster-m8" => tr!("M8 螺纹", "M8 thread").into(),
        _ if dia > 0. => tr_format!("孔径 {dia} mm", "Hole {dia} mm"),
        _ => d.title().to_owned(),
    }
}

fn properties(ui: &mut Ui, p: &mut Part) {
    if p.def().review {
        ui.colored_label(
            crate::ui::Palette::of(ui).warning,
            tr!("请核对尺寸", "Verify dimensions"),
        );
    }
    part_fields::dimensions(ui, p);
}
fn advanced_properties(ui: &mut Ui, p: &mut Part) {
    if CATALOG
        .iter()
        .filter(|d| d.family == p.def().family)
        .nth(1)
        .is_some()
    {
        let mut sku = p.sku.clone();
        ComboBox::from_id_salt("free-sku")
            .width(ui.available_width() - 3.)
            .selected_text(size_label(p.def()))
            .show_ui(ui, |ui| {
                for d in CATALOG.iter().filter(|d| d.family == p.def().family) {
                    ui.selectable_value(&mut sku, d.sku.clone(), size_label(d));
                }
            });
        if sku != p.sku {
            p.set_sku(&sku);
        }
    }
    CollapsingHeader::new(tr!("方向和大小", "Transform"))
        .id_salt(("pose", p.id))
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                small(ui, tr!("等比缩放", "Scale"));
                ui.add(
                    DragValue::new(&mut p.scale)
                        .range(0.1..=10.)
                        .speed(0.01)
                        .suffix(" ×"),
                );
            });
            ui.collapsing(tr!("分别调整长宽高", "Scale per axis"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in ["X", "Y", "Z"].iter().enumerate() {
                        small(ui, *label);
                        let mut value = p.basis.col(i).length();
                        if ui
                            .add(
                                DragValue::new(&mut value)
                                    .range(0.1..=10.)
                                    .speed(0.01)
                                    .max_decimals(4),
                            )
                            .changed()
                        {
                            *p.basis.col_mut(i) = p.basis.col(i).normalize() * value;
                        }
                    }
                });
                if ui
                    .small_button(tr!("还原三个方向的比例", "Reset axes"))
                    .clicked()
                {
                    p.basis = glam::Mat3::IDENTITY;
                }
            });
            ui.horizontal(|ui| {
                for (k, t) in ["X +90°", "Y +90°", "Z +90°"].iter().enumerate() {
                    if button(ui, t, false).clicked() {
                        p.rot[k] = (p.rot[k] + 90.).rem_euclid(360.);
                    }
                }
            });
            if !p.def().panel() && !p.def().rod() {
                ui.horizontal(|ui| {
                    small(ui, tr!("翻转", "Flip"));
                    ui.checkbox(&mut p.mirror, "X");
                    ui.checkbox(&mut p.flip_y, "Y");
                    ui.checkbox(&mut p.flip_z, "Z");
                });
            }
        });
    if !p.ports().is_empty() {
        ui.collapsing(tr!("孔位与方向", "Hole positions"), |ui| {
            for (i, port) in p.ports().iter().enumerate() {
                let (_, d) = p.port(i);
                small(
                    ui,
                    format!(
                        "{}   Ø{}   [{:.2}, {:.2}, {:.2}]",
                        port.id,
                        port.dia * p.radial(i),
                        d.x,
                        d.y,
                        d.z
                    ),
                );
            }
        });
    }
}

impl Project {
    pub fn free(a: Assembly) -> Self {
        Self {
            assembly: Some(a),
            ..Default::default()
        }
    }
}
impl Studio {
    fn canvas(&mut self, ui: &mut Ui) {
        let ctx = &ui.ctx().clone();
        let a = self.project.assembly.as_mut().unwrap();
        let b = &mut self.bench;
        let r = ui.available_rect_before_wrap();
        self.mcp.canvas = Some(r);
        #[cfg(test)]
        ctx.data_mut(|d| d.insert_temp(Id::new("test-canvas"), r));
        let p = ui.painter_at(r);
        let bg = crate::ui::Palette::canvas_color(ui, b.display.background);
        let contrast = b.room_bg || bg.r().max(bg.g()).max(bg.b()) < 120;
        let cam = &mut self.cam;
        let exploded = b.display.exploding();
        let widgets = b.widgets;
        let canvas_response = ui.interact(r, ui.id().with("canvas-operations"), Sense::click());
        let view = b.canvas_view(*cam, r, a);
        let events = ctx.input(|i| i.events.clone());
        let obstructed = !ui.is_enabled()
            || b.edit.picker.is_some()
            || b.shelf.draft.is_some()
            || b.edit.resize.is_some()
            || b.edit.rack.is_some()
            || b.edit.rename.is_some()
            || b.edit.drill.is_some()
            || b.edit.help
            || b.edit.advanced
            || b.display.check_open
            || b.edit.confirm_delete
            || Popup::is_any_open(ctx);
        let allowed = |pos: Pos2| {
            r.contains(pos)
                && !widgets.iter().any(|w| w.contains(pos))
                && !obstructed
                && ctx.layer_id_at(pos) == Some(ui.layer_id())
        };
        if let Some(pos) = ctx
            .pointer_hover_pos()
            .filter(|pos| allowed(*pos) && b.moving.is_none())
        {
            let factor = ctx.input(|i| (i.smooth_scroll_delta.y * 0.003).exp() * i.zoom_delta());
            let old = cam.zoom;
            cam.zoom = (cam.zoom * factor).clamp(0.03, 35.);
            cam.pan += (cam.pan - (pos - r.center())) * (cam.zoom / old - 1.);
        }
        for event in &events {
            match *event {
                Event::PointerButton {
                    pos,
                    pressed: true,
                    button,
                    modifiers,
                } if allowed(pos) => {
                    b.begin(a, &view, *cam, pos, button, modifiers);
                }
                Event::PointerMoved(pos)
                | Event::PointerButton {
                    pos,
                    pressed: false,
                    ..
                } => {
                    let release = matches!(event, Event::PointerButton { .. });
                    if let Event::PointerButton { button, .. } = event
                        && b.moving.as_ref().is_some_and(|d| d.button != *button)
                    {
                        continue;
                    }
                    b.motion(
                        a,
                        &view,
                        cam,
                        pos,
                        release,
                        self.snap && !ctx.input(|i| i.modifiers.alt),
                    );
                    if release {
                        b.moving = None;
                        if let Some(sku) = b.drop.take().filter(|_| !exploded && allowed(pos))
                            && b.capacity(a, &sku)
                        {
                            let (scene, id) = b.placement(
                                a,
                                &sku,
                                pos,
                                &view,
                                self.snap && !ctx.input(|i| i.modifiers.alt),
                            );
                            b.edit.isolate.clear();
                            b.select(&scene, id, false);
                            b.activate = Some(Pane::Props);
                            if scene.links.len() > a.links.len()
                                || scene.surfaces.len() > a.surfaces.len()
                            {
                                b.tip = tr!("已吸附并建立连接", "Snapped and connected").into();
                            }
                            *a = scene;
                        }
                    }
                }
                Event::PointerGone | Event::WindowFocused(false) => {
                    // Keep the last camera angle when the pointer leaves the window.
                    // Part drags still cancel without committing a partial edit.
                    if let Some(d) = b.moving.take() {
                        *a = d.base;
                        if d.id.is_some() || !matches!(d.action, Handle::Free | Handle::Axis(_)) {
                            *cam = d.cam;
                        }
                    }
                    b.drop = None;
                    b.tip.clear();
                }
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => {
                    if let Some(d) = b.moving.take() {
                        *a = d.base;
                        *cam = d.cam;
                    }
                    b.drop = None;
                    b.tip.clear();
                }
                _ => {}
            }
        }
        let view = b.canvas_view(*cam, r, a);
        let menu = canvas_response.id.with("context");
        let clicked = canvas_response.secondary_clicked()
            && canvas_response.interact_pointer_pos().is_some_and(|pos| {
                allowed(pos)
                    || (Popup::is_id_open(ctx, menu)
                        && r.contains(pos)
                        && !widgets.iter().any(|w| w.contains(pos)))
            });
        let mut save = false;
        if !exploded {
            if clicked && let Some(pos) = canvas_response.interact_pointer_pos() {
                let target = view.hit_point(&b.visible(a), pos);
                if let Some((id, _)) = target {
                    if !b.pick.contains(&id) {
                        b.select(a, id, false);
                    }
                    b.activate = Some(Pane::Props);
                }
                ctx.data_mut(|d| d.insert_temp(menu, (pos, target)));
                Popup::open_id(ctx, menu);
            }
            if Popup::is_id_open(ctx, menu)
                && let Some((at, part)) = ctx.data(|d| d.get_temp::<(Pos2, Option<(u32, V)>)>(menu))
            {
                let size = if part.is_some() {
                    vec2(224., if b.group_options(a).0 { 704. } else { 549. })
                } else {
                    vec2(206., 395.)
                };
                // Keep the preview arc clear of the part menu. Anchor to
                // the committed pose so hovering never moves the menu.
                let mut at = at;
                if let Some((id, _)) = part
                    && b.single_turn_part(a) == Some(id)
                    && let Some(part) = a.get(id)
                {
                    let x = view.project(part.pos).x;
                    let gap =
                        (handles::projected(&view, part).width() * 0.6 + 32.).clamp(92., 205.);
                    at.x = if x <= r.center().x {
                        x + gap
                    } else {
                        x - gap - size.x
                    };
                }
                let at = at
                    .min(r.max - size - vec2(8., 8.))
                    .max(r.min + vec2(8., 8.));
                Popup::menu(&canvas_response)
                    .id(menu)
                    .open_memory(None)
                    .at_position(at)
                    .gap(0.)
                    .frame(docks::floating(ui).corner_radius(4))
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_width(size.x - 12.);
                        ui.set_max_height((r.height() - 36.).max(70.));
                        ui.spacing_mut().item_spacing.y = 0.;
                        ScrollArea::vertical()
                            .max_height((r.height() - 36.).max(70.))
                            .show(ui, |ui| {
                                if let Some((id, point)) = part {
                                    b.part_menu(ui, a, cam, id, point);
                                } else {
                                    save = b.blank_menu(ui, a, cam, self.snap);
                                }
                            });
                    });
            }
        }
        let visible = b.displayed(a);
        let (min, max) = visible.extents(false);
        if b.room_bg {
            let mut limit = 0.64_f32;
            if view.eye.y > 0.01 && view.eye.y < 0.94 && cam.tilt.cos() > 0. {
                for part in &visible.parts {
                    let (lo, hi) = part.aabb();
                    if (lo.y - min.y).abs() <= 1. {
                        let center = (lo + hi) * 0.5;
                        let rear = view.project(V::new(center.x, min.y, center.z));
                        limit = limit.min(((rear.y - r.top()) / r.height() - 0.045).max(0.43));
                    }
                }
            }
            b.paint_room(&p, r, limit);
        } else {
            p.rect_filled(r, 0, bg);
        }
        // Soft contact shadows tie parts on the lowest plane to the grid.
        if view.eye.y > 0.01 {
            for part in &visible.parts {
                let (lo, hi) = part.aabb();
                if (lo.y - min.y).abs() > 1. {
                    continue;
                }
                let center = view.project(V::new(part.pos.x, min.y, part.pos.z));
                let radius = (hi.x - lo.x).min(hi.z - lo.z).max(8.) * view.scale_at(part.pos);
                for i in 1..=12 {
                    let size = radius * (0.29 + i as f32 * 0.055);
                    p.add(Shape::ellipse_filled(
                        center,
                        vec2(size, (size * view.eye.y).max(0.5)),
                        Color32::from_black_alpha(5),
                    ));
                }
            }
        }
        let preview = b
            .drop
            .as_deref()
            .zip(ctx.pointer_hover_pos())
            .filter(|(_, p)| !exploded && allowed(*p))
            .map(|(sku, pos)| {
                b.placement(
                    a,
                    sku,
                    pos,
                    &view,
                    self.snap && !ctx.input(|i| i.modifiers.alt),
                )
            });
        let snapped = preview.as_ref().is_some_and(|(s, _)| {
            s.links.len() > a.links.len() || s.surfaces.len() > a.surfaces.len()
        });
        let (mut render, selected) = preview.map_or_else(
            || (visible.clone(), if exploded { None } else { b.active() }),
            |(s, id)| {
                let mut v = b.visible(&s);
                if v.get(id).is_none() {
                    v.parts.push(s.get(id).unwrap().clone());
                }
                (v, Some(id))
            },
        );
        if let Some(candidate) = self.mcp.candidate() {
            render = b.visible(candidate);
        }
        let turning = !exploded
            && b.drop.is_none()
            && !b.block_keys()
            && b.quick
                .render(ctx, &mut render, &b.pick, &view, b.wireframe);
        self.gpu.wireframe = b.wireframe;
        let tex = self.gpu.draw(
            &Project::free(render),
            selected
                .filter(|_| !turning || b.wireframe)
                .map(|v| v as usize),
            &view,
            ctx.pixels_per_point(),
            self.grid,
            contrast,
        );
        p.image(tex, r, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), WHITE);

        let overlay = p.with_clip_rect(Rect::from_min_max(pos2(r.min.x, r.min.y + 55.), r.max));
        if b.show_tags {
            let mut placed: Vec<Rect> = vec![];
            for part in &visible.parts {
                if b.pick.contains(&part.id)
                    && (b.pick.len() <= 6 || b.active() == Some(part.id))
                    && !exploded
                {
                    continue;
                }
                let anchor = view.project(part.pos);
                if !r.contains(anchor) {
                    continue;
                }
                let mut at = anchor - vec2(0., 19.);
                for n in 0..9 {
                    at = anchor
                        + vec2(
                            0.,
                            if n % 2 == 0 { -1. } else { 1. } * (19. + (n / 2) as f32 * 24.),
                        );
                    let rect = Rect::from_center_size(at, vec2(55., 23.));
                    if overlay.clip_rect().contains_rect(rect)
                        && !placed.iter().any(|p| p.intersects(rect))
                    {
                        placed.push(rect);
                        break;
                    }
                }
                overlay.line_segment([anchor, at], Stroke::new(1., INK));
                tag(&overlay, at, &part.label(), WHITE);
            }
        }
        if exploded {
            tag(
                &overlay,
                r.center_bottom() - vec2(0., 42.),
                tr!(
                    "拆开预览   ·   按 Esc 还原",
                    "Separated parts   ·   Esc to exit"
                ),
                WHITE,
            );
        } else {
            if self.dims && !visible.parts.is_empty() {
                let ext = max - min;
                let mut rect = Rect::NOTHING;
                for i in 0..8 {
                    let c = V::new(
                        if i & 1 == 0 { min.x } else { max.x },
                        if i & 2 == 0 { min.y } else { max.y },
                        if i & 4 == 0 { min.z } else { max.z },
                    );
                    rect.extend_with(view.project(c));
                }
                let x = rect.left() - 24.;
                let y = rect.bottom() + 17.;
                let st = Stroke::new(
                    1.,
                    if contrast {
                        Color32::from_white_alpha(185)
                    } else {
                        Color32::from_rgb(155, 165, 174)
                    },
                );
                overlay.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], st);
                overlay.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], st);
                for pt in [
                    pos2(x, rect.top()),
                    pos2(x, rect.bottom()),
                    pos2(rect.left(), y),
                    pos2(rect.right(), y),
                ] {
                    overlay.circle_filled(pt, 2.2, st.color);
                }
                dimension_tag(
                    &overlay,
                    pos2(x, rect.center().y),
                    format!("H  {}", precision::mm_text(ext.y)),
                );
                dimension_tag(
                    &overlay,
                    pos2(rect.center().x, y),
                    format!(
                        "W  {}    D  {}",
                        precision::mm_text(ext.x),
                        precision::mm_text(ext.z)
                    ),
                );
            }
            if b.port_view && !turning {
                for part in &visible.parts {
                    for k in part
                        .port_ids()
                        .filter(|_| part.def().family != "pegboard-600")
                    {
                        let at = view.project(part.port(k).0);
                        let used = a.links.iter().any(|l| {
                            (l.joint == part.id && l.port == k)
                                || (part.def().stem() && l.shaft == part.id)
                        });
                        if used && !b.pick.contains(&part.id) {
                            continue;
                        }
                        overlay.circle(
                            at,
                            3.5,
                            if used {
                                GREEN
                            } else {
                                Color32::from_rgb(255, 175, 60)
                            },
                            Stroke::new(1., INK),
                        );
                    }
                }
            }
            for &id in &b.pick {
                let Some(part) = visible.get(id) else {
                    continue;
                };
                if b.pick.len() > 1 {
                    overlay.rect_stroke(
                        handles::projected(&view, part).expand(2.),
                        3,
                        Stroke::new(1., ACCENT),
                        StrokeKind::Outside,
                    );
                }
                // A single part's label is positioned alongside its tool handles.
                if b.show_tags && b.pick.len() > 1 && (b.pick.len() <= 6 || b.active() == Some(id))
                {
                    tag(
                        &overlay,
                        view.project(part.pos) + vec2(0., -22.),
                        &part.label(),
                        GREEN,
                    );
                }
            }
            if turning {
                b.quick.overlay(&view, &overlay);
            } else {
                b.paint_tool(a, &view, &overlay, ctx);
            }
            if b.show_gaps
                && let [i, j] = b.pick.as_slice()
                && let Some((first, last)) = visible.get(*i).zip(visible.get(*j))
            {
                precision::paint_gaps(&overlay, &view, first, last);
                if self.dims
                    && let Some(s) = visible.surface_pair(*i, *j)
                {
                    let mut label = String::new();
                    if let Some((_, distance)) = s.measure(&visible) {
                        label =
                            tr_format!("表面间距 {distance:.3} mm", "Surface gap {distance:.3} mm");
                    }
                    if !s.current(&visible) {
                        label.push_str(tr!("   需要修复", "   Needs repair"));
                    }
                    if !label.is_empty() {
                        tag(&overlay, r.center_bottom() - vec2(0., 90.), &label, WHITE);
                    }
                }
            }
        }
        if let Some((pos, d)) = ctx
            .pointer_hover_pos()
            .zip(b.drop.as_ref().and_then(|s| lookup(s)))
        {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            tag(
                &ctx.debug_painter(),
                pos + vec2(0., -25.),
                if snapped {
                    tr!("松开鼠标即可连接", "Release to connect")
                } else {
                    d.title()
                },
                if snapped { GREEN } else { WHITE },
            );
        }
        if !a.parts.is_empty() && visible.parts.is_empty() {
            tag(
                &p,
                r.center(),
                tr!(
                    "当前无可见零件，按 ⇧H 显示全部",
                    "No visible parts. Press ⇧H to show all"
                ),
                WHITE,
            );
        }
        if a.parts.is_empty() && b.drop.is_none() {
            tag(
                &p,
                r.center(),
                tr!("从组件库拖入光轴或连接件", "Drag in a shaft or a connector"),
                WHITE,
            );
        }
        let o = r.left_bottom() + vec2(57., -55.);
        p.circle_filled(
            o,
            44.,
            if contrast {
                Color32::from_black_alpha(96)
            } else {
                Color32::from_white_alpha(155)
            },
        );
        p.circle_stroke(
            o,
            44.,
            Stroke::new(1., Color32::from_gray(150).gamma_multiply(0.35)),
        );
        for (k, axis) in AXES.iter().enumerate() {
            let t = o + vec2(
                view.motion(Vec2::X).normalize().dot(*axis),
                view.motion(Vec2::Y).normalize().dot(*axis),
            ) * 32.;
            p.line_segment([o, t], Stroke::new(1.6, COLORS[k]));
            p.circle_filled(t, 8.5, COLORS[k]);
            p.text(
                t,
                Align2::CENTER_CENTER,
                ["X", "Y", "Z"][k],
                FontId::proportional(10.),
                WHITE,
            );
        }
        p.circle_filled(o, 3., INK);
        b.widgets = b.controls(
            ui,
            r,
            a,
            cam,
            [&mut self.snap, &mut self.grid, &mut self.dims],
        );
        if save {
            self.save(false);
        }
    }
}
fn dimension_tag(p: &Painter, pos: Pos2, text: String) {
    let label = p.layout_no_wrap(text, FontId::proportional(11.5), INK);
    let r = Rect::from_center_size(pos, label.size() + vec2(16., 10.));
    p.rect(
        r,
        6,
        WHITE,
        Stroke::new(1., crate::ui::LINE),
        StrokeKind::Inside,
    );
    p.galley(pos - label.size() * 0.5, label, INK);
}
#[cfg(test)]
mod surface_tests {
    include!("mcp/metal.rs");
    mod part_edit;
    mod preview;
    mod resume;
    mod toolbar;
    use super::*;
    use eframe::App;
    fn render_state() -> egui_wgpu::RenderState {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let target_format = wgpu::TextureFormat::Bgra8Unorm;
        let renderer = egui_wgpu::Renderer::new(&device, target_format, Default::default());
        egui_wgpu::RenderState {
            available_adapters: vec![adapter.clone()],
            adapter,
            device,
            queue,
            target_format,
            renderer: std::sync::Arc::new(eframe::egui::mutex::RwLock::new(renderer)),
        }
    }
    struct Harness {
        ctx: Context,
        app: Studio,
        labels: std::collections::HashMap<String, Pos2>,
        size: Vec2,
    }
    impl Harness {
        fn tick(&mut self, events: Vec<Event>) {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                modifiers: events
                    .iter()
                    .find_map(|e| match e {
                        Event::PointerButton { modifiers, .. } => Some(*modifiers),
                        _ => None,
                    })
                    .unwrap_or_default(),
                events,
                ..Default::default()
            };
            let result = self.ctx.run_ui(raw, |ctx| {
                self.app.ui(ctx, &mut eframe::Frame::_new_kittest())
            });
            if let Some(rs) = self
                .ctx
                .data(|d| d.get_temp::<egui_wgpu::RenderState>(Id::new("mcp-readback")))
            {
                mcp_frame(&self.ctx, &rs, &result);
            }
            self.labels.clear();
            for shape in result.shapes {
                if let Shape::Text(t) = shape.shape {
                    self.labels
                        .entry(t.galley.text().to_owned())
                        .or_insert(t.pos + t.galley.size() * 0.5);
                }
            }
        }
        fn drag(&mut self, from: Pos2, to: Pos2, shift: bool) {
            let event = |pos, pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers {
                    shift,
                    ..Default::default()
                },
            };
            self.tick(vec![Event::PointerMoved(from)]);
            self.tick(vec![event(from, true)]);
            if to != from {
                self.tick(vec![Event::PointerMoved(from.lerp(to, 0.2))]);
            }
            self.tick(vec![Event::PointerMoved(to)]);
            self.tick(vec![]);
            self.tick(vec![event(to, false)]);
            self.tick(vec![]);
        }
        fn click(&mut self, t: &str) {
            let p = self
                .labels
                .get(t)
                .copied()
                .or_else(|| self.ctx.data(|d| d.get_temp::<Pos2>(Id::new(("tool", t)))))
                .unwrap_or_else(|| panic!("missing {t}"));
            self.drag(p, p, false);
        }
        fn a(&self) -> &Assembly {
            self.app.project.assembly.as_ref().unwrap()
        }
    }
    fn studio() -> Harness {
        let ctx = Context::default();
        let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
        cc.wgpu_render_state = Some(render_state());
        let mut h = Harness {
            ctx,
            app: Studio::new(&cc),
            labels: Default::default(),
            size: vec2(1440., 880.),
        };
        h.tick(vec![]);
        h.tick(vec![]);
        h
    }
    #[test]
    fn metal_settings_sections_share_one_modal() {
        let mut h = studio();
        h.size = vec2(1190., 720.);
        h.tick(vec![]);
        h.tick(vec![]);
        let initial = h.app.project.clone();
        h.click("设置");
        h.tick(vec![]);
        h.tick(vec![]);
        let bounds = |ctx: &Context| {
            ctx.data(|d| d.get_temp::<Rect>(Id::new("dialog-bounds")))
                .unwrap()
        };
        let frame = bounds(&h.ctx);
        assert!(Rect::from_min_size(Pos2::ZERO, h.size).contains_rect(frame));
        h.click("纯色");
        assert!(!h.app.bench.background().1);
        h.click("客厅背景");
        assert!(h.app.bench.background().1);
        for (section, content) in [
            ("本机文件", "管理本机文件"),
            ("模板与示例", "可调尺寸的书架"),
            ("备份与恢复", "备份全部本地文件…"),
            ("软件更新", "检查更新"),
            ("常规", "语言与外观"),
        ] {
            h.click(section);
            h.tick(vec![]);
            assert!(h.labels.contains_key(content), "{section}");
            assert_eq!(bounds(&h.ctx), frame);
        }
        h.click("备份与恢复");
        h.app.import_backup("tests/fixtures/legacy.json".into());
        h.tick(vec![]);
        assert!(h.labels.contains_key("返回备份与恢复"));
        assert_eq!(bounds(&h.ctx), frame);
        h.click("返回备份与恢复");
        assert!(h.app.library.imports.is_empty());
        h.app.import_backup("tests/fixtures/legacy.json".into());
        h.tick(vec![]);
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.library.imports.is_empty());
        assert!(!h.app.settings_open());
        assert_eq!(initial, h.app.project);
    }
    #[test]
    fn metal_update_check_and_banner() {
        let mut h = studio();
        let initial = h.app.project.clone();
        let file = std::env::temp_dir().join(format!("update-{}.json", std::process::id()));
        std::fs::write(
            &file,
            r#"{"english":false,"dark":false,"rgb":[32,48,60],"room":true}"#,
        )
        .unwrap();
        h.app.restore_preferences(&h.ctx, file.clone());
        assert!(!h.app.updates.disabled);
        let next = semver::Version::new(0, 99, 0);
        h.app.updates.fixture = Some(Ok(Some(next.clone())));
        h.app.updates.poll(&h.ctx, true);
        h.tick(vec![]);
        h.tick(vec![]);
        assert!(h.labels.contains_key("发现新版本  v0.99.0"));
        h.click("稍后提醒");
        assert!(!h.labels.contains_key("查看更新"));
        h.app.updates.fixture = Some(Err(crate::updates::CheckError::Limited));
        h.click("设置");
        h.tick(vec![]);
        h.click("软件更新");
        h.click("检查更新");
        h.tick(vec![]);
        assert!(h.app.settings_open());
        assert!(
            h.labels
                .contains_key("GitHub 暂时限制了检查次数，请稍后重试。")
        );
        assert!(h.labels.contains_key("打开 GitHub 发布页"));
        h.app.updates.fixture = Some(Ok(Some(next)));
        h.click("重新检查");
        h.tick(vec![]);
        assert!(h.labels.contains_key("查看更新并下载"));
        assert!(!h.labels.contains_key("打开 GitHub 发布页"));
        h.click("自动检查更新");
        assert!(h.app.updates.disabled);
        h.app.updates.disabled = false;
        h.app.restore_preferences(&h.ctx, file.clone());
        assert!(h.app.updates.disabled);
        std::fs::remove_file(file).unwrap();
        h.click("关闭");
        assert!(!h.app.settings_open());
        h.app.updates.fixture = Some(Ok(None));
        h.click("设置");
        h.tick(vec![]);
        h.click("软件更新");
        h.click("检查更新");
        h.tick(vec![]);
        assert!(h.labels.contains_key("目前没有可用更新"));
        h.click("关闭");
        assert_eq!(initial, h.app.project);
    }

    #[test]
    fn each_catalog_size_is_identifiable_without_codes() {
        let mut seen = std::collections::HashSet::new();
        for d in CATALOG.iter() {
            let label = size_label(d);
            assert!(!label.contains(&d.sku));
            assert!(seen.insert((&d.family, label.clone())), "{} {label}", d.sku);
        }
    }
    #[test]
    fn dock_move_reset_and_focus() {
        let mut h = studio();
        let original = h.app.project.clone();
        let place = |h: &Harness, t| {
            h.ctx.data(|d| {
                d.get_temp::<Rect>(Id::new(("dock-title", t)))
                    .unwrap()
                    .center()
            })
        };
        let from = place(&h, Pane::Props);
        let to = place(&h, Pane::Library);
        h.drag(from, to, false);
        let docks = h.app.docks.as_ref().unwrap();
        assert_eq!(
            docks.find_tab(&Pane::Props).unwrap().node_path(),
            docks.find_tab(&Pane::Library).unwrap().node_path()
        );
        h.click("重置布局");
        let docks = h.app.docks.as_ref().unwrap();
        assert_eq!(
            docks.find_tab(&Pane::Props).unwrap().node_path(),
            docks.find_tab(&Pane::Tree).unwrap().node_path()
        );
        h.click("专注视图");
        assert!(h.app.bench.solo && !h.labels.contains_key("精密光轴"));
        h.click("专注视图");
        h.size = vec2(1190., 720.);
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("清单");
        assert!(h.labels.contains_key("制作前请核对尺寸和零件间距"));
        h.click("零件列表");
        h.click("R-001");
        h.click("属性");
        assert!(h.labels.contains_key("长度"));
        assert!(h.labels.contains_key("直径"));
        assert!(!h.labels.keys().any(|s| s.contains("SHAFT-")
            || s.contains("沿光轴调位置")
            || s.contains("连接详情")
            || s.contains("每次移动")
            || s.contains("等比缩放")));
        assert_eq!(h.app.project, original);
        assert!(h.app.undo.is_empty());
        h.click("创建");
        h.tick(vec![]);
        h.click("三层置物架");
        assert_eq!(h.a().parts.len(), 35);
        assert_eq!(h.app.bench.pick.len(), 35);
        h.click("属性");
        assert!(h.labels.contains_key("整体尺寸"));
        assert!(!h.labels.contains_key("自由装配"));
        h.click("创建");
        h.tick(vec![]);
        h.click("空白工程");
        h.tick(vec![]);
        assert!(h.a().parts.is_empty());
    }

    #[test]
    fn metal_modifier_pan_multiselect_and_rotation_handle() {
        let mut h = studio();
        h.key(Key::Num1, Modifiers::NONE);
        h.click("R-001");
        let v = h.view();
        let pt = v.project(h.a().get(3).unwrap().pos);
        let before = h.a().clone();
        h.drag(pt, pt + vec2(41., -25.), true);
        assert_eq!(h.app.cam.pan, vec2(41., -25.));
        assert_eq!(h.a(), &before);
        assert_eq!(h.app.bench.pick, vec![1]);
        let pt = h.view().project(h.a().get(3).unwrap().pos);
        assert!(h.labels.contains_key("全部零件"));
        h.drag(pt, pt, true);
        assert!(h.labels.contains_key("编辑属性"));
        assert_eq!(h.app.bench.pick, vec![1, 3]);
        h.drag(pt, pt, true);
        h.key(Key::R, Modifiers::NONE);
        let center = h.view().project(h.a().get(1).unwrap().pos);
        h.drag(center + vec2(-53., 53.), center + vec2(53., 53.), false);
        assert_eq!(h.app.bench.edit.rotation_axis, 2);
        assert!(h.a().get(1).unwrap().axis(1).x.abs() > 0.999);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &before);
    }
    #[test]
    fn metal_board_defaults_and_transparent_draw_order() {
        let mut h = studio();
        h.click("创建");
        h.tick(vec![]);
        h.click("空白工程");
        h.tick(vec![]);
        h.click("层板");
        let p = h.a().parts.first().unwrap();
        assert_eq!(p.finish(), Material::Acrylic);
        assert_eq!(p.pos.y, 30.);
        let mut a = h.a().clone();
        a.add("SHAFT-10-500", V::ZERO);
        a.add("PANEL-001", V::Y * 90.);
        let mut glass = vec![];
        let data = assembly_batches(&a, Some(1), &mut glass);
        assert_eq!(glass.len(), 1);
        assert!(glass[0].range.start > 0);
        assert_eq!(glass[0].range.end as usize, data.len());
        assert_eq!(glass[0].center, p.pos);
    }
    #[test]
    fn metal_catalog_usage_and_variant() {
        let mut h = studio();
        h.click("创建");
        h.tick(vec![]);
        h.click("空白工程");
        h.tick(vec![]);
        h.click("搜索组件、用途或型号");
        h.tick(vec![Event::Text("轴向限位".into())]);
        h.tick(vec![]);
        assert!(h.labels.contains_key("限位器"));
        assert!(!h.labels.contains_key("精密光轴"));
        h.right(h.labels["限位器"]);
        let sku = CATALOG
            .iter()
            .find(|p| p.family == "fixed-ring-10")
            .unwrap()
            .sku
            .clone();
        h.click(&size_label(lookup(&sku).unwrap()));
        assert_eq!(h.a().parts[0].sku, sku);
        assert_eq!(h.a().parts.len(), 1);
    }
    #[test]
    fn metal_focus_isometric_and_bom() {
        let mut h = studio();
        h.key(Key::Num0, Modifiers::NONE);
        assert_eq!((h.app.cam.yaw, h.app.cam.tilt), Camera::ISO);
        let point = h.a().get(1).unwrap().pos;
        let v = h.view();
        let click = v.project(point);
        assert_eq!(v.hit(h.a(), click), Some(1));
        h.drag(click, click, false);
        assert_eq!(h.app.bench.pick, vec![1]);
        let yaw = h.app.cam.yaw;
        h.key(Key::F, Modifiers::NONE);
        assert_eq!((h.app.cam.yaw, h.app.cam.tilt), Camera::ISO);
        assert_eq!(h.app.cam.yaw, yaw);
        assert!(h.app.bench.focus.distance(point) < 0.01);
        h.click("操作");
        h.click("在清单中查看");
        h.tick(vec![]);
        let spec = h.a().get(1).unwrap().spec();
        h.click(&spec);
        assert_eq!(h.app.bench.pick, vec![1, 3]);
        h.key(Key::Num2, Modifiers::NONE);
        assert_eq!(
            (h.app.cam.yaw, h.app.cam.tilt),
            (std::f32::consts::FRAC_PI_2, 0.)
        );
    }
    #[test]
    fn metal_rename_escape_confirm_and_undo() {
        let mut h = studio();
        h.key(Key::A, Modifiers::COMMAND);
        h.key(Key::G, Modifiers::COMMAND);
        let original = h.a().clone();
        let count = h.app.undo.len();
        h.key(Key::F2, Modifiers::NONE);
        assert!(h.app.bench.edit.rename.is_some());
        h.tick(vec![Event::Text("搁架".into())]);
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.bench.edit.rename.is_none());
        assert_eq!(h.a(), &original);
        h.key(Key::F2, Modifiers::NONE);
        h.tick(vec![Event::Text("主架".into())]);
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.a().parts.iter().all(|p| p.group_name.ends_with("主架")));
        assert_eq!(h.app.undo.len(), count + 1);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &original);
    }
    #[test]
    fn metal_rack_apply_undo_redo() {
        let mut h = studio();
        let mut a = Assembly::default();
        a.add("SHAFT-10-500", V::new(40., 140., 12.));
        a.add("PANEL-001", V::new(38., 182., 10.));
        h.app.replace(Project::free(a.clone()), None);
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("操作");
        h.click("整架智能对齐…");
        h.tick(vec![]);
        h.click("对齐并连接");
        assert_ne!(h.a(), &a);
        let after = h.a().clone();
        assert_eq!(h.app.undo.len(), 1);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(&a, h.a());
        h.key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(h.a(), &after);
    }
    #[test]
    fn metal_drop_embeds_without_replacing_project() {
        let mut h = studio();
        let original = h.a().clone();
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/room.png");
        h.app.dropped(path);
        assert!(h.a().reference.is_some());
        assert_eq!(h.a().parts, original.parts);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &original);
        let path = std::env::temp_dir().join(format!("axis-drop-{}-part.stl", std::process::id()));
        std::fs::write(&path,b"solid test\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 10 5\nendloop\nendfacet\nendsolid test\n").unwrap();
        h.app.dropped(path.clone());
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            h.a().parts.len(),
            original.parts.len() + 1,
            "{}",
            h.app.bench.tip
        );
        assert!(h.a().valid());
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &original);
    }
    #[test]
    fn metal_free_assembly_ui() {
        let mut h = studio();
        h.click("创建");
        h.tick(vec![]);
        h.click("空白工程");
        h.tick(vec![]);
        assert!(h.a().parts.is_empty());
        let rod = pos2(702., 450.);
        h.drag(h.labels["精密光轴"], rod, false);
        assert_eq!(h.a().parts.len(), 1);
        h.drag(h.labels["同径双孔十字夹"], rod + vec2(8., -95.), false);
        assert_eq!(h.a().parts.len(), 2);
        assert_eq!(h.a().links.len(), 1);
        assert!(h.a().valid());
        let attached = h.app.project.clone();
        // Preview calculations may not modify the document or undo stack.
        let view = h.app.cam.assembly_view(
            Rect::from_min_size(Pos2::ZERO, vec2(700., 700.)),
            V::ZERO,
            600.,
        );
        let (preview, _) = h.app.bench.placement(
            h.a(),
            "LIMITER-D10-B10-OD30",
            view.project(h.a().parts[0].pos),
            &view,
            true,
        );
        assert_eq!(preview.links.len(), 2);
        assert_eq!(attached, h.app.project);
        h.click("属性");
        h.click("断开");
        h.tick(vec![]);
        assert_eq!(h.a().links.len(), 0);
        assert!(!h.labels.contains_key("一起移动") && !h.labels.contains_key("断开"));
        assert!(h.labels.contains_key("智能连接"));
        h.tick(vec![Event::Key {
            key: Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
        h.tick(vec![Event::Key {
            key: Key::Z,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
        assert_eq!(h.app.project, attached);
        let off = rod + vec2(140., -80.);
        h.drag(rod + vec2(8., -95.), off, false);
        assert!(h.a().links.is_empty());
        h.drag(rod, rod, false);
        h.drag(off, off, true);
        assert_eq!(h.app.bench.pick, vec![1, 2]);
        assert!(h.labels.contains_key("编辑属性"));
        h.click("智能连接");
        assert_eq!(h.a().links.len(), 1);
        assert!(h.a().valid());
        let path = std::env::temp_dir().join(format!("af-free-{}.axisframe", std::process::id()));
        h.app.path = Some(path.clone());
        h.click("保存");
        assert_eq!(read(&path).unwrap(), h.app.project);
        h.click("创建");
        h.tick(vec![]);
        h.click("空白工程");
        h.tick(vec![]);
        h.app.load(path.clone());
        assert_eq!(h.a().links.len(), 1);
        assert!(h.a().valid());
        std::fs::remove_file(path).unwrap();

        h.app.load("examples/十字夹双轴练习.axisframe".into());
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("R-001");
        for label in ["R-002", "J-003"] {
            let p = h.labels[label];
            h.drag(p, p, true);
        }
        assert_eq!(h.app.bench.pick, vec![1, 2, 3]);
        h.click("属性");
        h.click("智能连接");
        assert_eq!(h.a().links.len(), 2);
        assert!(h.a().valid());
    }
    impl Harness {
        fn key(&mut self, key: Key, m: Modifiers) {
            for pressed in [true, false] {
                self.tick(vec![Event::Key {
                    key,
                    physical_key: None,
                    modifiers: m,
                    pressed,
                    repeat: false,
                }]);
            }
            self.tick(vec![]);
        }
        fn view(&self) -> View {
            let r = self
                .ctx
                .data(|d| d.get_temp::<Rect>(Id::new("test-canvas")))
                .unwrap();
            self.app.bench.canvas_view(self.app.cam, r, self.a())
        }
        fn right(&mut self, at: Pos2) {
            self.tick(vec![Event::PointerMoved(at)]);
            for pressed in [true, false] {
                self.tick(vec![Event::PointerButton {
                    button: PointerButton::Secondary,
                    pos: at,
                    modifiers: Modifiers::NONE,
                    pressed,
                }]);
            }
            self.tick(vec![]);
            self.tick(vec![]);
        }
    }
    #[test]
    fn metal_shaft_handles_limit_and_cancel() {
        let mut h = studio();
        h.key(Key::Num1, Modifiers::NONE);
        h.click("R-001");
        let original = h.a().clone();
        let view = h.view();
        let end = view.project(original.get(1).unwrap().pos + V::Y * 250.);
        let count = h.app.undo.len();
        h.drag(end, end + vec2(0., 180.), false);
        assert!(
            (h.a().get(1).unwrap().size.y - 400.).abs() < 0.1,
            "{}",
            h.app.bench.tip
        );
        assert_eq!(h.a().links, original.links);
        assert_eq!(h.app.undo.len(), count + 1);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a(), &original);
        h.click("零件列表");
        h.click("R-001");
        let arrow = end - vec2(0., 24.);
        h.drag(arrow, arrow, false);
        assert!(
            (h.a().get(1).unwrap().pos.y - 1.).abs() < 0.01,
            "{}",
            h.app.bench.tip
        );
        let step = h.a().clone();
        let press = |pressed| Event::PointerButton {
            pos: arrow,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.tick(vec![press(true)]);
        h.tick(vec![Event::PointerMoved(arrow + vec2(0., 65.))]);
        assert_ne!(h.a(), &step);
        h.key(Key::Escape, Modifiers::NONE);
        h.tick(vec![press(false)]);
        assert_eq!(h.a(), &step);
        assert_eq!(h.app.undo.len(), count + 1);
    }
    #[test]
    fn metal_selection_groups_and_clipboard() {
        let mut h = studio();
        h.key(Key::Num1, Modifiers::NONE);
        let view = h.view();
        let pt = view.project(h.a().get(1).unwrap().pos);
        h.key(Key::B, Modifiers::NONE);
        h.drag(pt - vec2(12., 15.), pt + vec2(12., 15.), false);
        assert_eq!(h.app.bench.pick, vec![1]);
        h.key(Key::I, Modifiers::NONE);
        assert_eq!(h.app.bench.visible(h.a()).parts.len(), 1);
        h.key(Key::Escape, Modifiers::NONE);
        h.click("零件列表");
        h.click("R-001");
        h.key(Key::H, Modifiers::NONE);
        h.key(Key::A, Modifiers::COMMAND);
        assert_eq!(h.app.bench.pick.len(), 9);
        h.key(Key::H, Modifiers::SHIFT);
        h.key(Key::A, Modifiers::COMMAND);
        assert_eq!(h.app.bench.pick.len(), 10);
        h.key(Key::G, Modifiers::COMMAND);
        assert!(h.a().parts.iter().all(|p| p.group == Some(1)));
        h.key(Key::L, Modifiers::NONE);
        let old = h.a().clone();
        h.drag(pt, pt + vec2(40., 0.), false);
        assert_eq!(h.a(), &old);
        h.key(Key::L, Modifiers::NONE);
        h.drag(pt, pt + vec2(40., 0.), false);
        assert!(
            h.a()
                .parts
                .iter()
                .zip(old.parts.iter())
                .all(|(p, q)| p.pos.x > q.pos.x)
        );
        assert_eq!(h.a().links, old.links);
        h.tick(vec![Event::Copy]);
        h.tick(vec![Event::Paste("ordinary text".into())]);
        assert_eq!(h.a().parts.len(), 10);
        let data = serde_json::to_string(&h.app.bench.edit.clipboard).unwrap();
        h.tick(vec![Event::Paste(format!("AxisFrame/parts/1\n{data}"))]);
        assert_eq!(h.a().parts.len(), 20);
        assert_eq!(h.a().links.len(), 20);
        assert!(h.a().valid());
        h.key(Key::G, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(h.a().parts[10..].iter().all(|p| p.group.is_none()));
        h.key(Key::Backspace, Modifiers::NONE);
        assert!(h.app.bench.edit.confirm_delete);
        h.click("确认删除");
        assert_eq!(h.a().parts.len(), 10);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a().parts.len(), 20);
    }
    #[test]
    fn metal_context_rotate_scale_and_help() {
        let mut h = studio();
        h.key(Key::Num1, Modifiers::NONE);
        let pt = h.view().project(h.a().get(1).unwrap().pos);
        h.right(pt);
        assert_eq!(h.app.bench.pick, vec![1]);
        assert!(h.labels.contains_key("快捷旋转"));
        h.click("镜像复制");
        assert_eq!(h.a().parts.len(), 11);
        let id = h.app.bench.active().unwrap();
        h.key(Key::R, Modifiers::NONE);
        h.key(Key::Z, Modifiers::NONE);
        let center = h.view().project(h.a().get(id).unwrap().pos);
        h.drag(center + vec2(75., 0.), center + vec2(52., -54.), false);
        let dir = h.a().get(id).unwrap().q() * V::Y;
        assert!((dir.x.abs() - 0.5_f32.sqrt()).abs() < 1e-4, "{dir:?}");
        h.key(Key::S, Modifiers::NONE);
        let handle = center + vec2(55., -55.);
        h.drag(handle, handle + vec2(15., -15.), false);
        assert!(h.a().get(id).unwrap().scale > 1.);
        h.key(Key::F1, Modifiers::NONE);
        assert!(h.app.bench.edit.help);
        h.click("关闭");
        assert!(!h.app.bench.edit.help);
        h.click("操作");
        assert!(!h.labels.contains_key("隐藏所选"));
        toolbar::hover(&mut h, "显示与锁定");
        assert!(h.labels["H"].x > h.labels["隐藏所选"].x);
        h.click("隐藏所选");
        assert!(h.a().get(id).unwrap().hidden);
        h.click("操作");
        assert!(h.labels["⇧H"].x > h.labels["显示全部"].x);
        h.click("显示全部");
        assert!(!h.a().get(id).unwrap().hidden);
    }
    #[test]
    fn metal_option_drag_preview_is_transactional() {
        let mut h = studio();
        h.key(Key::Num1, Modifiers::NONE);
        let start = h.view().project(h.a().get(1).unwrap().pos);
        let finish = start + vec2(70., 0.);
        let pointer = |pos, pressed, alt| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers {
                alt,
                ..Default::default()
            },
        };
        h.key(Key::A, Modifiers::COMMAND);
        let initial = h.a().clone();
        h.tick(vec![pointer(start, true, true)]);
        h.tick(vec![pointer(start, false, true)]);
        assert_eq!(&initial, h.a());
        h.tick(vec![pointer(start, true, true)]);
        for t in [0.2, 0.4, 0.6, 0.8, 1.] {
            h.tick(vec![Event::PointerMoved(start.lerp(finish, t))]);
            assert_eq!(h.a().parts.len(), 20);
            assert_eq!(h.a().links.len(), 20);
        }
        h.key(Key::Escape, Modifiers::NONE);
        h.tick(vec![pointer(finish, false, false)]);
        assert_eq!(&initial, h.a());
        assert!(h.app.undo.is_empty());
        h.tick(vec![pointer(start, true, true)]);
        h.tick(vec![pointer(finish, false, true)]);
        assert_eq!(h.a().parts.len(), 20);
        assert_eq!(h.a().links.len(), 20);
        assert_eq!(h.app.bench.pick.len(), 10);
        assert_eq!(h.app.undo.len(), 1);
        assert!(h.a().valid());
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(&initial, h.a());
        h.tick(vec![pointer(start, true, false)]);
        h.tick(vec![pointer(finish, false, true)]);
        assert_eq!(h.a().parts.len(), 10);
        assert!(h.a().get(1).unwrap().pos.x > initial.get(1).unwrap().pos.x);
    }

    #[test]
    fn metal_input_focus_and_visibility() {
        let mut h = studio();
        h.click("R-001");
        let original = h.a().clone();
        h.click("搜索组件、用途或型号");
        assert!(h.ctx.text_edit_focused());
        for k in [Key::L, Key::D, Key::H, Key::Delete] {
            h.key(k, Modifiers::NONE);
        }
        assert_eq!(h.a(), &original);
        assert!(!h.app.bench.edit.confirm_delete);
        h.key(Key::Escape, Modifiers::NONE);
        h.click("R-001");
        h.key(Key::H, Modifiers::NONE);
        assert!(h.a().get(1).unwrap().hidden);
        h.key(Key::F, Modifiers::NONE);
        let visible = h.app.bench.visible(h.a());
        assert!(visible.get(1).is_none());
        assert!(visible.valid());
        h.key(Key::H, Modifiers::SHIFT);
        assert_eq!(h.a(), &original);
    }

    #[test]
    fn metal_panel_resize_and_swap() {
        let mut h = studio();
        h.click("R-001");
        let pt = h.labels["J-002"];
        h.drag(pt, pt, true);
        h.click("属性");
        h.click("换一个零件移动");
        assert_eq!(h.app.bench.pick, vec![2, 1]);
        let mut a = Assembly::default();
        let id = a.add("PANEL-001", V::ZERO);
        h.app.replace(Project::free(a), None);
        h.key(Key::Num3, Modifiers::NONE);
        h.click("P-001");
        let v = h.view();
        let edge = v.project(V::X * 440.);
        h.drag(edge, edge - vec2(33., 0.), false);
        let p = h.a().get(id).unwrap();
        assert!(p.size.x < 880.);
        assert!((p.pos.x - p.size.x * 0.5 + 440.).abs() < 0.01);
        assert!(h.a().valid());
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a().get(id).unwrap().size.x, 880.);
    }
    #[test]
    fn metal_three_view_drill_move_cancel_undo() {
        let mut h = studio();
        let mut a = Assembly::default();
        let id = a.add("PANEL-001", V::ZERO);
        a.get_mut(id).unwrap().size = V::new(280., 40., 160.);
        h.app.replace(Project::free(a), None);
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("P-001");
        h.click("属性");
        h.click("打孔");
        h.tick(vec![]);
        h.tick(vec![]);
        assert!(!h.labels.contains_key("允许孔相交"));
        h.click("更多设置");
        assert!(h.labels.contains_key("允许孔相交"));
        h.click("更多设置");
        h.click("在中心打孔");
        h.click("3D 预览");
        h.tick(vec![]);
        assert!(h.app.bench.edit.drill.as_ref().unwrap().has_solid());
        assert!(h.a().parts[0].bores.is_empty());
        h.click("3D 预览");
        let rect = h
            .ctx
            .data(|d| d.get_temp::<Rect>(Id::new("drill-plane")))
            .unwrap();
        h.drag(rect.center(), rect.center() + vec2(65., 45.), false);
        h.tick(vec![]);
        assert!(h.labels.contains_key("自动 · 右下角"));
        assert!(h.labels.contains_key("距右"));
        assert!(h.labels.contains_key("距下"));
        h.click("正视");
        h.click("在中心打孔");
        h.click("侧视");
        assert!(h.a().get(id).unwrap().bores.is_empty());
        h.click("应用打孔");
        let holes = &h.a().get(id).unwrap().bores;
        assert_eq!(holes.len(), 2);
        assert!(holes[0].at.x > 30.);
        assert_eq!(holes[1].axis, 2);
        h.click("打孔");
        h.tick(vec![]);
        h.click("删除此孔");
        h.click("取消");
        assert_eq!(h.a().get(id).unwrap().bores.len(), 2);
        h.key(Key::Z, Modifiers::COMMAND);
        assert!(h.a().get(id).unwrap().bores.is_empty());
    }
    #[test]
    fn metal_restore_axial_record_and_undo() {
        let mut h = studio();
        h.size = vec2(1512., 1160.);
        let mut a = Assembly::default();
        let shaft = a.add("SHAFT-10-500", V::ZERO);
        let ring = a.add("LIMITER-D10-B10-OD30", V::Y * 20.);
        let link = a.solve(ring, &[shaft], SNAP).unwrap().remove(0);
        a.axial.push(Axial {
            link,
            moving: ring,
            datum: Datum::Preserve,
            offset: 46.2,
            pending: true,
            note: String::new(),
            residual: 0.,
        });
        h.app.replace(Project::free(a.clone()), None);
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("J-002");
        h.click("属性");
        assert!(!h.labels.keys().any(|s| s.contains("LIMITER-")
            || s.contains("应用位置")
            || s.contains("沿光轴调位置")
            || s.contains("换一个零件移动")));
        h.click("操作");
        h.click("高级编辑…");
        for _ in 0..4 {
            h.tick(vec![]);
        }
        assert!(h.app.bench.edit.advanced);
        assert!(
            h.labels.contains_key("使用原来的距离"),
            "{:?}",
            h.labels
                .keys()
                .filter(|s| s.contains("定位") || s.contains("编辑"))
                .collect::<Vec<_>>()
        );
        h.click("使用原来的距离");
        assert_eq!(&a, h.a());
        h.click("应用位置");
        assert!(h.a().axial[0].current(h.a()));
        assert!((h.a().get(ring).unwrap().pos.y + 203.8).abs() < 0.001);
        h.click("完成");
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(&a, h.a());
    }
    #[test]
    fn metal_list_keeps_selection_stable_and_opens_combined_properties() {
        let mut h = studio();
        h.size = vec2(1190., 720.);
        h.tick(vec![]);
        h.tick(vec![]);
        let first = h.labels["R-001"];
        assert!((0.0..190.0).contains(&(first.y - h.labels["全部零件"].y)));
        h.drag(first, first, false);
        h.tick(vec![]);
        for label in ["智能连接", "打孔", "长度", "编辑属性"] {
            assert!(!h.labels.contains_key(label), "{label}");
        }
        assert!(h.labels.contains_key("查看属性"));
        assert!((h.labels["R-001"].y - first.y).abs() < 12.);
        h.drag(first, first, false);
        h.tick(vec![]);
        for label in ["编辑属性", "一起移动", "断开"] {
            assert!(h.labels.contains_key(label), "{label}");
        }
        assert!(!h.labels.contains_key("全部零件"));
        h.click("取消选择");
        h.tick(vec![]);
        h.click("浏览零件列表");
        h.tick(vec![]);
        h.click("全选可见零件");
        assert_eq!(h.app.bench.pick.len(), h.a().parts.len());
        h.click("查看属性");
        h.tick(vec![]);
        assert!(!h.labels.contains_key("打孔"));
        assert_eq!(h.app.bench.pick.len(), h.a().parts.len());
    }

    #[test]
    fn metal_edit_in_properties_tab_and_undo() {
        let mut h = studio();
        let mut scene = Assembly::default();
        let id = scene.add("SHAFT-10-500", V::ZERO);
        h.app.replace(Project::free(scene), None);
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("R-001");
        assert!(!h.labels.contains_key("编辑属性"));
        assert!(!h.labels.contains_key("打孔"));
        h.click("属性");
        assert!(!h.labels.contains_key("打孔"));
        assert!(h.labels.contains_key("编辑属性"));
        h.tick(vec![]);
        let length = h.labels["长度"] + vec2(53., 0.);
        let original = h.a().get(id).unwrap().size.y;
        h.drag(length, length + vec2(35., 0.), false);
        assert!(h.a().get(id).unwrap().size.y > original);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a().get(id).unwrap().size.y, original);
        // Undo clears the selection. Select the shaft again before locking it.
        h.click("零件列表");
        h.click("R-001");
        h.key(Key::L, Modifiers::NONE);
        assert!(h.a().get(id).unwrap().locked);
        h.click("属性");
        h.tick(vec![]);
        assert!(h.labels.contains_key("属性已锁定"));
        assert!(!h.labels.contains_key("编辑属性"));
        h.click("零件列表");
        assert!(!h.labels.contains_key("属性已锁定"));
    }

    #[test]
    fn metal_simplified_menus_reveal_extra_tools() {
        let mut h = studio();
        h.click("设置");
        assert!(!h.labels.contains_key("备份当前工程…"));
        h.click("备份与恢复");
        assert!(h.labels.contains_key("备份当前工程…"));
        h.key(Key::Escape, Modifiers::NONE);
        Popup::close_all(&h.ctx);
        h.app.bench.pick = vec![1, 3];
        for _ in 0..4 {
            h.tick(vec![]);
        }
        h.click("属性");
        assert!(h.labels.contains_key("设置间距"));
        assert!(!h.labels.contains_key("允许穿过其他零件"));
        h.click("更多对齐选项");
        for _ in 0..14 {
            h.tick(vec![]);
        }
        assert!(h.labels.contains_key("允许穿过其他零件"));
        h.click("更多对齐选项");
        for _ in 0..14 {
            h.tick(vec![]);
        }
        h.click("清单");
        toolbar::hover(&mut h, "操作");
        toolbar::hover(&mut h, "分组管理");
        assert!(h.labels["⌘G"].x > h.labels["编组"].x);
        h.click("编组");
        assert!(h.a().get(1).unwrap().group.is_some());
        assert_eq!(h.a().get(1).unwrap().group, h.a().get(3).unwrap().group);
    }
    #[test]
    fn metal_surface_ui_contact_and_distance() {
        let mut h = studio();
        let mut a = Assembly::default();
        a.add("PANEL-001", V::ZERO);
        a.add("PANEL-001", V::Y * 88.);
        h.app.replace(Project::free(a), None);
        h.tick(vec![]);
        h.tick(vec![]);
        h.app.dims = false;
        h.click("P-001");
        let shows = |h: &Harness, y: u32| {
            if y == 0 {
                h.labels.contains_key("X 0   ·   Y 0   ·   Z 0 mm")
            } else {
                h.labels.contains_key(&format!("Y {y} mm"))
                    && h.labels.contains_key("X 0   ·   Z 0 mm")
            }
        };
        assert!(!shows(&h, 76));
        let pt = h.labels["P-002"];
        h.drag(pt, pt, true);
        assert!(shows(&h, 76));
        h.click("属性");
        h.click("设置间距");
        assert_eq!(h.a().get(2).unwrap().pos.y, 22.);
        assert!(shows(&h, 10));
        h.click("贴在一起");
        assert_eq!(h.a().get(2).unwrap().pos.y, 12.);
        assert!(shows(&h, 0));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a().surfaces[0].gap, 10.);
        assert!(h.a().valid());
    }

    #[test]
    fn metal_project_drill_and_reference_import() {
        let mut h = studio();
        let mut a = Assembly::default();
        let panel = a.add("PANEL-001", V::ZERO);
        a.add("SHAFT-10-500", V::X * 50.);
        a.add("SHAFT-6-1000", V::X * (-100.));
        a.transform(&[1, 2, 3], V::ZERO, glam::Quat::from_rotation_z(0.42), 1.);
        h.app.replace(Project::free(a), None);
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("P-001");
        h.click("属性");
        h.click("打孔");
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("按光轴打孔");
        h.click("应用打孔");
        assert_eq!(h.a().get(panel).unwrap().bores.len(), 2);
        assert_eq!(h.a().links.len(), 2);
        h.key(Key::Z, Modifiers::COMMAND);
        assert!(h.a().links.is_empty());
        h.app.load("tests/fixtures/legacy.json".into());
        h.tick(vec![]);
        h.tick(vec![]);
        let name = h
            .labels
            .keys()
            .find(|name| name.starts_with("手办架"))
            .unwrap()
            .clone();
        h.click(&name);
        h.tick(vec![]);
        h.tick(vec![]);
        assert_eq!(h.a().parts.len(), 9);
        assert!(h.app.path.is_none() && h.labels.contains_key("参考图"));
        h.app.bench.display.exploded = 0.8;
        let orig = h.app.project.clone();
        h.tick(vec![]);
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.bench.display.exploded, 0.);
        assert_eq!(orig, h.app.project);
    }

    #[test]
    fn metal_new_template_and_blind_drill() {
        let mut h = studio();
        h.size = vec2(1440., 960.);
        h.click("设置");
        h.tick(vec![]);
        h.click("模板与示例");
        h.click("层板与圆座");
        h.tick(vec![]);
        h.tick(vec![]);
        assert_eq!(h.a().surfaces[0].gap, 8.);
        h.click("J-002");
        h.click("属性");
        assert!(!h.labels.contains_key("打孔"));
        let base = h.a().parts[1].clone();
        assert_eq!(base.bores.len(), 1);
        h.click("零件列表");
        h.click("P-001");
        h.click("属性");
        h.click("打孔");
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("不打穿");
        h.tick(vec![]);
        h.click("应用打孔");
        assert!(h.a().parts[0].bores[0].depth > 0.);
        assert_eq!(h.a().parts[1], base);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.a().parts[0].bores[0].depth, 0.);
        assert_eq!(h.a().parts[1], base);
    }
    #[test]
    fn metal_templates_and_appearance_round_trip() {
        let mut h = studio();
        let file = std::env::temp_dir().join(format!(
            "axisframe-look-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        h.app.restore_preferences(&h.ctx, file.clone());
        h.app.bench.set_background([32, 48, 60], true);
        h.click("设置");
        h.tick(vec![]);
        h.click("模板与示例");
        h.click("两个圆座的间距");
        assert!(h.a().surfaces[0].current(h.a()));
        assert_eq!(h.app.bench.background(), ([32, 48, 60], true));
        // Templates open as unsaved documents. Save in the isolated harness
        // before switching, so no native discard confirmation is needed.
        let saved = file.with_extension("axisframe");
        atomic(&saved, &encode(&h.app.project)).unwrap();
        h.app.saved = read(&saved).unwrap();
        std::fs::remove_file(saved).unwrap();
        h.click("设置");
        h.tick(vec![]);
        h.click("模板与示例");
        h.click("修复旧置物架连接");
        assert!(h.a().axial[0].pending && h.a().axial[1].current(h.a()));
        h.click("设置");
        h.tick(vec![]);
        h.click("English");
        h.tick(vec![]);
        assert!(h.app.settings_open());
        h.click("Dark mode");
        h.tick(vec![]);
        h.tick(vec![]);
        let mut second = studio();
        second.app.restore_preferences(&second.ctx, file.clone());
        second.tick(vec![]);
        second.tick(vec![]);
        assert!(second.app.english && second.ctx.global_style().visuals.dark_mode);
        assert_eq!(second.app.bench.background(), ([32, 48, 60], true));
        assert!(second.app.undo.is_empty());
        std::fs::remove_file(file).unwrap();
        crate::language::set(false);
    }
    #[test]
    fn metal_templates_recovery_and_language() {
        let mut h = studio();
        h.click("设置");
        h.tick(vec![]);
        h.click("模板与示例");
        h.click("双层板间距");
        assert!(h.a().surfaces[0].current(h.a()));
        let path = std::env::temp_dir().join(format!(
            "AxisFrame-recovery-{}-{}.axisframe",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        h.app.library.recovery = Some(path.clone());
        h.tick(vec![]);
        h.tick(vec![]);
        h.click("P-001");
        let pt = h.labels["P-002"];
        h.drag(pt, pt, true);
        h.click("属性");
        h.click("贴在一起");
        assert_eq!(read(&path).unwrap(), h.app.project);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(read(&path).unwrap(), h.app.project);
        assert_eq!(h.a().surfaces[0].gap, 166.);
        std::fs::remove_file(path).unwrap();
        h.app.library.recovery = None;
        let p = h.app.project.clone();
        h.click("设置");
        h.tick(vec![]);
        h.click("English");
        h.tick(vec![]);
        h.tick(vec![]);
        assert!(h.labels.contains_key("Settings"));
        assert!(h.app.settings_open());
        h.click("Dark mode");
        h.tick(vec![]);
        h.tick(vec![]);
        assert!(h.ctx.global_style().visuals.dark_mode);
        assert_eq!(p, h.app.project);
        crate::language::set(false);
    }
}
