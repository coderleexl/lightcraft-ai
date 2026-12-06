use std::{
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
};
use studio_plugin_api::{Measurements, PhotoEngine, PlatformHost, Portrait, PortraitReport};

/// Compose the native developer and the local portrait worker. Session-scoped
/// caches contain only neutral proxies and inferred masks, never user recipes.
pub struct PortraitStudio {
    base: Arc<dyn PhotoEngine>,
    host: Box<dyn PlatformHost>,
    install: PathBuf,
    cache: tempfile::TempDir,
}

impl PortraitStudio {
    pub fn new(base: Arc<dyn PhotoEngine>, host: Box<dyn PlatformHost>, install: PathBuf) -> Result<Self, String> {
        Ok(Self { base, host, install, cache: tempfile::tempdir().map_err(|e| e.to_string())? })
    }

    fn cache_key(&self, source: &Path) -> Result<String, String> {
        let meta = fs::metadata(source).map_err(|e| e.to_string())?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (source, meta.len(), meta.modified().ok()).hash(&mut h);
        Ok(format!("{:016x}", h.finish()))
    }
}

impl PhotoEngine for PortraitStudio {
    fn measure(&self, p: &Path) -> Result<Measurements, String> {
        self.base.measure(p)
    }
    fn render(&self, p: &Path, ev: f32, edge: Option<u32>, out: &Path) -> Result<(), String> {
        self.base.render(p, ev, edge, out)
    }
    fn render_edit(&self, src: &Path, ev: f32, edge: Option<u32>, out: &Path, edit: Portrait, overlay: bool) -> Result<PortraitReport, String> {
        if !edit.active() && !overlay {
            self.render(src, ev, edge, out)?;
            return Ok(PortraitReport::default());
        }
        if !edit.valid() {
            return Err("人像参数超出范围".into());
        }
        let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let key = self.cache_key(src)?;
        let proxy = self.cache.path().join(format!("{key}.png"));
        if !proxy.exists() {
            let staged = tempfile::Builder::new().suffix(".png").tempfile_in(self.cache.path()).map_err(|e| e.to_string())?.into_temp_path();
            self.render(src, 0., Some(1200), &staged)?;
            if let Err(e) = staged.persist_noclobber(&proxy) {
                if !proxy.exists() {
                    return Err(e.to_string());
                }
            }
        }
        // TIFF requests the base engine's 16-bit path for both preview and export.
        let base = tmp.path().join("developed.tif");
        self.render(src, ev, edge, &base)?;
        let result = self
            .host
            .command(&self.install.join("venv/Scripts/python.exe"))
            .env("PYTHONUTF8", "1")
            .arg(self.install.join("worker.py"))
            .arg(&base)
            .arg(out)
            .arg(proxy)
            .arg(serde_json::to_string(&edit).map_err(|e| e.to_string())?)
            .arg(if overlay { "mask" } else { "edit" })
            .output()
            .map_err(|e| format!("请运行 studio/setup.ps1 安装人像组件 · {e}"))?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).trim().to_owned());
        }
        serde_json::from_slice(&result.stdout).map_err(|e| format!("人像结果读取失败 · {e}"))
    }
}
