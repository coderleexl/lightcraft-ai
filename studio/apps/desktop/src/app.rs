use crate::workers::{Event, PreviewKey, Worker};
use catalog_culling::{Catalog, Flag, Measurements, Photo, Portrait, PortraitReport, Runtime};
use eframe::egui::{self, TextureHandle};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

pub const FORMATS: &[&str] = &["arw", "cr2", "cr3", "nef", "nrw", "raf", "rw2", "orf", "pef", "dng", "jpg", "jpeg", "tif", "tiff", "png"];
#[derive(PartialEq, Clone, Copy)]
pub enum Mode {
    Grid,
    Develop,
    Plugins,
}
#[derive(PartialEq, Clone, Copy)]
pub enum Filter {
    All,
    Pick,
    Reject,
    Soft,
}
#[derive(Default)]
pub struct Card {
    pub thumb: Option<TextureHandle>,
    pub score: Option<Measurements>,
    pub error: String,
}

pub struct Studio {
    pub catalog: Catalog,
    state_path: PathBuf,
    pub cards: Vec<Card>,
    pub selected: Option<usize>,
    pub mode: Mode,
    pub filter: Filter,
    pub threshold: f32,
    pub status: String,
    pub exporting: bool,
    pub compare: bool,
    pub textures: Vec<(PreviewKey, TextureHandle, PortraitReport)>,
    pub overlay: bool,
    pub portrait_tab: usize,
    busy_preview: bool,
    failed_preview: Option<PreviewKey>,
    save_at: Option<Instant>,
    pub render_after: Instant,
    worker: Worker,
    queue: Sender<(usize, Photo)>,
    events: Receiver<Event>,
}

impl Studio {
    pub fn new(ctx: &egui::Context, catalog: Catalog, state_path: PathBuf, runtime: Runtime) -> Self {
        let (tx, events) = mpsc::channel();
        let worker = Worker::new(runtime, tx, ctx.clone());
        let queue = worker.library();
        let mut cards = Vec::new();
        for (id, photo) in catalog.photos.iter().enumerate() {
            cards.push(Card::default());
            let _ = queue.send((id, photo.clone()));
        }
        let selected = (!cards.is_empty()).then_some(0);
        let mut app = Self {
            catalog,
            state_path,
            cards,
            selected,
            mode: Mode::Grid,
            filter: Filter::All,
            threshold: 35.,
            status: String::new(),
            exporting: false,
            compare: false,
            overlay: false,
            portrait_tab: 0,
            textures: Vec::new(),
            busy_preview: false,
            failed_preview: None,
            save_at: None,
            render_after: Instant::now(),
            worker,
            queue,
            events,
        };
        app.import(std::env::args_os().skip(1).map(PathBuf::from).collect());
        app
    }

    pub fn changed(&mut self) {
        self.save_at = Some(Instant::now() + Duration::from_millis(250));
    }
    fn save(&mut self) {
        self.save_at = None;
        if let Err(e) = self.catalog.save(&self.state_path) {
            self.status = format!("图库保存失败 · {e}");
        }
    }
    pub fn import(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let mut files = Vec::new();
        let mut warnings = Vec::new();
        for p in paths {
            if p.is_dir() {
                match std::fs::read_dir(&p) {
                    Ok(entries) => {
                        for entry in entries {
                            match entry {
                                Ok(e) => files.push(e.path()),
                                Err(e) => warnings.push(e.to_string()),
                            }
                        }
                    }
                    Err(e) => warnings.push(format!("{} · {e}", p.display())),
                }
            } else {
                files.push(p);
            }
        }
        files.sort();
        let mut added = 0;
        for p in files {
            if !p.is_file() || !p.extension().and_then(|e| e.to_str()).is_some_and(|e| FORMATS.contains(&e.to_ascii_lowercase().as_str())) {
                continue;
            }
            let Ok(p) = std::path::absolute(p) else { continue };
            if let Some(id) = self.catalog.add(p) {
                self.cards.push(Card::default());
                let _ = self.queue.send((id, self.catalog.photos[id].clone()));
                self.selected.get_or_insert(id);
                added += 1;
            }
        }
        self.status = format!("新增 {added} 张照片 {}", warnings.join(" · "));
        if added > 0 {
            self.changed();
        }
    }
    pub fn visible(&self) -> Vec<usize> {
        self.catalog
            .photos
            .iter()
            .enumerate()
            .filter(|(i, p)| match self.filter {
                Filter::All => true,
                Filter::Pick => p.flag == Flag::Pick,
                Filter::Reject => p.flag == Flag::Reject,
                Filter::Soft => self.cards[*i].score.as_ref().is_some_and(|s| s.sharpness < self.threshold),
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn mark(&mut self, flag: Flag) {
        let Some(id) = self.selected else { return };
        let list = if self.mode == Mode::Grid { self.visible() } else { (0..self.cards.len()).collect() };
        let Some(pos) = list.iter().position(|i| *i == id) else { return };
        self.catalog.photos[id].flag = flag;
        self.selected = list.get(pos + 1).copied().or(Some(id));
        if self.mode == Mode::Grid && !self.visible().contains(&self.selected.unwrap_or(id)) {
            self.selected = self.visible().last().copied();
        }
        self.changed();
    }
    pub fn export(&mut self) {
        let Some(id) = self.selected else { return };
        if self.exporting {
            return;
        }
        let photo = self.catalog.photos[id].clone();
        let stem = photo.path.file_stem().unwrap_or_default().to_string_lossy();
        if let Some(dest) = rfd::FileDialog::new()
            .add_filter("JPEG", &["jpg"])
            .add_filter("16-bit TIFF", &["tif"])
            .set_file_name(format!("{stem}-edited.jpg"))
            .save_file()
        {
            self.exporting = true;
            self.status = "正在导出全尺寸副本…".into();
            self.worker.export(photo, dest);
        }
    }
    pub fn key(&self) -> Option<PreviewKey> {
        let id = self.selected?;
        let p = &self.catalog.photos[id];
        Some(if self.compare { (id, 0, Portrait::default(), false) } else { (id, (p.exposure * 100.).round() as i32, p.portrait, self.overlay) })
    }
    fn update_jobs(&mut self, ctx: &egui::Context) {
        for event in self.events.try_iter() {
            match event {
                Event::Thumb(id, img) => match img {
                    Ok(img) => self.cards[id].thumb = Some(ctx.load_texture(format!("thumb{id}"), img, egui::TextureOptions::LINEAR)),
                    Err(e) => self.cards[id].error = e,
                },
                Event::Score(id, score) => match score {
                    Ok(s) => self.cards[id].score = Some(s),
                    Err(e) => self.cards[id].error = e,
                },
                Event::Preview(key, result) => {
                    self.busy_preview = false;
                    match result {
                        Ok((img, report)) => {
                            if self.textures.len() >= 4 {
                                drop(self.textures.remove(0));
                            }
                            self.textures.push((key, ctx.load_texture(format!("preview{key:?}"), img, egui::TextureOptions::LINEAR), report));
                        }
                        Err(e) => {
                            self.failed_preview = Some(key);
                            self.status = e;
                        }
                    }
                }
                Event::Export(result) => {
                    self.exporting = false;
                    self.status = match result {
                        Ok(p) => format!("已导出 · {}", p.display()),
                        Err(e) => format!("导出失败 · {e}"),
                    };
                }
            }
        }
        if self.save_at.is_some_and(|when| Instant::now() >= when) {
            self.save();
        }
        if self.save_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.mode != Mode::Develop || self.busy_preview {
            return;
        }
        let Some(key) = self.key() else { return };
        if self.textures.iter().any(|(k, ..)| *k == key) || self.failed_preview == Some(key) {
            return;
        }
        let delay = self.render_after.saturating_duration_since(Instant::now());
        if !delay.is_zero() {
            ctx.request_repaint_after(delay);
            return;
        }
        let mut photo = self.catalog.photos[key.0].clone();
        photo.exposure = key.1 as f32 / 100.;
        photo.portrait = key.2;
        self.busy_preview = true;
        self.worker.develop(key, photo);
    }
    pub fn preview_failed(&self) -> bool {
        self.key().is_some() && self.key() == self.failed_preview
    }
    pub fn retry(&mut self) {
        self.failed_preview = None;
    }
    pub fn name(path: &Path) -> String {
        path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        self.import(dropped);
        self.update_jobs(ctx);
        self.draw(ctx);
        if self.mode == Mode::Develop
            && self.key().is_some_and(|key| !self.busy_preview && self.failed_preview != Some(key) && !self.textures.iter().any(|(k, ..)| *k == key))
        {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.save_at.is_some() {
            self.save();
        }
    }
}
