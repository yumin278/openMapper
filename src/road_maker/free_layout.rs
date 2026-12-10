//! Emission for layouts not representable by the original quick parameters.
use super::*;

// A strip is an editing unit, not necessarily a separate SLI surface.
use super::structures::Point;
type Profile = (usize, Point, Point);

/// Join consecutive flat faces only when their geometry and UV mapping agree.
/// Kerbs, separate textures and texture seams must stay separate profiles.
fn push_profile(profiles: &mut Vec<Profile>, index: usize, a: Point, b: Point) {
    if let Some((material, start, end)) = profiles.last_mut() {
        if *material == index && *end == a
            && start.0 < end.0 && a.0 < b.0
            && start.1 == end.1 && a.1 == b.1
            && start.3 == end.3 && a.3 == b.3
        {
            let t = (a.0 - start.0) / (b.0 - start.0);
            let u = start.2 + (b.2 - start.2) * t;
            if (u - a.2).abs() <= 1e-6 {
                *end = b;
                return;
            }
        }
    }
    profiles.push((index, a, b));
}

pub(super) fn emit(spec: &RoadSpec) -> String {
    let strips = &spec.strips;
    let positions = strips::positions(strips);
    let mut text = format!(
        "File created with openMapper\n\n[friendlyname]\n{}\n\n",
        spec.name.trim()
    );
    if spec.source_height_profile.is_empty() {
        for (strip, (lo, hi)) in strips.iter().zip(&positions) {
            if strip.is_structure() { continue; }
            let h = strip.height(spec.kerb);
            let _ = write!(
                text,
                "[heightprofile]\n{}\n{}\n{}\n{}\n\n",
                num(spec.output_x(*lo)),
                num(spec.output_x(*hi)),
                num(h),
                num(h)
            );
        }
    } else {
        // The imported spline's own collision heights, which may differ from the visible
        // surface: an asphalt shoulder can lie under a raised kerb.
        for span in collision_profile(spec, strips, &positions) {
            let _ = write!(
                text,
                "[heightprofile]\n{}\n{}\n{}\n{}\n\n",
                num(spec.output_x(span.x0)),
                num(spec.output_x(span.x1)),
                num(span.z),
                num(span.z)
            );
        }
    }
    let mut textures = vec![spec.roadway_tex_name()];
    let mut texture_index = |path: &Path| -> usize {
        if path.as_os_str().is_empty() {
            return 0;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if let Some(index) = textures.iter().position(|s| s == &name) {
            index
        } else {
            textures.push(name);
            textures.len() - 1
        }
    };
    let side_index = texture_index(&spec.footway_tex);
    let mut indices = Vec::new();
    for strip in strips {
        indices.push(match strip {
            Strip::Footway { tex, .. } => texture_index(if tex.as_os_str().is_empty() {
                &spec.footway_tex
            } else {
                tex
            }),
            Strip::Median { tex, .. } => texture_index(tex),
            _ => 0,
        });
    }
    let structures = structures::faces(spec, strips, &positions).into_iter()
        .map(|(tex, a, b)| (texture_index(tex), a, b))
        .collect::<Vec<_>>();
    let bay_index = textures.len();
    if strips.iter().any(|s| matches!(s, Strip::BusBay { .. })) {
        textures.push(spec.bay_tex_name());
    }
    for name in textures {
        let _ = write!(text, "[texture]\n{name}\n\n");
    }
    let mut profiles = Vec::new();
    let on_left = |i: usize| positions[i].0 + positions[i].1 < 0.0;
    for (i, (strip, (lo, hi))) in strips.iter().zip(&positions).enumerate() {
        let h = strip.height(spec.kerb);
        if strip.is_structure() { continue; }
        let (index, u0, u1, v) = match strip {
            _ if strip.uv().is_some() => {
                let uv = strip.uv().unwrap();
                let (u0, u1) = if on_left(i) { (uv.outer_top, uv.inner_top) } else { (uv.inner_top, uv.outer_top) };
                (indices[i], u0, u1, uv.v)
            }
            Strip::Lane { .. } => (
                0,
                spec.roadway_u(*lo),
                spec.roadway_u(*hi),
                spec.roadway_v(),
            ),
            Strip::BusBay { .. } => (bay_index, 0.0, 1.0, spec.roadway_v()),
            Strip::Footway { .. } if i == 0 || (i == 1 && strips[0].is_structure()) => {
                (indices[i], 0.187, 0.953, 0.2)
            }
            Strip::Footway { .. } => (indices[i], 0.953, 0.187, 0.2),
            Strip::Median { width, tex, .. } if !tex.as_os_str().is_empty() => {
                (indices[i], 0.0, 1.0, *width)
            }
            Strip::Median { raised: true, .. } if !spec.footway_tex.as_os_str().is_empty() => {
                (side_index, 0.953, 0.187, 0.2)
            }
            Strip::Median { .. } => (
                0,
                spec.roadway_u(*lo),
                spec.roadway_u(*hi),
                spec.roadway_v(),
            ),
            _ => unreachable!("structural strips have their own profiles"),
        };
        let footway_has_texture = |i: usize| match &strips[i] {
            Strip::Footway { tex, .. } => {
                !tex.as_os_str().is_empty() || !spec.footway_tex.as_os_str().is_empty()
            }
            _ => false,
        };
        if *hi > *lo && (spec.imported_sli || strip.uv().is_some()
            || !matches!(strip, Strip::Footway { .. }) || footway_has_texture(i))
        {
            push_profile(&mut profiles, index, (*lo, h, u0, v), (*hi, h, u1, v));
        }
        if let Some(next) = strips.get(i + 1) {
            let next_h = next.height(spec.kerb);
            if h != next_h && !next.is_structure() {
                let higher = if h > next_h { i } else { i + 1 };
                if let Some(uv) = strips[higher].uv() {
                    let on_right_edge = higher == i;
                    let inner = on_right_edge == on_left(higher);
                    let (bottom, top) = if inner {
                        (uv.inner_bottom.unwrap_or(uv.inner_top), uv.inner_top)
                    } else {
                        (uv.outer_bottom.unwrap_or(uv.outer_top), uv.outer_top)
                    };
                    let (u0, u1) = if h < next_h { (bottom, top) } else { (top, bottom) };
                    push_profile(&mut profiles, indices[higher], (*hi, h, u0, uv.v), (*hi, next_h, u1, uv.v));
                    continue;
                }
                let index = if matches!(strip, Strip::Footway { .. }) {
                    indices[i]
                } else if matches!(next, Strip::Footway { .. }) {
                    indices[i + 1]
                } else {
                    side_index
                };
                let (u0, u1) = if h < next_h {
                    (0.995, 0.953)
                } else {
                    (0.953, 0.995)
                };
                let available = if matches!(strip, Strip::Footway { .. }) {
                    footway_has_texture(i)
                } else if matches!(next, Strip::Footway { .. }) {
                    footway_has_texture(i + 1)
                } else {
                    spec.imported_sli || !spec.footway_tex.as_os_str().is_empty()
                };
                if spec.imported_sli || available {
                    push_profile(&mut profiles, index, (*hi, h, u0, 0.2), (*hi, next_h, u1, 0.2));
                }
            }
        }
    }
    // Write the consolidated surface only after the entire cross-section is built.
    for (index, a, b) in profiles.into_iter().chain(structures) {
        let _ = write!(text, "[profile]\n{index}\n\n");
        for (x, h, u, v) in [a, b] {
            let _ = write!(
                text,
                "[profilepnt]\n{}\n{}\n{}\n{}\n\n",
                num(spec.output_x(x)), num(h), num(u), num(v)
            );
        }
    }
    for (strip, (lo, hi)) in strips.iter().zip(&positions) {
        if !strip.has_ai_path() {
            continue;
        }
        let (kind, direction, scale) = match strip {
            Strip::Lane { dir, .. } => (0, dir.path_direction(), 0.9),
            Strip::Footway { .. } => (1, 2, 0.4),
            Strip::BusBay { .. } => {
                let centre = (*lo + *hi) / 2.0;
                let adjacent = strips.iter().zip(&positions).filter_map(|(s, (a, b))| {
                    if let Strip::Lane { dir, .. } = s {
                        Some(((centre - centre.clamp(*a, *b)).abs(), *dir))
                    } else { None }
                }).min_by(|a, b| a.0.total_cmp(&b.0));
                (0, adjacent.expect("validated lane").1.path_direction(), 0.9)
            }
            _ => continue,
        };
        let _ = write!(
            text,
            "[path]\n{kind}\n{}\n{}\n{}\n{direction}\n\n",
            num(spec.strip_path_x(strip, *lo, *hi)),
            num(strip.height(spec.kerb)),
            num(strip.width() * scale)
        );
    }
    if let Some((x, path)) = structures::air_path(spec, &positions) {
        let _ = write!(text, "[path]\n3\n{}\n{}\n{}\n2\n\n",
            num(spec.output_x(x)), num(path.z), num(path.width));
    }
    text
}

/// The collision heights of an imported road.
///
/// The imported spline keeps its own `[heightprofile]`, which may differ from the visible
/// surface: the asphalt shoulder of `2spur_11m_altonaer_d.sli` lies under a 0.250 m kerb.
/// The source's heights are kept where they cover the cross section; a strip that has been
/// raised above them keeps its own height.
fn collision_profile(spec: &RoadSpec, strips: &[Strip], positions: &[(f32, f32)]) -> Vec<HeightSpan> {
    let bounds: Vec<_> = strips.iter().zip(positions)
        .filter(|(strip, _)| !strip.is_structure()).map(|(_, &bounds)| bounds).collect();
    if bounds.is_empty() {
        return Vec::new();
    }
    let lo = bounds.iter().map(|(a, _)| *a).fold(f32::INFINITY, f32::min);
    let hi = bounds.iter().map(|(_, b)| *b).fold(f32::NEG_INFINITY, f32::max);
    let source: Vec<HeightSpan> = spec
        .source_height_profile
        .iter()
        .map(|s| HeightSpan { x0: s.x0.max(lo), x1: s.x1.min(hi), z: s.z })
        .filter(|s| s.x1 > s.x0)
        .collect();
    let mut borders: Vec<f32> = bounds.iter().flat_map(|(a, b)| [*a, *b]).collect();
    borders.extend(source.iter().flat_map(|s| [s.x0, s.x1]));
    borders.sort_by(|a, b| a.total_cmp(b));
    borders.dedup_by(|a, b| (*a - *b).abs() <= 1e-4);
    let mut out: Vec<HeightSpan> = Vec::new();
    for pair in borders.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a <= 1e-4 {
            continue;
        }
        let mid = (a + b) / 2.0;
        let strip_height = strips
            .iter()
            .zip(positions)
            .find(|(s, (s0, s1))| !s.is_structure() && mid > *s0 && mid < *s1)
            .map(|(s, _)| s.height(spec.kerb));
        if strips.iter().zip(positions).any(|(s, &(lo, hi))| s.is_structure() && mid > lo && mid < hi) {
            continue;
        }
        let source_height = source.iter().find(|s| mid > s.x0 && mid < s.x1).map(|s| s.z);
        let z = match (strip_height, source_height) {
            (Some(h), Some(src)) => h.max(src),
            (Some(h), None) => h,
            (None, Some(src)) => src,
            (None, None) => continue,
        };
        match out.last_mut() {
            Some(last) if (last.z - z).abs() <= 1e-4 && (last.x1 - a).abs() <= 1e-4 => last.x1 = b,
            _ => out.push(HeightSpan { x0: a, x1: b, z }),
        }
    }
    out
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn road_maker_merges_only_uv_continuous_flat_profiles() {
        let mut profiles = Vec::new();
        let a = (0.0, 0.1, 0.0, 0.2);
        let b = (1.0, 0.1, 0.25, 0.2);
        let c = (4.0, 0.1, 1.0, 0.2);
        push_profile(&mut profiles, 0, a, b);
        push_profile(&mut profiles, 0, b, c);
        assert_eq!(profiles, vec![(0, a, c)]);

        // A UV reset, a change of material and a vertical face cannot be merged.
        let d = (5.0, 0.1, 0.25, 0.2);
        let reset = (4.0, 0.1, 0.0, 0.2);
        push_profile(&mut profiles, 0, reset, d);
        let e = (6.0, 0.1, 0.5, 0.2);
        push_profile(&mut profiles, 1, d, e);
        let f = (6.0, 0.25, 0.5, 0.2);
        push_profile(&mut profiles, 1, e, f);
        let g = (7.0, 0.25, 0.75, 0.2);
        push_profile(&mut profiles, 1, f, g);
        let h = (8.0, 0.25, 0.80, 0.2);
        push_profile(&mut profiles, 1, g, h);
        assert_eq!(profiles, vec![(0, a, c), (0, reset, d), (1, d, e), (1, e, f), (1, f, g), (1, g, h)]);
    }
}
