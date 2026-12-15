use super::*;
use crate::selection::tests::{add_spline, flat_map};

const STOP: &str = "Sceneryobjects\\Test\\stop.sco";

fn fixture(paths: &[(i32, f32, i32)], lht: bool) -> (Editor, Assets, Library) {
    let mut doc = flat_map(1);
    doc.global.left_hand_traffic = lht;
    add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 60.0, 0, 0);
    let model = crate::assets::SplineModel {
        def: omsi_scenery::Spline {
            paths: paths.iter().map(|&(kind, x, direction)| omsi_scenery::PathDef {
                kind, start: [x, 0.0, 0.0], width: 3.0, direction, ..Default::default()
            }).collect(),
            ..Default::default()
        },
        materials: Vec::new(),
        half_width: 12.0,
    };
    let mut assets = Assets::new(std::env::temp_dir().join("openmapper-no-omsi"), std::env::temp_dir().join("openmapper-no-content"));
    assets.splines.insert("splines\\road.sli".into(), crate::assets::Slot::Ready(std::sync::Arc::new(model)));
    let mut lib = crate::library::roads_for_tests(&[(STOP, 0.0)]);
    lib.assets[0].kind = crate::library::Kind::Object;
    lib.assets[0].is_bus_stop = true;
    lib.assets[0].category = crate::library::Category::Stops;
    lib.reindex_for_tests();
    let mut ed = Editor::default();
    ed.open(doc);
    ed.set_tool(Tool::Logic);
    ed.set_logic(LogicMode::Stops);
    ed.object_type = Some(STOP.into());
    ed.align_to_road = true;
    ed.align_reach = 25.0;
    ed.stop_both_sides = true;
    ed.cursor = Some(DVec3::new(100.2, 130.0, 0.0));
    (ed, assets, lib)
}

fn assert_xy(pos: DVec3, x: f64, y: f64) {
    assert!((pos.x - x).abs() < 1e-6 && (pos.y - y).abs() < 1e-6,
        "position={pos:?}, expected=({x}, {y})");
}

#[test]
fn stop_alignment_filters_main_and_opposite_paths_before_distance() {
    // The car is closest to the pointer, and its reverse is closer to the rail
    // than the opposite rail is. Neither may win in Rail mode.
    let paths = [(0, 0.0, 0), (0, 3.0, 1), (2, 5.0, 0), (2, 10.0, 1), (1, 4.0, 0)];
    for lht in [false, true] {
        let (mut ed, mut assets, lib) = fixture(&paths, lht);
        let side = if lht { -1.0 } else { 1.0 };
        assert_eq!(ed.stop_snap_kind, StopSnapKind::Car);
        ed.plan_object(&mut assets, &lib);
        let car = ed.ghost_pos.unwrap();
        let car_twin = ed.stop_twin.unwrap();
        assert_xy(car.0, 100.0 + side * 0.5, 130.0);
        assert_xy(car_twin.0, 103.0 - side * 0.5, 130.0);
        assert_eq!(car.1, 0.0);
        assert_eq!(car_twin.1, 180.0);
        ed.set_stop_snap_kind(StopSnapKind::Rail);
        ed.plan_object(&mut assets, &lib);
        let rail = ed.ghost_pos.unwrap();
        let rail_twin = ed.stop_twin.unwrap();
        println!("paths={paths:?}, lht={lht}, cursor={:?}, legacy_offset=3.2, new_offset={}, car={car:?}, car_twin={car_twin:?}, rail={rail:?}, rail_twin={rail_twin:?}", ed.cursor, ed.stop_lateral_offset);
        assert_eq!(ed.stop_hover_lane.as_ref().unwrap().kind, 2);
        assert_xy(rail.0, 105.0 + side * 0.5, 130.0);
        assert_xy(rail_twin.0, 110.0 - side * 0.5, 130.0);
        assert_eq!(rail.1, 0.0);
        assert_eq!(rail_twin.1, 180.0);
        ed.stop_lateral_offset = 2.0;
        ed.plan_object(&mut assets, &lib);
        let placed = ed.ghost_pos.unwrap();
        ed.place_object(&lib, false).expect("place stop and twin");
        let objects = &ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.objects;
        println!("placed_preview={placed:?}, written_objects={:?}, reset_offset={}", objects.iter().map(|o| (o.id, o.pos, o.rot, &o.extra)).collect::<Vec<_>>(), ed.stop_lateral_offset);
        assert_eq!(objects.len(), 2);
        assert!((objects[0].pos[0] - (105.0 + side * 2.0)).abs() < 1e-6);
        assert!((objects[1].pos[0] - (110.0 - side * 0.5)).abs() < 1e-6);
        assert_eq!(ed.stop_lateral_offset, 0.5);
    }
}

#[test]
fn stop_alignment_switch_discards_alt_lock_and_rail_never_falls_back() {
    let paths = [(0, 0.0, 0), (0, 3.0, 1)];
    let (mut ed, mut assets, lib) = fixture(&paths, false);
    ed.plan_object(&mut assets, &lib);
    let old = ed.ghost_pos;
    ed.stop_lateral_key(true);
    assert!(ed.stop_lateral.is_some());
    ed.stop_lateral_offset = 4.0;
    ed.stop_lateral_key(false);
    ed.set_stop_snap_kind(StopSnapKind::Rail);
    assert!(ed.stop_lateral.is_none() && ed.stop_hover_lane.is_none());
    assert!(ed.ghost_pos.is_none() && ed.stop_twin.is_none());
    assert_eq!(ed.stop_lateral_offset, 0.5);
    ed.plan_object(&mut assets, &lib);
    let free = ed.ghost_pos.unwrap();
    println!("paths={paths:?}, cursor={:?}, car_preview={old:?}, missing_rail_preview={free:?}, guide={:?}, twin={:?}", ed.cursor, ed.align_guide, ed.stop_twin);
    assert_xy(free.0, 100.2, 130.0);
    assert!(ed.align_guide.is_none() && ed.stop_twin.is_none());
    ed.stop_lateral_key(true);
    assert!(ed.stop_lateral.is_none());
    ed.set_stop_snap_kind(StopSnapKind::Car);
    ed.plan_object(&mut assets, &lib);
    assert_eq!(ed.ghost_pos, old);
}

#[test]
fn stop_alignment_rail_shift_and_disabled_alignment_are_free() {
    let paths = [(2, 5.0, 0), (2, 10.0, 1)];
    let (mut ed, mut assets, lib) = fixture(&paths, false);
    ed.set_stop_snap_kind(StopSnapKind::Rail);
    ed.plan_object(&mut assets, &lib);
    let aligned = ed.ghost_pos.unwrap();
    ed.shift_held = true;
    ed.plan_object(&mut assets, &lib);
    let shifted = ed.ghost_pos.unwrap();
    assert_xy(shifted.0, 100.2, 130.0);
    assert!(ed.stop_twin.is_none());
    ed.shift_held = false;
    ed.align_to_road = false;
    ed.plan_object(&mut assets, &lib);
    let disabled = ed.ghost_pos.unwrap();
    println!("paths={paths:?}, cursor={:?}, aligned={aligned:?}, Shift={shifted:?}, disabled={disabled:?}", ed.cursor);
    assert_xy(aligned.0, 105.5, 130.0);
    assert_eq!(shifted, disabled);
    assert!(ed.stop_twin.is_none());
}
