//! Streets built from a street model: the road types picked, the plans of pieces merged into one road, and
//! what a build reports.

use super::*;
use crate::street_model::union_root;

/// Whether `p` lies within 12 m of a place an author's junction was found at (see `aj_keep`).
pub(super) fn aj_kept(keep: &std::collections::HashSet<(i64, i64)>, p: DVec2) -> bool {
    let c = ((p.x / 16.0).floor() as i64, (p.y / 16.0).floor() as i64);
    keep.contains(&c)
}

/// A spline by its IDCode, looked for first in the tiles round `near` (a linked piece lies in
/// the same tile or the next), then (`everywhere`) in all of them.
pub(super) fn find_near(doc: &Document, near: Option<TileKey>, id: i64, everywhere: bool) -> Option<(TileKey, &MapSpline)> {
    if id == 0 {
        return None;
    }
    if let Some(k) = near {
        for dx in -1..=1 {
            for dy in -1..=1 {
                let q = (k.0 + dx, k.1 + dy);
                if let Some(s) = doc.tiles.get(&q).and_then(|t| t.tile.splines.iter().find(|s| s.id == id && !s.deleted)) {
                    return Some((q, s));
                }
            }
        }
    }
    if everywhere { doc.find_spline(id) } else { None }
}

/// The length of a road from one end along its linked pieces (m, at most 200).
fn chain_length(doc: &Document, k: TileKey, id: i64, from_end: bool) -> f64 {
    let mut total = 0.0;
    let (mut k, mut id, mut fwd) = (k, id, !from_end);
    for _ in 0..20 {
        let Some(s) = doc.spline(k, id) else { break };
        total += s.length;
        let next = if fwd { s.next_id } else { s.prev_id };
        if next == 0 || total > 200.0 {
            break;
        }
        let Some((nk, ns)) = doc.tiles.iter().find_map(|(tk, t)| t.tile.splines.iter().find(|x| x.id == next && !x.deleted).map(|x| (*tk, x))) else { break };
        // (going on the same way when the next piece starts where this one ended)
        fwd = ns.prev_id == id;
        k = nk;
        id = next;
    }
    total
}

/// Elevation source for CS1 surface streets only. Structures keep their design.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cs1Height {
    #[default]
    Original,
    Terrain,
    Fixed(f64),
}

/// The spline types a street model is built with.
#[derive(Clone, Debug, Default)]
pub struct StreetTypes {
    pub cs1_height: Cs1Height,
    pub cs1_markings: crate::street_model::Cs1Markings,
    /// By class (0 main, 1 street, 2 service): two-way type and one-way type.
    pub road: [(String, String); 3],
    pub path: String,
    /// Types with their carriageway widths: a street takes the nearest to its (measured) width.
    pub choices: Vec<crate::street_model::TypeChoice>,
    /// Make each street's own type with the road maker from these textures (roadway, paving).
    pub make: Option<(std::path::PathBuf, std::path::PathBuf)>,
    /// The ground layer laid under hardstanding: an apron at each dead end of a street, and the
    /// car parks and paved yards given in `paved`.
    pub apron: Option<usize>,
    /// Paved areas (closed outlines, world): car parks, yards.
    pub paved: Vec<Vec<DVec2>>,
    /// The designed heights of the roads where they leave the ground: the streets are laid at
    /// them, so their plates are made for the heights the roads end up at.
    pub heights: Option<std::sync::Arc<crate::street_model::Heights>>,
    /// The model's nodes whose junction has traffic lights (its signal heads stand at the
    /// kerb of each arm traffic comes in by, bound to the junction's light program).
    pub lights: std::collections::HashSet<usize>,
    /// Where footways cross the roads (world): an arm of a junction with one across it, near
    /// the junction, gets a zebra crossing.
    pub crossings: Vec<DVec2>,
}

/// A merge (or diverge) as it is laid: its long plate runs `lu` metres back up the main road
/// from the model's node and `ld` on down it; the slip road ends (or starts) at `at`, beside
/// the plate's upstream end (a merge) or downstream end (a diverge), running `heading`; it
/// leaves its own course `approach` metres from there.
#[derive(Clone, Copy, Debug)]
pub struct MergePlan {
    pub m: crate::street_model::Merge,
    pub lu: f64,
    pub ld: f64,
    pub at: DVec2,
    pub heading: f64,
    pub approach: f64,
}

/// The merges of the model as they can be laid with these types (one that has no room is
/// left out: an ordinary junction is made there).
pub fn merge_plans(net: &crate::street_model::Network, typ: &[Option<(String, f64)>], assets: &mut Assets) -> Vec<MergePlan> {
    let len = |si: usize| net.streets[si].axis.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>();
    let mut out: Vec<MergePlan> = Vec::new();
    let mut taken: std::collections::HashSet<(usize, bool)> = Default::default();
    for m in &net.merges {
        let beside = if m.diverge { m.main_out } else { m.main_in };
        let (Some(main_t), Some(ramp_t), Some(_), Some(_)) = (&typ[beside], &typ[m.ramp], &typ[m.main_in], &typ[m.main_out]) else { continue };
        let (Some(me), Some(re)) = (assets.spline(&main_t.0).and_then(|x| crate::pocket::extent(&x)), assets.spline(&ramp_t.0).and_then(|x| crate::pocket::extent(&x))) else { continue };
        // (edge to edge: the main road's outer edge on the slip road's side, the slip road's
        // edge on the main road's side; the splines run the way their traffic does)
        let o = if m.right { me.1 as f64 - re.0 as f64 } else { re.1 as f64 - me.0 as f64 };
        let t = (net.way_at(m.main_in, true, 15.0) + net.way_at(m.main_out, false, 15.0)).normalize_or_zero();
        if t == DVec2::ZERO {
            continue;
        }
        let class = net.streets[m.main_in].class.min(net.streets[m.main_out].class);
        let full = if class == 0 { 60.0 } else { 36.0 };
        let (mut lu, mut ld) = if m.diverge { (full * 0.6, full * 0.4) } else { (full * 0.4, full * 0.6) };
        let f = 1f64.min(0.45 * len(m.main_in) / lu).min(0.45 * len(m.main_out) / ld);
        lu *= f;
        ld *= f;
        if lu + ld < 14.0 {
            continue;
        }
        // (the slip road leaves its course this far before its end, and keeps the rest: as far
        // as it has room for, at most half of it, the other half being its other end's)
        // (a short slip road: the plate's part beside it shortened to what it has room for)
        let approach = ((if m.diverge { ld } else { lu }) + 30.0).max(o * 4.0).min(0.48 * len(m.ramp));
        let bend = o.max(8.0);
        let room = approach - bend;
        if room < 6.0 {
            continue;
        }
        if m.diverge { ld = ld.min(room) } else { lu = lu.min(room) }
        if lu + ld < 14.0 || !taken.insert((m.ramp, !m.diverge)) {
            continue;
        }
        let nrm = if m.right { DVec2::new(t.y, -t.x) } else { DVec2::new(-t.y, t.x) };
        let p = net.nodes[m.node];
        let at = if m.diverge { p + t * ld + nrm * o } else { p - t * lu + nrm * o };
        out.push(MergePlan { m: *m, lu, ld, at, heading: roads::heading_of(t), approach });
    }
    out
}

/// A slip road's axis with its ends brought alongside the main roads: the axis kept up to
/// `approach` metres from such an end, fitted, and carried on from there by two arcs to the
/// end given (where, which way). `ends`: for its start and for its end.
pub(super) fn slip_axis(axis: &[DVec2], class: u8, ends: [Option<(DVec2, f64, f64)>; 2]) -> Option<Vec<Seg>> {
    let total: f64 = axis.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    // (the point `d` metres along)
    let at = |d: f64| -> (usize, DVec2) {
        let mut run = 0.0;
        for (i, w) in axis.windows(2).enumerate() {
            let l = (w[1] - w[0]).length();
            if run + l >= d {
                return (i, w[0] + (w[1] - w[0]) * ((d - run) / l.max(1e-9)));
            }
            run += l;
        }
        (axis.len() - 2, axis[axis.len() - 1])
    };
    let a = ends[0].map(|e| e.2).unwrap_or(0.0);
    let b = total - ends[1].map(|e| e.2).unwrap_or(0.0);
    if b - a < 5.0 {
        return None;
    }
    let (ia, pa) = at(a);
    let (ib, pb) = at(b);
    let mut kept: Vec<DVec2> = vec![pa];
    kept.extend(axis[ia + 1..=ib].iter().copied().filter(|q| (*q - pa).length() > 0.5 && (*q - pb).length() > 0.5));
    kept.push(pb);
    let mut segs = crate::street_model::fit_g1(&kept, class);
    if segs.is_empty() {
        return None;
    }
    let link = |p: DVec2, hp: f64, q: DVec2, hq: f64| -> Option<Vec<Seg>> {
        roads::biarc(p, hp, q, hq).filter(|s| s.iter().all(|g| g.radius == 0.0 || g.radius.abs() > 15.0)).or_else(|| crate::ed_author::chain_through(&[p, q], Some(hp), Some(hq)).ok())
    };
    if let Some((p, h, _)) = ends[0] {
        let first = segs[0];
        let mut lead = link(p, h, first.start, first.heading)?;
        lead.extend(segs);
        segs = lead;
    }
    if let Some((p, h, _)) = ends[1] {
        let last = *segs.last().unwrap();
        segs.extend(link(last.end(), last.end_heading(), p, h)?);
    }
    Some(segs)
}

/// What `build_streets` made.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct StreetReport {
    pub loops_merged: usize,
    /// The paved areas (aprons at dead ends, car parks): outlines in world metres.
    pub hardstanding: Vec<Vec<[f64; 2]>>,
    pub aprons: usize,
    pub trees_off_paving: usize,
    pub paved: usize,
    pub streets: usize,
    pub pieces: usize,
    pub plates: usize,
    /// Junctions made with traffic lights.
    pub lit: usize,
    /// Merges and diverges laid as slip roads alongside, with their long plates.
    pub merges: usize,
    /// Merges and diverges the model has (those with no room are ordinary junctions), and
    /// where those laid alongside are.
    pub merges_found: usize,
    pub merge_at: Vec<[f64; 2]>,
    /// Drives and yard roads ended at a street's edge, with no plate.
    pub drives: usize,
    pub joined: usize,
    pub paths: usize,
    pub skipped: Vec<String>,
    /// OSM owners for which an embedded CS1 rail cross-section was actually laid.
    pub embedded_track_ways: std::collections::BTreeSet<i64>,
    pub bicycle_lanes_without_paths: usize,
}

#[derive(Default)]
struct StreetTerrain {
    // Only CS1 pieces. A missing owner is a structure, including a portal at grade.
    pieces: std::collections::BTreeMap<(TileKey, i64), Option<usize>>,
    plates: Vec<(DVec3, f64, Vec<DVec3>)>,
}

impl StreetTerrain {
    // Cutting the start off a road can give the surviving piece a new ID.
    fn trim(&mut self, doc: &mut Document, k: TileKey, id: i64, end: bool, back: f64) -> Option<(TileKey, i64, bool)> {
        let cut = doc.trim(k, id, end, back)?;
        if let Some(&owner) = self.pieces.get(&(k, id)) {
            self.pieces.insert((cut.0, cut.1), owner);
        }
        Some(cut)
    }

    fn apply(self, editor: &mut Editor, net: &crate::street_model::Network, types: &[Option<(String, f64)>]) {
        let Some(doc) = editor.doc.as_ref() else { return };
        let mut streets = std::collections::BTreeMap::new();
        for ((k, id), owner) in self.pieces {
            let Some(si) = owner else { continue };
            let Some(sp) = doc.spline(k, id) else { continue };
            streets.entry(si).or_insert_with(Vec::new).push(omsi_geometry::SplineCurve::from_map(sp, tile_origin(k)));
        }
        // Compare the nearest samples from each street at shared terrain vertices.
        let mut seen: std::collections::HashMap<_, Vec<(usize, DVec3)>> = Default::default();
        let mut conflicts = std::collections::BTreeMap::new();
        let mut widths = std::collections::BTreeMap::new();
        for (si, curves) in streets {
            let Some((_, half)) = &types[si] else { continue };
            if log::log_enabled!(log::Level::Info) {
                for (key, (_, p)) in ground_footprint(&curves, *half) {
                    let others = seen.entry(key).or_default();
                    for &(other, q) in others.iter() {
                        let dz = (p.z - q.z).abs();
                        if dz < 1e-6 { continue; }
                        let distance = p.truncate().distance(q.truncate());
                        conflicts.entry((other, si)).or_insert_with(std::collections::BTreeMap::new)
                            .insert(key, (distance, dz));
                    }
                    others.push((si, p));
                }
            }
            widths.entry(half.to_bits()).or_insert_with(Vec::new).extend(curves);
        }
        drop(seen);
        // The same two streets can approach each other several times. Log each
        // connected overlap once, at its closest conflicting pair of samples.
        for ((a, b), mut cells) in conflicts {
            while let Some((key, mut closest)) = cells.pop_first() {
                let mut stack = vec![key];
                while let Some((x, y)) = stack.pop() {
                    for gx in x - 1..=x + 1 {
                        for gy in y - 1..=y + 1 {
                            if let Some(pair) = cells.remove(&(gx, gy)) {
                                if pair < closest { closest = pair; }
                                stack.push((gx, gy));
                            }
                        }
                    }
                }
                log::info!("CS1 terrain overlap ways={:?} and {:?} distance={:.3}m height_difference={:.3}m",
                    net.streets[a].ways, net.streets[b].ways, closest.0, closest.1);
            }
        }
        for (bits, curves) in widths {
            let half = f64::from_bits(bits);
            let pts: Vec<_> = curves.iter().flat_map(|c| (0..=8).map(move |i| c.point_at(c.length * i as f64 / 8.0).truncate())).collect();
            editor.touch_around(&pts, half + 12.0);
            if let Some(doc) = editor.doc.as_mut() { conform_ground(doc, &curves, half); }
        }
        for (centre, radius, ends) in self.plates {
            editor.touch_around(&[centre.truncate()], radius + 9.0);
            if let Some(doc) = editor.doc.as_mut() { conform_disc(doc, centre, radius, &ends); }
        }
    }
}

impl Editor {
    /// A junction plate from road ends given by the street model (the arms are named, never
    /// searched for): three or more ends cut back and plated; two ends joined (in line: linked;
    /// at an angle or of different widths: a bend or a taper). Whether anything was made.
    pub fn plate_from_ends(&mut self, assets: &mut Assets, ends: &[(TileKey, i64, bool)]) -> Result<bool, String> {
        self.plate_from_ends_with(assets, ends, &PlateAsk::default())
    }

    /// As `plate_from_ends`, with what is asked for over the road styles' defaults.
    pub fn plate_from_ends_with(&mut self, assets: &mut Assets, ends: &[(TileKey, i64, bool)], ask: &PlateAsk) -> Result<bool, String> {
        self.build_plate(assets, ends, ask, &mut StreetTerrain::default())
    }

    fn build_plate(&mut self, assets: &mut Assets, ends: &[(TileKey, i64, bool)], ask: &PlateAsk, terrain: &mut StreetTerrain) -> Result<bool, String> {
        let (Some(content), asphalt) = (self.content_dir.clone(), self.asphalt.clone()) else { return Err("no content folder".into()) };
        let styles = self.road_styles.clone();
        let cs1 = ends.iter().any(|e| terrain.pieces.contains_key(&(e.0, e.1)));
        let (follow, adapt) = (self.follow_ground && !cs1, self.auto_adapt);
        let Some(doc) = self.doc.as_ref() else { return Err("no map".into()) };
        // each end: where, which way it points out of its road, its half width
        let mut info: Vec<(TileKey, i64, bool, DVec3, f64, f64)> = Vec::new();
        for &(k, id, at_end) in ends {
            let Some(sp) = doc.spline(k, id) else { continue };
            let half = assets.spline(&sp.file).map(|m| m.half_width as f64).unwrap_or(3.0);
            let c = omsi_geometry::SplineCurve::from_map(sp, tile_origin(k));
            if at_end {
                info.push((k, id, true, c.end_point(), roads::norm_deg(c.heading_at(sp.length) + 180.0), half));
            } else {
                info.push((k, id, false, c.point_at(0.0), c.heading_at(0.0), half));
            }
        }
        if info.len() < 2 {
            return Err(format!("{} of {} ends found", info.len(), ends.len()));
        }
        let centre = info.iter().map(|e| e.3).sum::<DVec3>() / info.len() as f64;
        let headings: Vec<f64> = info.iter().map(|e| e.4).collect();
        let sharpest = headings.iter().enumerate().flat_map(|(i, a)| headings.iter().skip(i + 1).map(move |b| (roads::norm_deg(a - b + 180.0) - 180.0).abs())).fold(180.0f64, f64::min);
        let halves: Vec<f64> = info.iter().map(|e| e.5).collect();
        let doc = self.doc.as_mut().unwrap();
        if info.len() == 2 {
            let original_arms: Vec<_> = info.iter().map(|e| crate::junction::Arm { key:e.0,id:e.1,at_end:e.2 }).collect();
            let special = crate::junction::has_special_arms(doc, &original_arms);
            let step = (halves[0] - halves[1]).abs();
            // in line and of one width: the two roads simply go on into each other; where they
            // do not meet exactly (a step or a kink, however small), both are cut back a little
            // and a smooth piece of the same road laid between them
            // (of one width at any angle: a bend of the road itself, never a plate)
            if step < 0.25 {
                let gap = (info[0].3 - info[1].3).length();
                let kink = 180.0 - sharpest;
                let same_type = doc.spline(info[0].0,info[0].1).zip(doc.spline(info[1].0,info[1].1))
                    .is_some_and(|(a,b)| a.file.eq_ignore_ascii_case(&b.file) && a.mirror == b.mirror && info[0].2 != info[1].2);
                if gap < 0.02 && kink < 0.3 && (!special || same_type) {
                    return Ok(crate::check::apply_link(doc, (info[0].0, info[0].1, info[0].2), (info[1].0, info[1].1, info[1].2)));
                }
                let shortest = info.iter().map(|e| chain_length(doc, e.0, e.1, e.2)).fold(f64::MAX, f64::min);
                // (room for an arc of twice the road's half width, at least 4 m, round the bend)
                let r = (2.0 * halves[0]).max(4.0);
                let mut back = (r * (kink.to_radians() * 0.5).tan() + 0.5 + gap * 4.0).min(shortest * 0.4);
                if special { back = back.max((halves[0].max(halves[1])+2.0).min(shortest*0.4)); }
                if kink >= 30.0 && info.iter().any(|e| doc.spline(e.0, e.1)
                    .and_then(|sp| assets.spline(&sp.file))
                    .is_some_and(|m| m.def.paths.iter().any(|p| p.kind == 1)))
                {
                    back = back.max(crate::junction::radius_at(&halves, sharpest.max(20.0))
                        + crate::junction::TURN_LEAD).min(shortest * 0.8);
                }
                let file = doc.spline(info[0].0, info[0].1).map(|s| s.file.clone()).unwrap_or_default();
                let cut: Vec<(TileKey, i64, bool)> = info.iter().filter_map(|e| if back > 0.05 { terrain.trim(doc, e.0, e.1, e.2, back) } else { Some((e.0, e.1, e.2)) }).collect();
                if cut.len() != 2 {
                    return Err("joint: a road could not be cut back".into());
                }
                let (Some(a), Some(b)) = (crate::ed_author::end_of(doc, cut[0]), crate::ed_author::end_of(doc, cut[1])) else { return Err("joint: ends lost".into()) };
                // A two-arm bend with pedestrian paths is a junction plate,
                // not a plain bend of the first road's spline: both sidewalk
                // sides must be connected. Do not require automatic lights.
                let arms = cut.iter().map(|&(key, id, at_end)| crate::junction::Arm { key, id, at_end }).collect::<Vec<_>>();
                let has_walks = arms.iter().any(|arm| {
                    doc.spline(arm.key, arm.id)
                        .and_then(|sp| assets.spline(&sp.file))
                        .is_some_and(|model| model.def.paths.iter().any(|p| p.kind == 1))
                });
                if has_walks || crate::junction::has_special_arms(doc, &arms) {
                    let opts = crate::junction::Options::default();
                    match crate::junction::make_with(doc, assets, &content, asphalt.as_deref(), centre, &arms, &opts) {
                        Ok(_) => return Ok(true),
                        Err(e) if special => return Err(format!("two-arm bicycle/rail plate: {e}")),
                        Err(e) => log::warn!("two-arm sidewalk plate: {e}"),
                    }
                }
                let segs = crate::ed_author::chain_through(&[a.0.truncate(), b.0.truncate()], Some(a.1), Some(roads::norm_deg(b.1 + 180.0)))?;
                crate::ed_author::lay_chain_in(doc, &file, &segs, Some(cut[0]), Some(cut[1]), 0.0)?;
                return Ok(true);
            }
            let back = if adapt && step >= 0.25 { taper_back(step) } else { halves.iter().cloned().fold(3.0, f64::max) + 2.0 };
            // (never more than 40 % of the shorter road: a short piece is not eaten by its joint)
            let shortest = info.iter().filter_map(|e| doc.spline(e.0, e.1).map(|_s| chain_length(doc, e.0, e.1, e.2))).fold(f64::MAX, f64::min);
            let back = match ask.back {
                Some(b) => b.max(0.0),
                None => back.min(shortest * 0.4).max(1.0),
            };
            let arms: Vec<crate::junction::Arm> = info.iter().filter_map(|e| if back > 0.01 { terrain.trim(doc, e.0, e.1, e.2, back) } else { Some((e.0, e.1, e.2)) }).map(|x| crate::junction::Arm { key: x.0, id: x.1, at_end: x.2 }).collect();
            if arms.len() != 2 {
                return Err(format!("joint: {} arms left after cutting back {back:.1} m", arms.len()));
            }
            if !join_two(doc, assets, adapt, follow, &content, asphalt.as_deref(), &arms[0], &arms[1]) && special {
                return Err("two-arm bicycle/rail plate could not be generated".into());
            }
            return Ok(true);
        }
        let corner = info.iter().filter_map(|e| doc.spline(e.0, e.1).map(|s| styles.get(&s.file).corner)).fold(1.0f64, f64::max).clamp(0.5, 3.0);
        let r = crate::junction::radius_at(&halves, sharpest.max(20.0)) * corner;
        // (paths meet in a small paved plate: a fixed short cut-back, not the roads' clearance)
        let footway = halves.iter().all(|h| *h <= 2.5);
        let back = if footway { vec![2.5; info.len()] } else { crate::junction::cut_back(doc, assets, &info.iter().map(|e| Some((e.0, e.1, e.2))).collect::<Vec<_>>(), r) };
        // (no arm is cut back by more than 45 % of its road: an arm is never eaten by its plate)
        let back: Vec<f64> = match (&ask.backs, ask.back) {
            // (asked for, end by end: a merge's long plate)
            (Some(b), _) if b.len() == info.len() => b.iter().map(|x| x.max(0.0)).collect(),
            // (asked for: the roads already end where the plate is to begin, or this far back)
            (_, Some(b)) => vec![b.max(0.0); info.len()],
            _ => info.iter().zip(back).map(|(e, b)| b.min(chain_length(doc, e.0, e.1, e.2) * 0.45).max(0.5)).collect(),
        };
        let arm_dbg: Vec<(i64, bool, f64, f64, i64, i64)> = info.iter().map(|e| { let s = doc.spline(e.0, e.1); (e.1, e.2, (chain_length(doc, e.0, e.1, e.2) * 10.0).round() / 10.0, s.map(|s| (s.length * 10.0).round() / 10.0).unwrap_or(-1.0), s.map(|s| s.prev_id).unwrap_or(0), s.map(|s| s.next_id).unwrap_or(0)) }).collect();
        let arms: Vec<crate::junction::Arm> = info.iter().zip(&back).filter_map(|(e, b)| if *b > 0.01 { terrain.trim(doc, e.0, e.1, e.2, *b) } else { Some((e.0, e.1, e.2)) }).map(|x| crate::junction::Arm { key: x.0, id: x.1, at_end: x.2 }).collect();
        if arms.len() < 3 {
            return Err(format!("{} of {} arms left after cutting back {:?} (arms: {:?})", arms.len(), info.len(), back.iter().map(|b| (b * 10.0).round() / 10.0).collect::<Vec<_>>(), arm_dbg));
        }
        // (cut back further where a corner has no room to be rounded off: a side street cut
        // back to the main road's kerb met it in a sharp corner; a few times over, as an arm cut
        // back can bring its other corner's kerb lines to meet inside the plate)
        let mut arms = arms;
        if !footway && ask.back.is_none() && ask.backs.is_none() {
            for _ in 0..2 {
                let extra = crate::junction::corner_room_at_least(doc, assets, &arms, 8.0, 5.0);
                let mut cut = false;
                for (a, e) in arms.iter_mut().zip(extra) {
                    let e = e.min(reach_along(doc, a.key, a.id, a.at_end) * 0.45 - 1.0);
                    if e > 0.05 {
                        if let Some(x) = terrain.trim(doc, a.key, a.id, a.at_end, e) {
                            *a = crate::junction::Arm { key: x.0, id: x.1, at_end: x.2 };
                            cut = true;
                        }
                    }
                }
                if !cut {
                    break;
                }
            }
        }
        let mut opts = style_options(doc, &styles, &arms, centre);
        if let Some(l) = ask.lights {
            opts.lights = l;
        }
        if let Some(c) = &ask.crossings {
            // (by the arms as given: the heading out of the junction along each)
            opts.crossings = c.iter().filter_map(|&i| info.get(i)).map(|e| roads::heading_of(e.3.truncate() - centre.truncate())).collect();
        }
        match crate::junction::make_with(doc, assets, &content, asphalt.as_deref(), centre, &arms, &opts) {
            Ok(_) => {
                if self.follow_ground && cs1 && arms.iter().all(|a| matches!(terrain.pieces.get(&(a.key, a.id)), Some(Some(_)))) {
                    let radius = crate::junction::reach(doc, assets, centre, &arms).max(4.0);
                    terrain.plates.push((centre, radius, arm_ends_world(doc, &arms)));
                }
                Ok(true)
            }
            Err(e) => Err(format!("plate: {e}")),
        }
    }

    /// The street model built: every street laid as its fitted axis (one road, tangent-continuous,
    /// never snapped to anything near), plates where three or more streets meet at a model node,
    /// streets of one node joined, paths laid and linked where they meet. One undo step.
    pub fn build_streets(&mut self, assets: &mut Assets, net: &crate::street_model::Network, types: &StreetTypes) -> StreetReport {
        self.build_streets_with_bicycle_group(assets, net, types, None)
    }

    pub fn build_streets_with_bicycle_group(&mut self, assets: &mut Assets, net: &crate::street_model::Network, types: &StreetTypes, selected: Option<&str>) -> StreetReport {
        let mut rep = StreetReport::default();
        let mut terrain = StreetTerrain::default();
        if !self.follow_ground {
            rep.skipped.push("地形沒有跟道路整平".into());
        }
        let t0 = Instant::now();
        let files: Vec<String> = types.road.iter().flat_map(|t| [t.0.clone(), t.1.clone()]).chain([types.path.clone()]).chain(types.choices.iter().map(|c| c.file.clone())).filter(|f| !f.is_empty()).collect();
        for f in &files {
            while assets.spline(f).is_none() && !assets.spline_failed(f) && t0.elapsed().as_secs() < 20 {
                assets.poll();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        let Some(doc) = self.doc.as_ref() else { return rep };
        let bicycle_group = crate::road_rules::bicycle_group(&doc.traffic.veh_groups, selected);
        self.history.begin(tr("Streets from the street model", "Улицы по модели улиц"));
        let keys: Vec<TileKey> = doc.tiles.keys().copied().collect();
        for k in keys {
            self.history.touch_tile(doc, k);
        }
        self.history.touch_global(doc);
        // the axis kept within the map: pieces outside left out, the one across the edge cut there
        let inside = |doc: &Document, p: DVec2| doc.tiles.contains_key(&tile_of(p));
        let mut at_node: std::collections::HashMap<usize, Vec<(TileKey, i64, bool)>> = Default::default();
        // (where each end was laid: a spline cut back at its other end is made anew with another
        // IDCode, and its end here is then found again by its place)
        let mut end_pos: std::collections::HashMap<(TileKey, i64, bool), (DVec2, f64)> = Default::default();
        let mut made_types: std::collections::HashSet<String> = Default::default();
        let mut embedded_streets = std::collections::HashSet::new();
        let track_textures = if net.cs1_sections.values().any(|s| s.has_tram() || !s.structure.is_empty()) { assets.cs1_track_textures() } else { Default::default() };
        let mut laid: Vec<(usize, Vec<(TileKey, i64)>, f64, f64)> = Vec::new(); // street, splines, length, half
        // each street's type first (a merge lays its slip road by both roads' widths)
        let mut typ: Vec<Option<(String, f64)>> = vec![None; net.streets.len()];
        for (si, s) in net.streets.iter().enumerate() {
            let (two, one) = &types.road[s.class.min(2) as usize];
            let made_type = match (&types.make, &self.content_dir) {
                (Some((asph, pave)), Some(content)) => {
                    let section = net.cs1_sections.get(&si);
                    let spec = if let Some(section) = section {
                        for input in &section.inputs {
                            log::info!("CS1 street {si}: way={} reversed={} cs1:lanes={}", input.way, input.reversed, input.raw);
                        }
                        if bicycle_group.is_none() { rep.bicycle_lanes_without_paths += section.bicycle_count(); }
                        let spec = section.road_spec_with_bicycles(asph, pave, &track_textures, doc.global.left_hand_traffic, bicycle_group.is_some(), types.cs1_markings);
                        log::info!("CS1 street {si}: name={} strips={:#?}", spec.name, spec.strips);
                        spec
                    } else {
                        crate::street_model::road_spec(s, asph, pave)
                    };
                    let left_hand = spec.left_hand.unwrap_or(doc.global.left_hand_traffic);
                    // Generate and reuse road types only inside this map's own resource folder.
                    let result = spec.write_generated_type(content, &doc.dir, left_hand);
                    match result {
                        Ok(r) => {
                            if let Some(group) = bicycle_group.filter(|_| !spec.bicycle_strips.is_empty()) {
                                if !made_types.contains(&r) {
                                    let previous = self.road_styles.rules(&r).cloned();
                                    let mut rules = previous.clone().unwrap_or_default();
                                    rules.set_bicycles(&spec.bicycle_path_indices(), group);
                                    if previous.as_ref() != Some(&rules) {
                                        self.road_styles.set_rules(&r, rules);
                                        if let Err(e) = self.road_styles.save(content) {
                                            // Restore the in-memory rules as well. Never lay an unprotected bicycle path.
                                            self.road_styles.set_rules(&r, previous.unwrap_or_default());
                                            rep.skipped.push(format!("type {}: could not save bicycle traffic rules: {e}", spec.name));
                                            continue;
                                        }
                                    }
                                }
                            }
                            if section.is_some() && spec.has_track() { embedded_streets.insert(si); }
                            if made_types.insert(r.clone()) {
                                if section.is_some() {
                                    // Once per type, with final indices (including bridge barriers) and path X.
                                    log::info!("CS1 {}: trolley_wire (strip index, x) = {:?}", spec.name,
                                        spec.strips.iter().zip(spec.strip_positions()).enumerate()
                                            .filter_map(|(i, (strip, (lo, hi)))| match strip {
                                                crate::road_maker::Strip::Lane { trolley_wire: true, .. } =>
                                                    Some((i, spec.strip_path_x(strip, lo, hi))),
                                                _ => None,
                                            }).collect::<Vec<_>>());
                                }
                                let t1 = Instant::now();
                                while assets.spline(&r).is_none() && !assets.spline_failed(&r) && t1.elapsed().as_secs() < 10 {
                                    assets.poll();
                                    std::thread::sleep(std::time::Duration::from_millis(10));
                                }
                            }
                            Some(r)
                        }
                        Err(e) => {
                            rep.skipped.push(format!("type {}: {e}", spec.name));
                            None
                        }
                    }
                }
                _ => None,
            };
            let picked = made_type.or_else(|| crate::street_model::choose(s, &types.choices).map(|c| c.file.clone()));
            let fallback = if s.oneway { one.clone() } else { two.clone() };
            let rel = &picked.unwrap_or(fallback);
            let Some(model) = assets.spline(rel) else { rep.skipped.push(format!("no type {rel}")); continue };
            typ[si] = Some((rel.clone(), model.half_width as f64));
        }
        let plans = merge_plans(net, &typ, assets);
        rep.merges_found = net.merges.len();
        // (slip roads' ends laid alongside the main road: street and end -> where, which way)
        let mut slip: std::collections::HashMap<(usize, bool), (DVec2, f64, f64)> = Default::default();
        for p in &plans {
            slip.insert((p.m.ramp, !p.m.diverge), (p.at, p.heading, p.approach));
        }
        let mut slip_failed: std::collections::HashSet<usize> = Default::default();
        // (one height for each node, for every street meeting there: from the design where it
        // takes a road there off the ground, else the ground. Each street is then laid from its
        // node's height, coming to its own profile no steeper than 6 %)
        let height_for = |si: usize| match net.cs1_sections.get(&si) {
            Some(section) if section.structure.is_empty() => types.cs1_height,
            _ => Cs1Height::Original,
        };
        let mut node_z: std::collections::HashMap<usize, f64> = Default::default();
        if let (Some(d), Some(doc)) = (types.heights.as_ref().filter(|h| !h.is_empty()), self.doc.as_ref()) {
            let mut acc: std::collections::HashMap<usize, (f64, usize)> = Default::default();
            for (si, st) in net.streets.iter().enumerate() {
                if typ[si].is_none() || st.axis.len() < 2 || height_for(si) != Cs1Height::Original {
                    continue;
                }
                for (k, at_end) in [(0usize, false), (1usize, true)] {
                    let n = st.ends[k];
                    let p = net.nodes[n];
                    let h = roads::heading_of(net.way_at(si, at_end, 10.0));
                    if let Some(z) = d.at_on(p, h, &st.ways).filter(|z| (z - doc.ground(p)).abs() > 0.05) {
                        let e = acc.entry(n).or_insert((0.0, 0));
                        e.0 += z;
                        e.1 += 1;
                    }
                }
            }
            node_z = acc.into_iter().map(|(n, (z, c))| (n, z / c as f64)).collect();
        }
        // (the ends of the merges' roads: street and end -> the spline end laid there)
        let mut merge_end: std::collections::HashMap<(usize, bool), (TileKey, i64, bool)> = Default::default();
        // (each end laid at a node: its street's class and its type's half width)
        let mut end_info: std::collections::HashMap<(TileKey, i64, bool), (u8, f64)> = Default::default();
        let merge_arm: std::collections::HashSet<(usize, bool)> = plans.iter().flat_map(|p| [(p.m.main_in, true), (p.m.main_out, false), (p.m.ramp, !p.m.diverge)]).collect();
        for (si, s) in net.streets.iter().enumerate() {
            let Some((rel, half)) = typ[si].clone() else { continue };
            let rel = &rel;
            // (the axis runs exactly from node to node: whatever moved its ends a little, the
            // imagery's shifts, the joints' smoothing, an end off its node is an end left free)
            let mut axis = s.axis.clone();
            if axis.len() >= 2 {
                let n = axis.len();
                axis[0] = net.nodes[s.ends[0]];
                axis[n - 1] = net.nodes[s.ends[1]];
            }
            let mut segs = crate::street_model::fit_g1(&axis, s.class);
            // (a slip road's end at a merge: brought alongside the main road, edge to edge)
            let ends_to = [slip.get(&(si, false)).copied(), slip.get(&(si, true)).copied()];
            if ends_to.iter().any(|e| e.is_some()) {
                match slip_axis(&axis, s.class, ends_to) {
                    Some(g) => segs = g,
                    None => {
                        slip_failed.insert(si);
                    }
                }
            }
            let target = |at_end: bool| -> DVec2 {
                match (slip_failed.contains(&si), ends_to[at_end as usize]) {
                    (false, Some((p, _, _))) => p,
                    _ => net.nodes[s.ends[at_end as usize]],
                }
            };
            let Some(doc) = self.doc.as_ref() else { break };
            let mut kept: Vec<Seg> = Vec::new();
            let (mut cut0, mut cut1) = (false, false);
            for (i, g) in segs.iter().enumerate() {
                let (a, b) = (inside(doc, g.start), inside(doc, g.end()));
                match (a, b) {
                    (true, true) => kept.push(*g),
                    (true, false) | (false, true) => {
                        // halve to the edge
                        let (mut lo, mut hi) = if a { (0.0, g.length) } else { (g.length, 0.0) };
                        for _ in 0..30 {
                            let m = (lo + hi) * 0.5;
                            if inside(doc, g.point(m)) { lo = m } else { hi = m }
                        }
                        let back = if a { (lo - 0.3).max(0.0) } else { (lo + 0.3).min(g.length) };
                        let piece = if a { g.piece(0.0, back) } else { g.piece(back, g.length) };
                        if piece.length > 0.5 {
                            kept.push(piece);
                        }
                        if a { cut1 = true } else { cut0 = i == 0 || cut0 || true }
                    }
                    _ => {
                        if kept.is_empty() { cut0 = true } else { cut1 = true }
                    }
                }
            }
            if kept.len() < 1 {
                continue;
            }
            // (a street leaving the map and coming back is two roads, never one linked across
            // the gap)
            let mut runs: Vec<Vec<Seg>> = Vec::new();
            for g in kept {
                match runs.last_mut() {
                    Some(r) if (r.last().unwrap().end() - g.start).length() < 0.05 => r.push(g),
                    _ => runs.push(vec![g]),
                }
            }
            let _ = (cut0, cut1);
            for run in runs {
                let Some(doc) = self.doc.as_ref() else { break };
                // (where the design takes the road off the ground, it is laid at the designed
                // heights in pieces of 15 m, which follow its vertical curves)
                let source = height_for(si);
                let design = types.heights.as_ref().filter(|h| source == Cs1Height::Original && !h.is_empty());
                let off = |p: DVec2, h: f64| design.and_then(|d| d.at_on(p, h, &s.ways)).filter(|z| (z - doc.ground(p)).abs() > 0.05);
                let (r0, r1) = (run[0].start, run.last().unwrap().end());
                let end_z = |at_end: bool, q: DVec2| -> Option<f64> {
                    let n = s.ends[at_end as usize];
                    if (q - net.nodes[n]).length() < 0.5 { node_z.get(&n).copied() } else { None }
                };
                let (mut nz0, mut nz1) = (end_z(false, r0), end_z(true, r1));
                let structure = net.cs1_sections.get(&si).map(|s|s.structure.as_str()).unwrap_or("");
                let elevations = [(r0,run[0].heading),(r1,run.last().unwrap().end_heading())]
                    .map(|(p,h)|design.and_then(|d|d.at_on(p,h,&s.ways)));
                if structure=="portal" && (nz0.is_some() || nz1.is_some()) {
                    // Pin a surface endpoint too, so the 6% grade limit cannot pull
                    // the mouth underground on short ramps. End has no axial handedness.
                    if let [Some(a),Some(b)] = elevations {
                        if (a-doc.ground(r0)).abs() <= 0.05 { nz0.get_or_insert(doc.ground(r0)); }
                        if (b-doc.ground(r1)).abs() <= 0.05 { nz1.get_or_insert(doc.ground(r1)); }
                    }
                }
                let leaves = design.is_some() && (nz0.is_some() || nz1.is_some() || run.iter().any(|g| (0..=4).any(|k| { let d = g.length * k as f64 / 4.0; off(g.point(d), g.heading_at(d)).is_some() })));
                let pieces = roads::split(&run, if leaves || source != Cs1Height::Original { 15.0 } else { 50.0 });
                let (q0, q1) = (pieces[0].start, pieces.last().unwrap().end());
                let (z0, z1) = (doc.ground(q0), doc.ground(q1));
                // Only OSM CS1 profiles are authoritative. MCP designs retain the grade limits.
                let exact = net.cs1_sections.contains_key(&si) && design.is_some_and(|h| h.from_cs1_ele)
                    && elevations.iter().all(Option::is_some);
                let original = || leaves.then(|| {
                    let mut at: Vec<(DVec2, f64)> = pieces.iter().map(|g| (g.start, g.heading)).collect();
                    at.push((q1, pieces.last().unwrap().end_heading()));
                    let mut z: Vec<f64> = at.iter().map(|(p, h)| off(*p, *h).unwrap_or_else(|| doc.ground(*p))).collect();
                    let mut s = vec![0.0];
                    for g in &pieces {
                        s.push(s.last().unwrap() + g.length);
                    }
                    // (from the nodes' heights, no steeper than 6 % onto its own profile; between
                    // two nodes too far apart in height for that, straight from the one to the other)
                    let total = *s.last().unwrap();
                    for i in 0..z.len() {
                        if exact { break; }
                        let (mut lo, mut hi) = (f64::MIN, f64::MAX);
                        if let Some(a) = nz0 {
                            lo = lo.max(a - 0.06 * s[i]);
                            hi = hi.min(a + 0.06 * s[i]);
                        }
                        if let Some(b) = nz1 {
                            lo = lo.max(b - 0.06 * (total - s[i]));
                            hi = hi.min(b + 0.06 * (total - s[i]));
                        }
                        z[i] = if lo <= hi {
                            z[i].clamp(lo, hi)
                        } else {
                            let (a, b) = (nz0.unwrap_or(z[i]), nz1.unwrap_or(z[i]));
                            a + (b - a) * s[i] / total.max(0.01)
                        };
                    }
                    let n = z.len();
                    (0..n).map(|i| {
                        let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
                        let g = if b > a { (z[b] - z[a]) / (s[b] - s[a]).max(0.1) * 100.0 } else { 0.0 };
                        (z[i], if exact { g } else { g.clamp(-8.0, 8.0) })
                    }).collect::<Vec<(f64, f64)>>()
                });
                let given = match source {
                    Cs1Height::Fixed(z) => Some(vec![(z, 0.0); pieces.len() + 1]),
                    Cs1Height::Terrain => Some(road_profile(&pieces, z0, z1, &mut |p| doc.ground(p), true)),
                    Cs1Height::Original => original(),
                };
                let start = Anchor { pos: DVec3::new(q0.x, q0.y, z0), heading: pieces[0].heading, ..Default::default() };
                // Keep off() and node_z on the same terrain, even for CS1 streets without a profile.
                let cs1 = net.cs1_sections.contains_key(&si);
                let Some(made) = self.lay_road_with(assets, rel, &pieces, z0, z1, start, None, (!cs1).then_some(half), given) else { continue };
                if cs1 {
                    terrain.pieces.extend(made.iter().map(|&key| (key, structure.is_empty().then_some(si))));
                }
                if !structure.is_empty() {
                    if let Some(doc)=self.doc.as_ref() {
                        let profile: Vec<_> = made.iter().filter_map(|&(k,id)|doc.spline(k,id))
                            .map(|p|(p.pos[2],p.pos[2]+p.delta_h.unwrap_or_default())).collect();
                        log::info!("CS1 ways={:?} cs1:structure={structure} ele={elevations:?} ground={:?} laid={profile:?}",s.ways,[z0,z1]);
                    }
                }
                rep.streets += 1;
                rep.pieces += made.len();
                if embedded_streets.contains(&si) { rep.embedded_track_ways.extend(s.ways.iter().copied()); }
                laid.push((si, made.clone(), pieces.iter().map(|g| g.length).sum(), half));
                let Some(doc) = self.doc.as_ref() else { break };
                // (an end is the street's at its node when the node is on the map and the laid
                // road reaches it)
                let node_in = |n: usize| inside(doc, net.nodes[n]);
                // Class 2 tracks need a plate at a through road, unlike yard drives.
                let junction_class = if embedded_streets.contains(&si) { s.class.min(1) } else { s.class };
                if let Some(f) = made.first().filter(|_| node_in(s.ends[0]) && (q0 - target(false)).length() < 0.5) {
                    if merge_arm.contains(&(si, false)) {
                        merge_end.insert((si, false), (f.0, f.1, false));
                    } else {
                        at_node.entry(s.ends[0]).or_default().push((f.0, f.1, false));
                    }
                    end_pos.insert((f.0, f.1, false), (q0, pieces[0].heading));
                    end_info.insert((f.0, f.1, false), (junction_class, half));
                }
                if let Some(l) = made.last().filter(|_| node_in(s.ends[1]) && (q1 - target(true)).length() < 0.5) {
                    if merge_arm.contains(&(si, true)) {
                        merge_end.insert((si, true), (l.0, l.1, true));
                    } else {
                        at_node.entry(s.ends[1]).or_default().push((l.0, l.1, true));
                    }
                    end_pos.insert((l.0, l.1, true), (q1, pieces.last().unwrap().end_heading()));
                    end_info.insert((l.0, l.1, true), (junction_class, half));
                }
            }
        }
        // the merges: their three ends, or (a slip road that could not be laid alongside, an
        // end missing) an ordinary junction of what there is
        let mut merge_jobs: Vec<(Vec<(TileKey, i64, bool)>, Vec<f64>, usize)> = Vec::new();
        for p in &plans {
            let arms = [(p.m.main_in, true), (p.m.main_out, false), (p.m.ramp, !p.m.diverge)];
            let got: Vec<Option<(TileKey, i64, bool)>> = arms.iter().map(|a| merge_end.get(a).copied()).collect();
            if !slip_failed.contains(&p.m.ramp) && got.iter().all(|g| g.is_some()) {
                merge_jobs.push((got.into_iter().flatten().collect(), vec![p.lu, p.ld, 0.0], p.m.node));
            } else {
                at_node.entry(p.m.node).or_default().extend(got.into_iter().flatten());
                rep.skipped.push(format!("merge at ({:.1}, {:.1}) laid as a junction", net.nodes[p.m.node].x, net.nodes[p.m.node].y));
            }
        }
        for (ends, backs, n) in merge_jobs {
            let Some(doc) = self.doc.as_ref() else { break };
            let ends: Vec<(TileKey, i64, bool)> = ends.iter().filter_map(|e| relocate_end(doc, *e, end_pos.get(e).copied())).collect();
            if ends.len() != 3 {
                rep.skipped.push(format!("merge at ({:.1}, {:.1}): {} of 3 ends found", net.nodes[n].x, net.nodes[n].y, ends.len()));
                continue;
            }
            let ask = PlateAsk { backs: Some(backs), ..Default::default() };
            match self.build_plate(assets, &ends, &ask, &mut terrain) {
                Ok(true) => {
                    rep.merges += 1;
                    rep.merge_at.push([net.nodes[n].x, net.nodes[n].y]);
                }
                Ok(false) => {}
                Err(e) => rep.skipped.push(format!("merge at ({:.1}, {:.1}): {e}", net.nodes[n].x, net.nodes[n].y)),
            }
        }
        // junctions closer than two of them need: one complex junction. A street joining two
        // junction nodes and shorter than both their corners ask for is taken out and the nodes
        // are made one, with all the other arms.
        let mut root: Vec<usize> = (0..net.nodes.len()).collect();
        let mut gone: std::collections::HashSet<(TileKey, i64)> = Default::default();
        for (si, made, len, half) in &laid {
            let s = &net.streets[*si];
            let (a, b) = (s.ends[0], s.ends[1]);
            let deg = |n: usize| at_node.get(&n).map(|v| v.len()).unwrap_or(0);
            // (and only while the junction made of them stays compact: a plate grows with the
            // distance between the nodes it joins)
            if a != b && deg(a) >= 3 && deg(b) >= 3 && *len < (2.0 * (half + 9.0)).min(20.0) {
                let (ra, rb) = (union_root(&mut root, a), union_root(&mut root, b));
                root[ra] = rb;
                gone.extend(made.iter().copied());
            }
        }
        // a small loop of service roads (a bus turning loop, a drive round a yard island, all
        // under 150 m round): one junction of its outer arms, its pieces taken out, the plate
        // then lies over the whole loop with its island, as such places are paved
        {
            let len_of: std::collections::HashMap<usize, f64> = laid.iter().map(|(si, _, len, _)| (*si, *len)).collect();
            let adj = |n: usize| -> Vec<(usize, usize, f64)> {
                laid.iter().filter_map(|(si, _, len, _)| {
                    let st = &net.streets[*si];
                    if st.class < 2 || st.ends[0] == st.ends[1] {
                        return None;
                    }
                    if st.ends[0] == n { Some((*si, st.ends[1], *len)) } else if st.ends[1] == n { Some((*si, st.ends[0], *len)) } else { None }
                }).collect()
            };
            let mut in_loop: std::collections::HashSet<usize> = Default::default();
            for (si, _, len, _) in &laid {
                let st = &net.streets[*si];
                if st.class < 2 || st.ends[0] == st.ends[1] || *len > 80.0 {
                    continue;
                }
                let (a, b) = (st.ends[0], st.ends[1]);
                // another way from b back to a, at most three streets, the loop under 150 m
                let mut stack: Vec<(usize, f64, Vec<usize>)> = vec![(b, *len, vec![*si])];
                while let Some((n, l, path)) = stack.pop() {
                    if n == a && path.len() >= 2 {
                        in_loop.extend(path.iter().copied());
                        continue;
                    }
                    if path.len() >= 4 {
                        continue;
                    }
                    for (sj, m, lj) in adj(n) {
                        if !path.contains(&sj) && l + lj < 150.0 {
                            let mut p2 = path.clone();
                            p2.push(sj);
                            stack.push((m, l + lj, p2));
                        }
                    }
                }
            }
            let _ = len_of;
            // (each loop taken as one junction only when three or more roads come in from outside:
            // a loop that is the end of a single drive stays as it is)
            let mut lr: Vec<usize> = (0..net.nodes.len()).collect();
            for si in &in_loop {
                let st = &net.streets[*si];
                let (ra, rb) = (union_root(&mut lr, st.ends[0]), union_root(&mut lr, st.ends[1]));
                if ra != rb {
                    lr[ra] = rb;
                }
            }
            let loop_streets: std::collections::HashSet<usize> = in_loop.clone();
            let mut outer: std::collections::HashMap<usize, usize> = Default::default();
            for (si, _, _, _) in &laid {
                if loop_streets.contains(si) {
                    continue;
                }
                let st = &net.streets[*si];
                for e in st.ends {
                    if loop_streets.iter().any(|l| net.streets[*l].ends.contains(&e)) {
                        *outer.entry(union_root(&mut lr, e)).or_default() += 1;
                    }
                }
            }
            // (and only a compact one: its nodes within 40 m of one another, a wider loop made one
            // plate spreads asphalt over the lawns between its roads)
            let mut spread: std::collections::HashMap<usize, (DVec2, DVec2)> = Default::default();
            for si in &in_loop {
                for e in net.streets[*si].ends {
                    let r = union_root(&mut lr, e);
                    let p = net.nodes[e];
                    let b = spread.entry(r).or_insert((p, p));
                    b.0 = b.0.min(p);
                    b.1 = b.1.max(p);
                }
            }
            for (si, made, _, _) in &laid {
                if in_loop.contains(si) {
                    let st = &net.streets[*si];
                    if outer.get(&union_root(&mut lr, st.ends[0])).copied().unwrap_or(0) < 3 {
                        continue;
                    }
                    if spread.get(&union_root(&mut lr, st.ends[0])).map(|b| (b.1 - b.0).length() > 38.0).unwrap_or(true) {
                        continue;
                    }
                    let (ra, rb) = (union_root(&mut root, st.ends[0]), union_root(&mut root, st.ends[1]));
                    if ra != rb {
                        root[ra] = rb;
                    }
                    gone.extend(made.iter().copied());
                    rep.loops_merged += 1;
                }
            }
        }
        if !gone.is_empty() {
            if let Some(doc) = self.doc.as_mut() {
                for (k, id) in &gone {
                    doc.delete_spline(*k, *id);
                }
            }
        }
        let mut merged: std::collections::HashMap<usize, Vec<(TileKey, i64, bool)>> = Default::default();
        for (n, v) in at_node.into_iter() {
            let r = union_root(&mut root, n);
            merged.entry(r).or_default().extend(v.into_iter().filter(|e| !gone.contains(&(e.0, e.1))));
        }
        // the nodes: plates where three or more meet, joints where two do
        let mut nodes: Vec<(usize, Vec<(TileKey, i64, bool)>)> = merged.into_iter().filter(|(_, v)| v.len() >= 2).collect();
        nodes.sort_by_key(|(n, _)| *n);
        // (a junction made of several nodes has lights when any of them asks for them)
        let lit: std::collections::HashSet<usize> = types.lights.iter().map(|&l| union_root(&mut root, l)).collect();
        for (n, ends) in nodes {
            // (a street with both its ends in one junction lies inside it: taken out)
            let mut ends = ends;
            // (a long one (a turning loop leaving the junction and coming back to it) stays: its
            // two ends are two arms)
            let twice: Vec<(TileKey, i64)> = match self.doc.as_ref() {
                Some(doc) => ends.iter().filter(|e| ends.iter().filter(|o| (o.0, o.1) == (e.0, e.1)).count() > 1 && chain_length(doc, e.0, e.1, e.2) < 30.0).map(|e| (e.0, e.1)).collect(),
                None => Vec::new(),
            };
            if !twice.is_empty() {
                if let Some(doc) = self.doc.as_mut() {
                    for (k, id) in &twice {
                        doc.delete_spline(*k, *id);
                    }
                }
                ends.retain(|e| !twice.contains(&(e.0, e.1)));
            }
            // (drives and yard roads coming into a street that goes on through: each ends at the
            // street's outer edge, as a drive meets a kerb, and the street is joined straight on,
            // with no plate)
            let class_of = |e: &(TileKey, i64, bool)| end_info.get(e).map(|x| x.0).unwrap_or(1);
            let road: Vec<(TileKey, i64, bool)> = ends.iter().filter(|e| class_of(e) < 2).copied().collect();
            let drives: Vec<(TileKey, i64, bool)> = ends.iter().filter(|e| class_of(e) >= 2).copied().collect();
            if road.len() >= 2 && !drives.is_empty() {
                let edge = road.iter().filter_map(|e| end_info.get(e).map(|x| x.1)).fold(0.0, f64::max);
                if let Some(doc) = self.doc.as_mut() {
                    for e in &drives {
                        let Some(e2) = relocate_end(doc, *e, end_pos.get(e).copied()) else { continue };
                        let back = (edge + 0.2).min(chain_length(doc, e2.0, e2.1, e2.2) * 0.8);
                        if back > 0.3 {
                            terrain.trim(doc, e2.0, e2.1, e2.2, back);
                        }
                        rep.drives += 1;
                    }
                }
                ends = road;
            } else if ends.len() >= 3 && road.is_empty() {
                // (yard roads only: one going on nearly straight through, the others ending at
                // its edge, as a drive meets it; a plate only where none goes straight on)
                let out = |e: &(TileKey, i64, bool)| end_pos.get(e).map(|(_, h)| if e.2 { roads::norm_deg(h + 180.0) } else { *h });
                let mut best: Option<(usize, usize, f64)> = None;
                for a in 0..ends.len() {
                    for b in a + 1..ends.len() {
                        let (Some(ha), Some(hb)) = (out(&ends[a]), out(&ends[b])) else { continue };
                        let off = (180.0 - (roads::norm_deg(ha - hb + 180.0) - 180.0).abs()).abs();
                        if off < 30.0 && best.map_or(true, |x| off < x.2) {
                            best = Some((a, b, off));
                        }
                    }
                }
                if let Some((a, b, _)) = best {
                    let through = vec![ends[a], ends[b]];
                    let edge = through.iter().filter_map(|e| end_info.get(e).map(|x| x.1)).fold(0.0, f64::max);
                    if let Some(doc) = self.doc.as_mut() {
                        for (i, e) in ends.iter().enumerate() {
                            if i == a || i == b {
                                continue;
                            }
                            let Some(e2) = relocate_end(doc, *e, end_pos.get(e).copied()) else { continue };
                            let back = (edge + 0.2).min(chain_length(doc, e2.0, e2.1, e2.2) * 0.8);
                            if back > 0.3 {
                                terrain.trim(doc, e2.0, e2.1, e2.2, back);
                            }
                            rep.drives += 1;
                        }
                    }
                    ends = through;
                }
            }
            let Some(doc) = self.doc.as_ref() else { break };
            let ends: Vec<(TileKey, i64, bool)> = ends.iter().filter_map(|e| relocate_end(doc, *e, end_pos.get(e).copied())).fold(Vec::new(), |mut v, e| { if !v.contains(&e) { v.push(e) } v });
            if ends.len() < 2 {
                continue;
            }
            // (the arms a crossing lies across, near the junction: out along the arm from the
            // node, close to its axis)
            let crossings = if ends.len() >= 3 && !types.crossings.is_empty() {
                let c = net.nodes[n];
                let arms: Vec<crate::junction::Arm> = ends.iter().map(|e| crate::junction::Arm { key: e.0, id: e.1, at_end: e.2 }).collect();
                let tips = arm_ends_world(doc, &arms);
                let on: Vec<usize> = tips
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| {
                        let d = (t.truncate() - c).normalize_or_zero();
                        types.crossings.iter().any(|x| {
                            let r = *x - c;
                            let along = r.dot(d);
                            along > 2.0 && along < 35.0 && (r - d * along).length() < 6.0
                        })
                    })
                    .map(|(i, _)| i)
                    .collect();
                (tips.len() == ends.len() && !on.is_empty()).then_some(on)
            } else {
                None
            };
            let ask = PlateAsk { lights: (ends.len() >= 3 && lit.contains(&n)).then_some(true), crossings, ..Default::default() };
            match self.build_plate(assets, &ends, &ask, &mut terrain) {
                Ok(true) => if ends.len() >= 3 {
                    rep.plates += 1;
                    if ask.lights == Some(true) {
                        rep.lit += 1;
                    }
                } else { rep.joined += 1 },
                Ok(false) => {}
                Err(e) => rep.skipped.push(format!("node ({:.1}, {:.1}), {} ends: {e}", net.nodes[n].x, net.nodes[n].y, ends.len())),
            }
        }
        // the paths: the path network's pieces, plates where three or more meet, joints where two do
        if let Some(pm) = assets.spline(&types.path) {
            let half = pm.half_width as f64;
            let mut at_pnode: std::collections::HashMap<usize, Vec<(TileKey, i64, bool)>> = Default::default();
            for (p, ab) in &net.path_edges {
                // (across a car park or a paved yard people walk anywhere: no path laid there)
                let samples: Vec<DVec2> = p.windows(2).flat_map(|w| { let n = ((w[1] - w[0]).length().ceil() as usize).max(1); (0..n).map(move |i| w[0] + (w[1] - w[0]) * (i as f64 / n as f64)) }).collect();
                let paved = samples.iter().filter(|q| types.paved.iter().any(|a| crate::ed_author::inside_ring(a, **q))).count();
                if !samples.is_empty() && paved * 10 >= samples.len() * 6 {
                    rep.skipped.push(format!("path across paving at ({:.0}, {:.0}) left out", p[0].x, p[0].y));
                    continue;
                }
                let segs = crate::street_model::fit_g1(p, 3);
                let Some(doc) = self.doc.as_ref() else { break };
                if segs.is_empty() || segs.iter().any(|g| !inside(doc, g.start) || !inside(doc, g.end())) {
                    continue;
                }
                let pieces = roads::split(&segs, 50.0);
                let (q0, q1) = (pieces[0].start, pieces.last().unwrap().end());
                let (z0, z1) = (doc.ground(q0), doc.ground(q1));
                let start = Anchor { pos: DVec3::new(q0.x, q0.y, z0), heading: pieces[0].heading, ..Default::default() };
                if let Some(made) = self.lay_road(assets, &types.path, &pieces, z0, z1, start, None, half) {
                    rep.paths += 1;
                    if let (Some(f), Some(l)) = (made.first(), made.last()) {
                        at_pnode.entry(ab[0]).or_default().push((f.0, f.1, false));
                        at_pnode.entry(ab[1]).or_default().push((l.0, l.1, true));
                        end_pos.insert((f.0, f.1, false), (q0, pieces[0].heading));
                        end_pos.insert((l.0, l.1, true), (q1, pieces.last().unwrap().end_heading()));
                    }
                }
            }
            let mut pn: Vec<(usize, Vec<(TileKey, i64, bool)>)> = at_pnode.into_iter().filter(|(_, v)| v.len() >= 2).collect();
            pn.sort_by_key(|(n, _)| *n);
            for (n, ends) in pn {
                let Some(doc) = self.doc.as_ref() else { break };
                let ends: Vec<(TileKey, i64, bool)> = ends.iter().filter_map(|e| relocate_end(doc, *e, end_pos.get(e).copied())).fold(Vec::new(), |mut v, e| { if !v.contains(&e) { v.push(e) } v });
                if ends.len() < 2 {
                    continue;
                }
                match self.plate_from_ends(assets, &ends) {
                    Ok(true) => if ends.len() >= 3 { rep.plates += 1 } else { rep.joined += 1 },
                    Ok(false) => {}
                    Err(e) => rep.skipped.push(format!("path node ({:.1}, {:.1}): {e}", net.path_nodes[n].x, net.path_nodes[n].y)),
                }
            }
        }
        // The user's terrain is the input in Terrain mode. Neither the road
        // footprint nor a junction plane should overwrite it after fitting.
        if self.follow_ground && types.cs1_height != Cs1Height::Terrain {
            terrain.apply(self, net, &typ);
        }
        // hardstanding: an apron where a street ends with nothing there (a yard drive ends on a
        // paved place, never in the grass), and the paved areas given
        {
            let mut polys: Vec<Vec<DVec2>> = types.paved.clone();
            rep.paved = polys.len();
            if let Some(doc) = self.doc.as_ref() {
                for (si, s) in net.streets.iter().enumerate() {
                    for (end, n) in [(0usize, s.ends[0]), (1usize, s.ends[1])] {
                        if net.degree(n) != 1 || !inside(doc, net.nodes[n]) {
                            continue;
                        }
                        // (the axis's last stretch: which way the street runs out there)
                        let ax = &s.axis;
                        let (p, q) = if end == 0 { (ax[0], ax[1.min(ax.len() - 1)]) } else { (ax[ax.len() - 1], ax[ax.len().saturating_sub(2)]) };
                        let d = (p - q).normalize_or_zero();
                        if d == DVec2::ZERO {
                            continue;
                        }
                        // (a turning head: a disc round the end, a little beyond it, not a slab)
                        let rr = (s.width * 0.5 + 1.5).max(4.5);
                        let c = p + d * (rr * 0.5);
                        polys.push((0..24).map(|k| { let t = k as f64 / 24.0 * std::f64::consts::TAU; c + DVec2::new(t.cos(), t.sin()) * rr }).collect());
                        rep.aprons += 1;
                        let _ = si;
                    }
                }
            }
            rep.hardstanding = polys.iter().map(|p| p.iter().map(|q| [(q.x * 100.0).round() / 100.0, (q.y * 100.0).round() / 100.0]).collect()).collect();
            if let Some(doc) = self.doc.as_mut() {
                if let Some(layer) = types.apron {
                    if let Err(e) = crate::ed_author::paint_areas_in(doc, layer, &polys, 1.5, false) {
                        rep.skipped.push(format!("aprons: {e}"));
                    }
                }
                // (no tree grows on the paving)
                for (k, t) in doc.tiles.iter_mut() {
                    let org = tile_origin(*k);
                    let before = t.tile.objects.len();
                    t.tile.objects.retain(|o| !(crate::street_check::is_tree_file(&o.file) && polys.iter().any(|p| crate::ed_author::inside_ring(p, org + DVec2::new(o.pos[0], o.pos[1])))));
                    if t.tile.objects.len() != before {
                        rep.trees_off_paving += before - t.tile.objects.len();
                        t.touch_content();
                    }
                }
            }
        }
        if rep.bicycle_lanes_without_paths > 0 {
            rep.skipped.insert(0, format!("{}: {} {}", tr("No bicycle vehicle group in map", "В карте нет группы велосипедов"), rep.bicycle_lanes_without_paths, tr("bicycle lanes have no AI path", "велодорожек без пути ИИ")));
        }
        self.finish_step();
        log::info!("build_streets StreetReport: {rep:#?}");
        rep
    }
}

#[cfg(test)]
mod generated_road_tests {
    use super::*;
    use crate::street_model::{Network, Street};

    #[test]
    fn cs1_plate_grades_only_when_every_arm_is_ground() {
        use crate::street_model::{Heights, RawWay, network};
        let root = std::env::temp_dir().join(format!("openmapper-cs1-plate-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let tex = root.join("road.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([80, 80, 80, 255])).save(&tex).unwrap();
        let centre = DVec2::splat(150.);
        for structure in ["", "bridge", "tunnel", "portal"] {
            let ways: Vec<_> = [DVec2::X, -DVec2::X, DVec2::Y].into_iter().enumerate().map(|(i, dir)| RawWay {
                id: 10 + i as i64,
                nodes: vec![1, 2 + i as i64],
                pts: vec![centre, centre + dir * 100.],
                tags: [
                    ("highway".into(), "residential".into()),
                    ("cs1:type".into(), "Basic Road".into()),
                    ("cs1:lanes".into(), "Vehicle/Car/B/-1.5/3;Vehicle/Car/F/1.5/3".into()),
                    ("cs1:structure".into(), if i == 2 { structure } else { "" }.into()),
                ].into_iter().collect(),
            }).collect();
            let net = network(&ways);
            let heights = Heights::cs1(&ways, &(1..=4).map(|id| (id, 1.)).collect());
            let types = StreetTypes { make: Some((tex.clone(), tex.clone())), heights, ..Default::default() };
            let mut doc = crate::selection::tests::flat_map(1);
            doc.dir = root.join("maps").join(format!("Plate{structure}"));
            let mut ed = Editor::default();
            ed.doc = Some(doc);
            ed.content_dir = Some(root.clone());
            let mut assets = Assets::new(root.join("omsi"), root.clone());
            let report = ed.build_streets(&mut assets, &net, &types);
            assert_eq!(report.plates, 1, "{structure} {report:?}");
            let ground = ed.doc.as_ref().unwrap().ground(centre);
            assert_eq!((ground - 0.88).abs() < 0.001, structure.is_empty(), "{structure} ground={ground}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cs1_height_override_keeps_hand_levelled_ground_and_structure_profiles() {
        use crate::street_model::{Heights, RawWay, network};
        let root = std::env::temp_dir().join(format!("openmapper-cs1-height-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let tex = root.join("road.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([80, 80, 80, 255])).save(&tex).unwrap();
        for (i, (cs1_height, structure)) in [
            (Cs1Height::Terrain, ""), (Cs1Height::Fixed(7.25), ""),
            (Cs1Height::Terrain, "bridge"), (Cs1Height::Fixed(7.25), "tunnel"),
            (Cs1Height::Terrain, "portal"),
        ].into_iter().enumerate() {
            let ways = [RawWay {
                id: 1, nodes: vec![1, 2],
                pts: vec![DVec2::new(80., 40.), DVec2::new(80., 240.)],
                tags: [
                    ("highway".into(), "residential".into()),
                    ("cs1:type".into(), "Basic Road".into()),
                    ("cs1:lanes".into(), "Vehicle/Car/B/-1.5/3;Vehicle/Car/F/1.5/3".into()),
                    ("cs1:structure".into(), structure.into()),
                ].into_iter().collect(),
            }];
            let net = network(&ways);
            let heights = Heights::cs1(&ways, &[(1, 5.), (2, 9.)].into_iter().collect());
            let types = StreetTypes { cs1_height, heights, make: Some((tex.clone(), tex.clone())), ..Default::default() };
            let mut doc = crate::selection::tests::flat_map(1);
            doc.dir = root.join("maps").join(format!("Height{i}"));
            doc.tiles.get_mut(&(0, 0)).unwrap().terrain.heights.fill(8.85);
            let mut ed = Editor::default();
            ed.doc = Some(doc);
            ed.content_dir = Some(root.clone());
            let mut assets = Assets::new(root.join("omsi"), root.clone());
            let report = ed.build_streets(&mut assets, &net, &types);
            assert!(report.pieces > 0, "{report:?}");
            let tile = &ed.doc.as_ref().unwrap().tiles[&(0, 0)];
            for sp in tile.tile.splines.iter().filter(|sp| !sp.deleted) {
                let curve = omsi_geometry::SplineCurve::from_map(sp, DVec2::ZERO);
                for p in [curve.point_at(0.), curve.end_point()] {
                    let expected = if !structure.is_empty() { 5. + (p.y - 40.) * 0.02 }
                        else if let Cs1Height::Fixed(z) = cs1_height { z } else { 8.85 };
                    assert!((p.z - expected).abs() < 0.001, "{i} {p:?}");
                }
            }
            if cs1_height == Cs1Height::Terrain || !structure.is_empty() {
                assert!(tile.terrain.heights.iter().all(|&z| z == 8.85));
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cs1_slope_grades_the_full_road_but_preserves_structures() {
        use crate::mapgen::{Evidence, osm, roads};
        let root = std::env::temp_dir().join(format!("openmapper-cs1-slope-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let tex = root.join("road.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([80, 80, 80, 255])).save(&tex).unwrap();
        for (i, (structure, follow)) in [
            ("", true), ("bridge", true), ("tunnel", true), ("portal", true), ("", false),
        ].into_iter().enumerate() {
            let georef = crate::geo::Georef::Local { at: DVec2::new(80., 40.), lat: 0., lon: 0., rot: 0. };
            let mid = georef.lat_lon(DVec2::new(80., 140.)).0;
            let end = georef.lat_lon(DVec2::new(80., 240.)).0;
            let bridge = if structure == "bridge" { r#"<tag k="bridge" v="yes"/>"# } else { "" };
            let xml = format!(r#"<osm version="0.6">
                <node id="1" lat="0" lon="0"><tag k="ele" v="4"/></node>
                <node id="2" lat="{mid}" lon="0"><tag k="ele" v="14"/></node>
                <node id="3" lat="{end}" lon="0"><tag k="ele" v="24"/></node>
                <way id="10"><nd ref="1"/><nd ref="2"/><nd ref="3"/>
                <tag k="highway" v="residential"/>{bridge}
                <tag k="cs1:lanes" v="Vehicle/Car/B/-1.5/3;Vehicle/Car/F/1.5/3"/>
                <tag k="cs1:type" v="Basic Road"/><tag k="cs1:structure" v="{structure}"/></way></osm>"#);
            let ev = Evidence {
                osm: osm::parse_xml(&xml).unwrap(),
                georef,
                clip: (DVec2::ZERO, DVec2::splat(300.)), lidar: None,
            };
            let plan = roads::plan(&ev, &Default::default());
            assert_eq!(plan.net.cs1_sections[&0].structure, structure);
            let mut doc = crate::selection::tests::flat_map(1);
            doc.dir = root.join("maps").join(format!("Slope{i}"));
            let terrain = &mut doc.tiles.get_mut(&(0, 0)).unwrap().terrain;
            for (j, row) in terrain.heights.chunks_mut(61).enumerate() {
                let y = j * 5;
                let bump = (15.0 - y.abs_diff(140) as f32).max(0.0) / 15.0;
                row.fill(y as f32 * 0.1 + bump);
            }
            let before = terrain.heights.clone();
            let mut ed = Editor::default();
            ed.follow_ground = follow;
            ed.doc = Some(doc);
            ed.content_dir = Some(root.clone());
            let mut assets = Assets::new(root.join("omsi"), root.clone());
            let types = StreetTypes { make: Some((tex.clone(), tex.clone())), heights: plan.heights, ..Default::default() };
            let report = ed.build_streets(&mut assets, &plan.net, &types);
            assert!(report.pieces > 0, "{report:?}");
            assert_eq!(report.skipped.iter().any(|s| s == "地形沒有跟道路整平"), !follow);
            let doc = ed.doc.as_ref().unwrap();
            let tile = &doc.tiles[&(0, 0)];
            if follow && structure.is_empty() {
                let mut length = 0.;
                for sp in tile.tile.splines.iter().filter(|sp| !sp.deleted) {
                    let half = assets.spline(&sp.file).unwrap().half_width as f64;
                    let curve = omsi_geometry::SplineCurve::from_map(sp, DVec2::ZERO);
                    length += curve.length;
                    for step in 0..=curve.length.ceil() as usize {
                        let p = curve.point_at((step as f64).min(curve.length));
                        assert!((p.z - p.y * 0.1).abs() < 0.05, "{p:?}");
                        for dx in [0., -half, half] {
                            let g = doc.ground(p.truncate() + DVec2::new(dx, 0.));
                            assert!(g <= p.z + 0.02, "{p:?} offset={dx} ground={g}");
                        }
                    }
                }
                assert!(length > 199.);
                ed.undo();
            }
            assert_eq!(ed.doc.as_ref().unwrap().tiles[&(0, 0)].terrain.heights, before, "case {i}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cs1_xml_elevations_and_structures_reach_laid_splines() {
        use crate::road_maker::{Strip,TunnelMode};
        use crate::mapgen::{Evidence,osm,roads};
        let root=std::env::temp_dir().join(format!("openmapper-cs1-structures-{}",std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let tex=root.join("road.png");
        image::RgbaImage::from_pixel(8,8,image::Rgba([80,80,80,255])).save(&tex).unwrap();
        let mut baseline=None;
        for (i,(name,structure,a,b)) in [
            ("Basic Road Elevated","bridge",8.,8.),
            ("Two Lane Highway Tunnel","tunnel",-10.,-10.),
            ("Two Lane Highway Slope","portal",-10.,0.),
            ("Two Lane Highway Slope","portal",0.,-10.),
            ("Basic Road","",0.,0.),("Basic Road","",0.,0.),
            ("Shared Tram Tunnel","tunnel",51.,42.),
        ].into_iter().enumerate() {
            let lat = if i == 6 { 0.00054262 } else { 0.0018 };
            let ele=|z:f64| if i==5 {String::new()} else {format!(r#"<tag k="ele" v="{z}"/>"#)};
            let xml=format!(r#"<osm version="0.6">
                <node id="1" lat="0" lon="0">{}</node>
                <node id="2" lat="{lat}" lon="0">{}</node>
                <way id="10"><nd ref="1"/><nd ref="2"/><tag k="highway" v="residential"/>
                <tag k="cs1:lanes" v="Vehicle/Car/B/-1.5/3;Vehicle/Car/F/1.5/3"/>
                <tag k="cs1:type" v="{name}"/><tag k="cs1:structure" v="{structure}"/></way></osm>"#,ele(a),ele(b));
            let ev=Evidence{osm:osm::parse_xml(&xml).unwrap(),georef:crate::geo::Georef::Local{
                at:DVec2::new(80.,40.),lat:0.,lon:0.,rot:0.},clip:(DVec2::ZERO,DVec2::splat(300.)),lidar:None};
            let plan=roads::plan(&ev,&Default::default());
            assert_eq!(plan.heights.is_some(),i!=5);
            let spec=plan.net.cs1_sections[&0].road_spec(&tex,&tex,&Default::default(),false);
            match structure {
                "bridge" => {
                    assert!(spec.deck.is_some() && spec.name.ends_with("_BR"));
                    for edge in [spec.strips.first(),spec.strips.last()] { assert!(matches!(edge,Some(Strip::Barrier{..}))); }
                }
                "tunnel" => assert_eq!(spec.tunnel.unwrap().mode,TunnelMode::Full),
                "portal" => assert_eq!(spec.tunnel.unwrap().mode,TunnelMode::End),
                _ => assert!(spec.tunnel.is_none() && spec.deck.is_none()),
            }
            let mut ed=Editor::default();
            let mut doc=crate::selection::tests::flat_map(1);
            doc.dir=root.join("maps").join(format!("Structure{i}"));
            ed.doc=Some(doc);
            ed.content_dir=Some(root.clone());
            let mut assets=Assets::new(root.join("omsi"),root.clone());
            let types=StreetTypes{make:Some((tex.clone(),tex.clone())),heights:plan.heights,..Default::default()};
            let report=ed.build_streets(&mut assets,&plan.net,&types);
            assert!(report.pieces>0,"{report:?}");
            let doc=ed.doc.as_ref().unwrap();
            let profile:Vec<_>=doc.tiles.values().flat_map(|t|&t.tile.splines).filter(|s|!s.deleted)
                .map(|s|(s.pos,s.length,s.delta_h.unwrap_or_default())).collect();
            for (pos,len,dh) in &profile {
                let expected=|y:f64| a+(b-a)*(y-40.)/(ev.world((lat,0.)).y-40.);
                assert!((pos[2]-expected(pos[1])).abs()<0.05,"{profile:?}");
                assert!((pos[2]+dh-expected(pos[1]+len)).abs()<0.05,"{profile:?}");
            }
            if i == 6 {
                assert!(profile.iter().any(|(p,_,dh)| (p[2]+dh-42.).abs()<0.05));
                for s in doc.tiles.values().flat_map(|t| &t.tile.splines).filter(|s| !s.deleted) {
                    let grade = s.delta_h.unwrap() * 100. / s.length;
                    assert!((grade + 15.).abs() < 0.1, "grade={grade} {profile:?}");
                    assert!((s.grad_start-grade).abs()<0.01 && (s.grad_end-grade).abs()<0.01);
                }
            }
            if i==4 { baseline=Some(profile.clone()); }
            if i==5 { assert_eq!(baseline.as_ref(),Some(&profile)); }
        }
        let _=std::fs::remove_dir_all(root);
    }

    #[test]
    fn cs1_bicycle_mapgen_persists_and_applies_rules_to_built_pieces() {
        use crate::street_model::{RawWay, network};
        let root = std::env::temp_dir().join(format!("openmapper-cs1-bicycle-build-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let asphalt = root.join("asphalt.png");
        let paving = root.join("paving.png");
        for p in [&asphalt, &paving] {
            image::RgbaImage::from_pixel(8, 8, image::Rgba([80,80,80,255])).save(p).unwrap();
        }
        let raw = "Pedestrian/None/2/-7/2;Vehicle/Bicycle/F/-4/2;Vehicle/Car/F/-1.5/3;Vehicle/Car/B/1.5/3;Vehicle/Bicycle/B/4/2;Pedestrian/None/2/7/2";
        let net = network(&[RawWay {
            id: 1,
            tags: [("highway".into(),"residential".into()),("cs1:type".into(),"Basic Road Bicycle".into()),("cs1:lanes".into(),raw.into())].into_iter().collect(),
            nodes: vec![1,2], pts: vec![DVec2::new(80.0,80.0),DVec2::new(80.0,180.0)],
        }]);
        for enabled in [false,true] {
            let mut ed=Editor::default();
            let mut doc=crate::selection::tests::flat_map(1);
            doc.dir=root.join("maps").join(if enabled {"Bike"} else {"NoBike"});
            doc.global.left_hand_traffic=true;
            doc.traffic.veh_groups=vec![("Normal Cars".into(),1),("Trucks".into(),1),("Commercials".into(),1),("Ambulance".into(),1)];
            if enabled {doc.traffic.veh_groups.push(("Byicycles".into(),0));}
            ed.doc=Some(doc);
            ed.content_dir=Some(root.clone());
            let mut assets=Assets::new(root.join("omsi"),root.clone());
            let types=StreetTypes{make:Some((asphalt.clone(),paving.clone())),..Default::default()};
            let report=ed.build_streets(&mut assets,&net,&types);
            assert!(report.pieces>0,"{report:#?}");
            assert_eq!(report.bicycle_lanes_without_paths,if enabled {0}else{2});
            let doc=ed.doc.as_ref().unwrap();
            let styles=crate::road_maker::Styles::load(&root);
            for s in doc.tiles.values().flat_map(|t|t.tile.splines.iter()).filter(|s|!s.deleted) {
                let path=crate::doc::safe::own_path(&root,&s.file);
                let model=omsi_scenery::Spline::load(&path).unwrap();
                assert_eq!(model.paths.iter().filter(|p|p.kind==0).count(),if enabled {4}else{2});
                if enabled {
                    let style=styles.rules(&s.file).unwrap();
                    let mut rules=Vec::new();
                    style.apply_bicycles(&mut rules);
                    assert_eq!(rules.len(),4);
                    for r in &rules {
                        assert!(s.rules.iter().any(|q|q.path_index==r.path_index&&q.kind==r.kind&&q.value==r.value&&q.extra==r.extra&&!q.kill));
                    }
                    // The trolley tool should pick motor lanes, not the bicycle lanes at ±4.
                    let k=doc.tiles.iter().find_map(|(k,t)|t.tile.splines.iter().any(|q|q.id==s.id).then_some(*k)).unwrap();
                    let spans=crate::trolley::over_roads(doc,&mut assets,&[crate::doc::Sel::Spline(k,s.id)],crate::trolley::Lay{left_hand:true,..Default::default()});
                    assert_eq!(spans.len(),2);
                    assert!(spans.iter().all(|(_,r)|r.is_some_and(|r|r.x.abs()<2.0)));
                }
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mapgen_reuses_identical_road_types_without_overwriting() {
        let root = std::env::temp_dir().join(format!("openmapper-mapgen-reuse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let content = root.join("content");
        std::fs::create_dir_all(&content).unwrap();
        let asphalt = root.join("asphalt.png");
        let paving = root.join("paving.png");
        image::RgbaImage::from_pixel(64, 64, image::Rgba([80, 80, 80, 255])).save(&asphalt).unwrap();
        image::RgbaImage::from_pixel(64, 64, image::Rgba([150, 150, 150, 255])).save(&paving).unwrap();
        let nodes = vec![DVec2::new(50.0, 50.0), DVec2::new(50.0, 150.0), DVec2::new(100.0, 50.0), DVec2::new(100.0, 150.0)];
        let streets = (0..2).map(|i| Street {
            ways: vec![i as i64 + 1],
            name: format!("Street {i}"),
            class: 1,
            oneway: false,
            median: 0.0,
            width: 6.8,
            sidewalk: [Some(2.0), Some(3.0)],
            axis: nodes[2*i..2*i+2].to_vec(),
            ends: [2*i, 2*i+1],
            link: false,
        }).collect();
        let net = Network { nodes, streets, ..Default::default() };
        let types = StreetTypes { make: Some((asphalt.clone(), paving.clone())), ..Default::default() };
        let map_a = content.join("maps").join("Map A");
        let map_b = content.join("maps").join("Map B");
        let rels_for = |map: &std::path::Path| -> Vec<String> {
            net.streets.iter().map(|s| crate::street_model::road_spec(s, &asphalt, &paving).generated_filename(map).unwrap()).collect()
        };
        let rels = rels_for(&map_a);
        let path = crate::doc::safe::own_path(&content, &rels[0]);
        assert_eq!(path.parent().unwrap(), content.join("Splines").join("openMapper").join("Map A"));
        let json = path.with_extension("road.json");
        let run = |label: &str, map: &std::path::Path| {
            let rels = rels_for(map);
            let mut ed = Editor::default();
            let mut doc = crate::selection::tests::flat_map(1);
            doc.global.left_hand_traffic = false;
            doc.dir = map.to_path_buf();
            ed.doc = Some(doc);
            ed.content_dir = Some(content.clone());
            let mut assets = Assets::new(root.join("omsi"), content.clone());
            println!("{label} input: streets={}, rels={rels:#?}, network={net:#?}, types={types:#?}", net.streets.len());
            let report = ed.build_streets(&mut assets, &net, &types);
            println!("{label} output: {report:#?}");
            report
        };
        let first = run("first build", &map_a);
        assert!(first.pieces > 0, "{first:#?}");
        let before = [std::fs::read(&path).unwrap(), std::fs::read(&json).unwrap()];
        let second = run("second build (fresh map, same content)", &map_a);
        assert_eq!(second.pieces, first.pieces, "{second:#?}");
        assert!(second.skipped.is_empty(), "{second:#?}");
        assert_eq!(before, [std::fs::read(&path).unwrap(), std::fs::read(&json).unwrap()]);

        // An edited sidecar at the same name must still be protected.
        let mut edited: serde_json::Value = serde_json::from_slice(&before[1]).unwrap();
        edited["kerb"] = serde_json::json!(0.25);
        let edited = serde_json::to_vec_pretty(&edited).unwrap();
        std::fs::write(&json, &edited).unwrap();
        let conflict = run("third build (different existing spec)", &map_a);
        assert_eq!(conflict.pieces, 0, "{conflict:#?}");
        assert!(conflict.skipped.iter().any(|s| s.contains(&rels[0])), "{conflict:#?}");
        assert_eq!(std::fs::read(&path).unwrap(), before[0]);
        assert_eq!(std::fs::read(&json).unwrap(), edited);

        // The identical layout in a different map has its own SLI, JSON and textures.
        let other = run("fourth build (different map, same content)", &map_b);
        assert_eq!(other.pieces, first.pieces, "{other:#?}");
        let other_path = crate::doc::safe::own_path(&content, &rels_for(&map_b)[0]);
        assert_ne!(other_path, path);
        assert_eq!(std::fs::read(&other_path).unwrap(), before[0]);
        assert_eq!(std::fs::read(other_path.with_extension("road.json")).unwrap(), before[1]);
        assert_eq!(std::fs::read(&json).unwrap(), edited);
        assert!(other_path.parent().unwrap().join("texture").is_dir());
        assert!(!path.parent().unwrap().parent().unwrap().join(path.file_name().unwrap()).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
