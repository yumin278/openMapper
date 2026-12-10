//! Tram tracks: rails, paths and the matching overhead wire, against `rail_ks.sli`.

use super::*;

/// `rail_ks.sli` by Jonpol, as it reads in openOMSI. Test data only.
const RAIL_KS: &str = r#"
profile railroad.bmp: (-2, 0 | u 2.06, v 0.33) -> (-1.8, 0.01 | u 2, v 0.33) -> (-1.275, 0.01 | u 1.87, v 0.33) -> (-0.963, 0.072 | u 1.78, v 0.33) -> (-0.548, 0.072 | u 1.665, v 0.33) -> (-0.312, 0.01 | u 1.6, v 0.33) -> (0.312, 0.01 | u 1.4, v 0.33) -> (0.548, 0.072 | u 1.335, v 0.33) -> (0.963, 0.072 | u 1.22, v 0.33) -> (1.275, 0.01 | u 1.13, v 0.33) -> (1.8, 0.01 | u 1, v 0.33) -> (2, 0 | u 0.94, v 0.33)
profile rels.bmp: (-0.815, 0.072 | u 1, v 1.5) -> (-0.762, 0.086 | u 0.85, v 1.5) -> (-0.762, 0.17 | u 0.7, v 1.5) -> (-0.788, 0.184 | u 0.6, v 1.5) -> (-0.788, 0.217 | u 0.55, v 1.5) -> (-0.779, 0.226 | u 0.525, v 1.5) -> (-0.727, 0.226 | u 0.5, v 1.5) -> (-0.718, 0.217 | u 0.45, v 1.5) -> (-0.718, 0.184 | u 0.4, v 1.5) -> (-0.744, 0.17 | u 0.3, v 1.5) -> (-0.744, 0.086 | u 0.15, v 1.5) -> (-0.69, 0.072 | u 0, v 1.5)
profile rels.bmp: (0.69, 0.072 | u 0, v 1.5) -> (0.744, 0.086 | u 0.15, v 1.5) -> (0.744, 0.17 | u 0.3, v 1.5) -> (0.718, 0.184 | u 0.4, v 1.5) -> (0.718, 0.217 | u 0.45, v 1.5) -> (0.727, 0.226 | u 0.5, v 1.5) -> (0.779, 0.226 | u 0.525, v 1.5) -> (0.788, 0.217 | u 0.55, v 1.5) -> (0.788, 0.184 | u 0.6, v 1.5) -> (0.762, 0.17 | u 0.7, v 1.5) -> (0.762, 0.086 | u 0.85, v 1.5) -> (0.815, 0.072 | u 1, v 1.5)
profile ks.bmp: (0.01, 6.716 | u 1, v 1) -> (-0.01, 6.716 | u 1, v 1) -> (-0.01, 6.736 | u 1, v 1) -> (0.01, 6.736 | u 1, v 1) -> (0.01, 6.716 | u 1, v 1)
profile ks.bmp: (0.01, 8.716 | u 1, v 1) -> (-0.01, 8.716 | u 1, v 1) -> (-0.01, 8.736 | u 1, v 1) -> (0.01, 8.736 | u 1, v 1) -> (0.01, 8.716 | u 1, v 1)
path kind 2, x 0, z 0.216, width 0, dir 2
"#;

type Pt = [f32; 4];
type Chain = (String, Vec<Pt>);

struct Parsed {
    chains: Vec<Chain>,
    /// kind, x, z, width, direction
    paths: Vec<(u8, f32, f32, f32, u8)>,
}

fn numbers(s: &str) -> Vec<f32> {
    s.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '|'))
        .filter_map(|s| s.parse().ok()).collect()
}

fn parse_reference() -> Parsed {
    let mut parsed = Parsed { chains: Vec::new(), paths: Vec::new() };
    for line in RAIL_KS.lines() {
        if let Some((tex, points)) = line.strip_prefix("profile ").and_then(|p| p.split_once(": ")) {
            let points = points.split(" -> ").map(|p| <Pt>::try_from(numbers(p)).unwrap()).collect();
            parsed.chains.push((tex.to_string(), points));
        }
        if let Some(path) = line.strip_prefix("path ") {
            let f: Vec<f32> = path.split(", ").map(|p| p.split_once(' ').unwrap().1.parse().unwrap()).collect();
            parsed.paths.push((f[0] as u8, f[1], f[2], f[3], f[4] as u8));
        }
    }
    parsed
}

/// A written `.sli`: consecutive two point profiles that join up read back as one chain.
fn parse_sli(sli: &str) -> Parsed {
    let lines: Vec<&str> = sli.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut textures = Vec::new();
    let mut parsed = Parsed { chains: Vec::new(), paths: Vec::new() };
    let mut current: Option<(usize, Vec<Pt>)> = None;
    let flush = |parsed: &mut Parsed, current: &mut Option<(usize, Vec<Pt>)>, textures: &[String]| {
        if let Some((tex, points)) = current.take() {
            let tex = textures[tex].clone();
            match parsed.chains.last_mut() {
                Some((last_tex, chain)) if *last_tex == tex && points.len() == 2 && chain.len() >= 2
                    && chain.last() == points.first() => chain.push(points[1]),
                _ => parsed.chains.push((tex, points)),
            }
        }
    };
    for (i, line) in lines.iter().enumerate() {
        match *line {
            "[texture]" => textures.push(lines[i + 1].to_string()),
            "[profile]" => {
                flush(&mut parsed, &mut current, &textures);
                current = Some((lines[i + 1].parse().unwrap(), Vec::new()));
            }
            "[profilepnt]" => {
                let p: Pt = std::array::from_fn(|n| lines[i + n + 1].parse().unwrap());
                current.as_mut().unwrap().1.push(p);
            }
            "[path]" => {
                flush(&mut parsed, &mut current, &textures);
                let n = |k: usize| lines[i + k].parse::<f32>().unwrap();
                parsed.paths.push((n(1) as u8, n(2), n(3), n(4), n(5) as u8));
            }
            _ => {}
        }
    }
    flush(&mut parsed, &mut current, &textures);
    parsed
}

fn describe(label: &str, chains: &[Chain], paths: &[(u8, f32, f32, f32, u8)]) -> String {
    let mut out = format!("{label}\n");
    for (tex, points) in chains {
        out += &format!("  profile {tex}: {}\n", points.iter()
            .map(|p| format!("({:.4}, {:.4} | u {:.4}, v {:.4})", p[0], p[1], p[2], p[3])).collect::<Vec<_>>().join(" -> "));
    }
    for (kind, x, z, width, dir) in paths {
        out += &format!("  path kind {kind}, x {x:.4}, z {z:.4}, width {width:.4}, dir {dir}\n");
    }
    out
}

/// Points as the reference reads them, relative to its path: the same chain in `tex`.
fn relative(chain: &[Pt], (px, pz): (f32, f32)) -> Vec<Pt> {
    chain.iter().map(|p| [p[0] - px, p[1] - pz, p[2], p[3]]).collect()
}

fn assert_chain(what: &str, expected: &[Pt], actual: &[Pt], all: &str) {
    let ok = expected.len() == actual.len()
        && expected.iter().zip(actual).all(|(e, a)| {
            (e[0] - a[0]).abs() <= 0.001 && (e[1] - a[1]).abs() <= 0.001
                && (e[2] - a[2]).abs() <= 0.0005 && (e[3] - a[3]).abs() <= 0.0005
        });
    assert!(ok, "{what}\nexpected (relative to the path):\n{expected:#?}\nactual (relative to the path):\n{actual:#?}\n{all}");
}

fn lane(dir: Direction, width: f32, track: Option<Track>) -> Strip {
    Strip::Lane { dir, width, bus_only: false, path_offset: 0.0, track }
}

fn median(width: f32, height: Option<f32>, outer_height: Option<f32>, track: Option<Track>) -> Strip {
    Strip::Median { outer_height, track, width, raised: false, tex: PathBuf::new(), height, uv: None }
}

fn track() -> Option<Track> {
    Some(Track { rail_tex: "rels.bmp".into() })
}

fn spec(name: &str, strips: Vec<Strip>) -> RoadSpec {
    RoadSpec {
        name: name.into(),
        advanced: true,
        left_hand: Some(false),
        strips,
        roadway_tex: "road.bmp".into(),
        wire_tex: "ks.bmp".into(),
        ..Default::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("om-tram-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The wire file the road type wrote, read back as chains.
fn written_wire(spec: &RoadSpec, name: &str) -> (Parsed, PathBuf) {
    let content = dir(name);
    let rel = spec.write_in_maker(&content, false, None).unwrap();
    let sli = content.join(rel.replace('\\', "/"));
    let wire = sli.with_file_name(format!("{}_wire.sli", sli.file_stem().unwrap().to_string_lossy()));
    let text = String::from_utf8_lossy(&std::fs::read(&wire).unwrap()).into_owned();
    (parse_sli(&text), wire)
}

fn verify(name: &str, spec: RoadSpec, expected_z: f32) {
    let reference = parse_reference();
    let (ref_path, ref_rails) = (reference.paths[0], &reference.chains[1..3]);
    let ref_wire = &reference.chains[3..5];
    let reference_origin = (ref_path.1, ref_path.2);

    let sli = spec.sli(false);
    assert!(!sli.is_empty(), "{name}: empty sli");
    let road = parse_sli(&sli);
    let all = describe(&format!("{name}: road type"), &road.chains, &road.paths);
    let tracks: Vec<_> = road.paths.iter().filter(|p| p.0 == 2).collect();
    assert_eq!(tracks.len(), 1, "{all}");
    let path = *tracks[0];
    assert_eq!((path.3, path.4), (0.0, 2), "{all}");
    assert!((path.2 - expected_z).abs() <= 0.001, "{name}: path z {} expected {expected_z}\n{all}", path.2);
    let origin = (path.1, path.2);

    assert!(!sli.contains("ks.bmp"), "{name}: the road type draws no wire\n{all}");
    let rails: Vec<&Chain> = road.chains.iter().filter(|(t, _)| t == "rels.bmp").collect();
    assert_eq!(rails.len(), 2, "{all}");
    for (i, (rail, wanted)) in rails.iter().zip(ref_rails).enumerate() {
        let wanted_rel = relative(&wanted.1, reference_origin);
        assert_chain(&format!("{name}: rail {i}"), &wanted_rel, &relative(&rail.1, origin), &all);
    }

    let (wire, _) = written_wire(&spec, name);
    let all = describe(&format!("{name}: wire"), &wire.chains, &wire.paths);
    assert!(wire.paths.is_empty(), "{all}");
    assert_eq!(wire.chains.len(), 2, "{all}");
    for (i, (frame, wanted)) in wire.chains.iter().zip(ref_wire).enumerate() {
        assert_eq!(frame.0, "ks.bmp", "{all}");
        assert_chain(&format!("{name}: wire frame {i}"), &relative(&wanted.1, reference_origin), &relative(&frame.1, origin), &all);
    }
}

#[test]
fn a_lane_track_matches_rail_ks() {
    for width in [5.0, 2.75] {
        verify(&format!("lane-{width}"), spec(&format!("lane {width}"), vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, width, track())]), 0.10);
    }
}

#[test]
fn a_median_track_matches_rail_ks() {
    for width in [5.0, 2.75] {
        let strips = vec![lane(Direction::Back, 3.5, None), median(width, None, None, track()), lane(Direction::Fwd, 3.5, None)];
        verify(&format!("median-{width}"), spec(&format!("median {width}"), strips), 0.10);
    }
}

#[test]
fn a_raised_or_sloped_median_moves_the_path_not_the_relation() {
    let raised = vec![lane(Direction::Back, 3.5, None), median(5.0, Some(0.25), None, track()), lane(Direction::Fwd, 3.5, None)];
    verify("raised", spec("raised", raised), 0.25);
    let sloped = vec![lane(Direction::Back, 3.5, None), median(5.0, Some(0.10), Some(0.35), track()), lane(Direction::Fwd, 3.5, None)];
    verify("sloped", spec("sloped", sloped), 0.225);
}

fn path_kinds(spec: &RoadSpec) -> Vec<(u8, u8)> {
    parse_sli(&spec.sli(false)).paths.iter().map(|p| (p.0, p.4)).collect()
}

fn foot() -> Strip {
    Strip::Footway { width: 2.0, tex: PathBuf::new(), path: true, path_offset: 0.0, height: None, uv: None }
}

fn ordered_spec() -> RoadSpec {
    let mut s = spec("order", vec![
        foot(),
        Strip::Lane { dir: Direction::Back, width: 3.5, bus_only: true, path_offset: 0.0, track: None },
        median(3.0, None, None, track()),
        lane(Direction::Fwd, 3.5, track()),
        Strip::BusBay { width: 3.0 },
        foot(),
    ]);
    s.tunnel = Some(TunnelShell { air_path: Some(AirPath::default()), ..Default::default() });
    s
}

#[test]
fn paths_keep_their_order_and_tracks_come_before_the_air_path() {
    let s = ordered_spec();
    let kinds = path_kinds(&s);
    // footway, bus lane (back), lane (fwd), bay, footway, track of the median, track of the lane, air path
    let expected = vec![(1, 2), (0, 1), (0, 0), (0, 0), (1, 2), (2, 2), (2, 2), (3, 2)];
    assert_eq!(kinds, expected, "{}", describe("actual", &[], &parse_sli(&s.sli(false)).paths));
    let plain = RoadSpec {
        strips: s.strips.iter().cloned().map(|strip| match strip {
            Strip::Lane { dir, width, bus_only, path_offset, .. } => Strip::Lane { dir, width, bus_only, path_offset, track: None },
            Strip::Median { track: _, outer_height, width, raised, tex, height, uv } => Strip::Median { track: None, outer_height, width, raised, tex, height, uv },
            other => other,
        }).collect(),
        ..s.clone()
    };
    assert_eq!(s.bus_path_indices(), plain.bus_path_indices());
    assert_eq!(s.bay_path_indices(), plain.bay_path_indices());
    assert_eq!((s.bus_path_indices(), s.bay_path_indices()), (vec![1], vec![3]));
}

#[test]
fn every_track_path_is_two_way_and_vehicle_paths_follow_their_lane() {
    let s = spec("dirs", vec![lane(Direction::Back, 3.5, track()), median(2.0, None, None, track()), lane(Direction::Fwd, 3.5, track())]);
    let paths = parse_sli(&s.sli(false)).paths;
    assert!(paths.iter().filter(|p| p.0 == 2).all(|p| p.4 == 2), "{paths:?}");
    assert_eq!(paths.iter().filter(|p| p.0 == 2).count(), 3);
    let lanes: Vec<_> = paths.iter().filter(|p| p.0 == 0).map(|p| p.4).collect();
    assert_eq!(lanes, vec![1, 0]);
}

#[test]
fn missing_textures_warn_and_never_block() {
    let mut s = spec("blank", vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, 3.5, Some(Track::default()))]);
    s.wire_tex = PathBuf::new();
    assert!(!s.sli(false).is_empty());
    let warnings = s.warnings();
    assert!(warnings.iter().any(|w| w.contains("rail texture")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("overhead wire has no texture")), "{warnings:?}");
    let (wire, _) = written_wire(&s, "blank");
    assert_eq!(wire.chains.len(), 2);
    // an empty texture is written as the empty name
    assert!(String::from_utf8_lossy(&std::fs::read(wire_path(&s, "blank")).unwrap()).contains("[texture]"));
}

fn wire_path(spec: &RoadSpec, name: &str) -> PathBuf {
    written_wire(spec, name).1
}

#[test]
fn a_road_without_a_track_writes_no_wire_file() {
    let s = spec("notrack", vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, 3.5, None)]);
    assert!(s.wire_sli().is_none());
    let content = dir("notrack");
    let rel = s.write_in_maker(&content, false, None).unwrap();
    let sli = content.join(rel.replace('\\', "/"));
    assert!(sli.is_file());
    assert!(!sli.with_file_name(format!("{}_wire.sli", sli.file_stem().unwrap().to_string_lossy())).exists());
    assert!(!s.warnings().iter().any(|w| w.contains("overhead wire")), "{:?}", s.warnings());
}

#[test]
fn a_track_always_writes_a_wire_file_with_the_wire_texture() {
    for (i, strips) in [
        vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, 3.5, track())],
        vec![lane(Direction::Back, 3.5, None), median(2.75, None, None, track()), lane(Direction::Fwd, 3.5, None)],
    ].into_iter().enumerate() {
        let mut s = spec(&format!("always{i}"), strips);
        s.wire_tex = PathBuf::from("some/where/ks.bmp");
        let (_, path) = written_wire(&s, &format!("always{i}"));
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        assert!(text.contains("[texture]\r\nks.bmp\r\n"), "{text}");
    }
}

#[test]
fn an_x_offset_moves_rails_path_and_wire_together() {
    let strips = vec![lane(Direction::Back, 3.5, None), median(4.0, None, None, track()), lane(Direction::Fwd, 3.5, None)];
    let base = spec("offset", strips);
    let shifted = RoadSpec { x_offset: 1.2, ..base.clone() };
    let (a, b) = (parse_sli(&base.sli(false)), parse_sli(&shifted.sli(false)));
    let all = format!("{}{}", describe("base", &a.chains, &a.paths), describe("shifted", &b.chains, &b.paths));
    let rails = |p: &Parsed| p.chains.iter().filter(|c| c.0 == "rels.bmp").cloned().collect::<Vec<_>>();
    let (ra, rb) = (rails(&a), rails(&b));
    assert_eq!(ra.len(), 2, "{all}");
    for (ca, cb) in ra.iter().zip(&rb) {
        for (p, q) in ca.1.iter().zip(&cb.1) {
            assert!((q[0] - p[0] - 1.2).abs() <= 0.001 && (q[1] - p[1]).abs() <= 0.001, "{all}");
        }
    }
    let track_path = |p: &Parsed| *p.paths.iter().find(|p| p.0 == 2).unwrap();
    assert!((track_path(&b).1 - track_path(&a).1 - 1.2).abs() <= 0.001, "{all}");
    let (wa, _) = written_wire(&base, "offset-a");
    let (wb, _) = written_wire(&shifted, "offset-b");
    for (ca, cb) in wa.chains.iter().zip(&wb.chains) {
        for (p, q) in ca.1.iter().zip(&cb.1) {
            assert!((q[0] - p[0] - 1.2).abs() <= 0.001 && (q[1] - p[1]).abs() <= 0.001, "{all}");
        }
    }
    // the wire is still centred on the track path
    let centre = wb.chains[0].1.iter().map(|p| p[0]).sum::<f32>() / 5.0;
    assert!((centre - track_path(&b).1).abs() < 0.02, "{centre}\n{all}");
}

#[test]
fn the_wire_file_is_not_mistaken_for_a_trolleybus_wire() {
    let one = spec("one", vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, 3.5, track())]);
    let two = spec("two", vec![lane(Direction::Back, 3.5, track()), median(3.0, None, None, None), lane(Direction::Fwd, 3.5, track())]);
    for (s, frames) in [(one, 2), (two, 4)] {
        let (wire, path) = written_wire(&s, &s.name);
        assert_eq!(wire.chains.len(), frames);
        let def = omsi_scenery::sli::Spline::load(&path).unwrap();
        assert_eq!(crate::trolley::wire_profile(&def), None, "{}", s.name);
    }
}

#[test]
fn a_road_without_tracks_keeps_its_json_and_sli_as_they_were() {
    let plain = RoadSpec { wire_tex: PathBuf::new(), strips: vec![lane(Direction::Back, 3.5, None), median(2.0, None, None, None), lane(Direction::Fwd, 3.5, None)], ..spec("plain", Vec::new()) };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("track") && !json.contains("wire_tex"), "{json}");
    let back: RoadSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(back.strips, plain.strips);
    // no wire file for a road without tracks
    assert!(plain.wire_sli().is_none());
    let tracked = serde_json::to_string(&ordered_spec()).unwrap();
    assert!(tracked.contains("\"track\"") && tracked.contains("rail_tex") && tracked.contains("wire_tex"), "{tracked}");
}
