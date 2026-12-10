//! Cross-section arithmetic for placing one spline beside another.

/// An extent in the coordinate frame of a spline, measured to its right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub min: f64,
    pub max: f64,
}

impl Extent {
    /// Transform an extent into a frame whose right axis points the other way when
    /// exactly one of `reverse` and `mirror` is set.
    pub fn transformed(self, reverse: bool, mirror: bool) -> Self {
        if reverse ^ mirror {
            Self { min: -self.max, max: -self.min }
        } else {
            self
        }
    }

    /// Offsets of the target origin to either side of this source extent.
    pub fn offsets(self, target: Self, gap: f64) -> (f64, f64) {
        (self.min - target.max - gap, self.max - target.min + gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_and_mirror_are_independent() {
        let source = Extent { min: -5.0, max: 5.0 };
        let target = Extent { min: 0.0, max: 3.0 };
        for (reverse, mirror, expected) in [
            (false, false, (-8.0, 5.0)),
            (true, false, (-5.0, 8.0)),
            (false, true, (-5.0, 8.0)),
            (true, true, (-8.0, 5.0)),
        ] {
            assert_eq!(source.offsets(target.transformed(reverse, mirror), 0.0), expected);
        }
    }

    #[test]
    fn asymmetric_source_and_gap_are_respected() {
        let source = Extent { min: -2.0, max: 5.0 }.transformed(false, true);
        let target = Extent { min: -1.0, max: 3.0 };
        assert_eq!(source.offsets(target, 0.5), (-8.5, 3.5));
    }

    #[test]
    fn centered_target_is_unchanged_by_transform() {
        let source = Extent { min: -5.0, max: 5.0 };
        let target = Extent { min: -1.5, max: 1.5 };
        for reverse in [false, true] {
            for mirror in [false, true] {
                assert_eq!(source.offsets(target.transformed(reverse, mirror), 0.0), (-6.5, 6.5));
            }
        }
    }
}

use crate::doc::{Document, TileKey, tile_of, tile_origin};
use crate::library::Library;
use glam::DVec2;
use omsi_geometry::SplineCurve;
use omsi_map::MapSpline;

/// Check the whole centreline, including a short excursion across a tile corner.
/// Bounds are exact for each line or arc interval; ambiguous small intervals are
/// rejected conservatively instead of silently accepting a missing tile.
fn stays_on_map(doc: &Document, curve: &SplineCurve) -> bool {
    let mut pending = vec![(0.0, curve.length)];
    while let Some((a, b)) = pending.pop() {
        let p = curve.point_at(a).truncate();
        let q = curve.point_at(b).truncate();
        let (mut lo, mut hi) = (p.min(q), p.max(q));
        if curve.radius != 0.0 {
            let ha = curve.heading_at(a);
            let hb = curve.heading_at(b);
            let (hmin, hmax) = (ha.min(hb), ha.max(hb));
            let first = (hmin / 90.0).ceil() as i64;
            let last = (hmax / 90.0).floor() as i64;
            // A full turn is split before finding extrema, avoiding huge loops.
            if last.saturating_sub(first) > 4 {
                let middle = (a + b) / 2.0;
                pending.extend([(a, middle), (middle, b)]);
                continue;
            }
            for k in first..=last {
                let at = a + (k as f64 * 90.0 - ha).to_radians() * curve.radius;
                if at >= a && at <= b {
                    let p = curve.point_at(at).truncate();
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        let low = tile_of(lo);
        let high = tile_of(hi);
        let all_present = (low.0..=high.0).all(|x| (low.1..=high.1).all(|y| doc.tiles.contains_key(&(x, y))));
        if all_present { continue; }
        if b - a <= 0.01 { return false; }
        let middle = (a + b) / 2.0;
        pending.extend([(a, middle), (middle, b)]);
    }
    true
}

#[derive(Clone, Copy)]
pub struct SideOptions {
    pub right: bool,
    pub reverse: bool,
    pub mirror: bool,
}

/// Order either an open chain or a closed loop, carrying the direction of each piece.
fn ordered_chain(doc: &Document, component: &[(TileKey, i64)]) -> Option<(Vec<(TileKey, i64, bool)>, bool)> {
    if let Some(open) = crate::reshape::chain_order(doc, component) { return Some((open, false)); }
    let &(key, first) = component.first()?;
    let wanted: std::collections::HashSet<i64> = component.iter().map(|(_, id)| *id).collect();
    let mut order = vec![(key, first, true)];
    loop {
        let (k, id, forward) = *order.last()?;
        let s = doc.spline(k, id)?;
        let next = if forward { s.next_id } else { s.prev_id };
        if next == first {
            return (order.len() == wanted.len() && doc.spline(key, first)?.prev_id == id).then_some((order, true));
        }
        if !wanted.contains(&next) || order.iter().any(|(_, id, _)| *id == next) { return None; }
        let (nk, neighbour) = doc.find_spline(next)?;
        let forward = if neighbour.prev_id == id { true } else if neighbour.next_id == id { false } else { return None };
        order.push((nk, next, forward));
    }
}

/// Prepare every piece before changing the document, including all requested sides.
pub fn place(doc: &mut Document, library: &Library, selection: &[(TileKey, i64)], target: &str, gap: f64, sides: &[SideOptions]) -> Result<Vec<(TileKey, i64)>, &'static str> {
    let fail = || crate::i18n::tr("Select one connected spline chain with valid profiles", "Выберите одну связанную цепочку сплайнов с профилями");
    let mut remaining: std::collections::HashMap<i64, TileKey> = selection.iter().map(|(k, id)| (*id, *k)).collect();
    let mut chains = Vec::new();
    for (_, first) in selection {
        if !remaining.contains_key(first) { continue; }
        let mut todo = vec![*first];
        let mut component = Vec::new();
        while let Some(id) = todo.pop() {
            let Some(key) = remaining.remove(&id) else { continue };
            let source = doc.spline(key, id).ok_or_else(fail)?;
            component.push((key, id));
            todo.extend([source.prev_id, source.next_id].into_iter().filter(|id| remaining.contains_key(id)));
        }
        chains.push(ordered_chain(doc, &component).ok_or_else(fail)?);
    }
    if chains.is_empty() { return Err(fail()); }
    let asset = library.find(target).filter(|a| a.edge_placeable).ok_or_else(fail)?;
    let (lo, hi) = asset.profile_extent.ok_or_else(fail)?;
    if !lo.is_finite() || !hi.is_finite() || lo > hi { return Err(fail()); }
    let target_extent = Extent { min: lo, max: hi };
    if !gap.is_finite() || gap < 0.0 || sides.is_empty() { return Err(fail()); }
    let mut groups: Vec<(Vec<(TileKey, MapSpline)>, bool)> = Vec::new();
    for side in sides {
      for (chain, closed) in &chains {
        let mut pieces = Vec::new();
        let target_in_chain = target_extent.transformed(side.reverse, side.mirror);
        for (key, id, forward) in chain {
            let source = doc.spline(*key, *id).ok_or_else(fail)?;
            let (lo, hi) = library.find(&source.file).and_then(|a| a.profile_extent).ok_or_else(fail)?;
            if !lo.is_finite() || !hi.is_finite() || lo > hi || !source.heading.is_finite() || !source.radius.is_finite() || !source.length.is_finite() || source.pos.iter().any(|v| !v.is_finite()) || !source.grad_start.is_finite() || !source.grad_end.is_finite() { return Err(fail()); }
            let source_extent = Extent { min: lo, max: hi }.transformed(!forward, source.mirror);
            let (left, right) = source_extent.offsets(target_in_chain, gap);
            let off = if side.right { right } else { left } * if *forward { 1.0 } else { -1.0 };
            let h = source.heading.to_radians();
            let start = tile_origin(*key) + DVec2::new(source.pos[0], source.pos[1]) + DVec2::new(h.cos(), -h.sin()) * off;
            let (radius, length) = if source.radius == 0.0 { (0.0, source.length) } else {
                let radius = source.radius - off;
                if radius.abs() < 1e-6 || radius.signum() != source.radius.signum() { return Err(crate::i18n::tr("The bend is too tight for edge placement", "Поворот слишком крутой для укладки вдоль края")); }
                (radius, source.length * radius / source.radius)
            };
            if !length.is_finite() || length <= 0.0 { return Err(fail()); }
            let key = tile_of(start);
            let origin = tile_origin(key);
            let scale = source.length / length;
            let mut piece = MapSpline { file: target.to_owned(), pos: [start.x - origin.x, start.y - origin.y, source.pos[2]], radius, length, grad_start: source.grad_start * scale, grad_end: source.grad_end * scale, mirror: side.mirror, prev_id: 0, next_id: 0, rules: Vec::new(), linked: false, terrain_align: None, terrain_align_flag: false, deleted: false, ..source.clone() };
            if *forward == side.reverse { piece = crate::reshape::reversed(&piece, origin, 0.0); }
            let world = tile_origin(key) + DVec2::new(piece.pos[0], piece.pos[1]);
            let new_key = tile_of(world);
            piece.pos[0] = world.x - tile_origin(new_key).x;
            piece.pos[1] = world.y - tile_origin(new_key).y;
            let curve = SplineCurve::from_map(&piece, tile_origin(new_key));
            if !stays_on_map(doc, &curve) { return Err(crate::i18n::tr("Edge placement leaves the map; add tiles first", "Укладка выходит за карту; сначала добавьте тайлы")); }
            pieces.push((new_key, piece));
        }
        if side.reverse { pieces.reverse(); }
        let mut along = 0.0;
        for (_, piece) in &mut pieces {
            piece.tex_offset = along;
            piece.map_chain_offset = Some(along);
            along += piece.length;
        }
        for (first, second) in pieces.iter().zip(pieces.iter().cycle().skip(1)).take(pieces.len() - usize::from(!closed)) {
            let a = SplineCurve::from_map(&first.1, tile_origin(first.0));
            let b = SplineCurve::from_map(&second.1, tile_origin(second.0));
            let turn = crate::roads::signed_deg(a.heading_at(a.length) - b.heading_at(0.0)).abs();
            if (a.end_point() - b.point_at(0.0)).length() > 0.02 || turn > 0.1 {
                return Err(crate::i18n::tr("The edge pieces do not meet; their cross sections or joins differ", "Края не соединяются: профили или стыки различаются"));
            }
        }
        groups.push((pieces, *closed));
      }
    }
    let mut out = Vec::new();
    for (mut pieces, closed) in groups {
        let ids: Vec<i64> = (0..pieces.len()).map(|_| doc.new_id()).collect();
        for (i, (key, mut piece)) in pieces.drain(..).enumerate() {
            piece.id = ids[i];
            piece.prev_id = i.checked_sub(1).map(|j| ids[j]).unwrap_or_else(|| if closed { *ids.last().unwrap() } else { 0 });
            piece.next_id = ids.get(i + 1).copied().unwrap_or(if closed { ids[0] } else { 0 });
            out.push((key, piece.id));
            let tile = doc.tiles.get_mut(&key).unwrap();
            tile.tile.splines.push(piece);
            tile.touch_content();
        }
    }
    Ok(out)
}

#[cfg(test)]
mod placement_tests {
    use super::*;
    use crate::selection::tests::{flat_map, add_spline};
    fn library() -> Library {
        let mut lib = crate::library::roads_for_tests(&[("Splines\\road.sli", 5.0), ("Splines\\edge.sli", 3.0)]);
        lib.assets[0].profile_extent = Some((-5.0, 5.0));
        lib.assets[1].profile_extent = Some((0.0, 3.0));
        lib.assets[1].edge_placeable = true;
        lib
    }
    #[test]
    fn opposite_directions_on_both_sides_fit_asymmetric_resource() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 0);
        let result = place(&mut doc, &library(), &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions {right:false,reverse:false,mirror:false}, SideOptions {right:true,reverse:true,mirror:false}]).unwrap();
        let left = doc.spline(result[0].0, result[0].1).unwrap();
        let right = doc.spline(result[1].0, result[1].1).unwrap();
        assert!((left.pos[0] - 92.0).abs() < 1e-6);
        assert!((right.pos[0] - 108.0).abs() < 1e-6);
        assert!((right.heading - 180.0).abs() < 1e-6);
    }
    #[test]
    fn each_direction_and_mirror_combination_places_the_correct_edges() {
        for reverse in [false, true] {
            for mirror in [false, true] {
                for right in [false, true] {
                    let mut doc = flat_map(1);
                    add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 0);
                    let made = place(&mut doc, &library(), &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions { right, reverse, mirror }]).unwrap();
                    let p = doc.spline(made[0].0, made[0].1).unwrap();
                    let expected = match (right, reverse ^ mirror) { (false, false) => 92.0, (false, true) => 95.0, (true, false) => 105.0, (true, true) => 108.0 };
                    assert!((p.pos[0] - expected).abs() < 1e-6);
                    assert_eq!(p.mirror, mirror);
                }
            }
        }
    }
    #[test]
    fn failure_on_second_side_leaves_map_untouched() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 20.0, 0, 0);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[0].radius = 6.0;
        let count = doc.tiles[&(0, 0)].tile.splines.len();
        assert!(place(&mut doc, &library(), &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions {right:false,reverse:false,mirror:false}, SideOptions {right:true,reverse:true,mirror:false}]).is_err());
        assert_eq!(doc.tiles[&(0, 0)].tile.splines.len(), count);
    }

    #[test]
    fn reversed_piece_in_chain_stays_on_same_side_and_connects() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 2);
        add_spline(&mut doc, (0, 0), 2, 100.0, 160.0, 180.0, 30.0, 0, 1);
        let made = place(&mut doc, &library(), &[((0, 0), 1), ((0, 0), 2)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).unwrap();
        let a = doc.spline(made[0].0, made[0].1).unwrap();
        let b = doc.spline(made[1].0, made[1].1).unwrap();
        assert!((a.pos[0] - 105.0).abs() < 1e-6);
        assert!((b.pos[0] - 105.0).abs() < 1e-6);
        assert_eq!(a.next_id, b.id);
        assert_eq!(b.prev_id, a.id);
    }

    #[test]
    fn placement_is_one_undoable_operation() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 0);
        let mut editor = crate::editor::Editor::default();
        editor.open(doc);
        editor.set_selection(vec![crate::doc::Sel::Spline((0, 0), 1)]);
        editor.lay_along_edge(&library(), "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]);
        assert_eq!(editor.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines.len(), 2);
        editor.undo();
        assert_eq!(editor.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines.len(), 1);
        editor.redo();
        assert_eq!(editor.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines.len(), 2);
    }

    #[test]
    fn curved_chain_can_cross_a_tile_boundary() {
        let mut doc = flat_map(2);
        let size = crate::doc::tile_size();
        add_spline(&mut doc, (0, 0), 1, size - 25.0, 100.0, 90.0, 25.0, 0, 2);
        add_spline(&mut doc, (1, 0), 2, 0.0, 100.0, 90.0, 25.0, 1, 0);
        doc.tiles.get_mut(&(1, 0)).unwrap().tile.splines[0].radius = -80.0;
        let made = place(&mut doc, &library(), &[((0, 0), 1), ((1, 0), 2)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).unwrap();
        assert_eq!(made.len(), 2);
        let a = SplineCurve::from_map(doc.spline(made[0].0, made[0].1).unwrap(), tile_origin(made[0].0));
        let b = SplineCurve::from_map(doc.spline(made[1].0, made[1].1).unwrap(), tile_origin(made[1].0));
        assert!((a.end_point() - b.point_at(0.0)).length() < 1e-6);
    }

    #[test]
    fn disconnected_splines_are_placed_as_independent_chains() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 80.0, 100.0, 0.0, 30.0, 0, 0);
        add_spline(&mut doc, (0, 0), 2, 150.0, 100.0, 0.0, 30.0, 0, 0);
        let made = place(&mut doc, &library(), &[((0, 0), 1), ((0, 0), 2)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).unwrap();
        assert_eq!(made.len(), 2);
        for (key, id) in made {
            let s = doc.spline(key, id).unwrap();
            assert_eq!((s.prev_id, s.next_id), (0, 0));
        }
    }

    #[test]
    fn changing_source_width_without_a_valid_seam_is_atomic() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 2);
        add_spline(&mut doc, (0, 0), 2, 100.0, 130.0, 0.0, 30.0, 1, 0);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[1].file = "Splines\\wide.sli".into();
        let mut lib = library();
        let mut wide = lib.assets[0].clone();
        wide.rel = "Splines\\wide.sli".into();
        wide.profile_extent = Some((-5.0, 8.0));
        lib.assets.push(wide);
        lib.reindex_for_tests();
        let before = doc.tiles[&(0, 0)].tile.splines.len();
        assert!(place(&mut doc, &lib, &[((0, 0), 1), ((0, 0), 2)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).is_err());
        assert_eq!(doc.tiles[&(0, 0)].tile.splines.len(), before);
    }

    #[test]
    fn both_bend_directions_keep_their_arc_centres() {
        for radius in [-60.0, 60.0] {
            let mut doc = flat_map(1);
            add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 0);
            doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[0].radius = radius;
            let made = place(&mut doc, &library(), &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).unwrap();
            let s = doc.spline(made[0].0, made[0].1).unwrap();
            assert!((s.radius - (radius - 5.0)).abs() < 1e-6);
        }
    }

    #[test]
    fn closed_spline_loop_keeps_its_connection() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, std::f64::consts::TAU * 50.0, 1, 1);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[0].radius = 50.0;
        let made = place(&mut doc, &library(), &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).unwrap();
        let result = doc.spline(made[0].0, made[0].1).unwrap();
        assert_eq!((result.prev_id, result.next_id), (result.id, result.id));
    }

    #[test]
    fn mirrored_asymmetric_source_and_reversed_slope_use_actual_geometry() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 100.0, 0.0, 30.0, 0, 0);
        let s = &mut doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[0];
        s.mirror = true;
        s.grad_start = 2.0;
        s.grad_end = 4.0;
        s.is_h = true;
        s.delta_h = Some(1.0);
        let mut lib = library();
        lib.assets[0].profile_extent = Some((-2.0, 5.0));
        let made = place(&mut doc, &lib, &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:true,mirror:false}]).unwrap();
        let result = doc.spline(made[0].0, made[0].1).unwrap();
        assert!((result.pos[0] - 105.0).abs() < 1e-6);
        assert_eq!((result.grad_start, result.grad_end, result.delta_h), (-4.0, -2.0, Some(-1.0)));
        assert!((result.pos[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_short_excursion_into_a_missing_tile_is_rejected_atomically() {
        let mut doc = flat_map(1);
        add_spline(&mut doc, (0, 0), 1, 100.0, 44.99, 0.0, std::f64::consts::TAU * 50.0, 0, 0);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.splines[0].radius = 50.0;
        let before = doc.tiles[&(0, 0)].tile.splines.len();
        assert!(place(&mut doc, &library(), &[((0, 0), 1)], "Splines\\edge.sli", 0.0, &[SideOptions {right:true,reverse:false,mirror:false}]).is_err());
        assert_eq!(doc.tiles[&(0, 0)].tile.splines.len(), before);
    }
}
