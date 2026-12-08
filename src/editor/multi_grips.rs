//! Several selected splines reshaped together by their grips: with two or more splines
//! selected (a road and its pavements, two tracks) every one shows its balls, and dragging a
//! ball of one drags the matching ball of each of the others beside it the same way. Each
//! follower's ball keeps its place in the dragged one's frame (as far to the side, as far
//! ahead) and arrives turned as the dragged end turned, so splines that lay parallel stay
//! parallel: round a bend they become arcs round the same centre. The ends that stay keep
//! their place and heading. One undo step for all.

use super::*;

/// More selected splines than this and their balls are not shown (a box over a district).
pub const MULTI_GRIPS: usize = 16;

/// How far beside the dragged ball a follower's may lie (m).
const SIDE_REACH: f64 = 80.0;

/// A grip's place and the way out of its spline there (for the middle, the way it runs).
fn grip_frame(doc: &Document, k: TileKey, id: i64, h: Handle) -> Option<(DVec3, f64)> {
    let s = doc.spline(k, id)?;
    let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
    Some(match h {
        Handle::Start => (c.point_at(0.0), roads::norm_deg(s.heading + 180.0)),
        Handle::End => (c.end_point(), roads::norm_deg(c.heading_at(s.length))),
        Handle::Mid => (c.point_at(s.length * 0.5), roads::norm_deg(c.heading_at(s.length * 0.5))),
    })
}

/// The point and heading `at` metres along arcs.
fn along(segs: &[Seg], at: f64) -> Option<(DVec2, f64)> {
    let mut acc = 0.0;
    for s in segs {
        if at <= acc + s.length + 1e-9 {
            let t = (at - acc).clamp(0.0, s.length);
            return Some((s.point(t), s.heading_at(t)));
        }
        acc += s.length;
    }
    segs.last().map(|s| (s.end(), s.end_heading()))
}

impl Editor {
    /// The selected splines that show their balls together: two up to `MULTI_GRIPS`.
    pub(super) fn multi_grip_splines(&self) -> Vec<(TileKey, i64)> {
        if self.editing_paths() || self.single_spline().is_some() {
            return Vec::new();
        }
        let v: Vec<(TileKey, i64)> = self.selection().into_iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None }).take(MULTI_GRIPS + 1).collect();
        if (2..=MULTI_GRIPS).contains(&v.len()) { v } else { Vec::new() }
    }

    /// The balls of the other selected splines that go with ball `h` of spline `(k, id)`: for
    /// an end, the nearer end of each spline lying beside it (not ahead of it, as the next
    /// piece of the same road is, nor linked to it); for the middle, the middle of each.
    pub(super) fn grip_followers(&self, k: TileKey, id: i64, h: Handle) -> Vec<((TileKey, i64), Handle)> {
        let pieces = self.multi_grip_splines();
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        if !pieces.contains(&(k, id)) {
            return Vec::new();
        }
        let (Some(a), Some((pa, ha))) = (doc.spline(k, id), grip_frame(doc, k, id, h)) else { return Vec::new() };
        let mut out = Vec::new();
        for &(bk, bid) in pieces.iter().filter(|p| **p != (k, id)) {
            let Some(b) = doc.spline(bk, bid) else { continue };
            // (the pieces of one road: dragging a joint is the single spline's ball)
            if [a.prev_id, a.next_id].contains(&bid) || [b.prev_id, b.next_id].contains(&id) {
                continue;
            }
            let ahead = match h {
                Handle::Mid => 0.5 * a.length.max(b.length),
                _ => (0.25 * a.length.min(b.length)).max(3.0),
            };
            let hs: &[Handle] = if h == Handle::Mid { &[Handle::Mid] } else { &[Handle::Start, Handle::End] };
            let best = hs
                .iter()
                .filter_map(|&bh| {
                    let (pb, hb) = grip_frame(doc, bk, bid, bh)?;
                    let d = pb.truncate() - pa.truncate();
                    let (fwd, side) = (d.dot(roads::dir(ha)), d.dot(roads::right(ha)));
                    let turn = roads::signed_deg(hb - ha).abs();
                    // (an end must leave the same way; a middle may run either way)
                    let same_way = if h == Handle::Mid { turn < 45.0 || turn > 135.0 } else { turn < 45.0 };
                    (same_way && fwd.abs() <= ahead && side.abs() >= 0.2 && side.abs() <= SIDE_REACH).then_some((bh, d.length()))
                })
                .min_by(|x, y| x.1.total_cmp(&y.1));
            if let Some((bh, _)) = best {
                out.push(((bk, bid), bh));
            }
        }
        out
    }

    /// The dragged spline's new shape (`plan`, its ball `h` dragged) with the followers'
    /// balls carried along: each keeps its place in the dragged ball's frame and turns as it
    /// turned. A follower that cannot be bent so (too sharp, a junction holds it, it shares a
    /// piece with another) stays as it is.
    pub(super) fn with_followers(&self, mut plan: reshape::Plan, k: TileKey, id: i64, h: Handle, locked: &dyn Fn(DVec2) -> bool) -> reshape::Plan {
        let followers = self.grip_followers(k, id, h);
        let Some(doc) = self.doc.as_ref() else { return plan };
        if followers.is_empty() {
            return plan;
        }
        let Some((pa, ha)) = grip_frame(doc, k, id, h) else { return plan };
        // where the dragged ball is now and the way out there
        let Some(mine) = plan.pieces.iter().find(|p| p.key == k && p.id == id) else { return plan };
        let now = match h {
            Handle::End => mine.segs.last().map(|s| (s.end(), s.end_heading())),
            Handle::Start => mine.segs.first().map(|s| (s.start, roads::norm_deg(s.heading + 180.0))),
            Handle::Mid => along(&mine.segs, roads::total_length(&mine.segs) * 0.5),
        };
        let Some((pa2, ha2)) = now else { return plan };
        let turn = roads::signed_deg(ha2 - ha);
        let ground = |q: DVec2| doc.ground(q);
        for ((bk, bid), bh) in followers {
            let Some((pb, hb)) = grip_frame(doc, bk, bid, bh) else { continue };
            let to = pa2 + roads::turn_cw(pb.truncate() - pa.truncate(), turn);
            let theirs = match bh {
                Handle::Start | Handle::End => {
                    let at_end = bh == Handle::End;
                    let Some(b) = doc.spline(bk, bid) else { continue };
                    if (if at_end { b.next_id } else { b.prev_id }) == 0 && locked(pb.truncate()) {
                        continue;
                    }
                    // (arriving turned as the dragged end turned: parallel stays parallel)
                    reshape::drag_end_aligned(doc, bk, bid, at_end, to, roads::norm_deg(hb + turn), &ground, locked).or_else(|_| reshape::drag_end(doc, bk, bid, at_end, to, &ground, locked))
                }
                Handle::Mid => reshape::drag_mid(doc, bk, bid, to, locked),
            };
            let Ok(theirs) = theirs else { continue };
            if theirs.pieces.iter().any(|p| plan.pieces.iter().any(|q| q.id == p.id)) {
                continue;
            }
            plan.pieces.extend(theirs.pieces);
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::tests::{add_spline, flat_map};

    fn curve(ed: &Editor, id: i64) -> omsi_geometry::SplineCurve {
        let d = ed.doc.as_ref().unwrap();
        let (k, s) = d.find_spline(id).unwrap();
        omsi_geometry::SplineCurve::from_map(s, tile_origin(k))
    }

    fn drag(ed: &mut Editor, assets: &mut Assets, lib: &Library, sp: (TileKey, i64), h: Handle, to: DVec3) {
        ed.hover_point(assets, lib, to);
        ed.drag = Drag::Reshape(sp.0, sp.1, h);
        ed.tick(assets, 0.016, true);
        ed.tick(assets, 0.0, false);
    }

    fn editor(doc: Document) -> (Editor, Assets, Library) {
        let mut ed = Editor::default();
        ed.open(doc);
        ed.set_tool(Tool::Select);
        ed.follow_ground = false;
        let assets = Assets::new(std::env::temp_dir().join("openmapper-no-omsi"), std::env::temp_dir().join("openmapper-no-content"));
        (ed, assets, Library::default())
    }

    /// A road and a pavement 5 m to its right, both selected: each shows its balls, and the
    /// road's end dragged round to the right brings the pavement's end round with it, the
    /// two arcs round one centre, 5 m apart all along; one undo puts both back.
    #[test]
    fn two_selected_splines_bend_together_by_one_ball() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 40.0, 0, 0);
        add_spline(&mut doc, (0, 0), 2, 105.0, 100.0, 0.0, 40.0, 0, 0);
        let (mut ed, mut assets, lib) = editor(doc);
        ed.set_selection(vec![Sel::Spline((0, 0), 1), Sel::Spline((0, 0), 2)]);
        assert_eq!(ed.handles().len(), 6, "three balls on each");
        assert_eq!(ed.grip_followers((0, 0), 1, Handle::End), vec![(((0, 0), 2), Handle::End)]);
        drag(&mut ed, &mut assets, &lib, ((0, 0), 1), Handle::End, DVec3::new(110.0, 136.0, 0.0));
        let (a, b) = (curve(&ed, 1), curve(&ed, 2));
        // (the starts stay)
        assert!((a.point_at(0.0).truncate() - DVec2::new(100.0, 100.0)).length() < 1e-6);
        assert!((b.point_at(0.0).truncate() - DVec2::new(105.0, 100.0)).length() < 1e-6);
        // (the road's end went where it was dragged; the pavement is still 5 m to its right)
        assert!((a.end_point().truncate() - DVec2::new(110.0, 136.0)).length() < 0.05, "{:?}", a.end_point());
        let s = ed.doc.as_ref().unwrap().spline((0, 0), 1).unwrap().clone();
        let t = ed.doc.as_ref().unwrap().spline((0, 0), 2).unwrap().clone();
        assert!(s.radius != 0.0 && t.radius != 0.0, "both bent");
        assert!((s.radius.abs() - t.radius.abs() - 5.0).abs() < 0.05, "one centre, 5 m apart: {} {}", s.radius, t.radius);
        let he = roads::norm_deg(a.heading_at(a.length));
        assert!((b.end_point().truncate() - (a.end_point().truncate() + roads::right(he) * 5.0)).length() < 0.05, "{:?}", b.end_point());
        assert!(roads::signed_deg(b.heading_at(b.length) - he).abs() < 0.1);
        // (both stay selected, and one undo takes both back)
        assert_eq!(ed.selection().len(), 2);
        ed.undo();
        let (a, b) = (curve(&ed, 1), curve(&ed, 2));
        assert!((a.end_point().truncate() - DVec2::new(100.0, 140.0)).length() < 1e-6);
        assert!((b.end_point().truncate() - DVec2::new(105.0, 140.0)).length() < 1e-6);
    }

    /// The other carriageway runs the other way: the road's end goes with that one's start,
    /// which lies beside it.
    #[test]
    fn a_spline_running_back_follows_by_its_start() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 40.0, 0, 0);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines.push(MapSpline { file: "Splines\\road.sli".into(), id: 2, pos: [93.0, 140.0, 0.0], heading: 180.0, length: 40.0, ..Default::default() });
        let (mut ed, mut assets, lib) = editor(doc);
        ed.set_selection(vec![Sel::Spline((0, 0), 1), Sel::Spline((0, 0), 2)]);
        assert_eq!(ed.grip_followers((0, 0), 1, Handle::End), vec![(((0, 0), 2), Handle::Start)]);
        drag(&mut ed, &mut assets, &lib, ((0, 0), 1), Handle::End, DVec3::new(100.0, 150.0, 0.0));
        let b = curve(&ed, 2);
        assert!((b.point_at(0.0).truncate() - DVec2::new(93.0, 150.0)).length() < 0.05, "{:?}", b.point_at(0.0));
        assert!((b.end_point().truncate() - DVec2::new(93.0, 100.0)).length() < 1e-6, "its far end stays");
    }

    /// Pieces of one road selected together are not dragged as if side by side: the ball at
    /// their joint is the dragged piece's, the next piece follows as a single road's does.
    #[test]
    fn the_next_piece_of_the_same_road_does_not_follow() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 40.0, 0, 2);
        add_spline(&mut doc, (0, 0), 2, 100.0, 140.0, 0.0, 40.0, 1, 0);
        add_spline(&mut doc, (0, 0), 3, 100.0, 180.0, 0.0, 40.0, 0, 0);
        let (ed, _, _) = {
            let (mut ed, a, l) = editor(doc);
            ed.set_selection(vec![Sel::Spline((0, 0), 1), Sel::Spline((0, 0), 2), Sel::Spline((0, 0), 3)]);
            (ed, a, l)
        };
        assert!(ed.grip_followers((0, 0), 1, Handle::End).is_empty());
        assert!(ed.grip_followers((0, 0), 2, Handle::End).is_empty(), "the one ahead is not beside it");
    }
}
