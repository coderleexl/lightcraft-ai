use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use studio_plugin_api::PlatformHost;

pub struct WindowsHost;

impl PlatformHost for WindowsHost {
    fn command(&self, path: &Path) -> Command {
        let mut command = Command::new(path);
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW for background renders
        command
    }
}

impl WindowsHost {
    pub fn data_root() -> Result<PathBuf, String> {
        Ok(PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("找不到 Windows 应用数据目录")?).join("LightCraft-AI"))
    }

    pub fn chinese_font() -> Option<Vec<u8>> {
        let dir = std::env::var_os("WINDIR")?;
        fs::read(PathBuf::from(dir).join("Fonts/msyh.ttc")).ok()
    }
}
