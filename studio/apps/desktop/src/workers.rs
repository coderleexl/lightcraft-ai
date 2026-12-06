use catalog_culling::{Measurements, Photo, Portrait, PortraitReport, Runtime};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Sender},
    thread,
};

pub type PreviewKey = (usize, i32, Portrait, bool);
pub enum Event {
    Thumb(usize, Result<egui::ColorImage, String>),
    Score(usize, Result<Measurements, String>),
    Preview(PreviewKey, Result<(egui::ColorImage, PortraitReport), String>),
    Export(Result<PathBuf, String>),
}

fn preview(runtime: &Runtime, photo: &Photo, edge: u32, overlay: bool) -> Result<(egui::ColorImage, PortraitReport), String> {
    let (bytes, report) = runtime.preview(photo, edge, overlay)?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_rgba8();
    Ok((egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image), report))
}

#[derive(Clone)]
pub struct Worker {
    runtime: Runtime,
    events: Sender<Event>,
    ctx: egui::Context,
}

impl Worker {
    pub fn new(runtime: Runtime, events: Sender<Event>, ctx: egui::Context) -> Self {
        Self { runtime, events, ctx }
    }
    fn send(&self, event: Event) -> bool {
        let ok = self.events.send(event).is_ok();
        self.ctx.request_repaint();
        ok
    }

    pub fn library(&self) -> Sender<(usize, Photo)> {
        let (tx, rx) = mpsc::channel::<(usize, Photo)>();
        let worker = self.clone();
        thread::spawn(move || {
            for (id, mut photo) in rx {
                photo.exposure = 0.0;
                photo.portrait = Portrait::default();
                if !worker.send(Event::Thumb(id, preview(&worker.runtime, &photo, 256, false).map(|p| p.0))) {
                    break;
                }
                if !worker.send(Event::Score(id, worker.runtime.measure(&photo.path))) {
                    break;
                }
            }
        });
        tx
    }

    pub fn develop(&self, key: PreviewKey, photo: Photo) {
        let worker = self.clone();
        thread::spawn(move || {
            worker.send(Event::Preview(key, preview(&worker.runtime, &photo, 1440, key.3)));
        });
    }

    pub fn export(&self, photo: Photo, dest: PathBuf) {
        let worker = self.clone();
        thread::spawn(move || {
            worker.send(Event::Export(worker.runtime.export(&photo, &dest).map(|_| dest)));
        });
    }
}
