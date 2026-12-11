//! Pedestrian paths at generated corners. The spline path centres, not the paving
//! profile widths, determine their distance from the kerb.

use super::{ArmGeo, LaneEnd, Mesh, PathRec};
use crate::roads::{self, Seg};
use glam::{DVec2, DVec3};

const EPS: f64 = 1e-6;

fn heading_matches(a: f64, b: f64) -> bool {
    roads::signed_deg(a - b).abs() < 1e-4
}

fn meets(p: DVec2, h: f64, q: DVec2, k: f64) -> bool {
    p.distance(q) < EPS && heading_matches(h, k)
}

/// A tangent arc, including short pedestrian segments (roads::arc_to_any has
/// a 0.5 m road-drawing threshold). Reject a loop rather than making a U-turn.
fn arc(p: DVec2, h: f64, q: DVec2) -> Option<Seg> {
    let v = q - p;
    let length = v.length();
    if length < EPS {
        return None;
    }
    let along = v.dot(roads::dir(h));
    let across = v.dot(roads::right(h));
    if across.abs() < EPS * 0.01 {
        return (along > 0.0).then(|| Seg {
            start: p, heading: roads::heading_of(v), length, radius: 0.0,
        });
    }
    let radius = v.length_squared() / (2.0 * across);
    let sweep = 2.0 * across.atan2(along);
    let length = radius * sweep;
    (length.is_finite() && length > 0.0 && sweep.abs() <= std::f64::consts::PI + EPS)
        .then_some(Seg { start: p, heading: h, length, radius })
}

/// Equal-distance biarc, as in roads::biarc, but without the road-drawing
/// minimum radius/length. Construct the second arc backwards from its known
/// tangent, so the outgoing heading is exact too.
fn tangent_join(p: DVec2, hp: f64, q: DVec2, hq: f64) -> Option<Vec<Seg>> {
    if meets(p, hp, q, hq) {
        return Some(Vec::new());
    }
    if let Some(s) = arc(p, hp, q) {
        if meets(s.end(), s.end_heading(), q, hq) && heading_matches(s.heading, hp) {
            return Some(vec![s]);
        }
    }
    let (t1, t2) = (roads::dir(hp), roads::dir(hq));
    let v = q - p;
    let den = 2.0 * (1.0 - t1.dot(t2));
    let vt = v.dot(t1 + t2);
    let d = if den.abs() < 1e-9 {
        if vt <= 0.0 { return None; }
        v.length_squared() / (2.0 * vt)
    } else {
        let root = (vt * vt + den * v.length_squared()).sqrt();
        if vt >= 0.0 { v.length_squared() / (root + vt) } else { (root - vt) / den }
    };
    if !d.is_finite() || d <= 0.0 {
        return None;
    }
    let joint = (p + q + (t1 - t2) * d) * 0.5;
    let a = arc(p, hp, joint)?;
    let b = roads::reverse(&arc(q, roads::norm_deg(hq + 180.0), joint)?);
    if meets(a.end(), a.end_heading(), b.start, b.heading)
        && meets(a.start, a.heading, p, hp)
        && meets(b.end(), b.end_heading(), q, hq)
    {
        Some(vec![a, b])
    } else {
        None
    }
}

/// Exact parallel offset for constant setbacks. For different setbacks, match
/// the offset at each kerb joint and use tangent arcs between stations, rather
/// than inserting lateral straight links. The station offset varies with the
/// distance along the kerb, and every join has the kerb's tangent.
fn swept_segments(kerb: &[Seg], p: DVec2, hp: f64, q: DVec2, hq: f64) -> Option<Vec<Seg>> {
    let first = kerb.first()?;
    let last = kerb.last()?;
    let da = (p - first.start).dot(roads::right(hp));
    let db = (q - last.end()).dot(roads::right(hq));
    let total = roads::total_length(kerb);
    if total < EPS {
        return None;
    }
    let mut result = Vec::new();
    let mut run = 0.0;
    let mut prev = (p, hp);
    for (i, s) in kerb.iter().enumerate() {
        let a = da + (db - da) * (run / total);
        run += s.length;
        let b = da + (db - da) * (run / total);
        // A parallel curve cannot pass through its arc's centre. The caller
        // uses a tangent join of the actual endpoints for such a corner.
        if s.radius > 0.0 && a.max(b) >= s.radius - EPS {
            return None;
        }
        let from = s.start + roads::right(s.heading) * a;
        let to = s.end() + roads::right(s.end_heading()) * b;
        if i > 0 && !meets(prev.0, prev.1, from, s.heading) {
            return None;
        }
        let next = if i + 1 == kerb.len() { (q, hq) } else { (to, s.end_heading()) };
        if (a - b).abs() < EPS && meets(prev.0, prev.1, from, s.heading)
            && meets(next.0, next.1, to, s.end_heading())
        {
            let mut offset = Seg { start: from, ..*s };
            if s.radius != 0.0 {
                offset.radius -= a;
                offset.length *= offset.radius / s.radius;
            }
            if offset.length > EPS && meets(offset.end(), offset.end_heading(), next.0, next.1) {
                result.push(offset);
            } else {
                return None;
            }
        } else {
            result.extend(tangent_join(prev.0, prev.1, next.0, next.1)?);
        }
        prev = next;
    }
    Some(result)
}

pub(super) fn corner_footways(mesh: &Mesh, arms: &[ArmGeo], lanes: &[LaneEnd], centre: DVec3) -> Vec<PathRec> {
    let mut out = Vec::new();
    let c2 = centre.truncate();
    let footway = |i: usize, side: f64, kerb: DVec2| {
        let arm = &arms[i];
        let right = roads::right(arm.out);
        let mid = arm.end.truncate() + right * ((arm.right_w - arm.left_w) * 0.5);
        lanes.iter()
            .filter(|l| l.arm == i && l.kind == 1 && (l.pos.truncate() - mid).dot(right) * side > 0.0)
            .min_by(|a, b| a.pos.truncate().distance_squared(kerb).total_cmp(&b.pos.truncate().distance_squared(kerb)))
    };
    for corner in &mesh.corners {
        let (Some(first), Some(last)) = (corner.kerb.first(), corner.kerb.last()) else { continue };
        let (Some(a), Some(b)) = (footway(corner.from, -1.0, first.start), footway(corner.to, 1.0, last.end())) else { continue };
        let (p, q) = (a.pos.truncate(), b.pos.truncate());
        let (hp, hq) = (roads::norm_deg(arms[corner.from].out + 180.0), arms[corner.to].out);
        let segs = swept_segments(&corner.kerb, p, hp, q, hq)
            .or_else(|| tangent_join(p, hp, q, hq))
            .unwrap_or_else(|| {
                // Degenerate kerbs may have no non-looping tangent join. Keep
                // the pedestrian network connected, without adding side links.
                log::warn!("junction footway: no tangent join from {p:?} ({hp}) to {q:?} ({hq}), kerb={:?}", corner.kerb);
                let length = p.distance(q);
                if length < EPS { Vec::new() } else {
                    vec![Seg { start: p, heading: roads::heading_of(q - p), length, radius: 0.0 }]
                }
            });
        let total = roads::total_length(&segs);
        if total < EPS { continue; }
        let z = |at: f64| a.pos.z + (b.pos.z - a.pos.z) * (at / total) - centre.z;
        let mut run = 0.0;
        for mut seg in segs {
            let z0 = z(run);
            run += seg.length;
            seg.start -= c2;
            out.push(PathRec { seg, z0, z1: z(run), kind: 1, width: a.width.max(1.5), direction: 2, blinker: 0, light: None, from: None, bus: false, bicycle: None });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_chain(segs: &[Seg], p: DVec2, hp: f64, q: DVec2, hq: f64) {
        assert!(!segs.is_empty());
        assert!(meets(segs[0].start, segs[0].heading, p, hp), "{segs:?}");
        for pair in segs.windows(2) {
            assert!(meets(pair[0].end(), pair[0].end_heading(), pair[1].start, pair[1].heading), "{pair:?}");
        }
        let last = segs.last().unwrap();
        assert!(meets(last.end(), last.end_heading(), q, hq), "{segs:?}");
    }

    #[test]
    fn actual_setback_preserves_both_inside_and_outside_arcs() {
        for radius in [10.0_f64, -10.0] {
            let kerb = Seg { start: DVec2::ZERO, heading: 0.0, radius, length: radius.abs() * std::f64::consts::FRAC_PI_2 };
            // A 3.5 m paving profile, but the .sli path is 2.306 m from its kerb.
            let setback = 2.306;
            let p = kerb.start + roads::right(kerb.heading) * setback;
            let q = kerb.end() + roads::right(kerb.end_heading()) * setback;
            let old = Seg { start: kerb.start + roads::right(kerb.heading) * 1.75, radius: radius - 1.75, length: kerb.length * (radius - 1.75) / radius, ..kerb };
            let old_links = [p.distance(old.start), old.end().distance(q)];
            let paths = swept_segments(&[kerb], p, kerb.heading, q, kerb.end_heading()).unwrap();
            println!("input kerb={kerb:?}, lane start={p:?}, lane end={q:?}, setback={setback}; before: arc={old:?}, end={:?}, lateral links={old_links:?}; after: {paths:#?}, end={:?}", old.end(), paths.last().unwrap().end());
            assert!(old_links.iter().all(|d| *d > 0.5));
            assert_eq!(paths.len(), 1);
            assert!((paths[0].radius - (radius - setback)).abs() < EPS);
            check_chain(&paths, p, kerb.heading, q, kerb.end_heading());
        }
    }

    #[test]
    fn different_setbacks_join_tangentially_through_straight_and_arc() {
        let straight = Seg { start: DVec2::ZERO, heading: 0.0, length: 4.0, radius: 0.0 };
        let bend = Seg { start: straight.end(), heading: 0.0, length: 12.0 * std::f64::consts::FRAC_PI_2, radius: 12.0 };
        let p = straight.start + roads::right(0.0) * 2.306;
        let q = bend.end() + roads::right(bend.end_heading()) * 1.5;
        let old = [Seg { start: straight.start + roads::right(0.0) * 1.5, ..straight }, Seg { start: bend.start + roads::right(0.0) * 1.5, radius: 10.5, length: bend.length * 10.5 / 12.0, ..bend }];
        let paths = swept_segments(&[straight, bend], p, 0.0, q, bend.end_heading()).unwrap();
        println!("input kerb={:?}, p={p:?}, q={q:?}", [straight, bend]);
        println!("before: {old:#?}, start link={:?} -> {:?}, end={:?}; after: {paths:#?}, end={:?}", p, old[0].start, old[1].end(), paths.last().unwrap().end());
        check_chain(&paths, p, 0.0, q, bend.end_heading());
        for seg in &paths {
            assert!(seg.length > EPS);
        }
    }
}
