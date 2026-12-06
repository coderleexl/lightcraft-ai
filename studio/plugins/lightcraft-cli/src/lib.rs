use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};
use studio_plugin_api::{Measurements, PhotoEngine, PlatformHost};

pub struct LightCraft(pub PathBuf, pub Box<dyn PlatformHost>);

#[derive(Deserialize)]
struct Response {
    result: Report,
}
#[derive(Deserialize)]
struct Report {
    photos: Vec<Row>,
}
#[derive(Deserialize)]
struct Row {
    sharpness: f32,
    clipped: f32,
}

impl LightCraft {
    fn command(&self) -> Command {
        self.1.command(&self.0)
    }

    fn run(&self, command: &mut Command) -> Result<Output, String> {
        let out = command.output().map_err(|e| format!("无法运行 {} · {e}", self.0.display()))?;
        if out.status.success() {
            return Ok(out);
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        Err(format!("{} {}", stdout.trim(), stderr.trim()))
    }
}

impl PhotoEngine for LightCraft {
    fn measure(&self, source: &Path) -> Result<Measurements, String> {
        let out = self.run(self.command().args(["run", "--import"]).arg(source).arg("photo.analyze"))?;
        let report: Response = serde_json::from_slice(&out.stdout).map_err(|e| format!("评分返回格式异常 · {e}"))?;
        let row = report.result.photos.into_iter().next().ok_or("该文件无法计算锐度")?;
        if !(0.0..=100.0).contains(&row.sharpness) || !(0.0..=1.0).contains(&row.clipped) {
            return Err("评分超出有效范围".into());
        }
        Ok(Measurements { sharpness: row.sharpness, clipped: row.clipped })
    }

    fn render(&self, source: &Path, exposure: f32, edge: Option<u32>, output: &Path) -> Result<(), String> {
        let mut cmd = self.command();
        cmd.arg("render").arg(source).arg("-o").arg(output).arg("--set").arg(format!("light.exposure={exposure}"));
        if let Some(edge) = edge {
            cmd.arg("--size").arg(edge.to_string());
        }
        if output.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("tif")) {
            cmd.args(["--opt", "bitDepth=16"]);
        }
        self.run(&mut cmd)?;
        if !output.metadata().is_ok_and(|m| m.len() > 0) {
            return Err("引擎没有生成图像".into());
        }
        Ok(())
    }
}
