//! A crossing object made from AI path splines: the splines that carry traffic but are not
//! seen (they have `[path]`s and no drawn profile, or are `[onlyeditor]`) become the `[path]`s
//! of one `[onlyeditor]` object, so the crossing editor can work on them - their paths, their
//! lights and their light program. The road surface the player sees is other splines, which
//! stay as they are; this makes no mesh, no collision and no `[splinehelper]`.
//!
//! Every lane of every spline is one object path (or a few, for a spline whose height is a
//! cubic): the lane sits `x` metres to the right of the centre line, so it is the arc of
//! radius `R - x` with the same turn, as long as the centre line's own, and its height is the
//! centre line's plus the lane's own and the cant at its offset.

use glam::DVec3;
use omsi_geometry::SplineCurve;
use omsi_scenery::sli::Spline;

use crate::crossing_edit::{Crossing, Path};

/// How far a made path may be from the spline's lane, anywhere of the five places checked (m).
pub const TOLERANCE: f64 = 0.02;

/// The most pieces a lane of a cubic-height spline is cut into.
const MOST_PIECES: usize = 16;

/// The places along a path (as a fraction of its length) the result is checked at.
const CHECK_AT: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// A spline type this conversion takes: one that is not seen and has at least one `[path]`.
pub fn is_candidate(def: &Spline) -> bool {
    !crate::library::sli_visible(def) && !def.paths.is_empty()
}

/// Why a conversion stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvertError {
    /// The spline (its place in the list handed in) and its path, when one is at fault.
    pub spline: Option<usize>,
    pub path: Option<usize>,
    pub why: String,
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.spline, self.path) {
            (Some(s), Some(p)) => write!(f, "spline #{} path #{}: {}", s + 1, p + 1, self.why),
            (Some(s), None) => write!(f, "spline #{}: {}", s + 1, self.why),
            _ => write!(f, "{}", self.why),
        }
    }
}

/// One lane of a spline, as the map lays it out (`lanes::tile_lanes`'s own rule: a mirrored
/// spline's lanes are on the other side and run the other way).
#[derive(Clone, Debug)]
struct Lane {
    spline: usize,
    index: usize,
    curve: SplineCurve,
    x: f64,
    z: f64,
    kind: i32,
    width: f32,
    direction: i32,
}

/// The lane's path made of `n` pieces, placed from `org`.
fn pieces(l: &Lane, n: usize, org: DVec3) -> Result<Vec<Path>, String> {
    let c = &l.curve;
    let (r, len) = (c.radius, c.length);
    if !(len.is_finite() && len > 1e-6) {
        return Err(format!("the spline's length {len} is not usable"));
    }
    // (a right turn has its centre on the right: a lane x to the right is nearer it)
    let rp = if r == 0.0 { 0.0 } else { r - l.x };
    if r != 0.0 && (rp == 0.0 || rp.signum() != r.signum()) {
        return Err(format!("the lane (x={}) is on the other side of the curve's centre (radius {r}, lane radius {rp})", l.x));
    }
    let k = if r == 0.0 { 1.0 } else { rp.abs() / r.abs() };
    let hcw = c.half_cant_width.max(0.0);
    let cant_rate = (c.cant_end - c.cant_start) / 100.0 / len;
    let rise = |s: f64| (c.slope_at(s) - l.x.clamp(-hcw, hcw) * cant_rate) / k;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s0 = len * i as f64 / n as f64;
        let s1 = len * (i + 1) as f64 / n as f64;
        let p = c.offset_point(s0, l.x, l.z);
        let v = [
            (p.x - org.x) as f32,
            (p.y - org.y) as f32,
            (p.z - org.z) as f32,
            c.heading_at(s0).rem_euclid(360.0) as f32,
            rp as f32,
            (len * k / n as f64) as f32,
            rise(s0) as f32,
            rise(s1) as f32,
            l.kind as f32,
            l.width,
            l.direction as f32,
            0.0,
        ];
        out.push(Path { v, ..Path::default() });
    }
    Ok(out)
}

/// The distance of each made piece from the lane at the five places, as the map would draw
/// them: (piece, fraction, metres).
fn errors(l: &Lane, made: &[Path], org: DVec3) -> Vec<(usize, f64, f64)> {
    let pose = crate::place::Pose::of_object(org, [0.0; 3]);
    let n = made.len();
    let mut out = Vec::new();
    for (i, p) in made.iter().enumerate() {
        let c = p.curve();
        for f in CHECK_AT {
            let got = crate::object_paths::world_point(&c, f * c.length, &pose, None);
            let want = l.curve.offset_point(l.curve.length * (i as f64 + f) / n as f64, l.x, l.z);
            out.push((i, f, (got - want).length()));
        }
    }
    out
}

fn worst(e: &[(usize, f64, f64)]) -> f64 {
    e.iter().fold(0.0, |m, x| m.max(x.2))
}

/// Make one crossing's paths out of the splines: the curve of each (with its type's half cant
/// width), the type, and whether the spline is mirrored. Returns where the object stands (the
/// middle of the paths' box, at their lowest height) and its paths, in that frame.
pub fn convert(splines: &[(SplineCurve, &Spline, bool)]) -> Result<(DVec3, Vec<Path>), ConvertError> {
    let mut lanes: Vec<Lane> = Vec::new();
    for (si, (curve, def, mirror)) in splines.iter().enumerate() {
        log::info!(
            "crossing from splines: spline #{si}: start={:?} heading={} length={} radius={} grad_start={} grad_end={} delta_h={:?} cant_start={} cant_end={} mirror={mirror} half_cant_width={}",
            curve.start,
            curve.heading_deg,
            curve.length,
            curve.radius,
            curve.grad_start,
            curve.grad_end,
            curve.delta_h,
            curve.cant_start,
            curve.cant_end,
            curve.half_cant_width
        );
        let sign = if *mirror { -1.0 } else { 1.0 };
        for (pi, p) in def.paths.iter().enumerate() {
            let direction = match (p.direction, *mirror) {
                (0, true) => 1,
                (1, true) => 0,
                (d, _) => d,
            };
            if let Some(extra) = p.params.first() {
                log::warn!("crossing from splines: spline #{si} path #{pi} was a [path_2]: its extra value {extra} is dropped, it is written as a [path]");
            }
            let lane = Lane { spline: si, index: pi, curve: *curve, x: p.start[0] as f64 * sign, z: p.start[2] as f64, kind: p.kind, width: p.width, direction };
            log::info!("crossing from splines: spline #{si} path #{pi}: kind={} x={} z={} width={} direction={} (the type's {})", lane.kind, lane.x, lane.z, lane.width, lane.direction, p.direction);
            lanes.push(lane);
        }
        if !def.rail_enh.is_empty() || !def.third_rail.is_empty() {
            log::warn!("crossing from splines: spline #{si}: its [rail_enh] ({}) and [third_rail] ({}) are not carried over", def.rail_enh.len(), def.third_rail.len());
        }
    }
    let Some(first) = lanes.first() else {
        return Err(ConvertError { spline: None, path: None, why: "the splines have no [path] to make paths of".into() });
    };
    // (the first pass is placed from a point near the splines, the second from the box's
    // middle: both keep the numbers small, as f32 holds them)
    let provisional = first.curve.start;
    let mut counts: Vec<usize> = Vec::with_capacity(lanes.len());
    let mut bounds: Option<(DVec3, DVec3)> = None;
    for l in &lanes {
        let candidates = if l.curve.delta_h.is_some() { MOST_PIECES } else { 1 };
        let mut chosen: Option<(usize, Vec<Path>)> = None;
        let mut last_err = (0.0, String::new());
        for n in 1..=candidates {
            let made = pieces(l, n, provisional).map_err(|why| ConvertError { spline: Some(l.spline), path: Some(l.index), why })?;
            let e = worst(&errors(l, &made, provisional));
            if e <= TOLERANCE {
                chosen = Some((n, made));
                break;
            }
            last_err = (e, format!("{n} piece(s): {e:.4} m"));
        }
        let Some((n, made)) = chosen else {
            let why = format!("the lane is more than {TOLERANCE} m off even cut into {candidates} piece(s) (last try {})", last_err.1);
            log::info!("crossing from splines: aborted: spline #{} path #{}: {why}; lane={l:?}", l.spline, l.index);
            return Err(ConvertError { spline: Some(l.spline), path: Some(l.index), why });
        };
        for p in &made {
            for q in [provisional + p.start(), provisional + p.end()] {
                bounds = Some(match bounds {
                    None => (q, q),
                    Some((lo, hi)) => (lo.min(q), hi.max(q)),
                });
            }
        }
        counts.push(n);
    }
    let (lo, hi) = bounds.expect("a lane made at least one piece");
    // (to the millimetre: the map keeps the object's place as text)
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let org = DVec3::new(mm((lo.x + hi.x) / 2.0), mm((lo.y + hi.y) / 2.0), mm(lo.z));
    log::info!("crossing from splines: object origin {org:?} (box {lo:?} .. {hi:?})");

    let mut paths = Vec::new();
    let mut max_all = 0.0f64;
    for (l, n) in lanes.iter().zip(&counts) {
        let made = pieces(l, *n, org).map_err(|why| ConvertError { spline: Some(l.spline), path: Some(l.index), why })?;
        let e = errors(l, &made, org);
        let max = worst(&e);
        max_all = max_all.max(max);
        for (i, p) in made.iter().enumerate() {
            log::info!("crossing from splines: spline #{} path #{} piece {i}/{n}: R'={} L'={} N={n} v={:?}", l.spline, l.index, p.v[4], p.v[5], p.v);
            let errs: Vec<String> = e.iter().filter(|x| x.0 == i).map(|x| format!("{}={:.5}", x.1, x.2)).collect();
            log::info!("crossing from splines: spline #{} path #{} piece {i}: error at [{}] m", l.spline, l.index, errs.join(", "));
        }
        if max > TOLERANCE {
            let why = format!("the made path is {max:.4} m from the spline's lane (more than {TOLERANCE} m)");
            log::info!("crossing from splines: aborted: spline #{} path #{}: {why}; lane={l:?} paths={:?}", l.spline, l.index, made.iter().map(|p| p.v).collect::<Vec<_>>());
            return Err(ConvertError { spline: Some(l.spline), path: Some(l.index), why });
        }
        paths.extend(made);
    }
    log::info!("crossing from splines: {} paths from {} lanes, the worst error {max_all:.5} m", paths.len(), lanes.len());
    Ok((org, paths))
}

/// The `.sco` of the object: an editor-only object that is just its paths.
pub fn sco_text(name: &str, paths: Vec<Path>) -> String {
    let body = Crossing { paths, ..Default::default() }.section();
    format!("[friendlyname]\n{name}\n\n[groups]\n1\nopenMapper\n\n[onlyeditor]\n\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec2;
    use omsi_scenery::PathDef;

    fn curve(radius: f64, length: f64) -> SplineCurve {
        SplineCurve {
            start: DVec3::new(1234.5, -678.9, 12.0),
            heading_deg: 37.0,
            length,
            radius,
            grad_start: 0.0,
            grad_end: 0.0,
            delta_h: None,
            cant_start: 0.0,
            cant_end: 0.0,
            skew_start: 0.0,
            skew_end: 0.0,
            tex_offset: 0.0,
            seed: 1,
            half_cant_width: 3.0,
        }
    }

    fn def(lanes: &[(f32, i32)]) -> Spline {
        Spline { paths: lanes.iter().map(|&(x, d)| PathDef { kind: 0, start: [x, 0.0, 0.0], width: 3.5, direction: d, ..Default::default() }).collect(), ..Default::default() }
    }

    fn worst_of(c: &SplineCurve, d: &Spline, mirror: bool, org: DVec3, paths: &[Path]) -> f64 {
        // (a path per lane: N = 1)
        assert_eq!(paths.len(), d.paths.len());
        let pose = crate::place::Pose::of_object(org, [0.0; 3]);
        let mut m = 0.0f64;
        for (p, q) in paths.iter().zip(&d.paths) {
            let x = q.start[0] as f64 * if mirror { -1.0 } else { 1.0 };
            let pc = p.curve();
            for f in CHECK_AT {
                let got = crate::object_paths::world_point(&pc, f * pc.length, &pose, None);
                m = m.max((got - c.offset_point(c.length * f, x, q.start[2] as f64)).length());
            }
        }
        m
    }

    #[test]
    fn crossing_from_splines_straight_lanes() {
        let c = curve(0.0, 40.0);
        let d = def(&[(-1.75, 0), (1.75, 1)]);
        let (org, paths) = convert(&[(c, &d, false)]).unwrap();
        assert_eq!(paths.len(), 2);
        assert!(worst_of(&c, &d, false, org, &paths) < 0.02);
        assert_eq!(paths[0].direction(), 0);
        assert_eq!(paths[1].direction(), 1);
        assert_eq!(paths[0].radius(), 0.0);
        assert!((paths[0].length() - 40.0).abs() < 1e-4);
        assert!((paths[0].heading() - 37.0).abs() < 1e-4);
        assert_eq!(paths[0].turn(), 0);
        assert!((paths[0].width() - 3.5).abs() < 1e-6);
    }

    #[test]
    fn crossing_from_splines_arcs_have_the_offset_radius_and_length() {
        for r in [30.0, -30.0] {
            let c = curve(r, 25.0);
            let d = def(&[(-1.75, 0), (1.75, 0), (-3.0, 1)]);
            let (org, paths) = convert(&[(c, &d, false)]).unwrap();
            assert!(worst_of(&c, &d, false, org, &paths) < 0.02, "R={r}");
            for (p, q) in paths.iter().zip(&d.paths) {
                let rp = r - q.start[0] as f64;
                assert!((p.radius() - rp).abs() < 1e-4, "R'={rp}, got {}", p.radius());
                let lp = 25.0 * rp.abs() / r.abs();
                assert!((p.length() - lp).abs() < 1e-3, "L'={lp}, got {}", p.length());
                assert_eq!(p.radius().signum(), r.signum(), "the same turn");
            }
        }
    }

    #[test]
    fn crossing_from_splines_slope_and_cant_are_one_piece() {
        let mut c = curve(40.0, 30.0);
        c.grad_start = 3.0;
        c.grad_end = -2.0;
        c.cant_start = 2.0;
        c.cant_end = -4.0;
        // (x=5 is past the half cant width of 3: the cant lifts no further there)
        let d = def(&[(-1.75, 0), (1.75, 1), (5.0, 0)]);
        let (org, paths) = convert(&[(c, &d, false)]).unwrap();
        assert_eq!(paths.len(), 3, "one piece a lane");
        let w = worst_of(&c, &d, false, org, &paths);
        assert!(w < 0.02, "{w}");
        assert!((paths[0].slope_start() - paths[0].slope_end()).abs() > 1e-6, "the grade changes along it");
    }

    #[test]
    fn crossing_from_splines_cubic_height_is_cut_into_pieces() {
        let mut c = curve(-60.0, 100.0);
        c.grad_start = 0.0;
        c.grad_end = 0.0;
        c.delta_h = Some(8.0);
        c.cant_start = 3.0;
        c.cant_end = -3.0;
        let d = def(&[(-1.75, 0), (1.75, 1)]);
        let (org, paths) = convert(&[(c, &d, false)]).unwrap();
        assert!(paths.len() > 2 && paths.len() <= 2 * MOST_PIECES, "cut: {}", paths.len());
        // (every piece within the tolerance of the lane it is of)
        let n = paths.len() / 2;
        let pose = crate::place::Pose::of_object(org, [0.0; 3]);
        for (lane, x) in [-1.75, 1.75].into_iter().enumerate() {
            for i in 0..n {
                let p = &paths[lane * n + i];
                let pc = p.curve();
                for f in CHECK_AT {
                    let got = crate::object_paths::world_point(&pc, f * pc.length, &pose, None);
                    let want = c.offset_point(c.length * (i as f64 + f) / n as f64, x, 0.0);
                    assert!((got - want).length() < 0.02, "lane {lane} piece {i} at {f}: {}", (got - want).length());
                }
            }
        }
        // (the pieces follow one another)
        for w in paths[..n].windows(2) {
            let end = org + w[0].end();
            let next = org + w[1].start();
            assert!((end - next).length() < 0.03, "{end:?} vs {next:?}");
        }
    }

    #[test]
    fn crossing_from_splines_mirror_flips_the_side_and_the_way() {
        let c = curve(0.0, 20.0);
        let d = def(&[(1.75, 0), (-1.75, 1), (0.0, 2)]);
        let (org, paths) = convert(&[(c, &d, true)]).unwrap();
        assert!(worst_of(&c, &d, true, org, &paths) < 0.02);
        let side = |p: &Path| {
            let d = DVec2::new(37f64.to_radians().cos(), -(37f64.to_radians().sin()));
            (org + p.start() - c.start).truncate().dot(d)
        };
        assert!((side(&paths[0]) + 1.75).abs() < 0.01, "x is negated: {}", side(&paths[0]));
        assert!((side(&paths[1]) - 1.75).abs() < 0.01);
        assert_eq!([paths[0].direction(), paths[1].direction(), paths[2].direction()], [1, 0, 2]);
    }

    #[test]
    fn crossing_from_splines_a_lane_past_the_centre_is_an_error() {
        let c = curve(2.0, 3.0);
        let d = def(&[(1.0, 0), (3.0, 0)]);
        let e = convert(&[(curve(0.0, 10.0), &def(&[(0.0, 0)]), false), (c, &d, false)]).unwrap_err();
        assert_eq!((e.spline, e.path), (Some(1), Some(1)), "{e}");
        // (on the centre itself the radius is none)
        let d = def(&[(2.0, 0)]);
        let e = convert(&[(c, &d, false)]).unwrap_err();
        assert_eq!((e.spline, e.path), (Some(0), Some(0)), "{e}");
        assert!(convert(&[]).is_err());
    }

    #[test]
    fn crossing_from_splines_origin_is_the_box_middle_and_the_text_reads_back() {
        let mut a = curve(0.0, 10.0);
        a.heading_deg = 90.0;
        a.start = DVec3::new(100.0, 200.0, 5.0);
        a.grad_end = 10.0;
        a.grad_start = 10.0;
        let mut b = a;
        b.start = DVec3::new(100.0, 210.0, 3.0);
        b.heading_deg = 0.0;
        b.grad_start = 0.0;
        b.grad_end = 0.0;
        let d = def(&[(0.0, 0)]);
        let (org, paths) = convert(&[(a, &d, false), (b, &d, false)]).unwrap();
        // (box: x 100..110 for the first, 100 for the second; y 200 and 200..220)
        let pts: Vec<DVec3> = paths.iter().flat_map(|p| [org + p.start(), org + p.end()]).collect();
        let lo = pts.iter().fold(DVec3::splat(f64::MAX), |m, p| m.min(*p));
        let hi = pts.iter().fold(DVec3::splat(f64::MIN), |m, p| m.max(*p));
        assert!((org.x - (lo.x + hi.x) / 2.0).abs() < 2e-3 && (org.y - (lo.y + hi.y) / 2.0).abs() < 2e-3, "{org:?} {lo:?} {hi:?}");
        assert!((org.z - lo.z).abs() < 2e-3, "z is the lowest: {org:?} {lo:?}");
        assert!(paths.iter().all(|p| p.start().z >= -1e-4 && p.end().z >= -1e-4));

        let text = sco_text("Crossing", paths.clone());
        let sheet = crate::crossing_edit::Sheet::parse(&text);
        assert_eq!(sheet.crossing.paths.len(), paths.len());
        for (a, b) in sheet.crossing.paths.iter().zip(&paths) {
            assert_eq!(a.v, b.v);
        }
        assert!(text.contains("[onlyeditor]") && text.contains("[friendlyname]\nCrossing"));
    }

    #[test]
    fn crossing_from_splines_candidates_are_the_unseen_ones_with_paths() {
        let mut d = def(&[(0.0, 0)]);
        assert!(is_candidate(&d), "no profile: unseen");
        d.only_editor = true;
        assert!(is_candidate(&d));
        let road = Spline { profiles: vec![omsi_scenery::sli::SplineProfile { points: vec![Default::default(), Default::default()], ..Default::default() }], paths: d.paths.clone(), ..Default::default() };
        assert!(crate::library::sli_visible(&road) && !is_candidate(&road), "a seen road is not");
        assert!(!is_candidate(&Spline::default()), "no path");
    }
}
