use image::{Rgb, RgbImage};
use lightcraft_cli_plugin::LightCraft;
use std::{fs, path::PathBuf};
use studio_plugin_api::PhotoEngine;

struct TestHost;
impl studio_plugin_api::PlatformHost for TestHost {
    fn command(&self, path: &std::path::Path) -> std::process::Command {
        std::process::Command::new(path)
    }
}

#[test]
#[ignore = "requires LIGHTCRAFT_CLI pointing to the installed upstream engine"]
fn real_engine_scores_and_renders_an_exposure_adjusted_copy() {
    let engine = LightCraft(PathBuf::from(std::env::var_os("LIGHTCRAFT_CLI").expect("set LIGHTCRAFT_CLI")), Box::new(TestHost));
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("测试样张.png");
    let image = RgbImage::from_fn(320, 160, |x, y| if (x / 4 + y / 4) % 2 == 0 { Rgb([80, 92, 72]) } else { Rgb([135, 148, 132]) });
    image.save(&source).unwrap();
    let bytes = fs::read(&source).unwrap();
    let smooth = dir.path().join("柔焦.png");
    image::imageops::blur(&image, 5.).save(&smooth).unwrap();
    assert!(engine.measure(&source).unwrap().sharpness > engine.measure(&smooth).unwrap().sharpness);
    let before = dir.path().join("before.png");
    let after = dir.path().join("after.png");
    engine.render(&source, 0., Some(128), &before).unwrap();
    engine.render(&source, 1., Some(128), &after).unwrap();
    let open = |path| image::open(path).unwrap().to_luma8();
    let a = open(before);
    let b = open(after);
    assert_eq!(a.dimensions(), (128, 64));
    assert_eq!(a.dimensions(), b.dimensions());
    let sum = |v: &[u8]| v.iter().map(|x| u64::from(*x)).sum::<u64>();
    assert!(sum(b.as_raw()) > sum(a.as_raw()));
    assert_eq!(bytes, fs::read(source).unwrap());
}
