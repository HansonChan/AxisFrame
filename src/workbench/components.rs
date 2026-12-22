use super::*;
use crate::{file_dialog, projects::folder};

impl Bench {
    pub(super) fn component_menu(&mut self, ui: &mut Ui, a: &mut Assembly) {
        ui.menu_button(tr!("我的组件", "My parts"), |ui| {
            crate::ui::menu_panel(ui, 210.);
            if ui
                .button(tr!("导入 GLB / STL…", "Import GLB / STL…"))
                .on_hover_text(tr!(
                    "GLB 按米、STL 按毫米读取，模型内嵌工程",
                    "GLB in metres, STL in mm. Embedded in project."
                ))
                .clicked()
            {
                ui.close();
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("GLB / STL", &["glb", "stl"])
                    .pick_file()
                    && let Err(e) =
                        mesh::read(&path).and_then(|parts| self.insert_component(a, &parts))
                {
                    self.tip = e;
                }
            }
            if ui
                .add_enabled(
                    !self.pick.is_empty(),
                    Button::new(tr!("将选区存为组件…", "Save selection as part…")),
                )
                .clicked()
            {
                ui.close();
                let result = (|| -> Result<(), String> {
                    let subset = a.subset(&self.pick);
                    let label = if subset.parts.len() == 1 {
                        subset.parts[0].def().title()
                    } else {
                        tr!("组合件", "Assembly")
                    };
                    if let Some(path) = file_dialog()
                        .set_directory(folder("Components")?)
                        .set_file_name(format!("{label}.axisframe"))
                        .save_file()
                    {
                        atomic(&path, &encode(&Project::free(subset)))?;
                        self.tip = tr!("已保存独立组件", "Part saved").into();
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    self.tip = e
                }
            }
            if ui
                .button(tr!("插入自定义组件…", "Insert custom part…"))
                .clicked()
            {
                ui.close();
                let result = (|| -> Result<(), String> {
                    if let Some(path) = file_dialog()
                        .set_directory(folder("Components")?)
                        .pick_file()
                    {
                        let parts = read(&path)?
                            .assembly
                            .ok_or(tr!("请先打开工程", "Open a project first"))?;
                        self.insert_component(a, &parts)?;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    self.tip = e
                }
            }
        });
    }
    pub(crate) fn insert_component(
        &mut self,
        a: &mut Assembly,
        parts: &Assembly,
    ) -> Result<(), String> {
        let (lo, hi) = parts.bounds();
        let mut shift = self.focus - (lo + hi) * 0.5;
        if !a.parts.is_empty() {
            shift.x = a.bounds().1.x + 25. - lo.x;
        }
        self.pick = a.paste(parts, shift, None)?;
        self.edit.isolate.clear();
        self.activate = Some(Pane::Props);
        self.tip = tr_format!("已插入 {} 件", "Inserted {} parts", self.pick.len());
        self.fit(a);
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn repeated_component_preserves_internal_mates() {
    let base = decode(include_str!("../../examples/双层贯穿与间距.axisframe"))
        .unwrap()
        .assembly
        .unwrap();
    let mut a = base.clone();
    let mut b = Bench::new(&Context::default());
    b.insert_component(&mut a, &base).unwrap();
    assert_eq!(a.parts.len(), 6);
    assert_eq!(a.links.len(), 4);
    assert_eq!(a.surfaces.len(), 2);
    assert!(a.surfaces.iter().all(|s| s.current(&a)));
    assert!(a.valid());
}
