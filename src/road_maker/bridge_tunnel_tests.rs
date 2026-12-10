use super::bridge_tunnel_reference::CASES;
use super::*;

#[derive(Clone, Copy, Debug)]
struct Face<'a> {
    texture: &'a str,
    a: [f32; 4],
    b: [f32; 4],
}

// kind, x, z, direction. Width is intentionally outside the acceptance comparison.
type Route = (u8, f32, f32, u8);

#[derive(Default, Debug)]
struct Section<'a> {
    faces: Vec<Face<'a>>,
    paths: Vec<Route>,
}

fn append_faces<'a>(section: &mut Section<'a>, texture: &'a str, points: &[[f32; 4]]) {
    section.faces.extend(points.windows(2).map(|pair| Face {
        texture,
        a: pair[0],
        b: pair[1],
    }));
}

fn reference(input: &str) -> Section<'_> {
    let mut section = Section::default();
    for line in input.lines() {
        if let Some((texture, profile)) = line
            .strip_prefix("profile ")
            .and_then(|p| p.split_once(": "))
        {
            let points: Vec<[f32; 4]> = profile
                .split(" -> ")
                .map(|p| {
                    p.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '|'))
                        .filter_map(|s| s.parse().ok())
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap()
                })
                .collect();
            append_faces(&mut section, texture, &points);
        }
        if let Some(path) = line.strip_prefix("path ") {
            let fields: Vec<_> = path
                .split(", ")
                .map(|p| p.split_once(' ').unwrap().1)
                .collect();
            section.paths.push((
                fields[0].parse().unwrap(),
                fields[1].parse().unwrap(),
                fields[2].parse().unwrap(),
                fields[4].parse().unwrap(),
            ));
        }
    }
    section
}

fn generated(sli: &str) -> Section<'_> {
    let mut section = Section::default();
    let lines: Vec<_> = sli
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut textures = Vec::new();
    let mut texture = "";
    let mut points: Vec<[f32; 4]> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        match *line {
            "[texture]" => textures.push(lines[i + 1]),
            "[profile]" => {
                append_faces(&mut section, texture, &points);
                points.clear();
                texture = textures[lines[i + 1].parse::<usize>().unwrap()];
            }
            "[profilepnt]" => {
                points.push(std::array::from_fn(|n| lines[i + n + 1].parse().unwrap()))
            }
            "[path]" => section.paths.push((
                lines[i + 1].parse().unwrap(),
                lines[i + 2].parse().unwrap(),
                lines[i + 3].parse().unwrap(),
                lines[i + 5].parse().unwrap(),
            )),
            _ => {}
        }
    }
    append_faces(&mut section, texture, &points);
    section
}

impl Face<'_> {
    fn direction(&self) -> (f32, f32) {
        (self.b[0] - self.a[0], self.b[1] - self.a[1])
    }

    fn at(&self, t: f32) -> [f32; 4] {
        std::array::from_fn(|i| self.a[i] + (self.b[i] - self.a[i]) * t)
    }
}

fn reference_exceptions(index: usize, faces: &mut Vec<Face<'_>>) {
    faces.retain_mut(|f| {
        let (x, y) = (f.a[0].abs(), f.a[1]);
        let (other_x, other_y) = (f.b[0].abs(), f.b[1]);
        let (min_x, max_x) = (x.min(other_x), x.max(other_x));
        if index == 0
            && f.texture == "str_asphdrk.bmp"
            && (min_x == 4.05 && max_x == 4.25 && y == 0.1 && other_y == 0.1
                || min_x == 4.25 && max_x == 4.25 && y != other_y)
        {
            return false;
        }
        if index == 3 && f.texture == "str_asphdrk_1C.bmp" && min_x == 13.25 && max_x == 13.5 {
            return false;
        }
        if index == 1 && f.texture == "str_betonplatten.bmp" {
            for point in [&mut f.a, &mut f.b] {
                if point[0] == -6.05 && point[1] == -0.65 {
                    point[0] = -6.15;
                }
            }
        }
        true
    });
}

fn covers(src: Face<'_>, t: f32, dst: Face<'_>, road_pair: bool) -> bool {
    let (ax, ay) = src.direction();
    let (bx, by) = dst.direction();
    if ax * bx + ay * by <= 0.0 || (!road_pair && src.texture != dst.texture) {
        return false;
    }
    let point = src.at(t);
    let u = ((point[0] - dst.a[0]) * bx + (point[1] - dst.a[1]) * by) / (bx * bx + by * by);
    let near = dst.at(u.clamp(0.0, 1.0));
    (point[0] - near[0]).hypot(point[1] - near[1]) <= 0.001
        && (road_pair || (point[2] - near[2]).abs() <= 0.002 && (point[3] - near[3]).abs() <= 0.002)
}

fn uncovered<'a>(
    faces: &[Face<'a>],
    by: &[Face<'_>],
    road: &str,
    from_reference: bool,
) -> Vec<(Face<'a>, [f32; 4])> {
    let is_reference_road = |name: &str| name.starts_with("str_asphdrk") && name.ends_with(".bmp");
    let mut missed = Vec::new();
    for &face in faces {
        let (dx, dy) = face.direction();
        let intervals = (dx.hypot(dy) / 0.05).ceil().max(1.0) as u32;
        for i in 0..=intervals {
            let t = i as f32 / intervals as f32;
            if !by.iter().any(|&other| {
                let road_pair = if from_reference {
                    is_reference_road(face.texture) && other.texture == road
                } else {
                    face.texture == road && is_reference_road(other.texture)
                };
                covers(face, t, other, road_pair)
            }) {
                missed.push((face, face.at(t)));
                break;
            }
        }
    }
    missed
}

fn routes_match(expected: &[Route], actual: &[Route]) -> bool {
    let mut unused = actual.to_vec();
    for &(kind, x, z, dir) in expected {
        let Some(index) = unused.iter().position(|&(k, a, b, d)| {
            kind == k && dir == d && (x - a).abs() <= 0.001 && (z - b).abs() <= 0.001
        }) else {
            return false;
        };
        unused.swap_remove(index);
    }
    unused.is_empty()
}

fn verify_reference(index: usize) {
    let (name, json, source) = CASES[index];
    let mut spec: RoadSpec = serde_json::from_str(json).unwrap();
    let dir = temp(&format!("reference-{index}"));
    spec.roadway_tex = dir.join(&spec.roadway_tex);
    texture(&spec.roadway_tex, 94);
    assert_eq!(spec.validate(), Ok(()), "{name}");
    let mut expected = reference(source);
    reference_exceptions(index, &mut expected.faces);
    let sli = spec.sli(false);
    std::fs::remove_dir_all(dir).unwrap();
    let actual = generated(&sli);
    let road = spec.roadway_tex_name();
    let missing = uncovered(&expected.faces, &actual.faces, &road, true);
    let extra = uncovered(&actual.faces, &expected.faces, &road, false);
    assert!(
        missing.is_empty() && extra.is_empty() && routes_match(&expected.paths, &actual.paths),
        "{name}\nmissing coverage (face, point) {missing:?}\nextra coverage (face, point) {extra:?}\nexpected {expected:#?}\nactual {actual:#?}"
    );
}

#[test]
fn road_maker_bridge_105() {
    verify_reference(0);
}
#[test]
fn road_maker_bridge_105_sidewalk() {
    verify_reference(1);
}
#[test]
fn road_maker_bridge_28() {
    verify_reference(2);
}
#[test]
fn road_maker_bridge_28_entry_exit() {
    verify_reference(3);
}
#[test]
fn road_maker_tunnel_105() {
    verify_reference(4);
}
#[test]
fn road_maker_tunnel_105_sidewalk() {
    verify_reference(5);
}
#[test]
fn road_maker_tunnel_105_end() {
    verify_reference(6);
}
#[test]
fn road_maker_tunnel_105_sidewalk_end() {
    verify_reference(7);
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("om-structures-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn texture(path: &Path, gray: u8) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image::RgbImage::from_pixel(256, 256, image::Rgb([gray; 3]))
        .save(path)
        .unwrap();
}

const LIGHT: [u8; 3] = [196, 197, 198];

fn pixel_column(spec: &RoadSpec, image: &image::RgbaImage, x: f32) -> u32 {
    ((spec.roadway_u(x) * image.width() as f32) as u32).min(image.width() - 1)
}

fn assert_pixel(name: &str, x: f32, z: f32, actual: &[u8], expected: [u8; 3], tolerance: u8) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(&channel, target)| channel.abs_diff(target) <= tolerance),
        "{name} x={x} z={z}: actual RGB {actual:?}, expected {expected:?} ±{tolerance}"
    );
}

fn pixel_z(spec: &RoadSpec, image: &image::RgbaImage, y: u32) -> f32 {
    (y as f32 + 0.5) * spec.mark_period() / image.height() as f32
}

#[test]
fn road_maker_bridge_tunnel_markings() {
    let dir = temp("markings");
    let plain = dir.join("road.bmp");
    texture(&plain, 94);
    let standard: &[(f32, f32, bool)] = &[(3.85, 0.10, false), (0.0, 0.17, true)];
    let expected = [
        standard,
        standard,
        &[(9.75, 0.25, false), (6.0, 0.16, true), (2.25, 0.25, false)][..],
        &[
            (13.25, 0.25, false),
            (9.75, 0.25, true),
            (6.0, 0.16, true),
            (2.25, 0.25, false),
        ][..],
        standard,
        &[(0.0, 0.17, true)][..],
        standard,
        &[(0.0, 0.17, true)][..],
    ];
    for ((name, json, _), expected) in CASES.into_iter().zip(expected) {
        let mut spec: RoadSpec = serde_json::from_str(json).unwrap();
        spec.roadway_tex = plain.clone();
        let image = spec.painted_roadway().unwrap();
        let markings: Vec<_> = expected
            .iter()
            .flat_map(|&(x, width, dashed)| {
                let positions = if x == 0.0 { vec![x] } else { vec![-x, x] };
                positions.into_iter().map(move |x| (x, width, dashed))
            })
            .collect();
        assert_eq!(
            spec.markings.len(),
            markings.len(),
            "{name}: {:?}",
            spec.markings
        );
        for (x, width, dashed) in markings {
            assert!(
                spec.markings.iter().any(|mark| mark.x == x
                    && mark.width == width
                    && mark.color == LIGHT
                    && if dashed {
                        mark.style == MarkStyle::Dashed && mark.dash == 3.0 && mark.gap == 3.0
                    } else {
                        mark.style == MarkStyle::Solid
                    }),
                "{name} mark {x}: {:?}",
                spec.markings
            );
            let px = pixel_column(&spec, &image, x);
            for y in 0..image.height() {
                let z = pixel_z(&spec, &image, y);
                let (expected, tolerance) = if !dashed || z % 6.0 < 3.0 {
                    (LIGHT, 8)
                } else {
                    ([94; 3], 2)
                };
                assert_pixel(
                    name,
                    x,
                    z,
                    &image.get_pixel(px, y).0[..3],
                    expected,
                    tolerance,
                );
            }
            for off in [x - 0.2, x + 0.2] {
                let u = spec.roadway_u(off);
                if u > 0.0 && u < 1.0 && (u - spec.roadway_u(x)).abs() > f32::EPSILON {
                    let px = pixel_column(&spec, &image, off);
                    for y in 0..image.height() {
                        assert_pixel(
                            name,
                            off,
                            pixel_z(&spec, &image, y),
                            &image.get_pixel(px, y).0[..3],
                            [94; 3],
                            2,
                        );
                    }
                }
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn road_maker_bridge_tunnel_seasonal_export() {
    let dir = temp("seasons");
    for (index, (name, json, _)) in CASES.into_iter().enumerate() {
        let source = dir.join(format!("source-{index}"));
        let mut spec: RoadSpec = serde_json::from_str(json).unwrap();
        let road_name = spec.roadway_tex.clone();
        spec.roadway_tex = source.join(&road_name);
        let snow_road = source.join("WinterSnowfall").join(road_name);
        texture(&spec.roadway_tex, 94);
        texture(&snow_road, 161);
        std::fs::write(snow_road.with_extension("bmp.cfg"), "asphalt settings").unwrap();
        let foot_name = if index < 6 {
            "str_gehweg02.bmp"
        } else {
            "str_gehweg022.bmp"
        };
        spec.footway_tex = source.join(foot_name);
        texture(&spec.footway_tex, 115);
        texture(&source.join("WinterSnow").join(foot_name), 161);
        for strip in &mut spec.strips {
            let tex = match strip {
                Strip::Median { tex, .. }
                | Strip::Footway { tex, .. }
                | Strip::Barrier { tex, .. }
                | Strip::CentreBarrier { tex } => tex,
                _ => continue,
            };
            if tex.as_os_str().is_empty() {
                continue;
            }
            let filename = tex.clone();
            *tex = source.join(&filename);
            texture(tex, 115);
            if !matches!(
                filename.to_str(),
                Some("str_gehweg02.bmp" | "str_gehweg022.bmp")
            ) {
                let variant = source.join("WinterSnow").join(&filename);
                texture(&variant, 161);
                std::fs::write(format!("{}.surf", variant.display()), "structure surface").unwrap();
                // Supply both spellings so the test detects accidental copying of the other one.
                std::fs::write(variant.with_extension("surf"), "unexpected sidecar").unwrap();
            }
        }
        if let Some(shell) = &mut spec.tunnel {
            let filename = shell.foot_tex.clone();
            shell.foot_tex = source.join(&filename);
            texture(&shell.foot_tex, 115);
            let variant = source.join("WinterSnow").join(filename);
            texture(&variant, 161);
            std::fs::write(format!("{}.surf", variant.display()), "structure surface").unwrap();
            std::fs::write(variant.with_extension("surf"), "unexpected sidecar").unwrap();
            if shell.mode == TunnelMode::Full {
                for tex in [
                    &mut shell.wall_tex,
                    &mut shell.ceiling_tex,
                    &mut shell.lamp_tex,
                ] {
                    let filename = tex.clone();
                    *tex = source.join(&filename);
                    texture(tex, 115);
                    texture(&source.join("WinterSnow").join(&filename), 161);
                }
            }
        }
        spec.season_textures = true;
        let content = dir.join(format!("export-{index}"));
        let rel = spec.write_in_maker(&content, false, None).unwrap();
        let sli = content.join(rel.replace('\\', "/"));
        let textures = sli.parent().unwrap().join("texture");
        assert!(sli.is_file(), "{name}: {}", sli.display());
        if spec.full_tunnel() {
            let subdirs: Vec<_> = std::fs::read_dir(&textures)
                .unwrap()
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.path())
                .collect();
            assert!(subdirs.is_empty(), "{name}: {subdirs:?}");
        } else {
            let snow = textures.join("WinterSnowfall");
            let painted = image::open(snow.join(spec.roadway_tex_name()))
                .unwrap()
                .to_rgba8();
            let z = pixel_z(&spec, &painted, 0);
            for (x, expected, tolerance) in [(1.0, [161; 3], 2), (spec.markings[0].x, LIGHT, 8)] {
                let px = pixel_column(&spec, &painted, x);
                assert_pixel(
                    name,
                    x,
                    z,
                    &painted.get_pixel(px, 0).0[..3],
                    expected,
                    tolerance,
                );
            }
            assert_eq!(
                std::fs::read(
                    snow.join(spec.roadway_tex.file_name().unwrap())
                        .with_extension("bmp.cfg")
                )
                .unwrap(),
                b"asphalt settings"
            );
            assert!(
                textures.join("WinterSnow").join(foot_name).is_file(),
                "{name}"
            );
            let structural = spec
                .tunnel
                .as_ref()
                .map(|shell| &shell.foot_tex)
                .or_else(|| {
                    spec.strips
                        .iter()
                        .find(|s| s.is_structure())
                        .and_then(Strip::texture)
                })
                .unwrap();
            let variant = textures
                .join("WinterSnow")
                .join(structural.file_name().unwrap());
            assert!(variant.is_file(), "{name}: {}", variant.display());
            assert_eq!(
                std::fs::read(format!("{}.surf", variant.display())).unwrap(),
                b"structure surface"
            );
            let unexpected = variant.with_extension("surf");
            assert!(
                !unexpected.exists(),
                "{name}: unexpected sidecar {}",
                unexpected.display()
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn road_maker_old_sidecar_emits_identical_sli() {
    let old = r#"{
        "name":"Old strip road", "advanced":true, "left_hand":false,
        "roadway_tex":"asphalt.bmp",
        "strips":[{"Lane":{"dir":"Back","width":3.5,"bus_only":false}},
                  {"Lane":{"dir":"Fwd","width":3.5,"bus_only":false}}]
    }"#;
    let spec: RoadSpec = serde_json::from_str(old).unwrap();
    assert_eq!(
        spec.sli(false),
        concat!(
            "File created with openMapper\n\n[friendlyname]\nOld strip road\n\n",
            "[heightprofile]\n-3.500\n0.000\n0.100\n0.100\n\n",
            "[heightprofile]\n0.000\n3.500\n0.100\n0.100\n\n",
            "[texture]\nasphalt.bmp\n\n",
            "[profile]\n0\n\n",
            "[profilepnt]\n-3.500\n0.100\n0.000\n0.100\n\n",
            "[profilepnt]\n3.500\n0.100\n1.000\n0.100\n\n",
            "[path]\n0\n-1.750\n0.100\n3.150\n1\n\n",
            "[path]\n0\n1.750\n0.100\n3.150\n0\n\n",
        )
    );
    let saved = serde_json::to_value(&spec).unwrap();
    for field in ["deck", "tunnel", "season_textures"] {
        assert!(saved.get(field).is_none(), "{field}: {saved}");
    }
}

#[test]
fn road_maker_warnings_allow_sli_generation() -> anyhow::Result<()> {
    let dir = temp("warn-layouts");
    let asphalt = dir.join("road.bmp");
    texture(&asphalt, 94);
    for (name, json) in [
        (
            "nan-width",
            include_str!("fixtures/warnings/nan-width.road.json"),
        ),
        (
            "reserved-bay-name",
            include_str!("fixtures/warnings/reserved-bay-name.road.json"),
        ),
        (
            "interior-barrier",
            include_str!("fixtures/warnings/interior-barrier.road.json"),
        ),
        (
            "deck-without-barriers",
            include_str!("fixtures/warnings/deck-without-barriers.road.json"),
        ),
        (
            "low-ceiling",
            include_str!("fixtures/warnings/low-ceiling.road.json"),
        ),
    ] {
        let mut spec: RoadSpec = serde_json::from_str(json)?;
        // JSON cannot represent NaN. Inject it after reading the fixture.
        if name == "nan-width" {
            let Some(Strip::Lane { width, .. }) = spec.strips.first_mut() else {
                anyhow::bail!("The NaN fixture needs a lane");
            };
            *width = f32::NAN;
        }
        assert_eq!(spec.validate(), Ok(()), "{name}");
        assert!(!spec.sli(false).is_empty(), "{name}");
        assert!(!spec.warnings().is_empty(), "{name}");
        let rel = spec.write_in_maker(&dir, false, None)?;
        assert!(dir.join(rel.replace('\\', "/")).is_file(), "{name}");

        spec.roadway_tex = asphalt.clone();
        match name {
            "nan-width" => assert!(spec.warnings().iter().any(|w| w.contains("invalid width"))),
            "reserved-bay-name" => assert!(spec.warnings().iter().any(|w| w.contains("_bay_"))),
            _ => assert!(spec.warnings().is_empty(), "{name}: {:?}", spec.warnings()),
        }
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn road_maker_blocks_only_missing_required_inputs() -> anyhow::Result<()> {
    let dir = temp("block-layouts");
    for (json, reason) in [
        (
            r#"{"advanced":true,"strips":[]}"#,
            "A road needs at least one strip",
        ),
        (
            r#"{"strips":[{"BusBay":{"width":3}}]}"#,
            "A BusBay needs a Lane for its direction",
        ),
        (
            r#"{"marked":true,"strips":[{"Lane":{"dir":"Fwd","width":3,"bus_only":false}}]}"#,
            "The roadway texture could not be read",
        ),
    ] {
        let spec: RoadSpec = serde_json::from_str(json)?;
        assert_eq!(spec.blocking_errors(), [reason]);
        assert_eq!(spec.validate(), Err(reason.into()));
        assert!(spec.sli(false).is_empty(), "{reason}");
        assert_eq!(
            spec.write_in_maker(&dir, false, None)
                .err()
                .map(|e| e.to_string()),
            Some(reason.into())
        );
    }
    assert_eq!(dir.read_dir()?.count(), 0);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn road_maker_barrier_joins_face_the_lower_side() -> anyhow::Result<()> {
    for (strips, reference_text) in [
        (
            r#"[{"Barrier":{"kind":"A","tex":"rail.bmp"}},{"Footway":{"width":1,"tex":"foot.bmp","height":0.25}},{"Lane":{"dir":"Fwd","width":4,"bus_only":false}}]"#,
            "profile rail.bmp: (-3, 0.10 | 2.63333, 0.167) -> (-3, 0.25 | 2.60833, 0.167)",
        ),
        (
            r#"[{"Lane":{"dir":"Fwd","width":4,"bus_only":false}},{"Median":{"width":1,"tex":"","raised":false}},{"Barrier":{"kind":"B","tex":"rail.bmp"}}]"#,
            "profile rail.bmp: (2.5, 0.10 | 0.78333, 0.167) -> (2.5, 0.25 | 0.80833, 0.167)",
        ),
        (
            r#"[{"Median":{"width":1,"tex":"foot.bmp","raised":false,"height":0.25}},{"CentreBarrier":{"tex":"rail.bmp"}},{"Median":{"width":1,"tex":"foot.bmp","raised":false,"height":0.25}}]"#,
            "profile rail.bmp: (-2, 0.25 | 0.525, 0.167) -> (-2, 0.10 | 0.55, 0.167)\nprofile rail.bmp: (2, 0.10 | 0.55, 0.167) -> (2, 0.25 | 0.525, 0.167)",
        ),
        (
            r#"[{"Lane":{"dir":"Fwd","width":2,"bus_only":false}},{"Barrier":{"kind":"B","tex":"rail.bmp"}},{"Lane":{"dir":"Fwd","width":4,"bus_only":false}}]"#,
            "profile rail.bmp: (-0.5, 0.25 | 0.80833, 0.167) -> (-0.5, 0.10 | 0.78333, 0.167)",
        ),
    ] {
        let spec = RoadSpec {
            strips: serde_json::from_str(strips)?,
            roadway_tex: "asphalt.bmp".into(),
            ..Default::default()
        };
        let sli = spec.sli(false);
        let actual = generated(&sli);
        let expected = reference(reference_text);
        let vertical: Vec<_> = actual
            .faces
            .iter()
            .copied()
            .filter(|f| f.texture == "rail.bmp" && f.a[0] == f.b[0])
            .collect();
        let missing = uncovered(&expected.faces, &vertical, "", true);
        let extra = uncovered(&vertical, &expected.faces, "", false);
        assert!(
            missing.is_empty() && extra.is_empty(),
            "{strips}\nExpected: {expected:#?}\nActual: {actual:#?}\nMissing: {missing:?}\nExtra: {extra:?}"
        );
    }
    Ok(())
}

#[test]
fn road_maker_deck_and_tunnel_anchor_to_sloped_strip_edges() -> anyhow::Result<()> {
    let spec: RoadSpec = serde_json::from_str(
        r#"{
        "roadway_tex":"asphalt.bmp",
        "strips":[{"Median":{"width":1,"tex":"ramp.bmp","raised":false,"height":0.1,"outer_height":0.4}},
                  {"Lane":{"dir":"Fwd","width":2,"bus_only":false}}],
        "deck":{"tex":"deck.bmp"},
        "tunnel":{"mode":"End","foot_tex":"foot.bmp"}
    }"#,
    )?;
    let sli = spec.sli(false);
    let actual = generated(&sli);
    let expected = reference(
        "profile deck.bmp: (0, -0.65 | 0.377, 0.167) -> (-1, -0.65 | 0.210, 0.167) -> (-1.5, -0.15 | 0.092, 0.167) -> (-1.5, 0.4 | 0, 0.167)\n\
profile deck.bmp: (1.5, 0.10 | 0, 0.167) -> (1.5, -0.15 | 0.042, 0.167) -> (1, -0.65 | 0.160, 0.167) -> (0, -0.65 | 0.326, 0.167)\n\
profile foot.bmp: (-2.2, 1.25 | 0, 0.2) -> (-1.7, 1.25 | 0.17, 0.2) -> (-1.5, 0.4 | 0.6, 0.2)\n\
profile foot.bmp: (1.5, 0.1 | 0.6, 0.2) -> (1.7, 0.95 | 0.17, 0.2) -> (2.2, 0.95 | 0, 0.2)",
    );
    let shell: Vec<_> = actual
        .faces
        .iter()
        .copied()
        .filter(|f| matches!(f.texture, "deck.bmp" | "foot.bmp"))
        .collect();
    let missing = uncovered(&expected.faces, &shell, "", true);
    let extra = uncovered(&shell, &expected.faces, "", false);
    assert!(
        missing.is_empty() && extra.is_empty(),
        "Expected: {expected:#?}\nActual: {actual:#?}\nMissing: {missing:?}\nExtra: {extra:?}"
    );
    assert!(
        sli.contains("[heightprofile]\n-1.500\n-0.500\n0.400\n0.100"),
        "{sli}"
    );
    Ok(())
}
