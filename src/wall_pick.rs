//! The status bar's pick mode switch (wall mode / paving mode): whether a spline drawn more than half a metre up from its
//! line counts as a wall, or as a road one can click on, snap to and shape the ground under.
//!
//! On (the default, as openMapper has always done it): such a spline is a wall, a fence or a
//! hedge. A click meets it as the face standing on its line, and road ends, the Surface
//! snap, the heights a road is laid at over it and ground shaping pass it by.
//!
//! Off: it is a road. A bridge made with the road maker has a 1.1 m railing, so its drawn
//! top is the railing's and it was a wall; its `[heightprofile]` says where a car drives.
//! The lowest stretch of the height profile is the surface (the roadway, not the footways
//! or the railing beside it); with no height profile, the drawn top as before.
//!
//! With the switch on nothing is added to a mouse move. Off, a spline that stands has its
//! few height profile entries read (fewer than the profile points `surface_span` already
//! reads for every spline), and is then met as one ribbon, as any road is.

use omsi_scenery::Spline;

use crate::assets::SplineModel;

/// Drawn higher than this above its line (m), a spline stands up from it: a wall.
pub const STANDING_TOP: f32 = 0.5;

/// Height profile entries within this of the lowest one are the same level (m).
const LEVEL: f32 = 0.01;

/// The lowest stretch of a spline's `[heightprofile]`: from `x0` to `x1` across (m to the
/// right of the line, not mirrored) at height `z`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckSpan {
    pub x0: f32,
    pub x1: f32,
    pub z: f32,
}

/// The lowest stretch of the height profile: `z` is the lowest height any entry reaches;
/// the stretch runs from the leftmost to the rightmost end of the entries that lie flat at
/// that height (both ends within `LEVEL` of it). When the lowest entry slopes (none lies
/// flat there), the entries that reach the lowest height. No height profile: none.
pub fn deck_span(def: &Spline) -> Option<DeckSpan> {
    let ok = |p: &&omsi_scenery::sli::HeightProfile| [p.x0, p.x1, p.z0, p.z1].iter().all(|v| v.is_finite());
    let z = def.height_profiles.iter().filter(ok).map(|p| p.z0.min(p.z1)).fold(f32::INFINITY, f32::min);
    if !z.is_finite() {
        return None;
    }
    // (no list made: this is read as the mouse moves, with the switch off)
    let any_flat = def.height_profiles.iter().filter(ok).any(|p| p.z0.max(p.z1) <= z + LEVEL);
    let at = |p: &&omsi_scenery::sli::HeightProfile| if any_flat { p.z0.max(p.z1) <= z + LEVEL } else { p.z0.min(p.z1) <= z + LEVEL };
    let x0 = def.height_profiles.iter().filter(ok).filter(at).map(|p| p.x0.min(p.x1)).fold(f32::INFINITY, f32::min);
    let x1 = def.height_profiles.iter().filter(ok).filter(at).map(|p| p.x0.max(p.x1)).fold(f32::NEG_INFINITY, f32::max);
    Some(DeckSpan { x0, x1, z })
}

/// The height of the `[heightprofile]` at `x` m right of the line: the highest entry over it
/// (as `profile_top` reads the drawn profile), or none where no entry is.
pub fn height_profile_at(def: &Spline, x: f64) -> Option<f64> {
    let mut top: Option<f64> = None;
    for p in &def.height_profiles {
        let (ax, bx) = (p.x0 as f64, p.x1 as f64);
        let (l, r) = (ax.min(bx), ax.max(bx));
        if !(l.is_finite() && r.is_finite() && p.z0.is_finite() && p.z1.is_finite()) || x < l - 1e-6 || x > r + 1e-6 {
            continue;
        }
        let z = if r - l < 1e-6 { (p.z0 as f64).max(p.z1 as f64) } else { p.z0 as f64 + (p.z1 as f64 - p.z0 as f64) * (x - ax) / (bx - ax) };
        top = Some(top.map_or(z, |v: f64| v.max(z)));
    }
    top
}

impl SplineModel {
    /// Whether the spline is met as a wall: drawn higher than `STANDING_TOP`, in wall mode
    /// (`walls` on).
    pub fn stands(&self, walls: bool) -> bool {
        walls && self.top() > STANDING_TOP
    }

    /// `surface_span` with the pick mode switch: on, the same; off, a spline that would stand is
    /// a road at the lowest stretch of its height profile (`deck_span`), or at its drawn top
    /// when it has none. `(x0, x1, height, standing)`, not mirrored.
    pub fn pick_span(&self, walls: bool) -> (f32, f32, f32, bool) {
        let span = self.surface_span();
        if walls || !span.3 {
            return span;
        }
        match deck_span(&self.def) {
            Some(d) => (d.x0, d.x1, d.z, false),
            None => {
                // (as `surface_span` widens a road too thin to click)
                let (mut x0, mut x1) = (span.0, span.1);
                if x1 - x0 < 0.2 {
                    let mid = (x0 + x1) * 0.5;
                    x0 = mid - 0.1;
                    x1 = mid + 0.1;
                }
                (x0, x1, span.2, false)
            }
        }
    }
}

#[cfg(test)]
#[path = "wall_pick_tests.rs"]
pub(crate) mod tests;
