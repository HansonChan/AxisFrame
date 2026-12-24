use super::*;
#[derive(Default, Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Material {
    #[default]
    Default,
    Oak,
    Walnut,
    Chalk,
    Graphite,
    Acrylic,
    AcrylicOrange,
    AcrylicKleinBlue,
    AcrylicGreen,
    Stainless,
    MatteBlack,
    WhiteMetal,
}
impl Material {
    pub fn choices(panel: bool) -> &'static [Self] {
        use Material::*;
        if panel {
            &[
                Oak,
                Walnut,
                Chalk,
                Graphite,
                Acrylic,
                AcrylicOrange,
                AcrylicKleinBlue,
                AcrylicGreen,
            ]
        } else {
            &[Stainless, MatteBlack, WhiteMetal]
        }
    }
    pub fn style(self) -> (&'static str, [f32; 3], f32) {
        use Material::*;
        match self {
            Oak => (tr!("原木纹", "Oak"), [0.83, 0.65, 0.46], 2.),
            Walnut => (tr!("胡桃木纹", "Walnut"), [0.47, 0.29, 0.19], 2.),
            Chalk => (
                tr!("云白", "Chalk"),
                [232. / 255., 232. / 255., 227. / 255.],
                0.,
            ),
            Graphite => (
                tr!("石墨灰", "Graphite"),
                [78. / 255., 85. / 255., 97. / 255.],
                0.,
            ),
            Acrylic => (
                tr!("透明亚克力", "Clear acrylic"),
                [232. / 255., 246. / 255., 248. / 255.],
                7.,
            ),
            AcrylicOrange => (
                tr!("橙色亚克力", "Orange acrylic"),
                [1., 117. / 255., 24. / 255.],
                7.,
            ),
            AcrylicKleinBlue => (
                tr!("克莱因蓝亚克力", "Blue acrylic"),
                [0., 47. / 255., 167. / 255.],
                7.,
            ),
            AcrylicGreen => (
                tr!("绿色亚克力", "Green acrylic"),
                [21. / 255., 155. / 255., 98. / 255.],
                7.,
            ),
            MatteBlack => (tr!("哑黑色", "Matte black"), [0.21, 0.22, 0.24], 0.),
            WhiteMetal => (tr!("白色金属", "White metal"), [0.96, 0.96, 0.96], 0.),
            _ => (tr!("不锈钢色", "Stainless"), [0.84, 0.87, 0.91], 1.),
        }
    }
}
impl Part {
    pub fn finish(&self) -> Material {
        if self.material == Material::Default {
            Material::choices(self.def().panel())[0]
        } else {
            self.material
        }
    }
    // Integrate signed tetrahedra around the local origin. An unbalanced surface
    // or a centroid outside the part indicates that this is not a closed volume.
    pub fn volume_center(&self) -> Option<(f32, V)> {
        use glam::DVec3;
        use std::{cell::RefCell, collections::VecDeque};
        type Entry = (Part, Option<(f32, V)>);
        thread_local! {static VALUES:RefCell<VecDeque<Entry>>=const{RefCell::new(VecDeque::new())};}
        let mut p = self.clone();
        p.rot = V::ZERO;
        p.pos = V::ZERO;
        let result = VALUES.with_borrow_mut(|cache| {
            if let Some((_, r)) = cache.iter().find(|(k, _)| *k == p) {
                return *r;
            }
            let mut sum = 0.;
            let mut moment = DVec3::ZERO;
            let mut area = 0.;
            let mut flux = DVec3::ZERO;
            for tri in crate::scene::part_vertices(p.clone()).chunks_exact(3) {
                let [a, b, c] = std::array::from_fn(|i| V::from(tri[i].pos).as_dvec3());
                let mut normal = (b - a).cross(c - a);
                if normal.dot(V::from(tri[0].norm).as_dvec3()) < 0. {
                    normal = -normal;
                }
                let v = a.dot(normal);
                sum += v;
                moment += (a + b + c) * v;
                flux += normal;
                area += normal.length();
            }
            let (mid, half) = p.bounds();
            let cen = (moment / (4. * sum)).as_vec3();
            let vol = (sum.abs() / 6.) as f32;
            let value = (vol > 0.0001
                && vol <= 8.01 * half.element_product()
                && (cen - mid).abs().cmple(half).all()
                && flux.length() < area * 0.002)
                .then_some((vol, cen));
            if cache.len() >= 96 {
                cache.pop_front();
            }
            cache.push_back((p, value));
            value
        });
        result.map(|(vol, c)| (vol, self.pos + self.q() * c))
    }
    pub fn mass(&self) -> f32 {
        if (self.mesh_cut() || (!self.def().rod() && !self.def().panel()))
            && let Some((vol, _)) = self.volume_center()
        {
            let density = if self.def().corner() {
                2700.
            } else if !self.def().panel() {
                7900.
            } else if self.finish().style().2 == 7. {
                1190.
            } else {
                600.
            };
            return (vol * density * 1e-9).max(0.001);
        }
        let size = self.size;
        let (density, vol) = if self.def().rod() {
            (7900., std::f32::consts::PI * size.x.powi(2) * 0.25 * size.y)
        } else if self.def().panel() {
            let holes = self
                .bores
                .iter()
                .map(|h| {
                    std::f32::consts::PI
                        * h.diameter.powi(2)
                        * 0.25
                        * if h.depth == 0. {
                            size[h.axis]
                        } else {
                            h.depth.abs()
                        }
                })
                .sum::<f32>();
            let peg = if self.def().family == "pegboard-600" {
                self.peg_count() as f32
                    * std::f32::consts::PI
                    * 0.25
                    * self.grid.diameter.powi(2)
                    * size.y
            } else {
                0.
            };
            (
                if self.finish().style().2 == 7. {
                    1190.
                } else {
                    600.
                },
                size.x * size.y * size.z - holes - peg,
            )
        } else {
            let bounds = self.raw_bounds().1 * 2.;
            (
                if self.def().corner() { 2700. } else { 7900. },
                bounds.x * bounds.y * bounds.z * 0.42,
            )
        };
        (vol * density * self.linear().determinant().abs() * 1e-9).max(0.001)
    }
}
