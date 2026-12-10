use super::*;

const SEASONS: [&str; 6] = [
    "Spring",
    "Fall",
    "Winter",
    "WinterSnow",
    "WinterSnowfall",
    "SummerDry",
];

pub(super) fn copy_texture(source: &Path, dest: &Path) -> anyhow::Result<()> {
    if source.parent() == Some(dest) {
        return Ok(());
    }
    let target = dest.join(source.file_name().unwrap());
    copy(source, &target)?;
    for ext in ["cfg", "surf"] {
        let appended = |path: &Path| {
            let mut sidecar = path.as_os_str().to_owned();
            sidecar.push(format!(".{ext}"));
            PathBuf::from(sidecar)
        };
        copy_if_exists(&appended(source), &appended(&target))?;
    }
    Ok(())
}

pub(super) fn copy_variants(spec: &RoadSpec, source: &Path, dest: &Path) -> anyhow::Result<()> {
    let parent = source.parent().unwrap();
    let name = source.file_name().unwrap();
    for season in SEASONS {
        let variant = crate::doc::safe::own_path(parent, season).join(name);
        if !variant.is_file() {
            continue;
        }
        let folder = crate::doc::safe::own_path(dest, season);
        std::fs::create_dir_all(&folder)?;
        copy_texture(&variant, &folder)?;
        if spec.marked && source == spec.roadway_tex {
            if let Some(img) = spec.paint_roadway_from(&variant) {
                save_painted(spec, img, &variant, &folder)?;
            } else {
                log::warn!(
                    "road maker: unreadable optional seasonal roadway texture {}",
                    variant.display()
                );
            }
        }
    }
    Ok(())
}

pub(super) fn paint(spec: &RoadSpec, source: &Path, dest: &Path) -> anyhow::Result<()> {
    let img = spec.paint_roadway_from(source).ok_or_else(|| {
        anyhow::anyhow!(crate::i18n::tr(
            "The roadway texture could not be read",
            "Не удалось прочитать текстуру проезжей части"
        ))
    })?;
    save_painted(spec, img, source, dest)
}

fn save_painted(
    spec: &RoadSpec,
    img: image::RgbaImage,
    source: &Path,
    dest: &Path,
) -> anyhow::Result<()> {
    let target = dest.join(spec.roadway_tex_name());
    image::DynamicImage::ImageRgba8(img)
        .to_rgb8()
        .save(&target)?;
    log::info!(
        "road maker: painted {} -> {}",
        source.display(),
        target.display()
    );
    Ok(())
}

fn copy_if_exists(source: &Path, target: &Path) -> anyhow::Result<()> {
    if source.is_file() {
        copy(source, target)?;
    }
    Ok(())
}

fn copy(source: &Path, target: &Path) -> anyhow::Result<()> {
    std::fs::copy(source, target)?;
    log::info!(
        "road maker: copied {} -> {}",
        source.display(),
        target.display()
    );
    Ok(())
}
