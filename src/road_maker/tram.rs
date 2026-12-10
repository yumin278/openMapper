//! Tram tracks: the rails of a strip, its kind 2 path, and the overhead wire file that goes
//! with them. All of it is `rail_ks.sli`'s own geometry relative to its track path, so road
//! types, plain `rail_ks` pieces and each other's paths meet rail head to rail head.

use super::*;

/// A rail's points relative to the track path: (dx, dy, u). The rail head lies 1 cm above it.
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

/// The contact wire and the catenary, each a closed 2 cm square: (dx, dy) from the path.
pub(super) const WIRE_FRAMES: [[(f32, f32); 5]; 2] = [
    [(0.01, 6.500), (-0.01, 6.500), (-0.01, 6.520), (0.01, 6.520), (0.01, 6.500)],
    [(0.01, 8.500), (-0.01, 8.500), (-0.01, 8.520), (0.01, 8.520), (0.01, 8.500)],
];

/// Matching overhead wire of a road type: its own texture, nothing else.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catenary {
    pub tex: PathBuf,
}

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

    /// The overhead wire's `.sli`, when the road type asks for one and has a track.
    pub(crate) fn wire_sli(&self) -> Option<String> {
        let catenary = self.catenary.as_ref().filter(|_| self.has_track())?;
        let strips = &self.strips;
        let positions = strips::positions(strips);
        let tex = catenary.tex.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let mut text = format!("File created with openMapper\n\n[friendlyname]\n{} wire\n\n[texture]\n{tex}\n\n", self.name.trim());
        for (x, z, _) in tracks(self, strips, &positions) {
            for frame in WIRE_FRAMES {
                text.push_str("[profile]\n0\n\n");
                for (dx, dy) in frame {
                    let _ = write!(text, "[profilepnt]\n{}\n{}\n1\n1\n\n", num(self.output_x(x + dx)), num(z + dy));
                }
            }
        }
        Some(text)
    }

    pub(super) fn tram_warnings(&self, out: &mut Vec<String>) {
        use crate::i18n::tr;
        let Some(c) = &self.catenary else { return };
        if c.tex.as_os_str().is_empty() {
            out.push(tr("The matching overhead wire has no texture", "У контактного провода нет текстуры").into());
        }
        if !self.has_track() {
            out.push(tr("No strip has a tram track: the matching overhead wire is not rewritten, an old one stays",
                "Ни у одной полосы нет пути трамвая: контактный провод не перезаписывается, старый файл остаётся").into());
        }
    }
}
