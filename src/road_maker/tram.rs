//! Tram tracks: the rails of a strip, its kind 2 path, and the overhead wire file that goes
//! with them. The rails are `rail.sli`'s own (Jonpol; `rail_ks.sli` has the same rails) relative
//! to its track path, and the wire is `Oberleitung 4,80 SO (5,25)` as it hangs on `rail.sli`, so
//! road types, plain `rail.sli` pieces and each other's paths meet rail head to rail head and
//! wire to wire.

use super::*;

/// A rail of `rail.sli` relative to its track path: (dx, dy, u). The rail head lies 1 cm above it.
pub(super) const LEFT_RAIL: [(f32, f32, f32); 12] = [
    (-0.815, -0.144, 1.0), (-0.762, -0.130, 0.85), (-0.762, -0.046, 0.7), (-0.788, -0.032, 0.6),
    (-0.788, 0.001, 0.55), (-0.779, 0.010, 0.525), (-0.727, 0.010, 0.5), (-0.718, 0.001, 0.45),
    (-0.718, -0.032, 0.4), (-0.744, -0.046, 0.3), (-0.744, -0.130, 0.15), (-0.69, -0.144, 0.0),
];
pub(super) const RIGHT_RAIL: [(f32, f32, f32); 12] = [
    (0.69, -0.144, 0.0), (0.744, -0.130, 0.15), (0.744, -0.046, 0.3), (0.718, -0.032, 0.4),
    (0.718, 0.001, 0.45), (0.727, 0.010, 0.5), (0.779, 0.010, 0.525), (0.788, 0.001, 0.55),
    (0.788, -0.032, 0.6), (0.762, -0.046, 0.7), (0.762, -0.130, 0.85), (0.815, -0.144, 1.0),
];
pub(super) const RAIL_V: f32 = 1.5;

/// The contact wire of `Oberleitung 4,80 SO (5,25)` laid on `rail.sli`, from the track path:
/// the wire is 5.25 to 5.29 above the spline and ±0.02 across, its pantograph strip at 5.25 and
/// ±1.0 across; `rail.sli`'s path lies 0.216 above the spline.
pub(super) const WIRE_BOTTOM: f32 = 5.034;
pub(super) const WIRE_TOP: f32 = 5.074;
pub(super) const WIRE_HALF: f32 = 0.02;
pub(super) const PICKUP_HALF: f32 = 1.0;

/// Each track left to right: the path's x (layout) and height, and the track.
pub(super) fn tracks<'a>(spec: &RoadSpec, strips: &'a [Strip], positions: &[(f32, f32)]) -> Vec<(f32, f32, &'a Track)> {
    let centre = structures::midpoint(positions);
    strips.iter().zip(positions).filter_map(|(strip, &bounds)| {
        let (x, z) = strip.track_origin(bounds, spec.kerb, centre)?;
        Some((x, z, strip.track()?))
    }).collect()
}

impl RoadSpec {
    pub(crate) fn has_track(&self) -> bool {
        self.strips.iter().any(|s| s.track().is_some())
    }

    /// The overhead wire's `.sli`: always written beside a road type that has a track.
    pub(crate) fn wire_sli(&self) -> Option<String> {
        if !self.has_track() {
            return None;
        }
        let strips = &self.strips;
        let positions = strips::positions(strips);
        let name = |tex: &Path| tex.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let mut text = format!(
            "File created with openMapper\n\n[friendlyname]\n{} wire\n\n[texture]\n{}\n\n[texture]\n{}\n[matl_alpha]\n1\n\n",
            self.name.trim(),
            name(&self.wire_tex),
            name(&self.wire_pickup_tex)
        );
        let (b, t, w, p) = (WIRE_BOTTOM, WIRE_TOP, WIRE_HALF, PICKUP_HALF);
        for (x, z, _) in tracks(self, strips, &positions) {
            // (the wire runs round so that each face looks outward; the strip from right to
            // left looks down, toward the pantograph)
            let wire = [(w, b, 0.0), (-w, b, 0.25), (-w, t, 0.5), (w, t, 0.75), (w, b, 1.0)];
            let strip = [(p, b, 0.0), (-p, b, 1.0)];
            for (index, points) in [(0, &wire[..]), (1, &strip[..])] {
                let _ = write!(text, "[profile]\n{index}\n\n");
                for &(dx, dy, u) in points {
                    let _ = write!(text, "[profilepnt]\n{}\n{}\n{}\n1\n\n", num(self.output_x(x + dx)), num(z + dy), num(u));
                }
            }
        }
        Some(text)
    }

    pub(super) fn tram_warnings(&self, out: &mut Vec<String>) {
        use crate::i18n::tr;
        if !self.has_track() {
            return;
        }
        if self.wire_tex.as_os_str().is_empty() {
            out.push(tr("The matching overhead wire has no texture", "У контактного провода нет текстуры").into());
        }
        if self.wire_pickup_tex.as_os_str().is_empty() {
            out.push(tr("The overhead wire's pantograph strip has no texture", "У полосы токоприёмника нет текстуры").into());
        }
        let Some(shell) = self.tunnel.as_ref().filter(|shell| shell.mode == TunnelMode::Full) else { return };
        let positions = strips::positions(&self.strips);
        let centre = structures::midpoint(&positions);
        let (mut ceiling, mut lamp) = (None::<f32>, false);
        for (x, z, _) in tracks(self, &self.strips, &positions) {
            let top = z + WIRE_TOP;
            if shell.ceiling < top - 1e-4 {
                ceiling = Some(ceiling.map_or(top, |h| h.max(top)));
            }
            if let Some(l) = shell.lamp {
                if (x - centre).abs() < PICKUP_HALF + l.width / 2.0 && shell.ceiling - l.drop < top {
                    lamp = true;
                }
            }
        }
        if let Some(top) = ceiling {
            out.push(tr("The overhead wire is above the tunnel ceiling: raise it to at least {:.3}",
                "Контактный провод выше потолка тоннеля: поднимите потолок минимум до {:.3}").replace("{:.3}", &format!("{top:.3}")));
        }
        if lamp {
            out.push(tr("The tunnel lamp hangs into the overhead wire above a track", "Светильник тоннеля заходит в контактный провод над путём").into());
        }
    }
}
