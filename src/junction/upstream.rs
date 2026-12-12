//! Unmodified pre-CS1 profile scanner. Adapt its result only after scanning.
use super::*;

/// One side of a road's cross-section beyond its kerb line (kerb, footway...): the
/// points in order outward, as (distance past the kerb line, height, u, v scale).
#[derive(Clone)]
struct SideProfile {
    texture: Option<PathBuf>,
    points: Vec<(f64, f64, f64, f64)>,
}

/// An arm as the junction's mesh needs it, seen from the junction looking out along it.
#[derive(Clone)]
struct ArmGeo {
    end: DVec3,
    out: f64,
    /// Roadway edges (the kerb lines) to the right and left of the way out (m).
    right_w: f64,
    left_w: f64,
    #[allow(dead_code)]
    right: Vec<SideProfile>,
    left: Vec<SideProfile>,
    /// Texture phase where the arm meets the junction, and which way it runs into it.
    v0: f64,
    vdir: f64,
    /// The roadway's own texture and where its lane (no markings) lies: (texture, u of a
    /// lane's middle, the roadway's u range, metres per repeat along the road).
    road_tex: Option<(PathBuf, f64, f64, f64, f64, f64)>,
    /// How high the roadway's surface lies over the spline's own height (m): the profile a
    /// lane runs on, where roads are drawn above the line they are laid along.
    road_z: f64,
}

fn arm_geo_of(model: &SplineModel, mirrored: bool, at_end: bool, end: DVec3, out: f64, v_at: f64) -> ArmGeo {
    let m = if mirrored { -1.0 } else { 1.0 };
    let profs: Vec<(usize, Vec<(f64, f64, f64, f64)>)> = model.def.profiles.iter().filter(|p| p.points.len() >= 2).map(|p| (p.texture, p.points.iter().map(|q| (q.x as f64 * m, q.z as f64, q.u as f64, q.v_scale as f64)).collect())).collect();
    // the roadway: where the spline's street lanes run (its `[path]`s say it: a half of a
    // divided road has its centre line on the median's edge, with grass on one side); else
    // the profiles that reach the centre line; else the whole width
    let lanes: Vec<(f64, f64)> = model.def.paths.iter().filter(|q| q.kind == 0).map(|q| (q.start[0] as f64 * m, q.width as f64)).collect();
    // (the height traffic drives at, from the street lanes: a bridge's or a raised road's
    // type also has profiles far below it, its deck's underside, that are no roadway)
    let drive_z = (!lanes.is_empty()).then(|| model.def.paths.iter().filter(|q| q.kind == 0).map(|q| q.start[2] as f64).sum::<f64>() / lanes.len() as f64);
    let z_at = |pts: &Vec<(f64, f64, f64, f64)>, x: f64| -> f64 {
        let mut z = pts[0].1;
        for w in pts.windows(2) {
            if (w[0].0 - x) * (w[1].0 - x) <= 0.0 && (w[1].0 - w[0].0).abs() > 1e-6 {
                z = w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0);
            }
        }
        z
    };
    // (a profile at the driving height where it lies across a lane: within half a metre)
    let driven = |pts: &Vec<(f64, f64, f64, f64)>| -> bool {
        let Some(dz) = drive_z else { return true };
        let (a, b) = (pts.iter().map(|q| q.0).fold(f64::MAX, f64::min), pts.iter().map(|q| q.0).fold(f64::MIN, f64::max));
        let x = lanes.iter().map(|(x, _)| *x).find(|x| *x >= a && *x <= b).unwrap_or((a + b) * 0.5);
        (z_at(pts, x) - dz).abs() <= 0.5
    };
    let all_lo = profs.iter().flat_map(|p| p.1.iter()).map(|q| q.0).fold(0.0, f64::min);
    let all_hi = profs.iter().flat_map(|p| p.1.iter()).map(|q| q.0).fold(0.0, f64::max);
    let touches = |pts: &Vec<(f64, f64, f64, f64)>| pts.iter().map(|q| q.0).fold(f64::MAX, f64::min) <= 0.05 && pts.iter().map(|q| q.0).fold(f64::MIN, f64::max) >= -0.05;
    let span = |pts: &Vec<(f64, f64, f64, f64)>| (pts.iter().map(|q| q.0).fold(f64::MAX, f64::min), pts.iter().map(|q| q.0).fold(f64::MIN, f64::max));
    let (xl, xr) = if !lanes.is_empty() {
        let lo = lanes.iter().map(|(x, w)| x - w / 2.0).fold(f64::MAX, f64::min);
        let hi = lanes.iter().map(|(x, w)| x + w / 2.0).fold(f64::MIN, f64::max);
        // (out to the edges of the profiles the lanes run on: the asphalt often reaches
        // further than the lanes, to a gutter or a parking strip, and a kerb is where it ends)
        let under: Vec<(f64, f64)> = profs.iter().filter(|p| driven(&p.1)).map(|p| span(&p.1)).filter(|(a, b)| *b > lo + 0.05 && *a < hi - 0.05).collect();
        (under.iter().map(|s| s.0).fold(lo, f64::min), under.iter().map(|s| s.1).fold(hi, f64::max))
    } else {
        let road: Vec<&(usize, Vec<(f64, f64, f64, f64)>)> = profs.iter().filter(|p| touches(&p.1)).collect();
        if road.is_empty() {
            (all_lo, all_hi)
        } else {
            (road.iter().flat_map(|p| p.1.iter()).map(|q| q.0).fold(0.0, f64::min), road.iter().flat_map(|p| p.1.iter()).map(|q| q.0).fold(0.0, f64::max))
        }
    };
    let inside = |pts: &Vec<(f64, f64, f64, f64)>| pts.iter().all(|q| q.0 >= xl - 0.05 && q.0 <= xr + 0.05);
    // (the lane on the right: its texture is the asphalt the junction is laid with, taken
    // from the middle of a lane, where no markings are)
    let lane_mid = lanes.iter().map(|(x, _)| *x).find(|x| *x > xl && *x < xr).unwrap_or((xl + xr) * 0.5);
    let spans_mid = |p: &&(usize, Vec<(f64, f64, f64, f64)>)| p.1.iter().any(|q| q.0 <= lane_mid) && p.1.iter().any(|q| q.0 >= lane_mid);
    // (of the profiles across the lane's middle, the one traffic drives on: nearest the
    // lanes' height, else the first, as before)
    let central = match drive_z {
        Some(dz) => profs.iter().filter(|p| inside(&p.1)).filter(spans_mid).min_by(|a, b| (z_at(&a.1, lane_mid) - dz).abs().total_cmp(&(z_at(&b.1, lane_mid) - dz).abs())),
        None => profs.iter().filter(|p| inside(&p.1)).find(spans_mid),
    }
    .or_else(|| profs.iter().find(|p| inside(&p.1)));
    let side = |right: bool| -> Vec<SideProfile> {
        profs
            .iter()
            .filter(|(_, pts)| if right { pts.iter().all(|q| q.0 >= xr - 0.05) } else { pts.iter().all(|q| q.0 <= xl + 0.05) })
            .map(|(t, pts)| {
                let mut points: Vec<(f64, f64, f64, f64)> = pts.iter().map(|q| ((if right { q.0 - xr } else { xl - q.0 }).max(0.0), q.1, q.2, q.3)).collect();
                if points.first().map(|p| p.0).unwrap_or(0.0) > points.last().map(|p| p.0).unwrap_or(0.0) {
                    points.reverse();
                }
                SideProfile { texture: model.materials.get(*t).and_then(|m| m.texture.clone()), points }
            })
            .collect()
    };
    let (spline_right, spline_left) = (side(true), side(false));
    // (looking out along an arm whose end is at the junction, the spline's right is our left)
    let (right, left, right_w, left_w) = if at_end { (spline_left, spline_right, -xl, xr) } else { (spline_right, spline_left, xr, -xl) };
    let vs = central.map(|c| c.1[0].3).unwrap_or(0.2).abs().max(1e-3);
    let v0 = vs * v_at * m;
    let vdir = if at_end { m } else { -m };
    let road_tex = central.and_then(|(t, pts)| {
        let tex = model.materials.get(*t)?.texture.clone()?;
        // the u in the middle of a lane
        let x = lane_mid;
        let mut u = pts[0].2;
        for w in pts.windows(2) {
            if (w[0].0 - x) * (w[1].0 - x) <= 0.0 && (w[1].0 - w[0].0).abs() > 1e-6 {
                u = w[0].2 + (w[1].2 - w[0].2) * (x - w[0].0) / (w[1].0 - w[0].0);
            }
        }
        let range = (pts.iter().map(|q| q.2).fold(f64::MIN, f64::max) - pts.iter().map(|q| q.2).fold(f64::MAX, f64::min)).abs();
        let width = (pts.iter().map(|q| q.0).fold(f64::MIN, f64::max) - pts.iter().map(|q| q.0).fold(f64::MAX, f64::min)).abs().max(0.5);
        // (a lane's width: the street lanes' own, else half the roadway)
        let lane = model.def.paths.iter().filter(|p| p.kind == 0).map(|p| p.width as f64).fold(0.0, f64::max);
        let lane = if lane > 1.5 { lane / 0.9 } else { width * 0.5 };
        Some((tex, u, range, 1.0 / vs, width, lane))
    });
    let road_z = central
        .map(|(_, pts)| {
            let x = lane_mid;
            let mut z = pts[0].1;
            for w in pts.windows(2) {
                if (w[0].0 - x) * (w[1].0 - x) <= 0.0 && (w[1].0 - w[0].0).abs() > 1e-6 {
                    z = w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0);
                }
            }
            z
        })
        .unwrap_or(0.0);
    ArmGeo { end, out, right_w, left_w, right, left, v0, vdir, road_tex, road_z }
}


pub(super) fn scan(model: &SplineModel, mirrored: bool, at_end: bool, end: DVec3, out: f64, v_at: f64) -> super::ArmGeo {
    let g = arm_geo_of(model, mirrored, at_end, end, out, v_at);
    let side = |parts: Vec<SideProfile>| parts.into_iter().map(|p| super::SideProfile {
        texture: p.texture, points: p.points, walk: true, wall: false,
    }).collect();
    super::ArmGeo {
        blocks: false, deck: None, end: g.end, out: g.out, right_w: g.right_w, left_w: g.left_w,
        right: side(g.right), left: side(g.left), v0: g.v0, vdir: g.vdir, road_tex: g.road_tex, road_z: g.road_z,
    }
}
