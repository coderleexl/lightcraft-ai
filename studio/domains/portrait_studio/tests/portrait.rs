use catalog_culling::{Catalog, Runtime};
use lightcraft_cli_plugin::LightCraft;
use portrait_studio::PortraitStudio;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use studio_plugin_api::{PlatformHost, Portrait};
struct TestHost;
impl PlatformHost for TestHost {
    fn command(&self, path: &Path) -> std::process::Command {
        std::process::Command::new(path)
    }
}
#[test]
#[ignore = "requires installed portrait models, LIGHTCRAFT_CLI and LIGHTCRAFT_PORTRAIT_FIXTURE"]
fn compare_mask_and_full_resolution_export_use_one_saved_recipe() {
    let path = PathBuf::from(std::env::var_os("LIGHTCRAFT_PORTRAIT_FIXTURE").expect("set LIGHTCRAFT_PORTRAIT_FIXTURE"));
    let cli = PathBuf::from(std::env::var_os("LIGHTCRAFT_CLI").expect("set LIGHTCRAFT_CLI"));
    let install = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("LightCraft-AI/portrait");
    let runtime = Runtime(Arc::new(PortraitStudio::new(Arc::new(LightCraft(cli, Box::new(TestHost))), Box::new(TestHost), install).unwrap()));
    let mut catalog = Catalog::default();
    let bytes = fs::read(&path).unwrap();
    catalog.add(path.clone());
    let photo = &mut catalog.photos[0];
    let original = runtime.preview(photo, 512, false).unwrap().0;
    photo.portrait = Portrait { unify: true, smooth: 80, jaw: 15, ..Default::default() };
    let (edited, report) = runtime.preview(photo, 512, false).unwrap();
    assert!(report.faces >= 1);
    assert!(report.delta_after.unwrap() < report.delta_before.unwrap());
    let pixels = |p: &[u8]| image::load_from_memory(p).unwrap().to_rgb8();
    let before = pixels(&original);
    let after = pixels(&edited);
    assert_eq!(before.dimensions(), after.dimensions());
    let changes = before.pixels().zip(after.pixels()).filter(|(a, b)| a != b).count();
    assert!(changes > 50 && changes < (before.width() * before.height()) as usize);
    let mask = runtime.preview(photo, 512, true).unwrap().0;
    assert_ne!(pixels(&mask), after);
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("finished.tif");
    runtime.export(photo, &output).unwrap();
    assert!(fs::metadata(&output).unwrap().len() > 1024);
    assert!(runtime.export(photo, &output).is_err());
    let db = dir.path().join("catalog.json");
    catalog.save(&db).unwrap();
    assert_eq!(Catalog::load(&db).unwrap().photos[0].portrait, catalog.photos[0].portrait);
    assert_eq!(bytes, fs::read(path).unwrap());
}
