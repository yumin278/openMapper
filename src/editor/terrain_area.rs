//! Exact terrain levelling inside a polygon, without brush falloff.

use super::*;
use std::collections::BTreeSet;

/// Even-odd containment, including vertices and edges.
fn contains(poly: &[DVec2], p: DVec2) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let ab = b - a;
        let len2 = ab.length_squared();
        if len2 > 0.0 {
            let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
            if (p - (a + ab * t)).length_squared() <= 1e-12 { return true; }
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            inside = !inside;
        }
    }
    inside
}

/// Refuse an empty or collapsed outline before changing anything.
fn valid_outline(poly: &[DVec2]) -> bool {
    if poly.len() < 3 || poly.iter().any(|p| !p.is_finite()) { return false; }
    let origin = poly[0];
    let area: f64 = (0..poly.len()).map(|i| {
        let a = poly[i] - origin;
        let b = poly[(i + 1) % poly.len()] - origin;
        a.x * b.y - a.y * b.x
    }).sum();
    area.abs() > 1e-6
}

impl Editor {
    pub fn area_flatten_active(&self) -> bool {
        self.tool == Tool::Terrain && self.terrain_mode == TerrainMode::Flatten && self.flatten_area
    }

    pub fn flatten_area_ready(&self) -> bool {
        self.area_flatten_active() && !self.terrain_x.picking_height
            && self.flatten_fixed.is_some_and(|h| h.is_finite())
            && self.flatten_area_pts.len() >= 3
    }

    pub(super) fn flatten_area_click(&mut self) {
        if !self.flatten_fixed.is_some_and(|h| h.is_finite()) {
            self.toast(tr("Pick a height", "Взять высоту"));
            return;
        }
        let Some(c) = self.cursor.filter(|c| c.is_finite()) else { return };
        if self.flatten_area_pts.len() >= 3 && (self.flatten_area_pts[0].truncate() - c.truncate()).length() < self.close_radius() {
            self.finish_flatten_area();
        } else if self.flatten_area_pts.last().is_none_or(|p| (p.truncate() - c.truncate()).length_squared() > 1e-12) {
            self.flatten_area_pts.push(c);
        }
    }

    /// Set each covered terrain sample to the same f32, including every owner of a shared edge.
    /// No road cap, brush strength, interpolation or epsilon on the height difference.
    /// Selection is previewed first; the entire edit is one history step.
    pub fn finish_flatten_area(&mut self) -> bool {
        if !self.flatten_area_ready() { return false; }
        let level = self.flatten_fixed.unwrap();
        let poly: Vec<DVec2> = self.flatten_area_pts.iter().map(|p| p.truncate()).collect();
        if !valid_outline(&poly) { return false; }
        let Some(doc) = self.doc.as_mut() else { return false };
        let lo = poly.iter().fold(DVec2::splat(f64::MAX), |a, p| a.min(*p));
        let hi = poly.iter().fold(DVec2::splat(f64::MIN), |a, p| a.max(*p));
        let n = (TERRAIN_SAMPLES - 1) as i64;
        let cell = tile_size() / n as f64;
        let (gx0, gy0) = ((lo.x / cell).floor() as i64, (lo.y / cell).floor() as i64);
        let (gx1, gy1) = ((hi.x / cell).ceil() as i64, (hi.y / cell).ceil() as i64);
        let mut changes = BTreeSet::new();
        // Only visit existing tiles. Check each tile's own height, not merely the first
        // owner of a boundary sample: imported neighbouring edges may already disagree.
        for (&(tx, ty), tile) in &doc.tiles {
            let (ox, oy) = (i64::from(tx) * n, i64::from(ty) * n);
            for gy in gy0.max(oy)..=gy1.min(oy + n) {
                for gx in gx0.max(ox)..=gx1.min(ox + n) {
                    let p = DVec2::new(gx as f64 * cell, gy as f64 * cell);
                    if tile.terrain.height_at((gx - ox) as usize, (gy - oy) as usize).to_bits() != level.to_bits()
                        && contains(&poly, p)
                    {
                        changes.insert((gx, gy));
                    }
                }
            }
        }
        if !changes.is_empty() {
            self.history.begin(tr("Flatten", "Выровнять"));
            for (gx, gy) in changes {
                set_world_sample(doc, &mut self.history, gx, gy, n, level);
            }
            self.history.commit();
        }
        self.flatten_area_pts.clear();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::tests::flat_map;

    fn outline(ed: &mut Editor, pts: &[(f64, f64)]) {
        ed.flatten_area_pts = pts.iter().map(|&(x, y)| DVec3::new(x, y, 0.0)).collect();
    }

    fn editor() -> Editor {
        let mut ed = Editor::default();
        ed.open(flat_map(2));
        ed.set_tool(Tool::Terrain);
        ed.terrain_mode = TerrainMode::Flatten;
        ed.flatten_area = true;
        ed
    }

    #[test]
    fn area_flatten_sets_exact_height_at_shared_edges_and_undoes() {
        let mut ed = editor();
        let n = TERRAIN_SAMPLES - 1;
        let cell = tile_size() / n as f64;
        let level = 17.725f32;
        ed.flatten_fixed = Some(level);
        ed.brush_strength = 0.0;
        ed.keep_ground_under_roads = true;
        // One owner of the seam is already correct, the other is not.
        let d = ed.doc.as_mut().unwrap();
        d.tiles.get_mut(&(1, 0)).unwrap().terrain.heights[10 * TERRAIN_SAMPLES] = level;
        d.tiles.get_mut(&(0, 0)).unwrap().terrain.heights[10 * TERRAIN_SAMPLES + n] = 2.0;
        outline(&mut ed, &[(tile_size() - 2.0 * cell, 8.0 * cell), (tile_size() + 2.0 * cell, 8.0 * cell),
            (tile_size() + 2.0 * cell, 12.0 * cell), (tile_size() - 2.0 * cell, 12.0 * cell)]);
        assert!(ed.finish_flatten_area());
        assert!(ed.flatten_area_pts.is_empty());
        assert_eq!(ed.history.steps().0.len(), 1);
        let d = ed.doc.as_ref().unwrap();
        for j in 8..=12 {
            for i in n-2..=n { assert_eq!(d.tiles[&(0, 0)].terrain.height_at(i, j).to_bits(), level.to_bits()); }
            for i in 0..=2 { assert_eq!(d.tiles[&(1, 0)].terrain.height_at(i, j).to_bits(), level.to_bits()); }
        }
        assert_eq!(d.tiles[&(0, 0)].terrain.height_at(n-3, 10), 0.0);
        assert_eq!(d.tiles[&(1, 0)].terrain.height_at(3, 10), 0.0);
        ed.undo();
        let d = ed.doc.as_ref().unwrap();
        assert_eq!(d.tiles[&(0, 0)].terrain.height_at(n, 10), 2.0);
        assert_eq!(d.tiles[&(1, 0)].terrain.height_at(0, 10), level);
        ed.redo();
        assert_eq!(ed.doc.as_ref().unwrap().tiles[&(0, 0)].terrain.height_at(n, 10), level);
    }

    #[test]
    fn concave_area_changes_only_covered_samples_and_rejects_invalid_selection() {
        let mut ed = editor();
        let c = tile_size() / (TERRAIN_SAMPLES - 1) as f64;
        let pts = [(2.0*c,2.0*c),(8.0*c,2.0*c),(8.0*c,4.0*c),(4.0*c,4.0*c),(4.0*c,8.0*c),(2.0*c,8.0*c)];
        outline(&mut ed, &pts);
        assert!(!ed.finish_flatten_area()); // no height
        assert!(!ed.history.can_undo());
        ed.flatten_fixed = Some(3.0);
        ed.terrain_x.picking_height = true;
        assert!(!ed.finish_flatten_area());
        ed.terrain_x.picking_height = false;
        assert!(ed.finish_flatten_area());
        let d = ed.doc.as_ref().unwrap();
        let t = &d.tiles[&(0, 0)].terrain;
        assert_eq!(t.height_at(3, 7), 3.0);
        assert_eq!(t.height_at(7, 3), 3.0);
        assert_eq!(t.height_at(4, 4), 3.0);
        assert_eq!(t.height_at(7, 7), 0.0);
        assert_eq!(t.height_at(1, 2), 0.0);
        outline(&mut ed, &[(c,c),(2.0*c,2.0*c),(3.0*c,3.0*c)]);
        assert!(!ed.finish_flatten_area());
        assert_eq!(ed.history.steps().0.len(), 1);
        ed.cancel();
        assert!(ed.flatten_area_pts.is_empty());
    }

    #[test]
    fn area_flatten_clicks_do_not_start_a_brush_and_cancel_is_non_destructive() {
        let mut ed = editor();
        let lib = Library::default();
        let mut assets = Assets::new(std::env::temp_dir().join("openmapper-no-omsi"), std::env::temp_dir().join("openmapper-no-content"));
        ed.terrain_x.picking_height = true;
        ed.cursor = Some(DVec3::new(50.0, 50.0, 12.5));
        ed.left_press(&mut assets, &lib, false);
        assert_eq!(ed.flatten_fixed, Some(12.5));
        assert!(!ed.terrain_x.picking_height);
        assert!(ed.flatten_area_pts.is_empty());
        for (x,y) in [(20.0,20.0),(80.0,20.0),(80.0,80.0)] {
            ed.cursor = Some(DVec3::new(x,y,0.0));
            ed.left_press(&mut assets, &lib, false);
            assert!(ed.drag == Drag::None);
        }
        assert!(!ed.history.can_undo());
        assert_eq!(ed.flatten_area_pts.len(),3);
        ed.right_click();
        assert_eq!(ed.flatten_area_pts.len(),2);
        ed.cancel();
        assert!(ed.flatten_area_pts.is_empty());
        assert!(!ed.history.can_undo());
    }
}
