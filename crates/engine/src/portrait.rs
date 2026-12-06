//! Correct a decoded, oriented source before the usual colour pipeline and crop.
use lightcraft_catalog::Source;
use lightcraft_develop::Portrait;
use lightcraft_raster::Rgb32f;
use std::sync::{Arc, Mutex};

#[derive(Clone, serde::Deserialize)]
pub struct Analysis {
    pub faces: usize,
    #[serde(default)]
    pub points: Vec<[u16; 2]>,
    pub bodies: Option<usize>,
    pub delta_before: Option<f32>,
    pub delta_after: Option<f32>,
}

struct Observation {
    origin: Source,
    recipe: Portrait,
    pixels: usize,
    analysis: Analysis,
}

// Only numeric diagnostics; reading them while drawing never waits for inference.
static OBSERVATIONS: Mutex<Vec<Observation>> = Mutex::new(Vec::new());

pub fn analysis(origin: &Source, recipe: &Portrait) -> Option<Analysis> {
    let recipe = Portrait { mask: false, scan: false, ..recipe.clone() };
    OBSERVATIONS.lock().ok()?.iter().rev().find(|x| &x.origin == origin && x.recipe == recipe).map(|x| x.analysis.clone())
}

/// Reuse the highest-resolution face locations as the controls change.
pub fn face_points(origin: &Source) -> Vec<[u16; 2]> {
    OBSERVATIONS
        .lock()
        .ok()
        .and_then(|rows| rows.iter().filter(|x| &x.origin == origin).max_by_key(|x| x.pixels).map(|x| x.analysis.points.clone()))
        .unwrap_or_default()
}

#[cfg(windows)]
fn observe(origin: &Source, recipe: Portrait, pixels: usize, analysis: Analysis) {
    let recipe = Portrait { mask: false, scan: false, ..recipe.clone() };
    if let Ok(mut rows) = OBSERVATIONS.lock() {
        if let Some(i) = rows.iter().position(|x| &x.origin == origin && x.recipe == recipe) {
            if rows[i].pixels > pixels {
                return;
            }
            rows.remove(i);
        }
        if rows.len() >= 16 {
            rows.remove(0);
        }
        rows.push(Observation { origin: origin.clone(), recipe, pixels, analysis });
    }
}

#[cfg(not(windows))]
pub(super) fn apply(_: &Arc<Rgb32f>, _: &Source, _: Portrait) -> Result<Arc<Rgb32f>, String> {
    Err("This photo uses portrait adjustments that require the Windows portrait runtime.".into())
}

#[cfg(windows)]
pub(super) fn apply(source: &Arc<Rgb32f>, origin: &Source, recipe: Portrait) -> Result<Arc<Rgb32f>, String> {
    use std::io::{Read, Write};
    use std::os::windows::process::CommandExt;
    use std::sync::{Mutex, Weak};
    use std::{fs::File, path::PathBuf, process::Command};

    // Loupe, histogram and filmstrip can request the same source concurrently.
    // Weak identity never prolongs the lifetime of the unedited source.
    struct Entry {
        source: Weak<Rgb32f>,
        recipe: Portrait,
        image: Arc<Rgb32f>,
    }
    static RECENT: Mutex<Option<Entry>> = Mutex::new(None);
    let mut recent = RECENT.lock().map_err(|_| "Portrait cache unavailable")?;
    if let Some(entry) = recent.as_ref()
        && entry.source.as_ptr() == Arc::as_ptr(source)
        && entry.recipe == recipe
    {
        return Ok(entry.image.clone());
    }
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Local app data folder unavailable")?).join("LightCraft-AI/portrait");
    let python = base.join("venv/Scripts/python.exe");
    let script = base.join("native.py");
    if !python.is_file() || !script.is_file() {
        return Err("Install the local portrait models with studio/plugins/portrait-worker/setup.ps1.".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join("source.rgb");
    File::create(&path).and_then(|mut f| f.write_all(bytemuck::cast_slice(&source.data))).map_err(|e| e.to_string())?;
    let recipe_path = dir.path().join("recipe.json");
    std::fs::write(&recipe_path, serde_json::to_vec(&recipe).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let result = Command::new(python)
        .arg(script)
        .arg(&path)
        .arg(source.width.to_string())
        .arg(source.height.to_string())
        .arg(recipe_path)
        .arg(if recipe.mask {
            "mask"
        } else if recipe.scan {
            "scan"
        } else {
            "edit"
        })
        .env("PYTHONUTF8", "1")
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(format!("Portrait: {}", String::from_utf8_lossy(&result.stderr).trim()));
    }
    let analysis = serde_json::from_slice(&result.stdout).map_err(|e| format!("Portrait report: {e}"))?;
    observe(origin, recipe.clone(), source.data.len(), analysis);
    let mut image = Rgb32f { width: source.width, height: source.height, data: vec![[0.; 3]; source.data.len()] };
    File::open(path).and_then(|mut f| f.read_exact(bytemuck::cast_slice_mut(&mut image.data))).map_err(|e| e.to_string())?;
    let image = Arc::new(image);
    if image.data.len() <= 4_000_000 {
        *recent = Some(Entry { source: Arc::downgrade(source), recipe, image: image.clone() });
    }
    Ok(image)
}
