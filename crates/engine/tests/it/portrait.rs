use lightcraft_engine::{Session, export};
use serde_json::json;

#[test]
fn portrait_edits_use_the_photo_history_and_leave_legacy_settings_unchanged() {
    let mut session = Session::with_demo();
    let id = session.catalog.photos().next().unwrap().id;
    session.execute("library.select", &json!({"ids":[id.0]})).unwrap();
    let original = session.catalog.photo(id).unwrap().develop.clone();
    assert!(original.to_json().get("portrait").is_none());

    session.execute("develop.set", &json!({"ids":[id.0], "control":"portrait.smooth", "value":40})).unwrap();
    let edited = session.catalog.photo(id).unwrap().develop.clone();
    assert_eq!(edited.portrait.smooth, 40.0);
    assert_eq!(edited.portrait.pores, 95.0);
    assert_ne!(edited.hash64(), original.hash64());

    let job = session.loupe_job(id, 512, 512, true).unwrap().with_portrait_mask(true);
    assert!(job.settings.portrait.mask);
    assert!(!session.catalog.photo(id).unwrap().develop.portrait.mask);
    assert!(job.view_cache.is_none());
    assert!(export::prepare_export(&mut session, id, &export::ExportOptions::default(), 1).is_ok());

    session.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(*session.catalog.photo(id).unwrap().develop, *original);
    session.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(*session.catalog.photo(id).unwrap().develop, *edited);

    session.execute("develop.set", &json!({"ids":[id.0], "control":"light.exposure", "value":0.5})).unwrap();
    session.execute("develop.resetSection", &json!({"ids":[id.0], "section":"portrait"})).unwrap();
    let reset = &session.catalog.photo(id).unwrap().develop;
    assert!(reset.portrait.is_default());
    assert_eq!(reset.light.exposure, 0.5);
}

#[test]
fn subject_adjustments_are_independent_and_undoable() {
    let mut s = Session::with_demo();
    let id = s.catalog.photos().next().unwrap().id;
    s.execute("library.select", &json!({"ids":[id.0]})).unwrap();
    let points = [[2300, 4100], [6900, 3900]];
    for (point, amount) in [(points[0], 25), (points[1], 70)] {
        s.execute("develop.portraitSubject", &json!({"points":[point],"values":{"portrait.eye_light":amount},"group":"child"})).unwrap();
    }
    let read = |s: &Session| s.catalog.photo(id).unwrap().develop.portrait.clone();
    let subjects = read(&s);
    assert_eq!(subjects.eye_light, 0.0);
    assert_eq!(subjects.people[0].values["eye_light"], 25.0);
    assert_eq!(subjects.people[1].values["eye_light"], 70.0);
    s.execute("develop.set", &json!({"control":"portrait.eye_light","value":50})).unwrap();
    assert!(read(&s).people.iter().all(|p| p.values.is_empty() && p.group == "child"));
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(read(&s), subjects);
    s.execute("develop.resetSection", &json!({"section":"portrait"})).unwrap();
    assert!(!read(&s).active());
    let reset = read(&s);
    assert_eq!(reset.people.len(), points.len());
    assert!(reset.people.iter().all(|p| p.group == "child" && p.values.is_empty()));
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(read(&s), subjects);
    s.execute("develop.portraitSubject", &json!({"points":points,"values":{"portrait.eye_light":0}})).unwrap();
    assert!(!read(&s).active());
}
