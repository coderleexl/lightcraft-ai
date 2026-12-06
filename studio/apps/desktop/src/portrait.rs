use crate::app::Studio;
use eframe::egui;
use std::time::{Duration, Instant};

impl Studio {
    pub fn portrait_controls(&mut self, ui: &mut egui::Ui, id: usize) {
        ui.heading("人像精修");
        ui.horizontal(|ui| {
            for (i, name) in ["肤色", "质感磨皮", "脸型"].into_iter().enumerate() {
                ui.selectable_value(&mut self.portrait_tab, i, name);
            }
        });
        let p = &mut self.catalog.photos[id].portrait;
        let before = *p;
        let slider = |ui: &mut egui::Ui, name: &str, value: &mut u8| {
            ui.add(egui::Slider::new(value, 0..=100).text(name));
        };
        match self.portrait_tab {
            0 => {
                ui.checkbox(&mut p.unify, "脸颈肤色统一");
                slider(ui, "肤色通透度", &mut p.light);
                ui.add(egui::Slider::new(&mut p.tint, -50..=50).text("冷白 / 暖粉"));
                slider(ui, "淡化暗黄泛红", &mut p.clean_color);
            }
            1 => {
                ui.checkbox(&mut p.blemish, "点状祛痘祛斑");
                slider(ui, "中性灰磨皮", &mut p.smooth);
                slider(ui, "毛孔保留比例", &mut p.pores);
                slider(ui, "淡化泪沟法令纹", &mut p.folds);
                slider(ui, "淡化颈纹", &mut p.neck_lines);
            }
            _ => {
                slider(ui, "脸型流畅", &mut p.contour);
                slider(ui, "太阳穴饱满", &mut p.temples);
                slider(ui, "颧弓内收", &mut p.cheeks);
                slider(ui, "下颌紧致", &mut p.jaw);
            }
        }
        ui.checkbox(&mut self.overlay, "显示皮肤蒙版（脸 / 颈）");
        if ui.button("重置人像参数").clicked() {
            *p = Default::default();
            self.overlay = false;
        }
        if *p != before {
            self.render_after = Instant::now() + Duration::from_millis(220);
            self.changed();
        }
        if let Some((_, _, report)) = self.textures.iter().find(|(k, ..)| Some(*k) == self.key()) {
            if report.faces > 0 {
                ui.label(format!("处理人脸　{} 人", report.faces));
            }
            if let (Some(a), Some(b)) = (report.delta_before, report.delta_after) {
                ui.label(format!("脸颈色差 ΔE OK（×100）　{a:.1} → {b:.1}"));
            }
        }
    }
}
