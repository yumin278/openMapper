use super::*;

const SEEBURGER: &str = include_str!("../../../tests/fixtures/sli-marcel/str_2spur_11m_SeeburgerStr1.sli");

fn parse(text: &str) -> Spline {
    Spline::parse(&omsi_cfg::CfgFile::from_str("test.sli", text))
}
fn close(a: f32, b: f32) {
    assert!((a - b).abs() <= 0.001, "actual {a:.6}, expected {b:.6}");
}
fn fixture_spec() -> RoadSpec {
    infer(&parse(SEEBURGER), "Seeburger".into(), false).unwrap()
}

#[test]
fn road_maker_full_section_seeburger_blocks() {
    let spec = fixture_spec();
    println!("Full section: {:#?}", spec.strips);
    assert_eq!(spec.strips.len(), 6);
    assert!(spec.strips.iter().all(|s| !matches!(s, Strip::Lane { trolley_wire: true, .. })));
    for (i, (strip, width)) in spec.strips.iter().zip([5.0, 1.858, 3.642, 3.642, 1.858, 5.0]).enumerate() {
        close(strip.width(), width);
        match (i, strip) {
            (0 | 5, Strip::Footway { height: Some(h), path: true, path_offset, .. }) => {
                close(*h, 0.25);
                close(*path_offset, if i == 0 { 0.194 } else { -0.194 });
            }
            (1 | 4, Strip::Median { raised: false, height: None, .. }) => {}
            (2, Strip::Lane { dir: Direction::Back, path_offset, .. }) => close(*path_offset, 0.182),
            (3, Strip::Lane { dir: Direction::Fwd, path_offset, .. }) => close(*path_offset, -0.182),
            _ => panic!("unexpected strip {i}: {strip:?}"),
        }
    }
}

fn save_fixture(tag: &str, spec: &mut RoadSpec) -> (PathBuf, Spline) {
    let root = std::env::temp_dir().join(format!("om-full-section-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let asphalt = root.join("str_asphdrk.bmp");
    let side = root.join("str_side1.bmp");
    std::fs::write(&asphalt, []).unwrap();
    std::fs::write(&side, []).unwrap();
    spec.roadway_tex = asphalt;
    spec.footway_tex = side;
    let rel = spec.write(&root).unwrap();
    let path = crate::doc::safe::own_path(&root, &rel);
    (root, Spline::load(&path).unwrap())
}

#[test]
fn road_maker_full_section_seeburger_save() {
    let mut spec = fixture_spec();
    let (root, out) = save_fixture("save", &mut spec);
    let lanes: Vec<_> = out.paths.iter().filter(|p| p.kind == 0).collect();
    let foots: Vec<_> = out.paths.iter().filter(|p| p.kind == 1).collect();
    assert_eq!(lanes.len(), 2);
    assert_eq!(foots.len(), 2);
    for (p, x) in lanes.iter().zip([-1.639, 1.639]) { close(p.start[0], x); close(p.width, 3.278); }
    for (p, x) in foots.iter().zip([-7.806, 7.806]) { close(p.start[0], x); }
    close(spec.total_width(), 21.0);
    // The two shoulders and two traffic lanes have the same continuous asphalt.
    // Export one profile spanning the full carriageway, not four strip faces:
    // the junction generator must see the actual kerb-to-kerb width.
    let road: Vec<_> = out.profiles.iter().filter(|p| p.points.iter().all(|q| (q.z - 0.1).abs() <= 0.001)).collect();
    assert_eq!(road.len(), 1, "the carriageway should be a single profile");
    assert_eq!(road[0].points.len(), 2);
    close(road[0].points[0].x, -5.5);
    close(road[0].points[1].x, 5.5);
    close(road[0].points[0].u, 0.0);
    close(road[0].points[1].u, 1.0);
    assert_eq!(out.profiles.len(), 5, "two sidewalks, two kerbs, one carriageway");
    for x in [-5.5_f32, 5.5] {
        assert!(out.profiles.iter().flat_map(|p| p.points.windows(2)).any(|p| (p[0].x - x).abs() <= 0.001 && (p[1].x - x).abs() <= 0.001 && (p[0].z.min(p[1].z) - 0.10).abs() <= 0.001 && (p[0].z.max(p[1].z) - 0.25).abs() <= 0.001), "missing kerb at {x}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn road_maker_full_section_round_trip_is_stable() {
    let mut first = fixture_spec();
    let (root1, out1) = save_fixture("round1", &mut first);
    let mut second = infer(&out1, "Roundtrip".into(), false).unwrap();
    let (root2, out2) = save_fixture("round2", &mut second);
    assert_eq!(out1.paths.len(), 4);
    assert_eq!(out1.paths.len(), out2.paths.len());
    for (a,b) in out1.paths.iter().zip(&out2.paths) {
        assert_eq!((a.kind, a.direction), (b.kind, b.direction));
        close(a.start[0], b.start[0]); close(a.width, b.width);
    }
    std::fs::remove_dir_all(root1).unwrap();
    std::fs::remove_dir_all(root2).unwrap();
}

fn surface(lo: f32, hi: f32, h: f32) -> String {
    format!("[heightprofile]\n{lo}\n{hi}\n{h}\n{h}\n[profile]\n0\n[profilepnt]\n{lo}\n{h}\n0\n1\n[profilepnt]\n{hi}\n{h}\n1\n1\n")
}
fn path(kind: i32, x: f32, h: f32, width: f32, dir: i32) -> String {
    format!("[path]\n{kind}\n{x}\n{h}\n{width}\n{dir}\n")
}

#[test]
fn road_maker_full_section_multiple_median_heights() {
    let mut input = "[texture]\nasphalt.bmp\n".to_string();
    for (a,b,h) in [(-6.,-2.,0.1),(-2.,-1.5,0.2),(-1.5,1.5,0.3),(1.5,2.,0.2),(2.,6.,0.1)] { input += &surface(a,b,h); }
    input += &path(0,-4.,0.1,3.6,1);
    input += &path(0,4.,0.1,3.6,0);
    let spec = infer(&parse(&input), "Median".into(), false).unwrap();
    let heights: Vec<_> = spec.strips.iter().filter_map(|s| if let Strip::Median { height: Some(h), .. } = s { Some(*h) } else { None }).collect();
    assert_eq!(heights, vec![0.2, 0.3, 0.2]);
}

#[test]
fn road_maker_full_section_directions_can_alternate() {
    let mut input = "[texture]\nasphalt.bmp\n".to_string() + &surface(-8.,8.,0.1);
    for (x,d) in [(-6.,0),(-2.,1),(2.,1),(6.,0)] { input += &path(0,x,0.1,3.6,d); }
    let spec = infer(&parse(&input), "Directions".into(), false).unwrap();
    let directions: Vec<_> = spec.strips.iter().filter_map(|s| if let Strip::Lane { dir, .. } = s { Some(*dir) } else { None }).collect();
    assert_eq!(directions, vec![Direction::Fwd, Direction::Back, Direction::Back, Direction::Fwd]);
}

#[test]
fn road_maker_full_section_unsupported_path_reports_kind_and_x() {
    let input = "[texture]\nasphalt.bmp\n".to_string() + &surface(-4.,4.,0.1) + &path(0,0.,0.1,3.,0) + &path(2,1.25,0.1,1.,0);
    let message = infer(&parse(&input), "Track".into(), false).unwrap_err().to_string();
    assert!(message.contains("2") && message.contains("1.25"), "{message}");
}


#[test]
fn road_maker_full_section_altonaer1_keeps_both_sidewalks() {
    let source = parse(include_str!("../../../tests/fixtures/sli-marcel/str_2spur_8m_altonaer1.sli"));
    let mut spec = infer_section(&source, "Altonaer1".into(), false, |name| Some(PathBuf::from(name))).unwrap().0;
    assert_eq!(spec.strips.len(), 4);
    close(spec.total_width(), 14.0);
    for (i, strip) in spec.strips.iter().enumerate() {
        match (i, strip) {
            (0 | 3, Strip::Footway { width, tex, path: true, height: Some(h), path_offset, .. }) => {
                close(*width, 3.0);
                close(*h, 0.25);
                close(*path_offset, if i == 0 { 0.116 } else { -0.116 });
                assert_eq!(tex, &PathBuf::from("str_side1.bmp"));
            }
            (1, Strip::Lane { dir: Direction::Back, width, path_offset, .. })
            | (2, Strip::Lane { dir: Direction::Fwd, width, path_offset, .. }) => {
                close(*width, 4.0);
                close(*path_offset, 0.0);
            }
            _ => panic!("unexpected strip {i}: {strip:?}"),
        }
    }
    assert_eq!(spec.source_height_profile.len(), 3);
    close(spec.source_height_profile[0].x0, -7.0);
    close(spec.source_height_profile[2].x1, 7.0);
    let (root, out) = save_fixture("altonaer1", &mut spec);
    assert_eq!(out.paths.len(), 4);
    for (p, x) in out.paths.iter().zip([-5.384, -2.0, 2.0, 5.384]) {
        close(p.start[0], x);
    }
    assert_eq!(out.paths.iter().filter(|p| p.kind == 1).count(), 2);
    assert!(out.textures.iter().any(|t| t.file.eq_ignore_ascii_case("str_side1.bmp")));
    std::fs::remove_dir_all(root).unwrap();
}
