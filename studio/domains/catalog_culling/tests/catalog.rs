use catalog_culling::{Catalog, Flag, Measurements, Photo, PhotoEngine, Runtime};
use std::{fs, path::Path, sync::Arc};

struct PartialFailure;

impl PhotoEngine for PartialFailure {
    fn measure(&self, _: &Path) -> Result<Measurements, String> {
        Err("unused".into())
    }
    fn render(&self, _: &Path, _: f32, _: Option<u32>, dest: &Path) -> Result<(), String> {
        fs::write(dest, b"partial").unwrap();
        Err("decode error".into())
    }
}

#[test]
fn failed_exports_leave_no_partial_files_or_changes_to_originals() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("原片.jpg");
    fs::write(&source, b"original").unwrap();
    let photo = Photo { path: source.clone(), flag: Flag::Pick, exposure: 0.5, portrait: Default::default() };
    let runtime = Runtime(Arc::new(PartialFailure));
    let target = dir.path().join("副本.tif");
    assert!(runtime.export(&photo, &target).is_err());
    assert!(runtime.export(&photo, &source).is_err());
    assert_eq!(fs::read(source).unwrap(), b"original");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn repeated_import_and_save_preserve_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("照片.jpg");
    let db = dir.path().join("catalog.json");
    let mut catalog = Catalog::default();
    assert_eq!(catalog.add(photo.clone()), Some(0));
    catalog.save(&db).unwrap();
    assert_eq!(catalog.add(photo), None);
    catalog.photos[0].exposure = -1.25;
    catalog.photos[0].flag = Flag::Reject;
    catalog.save(&db).unwrap();
    let reopened = Catalog::load(&db).unwrap();
    assert_eq!(reopened.photos[0].exposure, -1.25);
    assert!(reopened.photos[0].flag == Flag::Reject);
}
