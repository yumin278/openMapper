//! The pick mode switch (wall mode / paving mode) in the editor: a click, the Surface snap, the heights a road is laid at
//! over a surface and ground shaping, on the road maker's bridge with its 1.1 m railing. Each
//! test prints what it meets with the switch on (before) and off (after).

use glam::{DVec2, DVec3};

use super::helpers::cover_z;
use super::*;
use crate::assets::Assets;
use crate::selection::tests::{add_spline, flat_map};
use crate::wall_pick::tests::{BRIDGE, road_maker_bridge};

/// A map with the bridge as `Splines\road.sli`: north from (100, 100), 60 m, its line `z` m
/// over the flat ground (0 m). Right of it is east.
fn bridge_map(z: f64) -> (Editor, Assets) {
    let mut doc = flat_map(1);
    add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 60.0, 0, 0);
    doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[0].pos[2] = z;
    let mut ed = Editor::default();
    ed.open(doc);
    ed.set_tool(Tool::Select);
    let mut assets = Assets::new(std::env::temp_dir().join("openmapper-no-omsi"), std::env::temp_dir().join("openmapper-no-content"));
    let (bridge, _) = road_maker_bridge(BRIDGE.0, BRIDGE.1);
    assets.splines.insert("splines\\road.sli".into(), crate::assets::Slot::Ready(std::sync::Arc::new(bridge)));
    (ed, assets)
}

/// Aimed at the point `lat` m east of the bridge's line halfway along, at the roadway's
/// height (5.1 m), from the west and 45° above it, as a camera looks at a road.
fn aim_at(lat: f64) -> (DVec3, DVec3, DVec3) {
    let at = DVec3::new(100.0 + lat, 130.0, 5.1);
    let from = at + DVec3::new(-20.0, 0.0, 20.0);
    (from, (at - from).normalize(), DVec3::new(100.0 + lat + 5.1, 130.0, 0.0))
}

/// A click on the bridge's roadway, aimed as a camera aims: on, the bridge is a wall
/// standing on its line, met only where the aim crosses the line under 1.15 m over it, so a
/// click on the roadway a metre or more from its line meets nothing (as before); off, the roadway is picked, at 0.1 m over
/// the line. Beside the roadway (4.4 m out, the 0.25 m strip and the railing): nothing either
/// way, only the lowest stretch is the road.
#[test]
fn a_click_on_the_bridge_roadway_picks_it_only_switched_off() {
    let (mut ed, mut assets) = bridge_map(5.0);
    for lat in [2.0, 0.5, -3.9, 4.4] {
        let (o, d, g) = aim_at(lat);
        ed.walls_stand = true;
        let on = (ed.pick(&mut assets, o, d, Some(g)), ed.surface_hit(&mut assets, o, d, Some(g)));
        ed.walls_stand = false;
        let off = (ed.pick(&mut assets, o, d, Some(g)), ed.surface_hit(&mut assets, o, d, Some(g)));
        println!("aim at {lat:+.2} m: before (on) pick {:?} surface {:?} | after (off) pick {:?} surface {:?}", on.0, on.1, off.0, off.1);
        if lat.abs() < 4.0 {
            // (on, as before: only an aim crossing the line under 1.15 m over it meets the
            // wall's face there, so near the line only; the Surface snap passes it by)
            let near_line = lat.abs() < 1.05;
            assert_eq!(on, (near_line.then_some(Sel::Spline((0, 0), 1)), None), "on: as before");
            assert_eq!(off.0, Some(Sel::Spline((0, 0), 1)), "off: the roadway is picked");
            let p = off.1.expect("off: the surface under the aim");
            // (at the roadway's height; within a metre of its edge the Surface snap takes the
            // edge itself, -4.05 m, where a kerb is laid)
            assert!((p.z - 5.1).abs() < 1e-3, "at the roadway's height, {p:?}");
            let x = if lat.abs() > 4.05 - 1.0 { 4.05 * lat.signum() } else { lat };
            assert!((p.x - (100.0 + x)).abs() < 1e-3 && (p.y - 130.0).abs() < 1e-3, "{p:?}");
        } else {
            assert_eq!(on.0, None);
            assert_eq!(off.0, None, "the strip and the railing are not the road");
        }
    }
}

/// A click at the railing, nearly level with it: on, the wall's face on the line is met (as
/// before); off, the aim passes over the roadway and meets nothing.
#[test]
fn a_level_click_meets_the_wall_only_switched_on() {
    let (mut ed, mut assets) = bridge_map(5.0);
    let o = DVec3::new(80.0, 130.0, 5.6);
    let d = DVec3::new(1.0, 0.0, -0.01).normalize();
    ed.walls_stand = true;
    let on = ed.pick(&mut assets, o, d, None);
    ed.walls_stand = false;
    let off = ed.pick(&mut assets, o, d, None);
    println!("from the west, 0.4 m over the line where it crosses it: before (on) {on:?} | after (off) {off:?}");
    assert_eq!(on, Some(Sel::Spline((0, 0), 1)));
    assert_eq!(off, None);
}

/// The height a road drawn with Surface on is laid at over the bridge (`cover_z`): on, the
/// ground under it (the bridge passed by, as before); off, the roadway.
#[test]
fn a_road_laid_over_the_bridge_takes_its_roadway_switched_off() {
    let (ed, mut assets) = bridge_map(5.0);
    let doc = ed.doc.as_ref().unwrap();
    for lat in [0.0, 3.0, 4.4, 6.0] {
        let p = DVec2::new(100.0 + lat, 130.0);
        let on = cover_z(doc, &mut assets, false, true, p);
        let off = cover_z(doc, &mut assets, false, false, p);
        println!("cover_z at {lat:+.2} m: before (on) {on:.3} | after (off) {off:.3}");
        assert!((on - 0.0).abs() < 1e-6, "on: the ground");
        let want = if lat <= 4.05 + 0.6 { 5.1 } else { 0.0 };
        assert!((off - want).abs() < 1e-6, "off: {want} (the roadway and the reach beside its edge)");
    }
}

/// Ground shaping under the bridge 0.5 m over the ground: on, the bridge is a wall and the
/// ground is left alone (as before); off, the ground is raised under it to the height
/// profile, 5 cm under its surface.
#[test]
fn ground_shaping_takes_the_bridge_switched_off() {
    let set = crate::ed_ground::FormSettings { bed_top: 0.64, bed_half: 1.7, blend: 4.0, limit: 2.0, layer: None, paint_extra: 0.3, dry_run: true, region: None };
    let (mut ed, mut assets) = bridge_map(0.5);
    ed.walls_stand = true;
    let on = ed.form_ground(&mut assets, &set);
    ed.walls_stand = false;
    let off = ed.form_ground(&mut assets, &set);
    println!("before (on):  samples {} raised {} lowered {} max_raise {:.3} max_lower {:.3}", on.samples, on.raised, on.lowered, on.max_raise, on.max_lower);
    println!("after  (off): samples {} raised {} lowered {} max_raise {:.3} max_lower {:.3}", off.samples, off.raised, off.lowered, off.max_raise, off.max_lower);
    assert_eq!(on.samples, 0, "on: the wall shapes nothing");
    assert!(off.raised > 0, "off: the ground is raised under the bridge");
    // (the roadway 0.5 + 0.1 - 0.05; the footway strips by the railing 0.5 + 0.25 - 0.05;
    // the railing's slope up to 1.1 m counts too, as the height profile has it)
    assert!(off.max_raise > 0.54 && off.max_raise < 1.6, "{}", off.max_raise);
}
