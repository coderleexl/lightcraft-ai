use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
pub use studio_plugin_api::{Measurements, PhotoEngine, Portrait, PortraitReport};

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flag {
    #[default]
    Unmarked,
    Pick,
    Reject,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Photo {
    pub path: PathBuf,
    pub flag: Flag,
    pub exposure: f32,
    #[serde(default)]
    pub portrait: Portrait,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub photos: Vec<Photo>,
}

impl Catalog {
    pub fn add(&mut self, path: PathBuf) -> Option<usize> {
        if self.photos.iter().any(|p| p.path == path) {
            return None;
        }
        let index = self.photos.len();
        self.photos.push(Photo { path, flag: Flag::Unmarked, exposure: 0.0, portrait: Portrait::default() });
        Some(index)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let data = fs::read(path).map_err(|e| e.to_string())?;
        let catalog: Self = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        if catalog.photos.iter().any(|p| !p.path.is_absolute() || !(-4.0..=4.0).contains(&p.exposure) || !p.portrait.valid()) {
            return Err("图库路径或曝光参数无效".into());
        }
        Ok(catalog)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let dir = path.parent().ok_or("图库目录无效")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        serde_json::to_writer(tmp.as_file(), self).map_err(|e| e.to_string())?;
        tmp.as_file().sync_all().map_err(|e| e.to_string())?;
        tmp.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Runtime(pub Arc<dyn PhotoEngine>);

impl Runtime {
    pub fn measure(&self, path: &Path) -> Result<Measurements, String> {
        self.0.measure(path)
    }

    pub fn preview(&self, photo: &Photo, edge: u32, overlay: bool) -> Result<(Vec<u8>, PortraitReport), String> {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let path = temp.path().join("preview.png");
        let report = self.0.render_edit(&photo.path, photo.exposure, Some(edge), &path, photo.portrait, overlay)?;
        Ok((fs::read(path).map_err(|e| e.to_string())?, report))
    }

    pub fn export(&self, photo: &Photo, destination: &Path) -> Result<(), String> {
        if destination.exists() {
            return Err("目标文件已存在，请选择新文件名".into());
        }
        let dir = destination.parent().ok_or("导出目录无效")?;
        let ext = destination.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "tif") {
            return Err("请选择 JPEG 或 TIFF 格式（.jpg / .tif）".into());
        }
        let temp = tempfile::Builder::new().suffix(&format!(".{ext}")).tempfile_in(dir).map_err(|e| e.to_string())?.into_temp_path();
        self.0.render_edit(&photo.path, photo.exposure, None, &temp, photo.portrait, false)?;
        temp.persist_noclobber(destination).map_err(|e| e.to_string())?;
        Ok(())
    }
}
