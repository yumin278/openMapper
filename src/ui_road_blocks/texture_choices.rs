//! Road Blocks' selectable texture list is independent of automatic stock defaults.
use super::{Path, PathBuf, Roots};
use std::borrow::Cow;

pub(super) struct TextureChoices<'a> {
    roots: &'a Roots,
    global: &'a [PathBuf],
}

impl<'a> TextureChoices<'a> {
    pub(super) fn new(roots: &'a Roots, global: &'a [PathBuf]) -> Self {
        Self { roots, global }
    }

    /// Keep automatic stock defaults using the original catalogue.
    pub(super) fn defaults(&self) -> &[PathBuf] {
        self.global
    }

    /// Called only when a dropdown is open, so a newly created folder is
    /// recognised without scanning its entries on every editor frame.
    pub(super) fn entries(&self) -> Cow<'_, [PathBuf]> {
        let folder = self.roots.content.join("Splines").join("openMapper").join("texture");
        if !folder.is_dir() {
            return Cow::Borrowed(self.global);
        }
        let mut local: Vec<PathBuf> = std::fs::read_dir(&folder)
            .into_iter().flatten().flatten().map(|entry| entry.path())
            .filter(|path| path.is_file() && picture(path))
            .collect();
        local.sort_by_key(|p| name_key(p));
        local.dedup_by_key(|p| name_key(p));
        Cow::Owned(local)
    }
}

fn picture(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ["bmp", "dds", "tga", "png", "jpg"].contains(&ext.to_string_lossy().to_lowercase().as_str())
    })
}

fn name_key(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(tag: &str) -> (PathBuf, Roots) {
        let root = std::env::temp_dir().join(format!("om-local-textures-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let roots = Roots { content: root.join("content"), omsi: root.join("omsi") };
        std::fs::create_dir_all(roots.content.join("Texture")).unwrap();
        std::fs::create_dir_all(roots.omsi.join("Texture")).unwrap();
        (root, roots)
    }

    fn local_folder(roots: &Roots) -> PathBuf {
        roots.content.join("Splines/openMapper/texture")
    }

    fn touch(path: &Path) {
        std::fs::write(path, []).unwrap();
    }

    #[test]
    fn road_blocks_local_textures_only_list_content_folder_pictures() {
        let (root, roots) = fixture("local");
        let folder = local_folder(&roots);
        std::fs::create_dir_all(folder.join("nested")).unwrap();
        std::fs::create_dir_all(roots.omsi.join("Splines/openMapper/texture")).unwrap();
        for name in ["Z.BMP", "a.png", "road_2.dds", "road_10.tga", "B.JPG", "ignore.txt", "road.cfg"] {
            touch(&folder.join(name));
        }
        touch(&folder.join("nested/hidden.bmp"));
        touch(&roots.content.join("Texture/other.bmp"));
        touch(&roots.omsi.join("Splines/openMapper/texture/omsi-only.bmp"));
        let global = crate::assets::spline_textures(&roots);
        let choices = TextureChoices::new(&roots, &global);
        let actual = choices.entries();
        let expected: Vec<_> = ["a.png", "B.JPG", "road_10.tga", "road_2.dds", "Z.BMP"]
            .iter().map(|name| folder.join(name)).collect();
        println!("Global inputs: {global:#?}\nLocal directory: {folder:?}\nExpected dropdown: {expected:#?}\nActual dropdown: {actual:#?}");
        assert_eq!(actual.as_ref(), expected.as_slice());
        assert_eq!(choices.defaults(), global.as_slice());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn road_blocks_local_textures_fallback_only_when_directory_is_absent() {
        let (root, roots) = fixture("fallback");
        let stock = roots.omsi.join("Texture/str_asphdrk.bmp");
        touch(&stock);
        touch(&roots.content.join("Texture/other.png"));
        let omsi_folder = roots.omsi.join("Splines/openMapper/texture");
        std::fs::create_dir_all(&omsi_folder).unwrap();
        touch(&omsi_folder.join("omsi-only.bmp"));
        let global = crate::assets::spline_textures(&roots);
        let choices = TextureChoices::new(&roots, &global);
        println!("Absent Content folder, OMSI folder exists: {:#?}", choices.entries());
        assert_eq!(choices.entries().as_ref(), global.as_slice());
        let folder = local_folder(&roots);
        std::fs::create_dir_all(&folder).unwrap();
        println!("Empty Content folder: {:#?}", choices.entries());
        assert!(choices.entries().is_empty());
        assert_eq!(crate::road_maker::default_roadway_texture(choices.defaults()), Some(stock));
        touch(&folder.join("not-a-picture.txt"));
        assert!(choices.entries().is_empty());
        let local = folder.join("new.bmp");
        touch(&local);
        println!("After adding local picture: {:#?}", choices.entries());
        assert_eq!(choices.entries().as_ref(), &[local]);
        std::fs::remove_dir_all(&folder).unwrap();
        println!("After removing Content folder: {:#?}", choices.entries());
        assert_eq!(choices.entries().as_ref(), global.as_slice());
        std::fs::remove_dir_all(root).unwrap();
    }
}
