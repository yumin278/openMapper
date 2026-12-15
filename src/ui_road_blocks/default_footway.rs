//! Default footway material for newly created Road Blocks drafts.
use super::{RoadSpec, Roots};

/// Empty footway strips inherit the road-wide footway texture. Resolve it only
/// for a new draft: opening an existing road must not change its appearance.
pub(super) fn apply(spec: &mut RoadSpec, roots: &Roots, new_draft: bool) {
    if !new_draft || !spec.footway_tex.as_os_str().is_empty() {
        return;
    }
    let path = roots.content.join("Splines").join("openMapper").join("texture").join("str_side1.bmp");
    if path.is_file() {
        log::info!("road blocks: default footway texture {}", path.display());
        spec.footway_tex = path;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::road_maker::Strip;
    use crate::ui_road_blocks::{blocks_only, RoadBlocks};
    use std::path::{Path, PathBuf};

    fn fixture(tag: &str) -> (PathBuf, Roots) {
        let root = std::env::temp_dir().join(format!("om-default-footway-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let roots = Roots { content: root.join("content"), omsi: root.join("omsi") };
        std::fs::create_dir_all(roots.content.join("Splines/openMapper/texture")).unwrap();
        std::fs::create_dir_all(roots.omsi.join("Splines/openMapper/texture")).unwrap();
        (root, roots)
    }

    fn picture(path: &Path) {
        image::RgbImage::from_pixel(4, 4, image::Rgb([150; 3])).save(path).unwrap();
    }

    #[test]
    fn default_footway_new_draft_inherits_content_picture_and_saves_it() {
        let (root, roots) = fixture("new");
        let side = roots.content.join("Splines/openMapper/texture/str_side1.bmp");
        let asphalt = roots.content.join("Splines/openMapper/texture/asphalt.bmp");
        picture(&side);
        picture(&asphalt);
        let mut blocks = RoadBlocks::default();
        blocks.open_maker(false);
        let mut spec = blocks.maker.take().unwrap();
        spec.name = "Default footway test".into();
        spec.roadway_tex = asphalt;
        let before = spec.sli(false);
        assert!(spec.footway_tex.as_os_str().is_empty());
        apply(&mut spec, &roots, true);
        assert_eq!(spec.footway_tex, side);
        assert_eq!(spec.strips.iter().filter(|s| matches!(s, Strip::Footway { tex, .. } if tex.as_os_str().is_empty())).count(), 2);
        let after = spec.sli(false);
        println!("Before default:\n{before}\nAfter default:\n{after}\nSelected path: {:?}", spec.footway_tex);
        assert!(!before.contains("str_side1.bmp"));
        assert!(after.contains("[texture]\nstr_side1.bmp\n"));
        let rel = spec.write_in_maker(&roots.content, false, None).unwrap();
        let sli = crate::doc::safe::own_path(&roots.content, &rel);
        let json = std::fs::read_to_string(sli.with_extension("road.json")).unwrap();
        let saved = RoadSpec::of(&sli).unwrap();
        println!("Saved sidecar:\n{json}\nReopened .sli:\n{}", saved.sli(false));
        assert_eq!(saved.footway_tex, side);
        assert_eq!(saved.sli(false), after);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn default_footway_never_searches_elsewhere_or_changes_saved_roads() {
        let (root, roots) = fixture("preserve");
        let wrong = roots.omsi.join("Splines/openMapper/texture/str_side1.bmp");
        picture(&wrong);
        let mut spec = blocks_only(RoadSpec::default(), false);
        apply(&mut spec, &roots, true);
        println!("OMSI-only picture: {wrong:?}, selected: {:?}", spec.footway_tex);
        assert!(spec.footway_tex.as_os_str().is_empty());
        let side = roots.content.join("Splines/openMapper/texture/str_side1.bmp");
        picture(&side);
        let old = spec.clone();
        apply(&mut spec, &roots, false);
        println!("Existing blank road before: {old:#?}\nAfter: {spec:#?}");
        assert_eq!(spec, old);
        let custom = roots.content.join("Splines/openMapper/texture/custom.bmp");
        picture(&custom);
        spec.footway_tex = custom.clone();
        let old = spec.clone();
        apply(&mut spec, &roots, true);
        println!("Chosen texture before: {old:#?}\nAfter: {spec:#?}");
        assert_eq!(spec, old);
        assert_eq!(spec.footway_tex, custom);
        std::fs::remove_dir_all(root).unwrap();
    }
}
