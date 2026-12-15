use super::*;
use crate::road_maker::{Direction, Strip};
fn lane(dir: Direction) -> Strip { Strip::Lane { dir, width: 3.0, bus_only: false, path_offset: 0.0, track: None, trolley_wire: false } }
fn foot(offset: f32) -> Strip { Strip::Footway { uv: None, width: 2.0, tex: PathBuf::new(), path: true, height: Some(0.25), path_offset: offset } }
fn median() -> Strip { Strip::Median { outer_height: None, uv: None, width: 1.0, raised: true, tex: PathBuf::new(), height: Some(0.3), track: None } }
#[test]
fn new_and_legacy_drafts_are_blocks() {
    let mut blocks = RoadBlocks::default();
    blocks.open_maker(false);
    let spec = blocks.maker.unwrap();
    assert!(spec.advanced && !spec.strips.is_empty());
    let original = vec![lane(Direction::Fwd), foot(0.5)];
    let old = RoadSpec { advanced: false, strips: original.clone(), ..Default::default() };
    let old: RoadSpec = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    let old = blocks_only(old, false);
    assert!(old.advanced);
    assert_eq!(old.strips, original);
}
#[test]
fn arbitrary_blocks_write_and_reopen() {
    let root = std::env::temp_dir().join(format!("om-road-blocks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let texture = root.join("asphalt.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([70, 70, 70, 255])).save(&texture).unwrap();
    let mut spec = RoadSpec { name: "Blocks".into(), advanced: true, left_hand: Some(false), roadway_tex: texture.clone(), footway_tex: texture, strips: vec![foot(0.5), median(), lane(Direction::Back), lane(Direction::Fwd), median(), foot(0.0)], ..Default::default() };
    let rel = spec.write_in_maker(&root, false, None).unwrap();
    let sli = crate::doc::safe::own_path(&root, &rel);
    assert!(sli.is_file() && sli.with_extension("road.json").is_file());
    let model = omsi_scenery::Spline::load(&sli).unwrap();
    assert_eq!(model.paths.iter().filter(|p| p.kind == 0).count(), 2);
    assert_eq!(model.paths.iter().filter(|p| p.kind == 1).count(), 2);
    let (lo, hi) = spec.strip_positions()[0];
    assert!((model.paths[0].start[0] - ((lo + hi) / 2.0 + 0.5)).abs() < 0.001);
    let mut blocks = RoadBlocks::default();
    blocks.open_import(&sli.with_extension("road.json"), false);
    assert!(blocks.open);
    assert_eq!(blocks.maker.unwrap().strips, spec.strips);
    spec.name = "Inner".into();
    spec.strips = vec![lane(Direction::Back), foot(0.0), median(), Strip::BusBay { width: 3.0 }, lane(Direction::Fwd)];
    let rel = spec.write_in_maker(&root, false, None).unwrap();
    let model = omsi_scenery::Spline::load(&crate::doc::safe::own_path(&root, &rel)).unwrap();
    let bay = spec.bay_path_indices()[0];
    assert_eq!(model.paths[bay].kind, 0);
    assert_eq!(model.paths[bay].direction, 0, "the closest lane is forward");
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn old_footway_json_defaults_to_zero_offset() {
    let old = r#"{"Footway":{"width":2.0,"tex":"","path":true}}"#;
    let strip: Strip = serde_json::from_str(old).unwrap();
    assert!(matches!(strip, Strip::Footway { path_offset: 0.0, .. }));
    assert!(!serde_json::to_string(&strip).unwrap().contains("path_offset"));
}

#[test]
fn a_new_tram_track_takes_the_stock_pictures_when_installed() {
    use crate::road_maker::Track;
    let textures = vec![PathBuf::from("x/TUNNELSCHWARZ.tga"), PathBuf::from("x/ol_trans.TGA"), PathBuf::from("x/RELS.bmp")];
    let (mut track, mut wire, mut pickup): (Option<Track>, PathBuf, PathBuf) = (None, PathBuf::new(), PathBuf::new());
    strip_panel::set_track(&mut track, &mut wire, &mut pickup, true, false, &textures);
    assert_eq!(track, Some(Track { rail_tex: "x/RELS.bmp".into(), ..Default::default() }));
    assert_eq!(wire, PathBuf::from("x/TUNNELSCHWARZ.tga"));
    assert_eq!(pickup, PathBuf::from("x/ol_trans.TGA"));
    // (pictures already chosen are kept; only the empty one is filled)
    let (mut second, mut chosen, mut empty) = (None, PathBuf::from("mine.tga"), PathBuf::new());
    strip_panel::set_track(&mut second, &mut chosen, &mut empty, true, false, &textures);
    assert_eq!(chosen, PathBuf::from("mine.tga"));
    assert_eq!(empty, PathBuf::from("x/ol_trans.TGA"));
    let (mut chosen, mut kept) = (PathBuf::from("a.tga"), PathBuf::from("b.tga"));
    strip_panel::set_track(&mut second, &mut chosen, &mut kept, true, false, &textures);
    assert_eq!((chosen, kept), (PathBuf::from("a.tga"), PathBuf::from("b.tga")));
    // (not the first track: nothing is filled)
    let (mut w, mut p) = (PathBuf::new(), PathBuf::new());
    strip_panel::set_track(&mut second, &mut w, &mut p, true, true, &textures);
    assert!(w.as_os_str().is_empty() && p.as_os_str().is_empty());
    // (nothing installed: empty values, no panic)
    let (mut bare, mut bare_wire, mut bare_pickup) = (None, PathBuf::new(), PathBuf::new());
    strip_panel::set_track(&mut bare, &mut bare_wire, &mut bare_pickup, true, false, &[]);
    assert_eq!(bare, Some(Track::default()));
    assert!(bare_wire.as_os_str().is_empty() && bare_pickup.as_os_str().is_empty());
    strip_panel::set_track(&mut bare, &mut bare_wire, &mut bare_pickup, false, true, &[]);
    assert!(bare.is_none());
}

#[test]
fn map_scoped_generated_roads_are_editable_in_blocks() {
    let root = std::env::temp_dir().join(format!("om-road-blocks-scoped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let map = root.join("maps").join("Map A");
    let spec = RoadSpec { name: "Generated".into(), ..Default::default() };
    let rel = spec.write_generated_type(&root, &map, false).unwrap();
    assert_eq!(rel, r"Splines\openMapper\Map A\Generated.sli");
    let mut drafts = imported_drafts(&root, false);
    assert_eq!(drafts.len(), 1);
    let (found, mut draft, target) = drafts.pop().unwrap();
    assert_eq!(found, rel);
    assert!(draft.advanced && !draft.strips.is_empty());
    assert!(!draft.maker_name_changed(Some(&target)));
    assert_eq!(draft.write_in_maker(&root, false, Some(&target)).unwrap(), rel);
    let path = crate::doc::safe::own_path(&root, &rel);
    let target = MakerTarget::open(rel, path).unwrap();
    draft.name = "Renamed".into();
    assert_eq!(draft.write_in_maker_as_new(&root, false, &target).unwrap(), r"Splines\openMapper\Map A\Renamed.sli");
    std::fs::remove_dir_all(root).unwrap();
}
