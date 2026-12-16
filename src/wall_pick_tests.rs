//! The pick mode switch (wall mode / paving mode) on the splines themselves: what a spline is met as, with the switch on
//! (as before) and off. Each test prints what it compares, before (on) and after (off).

use super::*;
use crate::road_maker::RoadSpec;

/// A spline model as `assets::load_spline` makes it from `.sli` text (no textures).
pub(crate) fn model_of(name: &str, sli: &str) -> SplineModel {
    let dir = std::env::temp_dir().join(format!("om-wall-pick-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, sli).unwrap();
    let def = Spline::load(&path).expect("the spline reads");
    let half_width = def.profiles.iter().flat_map(|p| p.points.iter()).map(|q| q.x.abs()).fold(0.0, f32::max);
    SplineModel { def, materials: Vec::new(), half_width }
}

/// The road maker's bridge `fixture` (a `.road.json` of `road_maker/fixtures`), as the road
/// maker writes its `.sli`: the model and the `.sli` text.
pub(crate) fn road_maker_bridge(name: &str, json: &str) -> (SplineModel, String) {
    let mut spec: RoadSpec = serde_json::from_str(json).unwrap();
    let dir = std::env::temp_dir().join(format!("om-wall-pick-tex-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    spec.roadway_tex = dir.join(&spec.roadway_tex);
    image::RgbImage::from_pixel(256, 256, image::Rgb([94; 3])).save(&spec.roadway_tex).unwrap();
    let sli = spec.sli(false);
    let _ = std::fs::remove_dir_all(&dir);
    (model_of(&format!("{name}.sli"), &sli), sli)
}

pub(crate) const BRIDGE: (&str, &str) = ("RQ_10,5_2spur_7,5m_Bridge", include_str!("road_maker/fixtures/RQ_10,5_2spur_7,5m_Bridge.road.json"));
pub(crate) const SIDEWALK_BRIDGE: (&str, &str) = ("RQ_10,5_2spur_7,5m_Sidewalk_Bridge", include_str!("road_maker/fixtures/RQ_10,5_2spur_7,5m_Sidewalk_Bridge.road.json"));

/// The `[heightprofile]` blocks of an `.sli` text, one line each.
fn height_profile_lines(sli: &str) -> Vec<String> {
    let lines: Vec<&str> = sli.lines().map(str::trim).collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.eq_ignore_ascii_case("[heightprofile]") {
            out.push(format!("[heightprofile] {}", lines[i + 1..(i + 5).min(lines.len())].join(" ")));
        }
    }
    out
}

fn show(what: &str, m: &SplineModel) {
    println!("--- {what}");
    println!("top() = {:.3}  (standing above {STANDING_TOP})", m.top());
    println!("height_profiles = {:?}", m.def.height_profiles.iter().map(|p| (p.x0, p.x1, p.z0, p.z1)).collect::<Vec<_>>());
    println!("deck_span = {:?}", deck_span(&m.def));
    println!("surface_span()            = {:?}", m.surface_span());
    println!("before (switch on)  pick_span(true)  = {:?}  stands = {}", m.pick_span(true), m.stands(true));
    println!("after  (switch off) pick_span(false) = {:?}  stands = {}", m.pick_span(false), m.stands(false));
}

fn near(a: (f32, f32, f32, bool), b: (f32, f32, f32, bool)) -> bool {
    (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4 && (a.2 - b.2).abs() < 1e-4 && a.3 == b.3
}

/// The road maker's bridge with its 1.1 m railing: a wall with the switch on (as before);
/// off, a road across its roadway (-4.05 to 4.05 m) at the roadway's height (0.1 m), not the
/// 0.25 m strips beside it (out to 4.45 m) nor the railing.
#[test]
fn the_road_maker_bridge_is_a_wall_switched_on_and_its_roadway_switched_off() {
    let (m, sli) = road_maker_bridge(BRIDGE.0, BRIDGE.1);
    println!("{}", height_profile_lines(&sli).join("\n"));
    show(BRIDGE.0, &m);
    assert!(m.top() > 1.0, "the railing is drawn 1.1 m up");
    assert_eq!(m.pick_span(true), m.surface_span(), "on: exactly as before");
    assert!(m.pick_span(true).3 && m.stands(true), "on: a wall");
    assert!(near(m.pick_span(false), (-4.05, 4.05, 0.1, false)), "off: the roadway, {:?}", m.pick_span(false));
    assert!(!m.stands(false));
}

/// The same with footways on the bridge (0.25 m, out to 6.15 m): off, still only the
/// roadway between them, as the road maker writes it (-4.15 to 4.15 m at 0.1 m).
#[test]
fn a_bridge_with_footways_is_met_at_its_roadway_switched_off() {
    let (m, sli) = road_maker_bridge(SIDEWALK_BRIDGE.0, SIDEWALK_BRIDGE.1);
    println!("{}", height_profile_lines(&sli).join("\n"));
    show(SIDEWALK_BRIDGE.0, &m);
    assert!(m.pick_span(true).3, "on: a wall");
    assert!(near(m.pick_span(false), (-4.15, 4.15, 0.1, false)), "off: the roadway, {:?}", m.pick_span(false));
}

/// A wall without a height profile: on, a wall; off, a road at its drawn top (3 m), widened
/// to be clickable as any thin road is.
#[test]
fn a_wall_without_a_height_profile_lies_at_its_top_switched_off() {
    let sli = "[profile]\n0\n[profilepnt]\n0.0\n0.0\n0\n0.3\n[profilepnt]\n0.0\n3.0\n1\n0.3\n";
    let m = model_of("wall.sli", sli);
    show("wall.sli (no [heightprofile])", &m);
    assert_eq!(deck_span(&m.def), None);
    assert!(near(m.pick_span(true), (-0.03, 0.03, 3.0, true)), "on: as before, {:?}", m.pick_span(true));
    assert!(near(m.pick_span(false), (-0.1, 0.1, 3.0, false)), "off: its top, {:?}", m.pick_span(false));
}

/// A road that does not stand is the same either way.
#[test]
fn a_road_is_the_same_switched_on_and_off() {
    let sli = "[profile]\n0\n[profilepnt]\n-3.5\n0.0\n0\n0.3\n[profilepnt]\n3.5\n0.0\n1\n0.3\n[heightprofile]\n-3.5\n3.5\n0.0\n0.0\n";
    let m = model_of("road.sli", sli);
    show("road.sli", &m);
    assert_eq!(m.pick_span(true), (-3.5, 3.5, 0.0, false));
    assert_eq!(m.pick_span(false), m.pick_span(true));
}

/// The lowest stretch, when the lowest entry slopes: the entries that reach the lowest height.
#[test]
fn a_sloping_lowest_entry_gives_its_own_stretch() {
    let mut def = Spline::default();
    def.height_profiles.push(omsi_scenery::sli::HeightProfile { x0: -3.0, x1: 0.0, z0: 1.2, z1: 0.6 });
    def.height_profiles.push(omsi_scenery::sli::HeightProfile { x0: 0.0, x1: 3.0, z0: 0.6, z1: 1.2 });
    let d = deck_span(&def);
    println!("entries (-3..0, 1.2..0.6) (0..3, 0.6..1.2) -> deck_span = {d:?}");
    assert_eq!(d, Some(DeckSpan { x0: -3.0, x1: 3.0, z: 0.6 }));
}

/// The height profile's height across, as ground shaping reads it with the switch off.
#[test]
fn the_height_profile_is_read_across() {
    let (m, _) = road_maker_bridge(BRIDGE.0, BRIDGE.1);
    for x in [-4.9, -4.5, -4.2, -2.0, 0.0, 2.0, 4.2, 4.5, 4.9] {
        println!("x = {x:+.2}  height_profile_at = {:?}", height_profile_at(&m.def, x));
    }
    assert_eq!(height_profile_at(&m.def, 0.0).map(|z| (z * 1000.0).round()), Some(100.0));
    assert_eq!(height_profile_at(&m.def, 4.2).map(|z| (z * 1000.0).round()), Some(250.0));
    assert_eq!(height_profile_at(&m.def, 4.9), None, "outside the height profile: nothing");
}

/// Old settings without the switch load with it on.
#[test]
fn old_settings_load_with_walls_on() {
    let old: crate::install::SnapBar = serde_json::from_str("{\"surface\":true}").unwrap();
    println!("old status bar {{\"surface\":true}} -> walls = {}", old.walls);
    assert!(old.walls);
    assert!(crate::install::SnapBar::default().walls);
    assert!(crate::editor::Editor::default().walls_stand);
}
