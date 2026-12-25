// Millimetres, Y up. Mesh and mating ports share the same local frame.
mod turn;
pub use turn::TurnAxis;
mod shelf;
pub use shelf::Suggestions;
mod affine;
mod axial;
pub use axial::*;
mod contact;
mod corner;
mod edit;
mod material;
mod rack;
mod reconnect;
mod report;
mod selection;
pub use report::Report;
pub mod spatial;
mod stop;
pub use material::Material;
mod passage;
mod precision;
use glam::{EulerRot, Quat, Vec3 as V};
pub use passage::Overlap;
pub use precision::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub name: String,
    pub vertices: Vec<V>,
    pub ports: Vec<Port>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub id: String,
    pub at: V,
    pub axis: V,
    pub dia: f32,
    pub clearance: f32,
}
#[derive(Deserialize)]
pub struct Chunk {
    pub group: String,
    offset: usize,
    count: usize,
    #[serde(skip)]
    pub vertices: Vec<V>,
}
#[derive(Deserialize)]
pub struct Def {
    pub sku: String,
    pub family: String,
    pub name: String,
    pub review: bool,
    pub ports: Vec<Port>,
    pub chunks: Vec<Chunk>,
    #[serde(skip)]
    pub min: V,
    #[serde(skip)]
    pub max: V,
}
impl Def {
    pub fn title(&self) -> &str {
        if !crate::language::english() {
            return &self.name;
        }
        self.english_title()
    }
    pub fn english_title(&self) -> &str {
        match self.name.as_str() {
            "三孔直角连接件" => "3-way corner",
            "同径双孔十字夹" => "Cross clamp",
            "层板" => "Panel",
            "平行夹" => "Parallel clamp",
            "立式固定座" => "Shaft support",
            "同径旋转固定夹" => "Swivel clamp",
            "孔阵洞洞板" => "Pegboard",
            "单孔固定夹" => "Bore clamp",
            "2 寸丝杆刹车万向轮" => "Brake caster",
            "圆形固定底座" => "Round base",
            "限位器" => "Shaft collar",
            "同径 T 型夹" => "T clamp",
            "精密光轴" => "Linear shaft",
            "法兰式光轴支座" => "Flange support",
            _ => &self.name,
        }
    }

    pub fn rod(&self) -> bool {
        self.family == "shaft-10"
    }
    pub fn stem(&self) -> bool {
        self.family == "brake-caster-m8"
    }
    pub fn panel(&self) -> bool {
        self.shelf_board() || self.family == "pegboard-600"
    }
    // Pegboards share board dimensions and materials, but have a predefined grid.
    pub fn shelf_board(&self) -> bool {
        self.family == "panel"
    }
    pub fn swivel(&self) -> bool {
        self.family == "equal-swivel-10"
    }
    pub fn diameter(&self) -> f32 {
        if self.rod() {
            self.sku.split('-').nth(1).unwrap().parse().unwrap()
        } else {
            self.ports.first().map_or(0., |p| p.dia)
        }
    }
    pub fn stock(&self) -> f32 {
        if self.rod() {
            self.sku.split('-').next_back().unwrap().parse().unwrap()
        } else {
            0.
        }
    }
    // Source: initialLibraryParts and componentUsageLabels in the web editor.
    pub fn usage(&self) -> &'static [(&'static str, &'static str)] {
        const FRAME: (&str, &str) = ("搭建框架", "Frame structure");
        const PANEL: (&str, &str) = ("托住层板", "Panel support");
        const BASE: (&str, &str) = ("落地支撑", "Base foot");
        const WALL: (&str, &str) = ("固定到墙上", "Wall mount");
        match self.family.as_str() {
            "shaft-10" => &[FRAME],
            "panel" => &[("放置物品", "Load surface")],
            "pegboard-600" => &[("挂放物品", "Pegboard fixture"), WALL],
            "para-10" | "equal-swivel-10" => &[("平行连接", "Parallel joint"), FRAME],
            "fixed-ring-10" => &[("防止滑动", "Stop sliding")],
            "base-10" => &[BASE, FRAME],
            "shf10" => &[WALL, PANEL],
            "brake-caster-m8" => &[BASE],
            "sk10" => &[PANEL, BASE],
            "single-bore-fixed-clamp-10" => &[PANEL, WALL],
            _ => &[("转角连接", "Corner joint"), FRAME],
        }
    }
    pub fn usage_label(&self, index: usize) -> &'static str {
        let (zh, en) = self.usage()[index];
        if crate::language::english() { en } else { zh }
    }
    pub fn class(&self) -> usize {
        if self.rod() {
            1
        } else if self.panel() {
            3
        } else {
            2
        }
    }
}
pub static CATALOG: LazyLock<Vec<Def>> = LazyLock::new(|| {
    let mut all: Vec<Def> = serde_json::from_str(include_str!("../assets/catalog.json")).unwrap();
    let data = include_bytes!("../assets/parts.bin");
    for d in &mut all {
        d.min = V::splat(f32::MAX);
        d.max = -d.min;
        for chunk in &mut d.chunks {
            for b in data[chunk.offset..chunk.offset + chunk.count * 12].chunks_exact(12) {
                let mut v = V::ZERO;
                for i in 0..3 {
                    v[i] = f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
                }
                d.min = d.min.min(v);
                d.max = d.max.max(v);
                chunk.vertices.push(v);
            }
        }
    }
    corner::extend(&mut all);
    all
});
pub fn lookup(sku: &str) -> Option<&'static Def> {
    static MESH: LazyLock<Def> = LazyLock::new(|| Def {
        sku: "CUSTOM-MESH".into(),
        name: "自定义模型".into(),
        family: "mesh".into(),
        review: true,
        ports: vec![],
        chunks: vec![],
        min: -V::ONE,
        max: V::ONE,
    });
    if sku == "SHAFT-25-1000" {
        static R: LazyLock<Def> = LazyLock::new(|| Def {
            sku: "SHAFT-25-1000".into(),
            family: "shaft-10".into(),
            name: "精密光轴".into(),
            review: true,
            ports: vec![],
            chunks: vec![],
            min: V::ZERO,
            max: V::ZERO,
        });
        Some(&R)
    } else if sku == "CUSTOM-MESH" {
        Some(&MESH)
    } else {
        CATALOG.iter().find(|d| d.sku == sku)
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Part {
    #[serde(default)]
    pub material: Material,
    #[serde(default, skip_serializing_if = "GridSpec::standard")]
    pub grid: GridSpec,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bores: Vec<Bore>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub group: Option<u32>,
    #[serde(default = "unit_scale")]
    pub scale: f32,
    #[serde(default, skip_serializing_if = "affine::identity")]
    pub basis: glam::Mat3,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subgroups: Vec<(u32, String)>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<std::sync::Arc<Body>>,
    #[serde(default)]
    pub cross_drill: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round_bores: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<V>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub template_anchor: bool,
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub flip_y: bool,
    #[serde(default)]
    pub flip_z: bool,
    pub id: u32,
    pub sku: String,
    pub pos: V,
    pub rot: V,
    pub angles: [f32; 2],
    pub size: V,
}
fn unit_scale() -> f32 {
    1.
}
impl Part {
    pub fn new(id: u32, sku: &str, pos: V) -> Self {
        let d = lookup(sku).unwrap();
        let size = if d.rod() {
            V::new(d.diameter(), d.stock(), d.diameter())
        } else if d.family == "pegboard-600" {
            V::new(600., 12., 450.)
        } else if d.panel() {
            V::new(880., 12., 335.)
        } else {
            d.max - d.min
        };
        Self {
            material: Material::Default,
            grid: GridSpec::default(),
            bores: vec![],
            mirror: false,
            flip_y: false,
            flip_z: false,
            hidden: false,
            locked: false,
            group: None,
            scale: 1.,
            basis: glam::Mat3::IDENTITY,
            subgroups: vec![],
            group_name: String::new(),
            body: None,
            cross_drill: false,
            round_bores: false,
            home: None,
            template_anchor: false,
            id,
            sku: sku.into(),
            pos,
            rot: V::ZERO,
            size,
            angles: [0.; 2],
        }
    }
    pub fn def(&self) -> &'static Def {
        lookup(&self.sku).unwrap()
    }
    pub fn can_drill(&self) -> bool {
        !self.locked && self.def().panel()
    }
    pub fn q(&self) -> Quat {
        let [x, y, z] = self.rot.to_array().map(f32::to_radians);
        Quat::from_euler(EulerRot::XYZ, x, y, z)
    }
    pub fn label(&self) -> String {
        format!("{}-{:03}", ["", "R", "J", "P"][self.def().class()], self.id)
    }
    pub fn flip(&self) -> V {
        let sign = |negative| if negative { -1. } else { 1. };
        V::new(sign(self.mirror), sign(self.flip_y), sign(self.flip_z))
    }
    pub fn joint_q(&self, i: usize) -> Quat {
        if self.def().swivel() {
            Quat::from_rotation_x(self.angles[i].to_radians())
        } else {
            Quat::IDENTITY
        }
    }
    pub fn port(&self, i: usize) -> (V, V) {
        if self.def().panel() || i >= self.ports().len() {
            return self.custom_port(i);
        }
        let port = &self.ports()[i];
        let q = self.q();
        let local = self.joint_q(i);
        (
            self.pos + q * (self.linear() * (local * port.at)),
            q * (self.linear() * (local * port.axis)).normalize_or_zero(),
        )
    }
    pub fn title(&self) -> &str {
        self.body
            .as_ref()
            .map_or_else(|| self.def().title(), |b| b.name.as_str())
    }
    pub fn groups(&self) -> impl Iterator<Item = u32> + '_ {
        self.group
            .into_iter()
            .chain(self.subgroups.iter().map(|t| t.0))
    }
    pub fn raw_bounds(&self) -> (V, V) {
        let d = self.def();
        let (l, h) = if let Some(body) = &self.body {
            body.vertices
                .iter()
                .fold((V::splat(f32::MAX), V::splat(f32::MIN)), |(l, h), v| {
                    (l.min(*v), h.max(*v))
                })
        } else if d.swivel() {
            let mut l = V::splat(f32::MAX);
            let mut h = -l;
            for (i, g) in d.chunks.iter().enumerate() {
                let q = self.joint_q(i);
                for v in &g.vertices {
                    l = l.min(q * *v);
                    h = h.max(q * *v);
                }
            }
            (l, h)
        } else if d.chunks.is_empty() {
            (-self.size * 0.5, self.size * 0.5)
        } else {
            (d.min, d.max)
        };
        ((l + h) * 0.5, (h - l) * 0.5)
    }
    pub fn bounds(&self) -> (V, V) {
        let (c, h) = self.raw_bounds();
        let m = self.linear();
        (m * c, m.abs() * h)
    }
    pub fn aabb(&self) -> (V, V) {
        let (c, b) = self.bounds();
        let q = self.q();
        let mid = self.pos + q * c;
        let ext = (q * V::X).abs() * b.x + (q * V::Y).abs() * b.y + (q * V::Z).abs() * b.z;
        (mid - ext, mid + ext)
    }
    pub fn set_sku(&mut self, s: &str) {
        let next = Self::new(self.id, s, self.pos);
        self.size = next.size;
        self.sku = next.sku;
    }
    fn valid(&self) -> bool {
        let Some(d) = lookup(&self.sku) else {
            return false;
        };
        Material::choices(d.panel()).contains(&self.finish())
            && self.extended_valid()
            && self.bores_valid()
            && self.id > 0
            && self.id < 1_000_000
            && (0.1..=10.).contains(&self.scale)
            && self.group.is_none_or(|g| g > 0 && g < 1_000_000)
            && self
                .home
                .is_none_or(|v| v.is_finite() && v.abs().max_element() <= 20000.)
            && self.pos.is_finite()
            && self.pos.abs().max_element() <= 20000.
            && self.rot.is_finite()
            && self.rot.abs().max_element() <= 360.
            && self.angles.iter().all(|a| a.abs() <= 360.)
            && self.size.is_finite()
            && self.size.min_element() > 0.
            && self.size.max_element() <= 6000.
            && (d.panel()
                || self.bores.is_empty()
                || self.size.abs_diff_eq(self.raw_bounds().1 * 2., 0.01))
            && (if d.family == "pegboard-600" {
                self.grid.pitch.is_finite()
                    && self.grid == self.grid.resolved(self.size)
                    && self.peg_count() <= 1600
            } else {
                self.grid.standard()
            })
            && (!d.rod()
                || (self.size.x == d.diameter()
                    && self.size.z == d.diameter()
                    && self.size.y >= 10.))
            && (!d.panel() || (self.size.x >= 50. && self.size.z >= 50. && self.size.y >= 1.))
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub joint: u32,
    pub port: usize,
    pub shaft: u32,
}
impl Link {
    pub fn has(&self, id: u32) -> bool {
        self.joint == id || self.shaft == id
    }
    fn conflict(&self, other: &Self) -> bool {
        self.joint == other.joint && (self.port == other.port || self.shaft == other.shaft)
    }
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assembly {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<std::sync::Arc<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub axial: Vec<Axial>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<Surface>,
    pub parts: Vec<Part>,
    pub links: Vec<Link>,
}
pub const SNAP: f32 = 35.;

// Snap the final world dimension, not the pointer delta or unscaled length.
// At a connection limit, use the first whole millimetre that still fits.
pub fn snap_mm(target: f32, min: f32, max: f32) -> f32 {
    if min.ceil() <= max.floor() {
        target.round().clamp(min.ceil(), max.floor())
    } else {
        target.clamp(min, max)
    }
}
const EPS: f32 = 0.025;
// Translations that seat a bore on a fixed shaft form a finite line segment.
// A blind socket or a stem admits exactly one translation.
#[derive(Clone, Copy)]
struct MatePath {
    center: V,
    axis: V,
    half: f32,
}
impl MatePath {
    fn closest(self, to: V) -> V {
        self.center
            + self.axis
                * (to - self.center)
                    .dot(self.axis)
                    .clamp(-self.half, self.half)
    }
    fn projected(self, eye: V) -> V {
        let projected = self.axis - eye * self.axis.dot(eye);
        // End-on views give no reliable information along the shaft.
        if projected.length_squared() < 0.01 {
            return self.closest(V::ZERO);
        }
        let t = -self.center.dot(projected) / projected.length_squared();
        self.center + self.axis * t.clamp(-self.half, self.half)
    }
}
fn gap(j: &Part, k: usize, s: &Part) -> Option<V> {
    Some(mate_path(j, k, s)?.closest(V::ZERO))
}
fn mate_path(j: &Part, k: usize, s: &Part) -> Option<MatePath> {
    let (diameter, clearance) = j.bore_spec(k)?;
    if j.def().stem() || !(s.def().rod() || s.def().stem()) {
        return None;
    }
    let stem = s.def().stem();
    if j.def().corner() && stem {
        return None;
    }
    if !j.fits(k, diameter, s, if stem { 0.25 } else { clearance }) {
        return None;
    }
    let (pos, axis) = j.port(k);
    let (center, dir) = if stem { s.port(0) } else { (s.pos, s.axis(1)) };
    let max_deg: f32 = if stem { 7.5 } else { 5. };
    if axis.dot(dir).abs() < max_deg.to_radians().cos() {
        return None;
    }
    let half = if stem {
        0.
    } else {
        s.size.y * s.factor(1) * 0.5
    };
    if j.def().corner() && axis.cross(dir).length() > 0.0001 {
        return None;
    }
    // A blind arm seats only the inward shaft tip. A clamp on a through
    // shaft can slide, including the vertical bore of the same corner.
    if j.def().socket(k) {
        return Some(MatePath {
            center: center - dir * (axis.dot(dir).signum() * half) - pos,
            axis: V::ZERO,
            half: 0.,
        });
    }
    Some(MatePath {
        center: center - pos,
        axis: if stem { V::ZERO } else { dir },
        half,
    })
}
impl Assembly {
    pub fn get(&self, id: u32) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.id == id)
    }
    pub fn add(&mut self, sku: &str, pos: V) -> u32 {
        let id = self.parts.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.parts.push(Part::new(id, sku, pos));
        id
    }
    pub fn remove(&mut self, id: u32) {
        self.parts.retain(|p| p.id != id);
        self.surfaces.retain(|s| !s.has(id));
        self.axial.retain(|r| !r.link.has(id));
        self.unresolved.retain(|l| !l.has(id));
        self.links.retain(|l| !l.has(id));
    }
    pub fn prune(&mut self) {
        let old = std::mem::take(&mut self.links);
        for l in old {
            if self.aligned(&l) && self.free(&l) {
                self.links.push(l)
            } else {
                self.unresolved.push(l);
            }
        }
        self.clean_unresolved();
    }
    fn aligned(&self, l: &Link) -> bool {
        self.get(l.joint)
            .zip(self.get(l.shaft))
            .and_then(|(j, s)| gap(j, l.port, s))
            .is_some_and(|v| v.length() < EPS)
    }
    fn free(&self, l: &Link) -> bool {
        !self.links.iter().any(|x| {
            l.conflict(x)
                || (x.shaft == l.shaft && self.get(l.shaft).is_some_and(|s| s.def().stem()))
        })
    }
    pub fn valid(&self) -> bool {
        let mut ids = HashSet::new();
        if self
            .parts
            .iter()
            .filter(|p| p.sku == "PEGBOARD-600-450-P25")
            .count()
            > 8
            || self.parts.len() > 300
            || self.links.len()
                > self
                    .parts
                    .iter()
                    .filter_map(|p| lookup(&p.sku))
                    .map(|d| d.ports.len())
                    .sum::<usize>()
                    + self
                        .parts
                        .iter()
                        .filter_map(|p| p.body.as_ref())
                        .map(|b| b.ports.len())
                        .sum::<usize>()
                    + self.parts.iter().map(|p| p.bores.len()).sum::<usize>()
                    + self
                        .parts
                        .iter()
                        .filter(|p| p.sku == "PEGBOARD-600-450-P25")
                        .map(|p| p.peg_count().min(1600))
                        .sum::<usize>()
            || self.parts.iter().map(|p| p.bores.len()).sum::<usize>() > 4096
            || !self.parts.iter().all(|p| p.valid() && ids.insert(p.id))
        {
            return false;
        }
        if self
            .reference
            .as_ref()
            .is_some_and(|v| v.len() > 6 * 1024 * 1024)
            || self.unresolved.len() > 900
            || !self.surfaces_valid()
            || !self.axial_valid()
        {
            return false;
        }
        if self
            .parts
            .iter()
            .any(|p| p.mesh_cut() && !crate::scene::cuts_valid(p))
        {
            return false;
        }
        let mut clone = self.clone();
        clone.prune();
        clone == *self
    }
    pub fn connected(&self, id: u32) -> HashSet<u32> {
        let mut ids = HashSet::from([id]);
        loop {
            let n = ids.len();
            for l in &self.links {
                if ids.contains(&l.joint) || ids.contains(&l.shaft) {
                    ids.extend([l.joint, l.shaft]);
                }
            }
            for s in &self.surfaces {
                if (ids.contains(&s.fixed) || ids.contains(&s.moving)) && s.current(self) {
                    ids.extend([s.fixed, s.moving]);
                }
            }
            if n == ids.len() {
                break;
            }
        }
        ids
    }
    pub fn bounds(&self) -> (V, V) {
        if self.parts.is_empty() {
            return (V::ZERO, V::ZERO);
        }
        self.parts.iter().map(Part::aabb).fold(
            (V::splat(f32::MAX), V::splat(f32::MIN)),
            |(a, b), (x, y)| (a.min(x), b.max(y)),
        )
    }
    pub fn bom(&self) -> Vec<(String, usize)> {
        let mut items = BTreeMap::new();
        for p in &self.parts {
            let key = p.spec();
            *items.entry(key).or_default() += 1;
        }
        items.into_iter().collect()
    }
    // Cheap inspector check. Leave the full multi-port position solve to the action.
    pub fn compatible_target(&self, moving: &Part, other: &Part) -> bool {
        let (joint, shaft) = if moving.def().rod() || moving.def().stem() {
            (other, moving)
        } else {
            (moving, other)
        };
        joint.port_ids().any(|port| {
            let link = Link {
                joint: joint.id,
                shaft: shaft.id,
                port,
            };
            gap(joint, port, shaft).is_some()
                && !self.links.iter().any(|l| {
                    !l.has(moving.id)
                        && (l.conflict(&link) || (shaft.def().stem() && l.shaft == shaft.id))
                })
        })
    }

    // Only translate the active part. Project the bore onto a finite segment, then
    // try sliding along that same segment to satisfy a second non-parallel axis.
    pub fn solve(
        &mut self,
        id: u32,
        targets: &[u32],
        radius: f32,
    ) -> Result<Vec<Link>, &'static str> {
        let moving = self
            .get(id)
            .ok_or(tr!("请选择要移动的零件", "Choose a moving part"))?
            .clone();
        if moving.locked {
            return Err(tr!("零件已锁定", "Part locked"));
        }
        let is_rod = moving.def().rod() || moving.def().stem();
        let mut pairs = vec![];
        for other in &self.parts {
            if other.id == id || (other.hidden && !targets.contains(&other.id)) {
                continue;
            }
            let (j, s) = if is_rod {
                (other, &moving)
            } else {
                (&moving, other)
            };
            for k in j.port_ids() {
                let link = Link {
                    joint: j.id,
                    port: k,
                    shaft: s.id,
                };
                if self.links.iter().any(|l| {
                    !l.has(id) && (l.conflict(&link) || (s.def().stem() && l.shaft == s.id))
                }) {
                    continue;
                }
                if let Some(delta) = gap(j, k, s) {
                    let v = if is_rod { -delta } else { delta };
                    if v.length() <= radius + EPS {
                        let slide = if s.def().rod() && !j.def().socket(k) {
                            s.axis(1)
                        } else {
                            V::ZERO
                        };
                        pairs.push((link, v, slide));
                    }
                }
            }
        }
        // Keep explicit anchors and the closest alternatives for each port.
        if pairs.len() > 24 && !is_rod {
            pairs.sort_by(|(l, v, _), (r, w, _)| {
                let priority = |x: &Link| !targets.iter().any(|id| x.has(*id));
                priority(l)
                    .cmp(&priority(r))
                    .then(v.length_squared().total_cmp(&w.length_squared()))
            });
            let mut per_port = BTreeMap::new();
            pairs.retain(|(l, _, _)| {
                let count = per_port.entry(l.port).or_insert(0);
                *count += 1;
                *count <= 12
            });
            pairs.truncate(96);
        }
        if is_rod && pairs.len() > 160 {
            pairs.sort_by(|(l, v, _), (r, w, _)| {
                (!targets.contains(&l.joint))
                    .cmp(&(!targets.contains(&r.joint)))
                    .then(v.length_squared().total_cmp(&w.length_squared()))
            });
            pairs.truncate(160);
        }
        let mut best: Option<(V, Vec<Link>)> = None;
        for (primary, base, axis) in &pairs {
            if !targets.is_empty() && !targets.iter().any(|i| primary.has(*i)) {
                continue;
            }
            let mut vectors = vec![*base];
            if !is_rod && *axis != V::ZERO {
                for (link, d, b) in &pairs {
                    if primary.conflict(link) {
                        continue;
                    }
                    let projected = *axis - *b * b.dot(*axis);
                    if projected.length_squared() > 1e-5 {
                        vectors.push(
                            *base
                                + *axis
                                    * ((*d - *base).dot(projected) / projected.length_squared()),
                        );
                    }
                }
            }
            for v in vectors {
                if v.length() > radius + EPS {
                    continue;
                }
                let mut part = moving.clone();
                part.pos += v;
                if !part.valid() {
                    continue;
                }
                let mut found = vec![];
                for (link, _, _) in
                    std::iter::once(&(primary.clone(), *base, *axis)).chain(pairs.iter())
                {
                    let (j, s) = if is_rod {
                        (self.get(link.joint).unwrap(), &part)
                    } else {
                        (&part, self.get(link.shaft).unwrap())
                    };
                    if !gap(j, link.port, s).is_some_and(|a| a.length() < EPS) {
                        continue;
                    }
                    if found
                        .iter()
                        .any(|l: &Link| l.conflict(link) || (s.def().stem() && l.shaft == s.id))
                    {
                        continue;
                    }
                    found.push(link.clone());
                }
                if !found.contains(primary)
                    || !targets.iter().all(|i| found.iter().any(|l| l.has(*i)))
                {
                    continue;
                }
                if best.as_ref().is_none_or(|(d, links)| {
                    found.len() > links.len()
                        || found.len() == links.len() && v.length() < d.length()
                }) {
                    best = Some((v, found));
                }
            }
        }
        let (delta, links) = best.ok_or(tr!(
            "无法连接，请检查孔径和光轴方向是否匹配、孔是否已被占用",
            "Check diameter, direction and port availability"
        ))?;
        self.get_mut(id).unwrap().pos += delta;
        self.links.retain(|l| !l.has(id));
        self.links.extend(links.clone());
        self.clean_unresolved();
        Ok(links)
    }
    pub fn demo() -> Self {
        let mut a = Self::default();
        for x in [-165., 165.] {
            a.add("SHAFT-10-500", V::new(x, 0., 0.));
            let base = a.add("ROUND-BASE-10-D49", V::new(x, -240., 0.));
            a.solve(base, &[], SNAP).unwrap();
        }
        for y in [-150., 150.] {
            let id = a.add("SHAFT-10-500", V::new(0., y, -15.));
            let p = a.get_mut(id).unwrap();
            p.rot.z = -90.;
            p.size.y = 410.;
            for x in [-165., 165.] {
                let id = a.add("EQUAL-CROSS-10-10", V::new(x, y, -7.5));
                a.get_mut(id).unwrap().rot.y = 90.;
                a.solve(id, &[], SNAP).unwrap();
            }
        }
        a
    }
}

// A screen drag does not specify depth. Infer it only over a compatible projected
// bore/shaft, then run the same finite-segment solver as for a numeric position.
impl Assembly {
    pub fn drag_snap(&mut self, id: u32, eye: V, scale: f32) -> Result<Vec<Link>, &'static str> {
        let m = self.get(id).ok_or(tr!("零件不存在", "Part missing"))?;
        if m.locked {
            return Err(tr!("零件已锁定", "Part locked"));
        }
        let reverse = m.def().rod() || m.def().stem();
        let mut options = vec![];
        for peer in self.parts.iter().filter(|p| p.id != id && !p.hidden) {
            let (j, s) = if reverse { (peer, m) } else { (m, peer) };
            for k in j.port_ids() {
                let Some(path) = mate_path(j, k, s) else {
                    continue;
                };
                let gap = path.projected(eye);
                let offset = if reverse { -gap } else { gap };
                let depth = offset.dot(eye);
                let distance = (offset - eye * depth).length();
                if distance <= SNAP && distance * scale <= 16. && depth.abs() < 2000. {
                    options.push((peer.id, depth, distance * scale + depth.abs() * 0.003));
                }
            }
        }
        options.sort_by(|a, b| a.2.total_cmp(&b.2));
        let origin = m.pos;
        // Compare feasible mates before screen distance. Do not mutate the
        // working assembly until a winning projection is known.
        let mut best = None;
        let mut seen = HashSet::new();
        for (peer, depth, _) in options
            .into_iter()
            .filter(|(peer, depth, _)| seen.insert((*peer, (depth * 100.).round() as i32)))
            .take(24)
        {
            let mut trial = self.clone();
            trial.get_mut(id).unwrap().pos = origin + eye * depth;
            if let Ok(matches) = trial.solve(id, &[peer], SNAP) {
                let delta = trial.get(id).unwrap().pos - origin;
                let displacement = (delta - eye * delta.dot(eye)).length() * scale;
                if displacement > 16.01 {
                    continue;
                }
                let score =
                    matches.len() as f32 * 100. - displacement - 0.003 * delta.dot(eye).abs();
                if best.as_ref().is_none_or(|(s, _, _)| score > *s) {
                    best = Some((score, trial, matches));
                }
            }
        }
        if let Some((_, trial, matches)) = best {
            *self = trial;
            Ok(matches)
        } else {
            self.solve(id, &[], SNAP.min(16. / scale.max(0.001)))
        }
    }
}

impl Part {
    pub fn spec(&self) -> String {
        let p = self;
        let d = p.def();
        let mut key = if d.rod() {
            format!("{} Ø{} × {:.2} mm", d.title(), d.diameter(), p.size.y)
        } else if d.panel() {
            format!(
                "{} {} × {} × {} mm",
                d.title(),
                p.size.x,
                p.size.z,
                p.size.y
            )
        } else {
            let dia = d.diameter();
            let outside = (d.max.x - d.min.x).round();
            let thick = (d.max.y - d.min.y).round();
            match d.family.as_str() {
                "fixed-ring-10" | "base-10" => tr_format!(
                    "{} 内径 {dia} mm · 外径 {outside} mm · 高 {thick} mm",
                    "{} Inside Ø{dia} mm · Outside Ø{outside} mm · Height {thick} mm",
                    p.title()
                ),
                _ if d.corner() => tr_format!(
                    "{} 铝合金 {} {}",
                    "{} aluminium {} {}",
                    p.title(),
                    d.corner_spec(),
                    p.sku
                ),
                _ => format!("{} {}", p.title(), p.sku),
            }
        };
        key.push_str("  ");
        key.push_str(p.finish().style().0);
        if d.family == "pegboard-600" {
            let (cols, rows) = p.peg_grid();
            key.push_str(&tr_format!(
                "  {}×{} 孔 Ø{} 孔距 {} 边距 {} mm",
                "  {}×{} holes Ø{} pitch {} margin {} mm",
                cols,
                rows,
                p.grid.diameter,
                p.grid.pitch,
                p.grid.margin
            ));
        }
        if !p.bores.is_empty() {
            key.push_str(tr!("  孔位 ", "  Holes "));
            key.push_str(&p.drill_description());
        }
        if let Some(body) = &p.body {
            key.push_str(&format!(" {} {:?}", body.name, p.size.to_array()));
        }
        if p.basis != glam::Mat3::IDENTITY {
            key.push_str(&format!(
                " XYZ ×{:.4}/{:.4}/{:.4}",
                p.factor(0),
                p.factor(1),
                p.factor(2)
            ));
        } else if p.scale != 1. {
            key.push_str(&tr_format!("  ×{}（缩放）", "  ×{} (scaled)", p.scale));
        }
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Project, decode, encode};
    const R: &str = "SHAFT-10-500";
    const C: &str = "EQUAL-CROSS-10-10";
    #[test]
    fn catalog() {
        assert_eq!(CATALOG.len(), 95);
        assert_eq!(
            CATALOG
                .iter()
                .map(|d| &d.family)
                .collect::<HashSet<_>>()
                .len(),
            14
        );
        for d in CATALOG.iter() {
            assert!(Part::new(1, &d.sku, V::ZERO).valid());
            if !d.panel() && !d.rod() {
                assert!(!d.ports.is_empty() && !d.chunks.is_empty());
                for c in &d.chunks {
                    assert!(
                        c.count >= 3
                            && c.count % 3 == 0
                            && c.vertices.iter().all(|v| v.is_finite())
                    );
                }
                for p in &d.ports {
                    assert!(
                        p.axis.is_normalized()
                            && p.at.cmpge(d.min).all()
                            && p.at.cmple(d.max).all()
                    );
                }
            }
        }
    }
    #[test]
    fn dual_and_reverse() {
        let mut a = Assembly::default();
        let r = a.add(R, V::ZERO);
        let z = a.add(R, V::new(15., 70., 0.));
        a.get_mut(z).unwrap().rot.x = 90.;
        let c = a.add(C, V::new(14., 68., 5.));
        assert_eq!(a.solve(c, &[r, z], SNAP).unwrap().len(), 2);
        assert!(a.get(c).unwrap().pos.distance(V::new(7.5, 70., 0.)) < 0.01);
        a.get_mut(z).unwrap().pos.x += 10.;
        a.prune();
        assert_eq!(a.links.len(), 1);
        a.solve(z, &[c], SNAP).unwrap();
        assert_eq!(a.links.len(), 2);
        let r2 = a.add(R, V::ZERO);
        assert!(a.solve(r2, &[c], SNAP).is_err());
        a.remove(c);
        assert!(a.links.is_empty());
    }
    #[test]
    fn fit_and_finite_segment() {
        let mut a = Assembly::default();
        let r = a.add("SHAFT-8-500", V::ZERO);
        let c = a.add(C, V::ZERO);
        assert!(a.solve(c, &[r], 10000.).is_err());
        a.get_mut(r).unwrap().set_sku(R);
        a.get_mut(c).unwrap().rot.x = 6.;
        assert!(a.solve(c, &[r], 10000.).is_err());
        a.get_mut(c).unwrap().rot = V::ZERO;
        a.get_mut(c).unwrap().pos.y = 300.;
        assert!(a.solve(c, &[r], SNAP).is_err());
        a.solve(c, &[r], 10000.).unwrap();
        assert_eq!(a.get(c).unwrap().pos.y, 250.);
        a.get_mut(r).unwrap().size.y = 90.;
        a.prune();
        assert!(a.links.is_empty());
    }
    #[test]
    fn mirrored_swivel() {
        let mut a = Assembly::default();
        let r = a.add(R, V::ZERO);
        let j = a.add("EQUAL-SWIVEL-10-10", V::ZERO);
        let p = a.get_mut(j).unwrap();
        p.mirror = true;
        p.angles[0] = 90.;
        a.solve(j, &[r], SNAP).unwrap();
        assert_eq!(a.get(j).unwrap().pos.x, -14.);
        assert!(a.get(j).unwrap().port(0).0.length() < 0.01);
        assert_eq!(a.get(j).unwrap().rot, V::ZERO);
    }
    #[test]
    fn wheel_fit() {
        let mut a = Assembly::default();
        let j = a.add(C, V::ZERO);
        let w = a.add("CASTER-BRAKE-2IN-M8", V::ZERO);
        assert!(a.solve(w, &[j], SNAP).is_err());
        a.get_mut(j).unwrap().set_sku("EQUAL-CROSS-8-8");
        a.solve(w, &[j], SNAP).unwrap();
        assert!(a.valid());
    }
    #[test]
    fn end_on_slide_retains_depth() {
        let mut a = Assembly::default();
        let rod = a.add(R, V::ZERO);
        let ring = a.add("LIMITER-D10-B10-OD30", V::new(5., 67., 3.));
        a.drag_snap(ring, V::Y, 1.).unwrap();
        assert_eq!(a.host_rod(ring).unwrap().id, rod);
        assert!((a.get(ring).unwrap().pos.y - 67.).abs() < 0.01);
    }
    #[test]
    fn projected_drag() {
        let mut a = Assembly::default();
        a.add(R, V::ZERO);
        let eye = V::new(1., 1., 1.).normalize();
        let id = a.add(C, V::new(7.5, 90., 0.) + eye * 136.);
        a.drag_snap(id, eye, 1.).unwrap();
        assert!(a.get(id).unwrap().pos.distance(V::new(7.5, 90., 0.)) < 0.02);
    }
    #[test]
    fn practice_file() {
        let mut p = decode(include_str!("../examples/十字夹双轴练习.axisframe")).unwrap();
        let a = p.assembly.as_mut().unwrap();
        let before = a.parts.clone();
        let links = a.solve(3, &[1, 2], 10000.).unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(a.parts[..2], before[..2]);
        assert!(a.parts[2].pos.distance(V::new(0., 0., -7.5)) < 0.01);
        assert!(a.valid());
        assert_eq!(decode(&encode(&p)).unwrap(), p);
    }
    #[test]
    fn persistence() {
        let a = Assembly::demo();
        assert_eq!(a.links.len(), 10);
        assert!(a.valid());
        assert_eq!(a.connected(1).len(), 10);
        let p = Project::free(a);
        let json = encode(&p);
        assert_eq!(decode(&json).unwrap(), p);
        assert!(decode(&json.replace("EQUAL-CROSS-10-10", "missing")).is_err());
        assert!(decode(&json.replace("EQUAL-CROSS-10-10", "EQUAL-CROSS-8-8")).is_err());
        assert!(decode(include_str!("../examples/书架.axisframe")).is_ok());
    }
}
