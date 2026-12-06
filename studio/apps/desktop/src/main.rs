#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod portrait;
mod views;
mod workers;

use catalog_culling::{Catalog, Runtime};
use eframe::egui;
use lightcraft_cli_plugin::LightCraft;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use studio_windows::WindowsHost;

fn engine_path(base: &Path) -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("LIGHTCRAFT_CLI") {
        return PathBuf::from(p).canonicalize().map_err(|e| e.to_string());
    }
    let root = base.join("portable/0.22.0");
    let direct = root.join("lightcraft-cli.exe");
    if direct.is_file() {
        return Ok(direct);
    }
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path().join("lightcraft-cli.exe");
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    Err("未找到 LightCraft 引擎。请运行 studio 下的 setup.ps1。".into())
}

fn start() -> Result<(), String> {
    let base = WindowsHost::data_root()?;
    let data = std::env::var_os("LIGHTCRAFT_STUDIO_DATA").map(PathBuf::from).unwrap_or_else(|| base.join("studio"));
    fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).open(data.join("session.lock")).map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|e| format!("图库正在使用或暂时不可写 · {e}"))?;
    let state_path = data.join("catalog.json");
    let catalog = Catalog::load(&state_path)?;
    let raw = Arc::new(LightCraft(engine_path(&base)?, Box::new(WindowsHost)));
    let engine = portrait_studio::PortraitStudio::new(raw, Box::new(WindowsHost), base.join("portrait"))?;
    let runtime = Runtime(Arc::new(engine));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280., 760.]).with_min_inner_size([800., 520.]),
        ..Default::default()
    };
    eframe::run_native(
        "LightCraft-AI · 智能暗房",
        options,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            if let Some(bytes) = WindowsHost::chinese_font() {
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert("微软雅黑".into(), egui::FontData::from_owned(bytes).into());
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    fonts.families.entry(family).or_default().push("微软雅黑".into());
                }
                ctx.set_fonts(fonts);
            }
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = egui::Color32::from_rgb(23, 25, 31);
            visuals.window_fill = visuals.panel_fill;
            visuals.selection.bg_fill = egui::Color32::from_rgb(45, 83, 148);
            visuals.override_text_color = Some(egui::Color32::from_rgb(229, 231, 235));
            ctx.set_theme(egui::Theme::Dark);
            ctx.set_visuals_of(egui::Theme::Dark, visuals);
            ctx.style_mut_of(egui::Theme::Dark, |style| {
                for (role, size) in [(egui::TextStyle::Body, 15.), (egui::TextStyle::Button, 14.), (egui::TextStyle::Small, 12.)] {
                    style.text_styles.insert(role, egui::FontId::proportional(size));
                }
                style.spacing.interact_size.y = 24.;
                style.spacing.button_padding = egui::vec2(8., 4.);
            });
            Ok(Box::new(app::Studio::new(ctx, catalog, state_path, runtime)))
        }),
    )
    .map_err(|e| e.to_string())
}

fn main() {
    if let Err(message) = start() {
        rfd::MessageDialog::new().set_title("LightCraft-AI").set_description(message).show();
        std::process::exit(1);
    }
}
