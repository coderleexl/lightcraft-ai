use crate::app::{Filter, Mode, Studio, FORMATS};
use catalog_culling::Flag;
use eframe::egui::{self, Color32, Key, RichText, Ui};
use std::time::{Duration, Instant};

const BLUE: Color32 = Color32::from_rgb(79, 140, 255);
const GREEN: Color32 = Color32::from_rgb(16, 185, 129);
const RED: Color32 = Color32::from_rgb(244, 63, 94);
const CANVAS: Color32 = Color32::from_rgb(38, 39, 43);

impl Studio {
    fn pick_files(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().add_filter("照片与相机 RAW", FORMATS).pick_files() {
            self.import(paths);
        }
    }
    fn keys(&mut self, ctx: &egui::Context) {
        self.compare = self.mode == Mode::Develop && ctx.input(|i| i.key_down(Key::Backslash));
        if ctx.wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::G)) {
            self.mode = Mode::Grid;
        }
        if ctx.input(|i| i.key_pressed(Key::D)) && self.selected.is_some() {
            self.mode = Mode::Develop;
        }
        if self.mode == Mode::Plugins {
            return;
        }
        for (key, flag) in [(Key::P, Flag::Pick), (Key::X, Flag::Reject), (Key::U, Flag::Unmarked)] {
            if ctx.input(|i| i.key_pressed(key)) {
                self.mark(flag);
            }
        }
    }
    pub fn draw(&mut self, ctx: &egui::Context) {
        self.keys(ctx);
        egui::TopBottomPanel::top("nav").exact_height(48.).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(12.);
                ui.label(RichText::new("LightCraft").strong().size(20.));
                ui.label(RichText::new("AI").color(BLUE).strong());
                ui.separator();
                for (mode, label) in [(Mode::Grid, "图库选片  G"), (Mode::Develop, "精修暗房  D"), (Mode::Plugins, "插件状态")] {
                    if ui.selectable_label(self.mode == mode, label).clicked() {
                        self.mode = mode;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.);
                    if ui.add_enabled(self.selected.is_some() && !self.exporting, egui::Button::new("导出副本")).clicked() {
                        self.export();
                    }
                    if ui.button("导入照片").clicked() {
                        self.pick_files();
                    }
                });
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.small(format!("图库  {} 张", self.cards.len()));
                ui.separator();
                ui.small(&self.status).on_hover_text(&self.status);
            });
        });
        match self.mode {
            Mode::Grid => self.grid(ctx),
            Mode::Develop => self.develop(ctx),
            Mode::Plugins => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.add_space(18.);
                    ui.heading("插件状态");
                    ui.separator();
                    ui.label("显影与选片引擎");
                    ui.strong("LightCraft CLI");
                    ui.label("本机运行 · RAW 解码、锐度评分、曝光、JPEG / TIFF 导出");
                    ui.strong("本地人像处理");
                    ui.label("YuNet 人脸检测 · BiSeNet 脸颈分割 · ABPN 磨皮 · 轮廓形变");
                    ui.add_space(12.);
                    ui.label("评分依据");
                    ui.label("引擎在缩小的预览图中计算分块拉普拉斯能量，以细节较丰富的区域估计整张照片的锐度。");
                    ui.label("低于阈值的照片进入待复核列表。按 P 或 X 可记录你的决定。");
                });
            }
        }
    }

    fn empty(&mut self, ui: &mut Ui) {
        ui.add_space((ui.available_height() * 0.34).max(8.));
        ui.vertical_centered(|ui| {
            ui.heading("导入第一组照片");
            ui.label("拖入照片或文件夹，开始选片与显影。");
            ui.add_space(10.);
            if ui.button("选择照片…").clicked() {
                self.pick_files();
            }
            if ui.button("选择文件夹…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.import(vec![dir]);
                }
            }
        });
    }

    fn grid(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("library").default_width(198.).resizable(false).show(ctx, |ui| {
            ui.add_space(14.);
            ui.heading("图库");
            ui.add_space(12.);
            for (filter, label) in [(Filter::All, "全部照片"), (Filter::Pick, "精选"), (Filter::Reject, "废片"), (Filter::Soft, "低锐度待复核")]
            {
                if ui.selectable_label(self.filter == filter, label).clicked() {
                    self.filter = filter;
                    let visible = self.visible();
                    if !self.selected.is_some_and(|id| visible.contains(&id)) {
                        self.selected = visible.first().copied();
                    }
                }
            }
            ui.add_space(14.);
            ui.separator();
            ui.label("锐度阈值");
            if ui.add(egui::Slider::new(&mut self.threshold, 0.0..=100.).integer()).changed() && self.filter == Filter::Soft {
                let visible = self.visible();
                if !self.selected.is_some_and(|id| visible.contains(&id)) {
                    self.selected = visible.first().copied();
                }
            }
            ui.add_space(12.);
            if ui.button("导入文件夹…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.import(vec![dir]);
                }
            }
            ui.add_space(16.);
            ui.small("P 精选　X 废片　U 取消标记");
        });
        egui::CentralPanel::default().frame(egui::Frame::central_panel(&ctx.style()).fill(CANVAS)).show(ctx, |ui| {
            if self.cards.is_empty() {
                self.empty(ui);
                return;
            }
            let visible = self.visible();
            ui.horizontal(|ui| {
                ui.heading("照片");
                ui.weak(format!("{} 张", visible.len()));
            });
            if visible.is_empty() {
                ui.label("当前筛选下没有照片");
                return;
            }
            let cols = ((ui.available_width() / 190.) as usize).max(1);
            egui::ScrollArea::vertical().show_rows(ui, 178., visible.len().div_ceil(cols), |ui, rows| {
                for row in rows {
                    ui.horizontal(|ui| {
                        for &id in visible.iter().skip(row * cols).take(cols) {
                            let photo = &self.catalog.photos[id];
                            let card = &self.cards[id];
                            let (rect, r) = ui.allocate_exact_size(egui::vec2(178., 174.), egui::Sense::click());
                            let bg = if self.selected == Some(id) { Color32::from_rgb(44, 63, 94) } else { Color32::from_rgb(30, 34, 43) };
                            ui.painter().rect_filled(rect, 5., bg);
                            let mut child =
                                ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(7.)).layout(egui::Layout::top_down(egui::Align::Min)));
                            let (box_rect, _) = child.allocate_exact_size(egui::vec2(164., 106.), egui::Sense::hover());
                            if let Some(tex) = &card.thumb {
                                let size = tex.size_vec2();
                                let scale = (box_rect.width() / size.x).min(box_rect.height() / size.y);
                                egui::Image::new(tex).paint_at(&child, egui::Rect::from_center_size(box_rect.center(), size * scale));
                            } else {
                                child.painter().text(
                                    box_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if card.error.is_empty() { "读取中…" } else { "无法预览" },
                                    egui::FontId::proportional(13.),
                                    Color32::GRAY,
                                );
                            }
                            child.add(egui::Label::new(Self::name(&photo.path)).truncate());
                            child.horizontal(|ui| {
                                match photo.flag {
                                    Flag::Pick => {
                                        ui.colored_label(GREEN, "精选");
                                    }
                                    Flag::Reject => {
                                        ui.colored_label(RED, "废片");
                                    }
                                    Flag::Unmarked => {}
                                }
                                if let Some(s) = &card.score {
                                    ui.small(format!("锐度 {:.0}", s.sharpness));
                                }
                            });
                            if r.clicked() || r.double_clicked() {
                                self.selected = Some(id);
                            }
                            if r.double_clicked() {
                                self.mode = Mode::Develop;
                            }
                            r.on_hover_text(if card.error.is_empty() { photo.path.display().to_string() } else { card.error.clone() });
                        }
                    });
                }
            });
        });
    }

    fn develop(&mut self, ctx: &egui::Context) {
        let Some(id) = self.selected else {
            egui::CentralPanel::default().show(ctx, |ui| {
                if self.cards.is_empty() {
                    self.empty(ui)
                } else {
                    ui.label("请先在图库中选择照片");
                }
            });
            return;
        };
        egui::SidePanel::right("inspector").default_width(320.).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(14.);
                ui.heading("基础调色");
                ui.separator();
                ui.label("曝光");
                let p = &mut self.catalog.photos[id];
                let changed = ui.add(egui::Slider::new(&mut p.exposure, -4.0..=4.).step_by(0.05).suffix(" EV")).changed();
                let reset = ui.button("重置曝光").clicked();
                if reset {
                    p.exposure = 0.;
                }
                if changed || reset {
                    self.render_after = Instant::now() + Duration::from_millis(180);
                    self.changed();
                }
                ui.add_space(16.);
                ui.separator();
                self.portrait_controls(ui, id);
                ui.separator();
                ui.label("选片信息");
                if let Some(score) = &self.cards[id].score {
                    ui.label(format!("细节锐度　{:.1} / 100", score.sharpness));
                    ui.label(format!("曝光截断　{:.1}%", score.clipped * 100.));
                } else if self.cards[id].error.is_empty() {
                    ui.label("正在分析…");
                } else {
                    ui.label(&self.cards[id].error);
                }
                ui.horizontal(|ui| {
                    if ui.button("精选 P").clicked() {
                        self.mark(Flag::Pick)
                    }
                    if ui.button("废片 X").clicked() {
                        self.mark(Flag::Reject)
                    }
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::central_panel(&ctx.style()).fill(CANVAS)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("‹").clicked() {
                    self.selected = Some(id.saturating_sub(1));
                }
                if ui.button("›").clicked() {
                    self.selected = Some((id + 1).min(self.cards.len() - 1));
                }
                ui.label(Self::name(&self.catalog.photos[id].path));
                ui.separator();
                let r = ui.button("按住看原片  \\");
                self.compare |= r.is_pointer_button_down_on();
            });
            let current = self.textures.iter().find(|(k, ..)| Some(*k) == self.key());
            let last = self.textures.iter().rev().find(|(key, ..)| key.0 == id && key.3 == self.overlay);
            if self.preview_failed() {
                ui.label("无法显影，请查看底部错误信息。");
                if ui.button("重新读取").clicked() {
                    self.retry();
                }
            } else if let Some((_, tex, _)) = current.or(if self.compare { None } else { last }) {
                if current.is_none() {
                    ui.weak("正在更新显影预览…");
                }
                let size = tex.size_vec2();
                let avail = ui.available_size();
                let factor = (avail.x / size.x).min(avail.y / size.y);
                let area = ui.available_rect_before_wrap();
                egui::Image::new(tex).paint_at(ui, egui::Rect::from_center_size(area.center(), size * factor));
            } else {
                ui.spinner();
                ui.label("正在显影…");
            }
        });
    }
}
