//! Emission for layouts not representable by the original quick parameters.
use super::*;

// A strip is an editing unit, not necessarily a separate SLI surface.
use super::structures::Point;
type Profile = (usize, Point, Point);

/// Join consecutive flat faces only when their geometry and UV mapping agree.
/// Kerbs, separate textures and texture seams must stay separate profiles.
fn push_profile(profiles: &mut Vec<Profile>, index: usize, a: Point, b: Point) {
    if let Some((material, start, end)) = profiles.last_mut() {
        if *material == index
            && *end == a
            && start.0 < end.0
            && a.0 < b.0
            && start.1 == end.1
            && a.1 == b.1
            && start.3 == end.3
            && a.3 == b.3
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
    let centre = structures::midpoint(&positions);
    let heights = |strip: &Strip, bounds| strip.edge_heights(bounds, spec.kerb, centre);
    let mut text = format!(
        "File created with openMapper\n\n[friendlyname]\n{}\n\n",
        spec.name.trim()
    );
    if !spec.source_height_profile.iter().any(HeightSpan::is_usable) {
        for (strip, (lo, hi)) in strips.iter().zip(&positions) {
            if strip.is_structure() {
                continue;
            }
            let (h0, h1) = heights(strip, (*lo, *hi));
            let _ = write!(
                text,
                "[heightprofile]\n{}\n{}\n{}\n{}\n\n",
                num(spec.output_x(*lo)),
                num(spec.output_x(*hi)),
                num(h0),
                num(h1)
            );
        }
    } else {
        // The imported spline's own collision heights, which may differ from the visible
        // surface: an asphalt shoulder can lie under a raised kerb.
        for (x0, x1, z0, z1) in collision_profile(spec, strips, &positions) {
            let _ = write!(
                text,
                "[heightprofile]\n{}\n{}\n{}\n{}\n\n",
                num(spec.output_x(x0)),
                num(spec.output_x(x1)),
                num(z0),
                num(z1)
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
    let structures = structures::faces(spec, strips, &positions)
        .into_iter()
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
    let footway_has_texture = |strip: &Strip| match strip {
        Strip::Footway { tex, .. } => {
            !tex.as_os_str().is_empty() || !spec.footway_tex.as_os_str().is_empty()
        }
        _ => false,
    };
    let section = strips.iter().zip(&positions).zip(&indices);
    for (i, ((strip, &(lo, hi)), &index)) in section.clone().enumerate() {
        if strip.is_structure() {
            continue;
        }
        let (h0, h1) = heights(strip, (lo, hi));
        let (material, u0, u1, v) = if let Some(uv) = strip.uv() {
            let (a, b) = if Strip::is_left_of((lo, hi), 0.0) {
                (uv.outer_top, uv.inner_top)
            } else {
                (uv.inner_top, uv.outer_top)
            };
            (index, a, b, uv.v)
        } else {
            match strip {
                Strip::Lane { .. } => (0, spec.roadway_u(lo), spec.roadway_u(hi), spec.roadway_v()),
                Strip::BusBay { .. } => (bay_index, 0.0, 1.0, spec.roadway_v()),
                Strip::Footway { .. }
                    if i == 0 || (i == 1 && strips.first().is_some_and(Strip::is_structure)) =>
                {
                    (index, 0.187, 0.953, 0.2)
                }
                Strip::Footway { .. } => (index, 0.953, 0.187, 0.2),
                Strip::Median { width, tex, .. } if !tex.as_os_str().is_empty() => {
                    (index, 0.0, 1.0, *width)
                }
                Strip::Median { raised: true, .. } if !spec.footway_tex.as_os_str().is_empty() => {
                    (side_index, 0.953, 0.187, 0.2)
                }
                Strip::Median { .. } => {
                    (0, spec.roadway_u(lo), spec.roadway_u(hi), spec.roadway_v())
                }
                _ => continue,
            }
        };
        if hi > lo
            && (spec.imported_sli
                || strip.uv().is_some()
                || !matches!(strip, Strip::Footway { .. })
                || footway_has_texture(strip))
        {
            push_profile(&mut profiles, material, (lo, h0, u0, v), (hi, h1, u1, v));
        }
        let Some(((next, &next_bounds), &next_index)) = strips
            .get(i + 1)
            .zip(positions.get(i + 1))
            .zip(indices.get(i + 1))
        else {
            continue;
        };
        if next.is_structure() {
            continue;
        }
        let (next_h, _) = heights(next, next_bounds);
        if h1 == next_h {
            continue;
        }
        let rises = h1 < next_h;
        let (higher, higher_bounds, higher_index) = if rises {
            (next, next_bounds, next_index)
        } else {
            (strip, (lo, hi), index)
        };
        if let Some(uv) = higher.uv() {
            let inner = (!rises) == Strip::is_left_of(higher_bounds, 0.0);
            let (bottom, top) = if inner {
                (uv.inner_bottom.unwrap_or(uv.inner_top), uv.inner_top)
            } else {
                (uv.outer_bottom.unwrap_or(uv.outer_top), uv.outer_top)
            };
            let (a, b) = if rises { (bottom, top) } else { (top, bottom) };
            push_profile(
                &mut profiles,
                higher_index,
                (hi, h1, a, uv.v),
                (hi, next_h, b, uv.v),
            );
            continue;
        }
        let (material, available) = if matches!(strip, Strip::Footway { .. }) {
            (index, footway_has_texture(strip))
        } else if matches!(next, Strip::Footway { .. }) {
            (next_index, footway_has_texture(next))
        } else {
            (side_index, !spec.footway_tex.as_os_str().is_empty())
        };
        if spec.imported_sli || available {
            let (a, b) = if rises {
                (0.995, 0.953)
            } else {
                (0.953, 0.995)
            };
            push_profile(
                &mut profiles,
                material,
                (hi, h1, a, 0.2),
                (hi, next_h, b, 0.2),
            );
        }
    }
    // Write the consolidated surface only after the entire cross-section is built.
    for (index, a, b) in profiles.into_iter().chain(structures) {
        let _ = write!(text, "[profile]\n{index}\n\n");
        for (x, h, u, v) in [a, b] {
            let _ = write!(
                text,
                "[profilepnt]\n{}\n{}\n{}\n{}\n\n",
                num(spec.output_x(x)),
                num(h),
                num(u),
                num(v)
            );
        }
    }
    for (i, (strip, (lo, hi))) in strips.iter().zip(&positions).enumerate() {
        if !strip.has_ai_path() {
            continue;
        }
        let (kind, direction, scale) = match strip {
            Strip::Lane { dir, .. } => (0, dir.path_direction(), 0.9),
            Strip::Footway { .. } => (1, 2, 0.4),
            Strip::BusBay { .. } => {
                let centre = (*lo + *hi) / 2.0;
                let adjacent = strips
                    .iter()
                    .zip(&positions)
                    .filter_map(|(s, (a, b))| {
                        if let Strip::Lane { dir, .. } = s {
                            Some((Strip::distance_to_span(centre, (*a, *b)), *dir))
                        } else {
                            None
                        }
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, dir)) = adjacent else { continue };
                (0, dir.path_direction(), 0.9)
            }
            _ => continue,
        };
        let _ = write!(
            text,
            "[path]\n{kind}\n{}\n{}\n{}\n{direction}\n\n",
            num(spec.strip_path_x(strip, *lo, *hi)),
            num(strip.height(spec.kerb)),
            num(if matches!(strip, Strip::Lane { .. }) && spec.bicycle_strips.contains(&i) { 0.5 } else { strip.width() * scale })
        );
    }
    for (x, z, track) in tram::tracks(spec, strips, &positions) {
        let direction = track.direction.map(|d| d.path_direction()).unwrap_or(2);
        let _ = write!(text, "[path]\n2\n{}\n{}\n0.000\n{direction}\n\n", num(spec.output_x(x)), num(z));
    }
    if let Some((x, path)) = structures::air_path(spec, &positions) {
        let _ = write!(
            text,
            "[path]\n3\n{}\n{}\n{}\n2\n\n",
            num(spec.output_x(x)),
            num(path.z),
            num(path.width)
        );
    }
    text
}

/// The collision heights of an imported road.
///
/// The imported spline keeps its own `[heightprofile]`, which may differ from the visible
/// surface: the asphalt shoulder of `2spur_11m_altonaer_d.sli` lies under a 0.250 m kerb.
/// The source's heights are kept where they cover the cross section; a strip that has been
/// raised above them keeps its own height.
fn collision_profile(
    spec: &RoadSpec,
    strips: &[Strip],
    positions: &[(f32, f32)],
) -> Vec<(f32, f32, f32, f32)> {
    let bounds: Vec<_> = strips
        .iter()
        .zip(positions)
        .filter(|(strip, _)| !strip.is_structure())
        .map(|(_, &bounds)| bounds)
        .collect();
    if bounds.is_empty() {
        return Vec::new();
    }
    let lo = bounds.iter().map(|(a, _)| *a).fold(f32::INFINITY, f32::min);
    let hi = bounds
        .iter()
        .map(|(_, b)| *b)
        .fold(f32::NEG_INFINITY, f32::max);
    let source: Vec<HeightSpan> = spec
        .source_height_profile
        .iter()
        .filter(|s| s.is_usable())
        .map(|s| HeightSpan {
            x0: s.x0.max(lo),
            x1: s.x1.min(hi),
            z: s.z,
        })
        .filter(|s| s.x1 > s.x0)
        .collect();
    let mut borders: Vec<f32> = bounds.iter().flat_map(|(a, b)| [*a, *b]).collect();
    borders.extend(source.iter().flat_map(|s| [s.x0, s.x1]));
    borders.sort_by(|a, b| a.total_cmp(b));
    borders.dedup_by(|a, b| (*a - *b).abs() <= 1e-4);
    let mut out: Vec<(f32, f32, f32, f32)> = Vec::new();
    let centre = structures::midpoint(positions);
    for pair in borders.windows(2) {
        let &[a, b] = pair else { continue };
        if b - a <= 1e-4 {
            continue;
        }
        let mid = (a + b) / 2.0;
        let strip_height = strips
            .iter()
            .zip(positions)
            .find(|(s, (s0, s1))| !s.is_structure() && mid > *s0 && mid < *s1)
            .map(|(s, &(lo, hi))| {
                let (z0, z1) = s.edge_heights((lo, hi), spec.kerb, centre);
                let at = |x| z0 + (z1 - z0) * ((x - lo) / (hi - lo));
                (at(a), at(b))
            });
        if strips
            .iter()
            .zip(positions)
            .any(|(s, &(lo, hi))| s.is_structure() && mid > lo && mid < hi)
        {
            continue;
        }
        let source_height = source
            .iter()
            .find(|s| mid > s.x0 && mid < s.x1)
            .map(|s| s.z);
        let (z0, z1) = match (strip_height, source_height) {
            (Some((a, b)), Some(src)) => (a.max(src), b.max(src)),
            (Some(heights), None) => heights,
            (None, Some(src)) => (src, src),
            (None, None) => continue,
        };
        match out.last_mut() {
            Some((_, end, last_z0, last_z1))
                if (*last_z0 - *last_z1).abs() <= 1e-4
                    && (z0 - z1).abs() <= 1e-4
                    && (*last_z1 - z0).abs() <= 1e-4
                    && (*end - a).abs() <= 1e-4 =>
            {
                *end = b
            }
            _ => out.push((a, b, z0, z1)),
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
        assert_eq!(
            profiles,
            vec![
                (0, a, c),
                (0, reset, d),
                (1, d, e),
                (1, e, f),
                (1, f, g),
                (1, g, h)
            ]
        );
    }
}
