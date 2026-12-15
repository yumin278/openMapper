//! Road Blocks geometry is selected atomically, before any arm is used.
use super::*;
use crate::road_maker::{ROAD_H, RoadSpec, Strip};

pub(super) fn available(doc: &Document, assets: &mut Assets, arms: &[Arm]) -> Vec<Option<ArmGeo>> {
    match geometry(doc, assets, arms, None) {
        Some(gs) => gs.into_iter().map(Some).collect(),
        None => arms.iter().map(|a| arm_geometry(doc, assets, a)).collect(),
    }
}

pub(super) fn geometry(
    doc: &Document,
    assets: &mut Assets,
    arms: &[Arm],
    id: Option<i64>,
) -> Option<Vec<ArmGeo>> {
    let mut result = Vec::new();
    for (i, a) in arms.iter().enumerate() {
        let s = doc.spline(a.key, a.id)?;
        let model = assets.spline(&s.file)?;
        let c = SplineCurve::from_map(s, tile_origin(a.key));
        let at = if a.at_end { s.length } else { 0. };
        let out = roads::norm_deg(c.heading_at(at) + if a.at_end { 180. } else { 0. });
        let spec =
            crate::road_maker::bus_rules::road_spec_for(doc, &s.file, doc.content_root.as_deref());
        match spec
            .ok_or_else(|| "missing .road.json".to_owned())
            .and_then(|(_, spec)| {
                section_from_blocks(
                    &model,
                    &spec,
                    s.mirror,
                    a.at_end,
                    c.point_at(at),
                    out,
                    at + s.tex_offset,
                )
            }) {
            Ok(g) => result.push(g),
            Err(reason) => {
                if let Some(id) = id {
                    log::info!(
                        "junction {id} arm {i} {}: {reason}, using upstream profiles for all arms",
                        s.file
                    );
                }
                return arms.iter().map(|a| arm_geometry(doc, assets, a)).collect();
            }
        }
    }
    Some(result)
}

fn name(s: &str) -> &str {
    s.rsplit(['/', '\\']).next().unwrap_or(s)
}

pub(super) fn section_from_blocks(
    model: &SplineModel,
    spec: &RoadSpec,
    mirror: bool,
    at_end: bool,
    end: DVec3,
    out: f64,
    v_at: f64,
) -> Result<ArmGeo, String> {
    let m = if mirror { -1. } else { 1. };
    let x = |v| spec.output_x(v) as f64 * m;
    let mut bands: Vec<_> = spec
        .strips
        .iter()
        .zip(spec.strip_positions())
        .map(|(s, (a, b))| {
            let (a, b) = (x(a), x(b));
            (s, a.min(b), a.max(b))
        })
        .collect();
    if mirror {
        bands.reverse();
    }
    let road = |s: &Strip| {
        matches!(
            s,
            Strip::Lane { .. } | Strip::Median { raised: false, .. } | Strip::CentreBarrier { .. }
        )
    };
    let raised = |s: &Strip| {
        matches!(
            s,
            Strip::Footway { .. } | Strip::Median { raised: true, .. }
        )
    };
    let mut pavement = bands.iter().filter(|b| road(b.0));
    let first = pavement.next().ok_or("no road surface")?;
    let (xl, xr) = (first.1, pavement.last().unwrap_or(first).2);
    let z = ROAD_H as f64;
    let top = z + spec.kerb as f64;
    for pair in bands.windows(2) {
        let (a, b) = (pair[0].0, pair[1].0);
        if !(raised(a) && road(b) || road(a) && raised(b)) {
            continue;
        }
        let edge = pair[0].2;
        let valid = model.def.profiles.iter().any(|p| {
            p.points.windows(2).any(|w| {
                let (a, b) = (&w[0], &w[1]);
                (a.x - b.x).abs() < 1e-5
                    && (a.x as f64 * m - edge).abs() <= 0.01
                    && (a.z.max(b.z) as f64 - top).abs() <= 0.01
                    && (a.z.min(b.z) as f64 - z).abs() <= 0.01
            })
        });
        if !valid {
            return Err(format!("SLI missing vertical kerb x={edge} top={top}"));
        }
    }
    let material = |path: &Path| {
        let file = path.to_string_lossy();
        model
            .def
            .textures
            .iter()
            .position(|t| name(&t.file).eq_ignore_ascii_case(name(&file)))
    };
    let texture =
        |path: &Path| material(path).and_then(|i| model.materials.get(i)?.texture.clone());
    let lane = bands
        .iter()
        .find(|b| matches!(b.0, Strip::Lane { .. }))
        .ok_or("no lane")?;
    let mid = (lane.1 + lane.2) * 0.5;
    // Painted CS1 splines reference the lines bitmap, not the asphalt in
    // road.json. Read UVs from that profile, but cut the junction surface
    // from the original asphalt copied beside it by the road writer.
    let painted = spec.marked && spec.name.starts_with("cs1_");
    let roadway = if painted {
        PathBuf::from(spec.roadway_tex_name())
    } else {
        spec.roadway_tex.clone()
    };
    let asphalt = material(&roadway);
    let road_tex = model
        .def
        .profiles
        .iter()
        .filter(|p| Some(p.texture) == asphalt)
        .find_map(|p| {
            p.points.windows(2).find_map(|w| {
                let (a, b) = (&w[0], &w[1]);
                let (lo, hi) = (a.x as f64 * m, b.x as f64 * m);
                if (mid - lo) * (mid - hi) > 0.
                    || (hi - lo).abs() < 1e-6
                    || (a.z as f64 - z).abs() > 0.01
                    || (b.z as f64 - z).abs() > 0.01
                {
                    return None;
                }
                let u = a.u as f64 + (b.u - a.u) as f64 * (mid - lo) / (hi - lo);
                let mut source = texture(&roadway)?;
                if painted {
                    source.set_file_name(spec.roadway_tex.file_name()?);
                    if !source.is_file() {
                        return None;
                    }
                }
                Some((
                    source,
                    u,
                    (b.u - a.u).abs() as f64,
                    1. / (a.v_scale.abs() as f64).max(0.001),
                    (hi - lo).abs(),
                    lane.2 - lane.1,
                ))
            })
        });
    let vs = road_tex.as_ref().map_or(0.2, |t| 1. / t.3);
    let faces = spec.structure_faces();
    let deck = spec.deck.as_ref().and_then(|_| {
        faces
            .iter()
            .flat_map(|(_, a, b)| [a.1 as f64, b.1 as f64])
            .reduce(f64::min)
    });
    let side = |sign: f64, edge: f64| {
        let d = |v: f64| (v - edge) * sign;
        let mut parts = Vec::new();
        for &(strip, a, b) in &bands {
            let (near, far) = (d(a).min(d(b)), d(a).max(d(b)));
            if near < -0.001 || !raised(strip) {
                continue;
            }
            let walk = matches!(strip, Strip::Footway { .. });
            let path = match strip {
                Strip::Footway { tex, .. } | Strip::Median { tex, .. }
                    if !tex.as_os_str().is_empty() =>
                {
                    tex
                }
                _ => &spec.footway_tex,
            };
            let tex = texture(path);
            if near.abs() < 0.001 {
                parts.push(SideProfile {
                    walk: false,
                    wall: false,
                    texture: tex.clone(),
                    points: vec![(0., z, 0.995, 0.2), (0., top, 0.953, 0.2)],
                });
            }
            parts.push(SideProfile {
                walk,
                wall: false,
                texture: tex,
                points: vec![(near, top, 0.953, 0.2), (far, top, 0.187, 0.2)],
            });
        }
        // Reuse the writer's barrier, shell and deck faces in layout coordinates.
        for &(tex, a, b) in &faces {
            let point = |q: (f32, f32, f32, f32)| (d(x(q.0)), q.1 as f64, q.2 as f64, q.3 as f64);
            let (mut l, mut r) = (point(a), point(b));
            if l.0 > r.0 {
                std::mem::swap(&mut l, &mut r)
            }
            if r.0 <= 0. && l.0 < 0. {
                continue;
            }
            if l.0 < 0. {
                let t = -l.0 / (r.0 - l.0);
                l = (0., l.1 + t * (r.1 - l.1), l.2 + t * (r.2 - l.2), l.3);
            }
            parts.push(SideProfile {
                walk: false,
                wall: true,
                texture: texture(tex),
                points: vec![l, r],
            });
        }
        parts
    };
    let (left, right) = (side(-1., xl), side(1., xr));
    let (left, right, left_w, right_w) = if at_end {
        (right, left, xr, -xl)
    } else {
        (left, right, -xl, xr)
    };
    Ok(ArmGeo {
        blocks: true,
        deck,
        end,
        out,
        right_w,
        left_w,
        right,
        left,
        v0: vs * v_at * m,
        vdir: if at_end { m } else { -m },
        road_tex,
        road_z: z,
    })
}
