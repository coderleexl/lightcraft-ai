use std::path::Path;
mod portrait;
pub use portrait::{Portrait, PortraitReport};

pub trait PlatformHost: Send + Sync {
    fn command(&self, executable: &Path) -> std::process::Command;
}

pub struct Measurements {
    pub sharpness: f32,
    pub clipped: f32,
}

/// Read-only source; callers provide a separate destination for each render.
pub trait PhotoEngine: Send + Sync {
    fn measure(&self, source: &Path) -> Result<Measurements, String>;
    fn render(&self, source: &Path, exposure: f32, edge: Option<u32>, output: &Path) -> Result<(), String>;
    fn render_edit(
        &self,
        source: &Path,
        exposure: f32,
        edge: Option<u32>,
        output: &Path,
        edit: Portrait,
        overlay: bool,
    ) -> Result<PortraitReport, String> {
        if edit.active() || overlay {
            return Err("当前引擎缺少人像插件".into());
        }
        self.render(source, exposure, edge, output)?;
        Ok(PortraitReport::default())
    }
}
