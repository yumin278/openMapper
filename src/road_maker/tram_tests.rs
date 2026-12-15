//! Tram tracks: rails, paths and the matching overhead wire, against `rail.sli` and the
//! `Oberleitung 4,80 SO (5,25)` wire laid on it.

use super::*;

/// `rail.sli` by Jonpol (`ADDON_SimpleStreets +\Rail`), as it reads in openOMSI. Test data only.
const RAIL: &str = r#"
profile railroad.bmp: (-2, 0 | u 2.06, v 0.33) -> (-1.8, 0.01 | u 2, v 0.33) -> (-1.275, 0.01 | u 1.87, v 0.33) -> (-0.963, 0.072 | u 1.78, v 0.33) -> (-0.548, 0.072 | u 1.665, v 0.33) -> (-0.312, 0.01 | u 1.6, v 0.33) -> (0.312, 0.01 | u 1.4, v 0.33) -> (0.548, 0.072 | u 1.335, v 0.33) -> (0.963, 0.072 | u 1.22, v 0.33) -> (1.275, 0.01 | u 1.13, v 0.33) -> (1.8, 0.01 | u 1, v 0.33) -> (2, 0 | u 0.94, v 0.33)
profile rels.bmp: (-0.815, 0.072 | u 1, v 1.5) -> (-0.762, 0.086 | u 0.85, v 1.5) -> (-0.762, 0.17 | u 0.7, v 1.5) -> (-0.788, 0.184 | u 0.6, v 1.5) -> (-0.788, 0.217 | u 0.55, v 1.5) -> (-0.779, 0.226 | u 0.525, v 1.5) -> (-0.727, 0.226 | u 0.5, v 1.5) -> (-0.718, 0.217 | u 0.45, v 1.5) -> (-0.718, 0.184 | u 0.4, v 1.5) -> (-0.744, 0.17 | u 0.3, v 1.5) -> (-0.744, 0.086 | u 0.15, v 1.5) -> (-0.69, 0.072 | u 0, v 1.5)
profile rels.bmp: (0.69, 0.072 | u 0, v 1.5) -> (0.744, 0.086 | u 0.15, v 1.5) -> (0.744, 0.17 | u 0.3, v 1.5) -> (0.718, 0.184 | u 0.4, v 1.5) -> (0.718, 0.217 | u 0.45, v 1.5) -> (0.727, 0.226 | u 0.5, v 1.5) -> (0.779, 0.226 | u 0.525, v 1.5) -> (0.788, 0.217 | u 0.55, v 1.5) -> (0.788, 0.184 | u 0.6, v 1.5) -> (0.762, 0.17 | u 0.7, v 1.5) -> (0.762, 0.086 | u 0.85, v 1.5) -> (0.815, 0.072 | u 1, v 1.5)
path kind 2, x 0, z 0.216, width 0, dir 2
"#;

type Pt = [f32; 4];
type Chain = (String, Vec<Pt>);

struct Parsed {
    chains: Vec<Chain>,
    /// kind, x, z, width, direction
    paths: Vec<(u8, f32, f32, f32, u8)>,
}

/// `Oberleitung 4,80 SO (5,25)` laid on `rail.sli` (same centreline), relative to rail.sli's spline.
const OBERLEITUNG: &str = r#"
profile Tunnelschwarz.tga: (0.02, 5.25) -> (-0.02, 5.25) -> (-0.02, 5.29) -> (0.02, 5.29) -> (0.02, 5.25)
profile OL_trans.tga: (1, 5.25) -> (-1, 5.25)
"#;

/// The wire's chains: texture and (x, y) only.
fn parse_oberleitung() -> Vec<(String, Vec<[f32; 2]>)> {
    OBERLEITUNG.lines().filter_map(|line| {
        let (tex, points) = line.strip_prefix("profile ")?.split_once(": ")?;
        Some((tex.to_string(), points.split(" -> ").map(|p| <[f32; 2]>::try_from(numbers(p)).unwrap()).collect()))
    }).collect()
}

fn numbers(s: &str) -> Vec<f32> {
    s.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '|'))
        .filter_map(|s| s.parse().ok()).collect()
}

fn parse_reference() -> Parsed {
    let mut parsed = Parsed { chains: Vec::new(), paths: Vec::new() };
    for line in RAIL.lines() {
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
    Strip::Lane { dir, width, bus_only: false, path_offset: 0.0, track, trolley_wire: false }
}

fn median(width: f32, height: Option<f32>, outer_height: Option<f32>, track: Option<Track>) -> Strip {
    Strip::Median { outer_height, track, width, raised: false, tex: PathBuf::new(), height, uv: None }
}

fn track() -> Option<Track> {
    Some(Track { rail_tex: "rels.bmp".into(), ..Default::default() })
}

fn spec(name: &str, strips: Vec<Strip>) -> RoadSpec {
    RoadSpec {
        name: name.into(),
        advanced: true,
        left_hand: Some(false),
        strips,
        roadway_tex: "road.bmp".into(),
        wire_tex: "Tunnelschwarz.tga".into(),
        wire_pickup_tex: "OL_trans.tga".into(),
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
    let ref_wire = parse_oberleitung();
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

    assert!(!sli.contains("Tunnelschwarz.tga") && !sli.contains("OL_trans.tga"), "{name}: the road type draws no wire\n{all}");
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
    for (i, (chain, (tex, wanted))) in wire.chains.iter().zip(&ref_wire).enumerate() {
        assert_eq!(&chain.0, tex, "{name}: wire chain {i}\n{all}");
        let expected: Vec<[f32; 2]> = wanted.iter().map(|p| [p[0] - reference_origin.0, p[1] - reference_origin.1]).collect();
        let actual: Vec<[f32; 2]> = relative(&chain.1, origin).iter().map(|p| [p[0], p[1]]).collect();
        let ok = expected.len() == actual.len()
            && expected.iter().zip(&actual).all(|(e, a)| (e[0] - a[0]).abs() <= 0.001 && (e[1] - a[1]).abs() <= 0.001);
        assert!(ok, "{name}: wire chain {i} ({tex})\nexpected (relative to the path):\n{expected:#?}\nactual (relative to the path):\n{actual:#?}\n{all}");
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
        Strip::Lane { dir: Direction::Back, width: 3.5, bus_only: true, path_offset: 0.0, track: None, trolley_wire: false },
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
            Strip::Lane { dir, width, bus_only, path_offset, trolley_wire, .. } => Strip::Lane { dir, width, bus_only, path_offset, track: None, trolley_wire },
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
    s.wire_pickup_tex = PathBuf::new();
    assert!(!s.sli(false).is_empty());
    let warnings = s.warnings();
    assert!(warnings.iter().any(|w| w.contains("rail texture")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("overhead wire has no texture")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("pantograph strip has no texture")), "{warnings:?}");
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
        s.wire_tex = PathBuf::from("some/where/Tunnelschwarz.tga");
        s.wire_pickup_tex = PathBuf::from("some/where/OL_trans.tga");
        let (_, path) = written_wire(&s, &format!("always{i}"));
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        assert!(text.contains("[texture]\r\nTunnelschwarz.tga\r\n"), "{text}");
        assert!(text.contains("[texture]\r\nOL_trans.tga\r\n"), "{text}");
    }
}

#[test]
fn the_pantograph_strip_is_drawn_with_alpha() {
    let s = spec("alpha", vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, 3.5, track())]);
    let (_, path) = written_wire(&s, "alpha");
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    assert!(text.contains("[texture]\r\nOL_trans.tga\r\n[matl_alpha]\r\n1\r\n"), "{text}");
    let def = omsi_scenery::sli::Spline::load(&path).unwrap();
    let textures: Vec<_> = def.textures.iter().map(|t| (t.file.as_str(), t.alpha)).collect();
    assert_eq!(textures, vec![("Tunnelschwarz.tga", 0), ("OL_trans.tga", 1)], "{text}");
}

fn tunnel(spec: RoadSpec, mode: TunnelMode, ceiling: f32, lamp: Option<Lamp>) -> RoadSpec {
    RoadSpec { tunnel: Some(TunnelShell { mode, ceiling, lamp, ..Default::default() }), ..spec }
}

fn checked(spec: &RoadSpec) -> Vec<String> {
    assert_eq!(spec.validate(), Ok(()));
    assert!(!spec.sli(false).is_empty());
    spec.warnings()
}

#[test]
fn a_tunnel_ceiling_below_the_wire_warns() {
    let road = spec("tunnel", vec![lane(Direction::Back, 3.5, None), lane(Direction::Fwd, 3.5, track())]);
    let low = checked(&tunnel(road.clone(), TunnelMode::Full, 5.1, None));
    let ceiling: Vec<_> = low.iter().filter(|w| w.contains("above the tunnel ceiling")).collect();
    assert_eq!(ceiling.len(), 1, "{low:?}");
    assert!(ceiling[0].contains("5.174"), "{low:?}");
    let high = checked(&tunnel(road.clone(), TunnelMode::Full, 5.2, None));
    assert!(!high.iter().any(|w| w.contains("above the tunnel ceiling")), "{high:?}");
    let portal = checked(&tunnel(road, TunnelMode::End, 5.1, Some(Lamp::default())));
    assert!(!portal.iter().any(|w| w.contains("above the tunnel ceiling") || w.contains("tunnel lamp")), "{portal:?}");
}

#[test]
fn a_tunnel_lamp_over_a_track_warns_once() {
    let middle = spec("lamp", vec![lane(Direction::Back, 3.5, None), median(3.0, None, None, track()), lane(Direction::Fwd, 3.5, None)]);
    let warnings = checked(&tunnel(middle, TunnelMode::Full, 5.2, Some(Lamp::default())));
    assert_eq!(warnings.iter().filter(|w| w.contains("tunnel lamp")).count(), 1, "{warnings:?}");
    let side = spec("lamp-side", vec![lane(Direction::Back, 3.5, None), median(3.0, None, None, None), lane(Direction::Fwd, 3.5, track())]);
    let warnings = checked(&tunnel(side.clone(), TunnelMode::Full, 5.2, Some(Lamp::default())));
    assert!(!warnings.iter().any(|w| w.contains("tunnel lamp")), "{warnings:?}");
    // (two tracks under a low ceiling: one warning each kind)
    let both = spec("lamp-both", vec![lane(Direction::Back, 3.5, track()), median(3.0, None, None, track()), lane(Direction::Fwd, 3.5, track())]);
    let warnings = checked(&tunnel(both, TunnelMode::Full, 5.0, Some(Lamp::default())));
    assert_eq!(warnings.iter().filter(|w| w.contains("tunnel lamp")).count(), 1, "{warnings:?}");
    assert_eq!(warnings.iter().filter(|w| w.contains("above the tunnel ceiling")).count(), 1, "{warnings:?}");
    let portal = checked(&tunnel(side, TunnelMode::End, 4.0, Some(Lamp::default())));
    assert!(!portal.iter().any(|w| w.contains("tunnel lamp")), "{portal:?}");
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
    let plain = RoadSpec { wire_tex: PathBuf::new(), wire_pickup_tex: PathBuf::new(), strips: vec![lane(Direction::Back, 3.5, None), median(2.0, None, None, None), lane(Direction::Fwd, 3.5, None)], ..spec("plain", Vec::new()) };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("track") && !json.contains("wire_tex") && !json.contains("wire_pickup_tex"), "{json}");
    let back: RoadSpec = serde_json::from_str(&json).unwrap();
    assert_eq!(back.strips, plain.strips);
    // no wire file for a road without tracks
    assert!(plain.wire_sli().is_none());
    let tracked = serde_json::to_string(&ordered_spec()).unwrap();
    assert!(tracked.contains("\"track\"") && tracked.contains("rail_tex") && tracked.contains("wire_tex"), "{tracked}");
}
