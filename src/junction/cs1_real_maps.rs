//! CS1 road-marking acceptance test.
//!
//! Preview part (always runs; no external data needed): writes the 7 requested road types
//! under the openMapper standard and CS1-vanilla marking modes into
//! `target/junction-preview/cs1-marking-road-types/*.png`. That directory is inside the
//! existing `target/junction-preview/` artifact path used by
//! `.github/workflows/upstream-0.3.8-windows.yml`; no workflow changes are needed.
//!
//! Real-map part (opt-in with `CS1_REAL_MAPS=1`): generates the 3 OSM exports with each of
//! the 3 marking modes (9 maps total), prints every generated CS1 road type, its markings
//! and its roadway texture filename, saves the generated maps under
//! `target/junction-preview/cs1-real-maps/`, and writes the full output to
//! `target/junction-preview/cs1-real-maps-report.txt`.
//!
//! OSM files are looked up in `CS1_OSM_DIR`, the crate directory and its parent:
//!   OSMtest-20261212-055352.osm, Haikara-20261213-220812.osm, prompt_cs1_markings_v2.osm
//! Individual overrides: `CS1_OSMTEST_OSM`, `CS1_HAIKARA_OSM`, `CS1_HUJING_OSM`.
//! Optional source map directories (with `global.cfg`):
//!   `CS1_OSMTEST_MAP`, `CS1_HAIKARA_MAP`, `CS1_HUJING_MAP`.
//! Without a source map, a fresh flat map covering the OSM ways' tiles is used.
//! Other optional settings: `CS1_OUTPUT_DIR`, `CS1_TEXTURES`, `CS1_OMSI` (track
//! and structure texture lookup), `CS1_HEIGHT`.
//!
//! Run:
//!   CS1_REAL_MAPS=1 nice -n 10 cargo test --locked -j 1 cs1_real_maps -- --test-threads=1

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use glam::DVec2;

use crate::assets::Assets;
use crate::doc::{tile_of, tile_origin, Document, TileDoc};
use crate::editor::{Cs1Height, Editor, StreetTypes};
use crate::mapgen::{osm, Evidence, Options};
use crate::road_maker::RoadSpec;
use crate::street_model::{Cs1Markings, RawWay};

const ASPHALT_FILE: &str = "str_asphdrk.bmp";
const PAVING_FILE: &str = "str_gehweg02.bmp";

struct PreviewType {
    label: &'static str,
    fallback_note: &'static str,
    slug: &'static str,
    lanes: &'static str,
}

const PREVIEW_TYPES: &[PreviewType] = &[
    PreviewType {
        label: "Basic Road",
        fallback_note: "",
        slug: "basic-road",
        lanes: "Pedestrian/None/2/-7/2;Parking/Car/B/-4/2;Vehicle/Car/B/-1.5/3;Vehicle/Car/F/1.5/3;Parking/Car/F/4/2;Pedestrian/None/2/7/2",
    },
    PreviewType {
        label: "Medium Road Bus",
        fallback_note: "",
        slug: "medium-road-bus",
        // Haikara actual cs1:lanes (not the synthetic BUS test fixture).
        lanes: "Pedestrian/None/2/-14/4;Parking/Car/B/-10/2;TransportVehicle/Car/B/-7.5/3;Vehicle/Car/B/-4.5/3;None/None/0/0/6;Vehicle/Car/F/4.5/3;TransportVehicle/Car/F/7.5/3;Parking/Car/F/10/2;Pedestrian/None/2/14/4",
    },
    PreviewType {
        label: "Large Road with Median",
        fallback_note: " (explicit fallback: Large Road with Tree Median; no exact Large Road with Median exists in the 3 OSM exports)",
        slug: "large-road-with-median-fallback-tree-median",
        // OSMtest actual Large Road with Tree Median.
        lanes: "Pedestrian/None/2/-15/2;Vehicle/Car/B/-9.1/3;Vehicle/Car/B/-6.1/3;Vehicle/Car/B/-3.1/3;None/None/2/0/0;Vehicle/Car/F/3.1/3;Vehicle/Car/F/6.1/3;Vehicle/Car/F/9.1/3;Pedestrian/None/2/15/2",
    },
    PreviewType {
        label: "Oneway Road Tram",
        fallback_note: "",
        slug: "oneway-road-tram",
        lanes: "Pedestrian/None/2/-7/2;Parking/Car/F/-4/2;Vehicle/Car/F/-1.5/3;Vehicle/Car, Tram/F/1.5/3;Parking/Car/F/4/2;Pedestrian/None/2/7/2",
    },
    PreviewType {
        label: "Two Lane Highway Twoway",
        fallback_note: "",
        slug: "two-lane-highway-twoway",
        lanes: "None/None/0/-7.3/2;Vehicle/Car/B/-2.3/3.85;Vehicle/Car/F/2.3/3.85;None/None/0/7.3/2",
    },
    PreviewType {
        label: "Highway",
        fallback_note: "",
        slug: "highway",
        lanes: "None/None/0/-10/2;Vehicle/Car/F/-4/4;Vehicle/Car/F/0/4;None/None/0/0/22;Vehicle/Car/F/4/4;None/None/0/10/2",
    },
    PreviewType {
        label: "Two-Lane Two-Way Hwy with Median",
        fallback_note: "",
        slug: "two-lane-two-way-hwy-with-median",
        lanes: "None/None/0/-9.3/2;Vehicle/Car/B/-4/4;Vehicle/Car/F/4/4;None/None/0/9.3/2",
    },
];

struct MapCase {
    label: &'static str,
    slug: &'static str,
    osm_env: &'static str,
    osm_stems: &'static [&'static str],
    map_env: &'static str,
    map_defaults: &'static [&'static str],
}

const MAP_CASES: &[MapCase] = &[
    MapCase {
        label: "OSMtest",
        slug: "osmtest",
        osm_env: "CS1_OSMTEST_OSM",
        osm_stems: &["OSMtest"],
        map_env: "CS1_OSMTEST_MAP",
        map_defaults: &["../OSMtest"],
    },
    MapCase {
        label: "Haikara",
        slug: "haikara",
        osm_env: "CS1_HAIKARA_OSM",
        osm_stems: &["Haikara"],
        map_env: "CS1_HAIKARA_MAP",
        map_defaults: &["../Haikara"],
    },
    MapCase {
        label: "湖京 (CS1_map / Ocean Pass)",
        slug: "hujing",
        osm_env: "CS1_HUJING_OSM",
        osm_stems: &["prompt_cs1_markings_v2.osm"],
        map_env: "CS1_HUJING_MAP",
        map_defaults: &[
            "../CS1_map",
            "../prompt_cs1_markings_v2",
        ],
    },
];

fn say(report: &mut String, line: impl AsRef<str>) {
    let line = line.as_ref();
    println!("{line}");
    report.push_str(line);
    report.push('\n');
}

fn mode_slug(mode: Cs1Markings) -> &'static str {
    match mode {
        Cs1Markings::None => "none",
        Cs1Markings::Standard => "standard",
        Cs1Markings::Cs1Vanilla => "cs1-vanilla",
    }
}

fn mode_label(mode: Cs1Markings) -> &'static str {
    match mode {
        Cs1Markings::None => "None",
        Cs1Markings::Standard => "Standard",
        Cs1Markings::Cs1Vanilla => "Cs1Vanilla",
    }
}

fn markings_summary(spec: &RoadSpec) -> String {
    if spec.markings.is_empty() {
        return "[]".into();
    }
    let mut s = String::from("[");
    for (i, m) in spec.markings.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        let spacing = match m.spacing {
            Some(v) => format!("{v:.3}"),
            None => "default(0.100)".to_string(),
        };
        write!(
            s,
            "{{x={:.3}, style={:?}, width={:.3}, dash={:.3}, gap={:.3}, spacing={}, color=[{},{},{}]}}",
            m.x,
            m.style,
            m.width,
            m.dash,
            m.gap,
            spacing,
            m.color[0],
            m.color[1],
            m.color[2],
        )
        .unwrap();
    }
    s.push(']');
    s
}

fn ensure_textures(dir: &Path) -> (PathBuf, PathBuf) {
    if let Some(v) = std::env::var_os("CS1_TEXTURES") {
        let d = PathBuf::from(v);
        let a = d.join(ASPHALT_FILE);
        let p = d.join(PAVING_FILE);
        if a.is_file() && p.is_file() {
            return (a, p);
        }
        eprintln!(
            "CS1_TEXTURES={} does not contain both {ASPHALT_FILE} and {PAVING_FILE}; using synthetic textures",
            d.display()
        );
    }
    std::fs::create_dir_all(dir).unwrap();
    let asphalt = dir.join(ASPHALT_FILE);
    let paving = dir.join(PAVING_FILE);
    if !asphalt.is_file() {
        image::RgbImage::from_pixel(64, 64, image::Rgb([80, 80, 80]))
            .save(&asphalt)
            .unwrap();
    }
    if !paving.is_file() {
        image::RgbImage::from_pixel(64, 64, image::Rgb([160, 160, 160]))
            .save(&paving)
            .unwrap();
    }
    (asphalt, paving)
}

fn spec_for_lanes(
    label: &str,
    lanes: &str,
    asphalt: &Path,
    paving: &Path,
    mode: Cs1Markings,
) -> RoadSpec {
    let way = RawWay {
        id: 1,
        tags: [
            ("highway".to_string(), "secondary".to_string()),
            ("cs1:type".to_string(), label.to_string()),
            ("cs1:lanes".to_string(), lanes.to_string()),
        ]
        .into_iter()
        .collect(),
        nodes: vec![1, 2],
        pts: vec![DVec2::new(0.0, 0.0), DVec2::new(0.0, 100.0)],
    };
    let net = crate::street_model::network(&[way]);
    let section = net
        .cs1_sections
        .values()
        .next()
        .expect("one CS1 cross-section");
    section.road_spec_with_bicycles(asphalt, paving, &Default::default(), false, false, mode)
}

fn preview_pngs(preview_root: &Path, report: &mut String) {
    let out = preview_root.join("cs1-marking-road-types");
    std::fs::create_dir_all(&out).unwrap();
    let temp = std::env::temp_dir().join(format!("openmapper-cs1-preview-{}", std::process::id()));
    let (asphalt, paving) = ensure_textures(&temp);
    say(
        report,
        format!(
            "== CS1 road-type roadway texture PNG previews -> {}",
            out.display()
        ),
    );
    say(
        report,
        "Standard = openMapper standard markings; Cs1Vanilla = CS1 original style (Blank Road Builder Vanilla).",
    );
    let mut made = 0usize;
    for ty in PREVIEW_TYPES {
        for mode in [Cs1Markings::Standard, Cs1Markings::Cs1Vanilla] {
            let spec = spec_for_lanes(ty.label, ty.lanes, &asphalt, &paving, mode);
            let img = spec.painted_roadway().unwrap_or_else(|| {
                panic!(
                    "could not paint roadway for {}{}",
                    ty.label, ty.fallback_note
                )
            });
            let png = out.join(format!("{}-{}.png", ty.slug, mode_slug(mode)));
            img.save(&png).unwrap();
            made += 1;
            say(
                report,
                format!(
                    "preview type=\"{}{}\" mode={} spec.name={} marked={} markings={} source_texture={} png={}",
                    ty.label,
                    ty.fallback_note,
                    mode_label(mode),
                    spec.name,
                    spec.marked,
                    markings_summary(&spec),
                    spec.roadway_tex_name(),
                    png.display()
                ),
            );
        }
    }
    assert_eq!(made, PREVIEW_TYPES.len() * 2);
    let _ = std::fs::remove_dir_all(&temp);
    say(report, format!("preview PNGs written: {made}"));
}

fn find_in_dir(dir: &Path, stem: &str) -> Option<PathBuf> {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name().and_then(|s| s.to_str()).is_some_and(|n| {
                    n.starts_with(stem) && n.to_ascii_lowercase().ends_with(".osm")
                })
        })
        .collect();
    names.sort();
    names.into_iter().next()
}

fn find_osm(env_name: &str, stems: &[&str], dirs: &[PathBuf]) -> Option<PathBuf> {
    if let Some(v) = std::env::var_os(env_name) {
        let p = PathBuf::from(v);
        if p.is_file() {
            return Some(p);
        }
        if p.is_dir() {
            for stem in stems {
                if stem.to_ascii_lowercase().ends_with(".osm") {
                    let q = p.join(stem);
                    if q.is_file() {
                        return Some(q);
                    }
                } else if let Some(q) = find_in_dir(&p, stem) {
                    return Some(q);
                }
            }
        }
        panic!(
            "{env_name} must name an existing .osm file or a directory containing one: {}",
            p.display()
        );
    }
    for dir in dirs {
        for stem in stems {
            if stem.to_ascii_lowercase().ends_with(".osm") {
                let q = dir.join(stem);
                if q.is_file() {
                    return Some(q);
                }
            } else if let Some(q) = find_in_dir(dir, stem) {
                return Some(q);
            }
        }
    }
    None
}

fn find_map(env_name: &str, defaults: &[PathBuf]) -> Option<PathBuf> {
    if let Some(v) = std::env::var_os(env_name) {
        let p = PathBuf::from(v);
        let dir = if p.is_file() {
            p.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        } else {
            p
        };
        assert!(
            dir.join("global.cfg").is_file(),
            "{env_name} must name a map folder containing global.cfg: {}",
            dir.display()
        );
        return Some(dir);
    }
    defaults
        .iter()
        .find(|p| p.join("global.cfg").is_file())
        .cloned()
}

#[allow(clippy::too_many_arguments)]
fn generate_one_map(
    case: &MapCase,
    osm_path: &Path,
    source_map: Option<&Path>,
    mode: Cs1Markings,
    height: Cs1Height,
    out_base: &Path,
    asphalt: &Path,
    paving: &Path,
    report: &mut String,
) {
    let label = case.label;
    let root = out_base.join(case.slug).join(mode_slug(mode));
    assert!(!root.exists(), "choose a fresh CS1_OUTPUT_DIR: {}", root.display());
    std::fs::create_dir_all(&root).unwrap();
    let roots = crate::install::Roots {
        omsi: std::env::var_os("CS1_OMSI").map(PathBuf::from).unwrap_or_else(|| root.join("omsi")),
        content: root.clone(),
    };

    let xml = std::fs::read_to_string(osm_path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", osm_path.display()));
    let osm_data =
        osm::parse_xml(&xml).unwrap_or_else(|e| panic!("cannot parse {}: {e}", osm_path.display()));
    let cs1_ways = osm_data
        .ways
        .iter()
        .filter(|w| !w.tag("cs1:lanes").is_empty())
        .count();

    let default_anchor = crate::geo::Anchor {
        tile: [0, 0],
        lat: 0.0,
        lon: 0.0,
        rotation: 0.0,
        scale: 1.0,
    };
    let anchor = source_map
        .and_then(|src| crate::geo::GeoFile::load(src).anchor)
        .unwrap_or(default_anchor);
    let georef = crate::geo::Georef::local(&anchor, crate::doc::tile_size());

    let mut doc = if let Some(src) = source_map {
        let copy = root.join("maps").join(src.file_name().unwrap());
        crate::doc::save::copy_missing(src, &copy).unwrap();
        Document::load(&roots, &copy.join("global.cfg"), |_| {})
            .unwrap_or_else(|e| panic!("cannot load source map {}: {e}", src.display()))
    } else {
        let mut keys = BTreeSet::new();
        for w in &osm_data.ways {
            let mut prev: Option<DVec2> = None;
            for pt in &w.pts {
                let p = georef.world(pt.0, pt.1);
                keys.insert(tile_of(p));
                if let Some(q) = prev {
                    let len = (p - q).length();
                    let n = ((len / 120.0).ceil() as usize).max(1);
                    for i in 1..n {
                        let t = i as f64 / n as f64;
                        keys.insert(tile_of(q + (p - q) * t));
                    }
                }
                prev = Some(p);
            }
        }
        if keys.is_empty() {
            keys.insert((0, 0));
        }
        let mut d = crate::selection::tests::flat_map(1);
        d.tiles.clear();
        d.order.clear();
        for k in keys {
            d.tiles.insert(k, TileDoc::new_flat(0.0));
            d.order.push(k);
        }
        let map_folder = format!("CS1_Marks_{}", case.slug);
        d.dir = root.join("maps").join(&map_folder);
        d.content_root = Some(root.clone());
        d.global.name = map_folder.clone();
        d.global.friendly_name = map_folder;
        d.global_dirty = true;
        d
    };
    doc.content_root = Some(root.clone());
    let map_dir = doc.dir.clone();

    let origins: Vec<DVec2> = doc.tiles.keys().map(|&k| tile_origin(k)).collect();
    let lo = origins
        .iter()
        .copied()
        .reduce(DVec2::min)
        .unwrap_or(DVec2::ZERO);
    let hi = origins
        .iter()
        .copied()
        .reduce(DVec2::max)
        .unwrap_or(DVec2::ZERO)
        + DVec2::splat(crate::doc::tile_size());

    say(report, "");
    say(
        report,
        format!(
            "== map={label} mode={} ({}) osm={} ways={} cs1_ways={} tiles={} source_map={} output={}",
            mode_label(mode),
            mode_slug(mode),
            osm_path.display(),
            osm_data.ways.len(),
            cs1_ways,
            doc.tiles.len(),
            source_map.map(|p| p.display().to_string()).unwrap_or_else(|| "<flat map covering OSM ways>".into()),
            map_dir.display(),
        ),
    );

    let ev = Evidence {
        osm: osm_data,
        georef,
        clip: (lo, hi),
        lidar: None,
    };
    let opt = Options {
        cs1_markings: mode,
        ..Default::default()
    };
    let roads = crate::mapgen::roads::plan(&ev, &opt);
    let junctions = crate::mapgen::junctions::plan(&ev, &opt, &roads);
    let types = StreetTypes {
        make: Some((asphalt.to_path_buf(), paving.to_path_buf())),
        cs1_height: height,
        cs1_markings: mode,
        heights: roads.heights.clone(),
        crossings: junctions.crossings,
        ..Default::default()
    };
    let mut ed = Editor::default();
    ed.doc = Some(doc);
    ed.content_dir = Some(root.clone());
    ed.follow_ground = true;
    let mut assets = Assets::new(roots.omsi.clone(), root.clone());
    let street_report = ed.build_streets(&mut assets, &roads.net, &types);
    say(
        report,
        format!(
            "report: streets={} pieces={} plates={} lit={} merges={} merges_found={} paths={} aprons={} hardstanding={} skipped={} bicycle_lanes_without_paths={}",
            street_report.streets,
            street_report.pieces,
            street_report.plates,
            street_report.lit,
            street_report.merges,
            street_report.merges_found,
            street_report.paths,
            street_report.aprons,
            street_report.hardstanding.len(),
            street_report.skipped.len(),
            street_report.bicycle_lanes_without_paths,
        ),
    );
    for why in &street_report.skipped {
        say(report, format!("  skipped: {why}"));
    }

    let mut files = BTreeSet::new();
    {
        let doc = ed.doc.as_ref().unwrap();
        for t in doc.tiles.values() {
            for s in &t.tile.splines {
                if !s.deleted && s.file.rsplit(['/', '\\']).next().is_some_and(|n|
                    n.starts_with("cs1_") && !n.ends_with("_wire.sli")) {
                    files.insert(s.file.clone());
                }
            }
        }
    }
    let doc = ed.doc.as_mut().unwrap();
    let map_left_hand = doc.global.left_hand_traffic;
    crate::doc::save(doc).unwrap_or_else(|e| panic!("cannot save map {}: {e}", map_dir.display()));

    assert!(
        !files.is_empty(),
        "no road splines were generated for {label} / {}",
        mode_label(mode)
    );
    say(
        report,
        format!("generated CS1 road types ({}):", files.len()),
    );
    for rel in files {
        let path = crate::doc::safe::own_path(&root, &rel);
        let spec = RoadSpec::of_with_traffic(&path, map_left_hand).expect("CS1 road.json");
        assert_eq!(spec.marked, mode != Cs1Markings::None, "{rel}");
        let tex = spec.roadway_tex_name();
        let sli = omsi_scenery::Spline::load(&path).unwrap();
        assert!(sli.textures.iter().any(|t| t.file.eq_ignore_ascii_case(&tex)), "{rel}: {tex}");
        assert!(path.parent().unwrap().join("texture").join(&tex).is_file(), "{rel}: {tex}");
        say(report, format!("  type file={rel}"));
        say(
            report,
            format!(
                "    name={} marked={} markings={} roadway_texture={}",
                spec.name,
                spec.marked,
                markings_summary(&spec),
                tex,
            ),
        );
    }
}

fn run_real_maps(preview_root: &Path, report: &mut String) {
    let flag = std::env::var("CS1_REAL_MAPS").unwrap_or_default();
    if flag.is_empty() || flag == "0" || flag.eq_ignore_ascii_case("false") {
        say(
            report,
            "cs1_real_maps: CS1_REAL_MAPS is not set; skipped the 9 real-map generations (preview PNGs only).",
        );
        return;
    }
    let out_base = std::env::var_os("CS1_OUTPUT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| preview_root.join("cs1-real-maps"));
    std::fs::create_dir_all(&out_base).unwrap();
    let out_base = out_base.canonicalize().unwrap();

    let mut dirs = Vec::new();
    if let Some(d) = std::env::var_os("CS1_OSM_DIR") {
        dirs.push(PathBuf::from(d));
    }
    dirs.push(PathBuf::from("."));
    dirs.push(PathBuf::from(".."));
    let height = match std::env::var("CS1_HEIGHT").as_deref() {
        Ok("terrain") => Cs1Height::Terrain,
        Ok(z) => Cs1Height::Fixed(
            z.parse::<f64>()
                .expect("CS1_HEIGHT must be terrain or metres"),
        ),
        Err(_) => Cs1Height::Original,
    };
    let (asphalt, paving) = ensure_textures(&out_base.join("_textures"));

    say(
        report,
        format!(
            "== CS1 real-map acceptance: 3 OSM exports x 3 marking modes = 9 maps -> {}",
            out_base.display()
        ),
    );
    for case in MAP_CASES {
        let osm_path = find_osm(case.osm_env, case.osm_stems, &dirs).unwrap_or_else(|| {
            panic!(
                "missing OSM export for {}: looked in {:?}; set {} or CS1_OSM_DIR",
                case.label, dirs, case.osm_env
            )
        });
        let defaults: Vec<PathBuf> = case.map_defaults.iter().map(PathBuf::from).collect();
        let source_map = find_map(case.map_env, &defaults);
        say(
            report,
            format!(
                "map source {}: osm={} source_map={}",
                case.label,
                osm_path.display(),
                source_map
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "<fresh flat map>".into()),
            ),
        );
        for mode in [
            Cs1Markings::None,
            Cs1Markings::Standard,
            Cs1Markings::Cs1Vanilla,
        ] {
            generate_one_map(
                case,
                &osm_path,
                source_map.as_deref(),
                mode,
                height,
                &out_base,
                &asphalt,
                &paving,
                report,
            );
        }
    }
    say(
        report,
        format!(
            "== CS1 real-map acceptance complete: 9 maps under {}",
            out_base.display()
        ),
    );
}

#[test]
fn cs1_real_maps() {
    let preview_root = PathBuf::from("target").join("junction-preview");
    std::fs::create_dir_all(&preview_root).unwrap();
    let report_path = preview_root.join("cs1-real-maps-report.txt");
    let mut report = String::new();
    say(
        &mut report,
        "openMapper CS1 road-marking acceptance (cs1_real_maps)",
    );
    preview_pngs(&preview_root, &mut report);
    run_real_maps(&preview_root, &mut report);
    std::fs::write(&report_path, &report).unwrap();
    println!("report written: {}", report_path.display());
}
