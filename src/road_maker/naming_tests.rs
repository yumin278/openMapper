use super::*;

fn named(json: &str) -> String {
    serde_json::from_str::<RoadSpec>(json).unwrap().layout_name()
}

#[test]
fn reference_layouts_are_named_by_their_structure() {
    let cases = [
        (include_str!("fixtures/RQ_10,5_2spur_7,5m_Bridge.road.json"), "BR_1x1_W990_GB-Mh40-M30-Lb375-Lf375-M30-Mh40-GB"),
        (include_str!("fixtures/RQ_10,5_2spur_7,5m_Sidewalk_Bridge.road.json"), "BR_1x1_W1330_GB-F200-M40-Lb375-Lf375-M40-F200-GB"),
        (include_str!("fixtures/RQ_28_Bridge.road.json"), "BR_2x2_W2800_GA-M75-M300-Lb350-Lb350-M50-C400-M50-Lf350-Lf350-M300-M75-GA"),
        (include_str!("fixtures/RQ_28_EntryExit_Both_Bridge.road.json"), "BR_3x3_W2800_GA-M25-Lb300-M50-Lb350-Lb350-M50-C400-M50-Lf350-Lf350-M50-Lf300-M25-GA"),
        (include_str!("fixtures/RQ_10,5_2spur_7,5m-Tonnel.road.json"), "TN_1x1_W980_Ms75-M40-Lb375-Lf375-M40-Ms75"),
        (include_str!("fixtures/RQ_10,5_2spur_7,5m_Sidewalk-Tonnel.road.json"), "TN_1x1_W1180_F185-Mh30-Lb375-Lf375-Mh30-F185"),
        (include_str!("fixtures/RQ_10,5_2spur_7,5m-Tonnel-END.road.json"), "TE_1x1_W980_Ms75-M40-Lb375-Lf375-M40-Ms75"),
        (include_str!("fixtures/RQ_10,5_2spur_7,5m_Sidewalk-Tonnel-END.road.json"), "TE_1x1_W1180_F185-Mh30-Lb375-Lf375-Mh30-F185"),
    ];
    for (json, expected) in cases {
        assert_eq!(named(json), expected);
    }
}

fn lane(dir: Direction, width: f32) -> Strip {
    Strip::Lane { dir, width, bus_only: false, path_offset: 0.0, track: None, trolley_wire: false }
}

fn road(strips: Vec<Strip>) -> RoadSpec {
    RoadSpec { advanced: true, left_hand: Some(false), strips, ..Default::default() }
}

#[test]
fn a_lone_tram_median_has_no_lanes_and_is_named_tram() {
    let m = Strip::Median { outer_height: None, track: Some(Track::default()), width: 5.0, raised: false, tex: PathBuf::new(), height: None, uv: None };
    assert_eq!(road(vec![m]).layout_name(), "0x0_tram_W500_Mt500");
}

#[test]
fn an_x_offset_ends_the_name_with_its_side() {
    let spec = RoadSpec { x_offset: -1.5, ..road(vec![lane(Direction::Back, 3.5), lane(Direction::Fwd, 3.5)]) };
    assert_eq!(spec.layout_name(), "1x1_W700_Lb350-Lf350_XL150");
    assert!(RoadSpec { x_offset: 0.25, ..spec }.layout_name().ends_with("_XR25"));
}

#[test]
fn one_way_roads_count_their_lanes_as_ow() {
    let name = road(vec![lane(Direction::Fwd, 3.0), lane(Direction::Fwd, 3.0)]).layout_name();
    assert_eq!(name, "OW2_W600_Lf300-Lf300");
    assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
}
