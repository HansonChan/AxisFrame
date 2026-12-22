use crate::assembly::Material;
pub mod legacy;
pub mod mesh;
mod shelf;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

pub const GAP: i32 = 80;
pub const MARGIN: i32 = 55;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Finish {
    Birch,
    Walnut,
    Chalk,
    Graphite,
    Acrylic,
    AcrylicOrange,
    AcrylicKleinBlue,
    AcrylicGreen,
}
impl Finish {
    pub const ALL: [Self; 8] = [
        Self::Acrylic,
        Self::AcrylicOrange,
        Self::AcrylicKleinBlue,
        Self::AcrylicGreen,
        Self::Birch,
        Self::Walnut,
        Self::Chalk,
        Self::Graphite,
    ];
    pub fn material(self) -> Material {
        match self {
            Self::Birch => Material::Oak,
            Self::Walnut => Material::Walnut,
            Self::Chalk => Material::Chalk,
            Self::Graphite => Material::Graphite,
            Self::Acrylic => Material::Acrylic,
            Self::AcrylicOrange => Material::AcrylicOrange,
            Self::AcrylicKleinBlue => Material::AcrylicKleinBlue,
            Self::AcrylicGreen => Material::AcrylicGreen,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Birch => tr!("白桦木", "Birch"),
            Self::Walnut => tr!("胡桃木", "Walnut"),
            _ => self.material().style().0,
        }
    }
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Birch => [223, 181, 128],
            Self::Walnut => [143, 89, 61],
            _ => self.material().style().1.map(|v| (v * 255.).round() as u8),
        }
    }
    pub fn acrylic(self) -> bool {
        self.material().style().2 == 7.
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub width: i32,
    pub depth: i32,
    pub height: i32,
    pub thickness: i32,
    pub diameter: i32,
    pub levels: Vec<i32>,
    pub finish: Finish,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assembly: Option<crate::assembly::Assembly>,
}
impl Default for Project {
    fn default() -> Self {
        Self::new(800, 380, 820, 3, Finish::Birch)
    }
}
impl Project {
    pub fn new(width: i32, depth: i32, height: i32, count: usize, finish: Finish) -> Self {
        let mut p = Self {
            width,
            depth,
            height,
            thickness: 18,
            diameter: 20,
            levels: vec![],
            finish,
            assembly: None,
        };
        p.distribute(count);
        p
    }
    pub fn valid(&self) -> bool {
        self.assembly.as_ref().is_none_or(|a| a.valid())
            && (300..=1800).contains(&self.width)
            && (200..=900).contains(&self.depth)
            && (360..=2000).contains(&self.height)
            && (12..=30).contains(&self.thickness)
            && [12, 16, 20, 25].contains(&self.diameter)
            && (1..=6).contains(&self.levels.len())
            && self
                .levels
                .iter()
                .all(|y| (MARGIN..=self.height - MARGIN).contains(y))
            && self.levels.windows(2).all(|w| w[1] - w[0] >= GAP)
    }
    pub fn min_height(&self) -> i32 {
        360.max(2 * MARGIN + (self.levels.len() as i32 - 1) * GAP)
    }
    pub fn capacity(&self) -> usize {
        (1 + (self.height - 2 * MARGIN) / GAP).min(6) as usize
    }
    pub fn distribute(&mut self, n: usize) {
        let n = n.clamp(1, self.capacity()) as i32;
        self.levels = (0..n)
            .map(|i| {
                if n == 1 {
                    self.height - MARGIN
                } else {
                    MARGIN + ((self.height - 2 * MARGIN) * i + (n - 1) / 2) / (n - 1)
                }
            })
            .collect()
    }
    pub fn range(&self, i: usize) -> std::ops::RangeInclusive<i32> {
        let min = if i == 0 {
            MARGIN
        } else {
            self.levels[i - 1] + GAP
        };
        let max = self
            .levels
            .get(i + 1)
            .map_or(self.height - MARGIN, |n| n - GAP);
        min..=max
    }
    pub fn move_to(&mut self, i: usize, y: i32) {
        let r = self.range(i);
        self.levels[i] = y.clamp(*r.start(), *r.end());
    }
    pub fn resize(&mut self, h: i32) {
        let h = h.clamp(self.min_height(), 2000);
        let span = self.height - 2 * MARGIN;
        let mut min = MARGIN;
        let len = self.levels.len();
        for (i, v) in self.levels.iter_mut().enumerate() {
            let max = h - MARGIN - (len - i - 1) as i32 * GAP;
            *v = (MARGIN + ((*v - MARGIN) * (h - 2 * MARGIN) + span / 2) / span).clamp(min, max);
            min = *v + GAP;
        }
        self.height = h;
    }
    pub fn bom(&self) -> Vec<(String, usize)> {
        if let Some(a) = &self.assembly {
            return a.bom();
        }
        vec![
            (
                tr_format!(
                    "Ø{} × {} mm 光轴",
                    "Ø{} × {} mm shaft",
                    self.diameter,
                    self.height - 12
                ),
                4,
            ),
            (
                tr_format!(
                    "{} × {} × {} mm 层板",
                    "{} × {} × {} mm board",
                    self.width,
                    self.depth,
                    self.thickness
                ),
                self.levels.len(),
            ),
            (
                tr_format!("Ø{} mm 轴环", "Ø{} mm collar", self.diameter),
                8 * self.levels.len(),
            ),
            (tr!("防滑脚垫", "Feet").into(), 4),
            (tr!("顶部端盖", "Caps").into(), 4),
        ]
    }
    pub fn csv(&self) -> String {
        let mut s = String::from(tr!(
            "\u{FEFF}部件,数量,说明\r\n",
            "\u{FEFF}Part,Quantity,Note\r\n"
        ));
        for (i, (item, n)) in self.bom().into_iter().enumerate() {
            s += &format!(
                "{item},{n},{}\r\n",
                if i == 1 && self.assembly.is_none() {
                    self.finish.label()
                } else {
                    ""
                }
            )
        }
        s
    }
}
#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    project: Project,
}
pub fn encode(p: &Project) -> String {
    let file = File {
        format: "axisframe-studio".into(),
        version: match &p.assembly {
            None if p.finish.acrylic() => 6,
            None => 1,
            Some(a)
                if a.surfaces.iter().enumerate().any(|(i, s)| {
                    s.nearest
                        || a.surfaces[..i]
                            .iter()
                            .any(|t| t.has(s.fixed) && t.has(s.moving))
                }) || a.parts.iter().any(|p| {
                    matches!(
                        p.material,
                        crate::assembly::Material::Chalk | crate::assembly::Material::Graphite
                    ) || p.basis != glam::Mat3::IDENTITY
                        || p.body.is_some()
                        || p.cross_drill
                        || p.round_bores
                        || p.home.is_some()
                        || p.sku == "SHAFT-25-1000"
                        || p.bores.iter().any(|h| h.depth != 0.)
                        || !p.subgroups.is_empty()
                        || !p.group_name.is_empty()
                        || (!p.def().panel() && !p.bores.is_empty())
                }) =>
            {
                5
            }
            Some(a)
                if a.parts.iter().any(|p| !p.grid.standard())
                    || !a.axial.is_empty()
                    || !a.surfaces.is_empty() =>
            {
                4
            }
            Some(a)
                if a.reference.is_some()
                    || !a.unresolved.is_empty()
                    || a.parts.iter().any(|p| {
                        !p.bores.is_empty() || p.material != crate::assembly::Material::Default
                    }) =>
            {
                3
            }
            _ => 2,
        },
        project: p.clone(),
    };
    if p.assembly
        .as_ref()
        .is_some_and(|a| a.parts.iter().any(|x| x.body.is_some()))
    {
        serde_json::to_string(&file)
    } else {
        serde_json::to_string_pretty(&file)
    }
    .unwrap()
}
pub fn decode(data: &str) -> Result<Project, String> {
    let f: File = serde_json::from_str(data).map_err(|_| {
        tr!(
            "无法读取文件，请选择 AxisFrame 2.0 工程",
            "Cannot read this AxisFrame 2.0 file"
        )
    })?;
    if !matches!(
        (f.version, f.project.assembly.is_some()),
        (1 | 6, false) | (2..=5, true)
    ) || f.format != "axisframe-studio"
        || !f.project.valid()
    {
        return Err(tr!(
            "工程版本或结构尺寸无效",
            "Unsupported project version or geometry"
        )
        .into());
    }
    Ok(f.project)
}
pub fn read(path: &Path) -> Result<Project, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 128 * 1024 * 1024 {
        return Err(tr!("工程文件过大", "Project exceeds the file size limit").into());
    }
    decode(&fs::read_to_string(path).map_err(|e| e.to_string())?)
}
pub fn atomic(path: &Path, data: &str) -> Result<(), String> {
    if data.len() > 128 * 1024 * 1024 {
        return Err(tr!(
            "文件超过 128 MB，未覆盖原文件",
            "File exceeds 128 MB. Original preserved."
        )
        .into());
    }
    atomic_bytes(path, data.as_bytes())
}
pub fn atomic_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_file_name(format!(
        ".axisframe-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    file.write_all(data)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = fs::remove_file(tmp);
            e.to_string()
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constraints() {
        for h in [360, 510, 880, 2000] {
            for n in 1..=6 {
                let mut p = Project::new(900, 400, h, n, Finish::Birch);
                assert!(p.valid());
                for i in 0..p.levels.len() {
                    for y in [-500, 400, 2200] {
                        p.move_to(i, y);
                        assert!(p.valid());
                    }
                }
                for h in [2000, 360, 700, 450] {
                    p.resize(h);
                    assert!(p.valid());
                }
            }
        }
    }
    #[test]
    fn format() {
        let mut p = Project::default();
        assert_eq!(decode(&encode(&p)).unwrap(), p);
        p.levels[1] = 1;
        assert!(decode(&encode(&p)).is_err());
        assert!(decode("{}").is_err());
        assert!(decode(&encode(&Project::default()).replace("axisframe-studio", "other")).is_err());
    }
    #[test]
    fn disk() {
        let path = std::env::temp_dir().join(format!("af-test-{}.axisframe", std::process::id()));
        let mut p = Project::default();
        atomic(&path, &encode(&p)).unwrap();
        p.distribute(5);
        atomic(&path, &encode(&p)).unwrap();
        assert_eq!(read(&path).unwrap(), p);
        assert!(p.csv().contains("轴环,40,"));
        fs::remove_file(path).unwrap();
    }
}
