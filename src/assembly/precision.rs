use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bore {
    pub id: usize,
    pub axis: usize,
    pub at: V,
    #[serde(default)]
    pub depth: f32,
    pub diameter: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridSpec {
    pub diameter: f32,
    pub pitch: f32,
    pub margin: f32,
}
impl Default for GridSpec {
    fn default() -> Self {
        Self {
            diameter: 6.,
            pitch: 25.,
            margin: 25.,
        }
    }
}
impl GridSpec {
    pub fn standard(&self) -> bool {
        *self == Self::default()
    }
    pub fn resolved(self, size: V) -> Self {
        let side = size.x.min(size.z).max(1.);
        let diameter = self.diameter.clamp(1., side);
        Self {
            diameter,
            pitch: self.pitch.max(diameter + 1.),
            margin: self.margin.clamp(diameter * 0.5, side * 0.5),
        }
    }
}
pub const MAX_BORES: usize = 256;
pub fn plane_axes(axis: usize) -> [usize; 2] {
    [[2, 1], [0, 2], [0, 1]][axis]
}
impl Part {
    pub fn first_hole(&self) -> usize {
        if self.def().family == "panel" {
            0
        } else {
            2000
        }
    }
    pub fn port_number(&self, k: usize) -> usize {
        if k >= 2000 { k - 1999 } else { k + 1 }
    }
    pub fn mesh_cut(&self) -> bool {
        !self.bores.is_empty()
            && (self.def().family != "panel"
                || self.cross_drill
                || (self.round_bores && self.basis != glam::Mat3::IDENTITY)
                || self.bores.iter().any(|h| h.depth != 0.))
    }
    pub fn bores_valid(&self) -> bool {
        if self.bores.is_empty() {
            return true;
        }
        if self.bores.len() > MAX_BORES {
            return false;
        }
        let mut ids = HashSet::new();
        for (i, h) in self.bores.iter().enumerate() {
            if !(self.first_hole()..self.first_hole() + MAX_BORES).contains(&h.id)
                || !h.depth.is_finite()
                || (h.depth != 0. && !(0.1..self.size[h.axis.min(2)]).contains(&h.depth.abs()))
                || !ids.insert(h.id)
                || h.axis >= 3
                || !h.at.is_finite()
                || h.at[h.axis] != 0.
                || !(2.0..=6000.).contains(&h.diameter)
            {
                return false;
            }
            if plane_axes(h.axis)
                .iter()
                .any(|&k| h.at[k].abs() + h.diameter * 0.5 + 2. > self.size[k] * 0.5 + 0.0001)
            {
                return false;
            }
            if self.cross_drill {
                continue;
            }
            for other in &self.bores[..i] {
                let mut delta = h.at - other.at;
                delta[h.axis] = 0.;
                delta[other.axis] = 0.;
                if delta.length() < (h.diameter + other.diameter) * 0.5 + 0.01 {
                    return false;
                }
            }
        }
        true
    }
    // Grid holes run along local Y. Check only the closest row/column,
    // including the finite reach of a blind cut from an edge.
    pub fn hits_grid(&self, h: &Bore) -> bool {
        if self.def().family != "pegboard-600" {
            return false;
        }
        let (cols, rows) = self.peg_grid();
        let mut dist2 = 0.;
        for (axis, count) in [(0, cols), (2, rows)] {
            let half = (count - 1) as f32 * 0.5;
            let pitch = self.grid.pitch;
            if axis == h.axis {
                if h.depth != 0.
                    && self.size[axis] * 0.5 - half * pitch
                        > h.depth.abs() + self.grid.diameter * 0.5
                {
                    return false;
                }
                continue;
            }
            let x = h.at[axis];
            let nearest = ((x / pitch + half).round().clamp(0., 2. * half) - half) * pitch;
            dist2 += (x - nearest).powi(2);
        }
        dist2 < ((h.diameter + self.grid.diameter) * 0.5 + 0.01).powi(2)
    }
    pub fn peg_grid(&self) -> (usize, usize) {
        let count = |len: f32| {
            ((len - 2. * self.grid.margin).max(0.) / self.grid.pitch)
                .floor()
                .min(6000.) as usize
                + 1
        };
        (count(self.size.x), count(self.size.z))
    }
    pub fn peg_count(&self) -> usize {
        let (cols, rows) = self.peg_grid();
        cols.saturating_mul(rows)
    }
    pub fn peg_at(&self, i: usize) -> V {
        let (cols, rows) = self.peg_grid();
        V::new(
            (i / rows) as f32 - (cols - 1) as f32 * 0.5,
            0.,
            (i % rows) as f32 - (rows - 1) as f32 * 0.5,
        ) * self.grid.pitch
    }
    pub fn port_ids(&self) -> impl Iterator<Item = usize> + '_ {
        let count = if self.def().family == "pegboard-600" {
            self.peg_count()
        } else {
            self.ports().len()
        };
        (0..count).chain(self.bores.iter().filter(|h| h.depth == 0.).map(|h| h.id))
    }
    pub fn bore_spec(&self, i: usize) -> Option<(f32, f32)> {
        if let Some(port) = self.ports().get(i) {
            return Some((port.dia, port.clearance));
        }
        if self.def().family == "pegboard-600" && i < self.peg_count() {
            return Some((self.grid.diameter, 2.));
        }
        self.bores
            .iter()
            .find(|b| b.id == i && b.depth == 0.)
            .map(|h| (h.diameter, 2.))
    }
    pub fn custom_port(&self, i: usize) -> (V, V) {
        let (pos, dir) = if self.def().family == "pegboard-600" && i < self.peg_count() {
            (self.peg_at(i), V::Y)
        } else {
            let h = self
                .bores
                .iter()
                .find(|h| h.id == i)
                .expect("validated hole");
            (self.raw_bounds().0 + h.at, V::AXES[h.axis])
        };
        (
            self.pos + self.q() * (self.linear() * pos),
            self.q() * (self.linear() * dir).normalize_or_zero(),
        )
    }
    pub fn drill_description(&self) -> String {
        let mut holes = self
            .bores
            .iter()
            .map(|h| {
                let origin = h.plan_origin(self);
                let [x, y] = origin.offsets(h, self);
                let [across, down] = origin.labels();
                tr_format!(
                    "{} {}，{across} {x} mm，{down} {y} mm",
                    "{} {} · {across} {x} mm · {down} {y} mm",
                    Bore::view(h.axis),
                    h.cut_label()
                )
            })
            .collect::<Vec<_>>();
        holes.sort();
        holes.join("；")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    #[serde(default)]
    pub nearest: bool,
    pub fixed: u32,
    pub moving: u32,
    pub face: usize,
    pub mate: usize,
    pub gap: f32,
    #[serde(default)]
    pub pending: bool,
}
pub const FACES: [&str; 6] = ["−X", "+X", "−Y", "+Y", "−Z", "+Z"];
fn direction(p: &Part, face: usize) -> V {
    p.q() * V::AXES[face / 2] * if face.is_multiple_of(2) { -1. } else { 1. }
}
fn opposite(q: &Part, normal: V) -> usize {
    let n = q.q().conjugate() * normal;
    let i = n.abs().max_position();
    2 * i + usize::from(n[i] < 0.)
}
impl Surface {
    pub fn key(&self) -> (u32, u32, usize, usize) {
        let (x, y) = if self.nearest {
            (6, 6)
        } else {
            (self.face, self.mate)
        };
        if self.fixed < self.moving {
            (self.fixed, self.moving, x, y)
        } else {
            (self.moving, self.fixed, y, x)
        }
    }
    pub fn has(&self, id: u32) -> bool {
        id == self.fixed || id == self.moving
    }
    pub fn label(&self) -> String {
        if self.nearest {
            return tr_format!("最短间距 {:.3} mm", "Shortest gap {:.3} mm", self.gap);
        }
        format!(
            "{} → {}  {:.2} mm",
            FACES[self.face], FACES[self.mate], self.gap
        )
    }
    fn valid(&self, a: &Assembly) -> bool {
        self.fixed != self.moving
            && self.face < 6
            && self.mate < 6
            && (0.0..=40000.).contains(&self.gap)
            && [self.fixed, self.moving]
                .iter()
                .all(|id| a.get(*id).is_some_and(|p| self.nearest || !p.def().rod()))
    }
    pub fn measure(&self, a: &Assembly) -> Option<(V, f32)> {
        let p = a.get(self.fixed)?;
        let q = a.get(self.moving)?;
        if self.nearest {
            let d = spatial::distance(p, q);
            if d.clash {
                return None;
            }
            let dir = (d.b - d.a)
                .try_normalize()
                .unwrap_or_else(|| (q.pos - p.pos).normalize_or_zero());
            return Some((dir, d.mm));
        }
        if self.face >= 6 {
            return None;
        }
        let normal = direction(p, self.face);
        if self.mate != opposite(q, normal) {
            return None;
        }
        // Reject disjoint interval projections before building a triangle index.
        let (c, h) = p.bounds();
        let (d, k) = q.bounds();
        let center = q.pos - p.pos + q.q() * d - p.q() * c;
        for i in plane_axes(self.face / 2) {
            let axis = p.q() * V::AXES[i];
            if center.dot(axis).abs() + 0.0001 >= h[i] + (q.q().conjugate() * axis).abs().dot(k) {
                return None;
            }
        }
        Some((normal, contact::clearance(p, q, self.face)?))
    }
    pub fn current(&self, a: &Assembly) -> bool {
        !self.pending
            && self
                .measure(a)
                .is_some_and(|(_, gap)| (gap - self.gap).abs() < EPS)
    }
}
impl Assembly {
    pub fn surfaces_valid(&self) -> bool {
        let mut seen = HashSet::new();
        self.surfaces.len() <= 900
            && self
                .surfaces
                .iter()
                .all(|s| s.valid(self) && seen.insert(s.key()))
    }
    pub fn set_surface(
        &mut self,
        fixed: u32,
        moving: u32,
        gap: f32,
        faces: Option<(usize, usize)>,
    ) -> Result<(), &'static str> {
        if !(0.0..=40000.).contains(&gap) {
            return Err(tr!("间距需在 0 到 40000 mm 之间", "Gap must be 0–40000 mm"));
        }
        let p = self
            .get(fixed)
            .ok_or(tr!("固定件不存在", "Fixed part not found"))?;
        let q = self
            .get(moving)
            .ok_or(tr!("移动件不存在", "Moving part not found"))?;
        if fixed == moving || p.def().rod() || q.def().rod() {
            return Err(tr!(
                "请选择两个连接件或板材",
                "Select two connectors or panels"
            ));
        }
        if q.locked || q.group.is_some() {
            return Err(tr!("请先解锁移动件或取消编组", "Unlock or ungroup first"));
        }
        let centers = q.pos + q.q() * q.bounds().0 - p.pos - p.q() * p.bounds().0;
        let host = self.host_rod(moving);
        let mut best: Option<(Surface, V)> = None;
        for face in 0..6 {
            let normal = direction(p, face);
            if faces.is_none() && centers.dot(normal) < -0.001 {
                continue;
            }
            if host
                .is_some_and(|shaft| (shaft.axis(1)).dot(normal).abs() < 5_f32.to_radians().cos())
            {
                continue;
            }
            let mate = opposite(q, normal);
            if faces.is_some_and(|pair| pair != (face, mate)) {
                continue;
            }
            let s = Surface {
                nearest: false,
                fixed,
                moving,
                face,
                mate,
                pending: false,
                gap,
            };
            let Some((normal, now)) = s.measure(self) else {
                continue;
            };
            let delta = if let Some(shaft) = host {
                let axis = shaft.axis(1);
                let projection = axis.dot(normal);
                let d = axis * ((gap - now) / projection);
                if (q.port(0).0 + d - shaft.pos).dot(axis).abs()
                    > shaft.size.y * shaft.factor(1) * 0.5 + EPS
                {
                    continue;
                }
                d
            } else {
                normal * (gap - now)
            };
            if best
                .as_ref()
                .is_none_or(|(_, d)| delta.length_squared() < d.length_squared())
            {
                best = Some((s, delta));
            }
        }
        let (s, delta) = best.ok_or(tr!(
            "两面没有对准，请调整位置或方向",
            "No solid overlap along this direction"
        ))?;
        let mut next = self.clone();
        next.get_mut(moving).unwrap().pos += delta;
        next.surfaces
            .retain(|old| !(old.has(fixed) && old.has(moving)));
        if !s.current(&next) {
            return Err(tr!(
                "无法设置这个间距，零件位置未变",
                "Cannot set gap. Position unchanged."
            ));
        }
        next.surfaces.push(s);
        next.prune();
        if (host.is_some() && next.host_rod(moving).is_none()) || !next.valid() {
            return Err(tr!(
                "超出位置或关系数量限制",
                "Position or relation limit reached"
            ));
        }
        *self = next;
        Ok(())
    }
    pub fn surface_pair(&self, x: u32, y: u32) -> Option<&Surface> {
        self.surfaces.iter().rev().find(|s| s.has(x) && s.has(y))
    }
    pub fn relation_count(&self) -> usize {
        self.links.len() + self.surfaces.iter().filter(|s| s.current(self)).count()
    }
}

/// Reference in the same 2D view the user sees. The stored bore is always
/// relative to the part centre, irrespective of the chosen measuring corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleOrigin {
    Corner { right: bool, bottom: bool },
    Center,
}
impl HoleOrigin {
    pub const TOP_LEFT: Self = Self::Corner {
        right: false,
        bottom: false,
    };
    pub fn label(self) -> &'static str {
        match self {
            Self::Corner {
                right: false,
                bottom: false,
            } => tr!("左上角", "Top left"),
            Self::Corner {
                right: true,
                bottom: false,
            } => tr!("右上角", "Top right"),
            Self::Corner {
                right: false,
                bottom: true,
            } => tr!("左下角", "Bottom left"),
            Self::Corner {
                right: true,
                bottom: true,
            } => tr!("右下角", "Bottom right"),
            Self::Center => tr!("中心", "Center"),
        }
    }
    pub fn labels(self) -> [&'static str; 2] {
        match self {
            Self::Center => [tr!("横向", "Across"), tr!("纵向", "Down")],
            Self::Corner { right, bottom } => [
                if right {
                    tr!("距右", "Right")
                } else {
                    tr!("距左", "Left")
                },
                if bottom {
                    tr!("距下", "Bottom")
                } else {
                    tr!("距上", "Top")
                },
            ],
        }
    }
    pub fn offsets(self, hole: &Bore, p: &Part) -> [f32; 2] {
        let [x, y] = hole.view_xy();
        let [u, v] = plane_axes(hole.axis);
        match self {
            Self::Center => [x, y],
            Self::Corner { .. } => {
                let [dx, dy] = self.directions();
                [p.size[u] * 0.5 + dx * x, p.size[v] * 0.5 + dy * y]
            }
        }
    }
    pub fn directions(self) -> [f32; 2] {
        match self {
            Self::Center => [1., 1.],
            Self::Corner { right, bottom } => {
                [if right { -1. } else { 1. }, if bottom { -1. } else { 1. }]
            }
        }
    }
}

impl Bore {
    pub fn view(k: usize) -> &'static str {
        [
            tr!("侧视", "Side"),
            tr!("俯视", "Top"),
            tr!("正视", "Front"),
        ][k]
    }
    pub fn view_sign(axis: usize) -> f32 {
        if axis == 1 { 1. } else { -1. }
    }
    pub fn view_xy(&self) -> [f32; 2] {
        let [u, v] = plane_axes(self.axis);
        [self.at[u], self.at[v] * Self::view_sign(self.axis)]
    }
    pub fn nearest_corner(&self) -> HoleOrigin {
        let [x, y] = self.view_xy();
        // Midline ties prefer left/top. Keep the same convention in exports.
        HoleOrigin::Corner {
            right: x > 0.,
            bottom: y > 0.,
        }
    }
    pub fn plan_origin(&self, p: &Part) -> HoleOrigin {
        if p.def().shelf_board() || (p.def().panel() && self.id >= p.first_hole()) {
            self.nearest_corner()
        } else {
            HoleOrigin::TOP_LEFT
        }
    }
    pub fn cut_label(&self) -> String {
        if self.depth == 0. {
            tr_format!("Ø{} mm 通孔", "Ø{} mm through", self.diameter)
        } else {
            tr_format!(
                "Ø{} mm 从{}{}面钻深 {} mm",
                "Ø{} mm from {}{} face to {} mm",
                self.diameter,
                if self.depth > 0. { "+" } else { "−" },
                ["X", "Y", "Z"][self.axis],
                self.depth.abs()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn panel(a: &mut Assembly, y: f32) -> u32 {
        let id = a.add("PANEL-001", V::Y * y);
        a.get_mut(id).unwrap().bores.push(Bore {
            depth: 0.,
            id: 9,
            axis: 1,
            at: V::X * 30.,
            diameter: 12.,
        });
        id
    }
    #[test]
    fn opposed_contact_gap_invalid_and_resolve() {
        let mut a = Assembly::default();
        let x = panel(&mut a, 0.);
        let y = panel(&mut a, 60.);
        let before = a.get(x).unwrap().clone();
        a.set_surface(x, y, 0., None).unwrap();
        assert_eq!(a.get(y).unwrap().pos.y, 12.);
        assert_eq!(before, *a.get(x).unwrap());
        a.set_surface(x, y, 8.75, Some((3, 2))).unwrap();
        assert_eq!(a.surfaces.len(), 1);
        assert_eq!(a.get(y).unwrap().pos.y, 20.75);
        assert_eq!(a.connected(x).len(), 2);
        a.get_mut(y).unwrap().pos.y += 2.;
        assert!(!a.surfaces[0].current(&a));
        assert_eq!(a.connected(x).len(), 1);
        assert!(a.valid());
        a.set_surface(x, y, 8.75, Some((3, 2))).unwrap();
        let clip = a.subset(&[x, y]);
        a.paste(&clip, V::X * 500., None).unwrap();
        assert_eq!(a.surfaces.len(), 2);
        assert!(a.surfaces.iter().all(|s| s.current(&a)));
        a.remove(x);
        assert_eq!(a.surfaces.len(), 1);
        assert!(a.valid());
    }
    #[test]
    fn box_contact_uses_mesh_offset_and_rotation() {
        let mut a = Assembly::default();
        let x = panel(&mut a, 0.);
        let y = a.add("ROUND-BASE-10-D49", V::Y * 100.);
        a.set_surface(x, y, 3.75, None).unwrap();
        assert!((a.get(y).unwrap().aabb().0.y - 9.75).abs() < 0.001);
        a.transform(&[x, y], V::X * 80., Quat::from_rotation_z(0.73), 1.);
        assert!(a.surfaces[0].current(&a));
        a.set_surface(x, y, 0., None).unwrap();
        assert!(a.surfaces[0].current(&a));
        a.get_mut(y).unwrap().locked = true;
        let before = a.clone();
        assert!(a.set_surface(x, y, 100., None).is_err());
        assert_eq!(a, before);
        a.get_mut(y).unwrap().locked = false;
        a.get_mut(y).unwrap().pos = V::splat(5000.);
        let before = a.clone();
        assert!(a.set_surface(x, y, 0., None).is_err());
        assert!(a.set_surface(x, y, -1., None).is_err());
        assert_eq!(a, before);
    }
    #[test]
    fn through_multiple_boards_persistence_and_geometry_edits() {
        let mut a = Assembly::default();
        let x = panel(&mut a, 0.);
        let y = panel(&mut a, 100.);
        a.set_surface(x, y, 88., None).unwrap();
        let id = a.add("SHAFT-10-500", V::X * 41.);
        assert_eq!(a.solve(id, &[x, y], SNAP).unwrap().len(), 2);
        assert_eq!(a.get(id).unwrap().pos.x, 30.);
        let p = crate::model::Project::free(a.clone());
        let s = crate::model::encode(&p);
        assert_eq!(crate::model::decode(&s).unwrap(), p);
        a.get_mut(x).unwrap().bores[0].diameter = 8.;
        a.prune();
        assert_eq!(a.links.len(), 1);
        a.get_mut(y).unwrap().bores.clear();
        a.prune();
        assert!(a.links.is_empty());
        assert!(a.valid());
    }
    #[test]
    fn bad_holes_and_relation_ids_rejected() {
        let mut a = Assembly::default();
        let id = panel(&mut a, 0.);
        let p = a.get_mut(id).unwrap();
        p.bores.push(Bore {
            depth: 0.,
            id: 1,
            axis: 0,
            at: V::ZERO,
            diameter: 4.,
        });
        assert!(!p.bores_valid());
        p.bores[1].at.z = 100.;
        assert!(p.bores_valid());
        p.bores[1].axis = 9;
        assert!(!p.bores_valid());
        p.bores[1].axis = 1;
        p.bores[1].at.z = 167.;
        assert!(!p.bores_valid());
        p.bores.clear();
        a.surfaces.push(Surface {
            nearest: false,
            fixed: 99,
            moving: id,
            face: 100,
            mate: 0,
            pending: false,
            gap: 5.,
        });
        assert!(!a.valid());
    }
}
