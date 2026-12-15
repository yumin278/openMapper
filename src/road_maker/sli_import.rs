//! Infer a strip layout from the cross section of an existing spline.

use std::io::Write;

use anyhow::{Context, Result, ensure};
use omsi_scenery::Spline;

use super::{Direction, HeightSpan, RoadSpec, Strip};
use crate::i18n::tr;
use crate::install::Roots;
use std::path::{Path, PathBuf};

const EPS: f32 = 0.005;
pub(super) fn invalid_paths() -> &'static str {
    tr(
        "The vehicle path data or directions cannot be represented",
        "Данные или направления автомобильных путей невозможно представить"
    )
}

/// One horizontal approximation of a source interval, in source coordinates.
#[derive(Clone, Copy, Debug)]
struct Band {
    lo: f32,
    hi: f32,
    h: f32,
    texture: Option<usize>,
    covered: bool,
    flat: bool,
}

fn bands_for_segment(out: &mut Vec<Band>, x0: f32, x1: f32, z0: f32, z1: f32, texture: Option<usize>) {
    if x0 == x1 { return; }
    let (lo, hi, h0, h1) = if x0 < x1 { (x0, x1, z0, z1) } else { (x1, x0, z1, z0) };
    let flat = (h0 - h1).abs() <= EPS;
    if flat {
        out.push(Band { lo, hi, h: (h0 + h1) / 2.0, texture, covered: true, flat });
    } else {
        let mid = lo + (hi - lo) / 2.0;
        out.push(Band { lo, hi: mid, h: h0, texture, covered: true, flat });
        out.push(Band { lo: mid, hi, h: h1, texture, covered: true, flat });
    }
}

fn at(bands: &[Band], x: f32) -> Option<Band> {
    bands.iter().copied().find(|b| x >= b.lo && x <= b.hi)
}

/// Partition the whole source. Render geometry takes precedence over the collision
/// profile, but the latter is retained independently for output.
fn section_bands(spline: &Spline) -> Result<(Vec<Band>, Vec<HeightSpan>)> {
    let mut render = Vec::new();
    let mut collision = Vec::new();
    let mut borders = Vec::new();
    for profile in &spline.profiles {
        for p in &profile.points {
            ensure!(p.x.is_finite() && p.z.is_finite(), "{}", invalid_paths());
            borders.push(p.x);
        }
        for pair in profile.points.windows(2) {
            bands_for_segment(&mut render, pair[0].x, pair[1].x, pair[0].z, pair[1].z, Some(profile.texture));
        }
    }
    for p in &spline.height_profiles {
        ensure!([p.x0, p.x1, p.z0, p.z1].iter().all(|v| v.is_finite()), "{}", invalid_paths());
        borders.extend([p.x0, p.x1]);
        bands_for_segment(&mut collision, p.x0, p.x1, p.z0, p.z1, None);
    }
    borders.extend(render.iter().chain(&collision).flat_map(|b| [b.lo, b.hi]));
    for p in &spline.paths {
        // Path centres outside the render/height data still belong to the full extent.
        let lo = borders.iter().copied().reduce(f32::min);
        let hi = borders.iter().copied().reduce(f32::max);
        if lo.is_none_or(|x| p.start[0] < x) || hi.is_none_or(|x| p.start[0] > x) {
            borders.push(p.start[0]);
        }
    }
    borders.sort_by(f32::total_cmp);
    borders.dedup();
    let mut section: Vec<Band> = Vec::new();
    let mut heights: Vec<HeightSpan> = Vec::new();
    for pair in borders.windows(2) {
        let (lo, hi) = (pair[0], pair[1]);
        if hi <= lo { continue; }
        let x = lo + (hi - lo) / 2.0;
        let hit = at(&render, x).or_else(|| at(&collision, x));
        let band = match hit {
            Some(b) => Band { lo, hi, ..b },
            None => {
                let left = render.iter().chain(&collision).filter(|b| b.hi <= lo)
                    .max_by(|a,b| a.hi.total_cmp(&b.hi)).map(|b| b.h);
                let right = render.iter().chain(&collision).filter(|b| b.lo >= hi)
                    .min_by(|a,b| a.lo.total_cmp(&b.lo)).map(|b| b.h);
                let h = match (left,right) {
                    (Some(a),Some(b)) => a.min(b),
                    (Some(a),None) | (None,Some(a)) => a,
                    _ => super::ROAD_H,
                };
                log::warn!("road maker: filled cross-section gap {:.3}..{:.3} at {:.3} m", lo, hi, h);
                Band { lo, hi, h, texture: None, covered: false, flat: false }
            }
        };
        let z = at(&collision, x).map_or(band.h, |b| b.h);
        match heights.last_mut() {
            Some(last) if (last.z - z).abs() <= EPS && last.x1 == lo => last.x1 = hi,
            _ => heights.push(HeightSpan { x0: lo, x1: hi, z }),
        }
        section.push(band);
    }
    // The same material and height may be split by unrelated height-profile endpoints.
    // Only merge segments without paths; preserve the actual paved span of a footway.
    let has_path = |b: &Band| spline.paths.iter().any(|p| p.start[0] >= b.lo && p.start[0] < b.hi);
    let mut merged: Vec<Band> = Vec::new();
    for b in section {
        match merged.last_mut() {
            Some(last) if last.hi == b.lo && (last.h - b.h).abs() <= EPS
                && last.texture == b.texture && last.covered == b.covered
                && last.flat == b.flat && !has_path(last) && !has_path(&b) => last.hi = b.hi,
            _ => merged.push(b),
        }
    }
    Ok((merged, heights))
}

/// Only create the sidecar. In particular, do not use the maker's normal road writer.
#[cfg(test)]
pub(crate) fn create(roots: &Roots, rel: &str, name: String, map_left_hand: bool) -> Result<PathBuf> {
    create_with_report(roots, rel, name, map_left_hand).map(|(path, _)| path)
}

pub(crate) fn create_with_report(
    roots: &Roots,
    rel: &str,
    name: String,
    map_left_hand: bool,
) -> Result<(PathBuf, Vec<String>)> {
    let source = roots.resolve(rel);
    ensure!(
        source.is_file()
            && source
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sli")),
        tr(
            "The source must be a local SLI file",
            "Источник должен быть локальным файлом SLI"
        )
    );
    let spline = Spline::load(&source)?;
    let dirs = crate::assets::texture_dirs(&roots.omsi, &roots.content, source.parent().unwrap_or(Path::new(".")));
    let (mut spec, missing) = infer_section(&spline, name, map_left_hand, |name| {
        super::find_named_texture_in_dirs(name, &dirs)
    })?;
    // Every road the maker writes starts on the stock plain asphalt; without it the maker
    // warns and the user chooses a roadway picture by hand.
    match stock_roadway_texture(&source, roots) {
        Some(found) => {
            log::info!(
                "road maker: imported road uses the default roadway texture {}",
                found.display()
            );
            spec.roadway_tex = found;
        }
        None => log::warn!(
            "road maker: {} is missing from the texture folders; the roadway texture must be chosen by hand",
            super::DEFAULT_ROADWAY_TEX
        ),
    }
    let mut json = serde_json::to_value(&spec)?;
    for field in RoadSpec::LEGACY_FIELDS {
        json.as_object_mut().unwrap().remove(field);
    }
    let bytes = serde_json::to_vec_pretty(&json)?;
    // Import is a JSON-only Road Maker draft, not a sidecar for the original SLI.
    // The user explicitly creates the new spline later in the maker.
    let rel = spec.maker_filename(None);
    let draft_sli = crate::doc::safe::own_path(&roots.content, &rel);
    ensure!(
        !draft_sli.try_exists()?,
        "{}",
        tr("Another road already uses this file: {file}", "Этот файл уже используется другой дорогой: {file}")
            .replace("{file}", &rel)
    );
    let path = draft_sli.with_extension("road.json");
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::File::create_new(&path)?.write_all(&bytes)?;
    Ok((path, missing))
}

/// The stock asphalt for an imported road: by its exact name (case-insensitive) in the
/// source's texture folders first, then in the spline texture folders the maker offers (the
/// stock asphalt is often only in another installed spline's folder, e.g.
/// `Splines\Marcel\texture`). An explicit texture path the source names is not consulted:
/// imported roads start on the maker's stock asphalt like every other road.
pub(super) fn stock_roadway_texture(source: &Path, roots: &Roots) -> Option<PathBuf> {
    let dirs = crate::assets::texture_dirs(
        &roots.omsi,
        &roots.content,
        source.parent().unwrap_or(Path::new(".")),
    );
    super::find_named_texture_in_dirs(super::DEFAULT_ROADWAY_TEX, &dirs).or_else(|| {
        super::find_named_texture(&crate::assets::spline_textures(roots), super::DEFAULT_ROADWAY_TEX)
    })
}

/// Infer the complete physical section. Material lookup is injected so tests can parse
/// raw SLI text without a filesystem installation.
#[cfg(test)]
fn infer(spline: &Spline, name: String, map_left_hand: bool) -> Result<RoadSpec> {
    infer_section(spline, name, map_left_hand, |_| None).map(|(spec, _)| spec)
}

fn infer_section(
    spline: &Spline,
    name: String,
    map_left_hand: bool,
    lookup: impl Fn(&str) -> Option<PathBuf>,
) -> Result<(RoadSpec, Vec<String>)> {
    let no_surface = tr("A vehicle path has no matching flat road surface", "Для автомобильного пути не найдено ровное дорожное покрытие");
    for p in &spline.paths {
        ensure!(matches!(p.kind, 0 | 1), "{}: kind {} at x={}", tr("Unsupported path", "Неподдерживаемый путь"), p.kind, p.start[0]);
        ensure!(p.start.iter().all(|v| v.is_finite()) && p.width.is_finite() && p.width > 0.0
            && (if p.kind == 0 { matches!(p.direction, 0 | 1) } else { matches!(p.direction, 0 | 1 | 2) }), "{}", invalid_paths());
        if p.kind == 0 { ensure!((p.start[2] - super::ROAD_H).abs() <= EPS, "{}", no_surface); }
    }
    let mut vehicles: Vec<_> = spline.paths.iter().filter(|p| p.kind == 0).collect();
    ensure!(!vehicles.is_empty(), "{}", invalid_paths());
    vehicles.sort_by(|a,b| a.start[0].total_cmp(&b.start[0]));
    ensure!(vehicles.windows(2).all(|p| p[0].start[0] < p[1].start[0]), "{}", invalid_paths());

    let (raw_bands, mut source_height_profile) = section_bands(spline)?;
    let left = raw_bands.first().context(no_surface)?.lo;
    let right = raw_bands.last().context(no_surface)?.hi;
    let source_x_origin = left + (right - left) / 2.0;
    // When pedestrian and vehicle paths share one level profile, split between them
    // rather than silently discarding either kind. All other profile boundaries stay.
    let mut bands = Vec::new();
    for band in raw_bands {
        let mut paths: Vec<_> = spline.paths.iter().filter(|p| p.start[0] >= band.lo && (p.start[0] < band.hi || (band.hi == right && p.start[0] == right))).collect();
        paths.sort_by(|a,b| a.start[0].total_cmp(&b.start[0]));
        let mut lo = band.lo;
        for pair in paths.windows(2) {
            if pair[0].kind != pair[1].kind {
                ensure!(pair[0].start[0] < pair[1].start[0], "{}", invalid_paths());
                let hi = (pair[0].start[0] + pair[1].start[0]) / 2.0;
                if hi > lo && hi < band.hi {
                    bands.push(Band { lo, hi, ..band });
                    lo = hi;
                }
            }
        }
        bands.push(Band { lo, ..band });
    }
    let assign = |x: f32| bands.iter().position(|b| x >= b.lo && (x < b.hi || (b.hi == right && x == right)));
    let mut vehicle_counts = vec![0usize; bands.len()];
    let mut ped_counts = vec![0usize; bands.len()];
    for p in &vehicles {
        let i = assign(p.start[0]).context(no_surface)?;
        ensure!(bands[i].covered && bands[i].flat && (bands[i].h - super::ROAD_H).abs() <= EPS, "{}", no_surface);
        vehicle_counts[i] += 1;
    }
    for p in spline.paths.iter().filter(|p| p.kind == 1) {
        let i = assign(p.start[0]).context(invalid_paths())?;
        ped_counts[i] += 1;
    }
    let mut missing = Vec::new();
    let mut material = |index: Option<usize>| -> PathBuf {
        let Some(index) = index else { return PathBuf::new() };
        let Some(texture) = spline.textures.get(index) else { return PathBuf::new() };
        if texture.file.is_empty() { return PathBuf::new() }
        match lookup(&texture.file) {
            Some(path) => path,
            None => {
                if !missing.contains(&texture.file) {
                    log::warn!("road maker: missing imported texture {}", texture.file);
                    missing.push(texture.file.clone());
                }
                PathBuf::new()
            }
        }
    };
    let shoulder = |width| Strip::Median { outer_height: None, uv: None, width, raised: false, tex: PathBuf::new(), height: None, track: None };
    let road_band = |i: usize| bands[i].covered && bands[i].flat && (bands[i].h - super::ROAD_H).abs() <= EPS && ped_counts[i] == 0;
    let mut strips = Vec::new();
    let mut i = 0;
    while i < bands.len() {
        let b = bands[i];
        if ped_counts[i] > 0 {
            let mut paths: Vec<_> = spline.paths.iter().filter(|p| p.kind == 1 && assign(p.start[0]) == Some(i)).collect();
            paths.sort_by(|a,b| a.start[0].total_cmp(&b.start[0]));
            let mut lo = b.lo;
            for (j,p) in paths.iter().enumerate() {
                let hi = paths.get(j+1).map_or(b.hi, |q| (p.start[0]+q.start[0])/2.0);
                let width = hi-lo;
                ensure!(width > 0.0, "{}", invalid_paths());
                if (width*0.4-p.width).abs() > 0.001 {
                    log::info!("road maker: footway path x={:.3} source width {:.3}, output {:.3}", p.start[0], p.width, width*0.4);
                }
                if (b.h-p.start[2]).abs() > EPS {
                    log::info!("road maker: footway path x={:.3} source height {:.3}, output {:.3}", p.start[0], p.start[2], b.h);
                }
                strips.push(Strip::Footway { uv: None, width, tex: material(b.texture), path: true, height: Some(b.h), path_offset: p.start[0]-(lo+hi)/2.0 });
                lo = hi;
            }
            i += 1;
            continue;
        }
        if road_band(i) {
            let end = i + (i..bands.len()).take_while(|&j| road_band(j)).count();
            if vehicle_counts[i..end].iter().sum::<usize>() > 0 {
                let lo = b.lo;
                let hi = bands[end-1].hi;
                let paths: Vec<_> = vehicles.iter().copied().filter(|p| assign(p.start[0]).is_some_and(|j| j >= i && j < end)).collect();
                let borders: Vec<_> = paths.windows(2).map(|pq| pq[0].start[0] + (pq[1].start[0]-pq[0].start[0]) * pq[0].width / (pq[0].width+pq[1].width)).collect();
                let first = paths[0];
                let last = paths[paths.len()-1];
                let (want_lo, want_hi) = if paths.len() == 1 {
                    (first.start[0]-first.width/0.9/2.0, first.start[0]+first.width/0.9/2.0)
                } else {
                    let a = borders[0];
                    let z = *borders.last().unwrap();
                    (a-(first.width/0.9).max(2.0*(a-first.start[0])), z+(last.width/0.9).max(2.0*(last.start[0]-z)))
                };
                let lane_lo = want_lo.max(lo);
                let lane_hi = want_hi.min(hi);
                if lane_lo != want_lo || lane_hi != want_hi {
                    log::info!("road maker: lane extent {:.3}..{:.3} clipped to {:.3}..{:.3}", want_lo, want_hi, lane_lo, lane_hi);
                }
                if lane_lo > lo { strips.push(shoulder(lane_lo-lo)); }
                let mut edge = lane_lo;
                for (j,p) in paths.iter().enumerate() {
                    let next = borders.get(j).copied().unwrap_or(lane_hi);
                    let width = next-edge;
                    ensure!(width > 0.0, "{}", invalid_paths());
                    let offset = p.start[0]-(edge+next)/2.0;
                    if (width*0.9-p.width).abs() > 0.001 {
                        log::info!("road maker: vehicle path x={:.3} source width {:.3}, output {:.3}", p.start[0], p.width, width*0.9);
                    }
                    strips.push(Strip::Lane { dir: if p.direction == 0 { Direction::Fwd } else { Direction::Back }, width, bus_only: false, path_offset: offset, track: None, trolley_wire: false });
                    edge = next;
                }
                if hi > edge { strips.push(shoulder(hi-edge)); }
                i = end;
                continue;
            }
        }
        strips.push(Strip::Median { outer_height: None, uv: None, width: b.hi-b.lo, raised: b.covered && b.h > super::ROAD_H + EPS, tex: material(b.texture), height: Some(b.h), track: None });
        i += 1;
    }
    let first = vehicles[0];
    let last = vehicles[vehicles.len()-1];
    let left_hand = if first.direction == last.direction { map_left_hand } else { first.direction == 0 };
    let mut spec = RoadSpec { imported_sli: true, source_x_origin, advanced: true, left_hand: Some(left_hand), name, strips, ..Default::default() };
    // The strip coordinate system is centred on its roadway, not its full section.
    let positions = spec.strip_positions();
    let layout_centre = super::structures::midpoint(&positions);
    let shift = layout_centre - source_x_origin;
    for h in &mut source_height_profile { h.x0 += shift; h.x1 += shift; }
    spec.source_height_profile = source_height_profile;
    spec.validate().map_err(anyhow::Error::msg)?;
    Ok((spec, missing))
}

#[cfg(test)]
pub(crate) fn wilhelm2_test_spec() -> RoadSpec {
    let text = include_str!("../../tests/fixtures/sli-marcel/Hstr_6spur_Wilhelm2.sli");
    let spline = Spline::parse(&omsi_cfg::CfgFile::from_str("Wilhelm2.sli", text));
    infer(&spline, "Wilhelm2".into(), false).unwrap()
}

#[cfg(test)]
mod marcel_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::road_maker::MakerTarget;

    #[test]
    fn road_maker_sli_import_fills_gaps_and_accepts_dividers() {
        let sides = "\
            [heightprofile]\n-3\n-1\n0.1\n0.1\n\
            [heightprofile]\n1\n3\n0.1\n0.1\n\
            [profile]\n0\n[profilepnt]\n-3\n0.1\n0\n1\n[profilepnt]\n-1\n0.1\n1\n1\n\
            [profile]\n0\n[profilepnt]\n1\n0.1\n0\n1\n[profilepnt]\n3\n0.1\n1\n1\n\
            [path]\n0\n-2\n0.1\n2\n1\n[path]\n0\n2\n0.1\n2\n0\n";
        let collision = "[heightprofile]\n-1\n1\n0.25\n0.25\n";
        let sloped = "[profile]\n0\n[profilepnt]\n-1\n0.25\n0\n1\n[profilepnt]\n1\n0.20\n1\n1\n";
        for centre in [collision.to_string(), format!("{collision}{sloped}"), String::new()] {
            let text = format!("[texture]\nasphalt.bmp\n{sides}{centre}");
            let spline = Spline::parse(&omsi_cfg::CfgFile::from_str("divider.sli", &text));
            let spec = infer(&spline, "Divider".into(), false).unwrap();
            println!("{text}\\nImported: {:?}", spec.strips);
            assert!(spec.strips.iter().any(|s| matches!(s, Strip::Median { .. })));
            assert!((spec.total_width() - 6.0).abs() <= 0.001);
        }
    }

    #[test]
    fn road_maker_sli_import_keeps_an_off_centre_path_and_manual_shift_separate() {
        let input = "[texture]\nasphalt.bmp\n\
            [heightprofile]\n0\n4\n0.1\n0.1\n\
            [profile]\n0\n[profilepnt]\n0\n0.1\n0\n1\n[profilepnt]\n4\n0.1\n1\n1\n\
            [path]\n0\n1.5\n0.1\n4\n0\n";
        let spline = Spline::parse(&omsi_cfg::CfgFile::from_str("offset.sli", input));
        let mut spec = infer(&spline, "Offset path".into(), false).unwrap();
        let pos = spec.strip_positions();
        assert_eq!(spec.source_x_origin, 2.0);
        assert_eq!(spec.x_offset, 0.0);
        assert_eq!(spec.strip_path_x(&spec.strips[0], pos[0].0, pos[0].1), 1.5);
        spec.x_offset = -2.0;
        let reopened: RoadSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
        assert_eq!(reopened.source_x_origin, 2.0);
        assert_eq!(reopened.strip_path_x(&reopened.strips[0], pos[0].0, pos[0].1), -0.5);
    }

    #[test]
    fn road_maker_sli_import_preserves_source_and_reopens_strips() {
        let dir = std::env::temp_dir().join(format!("om-road-sli-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let roots = Roots {
            omsi: dir.clone(),
            content: dir.clone(),
        };
        std::fs::write(dir.join("asphalt.bmp"), []).unwrap();
        // The maker needs its default asphalt only when the user explicitly saves a new SLI.
        std::fs::write(dir.join("str_asphdrk.bmp"), []).unwrap();
        for (name, lo, hi, x, y, w, v, left, right) in [
            ("Symmetric", -3.0, 3.0, -1.5, 1.5, 3.0, 3.0, 0.0, 0.0),
            ("Asymmetric", -4.0, 3.0, -2.0, 1.5, 4.0, 3.0, 0.0, 0.0),
            ("Shoulders", -5.0, 4.0, -1.5, 1.5, 3.0, 3.0, 2.0, 1.0),
        ] {
            let rel = format!("{name}.sli");
            let source = dir.join(&rel);
            let input = format!(
                "[texture]\nasphalt.bmp\n\n[texture]\nside.bmp\n\n\
                 [heightprofile]\n{lo}\n{hi}\n0.1\n0.1\n\n\
                 [heightprofile]\n{}\n{lo}\n0.25\n0.25\n\n\
                 [profile]\n1\n[profilepnt]\n{}\n0.25\n0\n1\n[profilepnt]\n{lo}\n0.25\n1\n1\n\n\
                 [profile]\n0\n[profilepnt]\n{lo}\n0.1\n0\n1\n[profilepnt]\n{hi}\n0.1\n1\n1\n\n\
                 [path]\n0\n{y}\n0.1\n{v}\n0\n\n[path]\n1\n{}\n0.25\n1\n2\n\n[path]\n0\n{x}\n0.1\n{w}\n1\n",
                lo - 2.0,
                lo - 2.0,
                lo - 1.0,
            );
            std::fs::write(&source, &input).unwrap();
            let json_path = create(&roots, &rel, name.into(), true).unwrap();
            let draft_sli = crate::doc::safe::own_path(&roots.content, &format!("Splines\\openMapper\\{name}.sli"));
            let json = std::fs::read_to_string(&json_path).unwrap();
            assert_eq!(json_path, draft_sli.with_extension("road.json"));
            assert!(!draft_sli.exists(), "import must not generate an SLI");
            assert!(!source.with_extension("road.json").exists(), "no metadata beside the source");
            let spec = RoadSpec::of_with_traffic(&draft_sli, true).unwrap();
            println!(
                "{name} input:\n{input}\nInferred strips: {:#?}\nJSON:\n{json}\nGenerated preview SLI:\n{}",
                spec.strips,
                spec.sli(true)
            );
            assert_eq!(std::fs::read(&source).unwrap(), input.as_bytes());
            assert!(MakerTarget::open(spec.maker_filename(None), draft_sli.clone()).is_some());
            assert!(spec.advanced && spec.imported_sli);
            assert_eq!(spec.left_hand, Some(false));
            assert_eq!(spec.sli(true), super::super::free_layout::emit(&spec));
            let _ = (left, right);
            let cut = x + (y-x)*w/(w+v);
            let lane_lo = (cut-(w/0.9_f32).max(2.0*(cut-x))).max(lo);
            let lane_hi = (cut+(v/0.9_f32).max(2.0*(y-cut))).min(hi);
            assert!(matches!(spec.strips.first(), Some(Strip::Footway { path: true, .. })));
            let lanes: Vec<_> = spec.strips.iter().filter_map(|s| match s {
                Strip::Lane { dir, width, path_offset, .. } => Some((*dir,*width,*path_offset)),
                _ => None,
            }).collect();
            assert_eq!(lanes.len(), 2);
            for ((dir,width,offset),(want_dir,a,b,px)) in lanes.iter().zip([(Direction::Back,lane_lo,cut,x),(Direction::Fwd,cut,lane_hi,y)]) {
                assert_eq!(*dir,want_dir);
                assert!((*width-(b-a)).abs() <= 0.001);
                assert!((*offset-(px-(a+b)/2.0)).abs() <= 0.001);
            }
            assert!((spec.total_width()-(hi-lo+2.0)).abs() <= 0.001);
            assert!(create(&roots, &rel, name.into(), true).is_err());
            assert_eq!(std::fs::read_to_string(&json_path).unwrap(), json);
            let target = MakerTarget::open(spec.maker_filename(None), draft_sli.clone()).unwrap();
            assert_eq!(
                spec.write_in_maker(&roots.content, true, Some(&target)).unwrap(),
                spec.maker_filename(None)
            );
            assert!(draft_sli.is_file(), "only the maker's save should create the SLI");
            assert_eq!(std::fs::read(&source).unwrap(), input.as_bytes());
            assert!(!source.with_extension("road.json").exists());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod full_section_tests;
