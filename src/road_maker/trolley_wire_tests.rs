use super::*;
use serde_json::json;

fn mark_lane(spec: &mut RoadSpec, index: usize, enabled: bool) {
    let Strip::Lane { trolley_wire, .. } = &mut spec.strips[index] else {
        panic!("expected lane at {index}");
    };
    *trolley_wire = enabled;
}

fn fixture(tag: &str) -> (PathBuf, RoadSpec) {
    let root = std::env::temp_dir().join(format!("om-trolley-wire-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let texture = root.join("asphalt.png");
    image::RgbImage::from_pixel(2, 2, image::Rgb([80; 3])).save(&texture).unwrap();
    // The existing Quiet street preset, also exercised by compat_tests.
    let (_, mut road) = presets_with_roadway_texture(Some(&texture)).remove(0);
    road.name = "Quiet street".into();
    (root, road.normalised(false))
}

#[test]
fn trolley_wire_lane_json_round_trip() {
    let old = r#"{"Lane":{"dir":"Fwd","width":3.5,"bus_only":false}}"#;
    let mut lane: Strip = serde_json::from_str(old).unwrap();
    println!("Old JSON: {old}\nDecoded: {lane:#?}");
    assert!(matches!(lane, Strip::Lane { trolley_wire: false, .. }));
    assert_eq!(serde_json::to_string(&lane).unwrap(), old);
    if let Strip::Lane { trolley_wire, .. } = &mut lane { *trolley_wire = true; }
    let marked = serde_json::to_string(&lane).unwrap();
    println!("Marked JSON: {marked}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&marked).unwrap()["Lane"]["trolley_wire"], true);
    let round_trip: Strip = serde_json::from_str(&marked).unwrap();
    println!("Round trip: {round_trip:#?}");
    assert_eq!(round_trip, lane);
    assert!(matches!(round_trip, Strip::Lane { trolley_wire: true, .. }));
    let explicit_false = r#"{"Lane":{"dir":"Fwd","width":3.5,"bus_only":false,"trolley_wire":false}}"#;
    assert_eq!(serde_json::to_string(&serde_json::from_str::<Strip>(explicit_false).unwrap()).unwrap(), old);
}

#[test]
fn trolley_wire_old_road_json_stays_byte_identical() {
    let (root, road) = fixture("old-json");
    let sli = root.join("Quiet_street.sli");
    let sidecar = sli.with_extension("road.json");
    // Freeze the old writer's complete sidecar for the Quiet street preset, with
    // the fixture's temporary texture path. No new serializer is used to make the
    // baseline; the old field set and order are explicit, including the projection.
    let old = json!({
        "strips": [
            {"Footway":{"width":2.0_f32,"tex":""}},
            {"Lane":{"dir":"Back","width":3.0_f32,"bus_only":false}},
            {"Lane":{"dir":"Fwd","width":3.0_f32,"bus_only":false}},
            {"Footway":{"width":2.0_f32,"tex":""}}
        ],
        "bus_paths": [], "bay_paths": [],
        "left_hand": false, "name": "Quiet street",
        "lanes_fwd": 1, "lanes_back": 1, "lane_width": 3.0_f32,
        "median": 0.0_f32, "median_raised": false,
        "footway": 2.0_f32, "footway_right": 2.0_f32,
        "kerb": 0.15_f32, "pocket": 0.0_f32,
        "roadway_tex": road.roadway_tex, "footway_tex": "",
        "footway_right_tex": "", "median_tex": "",
        "marked": false, "markings": []
    });
    let before = serde_json::to_vec_pretty(&old).unwrap();
    std::fs::write(&sidecar, &before).unwrap();
    let mut loaded = RoadSpec::of_with_traffic(&sli, false).unwrap();
    assert!(loaded.strips.iter().all(|s| !matches!(s, Strip::Lane { trolley_wire: true, .. })));
    loaded.write_normalised(&sli).unwrap();
    let after = std::fs::read(&sidecar).unwrap();
    println!("Old sidecar:\n{}\nResaved sidecar:\n{}", String::from_utf8_lossy(&before), String::from_utf8_lossy(&after));
    assert_eq!(before, after);
    mark_lane(&mut loaded, 1, true);
    loaded.write_normalised(&sli).unwrap();
    let marked = std::fs::read_to_string(&sidecar).unwrap();
    println!("Marked sidecar:\n{marked}");
    let reopened = RoadSpec::of(&sli).unwrap();
    assert_eq!(reopened.strips, loaded.strips);
    assert!(matches!(reopened.strips[1], Strip::Lane { trolley_wire: true, .. }));
    assert!(!root.join("Quiet_street_wire.sli").exists());
    mark_lane(&mut loaded, 1, false);
    loaded.write_normalised(&sli).unwrap();
    assert_eq!(std::fs::read(&sidecar).unwrap(), before);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn trolley_wire_does_not_change_sli_or_name() {
    let (root, road) = fixture("sli");
    for left_hand in [false, true] {
        for advanced in [false, true] {
            let mut plain = road.clone();
            plain.rebuild_strips(left_hand);
            plain.advanced = advanced;
            let mut marked = plain.clone();
            mark_lane(&mut marked, 1, true);
            let before = plain.emit_sli(left_hand);
            let after = marked.emit_sli(left_hand);
            println!("left_hand={left_hand}, advanced={advanced}\nBefore:\n{before}\nAfter:\n{after}\nNames: {} / {}", plain.layout_name(), marked.layout_name());
            assert!(!before.is_empty());
            assert_eq!(before, after);
            assert_eq!(plain.layout_name(), marked.layout_name());
            assert_eq!(plain.sli(left_hand), marked.sli(left_hand));
            assert_eq!(plain.wire_sli(), marked.wire_sli());
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn trolley_wire_stays_with_lane_through_traffic_normalisation_and_reordering() {
    for left_hand in [false, true] {
        let mut road = RoadSpec::default().normalised(left_hand);
        mark_lane(&mut road, 1, true);
        let before = road.strips.clone();
        let mut normalised = road.normalised(!left_hand);
        println!("left_hand={left_hand}\nBefore: {before:#?}\nNormalised: {:#?}", normalised.strips);
        assert_eq!(normalised.left_hand, Some(left_hand));
        assert_eq!(normalised.strips, before);
        // The strip panel moves complete Strip values, not individual fields.
        normalised.strips.swap(1, 2);
        println!("Reordered: {:#?}", normalised.strips);
        assert_eq!(normalised.strips[2], before[1]);
        assert_eq!(normalised.strips[1], before[2]);
        normalised.strips.reverse();
        println!("Reversed: {:#?}", normalised.strips);
        assert_eq!(normalised.strips[1], before[1]);
        assert_eq!(normalised.strips[2], before[2]);
    }
}
