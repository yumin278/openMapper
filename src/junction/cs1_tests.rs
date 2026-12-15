use super::*;
use crate::editor::{Editor, StreetTypes};
use crate::mapgen::{Evidence, osm};
use crate::street_model::cs1::tests::{MEDIUM, TRAM};

const SINGLE: &str = "Pedestrian/None/2/-3.25/1.5;Vehicle/Tram/F/0/3;Pedestrian/None/2/3.25/1.5";
const SHARED: &str = "Pedestrian/None/2/-7/2;Vehicle/Car/B/-4.2/2.8;Vehicle/Car, Tram/B/-1.4/2.8;None/None/0/0/0;Vehicle/Car, Tram/F/1.4/2.8;Vehicle/Car/F/4.2/2.8;Pedestrian/None/2/7/2";
const SLOPE: &str =
    "None/None/2/-4.25/1.5;Vehicle/Tram/B/-1.5/3;Vehicle/Tram/F/1.5/3;None/None/2/4.25/1.5";

thread_local! {
    static TRACED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CASE: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
}

pub(super) fn trace(
    doc: &Document,
    assets: &mut Assets,
    arms: &[Arm],
    geo: &[ArmGeo],
    lanes: &[LaneEnd],
    plate: &PlateFrame,
    paths: &[PathRec],
    mesh: &Mesh,
) {
    let case = CASE.get();
    if case.is_empty() {
        return;
    }
    TRACED.set(true);
    println!("case {case}");
    for (i, a) in arms.iter().enumerate() {
        let s = doc.spline(a.key, a.id).unwrap();
        let model = assets.spline(&s.file).unwrap();
        let g = &geo[i];
        if case == "terrain" {
            assert!((g.end.z - 29.).abs() < 0.01);
        }
        assert!(g.blocks, "unexpected fallback {}", s.file);
        assert!(
            g.road_tex.is_some(),
            "missing asphalt {} {:?}",
            s.file,
            model
                .def
                .textures
                .iter()
                .map(|t| &t.file)
                .collect::<Vec<_>>()
        );
        println!(
            "arm {i} {} end={} mirror={} out={} in={} half={} road=[{},{}] sides={}/{}",
            s.file,
            a.at_end,
            s.mirror,
            g.out,
            roads::norm_deg(g.out + 180.),
            model.half_width,
            -g.left_w,
            g.right_w,
            g.left.len(),
            g.right.len()
        );
        let spec =
            crate::road_maker::bus_rules::road_spec_for(doc, &s.file, doc.content_root.as_deref())
                .unwrap()
                .1;
        let mut spans = spec
            .strips
            .iter()
            .zip(spec.strip_positions())
            .filter(|(strip, _)| {
                matches!(
                    strip,
                    crate::road_maker::Strip::Lane { .. }
                        | crate::road_maker::Strip::Median { raised: false, .. }
                        | crate::road_maker::Strip::CentreBarrier { .. }
                )
            })
            .map(|(_, p)| p);
        let first = spans.next().unwrap();
        let last = spans.last().unwrap_or(first);
        let mut expected = [-spec.output_x(first.0) as f64, spec.output_x(last.1) as f64];
        if s.mirror != a.at_end {
            expected.swap(0, 1);
        }
        assert!((g.left_w - expected[0]).abs() < 0.01 && (g.right_w - expected[1]).abs() < 0.01);
        if s.file.contains("Basic_Road") {
            assert!((g.right_w - 5.5).abs() < 0.01);
        }
        if s.file.contains("Medium_Road_Monorail") {
            assert!((g.right_w - 11.5).abs() < 0.01);
        }
        if s.file.contains("Tram_Track_Slope") {
            assert!((g.right_w - 5.).abs() < 0.01);
        }
        println!("{:?}", spec.strips);
        for (j, p) in model.def.paths.iter().enumerate() {
            println!(
                "sli {j} kind={} dir={} x={}",
                p.kind, p.direction, p.start[0]
            );
        }
    }
    assert!(
        mesh.textures[0]
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("str_asphdrk_junction2_"),
        "{:?}",
        mesh.textures
    );
    // Exact vertex reuse, including the outer shoulder. Mesh::tri stores
    // separate normals/UVs for the vertical and horizontal faces.
    for g in &plate.arms {
        for (offset, side) in [(-g.left_w, &g.left), (g.right_w, &g.right)] {
            let point = g.end + (roads::right(g.out) * offset).extend(g.road_z);
            assert!(
                mesh.roadway
                    .iter()
                    .flatten()
                    .any(|p| p.distance(point) < 1e-6),
                "missing core edge {point:?}"
            );
            if side.iter().any(|p| p.walk) {
                assert!(
                    mesh.tris.iter().any(|(ids, _)| {
                        let vertices = ids.map(|i| DVec3::from_array(mesh.verts[i].0));
                        vertices.iter().any(|v| *v == point)
                            && vertices.iter().any(|v| v.z > point.z + 0.05)
                    }),
                    "no shared kerb at {point:?}"
                );
            }
        }
    }
    if case == "basic" {
        let a = arms[0];
        let s = doc.spline(a.key, a.id).unwrap();
        let (_, mut spec) =
            crate::road_maker::bus_rules::road_spec_for(doc, &s.file, None).unwrap();
        let model = assets.spline(&s.file).unwrap();
        let check = |model: &SplineModel, spec: &crate::road_maker::RoadSpec| {
            blocks::section_from_blocks(model, spec, true, true, DVec3::ZERO, 0., 0.)
        };
        let mut def =
            omsi_scenery::Spline::parse(&omsi_cfg::CfgFile::from_str("hand.sli", &spec.sli(false)));
        for p in &mut def.profiles {
            if p.points.iter().all(|q| (q.x - 5.5).abs() < 0.001) {
                for q in &mut p.points {
                    q.x += 0.02;
                }
            }
        }
        let modified = SplineModel {
            def,
            materials: vec![],
            half_width: 8.,
        };
        assert!(check(&modified, &spec).is_err());
        spec.roadway_tex = "absent.bmp".into();
        assert!(check(&model, &spec).unwrap().road_tex.is_none());
    }
    if case == "mixed" {
        let s = doc.spline(arms[2].key, arms[2].id).unwrap();
        let (file, _) = crate::road_maker::bus_rules::road_spec_for(doc, &s.file, None).unwrap();
        std::fs::remove_file(file.with_extension("road.json")).unwrap();
        let mixed = geometry(doc, assets, arms, None).unwrap();
        assert!(mixed.iter().all(|g| !g.blocks));

        let bytes = |gs: &[ArmGeo]| {
            let m = junction_mesh(gs, DVec3::new(150., 150., 69.), None, 8., 0.);
            let names = m
                .textures
                .iter()
                .map(|p| {
                    p.as_ref().map_or(String::new(), |p| {
                        p.file_name().unwrap().to_string_lossy().into_owned()
                    })
                })
                .collect::<Vec<_>>();
            mesh_x(&m, &names).into_bytes()
        };
        // Snapshot made with arm_geo_of, junction_mesh and mesh_x from
        // 72bdd96, before either of the CS1 geometry changes.
        let expected = include_bytes!("fixtures/mixed-upstream.x");
        let actual = bytes(&mixed);
        assert_eq!(actual.len(), expected.len());
        assert_eq!(actual.iter().zip(expected).position(|(a, b)| a != b), None);
    }
    for l in lanes {
        println!("{l:?}");
    }
    let bearing = |l: &LaneEnd| (geo[l.arm].out.round() as i32).rem_euclid(360);
    let mut pairs = Vec::new();
    for (a, b, d) in rails::movements(lanes) {
        println!("incoming to outgoing track on different arm {a:?} -> {b:?}, dir={d}");
        pairs.push((bearing(a), bearing(b)));
    }
    pairs.sort();
    let cars = auto_ways(lanes, arms.len(), false);
    println!("car pairs by class, turn and lane order {cars:?}");
    for (i, p) in paths.iter().enumerate() {
        println!(
            "path {i} kind={} dir={} {:?} -> {:?} radius={} length={} steel={}",
            p.kind,
            p.direction,
            p.seg.start.extend(p.z0),
            p.seg.end().extend(p.z1),
            p.seg.radius,
            p.seg.length,
            p.kind == 2
        );
    }
    let walks = paths.iter().filter(|p| p.kind == 1).count();
    if matches!(case, "missing" | "42c957") {
        assert_eq!(walks, 0, "an open cut has no footway to join");
    } else {
        assert!(walks >= 2, "both outer sidewalks must be present");
    }
    for (i, g) in geo.iter().enumerate() {
        for l in lanes.iter().filter(|l| l.arm == i && l.kind == 1) {
            let x = (l.pos - g.end).truncate().dot(roads::right(g.out));
            assert!(x < -g.left_w || x > g.right_w, "walk inside roadway {l:?}");
        }
    }
    let expected = match case {
        "ebec1c" => vec![(189, 9), (279, 9), (279, 189)],
        "b497c6" => vec![(189, 9)],
        "42c957" => vec![(9, 189), (189, 9)],
        _ => return,
    };
    // Check the final directed graph too. A rejected biarc must not silently
    // remove a movement after pairing.
    let mut actual = Vec::new();
    let rail_ends: Vec<_> = plate.lanes.iter().filter(|l| l.rail.is_some()).collect();
    for a in rail_ends.iter().filter(|l| l.incoming) {
        let mut reachable = vec![a.pos.truncate()];
        let mut cursor = 0;
        while cursor < reachable.len() {
            let p = reachable[cursor];
            cursor += 1;
            for r in paths.iter().filter(|r| r.kind == 2) {
                if r.seg.start.distance(p) < 1e-4
                    && !reachable.iter().any(|q| q.distance(r.seg.end()) < 1e-4)
                {
                    reachable.push(r.seg.end());
                }
            }
        }
        let heading = |l: &LaneEnd| (geo[plate.order[l.arm]].out.round() as i32).rem_euclid(360);
        for b in rail_ends.iter().filter(|l| !l.incoming) {
            if reachable
                .iter()
                .any(|q| q.distance(b.pos.truncate()) < 1e-4)
            {
                actual.push((heading(a), heading(b)));
            }
        }
    }
    actual.sort();
    println!("rail pairs {pairs:?} emitted graph {actual:?} expected {expected:?}");
    assert_eq!(pairs, expected);
    assert_eq!(actual, expected);
    assert!(cars.is_empty() && paths.iter().all(|p| p.kind != 0));
    for (a, b, _) in rails::movements(lanes) {
        for l in [a, b] {
            let off = (l.pos - geo[l.arm].end)
                .truncate()
                .dot(roads::right(geo[l.arm].out));
            if case == "b497c6" && bearing(l) == 9 {
                assert!((off - 1.4).abs() < 0.01);
            }
            if case == "42c957" {
                assert!((off - if l.incoming { -1.5 } else { 1.5 }).abs() < 0.01);
            }
        }
    }
    assert!(paths.iter().any(|p| p.kind == 2));
    for p in paths.iter().filter(|p| p.kind == 2) {
        for d in [0., p.seg.length] {
            let centre = p.seg.point(d);
            for x in [-0.779, 0.779] {
                let head = (centre + roads::right(p.seg.heading_at(d)) * x)
                    .extend(if d == 0. { p.z0 } else { p.z1 } + 0.01);
                assert!(
                    mesh.verts
                        .iter()
                        .any(|v| DVec3::from_array(v.0).distance(head) < 1e-4),
                    "missing rail head at {head:?}"
                );
            }
        }
    }
}

fn generate(case: &'static str, arms: &[(f64, bool, &str, &str, &str)]) {
    let root = tests::test_dir(case);
    let tex = root.join("str_asphdrk.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([80, 80, 80, 255]))
        .save(&tex)
        .unwrap();
    let paving = root.join("str_k_gehweg.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([130, 130, 130, 255]))
        .save(&paving)
        .unwrap();
    let mut xml = String::from(
        r#"<osm version="0.6"><node id="1" lat="0" lon="0"><tag k="ele" v="69"/></node>"#,
    );
    let mut ways = String::new();
    for (i, &(out, end, lanes, name, structure)) in arms.iter().enumerate() {
        let p = roads::dir(out) * 0.0009;
        let id = i + 2;
        let (a, b) = if end { (id, 1) } else { (1, id) };
        let tag = if lanes.contains("Car") {
            r#"<tag k="highway" v="residential"/>"#
        } else {
            r#"<tag k="railway" v="tram"/>"#
        };
        write!(
            xml,
            r#"<node id="{id}" lat="{}" lon="{}"><tag k="ele" v="69"/></node>"#,
            p.y, p.x
        )
        .unwrap();
        write!(ways,r#"<way id="{id}"><nd ref="{a}"/><nd ref="{b}"/>{tag}<tag k="cs1:lanes" v="{lanes}"/><tag k="cs1:type" v="{name}"/><tag k="cs1:structure" v="{structure}"/></way>"#).unwrap();
    }
    xml.push_str(&ways);
    xml.push_str("</osm>");
    println!("{case} {xml}");
    if case == "terrain" {
        xml = xml.replace(r#"v="69""#, r#"v="29""#);
    }
    let ev = Evidence {
        osm: osm::parse_xml(&xml).unwrap(),
        georef: crate::geo::Georef::Local {
            at: DVec2::splat(150.),
            lat: 0.,
            lon: 0.,
            rot: 0.,
        },
        clip: (DVec2::ZERO, DVec2::splat(300.)),
        lidar: None,
    };
    let plan = crate::mapgen::roads::plan(&ev, &Default::default());
    let mut ed = Editor::default();
    let mut doc = crate::selection::tests::flat_map(1);
    if case == "terrain" {
        doc.tiles.insert((0, 0), crate::doc::TileDoc::new_flat(20.));
        ed.follow_ground = true;
    }
    doc.dir = root.join("maps").join(case);
    doc.content_root = Some(root.clone());
    ed.doc = Some(doc);
    ed.content_dir = Some(root.clone());
    let mut assets = Assets::new(root.join("omsi"), root.clone());
    let mut types = StreetTypes {
        make: Some((tex, paving)),
        heights: plan.heights,
        ..Default::default()
    };
    // The mixed legacy snapshot includes material names and UVs from unpainted
    // SLIs. Reproduce that input when checking the byte-for-byte fallback.
    if case == "mixed" {
        types.cs1_markings = crate::street_model::Cs1Markings::None;
    }
    CASE.set(case);
    let r = ed.build_streets(&mut assets, &plan.net, &types);
    CASE.set("");
    if case == "terrain" {
        let doc = ed.doc.as_ref().unwrap();
        let mut count = 0;
        for x in -60..=60 {
            for y in -60..=60 {
                if x * x + y * y > 3600 {
                    continue;
                }
                let p = DVec2::splat(150.) + DVec2::new(x as f64, y as f64) * 0.5;
                assert!(
                    (doc.ground(p) - 20.).abs() < 1e-5,
                    "{p:?} height {}",
                    doc.ground(p)
                );
                count += 1;
            }
        }
        println!("terrain bridge z=29 radius=30 samples={count} min=20 max=20 original=20");
    }
    assert!(TRACED.replace(false), "{r:?}");
    assert_eq!(r.plates + r.joined, 1, "{r:?}");
}
const DOUBLE: &str = "Tram Track Elevated";
const ONE: &str = "Oneway Tram Track Elevated";
#[test]
fn cs1_ebec1c() {
    generate(
        "ebec1c",
        &[
            (189., true, TRAM, DOUBLE, "bridge"),
            (9., false, SINGLE, ONE, "bridge"),
            (279., true, SINGLE, ONE, "bridge"),
        ],
    );
}
#[test]
fn cs1_b497c6() {
    generate(
        "b497c6",
        &[
            (
                9.,
                false,
                SHARED,
                "Small 4 Lane Road with Shared Tram Elevated",
                "bridge",
            ),
            (189., true, SINGLE, ONE, "bridge"),
        ],
    );
}
#[test]
fn cs1_42c957() {
    generate(
        "42c957",
        &[
            (9., false, TRAM, DOUBLE, "bridge"),
            (189., true, SLOPE, "Tram Track Slope", "portal"),
        ],
    );
}

pub(super) fn active() -> bool {
    !CASE.get().is_empty()
}
#[test]
fn cs1_walk_straight() {
    generate(
        "straight",
        &[
            (189., true, TRAM, DOUBLE, "bridge"),
            (9., false, SINGLE, ONE, "bridge"),
            (279., true, SINGLE, ONE, "bridge"),
        ],
    );
}
#[test]
fn cs1_walk_missing() {
    generate(
        "missing",
        &[
            (9., false, TRAM, DOUBLE, "bridge"),
            (189., true, SLOPE, "Tram Track Slope", "portal"),
        ],
    );
}
#[test]
fn cs1_walk_median() {
    generate(
        "median",
        &[
            (9., false, MEDIUM, "Medium Road Tram", ""),
            (189., true, TRAM, "Tram Track", ""),
        ],
    );
}
#[test]
fn cs1_walk_bridge() {
    generate(
        "bridge",
        &[
            (9., false, SHARED, "Shared Tram Elevated", "bridge"),
            (189., true, SINGLE, ONE, "bridge"),
        ],
    );
}
#[test]
fn cs1_walk_width() {
    let wide = TRAM.replace("4.25/1.5", "5/4");
    let narrow = TRAM.replace("4.25/1.5", "4/2");
    generate(
        "width",
        &[
            (9., false, &wide, "Wide", ""),
            (189., true, &narrow, "Narrow", ""),
        ],
    );
}

const BASIC: &str = "Pedestrian/None/2/-7/2;Parking/Car/B/-4/2;Vehicle/Car/B/-1.5/3;Vehicle/Car/F/1.5/3;Parking/Car/F/4/2;Pedestrian/None/2/7/2";
const MONO: &str = "Pedestrian/None/2/-14/4;Parking/Car/B/-10/2;Vehicle/Car/B/-7.5/3;Vehicle/Car/B/-4.5/3;Vehicle/Monorail/B/-1.5/3;None/None/0/0/4;Vehicle/Monorail/F/1.5/3;Vehicle/Car/F/4.5/3;Vehicle/Car/F/7.5/3;Parking/Car/F/10/2;Pedestrian/None/2/14/4";
const WIDE: &str = "Pedestrian/None/2/-12.5/7;Vehicle/Car/B/-4.5/3;Vehicle/Car/B/-1.5/3;None/None/0/0/0;Vehicle/Car/F/1.5/3;Vehicle/Car/F/4.5/3;Pedestrian/None/2/12.5/7";
const BIKE: &str = "Pedestrian/None/2/-7.25/1;Vehicle/Car/F/-4/3;Vehicle/Car/F/-1/3;None/None/0/0/0;Vehicle/Car/F/2/3;Vehicle/Bicycle/F/4.5/2;Pedestrian/None/2/7.25/1";

#[test]
fn cs1_basic_shoulders() {
    generate(
        "basic",
        &[
            (0., false, BASIC, "Basic Road", ""),
            (90., false, BASIC, "Basic Road", ""),
            (180., true, BASIC, "Basic Road", ""),
        ],
    );
}
#[test]
fn cs1_305ecb() {
    generate(
        "305ecb",
        &[
            (0., false, MONO, "Medium Road Monorail", ""),
            (90., false, BIKE, "Small 3 Lane 1 Way Road with Bike", ""),
            (180., true, WIDE, "Medium Road with Wide Sidewalks", ""),
        ],
    );
}

#[test]
fn cs1_mixed_legacy() {
    generate(
        "mixed",
        &[
            (0., false, BASIC, "Basic Road", ""),
            (90., false, MONO, "Medium Road Monorail", ""),
            (180., true, WIDE, "Medium Road with Wide Sidewalks", ""),
        ],
    );
}

#[test]
fn cs1_elevated_two_arm_preserves_terrain() {
    generate(
        "terrain",
        &[
            (
                9.,
                false,
                SHARED,
                "Small 4 Lane Road with Shared Tram Elevated",
                "bridge",
            ),
            (189., true, SINGLE, ONE, "bridge"),
        ],
    );
}

// For local acceptance runs use a clean copy of the source map, never an
// installed map. The manifest describes the exact object-space sections.
thread_local! {
    static AUDIT: std::cell::RefCell<Option<Vec<serde_json::Value>>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn record(
    name: &str,
    centre: DVec3,
    plate: &PlateFrame,
    files: &[String],
    assets: &mut Assets,
) {
    AUDIT.with_borrow_mut(|slot|{
        let Some(rows)=slot else{return};
        let arms=plate.arms.iter().zip(&plate.order).map(|(a,&index)|{
            let file=&files[index];
            let model=assets.spline(file).unwrap();
            let spans=model.def.profiles.iter().flat_map(|p|p.points.windows(2)).map(|q|{
                let (a0,a1)=(-a.vdir*q[0].x as f64,-a.vdir*q[1].x as f64);
                [a0.min(a1),a0.max(a1)]
            }).collect::<Vec<_>>();
            serde_json::json!({"file":file,"blocks":a.blocks,"end":a.end.to_array(),"out":a.out,"left":a.left_w,"right":a.right_w,"spans":spans})
        }).collect::<Vec<_>>();
        rows.push(serde_json::json!({"name":name,"centre":centre.to_array(),"arms":arms}));
    });
}

#[test]
#[ignore = "requires an external OSM, a source map and a fresh output folder"]
fn cs1_audit_map() {
    use std::{env, fs};
    let source = PathBuf::from(env::var_os("CS1_MAP").unwrap());
    let root = PathBuf::from(env::var_os("CS1_OUTPUT").unwrap());
    fs::create_dir(&root).unwrap();
    let roots = crate::install::Roots {
        omsi: root.join("omsi"),
        content: root.clone(),
    };
    let mut doc = Document::load(&roots, &source.join("global.cfg"), |_| {}).unwrap();
    let anchor = crate::geo::GeoFile::load(&source).anchor.unwrap();
    let xml = fs::read_to_string(env::var_os("CS1_OSM").unwrap()).unwrap();
    let origins = doc
        .tiles
        .keys()
        .map(|&k| tile_origin(k))
        .collect::<Vec<_>>();
    let lo = origins.iter().copied().reduce(DVec2::min).unwrap();
    let hi = origins.iter().copied().reduce(DVec2::max).unwrap() + DVec2::splat(300.);
    let ev = Evidence {
        osm: osm::parse_xml(&xml).unwrap(),
        georef: crate::geo::Georef::local(&anchor, 300.),
        clip: (lo, hi),
        lidar: None,
    };
    let plan = crate::mapgen::roads::plan(&ev, &Default::default());
    let junctions = crate::mapgen::junctions::plan(&ev, &Default::default(), &plan);
    let texture = |name: &str, c: u8| {
        if let Some(dir) = env::var_os("CS1_TEXTURES") {
            return PathBuf::from(dir).join(name);
        }
        let p = root.join(name);
        image::RgbImage::from_pixel(64, 64, image::Rgb([c, c, c]))
            .save(&p)
            .unwrap();
        p
    };
    let types = StreetTypes {
        make: Some((
            texture("str_asphdrk.bmp", 80),
            texture("str_k_gehweg.bmp", 160),
        )),
        cs1_height: match env::var("CS1_HEIGHT").as_deref() {
            Ok("terrain") => crate::editor::Cs1Height::Terrain,
            Ok(z) => crate::editor::Cs1Height::Fixed(z.parse().expect("CS1_HEIGHT must be terrain or metres")),
            Err(_) => crate::editor::Cs1Height::Original,
        },
        heights: plan.heights,
        crossings: junctions.crossings,
        ..Default::default()
    };
    let mut ed = Editor::default();
    doc.content_root = Some(root.clone());
    ed.doc = Some(doc);
    ed.content_dir = Some(root.clone());
    ed.follow_ground = true;
    let mut assets = Assets::new(roots.omsi.clone(), root.clone());
    AUDIT.set(Some(vec![]));
    let report = ed.build_streets(&mut assets, &plan.net, &types);
    println!("{report:?}");
    let mut rows = AUDIT.take().unwrap();
    let doc = ed.doc.as_mut().unwrap();
    crate::doc::save(doc).unwrap();
    let doc = Document::load(&roots, &doc.dir.join("global.cfg"), |_| {}).unwrap();
    let original = Document::load(&roots, &source.join("global.cfg"), |_| {}).unwrap();
    for row in &mut rows {
        let c = DVec2::new(
            row["centre"][0].as_f64().unwrap(),
            row["centre"][1].as_f64().unwrap(),
        );
        let (mut low, mut high, mut old_min, mut old_max, mut diff) =
            (f64::MAX, f64::MIN, f64::MAX, f64::MIN, 0f64);
        for x in -60..=60 {
            for y in -60..=60 {
                if x * x + y * y > 3600 {
                    continue;
                }
                let p = c + DVec2::new(x as f64, y as f64) * 0.5;
                let (h, old) = (doc.ground(p), original.ground(p));
                low = low.min(h);
                high = high.max(h);
                old_min = old_min.min(old);
                old_max = old_max.max(old);
                diff = diff.max((h - old).abs());
            }
        }
        row["terrain"] = serde_json::json!([low, high, old_min, old_max, diff]);
    }
    println!("{} instances", rows.len());
    assert!(!rows.is_empty());
    fs::write(
        root.join("junctions.json"),
        serde_json::to_vec_pretty(&rows).unwrap(),
    )
    .unwrap();
}
