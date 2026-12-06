use lightcraft_catalog::PhotoId;
use lightcraft_develop::controls;
use serde_json::json;

use super::crop::crop_checkbox;
use super::{LightcraftApp, divider, fold_header, header, padded};
use crate::panels::edit::{apply_slider_out, control};
use lightcraft_develop::DevelopSettings;
use serde_json::{Map, Value};

const SECTIONS: &[(&str, &str, &[&str])] = &[
    (
        "portraitBlemishes",
        "Blemish removal",
        &[
            "portrait.blemish",
            "portrait.spot_strength",
            "portrait.moles",
            "portrait.shine",
            "portrait.dark_circle",
            "portrait.eye_bags",
            "portrait.nose_pores",
            "portrait.lip_lines",
            "portrait.forehead_lines",
            "portrait.glabella",
            "portrait.crow_feet",
            "portrait.nose_lines",
            "portrait.fold_l",
            "portrait.fold_r",
            "portrait.folds",
            "portrait.neck_lines",
            "portrait.double_chin",
            "portrait.jaw_define",
            "portrait.beard_cast",
            "portrait.cheek_lines",
            "portrait.marionette",
            "portrait.mouth_lines",
            "portrait.beard_guard",
            "portrait.makeup_guard",
        ],
    ),
    (
        "portrait.group.skin",
        "Skin adjustments",
        &[
            "portrait.smooth",
            "portrait.pores",
            "portrait.skin_even",
            "portrait.skin_depth",
            "portrait.skin_gloss",
            "portrait.skin_texture",
            "portrait.light",
            "portrait.skin_white",
            "portrait.skin_rosy",
            "portrait.skin_warm",
            "portrait.tint",
            "portrait.clean_color",
            "portrait.unify",
            "portrait.fill_light",
            "portrait.shadow_soft",
            "portrait.volume_all",
            "portrait.volume_forehead",
            "portrait.volume_mid",
            "portrait.volume_cheek",
            "portrait.volume_nose",
            "portrait.volume_orbit",
            "portrait.volume_brow",
            "portrait.volume_chin",
            "portrait.volume_mouth",
        ],
    ),
    (
        "portrait.group.shape",
        "Facial reshaping",
        &[
            "portrait.contour",
            "portrait.temples",
            "portrait.cheeks",
            "portrait.jaw",
            "portrait.face_width",
            "portrait.chin_len",
            "portrait.brow_height",
            "portrait.eye_size",
            "portrait.eye_spacing",
            "portrait.nose_width",
            "portrait.nose_len",
            "portrait.mouth_width",
            "portrait.lip_full",
        ],
    ),
    ("portrait.group.expression", "Facial expression", &["portrait.smile"]),
    ("portrait.group.teeth", "Teeth retouching", &["portrait.teeth_white", "portrait.teeth_light"]),
    ("portrait.group.eyes", "Eye enhancement", &["portrait.eye_clarity", "portrait.eye_white", "portrait.eye_light", "portrait.catchlight"]),
    ("portrait.group.makeup", "Makeup adjustments", &["portrait.lip_color", "portrait.blush", "portrait.brow_depth"]),
    ("portrait.group.hair", "Hair adjustments", &["portrait.hair_shine", "portrait.hair_detail"]),
    ("portrait.group.hands", "Hand retouching", &["portrait.hand_skin", "portrait.hand_light"]),
    ("portrait.group.feet", "Foot retouching", &["portrait.foot_skin", "portrait.foot_light"]),
    (
        "portrait.group.body",
        "Body reshaping",
        &[
            "portrait.body_slim",
            "portrait.shoulder_width",
            "portrait.waist",
            "portrait.hip_width",
            "portrait.arm_slim",
            "portrait.thigh_slim",
            "portrait.calf_slim",
            "portrait.leg_length",
            "portrait.body_skin",
            "portrait.body_spots",
            "portrait.body_light",
        ],
    ),
];

pub(super) fn show(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId) {
    let Some(photo) = app.session.catalog.photo(id) else { return };
    let base = photo.develop.clone();
    let report = lightcraft_engine::portrait::analysis(&photo.source, &base.portrait);
    let points = lightcraft_engine::portrait::face_points(&photo.source);
    header(ui, "Portrait");
    let targets = choose_people(app, ui, id, &base, &points);
    let mut settings = (*base).clone();
    if let Some(subject) = targets.first().and_then(|p| base.portrait.people.iter().find(|s| s.point == *p)) {
        for (key, value) in &subject.values {
            controls::set(&mut settings, &format!("portrait.{key}"), *value);
        }
    }
    padded(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            crop_checkbox(ui, "check:portrait.mask", "Show skin mask", &mut app.ui.portrait_mask);
            if crate::widgets::text_button(ui, "portraitReset", "Reset", false).clicked() {
                if targets.is_empty() {
                    let _ = app.run("develop.resetSection", json!({"section":"portrait"}));
                } else {
                    let values =
                        SECTIONS.iter().flat_map(|s| s.2).filter_map(|&f| controls::get(&base, f).map(|v| (f.to_owned(), json!(v)))).collect();
                    write_values(app, id, &targets, values);
                }
                app.ui.portrait_mask = false;
            }
        });
    });
    if let Some(report) = report {
        padded(ui, |ui| {
            ui.label(crate::i18n::tr_format!("Faces detected: {count}", count = report.faces));
            if let Some(count) = report.bodies {
                ui.label(crate::i18n::tr_format!("Poses detected: {count}", count = count));
            }
            if let (Some(before), Some(after)) = (report.delta_before, report.delta_after) {
                ui.label(crate::i18n::tr_format!("Face–neck ΔE (OKLab × 100): {before:.1} → {after:.1}", before = before, after = after));
            }
        });
    }
    for &(key, title, fields) in SECTIONS {
        divider(ui);
        let changed = if targets.is_empty() {
            fields.iter().filter_map(|f| controls::find(f)).any(|spec| controls::get(&settings, spec.id) != Some(spec.default))
                || base.portrait.people.iter().any(|person| fields.iter().any(|f| person.values.contains_key(f.trim_start_matches("portrait."))))
        } else {
            base.portrait
                .people
                .iter()
                .filter(|s| targets.contains(&s.point))
                .any(|p| fields.iter().any(|f| p.values.contains_key(f.trim_start_matches("portrait."))))
        };
        let open = ui
            .horizontal(|ui| {
                let width = (ui.available_width() - 54.0).max(50.0);
                let open = ui.allocate_ui(egui::vec2(width, 46.0), |ui| fold_header(app, ui, key, title)).inner;
                ui.add_enabled_ui(changed, |ui| {
                    if crate::widgets::text_button(ui, &format!("{key}:reset"), "Reset", false).clicked() {
                        let values: serde_json::Map<String, serde_json::Value> = fields
                            .iter()
                            .filter_map(|f| controls::find(f))
                            .map(|spec| {
                                (
                                    spec.id.to_owned(),
                                    json!(if targets.is_empty() { spec.default } else { controls::get(&base, spec.id).unwrap_or(spec.default) }),
                                )
                            })
                            .collect();
                        write_values(app, id, &targets, values);
                    }
                });
                open
            })
            .inner;
        if open {
            if key == "portrait.group.skin" {
                style_choices(app, ui, id, &settings, true, &targets);
            } else if key == "portrait.group.shape" {
                style_choices(app, ui, id, &settings, false, &targets);
            }
            for &field in fields {
                if field == "portrait.skin_warm" {
                    skin_tones(app, ui, id, &settings, &targets);
                }
                if field.starts_with("portrait.volume_") && field != "portrait.volume_all" {
                    continue;
                }
                if matches!(field, "portrait.unify" | "portrait.blemish" | "portrait.beard_guard" | "portrait.makeup_guard") {
                    let Some(spec) = controls::find(field) else { continue };
                    let mut on = controls::get(&settings, field).unwrap_or_default() != 0.0;
                    padded(ui, |ui| {
                        if crop_checkbox(ui, &format!("check:{field}"), spec.label, &mut on) {
                            write_values(app, id, &targets, Map::from_iter([(field.to_owned(), json!(u8::from(on)))]));
                        }
                    });
                } else {
                    subject_slider(app, ui, &settings, field, &targets);
                    if field == "portrait.volume_all" {
                        local_volume(app, ui, &settings, fields, &targets);
                    }
                }
            }
        }
    }
}

/// A style is a single undoable adjustment to the named sliders.
fn style_choices(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, settings: &DevelopSettings, skin: bool, targets: &[[u16; 2]]) {
    let (fields, styles): (&[&str], &[(&str, &[f64])]) = if skin {
        (
            &["portrait.skin_gloss", "portrait.skin_texture"],
            &[("Natural finish", &[0.0, 0.0]), ("Matte finish", &[-55.0, 10.0]), ("Satin finish", &[22.0, -12.0]), ("Dewy finish", &[55.0, -20.0])],
        )
    } else {
        (
            &["portrait.face_width", "portrait.jaw", "portrait.chin_len", "portrait.eye_size"],
            &[
                ("Original shape", &[0.0, 0.0, 0.0, 0.0]),
                ("Soft features", &[-12.0, 12.0, -6.0, 9.0]),
                ("Defined features", &[-10.0, 23.0, 8.0, 2.0]),
            ],
        )
    };
    padded(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for &(label, values) in styles {
                let selected = fields.iter().zip(values).all(|(&key, &value)| controls::get(settings, key) == Some(value));
                if ui.selectable_label(selected, crate::i18n::tr(label)).clicked() && !selected {
                    let recipe: serde_json::Map<String, serde_json::Value> =
                        fields.iter().zip(values).map(|(&key, &value)| (key.to_owned(), json!(value))).collect();
                    write_values(app, id, targets, recipe);
                }
            }
        });
    });
}

fn local_volume(app: &mut LightcraftApp, ui: &mut egui::Ui, settings: &DevelopSettings, fields: &[&str], targets: &[[u16; 2]]) {
    let key = egui::Id::unique("portraitVolumeRegion");
    let mut selected = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| "portrait.volume_forehead".into());
    padded(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for &field in fields.iter().filter(|s| s.starts_with("portrait.volume_") && **s != "portrait.volume_all") {
                let Some(spec) = controls::find(field) else { continue };
                if ui.selectable_label(selected == field, crate::i18n::tr(spec.label)).clicked() {
                    selected = field.into();
                }
            }
        });
    });
    subject_slider(app, ui, settings, &selected, targets);
    ui.data_mut(|d| d.insert_temp(key, selected));
}

#[derive(Clone, PartialEq, Default)]
enum SubjectChoice {
    #[default]
    All,
    Person([u16; 2]),
    Group(&'static str),
}
const GROUPS: &[(&str, &str)] = &[("woman", "Woman"), ("man", "Man"), ("child", "Child"), ("olderWoman", "Older woman"), ("olderMan", "Older man")];

fn choose_people(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, settings: &DevelopSettings, points: &[[u16; 2]]) -> Vec<[u16; 2]> {
    let key = egui::Id::unique(("portraitSubjectChoice", id));
    let mut choice = ui.data(|d| d.get_temp::<SubjectChoice>(key)).unwrap_or_default();
    let people = &settings.portrait.people;
    let group_of = |point: &[u16; 2]| people.iter().find(|p| p.point == *point).map_or("", |p| p.group.as_str());
    padded(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut choice, SubjectChoice::All, crate::i18n::tr("Everyone"));
            for &(tag, label) in GROUPS {
                if points.iter().any(|p| group_of(p) == tag) {
                    ui.selectable_value(&mut choice, SubjectChoice::Group(tag), crate::i18n::tr(label));
                }
            }
            if points.is_empty() && crate::widgets::text_button(ui, "portraitFindPeople", "Find people", false).clicked() {
                app.ui.portrait_scan = Some(id);
                let _ = app.run("view.detail", json!({}));
            }
            for (index, &point) in points.iter().enumerate() {
                ui.selectable_value(&mut choice, SubjectChoice::Person(point), crate::i18n::tr_format!("Person {n}", n = index + 1))
                    .on_hover_text(crate::i18n::tr("Faces are numbered from left to right."));
            }
        });
        if let SubjectChoice::Person(point) = choice {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Subject group"));
                let current = group_of(&point);
                let label = GROUPS.iter().find(|(k, _)| *k == current).map_or("Unassigned", |(_, v)| *v);
                egui::ComboBox::from_id_salt(("portraitAssign", id)).selected_text(crate::i18n::tr(label)).show_ui(ui, |ui| {
                    for &(tag, title) in std::iter::once(&("", "Unassigned")).chain(GROUPS.iter()) {
                        if ui.selectable_label(current == tag, crate::i18n::tr(title)).clicked() && tag != current {
                            let _ = app.run("develop.portraitSubject", json!({"points":[point],"group":tag}));
                        }
                    }
                });
            });
        }
    });
    let targets = match choice {
        SubjectChoice::All => Vec::new(),
        SubjectChoice::Person(p) => vec![p],
        SubjectChoice::Group(g) => points.iter().copied().filter(|p| group_of(p) == g).collect(),
    };
    if targets.is_empty() {
        choice = SubjectChoice::All;
    }
    ui.data_mut(|d| d.insert_temp(key, choice));
    targets
}

fn write_values(app: &mut LightcraftApp, id: PhotoId, targets: &[[u16; 2]], values: Map<String, Value>) {
    if targets.is_empty() {
        let _ = app.run("develop.set", json!({"ids":[id.0],"values":values}));
    } else {
        let _ = app.run("develop.portraitSubject", json!({"points":targets,"values":values}));
    }
}

fn subject_slider(app: &mut LightcraftApp, ui: &mut egui::Ui, settings: &DevelopSettings, field: &str, targets: &[[u16; 2]]) {
    if targets.is_empty() {
        control(app, ui, settings, field, true);
        return;
    }
    let Some(spec) = controls::find(field) else { return };
    let value = controls::get(settings, field).unwrap_or(spec.default);
    let out = crate::widgets::slider_salted(ui, spec, value, true, None, egui::Id::unique((app.session.active(), targets)));
    apply_slider_out(app, spec, out, |app, v| app.run("develop.portraitSubject", json!({"points":targets,"values":{(field):v}})));
}

/// Swatches apply editable colour settings to the selected subjects in one history step.
fn skin_tones(app: &mut LightcraftApp, ui: &mut egui::Ui, id: PhotoId, settings: &DevelopSettings, targets: &[[u16; 2]]) {
    const TONES: &[(&str, [u8; 3], [f64; 3])] = &[
        ("Original skin tone", [95, 91, 89], [0., 0., 0.]),
        ("Cool ivory", [225, 226, 232], [-25., -5., 0.]),
        ("Rose", [232, 203, 205], [-8., 9., 36.]),
        ("Peach", [233, 198, 175], [21., 4., 16.]),
        ("Honey", [197, 158, 122], [38., -10., 6.]),
        ("Warm bronze", [159, 117, 97], [31., 3., 20.]),
    ];
    let fields = ["portrait.skin_warm", "portrait.tint", "portrait.skin_rosy"];
    padded(ui, |ui| {
        ui.label(crate::i18n::tr("Skin tone swatches"));
        ui.horizontal_wrapped(|ui| {
            for &(name, color, values) in TONES {
                let selected = fields.iter().zip(values).all(|(key, v)| controls::get(settings, key) == Some(v));
                let text = crate::i18n::tr(name);
                let size = egui::vec2(24., 22.);
                let (r, response) = ui.allocate_exact_size(size, egui::Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, text));
                ui.painter().rect_filled(r.shrink(2.), 3., egui::Color32::from_rgb(color[0], color[1], color[2]));
                if selected || response.has_focus() {
                    ui.painter().rect_stroke(r, 3., egui::Stroke::new(1.5, crate::theme::Tokens::get(ui.ctx()).accent), egui::StrokeKind::Inside);
                }
                if response.on_hover_text(text).clicked() && !selected {
                    let values = fields.iter().zip(values).map(|(&key, v)| (key.to_owned(), json!(v))).collect();
                    write_values(app, id, targets, values);
                }
            }
        });
    });
}
