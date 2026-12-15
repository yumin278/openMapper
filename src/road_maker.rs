//! Road types written from a few numbers, and how junctions treat each road type.
//!
//! A street of the street model (`street_model::road_spec`) and a road type asked for over
//! MCP (`road_type`) are written as an ordinary OMSI 2 spline (`.sli`) into
//! `Splines\openMapper\<name>.sli` of the content folder, laid out as the stock roads are:
//! a roadway of lanes (one texture across it), a kerb and a footway each side, height
//! profiles for the ground and the wheels, and a `[path]` for every lane and footway. The
//! textures it names are copied beside it (with their `.cfg` / `.surf` sidecars), so it
//! works on any machine the map goes to.
//!
//! Junction styles (`openMapper\road_styles.json` of the content folder) say, per road
//! type, how large its junctions' corners are and whether they get lights and zebra
//! crossings by themselves; the same file keeps each road type's traffic rules (see
//! [`crate::road_rules`]) and the rows of objects its roads are built with (see
//! [`crate::road_type_rows`]).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
mod strips;
mod migration;
mod free_layout;
mod structures;
pub(crate) mod tram;
#[cfg(test)]
mod tram_tests;
#[cfg(test)]
mod trolley_wire_tests;
mod naming;
#[cfg(test)]
mod naming_tests;
mod season_textures;
#[cfg(test)]
mod bridge_tunnel_reference;
#[cfg(test)]
mod bridge_tunnel_tests;
pub(crate) mod sli_import;
mod filename;
#[cfg(test)]
mod x_offset_tests;
#[cfg(test)]
mod texture_tests;
pub use filename::MakerTarget;
pub mod bus_rules;
pub use strips::{BarrierKind, Direction, Strip, StripUv, Track};
pub use structures::{AirPath, Deck, Lamp, TunnelMode, TunnelShell};
#[cfg(test)]
#[allow(dead_code)]
mod legacy_reference;

/// How a painted line along the road looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkStyle {
    Solid,
    Dashed,
    /// Two solid lines side by side (no overtaking).
    Double,
    /// A solid line with a dashed one beside it (overtaking from the dashed side).
    SolidDashed,
}

/// One painted line along the roadway: where, how it looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marking {
    /// Across the roadway from its middle (m, right of the road's way positive).
    pub x: f32,
    pub style: MarkStyle,
    pub color: [u8; 3],
    /// The line's width (m); a double line's lines are this wide each.
    pub width: f32,
    /// A dashed line's dash and the gap after it (m).
    pub dash: f32,
    pub gap: f32,
    /// Clear space between two strokes; older roads use 0.10 m.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f32>,
}

pub const WHITE: [u8; 3] = [235, 235, 230];
pub const YELLOW: [u8; 3] = [232, 190, 60];

/// The road surface's height (m); strips stand at or above it.
pub const ROAD_H: f32 = 0.10;

/// The stock plain asphalt every new road starts with (found in the installation or the
/// content folder). Nothing here paints its own lane lines, so markings the maker paints
/// stay the only ones.
pub const DEFAULT_ROADWAY_TEX: &str = "str_asphdrk.bmp";

/// Whether `path`'s file name is exactly `name`, ignoring case only.
fn named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name))
}

/// The first picture in `textures` named exactly `name` (case-insensitive).
pub fn find_named_texture(textures: &[PathBuf], name: &str) -> Option<PathBuf> {
    textures.iter().find(|path| named(path, name)).cloned()
}

/// The first file named exactly `name` (case-insensitive) in one of `dirs`, in their order.
pub(crate) fn find_named_texture_in_dirs(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && named(&path, name) { return Some(path); }
        }
    }
    None
}

/// The stock asphalt among the pictures the maker offers, if there is one.
pub fn default_roadway_texture(textures: &[PathBuf]) -> Option<PathBuf> {
    find_named_texture(textures, DEFAULT_ROADWAY_TEX)
}

impl Default for Marking {
    fn default() -> Self {
        Marking { x: 0.0, style: MarkStyle::Solid, color: WHITE, width: 0.12, dash: 3.0, gap: 6.0, spacing: None }
    }
}

#[test]
fn double_marking_spacing_round_trips_and_defaults_for_old_roads() {
    let mut m: Marking = serde_json::from_str(r#"{"width":0.15}"#).unwrap();
    m.style = MarkStyle::Double;
    assert_eq!(m.lines_at(), vec![(-0.125, false), (0.125, false)]);
    assert!(!serde_json::to_string(&m).unwrap().contains("spacing"));
    m.spacing = Some(0.15);
    let saved: Marking = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
    assert_eq!(saved.lines_at(), vec![(-0.15, false), (0.15, false)]);
}

impl Marking {
    /// The lines it is made of: across position, and whether dashed.
    pub fn lines_at(&self) -> Vec<(f32, bool)> {
        let off = (self.spacing.unwrap_or(0.1) + self.width) / 2.0;
        match self.style {
            MarkStyle::Solid => vec![(self.x, false)],
            MarkStyle::Dashed => vec![(self.x, true)],
            MarkStyle::Double => vec![(self.x - off, false), (self.x + off, false)],
            MarkStyle::SolidDashed => vec![(self.x - off, false), (self.x + off, true)],
        }
    }
}

/// What is drawn on the roadway by hand: a transparent picture laid over the roadway texture
/// (`HAND_W` across, `HAND_H` along `mark_period` metres), drawn in metres and wrapping where
/// the texture repeats so a stroke leaving at one end comes in at the other.
#[derive(Debug, Clone, PartialEq)]
pub struct Hand {
    pub img: image::RgbaImage,
}

pub const HAND_W: u32 = 1024;
pub const HAND_H: u32 = 512;

impl Default for Hand {
    fn default() -> Self {
        Hand { img: image::RgbaImage::new(HAND_W, HAND_H) }
    }
}

impl Hand {
    pub fn is_empty(&self) -> bool {
        self.img.pixels().all(|p| p.0[3] == 0)
    }

    /// Lay `color` over the pixels `cover(x_m, y_m)` says (0..1) within a box, wrapped along.
    fn paint(&mut self, cw: f32, len: f32, lo: (f32, f32), hi: (f32, f32), color: [u8; 3], erase: bool, cover: &dyn Fn(f32, f32) -> f32) {
        let (kx, ky) = (HAND_W as f32 / cw, HAND_H as f32 / len);
        let x0 = ((lo.0 * kx).floor() as i64).max(0);
        let x1 = ((hi.0 * kx).ceil() as i64).min(HAND_W as i64 - 1);
        let y0 = (lo.1 * ky).floor() as i64;
        let y1 = (hi.1 * ky).ceil() as i64;
        for py in y0..=y1 {
            let row = py.rem_euclid(HAND_H as i64) as u32;
            for px in x0..=x1 {
                let (mx, my) = ((px as f32 + 0.5) / kx, (py as f32 + 0.5) / ky);
                let c = cover(mx, my).clamp(0.0, 1.0);
                if c <= 0.0 {
                    continue;
                }
                let p = self.img.get_pixel_mut(px as u32, row);
                let a = p.0[3] as f32 / 255.0;
                if erase {
                    p.0[3] = (a * (1.0 - c) * 255.0).round() as u8;
                } else {
                    let out = c + a * (1.0 - c);
                    for k in 0..3 {
                        p.0[k] = ((color[k] as f32 * c + p.0[k] as f32 * a * (1.0 - c)) / out.max(1e-6)).round() as u8;
                    }
                    p.0[3] = (out * 255.0).round() as u8;
                }
            }
        }
    }

    /// A line from `a` to `b` (m across from the left edge, m along), `r` m each side of it,
    /// with round ends and soft edges.
    pub fn stroke(&mut self, cw: f32, len: f32, a: (f32, f32), b: (f32, f32), r: f32, color: [u8; 3], erase: bool) {
        let soft = (cw / HAND_W as f32).max(len / HAND_H as f32);
        let (ab, l2) = ((b.0 - a.0, b.1 - a.1), ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).max(1e-9));
        let dist = move |x: f32, y: f32| {
            let t = (((x - a.0) * ab.0 + (y - a.1) * ab.1) / l2).clamp(0.0, 1.0);
            ((x - (a.0 + ab.0 * t)).powi(2) + (y - (a.1 + ab.1 * t)).powi(2)).sqrt()
        };
        let cover = move |x: f32, y: f32| (r - dist(x, y)) / soft + 0.5;
        let (lo, hi) = ((a.0.min(b.0) - r - soft, a.1.min(b.1) - r - soft), (a.0.max(b.0) + r + soft, a.1.max(b.1) + r + soft));
        // (the stroke and its copies a texture length either way: what runs off one end comes in at the other)
        self.paint(cw, len, lo, hi, color, erase, &|x, y| cover(x, y).max(cover(x, y + len)).max(cover(x, y - len)));
    }

    /// The polygon `pts` filled.
    pub fn fill(&mut self, cw: f32, len: f32, pts: &[(f32, f32)], color: [u8; 3], erase: bool) {
        if pts.len() < 3 {
            return;
        }
        let inside = |x: f32, y: f32| {
            let mut on = false;
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    on = !on;
                }
            }
            on
        };
        let (kx, ky) = (HAND_W as f32 / cw, HAND_H as f32 / len);
        let (hx, hy) = (0.25 / kx, 0.25 / ky);
        let cover = |x: f32, y: f32| {
            let mut n = 0;
            for (dx, dy) in [(-hx, -hy), (hx, -hy), (-hx, hy), (hx, hy)] {
                if inside(x + dx, y + dy) || inside(x + dx, y + dy + len) || inside(x + dx, y + dy - len) {
                    n += 1;
                }
            }
            n as f32 / 4.0
        };
        let lo = pts.iter().fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
        let hi = pts.iter().fold((f32::MIN, f32::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
        self.paint(cw, len, (lo.0 - 0.05, lo.1 - 0.05), (hi.0 + 0.05, hi.1 + 0.05), color, erase, &cover);
    }

    /// The drawing laid over `base` (same size).
    pub fn over(&self, base: &mut image::RgbaImage) {
        for (b, h) in base.pixels_mut().zip(self.img.pixels()) {
            let a = h.0[3] as f32 / 255.0 * 0.97;
            if a > 0.0 {
                for k in 0..3 {
                    b.0[k] = (b.0[k] as f32 + (h.0[k] as f32 - b.0[k] as f32) * a) as u8;
                }
            }
        }
    }
}

/// An arrow of the road marking's kind, pointing along (+y) from `at`: a shaft and a head, 3 m
/// long; `back` turns it round.
pub fn arrow_polygon(at: (f32, f32), back: bool) -> Vec<(f32, f32)> {
    let s = if back { -1.0 } else { 1.0 };
    [(-0.15, -1.5), (0.15, -1.5), (0.15, 0.3), (0.55, 0.3), (0.0, 1.5), (-0.55, 0.3), (-0.15, 0.3)].iter().map(|&(x, y)| (at.0 + x, at.1 + s * y)).collect()
}

/// One collision height range of an imported road, in the cross section's own coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeightSpan {
    pub x0: f32,
    pub x1: f32,
    pub z: f32,
}

impl HeightSpan {
    fn is_usable(&self) -> bool {
        self.x0.is_finite() && self.x1.is_finite() && self.z.is_finite() && self.x1 > self.x0
    }
}


#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoadSpec {
    /// Imported cross sections stay in strip mode even when simple controls could represent them.
    #[serde(skip_serializing_if = "is_false")]
    pub imported_sli: bool,
    /// Translation of the emitted cross section relative to the spline's local origin.
    #[serde(skip_serializing_if = "zero_offset")]
    pub x_offset: f32,
    /// Source SLI's coordinate of the centre of the imported cross section.
    #[serde(skip_serializing_if = "zero_offset")]
    pub source_x_origin: f32,
    /// The imported spline's own collision heights, in cross section coordinates. They may
    /// differ from the visible surface: an asphalt shoulder can lie under a raised kerb.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_height_profile: Vec<HeightSpan>,
    /// Canonical cross section, in physical left-to-right order.
    pub strips: Vec<Strip>,
    /// Physical strip indices of bicycle-only Lane blocks; their kind-0 path is 0.5 m wide.
    /// Kept separately from surface widths for backward compatibility with existing strip JSON.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bicycle_strips: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<Deck>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel: Option<TunnelShell>,
    /// Texture of the contact wire itself, in the overhead wire file (`<name>_wire.sli`) written
    /// beside a road type that has a tram track. Whether the wire is laid is decided on the map
    /// (Overhead wire).
    #[serde(default, skip_serializing_if = "wire_tex_is_empty")]
    pub wire_tex: PathBuf,
    /// Texture of the overhead wire file's pantograph strip (drawn with `[matl_alpha] 1`).
    #[serde(default, skip_serializing_if = "wire_tex_is_empty")]
    pub wire_pickup_tex: PathBuf,
    #[serde(default, skip_serializing_if = "is_false")]
    pub season_textures: bool,
    /// Derived at export; never trusted from an edited sidecar.
    pub bus_paths: Vec<usize>,
    pub bay_paths: Vec<usize>,
    /// Kept in advanced (strip) mode: saved in the road.json, so the road stays there and is
    /// always written from its strips, whatever the simple mode could show of it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub advanced: bool,
    #[serde(skip)]
    pub mode_error: Option<String>,
    /// None only while importing old parameters or initializing a new road.
    pub left_hand: Option<bool>,
    pub name: String,
    /// Lanes the way the road is drawn, and against it (0: one-way).
    pub lanes_fwd: u8,
    pub lanes_back: u8,
    pub lane_width: f32,
    /// A strip between the two ways (m, 0: none).
    pub median: f32,
    /// The strip stands as high as the footways, with a kerb along it (else it lies level with
    /// the roadway).
    pub median_raised: bool,
    /// Footway each side (m, 0: none) and the kerb's height. The footway on the right is the
    /// same unless `footway_right` says otherwise.
    pub footway: f32,
    pub footway_right: Option<f32>,
    pub kerb: f32,
    /// A bus pocket: a lane (m, 0: none) beside the roadway on the right, between it and the
    /// footway, for buses to stop in. A road type made with one is what the Roads tool's bus
    /// pocket tool lays where a bay is wanted.
    pub pocket: f32,
    /// Texture files (found in the installation or the content folder).
    pub roadway_tex: PathBuf,
    pub footway_tex: PathBuf,
    /// The right footway's own texture (grass, gravel); the left one's runs on if none. Used
    /// where the footways differ (`footway_right` set).
    pub footway_right_tex: PathBuf,
    /// The middle strip's own texture (grass, paving); the roadway's runs on under it if none.
    pub median_tex: PathBuf,
    /// The lines are painted by the maker (`markings`) onto the roadway texture, which should
    /// be plain asphalt, instead of being the ones the texture has.
    pub marked: bool,
    pub markings: Vec<Marking>,
    /// What is drawn over them by hand (kept beside the road as `<name>.marks.png`).
    #[serde(skip)]
    pub hand: Option<std::sync::Arc<Hand>>,
}

impl Default for RoadSpec {
    fn default() -> Self {
        RoadSpec { imported_sli: false, x_offset: 0.0, source_x_origin: 0.0, source_height_profile: Vec::new(), bay_paths: Vec::new(), bus_paths: Vec::new(), advanced: false, mode_error: None, strips: Vec::new(), bicycle_strips: Vec::new(), deck: None, tunnel: None, wire_tex: PathBuf::new(), wire_pickup_tex: PathBuf::new(), season_textures: false, left_hand: None, name: String::new(), lanes_fwd: 1, lanes_back: 1, lane_width: 3.5, median: 0.0, median_raised: false, footway: 3.0, footway_right: None, kerb: 0.15, pocket: 0.0, roadway_tex: PathBuf::new(), footway_tex: PathBuf::new(), footway_right_tex: PathBuf::new(), median_tex: PathBuf::new(), marked: false, markings: Vec::new(), hand: None }
    }
}

fn is_false(value: &bool) -> bool { !value }
fn wire_tex_is_empty(path: &PathBuf) -> bool { path.as_os_str().is_empty() }
fn zero_offset(value: &f32) -> bool { *value == 0.0 }

fn num(v: f32) -> String {
    format!("{v:.3}")
}

/// A ready-made start for the road maker: (name, what it is made of).
pub fn presets() -> Vec<(&'static str, RoadSpec)> {
    presets_with_roadway_texture(None)
}

/// The presets, each with `tex` as its roadway picture when one is offered. Every preset
/// starts with the stock asphalt; a road that already has a picture keeps it when a preset
/// is chosen in the maker.
pub fn presets_with_roadway_texture(tex: Option<&Path>) -> Vec<(&'static str, RoadSpec)> {
    use crate::i18n::tr;
    let base = RoadSpec { roadway_tex: tex.map(Path::to_path_buf).unwrap_or_default(), ..Default::default() };
    vec![
        (tr("Quiet street", "Тихая улица"), RoadSpec { lane_width: 3.0, footway: 2.0, ..base.clone() }),
        (tr("Street with a footway on one side", "Улица с тротуаром с одной стороны"), RoadSpec { lane_width: 3.0, footway: 0.0, footway_right: Some(2.0), ..base.clone() }),
        (tr("Main road", "Главная дорога"), RoadSpec { lanes_fwd: 2, lanes_back: 2, lane_width: 3.25, footway: 3.0, ..base.clone() }),
        (tr("Avenue with a green strip", "Проспект с газоном"), RoadSpec { lanes_fwd: 2, lanes_back: 2, lane_width: 3.25, median: 4.0, median_raised: true, footway: 3.5, ..base.clone() }),
        (tr("One-way street", "Улица с односторонним движением"), RoadSpec { lanes_fwd: 2, lanes_back: 0, lane_width: 3.0, footway: 2.5, ..base.clone() }),
        (tr("Street with a bus pocket", "Улица с автобусным карманом"), RoadSpec { lane_width: 3.0, footway: 2.5, pocket: 3.0, ..base.clone() }),
        (tr("Country road", "Просёлочная дорога"), RoadSpec { lane_width: 3.0, footway: 0.0, kerb: 0.0, ..base.clone() }),
        (tr("Service road", "Служебный проезд"), RoadSpec { lanes_fwd: 1, lanes_back: 0, lane_width: 3.5, footway: 0.0, kerb: 0.0, ..base }),
    ]
}

impl RoadSpec {
    const LEGACY_FIELDS: [&'static str; 9] = ["lanes_fwd", "lanes_back", "lane_width", "median", "median_raised", "footway", "footway_right", "pocket", "median_tex"];


    /// Only the old-parameter import boundary may synthesize strips.
    fn effective_strips(&self) -> std::borrow::Cow<'_, [Strip]> {
        if !self.advanced && self.left_hand.is_none() && self.strips.is_empty() {
            std::borrow::Cow::Owned(migration::from_legacy(self, false))
        } else { std::borrow::Cow::Borrowed(&self.strips) }
    }

    pub fn rebuild_strips(&mut self, left_hand: bool) {
        self.strips = migration::from_legacy(self, left_hand);
        self.left_hand = Some(left_hand);
    }

    pub fn normalised(&self, fallback: bool) -> Self {
        let mut s = self.clone();
        if !s.advanced && s.left_hand.is_none() && s.strips.is_empty() { s.rebuild_strips(fallback); }
        s.left_hand = Some(s.left_hand.unwrap_or(fallback));
        s.bus_paths = s.bus_path_indices();
        s.bay_paths = s.bay_path_indices();
        s
    }

    /// Materialize legacy controls from the canonical model for compatibility output.
    fn projection(&self) -> Self {
        let mut s = self.clone();
        let strips = self.effective_strips();
        s.strips = strips.to_vec();
        let left_dir = if self.left_hand.unwrap_or(false) { Direction::Fwd } else { Direction::Back };
        s.footway_right_tex.clear();
        s.lanes_back = 0;
        s.lanes_fwd = 0;
        s.median = 0.0;
        s.median_raised = false;
        s.median_tex.clear();
        s.pocket = 0.0;
        s.footway = 0.0;
        s.footway_right = Some(0.0);
        for (i, strip) in strips.iter().enumerate() {
            match strip {
                Strip::Lane { dir, width, .. } => {
                    if *dir == left_dir { s.lanes_back += 1; } else { s.lanes_fwd += 1; }
                    s.lane_width = *width;
                }
                Strip::Median { width, raised, tex, .. } => {
                    s.median += width;
                    s.median_raised = *raised;
                    s.median_tex = tex.clone();
                }
                Strip::Footway { width, tex, .. } => {
                    if i == 0 {
                        s.footway = *width;
                        if !tex.as_os_str().is_empty() { s.footway_tex = tex.clone(); }
                    } else {
                        s.footway_right = Some(*width);
                        s.footway_right_tex = tex.clone();
                    }
                }
                Strip::BusBay { width } => s.pocket = *width,
                _ => {}
            }
        }
        // (the right footway keeps no texture of its own when it is the left one's: "like the left one")
        if s.footway_right_tex == s.footway_tex { s.footway_right_tex.clear(); }
        s
    }

    pub fn strip_positions(&self) -> Vec<(f32, f32)> { strips::positions(&self.effective_strips()) }

    /// The x the `.sli` gets for the AI path of the strip between `lo` and `hi`, in metres from
    /// the spline's local origin (positive to the right). Both writers and the preview use this one
    /// calculation.
    pub(crate) fn strip_path_center(strip: &Strip, lo: f32, hi: f32) -> f32 {
        let centre = (lo + hi) / 2.0;
        let offset = strip.path_offset();
        if offset == 0.0 { centre } else { centre + offset }
    }

    pub(crate) fn strip_path_x(&self, strip: &Strip, lo: f32, hi: f32) -> f32 {
        self.output_x(Self::strip_path_center(strip, lo, hi))
    }

    pub fn bicycle_path_indices(&self) -> Vec<i32> {
        self.strips.iter().enumerate().filter(|(_, s)| s.has_ai_path()).enumerate()
            .filter_map(|(path, (strip, s))| (self.bicycle_strips.contains(&strip) && matches!(s, Strip::Lane { .. })).then_some(path as i32)).collect()
    }

    pub fn bus_path_indices(&self) -> Vec<usize> {
        self.strips
            .iter()
            .filter(|s| s.has_ai_path())
            .enumerate()
            .filter_map(|(i, s)| matches!(s, Strip::Lane { bus_only: true, .. }).then_some(i))
            .collect()
    }

    pub fn bay_path_indices(&self) -> Vec<usize> {
        self.strips
            .iter()
            .filter(|s| s.has_ai_path())
            .enumerate()
            .filter_map(|(i, s)| matches!(s, Strip::BusBay { .. }).then_some(i))
            .collect()
    }

    pub fn simple_mode_issues(&self) -> Vec<String> {
        let mut issues = self.blocking_errors();
        issues.extend(self.warnings());
        let strips = self.effective_strips();
        if !self.bicycle_strips.is_empty() {
            issues.push(crate::i18n::tr("Contains bicycle paths", "Есть велосипедные пути").into());
        }
        if strips.iter().any(|s| s.track().is_some()) {
            issues.push(crate::i18n::tr("Contains a tram track", "Есть путь трамвая").into());
        }
        if self.deck.is_some() || self.tunnel.is_some() || strips.iter().any(|strip| strip.is_structure() || strip.uv().is_some() || strip.outer_height().is_some()) {
            issues.push(crate::i18n::tr("Contains bridge, tunnel or custom UV geometry", "Есть геометрия моста, тоннеля или особые UV").into());
        }
        let lanes: Vec<_> = strips.iter().filter_map(|s| if let Strip::Lane { width, .. } = s { Some(*width) } else { None }).collect();
        if lanes.windows(2).any(|p| p[0] != p[1]) { issues.push(crate::i18n::tr("Lane widths differ", "Разная ширина полос").into()); }
        if strips.iter().any(|s| matches!(s, Strip::Lane { bus_only: true, .. })) { issues.push(crate::i18n::tr("Contains bus-only lanes", "Есть полосы только для автобусов").into()); }
        let medians: Vec<_> = strips.iter().enumerate().filter(|(_, s)| matches!(s, Strip::Median { .. })).collect();
        if medians.len() > 1 { issues.push(crate::i18n::tr("Contains multiple medians", "Несколько разделительных полос").into()); }
        for (i, _) in medians {
            let left = strips[..i].iter().rev().find_map(|s| if let Strip::Lane { dir, .. } = s { Some(*dir) } else { None });
            let right = strips[i+1..].iter().find_map(|s| if let Strip::Lane { dir, .. } = s { Some(*dir) } else { None });
            if left.is_none() || right.is_none() || left == right { issues.push(crate::i18n::tr("Median is not between opposite directions", "Разделительная полоса не между встречными направлениями").into()); }
        }
        let first_lane = strips.iter().position(|s| matches!(s, Strip::Lane { .. })).unwrap_or(0);
        if strips[..first_lane].iter().any(|s| matches!(s, Strip::BusBay { .. })) { issues.push(crate::i18n::tr("Contains a left BusBay", "Есть левый автобусный карман").into()); }
        if strips.iter().any(|s| s.path_offset() != 0.0) { issues.push(crate::i18n::tr("Contains shifted paths", "Есть смещённые пути").into()); }
        let textures: Vec<_> = strips.iter().filter_map(|s| if let Strip::Footway { tex, .. } = s { Some(if tex.as_os_str().is_empty() { &self.footway_tex } else { tex }) } else { None }).collect();
        // (0.2.3: the right footway may have a texture of its own, so two footways may differ)
        if textures.len() > 2 && textures.windows(2).any(|p| p[0] != p[1]) { issues.push(crate::i18n::tr("Footway textures differ", "Разные текстуры тротуаров").into()); }
        if strips.iter().any(|s| matches!(s, Strip::Footway { path: false, .. })) {
            issues.push(crate::i18n::tr("Contains a footway without an AI path", "Есть тротуар без пути ИИ").into());
        }
        if strips.iter().any(|s| matches!(s, Strip::Footway { height: Some(_), .. } | Strip::Median { height: Some(_), .. })) {
            issues.push(crate::i18n::tr("Contains strips with a fixed height", "Есть полосы заданной высоты").into());
        }
        issues
    }

    pub fn use_simple_mode(&mut self) -> Result<(), Vec<String>> {
        let issues = self.simple_mode_issues();
        if !issues.is_empty() { return Err(issues); }
        *self = self.projection();
        self.advanced = false;
        self.mode_error = None;
        Ok(())
    }

    pub fn unequal_lane_widths(&self) -> bool {
        let widths: Vec<_> = self.strips.iter().filter_map(|s| if let Strip::Lane { width, .. } = s { Some(*width) } else { None }).collect();
        widths.windows(2).any(|p| p[0] != p[1])
    }

    pub fn blocking_errors(&self) -> Vec<String> {
        use crate::i18n::tr;
        let strips = self.effective_strips();
        let mut errors = Vec::new();
        if strips.is_empty() {
            errors.push(tr("A road needs at least one strip", "Дороге нужна хотя бы одна полоса").into());
        }
        if strips.iter().any(|s| matches!(s, Strip::BusBay { .. }))
            && !strips.iter().any(|s| matches!(s, Strip::Lane { .. }))
        {
            errors.push(tr("A BusBay needs a Lane for its direction", "Автобусному карману нужна полоса движения для определения направления").into());
        }
        if self.marked && omsi_texture::decode_file(&self.roadway_tex).is_err() {
            errors.push(tr("The roadway texture could not be read", "Не удалось прочитать текстуру проезжей части").into());
        }
        errors
    }

    pub fn validate(&self) -> Result<(), String> {
        self.blocking_errors().into_iter().next().map_or(Ok(()), Err)
    }

    pub fn warnings(&self) -> Vec<String> {
        use crate::i18n::tr;
        let strips = self.effective_strips();
        let mut warnings = strips::warnings(&strips, self.kerb);
        self.tram_warnings(&mut warnings);
        if !self.marked && !self.roadway_tex.is_file() {
            warnings.push(tr("The roadway texture is missing", "Отсутствует текстура проезжей части").into());
        }
        if !self.x_offset.is_finite() {
            warnings.push(tr("The X offset must be finite", "Смещение по X должно быть конечным числом").into());
        }
        if !self.source_x_origin.is_finite() {
            warnings.push(sli_import::invalid_paths().into());
        }
        if self.source_height_profile.iter().any(|s| !s.is_usable()) {
            warnings.push(tr("The imported height profile is not usable", "Импортированный профиль высот непригоден").into());
        }
        if crate::pocket::is_bay_spline(&self.file_stem()) {
            warnings.push(tr("Names must not contain _bay_ (reserved for the bus bay tool)", "Имя не должно содержать _bay_ (зарезервировано для инструмента автобусных карманов)").into());
        }
        if [strips.first(), strips.last()].into_iter().flatten().any(|s| {
            matches!(s, Strip::Footway { .. }) && (s.height(self.kerb) - ROAD_H).abs() < 1e-4
        }) {
            warnings.push(tr(
                "This footway is level with the roadway: the bus bay tool opens the bay outside it",
                "Этот тротуар на одном уровне с проезжей частью: инструмент автобусного кармана сделает карман снаружи него",
            ).into());
        }
        warnings
    }

    /// Give a road that has no roadway picture the stock asphalt among `textures`. A picture
    /// already chosen (an existing `.road.json`, a preset, the user's own) is never replaced.
    /// Returns whether the road now names a roadway picture.
    pub fn use_default_roadway_texture(&mut self, textures: &[PathBuf]) -> bool {
        if !self.roadway_tex.as_os_str().is_empty() { return true; }
        let Some(found) = default_roadway_texture(textures) else { return false; };
        log::info!("road maker: default roadway texture {}", found.display());
        self.roadway_tex = found;
        true
    }

    fn bay_tex_name(&self) -> String {
        let ext = self.roadway_tex.extension().unwrap_or_default().to_string_lossy();
        format!("{}_bay.{ext}", self.file_stem())
    }
    pub fn roadway_width(&self) -> f32 { strips::roadway_width(&self.effective_strips()) }

    /// The middle strip's width (none on a one-way road).
    pub fn median_width(&self) -> f32 {
        self.effective_strips().iter().filter_map(|s| if let Strip::Median { width, .. } = s { Some(*width) } else { None }).sum()
    }

    pub fn footway_left(&self) -> f32 {
        match self.effective_strips().first() { Some(Strip::Footway { width, .. }) => *width, _ => 0.0 }
    }

    pub fn footway_right(&self) -> f32 {
        match self.effective_strips().last() { Some(Strip::Footway { width, .. }) => *width, _ => 0.0 }
    }

    /// The texture of the right footway: its own when the footways differ and it has one.
    pub fn right_tex(&self) -> &Path {
        if self.footway_right.is_some() && !self.footway_right_tex.as_os_str().is_empty() { &self.footway_right_tex } else { &self.footway_tex }
    }

    pub fn total_width(&self) -> f32 { self.effective_strips().iter().map(Strip::width).sum() }

    /// Where the two ways meet across the roadway (m from its middle): off the middle when one
    /// way has more lanes than the other.
    pub fn centerline(&self) -> f32 {
        let (lo, hi) = self.median_edges();
        (lo + hi) / 2.0
    }

    /// The middle strip's left and right edges (m from the roadway's middle), about the centreline.
    pub fn median_edges(&self) -> (f32, f32) {
        strips::median_edges(&self.effective_strips(), self.left_hand.unwrap_or(false))
    }

    /// Where a place across the roadway (m from its middle) lies in the roadway texture (0..1).
    pub fn roadway_u(&self, x: f32) -> f32 { strips::roadway_u(&self.effective_strips(), x) }

    /// How wide the roadway texture lies across the road (m): the roadway, less a middle strip
    /// of its own, which has its own texture.
    pub fn canvas_width(&self) -> f32 { strips::canvas_width(&self.effective_strips()) }

    /// How far along the road the painted roadway texture runs before it repeats (m): about
    /// ten, a whole number of the first dashed line's periods so its dashes go on unbroken.
    pub fn mark_period(&self) -> f32 {
        let first = self.markings.iter().filter(|m| matches!(m.style, MarkStyle::Dashed | MarkStyle::SolidDashed)).map(|m| (m.dash + m.gap).max(0.5)).next().unwrap_or(10.0);
        (first * (10.0 / first).round().max(1.0)).clamp(2.0, 40.0)
    }

    /// A dashed line's period as painted: the texture's length holds a whole number of them.
    pub fn dash_period(&self, m: &Marking) -> f32 {
        let l = self.mark_period();
        l / (l / (m.dash + m.gap).max(0.5)).round().max(1.0)
    }

    /// The v scale of the roadway's profiles: 0.1 (ten metres to the texture), or the painted
    /// texture's own length.
    fn roadway_v(&self) -> f32 {
        if self.marked { 1.0 / self.mark_period() } else { 0.1 }
    }

    pub(crate) fn roadway_tex_name(&self) -> String {
        if self.marked {
            format!("{}_lines.bmp", self.file_stem())
        } else {
            self.roadway_tex.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()
        }
    }

    /// The markings a road like this usually has: edge lines, the middle (double yellow, or
    /// white edge lines of the strip), dashed lines between lanes of one way.
    pub fn standard_markings(&self) -> Vec<Marking> {
        let strips = self.effective_strips();
        let positions = strips::positions(&strips);
        let rw = self.roadway_width();
        let line = |x, style, color| Marking { x, style, color, ..Default::default() };
        let first = strips.iter().position(Strip::is_roadway).unwrap_or(0);
        let last = strips.iter().rposition(Strip::is_roadway).unwrap_or(0);
        let edge = |bay| if bay { MarkStyle::Dashed } else { MarkStyle::Solid };
        let left_bay = strips[..first].iter().any(|s| matches!(s, Strip::BusBay { .. }));
        let right_bay = strips.get(last + 1..).unwrap_or_default().iter().any(|s| matches!(s, Strip::BusBay { .. }));
        let mut out = vec![line(-rw / 2.0 + 0.2, edge(left_bay), WHITE), line(rw / 2.0 - 0.2, edge(right_bay), WHITE)];
        let lanes: Vec<_> = strips.iter().zip(&positions).filter_map(|(s, pos)| {
            if let Strip::Lane { dir, .. } = s { Some((*dir, *pos)) } else { None }
        }).collect();
        for pair in lanes.windows(2) {
            let ((dir_a, (_, hi)), (dir_b, (lo, _))) = (pair[0], pair[1]);
            if dir_a != dir_b {
                if hi == lo { out.push(line(hi, MarkStyle::Double, YELLOW)); }
                else {
                    out.push(line(hi - 0.2, MarkStyle::Solid, WHITE));
                    out.push(line(lo + 0.2, MarkStyle::Solid, WHITE));
                }
            } else if hi == lo { out.push(line(hi, MarkStyle::Dashed, WHITE)); }
            else {
                out.push(line(hi - 0.2, MarkStyle::Solid, WHITE));
                out.push(line(lo + 0.2, MarkStyle::Solid, WHITE));
            }
        }
        out
    }

    /// The roadway texture with the markings painted on: the texture's picture stretched
    /// across the roadway as it is laid (u across, v along `mark_period` metres), lines drawn
    /// with soft edges.
    pub fn painted_roadway(&self) -> Option<image::RgbaImage> {
        self.paint_roadway_from(&self.roadway_tex)
    }

    fn paint_roadway_from(&self, source: &Path) -> Option<image::RgbaImage> {
        let img = omsi_texture::decode_file(source).ok()?;
        let src = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.rgba.clone())?;
        let (w, h) = (1024usize, 512usize);
        let mut buf = image::imageops::resize(&src, w as u32, h as u32, image::imageops::FilterType::Triangle);
        let len = self.mark_period();
        for m in &self.markings {
            let period = self.dash_period(m);
            for (x, dashed) in m.lines_at() {
                let (a, b) = (self.roadway_u(x - m.width / 2.0) * w as f32, self.roadway_u(x + m.width / 2.0) * w as f32);
                let (lo, hi) = (a.min(b), a.max(b));
                for px in (lo.floor().max(0.0) as usize)..(hi.ceil().max(0.0) as usize).min(w) {
                    let cover = (hi.min(px as f32 + 1.0) - lo.max(px as f32)).clamp(0.0, 1.0);
                    if cover <= 0.0 {
                        continue;
                    }
                    for py in 0..h {
                        if dashed && ((py as f32 + 0.5) / h as f32 * len) % period >= m.dash.min(period) {
                            continue;
                        }
                        let p = buf.get_pixel_mut(px as u32, py as u32);
                        for c in 0..3 {
                            p.0[c] = (p.0[c] as f32 + (m.color[c] as f32 - p.0[c] as f32) * cover * 0.96) as u8;
                        }
                    }
                }
            }
        }
        Some(buf)
    }

    /// The file name it is saved as.
    pub fn file_stem(&self) -> String {
        let s = crate::omsi_name::ascii_stem(&self.name);
        if s.is_empty() { "road".into() } else { s }
    }

    /// The `.sli` text (OMSI's own keywords; `\n`, turned into CR LF when written).
    pub fn sli(&self, left_hand: bool) -> String {
        let s = self.normalised(left_hand);
        if s.validate().is_err() { return String::new(); }
        s.emit_sli(left_hand)
    }

    fn emit_sli(&self, left_hand: bool) -> String {
        let s = self;
        // (a road kept in advanced mode is always written from its strips, so the simple
        // mode's writer, which follows upstream, never changes it)
        if !s.advanced && !s.imported_sli && s.simple_mode_issues().is_empty() {
            let projected = s.projection();
            projected.compatible_sli(projected.left_hand.unwrap_or(left_hand))
        } else { free_layout::emit(s) }
    }

    pub(crate) fn strip_edge_heights(&self, positions: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let centre = structures::midpoint(positions);
        self.strips.iter().zip(positions).map(|(strip, &bounds)| {
            strip.edge_heights(bounds, self.kerb, centre)
        }).collect()
    }

    pub(crate) fn structure_faces(&self) -> Vec<structures::Face<'_>> {
        structures::faces(self, &self.strips, &self.strip_positions())
    }

    pub(crate) fn structure_outline(&self) -> Vec<([f32; 2], [f32; 2])> {
        let positions = strips::positions(&self.strips);
        structures::faces(self, &self.strips, &positions).into_iter()
            .map(|(_, a, b)| ([a.0, a.1], [b.0, b.1])).collect()
    }

    /// Translate only emitted coordinates, after computing widths and UVs.
    pub(crate) fn output_x(&self, layout_x: f32) -> f32 {
        // Imported origins are the centre of the full section, while strip positions
        // are centred on the roadway. Compensate for asymmetric outside strips.
        let centre = if self.imported_sli {
            let positions = self.strip_positions();
            match (positions.first(), positions.last()) {
                (Some(a), Some(b)) => (a.0 + b.1) / 2.0,
                _ => 0.0,
            }
        } else { 0.0 };
        let source_x = layout_x + self.source_x_origin - centre;
        if self.x_offset == 0.0 { source_x } else { source_x + self.x_offset }
    }

    fn compatible_sli(&self, left_hand: bool) -> String {
        let rw = self.roadway_width();
        let (xl, xr) = (-rw / 2.0, rw / 2.0);
        let (fl, fr) = (self.footway_left(), self.footway_right());
        let pw = self.pocket.max(0.0);
        // (the right footway and its kerb start past the pocket)
        let xr2 = xr + pw;
        let road_h = 0.10f32;
        let side_h = road_h + self.kerb;
        let mid = self.median_width();
        let own_median = mid > 0.0 && !self.median_tex.as_os_str().as_encoded_bytes().is_empty();
        let raised = mid > 0.0 && self.median_raised;
        let rv = self.roadway_v();
        let mut s = format!("File created with openMapper\n\n[friendlyname]\n{}\n\n", self.name.trim());
        // the ground and the wheels: footways high, the roadway low
        let height = |s: &mut String, a: f32, b: f32, h: f32| {
            let _ = write!(s, "[heightprofile]\n{}\n{}\n{}\n{}\n\n", num(self.output_x(a)), num(self.output_x(b)), num(h), num(h));
        };
        if fl > 0.0 {
            height(&mut s, xl - fl, xl, side_h);
        }
        let (ml, mr) = self.median_edges();
        if raised {
            height(&mut s, xl, ml, road_h);
            height(&mut s, ml, mr, side_h);
            height(&mut s, mr, xr, road_h);
        } else {
            height(&mut s, xl, xr, road_h);
        }
        if pw > 0.0 {
            height(&mut s, xr, xr2, road_h);
        }
        if fr > 0.0 {
            height(&mut s, xr2, xr2 + fr, side_h);
        }
        let name = |p: &Path| p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
        let _ = write!(s, "[texture]\n{}\n\n", self.roadway_tex_name());
        let side_tex = (fl > 0.0 || fr > 0.0 || raised) && !self.footway_tex.as_os_str().is_empty();
        let mut next = 1u32;
        let mut side_ix = 0;
        if side_tex {
            let _ = write!(s, "[texture]\n{}\n\n", name(&self.footway_tex));
            side_ix = next;
            next += 1;
        }
        // (the right footway's own picture, when it has one)
        let mut right_ix = side_ix;
        if side_tex && fr > 0.0 && self.right_tex() != self.footway_tex.as_path() {
            let _ = write!(s, "[texture]\n{}\n\n", name(self.right_tex()));
            right_ix = next;
            next += 1;
        }
        let mut median_ix = 0;
        if own_median {
            let _ = write!(s, "[texture]\n{}\n\n", name(&self.median_tex));
            median_ix = next;
        }
        let bay_ix = if own_median { next + 1 } else { next };
        if pw > 0.0 { let _ = write!(s, "[texture]\n{}\n\n", self.bay_tex_name()); }
        let profile = |s: &mut String, tex: u32, a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
            let _ = write!(s, "[profile]\n{tex}\n\n");
            for p in [a, b] {
                let _ = write!(s, "[profilepnt]\n{}\n{}\n{}\n{}\n\n", num(self.output_x(p.0)), num(p.1), num(p.2), num(p.3));
            }
        };
        // the roadway: one texture across it, u 0 at its left edge and 1 at its right (as the
        // stock lane textures are painted); a strip of its own texture in the middle takes its
        // own place, the roadway's u running across the lanes either side of it
        if own_median {
            let lanes_w = rw - mid;
            let u_mid = ((ml - xl) / lanes_w).clamp(0.0, 1.0);
            let y = |on: bool| if on { side_h } else { road_h };
            profile(&mut s, 0, (xl, road_h, 0.0, rv), (ml, road_h, u_mid, rv));
            profile(&mut s, 0, (mr, road_h, u_mid, rv), (xr, road_h, 1.0, rv));
            if raised && side_tex {
                profile(&mut s, side_ix, (ml, road_h, 0.995, 0.2), (ml, y(true), 0.953, 0.2));
                profile(&mut s, side_ix, (mr, y(true), 0.953, 0.2), (mr, road_h, 0.995, 0.2));
            }
            profile(&mut s, median_ix, (ml, y(raised), 0.0, mid), (mr, y(raised), 1.0, mid));
        } else {
            profile(&mut s, 0, (xl, road_h, 0.0, rv), (xr, road_h, 1.0, rv));
            if raised && side_tex {
                profile(&mut s, side_ix, (ml, road_h, 0.995, 0.2), (ml, side_h, 0.953, 0.2));
                profile(&mut s, side_ix, (ml, side_h, 0.953, 0.2), (mr, side_h, 0.187, 0.2));
                profile(&mut s, side_ix, (mr, side_h, 0.953, 0.2), (mr, road_h, 0.995, 0.2));
            }
        }
        if side_tex {
            // kerb face and footway top, on the stock footway texture's kerb and pavement parts
            let t = side_ix;
            if fl > 0.0 {
                profile(&mut s, t, (xl - fl, side_h, 0.187, 0.2), (xl, side_h, 0.953, 0.2));
                profile(&mut s, t, (xl, side_h, 0.953, 0.2), (xl, road_h, 0.995, 0.2));
            }
            if fr > 0.0 {
                let t = right_ix;
                profile(&mut s, t, (xr2, road_h, 0.995, 0.2), (xr2, side_h, 0.953, 0.2));
                profile(&mut s, t, (xr2, side_h, 0.953, 0.2), (xr2 + fr, side_h, 0.187, 0.2));
            }
        }
        if pw > 0.0 {
            // The bay has an unmarked asphalt copy and uses its full texture width.
            profile(&mut s, bay_ix, (xr, road_h, 0.0, rv), (xr2, road_h, 1.0, rv));
        }
        for (strip, (lo, hi)) in self.strips.iter().zip(strips::positions(&self.strips)) {
            let (kind, direction, scale) = match strip {
                Strip::Lane { dir, .. } => (0, dir.path_direction(), 0.9),
                Strip::BusBay { .. } => (0, u8::from(left_hand), 0.9),
                Strip::Footway { .. } => (1, 2, 0.4),
                _ => continue,
            };
            let _ = write!(s, "[path]\n{kind}\n{}\n{}\n{}\n{direction}\n\n",
                num(self.strip_path_x(strip, lo, hi)), num(strip.height(self.kerb)), num(strip.width() * scale));
        }
        s
    }

    /// Write a right-hand road for tests that build spline fixtures.
    #[cfg(test)]
    pub fn write(&self, content: &Path) -> anyhow::Result<String> {
        self.write_with_traffic(content, false)
    }

    /// Write it into the content folder with its textures; returns its relative path
    /// (`Splines\openMapper\<name>.sli`).
    #[cfg(test)]
    pub fn write_with_traffic(&self, content: &Path, left_hand: bool) -> anyhow::Result<String> {
        self.write_in_maker(content, left_hand, self.test_target(content).as_ref())
    }

    pub fn write_in_maker(&self, content: &Path, left_hand: bool, edit: Option<&MakerTarget>) -> anyhow::Result<String> {
        self.write_in_maker_as(content, left_hand, edit, false, None)
    }

    /// Write an edited road under the name currently entered instead of replacing its source.
    pub fn write_in_maker_as_new(&self, content: &Path, left_hand: bool, edit: &MakerTarget) -> anyhow::Result<String> {
        self.write_in_maker_as(content, left_hand, Some(edit), true, None)
    }

    pub(crate) fn write_generated_type(&self, content: &Path, map_dir: &Path, left_hand: bool) -> anyhow::Result<String> {
        let rel = self.generated_filename(map_dir)?;
        self.write_in_maker_as(content, left_hand, None, false, Some(rel))
    }

    fn write_in_maker_as(&self, content: &Path, left_hand: bool, edit: Option<&MakerTarget>, save_as: bool, generated: Option<String>) -> anyhow::Result<String> {
        let mut spec = self.normalised(left_hand);
        spec.bus_paths = spec.bus_path_indices();
        spec.bay_paths = spec.bay_path_indices();
        spec.validate().map_err(anyhow::Error::msg)?;
        let destination_edit = if save_as { None } else { edit };
        let is_generated = generated.is_some();
        let rel = generated.unwrap_or_else(|| if save_as { spec.maker_new_filename(edit) } else { spec.maker_filename(destination_edit) });
        static WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = WRITE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let path = crate::doc::safe::own_path(content, &rel);
        if is_generated && spec.matches_generated_type(&path, left_hand) {
            log::info!("generated road type reused: {rel}");
            return Ok(rel);
        }
        if is_generated || save_as {
            spec.check_maker_destination(content, &rel, destination_edit)?;
        } else {
            spec.check_maker_target(content, destination_edit)?;
        }
        if let Some(edit) = edit {
            log::info!("road maker: original filename {:?}, new filename {:?}, action {}, destination {:?}",
                edit.rel(), spec.maker_filename(None), if save_as { "save as" } else { "overwrite" }, rel);
        }
        if save_as {
            spec.copy_edited_assets(edit.unwrap(), &path)?;
        }
        spec.write_normalised(&path)?;
        if is_generated { log::info!("generated road type written: {rel}"); }
        if save_as {
            spec.copy_edited_marks(edit.unwrap(), &path)?;
        }
        Ok(rel)
    }

    fn copy_edited_assets(&self, edit: &MakerTarget, destination: &Path) -> anyhow::Result<()> {
        if !self.effective_strips().iter().any(|s| matches!(s, Strip::BusBay { .. })) { return Ok(()); }
        let Some(old_stem) = edit.source().file_stem().and_then(|s| s.to_str()) else { return Ok(()) };
        let source_dir = edit.source().parent().unwrap().join("texture");
        let destination_dir = destination.parent().unwrap().join("texture");
        std::fs::create_dir_all(&destination_dir)?;
        let wanted = format!("{old_stem}_bay");
        let source = std::fs::read_dir(&source_dir).ok().and_then(|entries| entries.flatten().map(|entry| entry.path()).find(|path| {
            path.file_stem().is_some_and(|stem| stem.to_string_lossy().eq_ignore_ascii_case(&wanted))
                && path.extension().is_some_and(|ext| ["bmp", "dds", "tga", "png", "jpg"].contains(&ext.to_string_lossy().to_ascii_lowercase().as_str()))
        }));
        let Some(source) = source else { return Ok(()) };
        let extension = source.extension().unwrap().to_string_lossy();
        let target = destination_dir.join(format!("{}_bay.{extension}", self.file_stem()));
        Self::copy_maker_file(&source, &target)?;
        for ext in ["cfg", "surf"] {
            let alongside_source = PathBuf::from(format!("{}.{ext}", source.display()));
            if alongside_source.is_file() {
                Self::copy_maker_file(&alongside_source, &PathBuf::from(format!("{}.{ext}", target.display())))?;
            }
            let source = source.with_extension(ext);
            if source.is_file() {
                Self::copy_maker_file(&source, &target.with_extension(ext))?;
            }
        }
        Ok(())
    }

    fn copy_edited_marks(&self, edit: &MakerTarget, destination: &Path) -> anyhow::Result<()> {
        let source = edit.source().with_extension("marks.png");
        if source.is_file() { Self::copy_maker_file(&source, &destination.with_extension("marks.png"))?; }
        Ok(())
    }

    fn copy_maker_file(source: &Path, target: &Path) -> anyhow::Result<()> {
        std::fs::copy(source, target)?;
        log::info!("road maker: copied {} -> {}", source.display(), target.display());
        Ok(())
    }

    #[cfg(test)]
    pub fn reset_bay_texture(&self, content: &Path) -> anyhow::Result<()> {
        self.reset_bay_texture_in_maker(content, self.test_target(content).as_ref())
    }

    #[cfg(test)]
    fn test_target(&self, content: &Path) -> Option<MakerTarget> {
        let rel = self.maker_filename(None);
        let source = crate::doc::safe::own_path(content, &rel);
        let existing = Self::of(&source)?;
        if existing.name == self.name {
            MakerTarget::open(rel, source)
        } else {
            None
        }
    }

    pub fn reset_bay_texture_in_maker(&self, content: &Path, edit: Option<&MakerTarget>) -> anyhow::Result<()> {
        self.validate().map_err(anyhow::Error::msg)?;
        let rel = self.maker_filename(edit);
        let path = crate::doc::safe::own_path(content, &rel);
        self.check_maker_target(content, edit)?;
        self.copy_bay_texture(path.parent().unwrap(), true)
    }

    fn copy_bay_texture(&self, spline_dir: &Path, reset: bool) -> anyhow::Result<()> {
        if !self.effective_strips().iter().any(|s| matches!(s, Strip::BusBay { .. })) { return Ok(()); }
        let dir = crate::doc::safe::own_path(spline_dir, "texture");
        std::fs::create_dir_all(&dir)?;
        let destination = dir.join(self.bay_tex_name());
        let copy = |source: &Path, target: &Path| -> anyhow::Result<()> {
            if target.exists() && !reset {
                log::info!("保留既有灣貼圖: {}", target.display());
            } else if source.is_file() && source != target {
                if reset {
                    std::fs::copy(source, target)?;
                    log::info!("road maker: copied {} -> {}", source.display(), target.display());
                }
                else {
                    use std::io::Write;
                    match std::fs::OpenOptions::new().write(true).create_new(true).open(target) {
                        Ok(mut file) => {
                            file.write_all(&std::fs::read(source)?)?;
                            log::info!("road maker: copied {} -> {}", source.display(), target.display());
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => log::info!("保留既有灣貼圖: {}", target.display()),
                        Err(e) => return Err(e.into()),
                    }
                }
            }
            Ok(())
        };
        if !self.roadway_tex.is_file() { return Ok(()); }
        copy(&self.roadway_tex, &destination)?;
        for ext in ["cfg", "surf"] {
            copy(&PathBuf::from(format!("{}.{ext}", self.roadway_tex.display())), &PathBuf::from(format!("{}.{ext}", destination.display())))?;
            copy(&self.roadway_tex.with_extension(ext), &destination.with_extension(ext))?;
        }
        Ok(())
    }

    pub(crate) fn full_tunnel(&self) -> bool {
        self.tunnel.as_ref().is_some_and(|shell| shell.mode == TunnelMode::Full)
    }

    fn write_normalised(&self, path: &Path) -> anyhow::Result<()> {
        let left_hand = self.left_hand.unwrap_or_default();
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        let tex_dir = crate::doc::safe::own_path(dir, "texture");
        std::fs::create_dir_all(&tex_dir)?;
        let strip_textures = self.strips.iter().filter_map(Strip::texture);
        let shell_textures = self.tunnel.as_ref().into_iter()
            .flat_map(|shell| [&shell.foot_tex, &shell.wall_tex, &shell.ceiling_tex, &shell.lamp_tex]);
        let deck_texture = self.deck.iter().map(|deck| &deck.tex);
        let track_textures = self.strips.iter().filter_map(Strip::track).map(|t| &t.rail_tex);
        let wire_texture = [&self.wire_tex, &self.wire_pickup_tex];
        for t in [&self.roadway_tex, &self.footway_tex, &self.footway_right_tex, &self.median_tex]
            .into_iter().chain(strip_textures).chain(shell_textures).chain(deck_texture).chain(track_textures).chain(wire_texture).filter(|t| t.is_file())
        {
            let name = t.file_name().unwrap();
            if self.strips.iter().any(|s| matches!(s, Strip::BusBay { .. })) && name == std::ffi::OsStr::new(&self.bay_tex_name()) {
                // The independent bay file is managed exclusively by copy_bay_texture.
                continue;
            }
            season_textures::copy_texture(t, &tex_dir)?;
            if self.season_textures && !self.full_tunnel() {
                season_textures::copy_variants(self, t, &tex_dir)?;
            }
        }
        self.copy_bay_texture(dir, false)?;
        if self.marked {
            season_textures::paint(self, &self.roadway_tex, &tex_dir)?;
        }
        crate::doc::safe::write_atomic(path, &omsi_cfg::encode_text(&self.emit_sli(left_hand).replace('\n', "\r\n")))?;
        log::info!("road maker: wrote {}", path.display());
        let wire = path.with_file_name(format!("{}_wire.sli", path.file_stem().unwrap_or_default().to_string_lossy()));
        match self.wire_sli() {
            Some(text) => {
                crate::doc::safe::write_atomic(&wire, &omsi_cfg::encode_text(&text.replace('\n', "\r\n")))?;
                log::info!("road maker: wrote {}", wire.display());
            }
            None if wire.is_file() => log::info!("road maker: the old overhead wire {} is kept", wire.display()),
            None => {}
        }
        // (the spec beside it, so the road can be opened in the maker again)
        let saved = self.saved_metadata()?;
        crate::doc::safe::write_atomic(&path.with_extension("road.json"), serde_json::to_string_pretty(&saved)?.as_bytes())?;
        log::info!("road maker: wrote {}", path.with_extension("road.json").display());
        let marks = path.with_extension("marks.png");
        match self.hand.as_ref().filter(|h| self.marked && !h.is_empty()) {
            Some(h) => { h.img.save(&marks)?; log::info!("road maker: wrote {}", marks.display()); },
            None => {
                let _ = std::fs::remove_file(&marks);
            }
        }
        Ok(())
    }

    /// Serialize the normalized spec exactly as the maker stores its sidecar.
    fn saved_metadata(&self) -> anyhow::Result<serde_json::Value> {
        let mut saved = serde_json::to_value(self)?;
        if !self.imported_sli && self.simple_mode_issues().is_empty() {
            let projected = serde_json::to_value(self.projection())?;
            for field in Self::LEGACY_FIELDS { saved[field] = projected[field].clone(); }
            saved["footway_tex"] = projected["footway_tex"].clone();
            saved["footway_right_tex"] = projected["footway_right_tex"].clone();
        } else {
            for field in Self::LEGACY_FIELDS { saved.as_object_mut().unwrap().remove(field); }
        }
        Ok(saved)
    }

    /// Automatic street generation may reuse an identical complete resource, but
    /// must never overwrite another road or adopt an unfinished JSON-only draft.
    fn matches_generated_type(&self, path: &Path, left_hand: bool) -> bool {
        if !path.is_file() || path.with_extension("marks.png").exists() {
            return false;
        }
        let compare = || -> anyhow::Result<bool> {
            let saved: RoadSpec = serde_json::from_str(&std::fs::read_to_string(path.with_extension("road.json"))?)?;
            // The persisted compatibility fields are projected from strips, so
            // compare the typed round-tripped representation, not the raw input.
            let expected_json = serde_json::to_string(&self.normalised(left_hand).saved_metadata()?)?;
            let expected: RoadSpec = serde_json::from_str(&expected_json)?;
            Ok(saved == expected)
        };
        compare().unwrap_or(false)
    }

    /// The spec a road type was made with here, if it was.
    pub fn of(sli: &Path) -> Option<RoadSpec> {
        Self::of_with_traffic(sli, false)
    }

    pub fn of_with_traffic(sli: &Path, map_left_hand: bool) -> Option<RoadSpec> {
        let json = sli.with_extension("road.json");
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(json).ok()?).ok()?;
        let mut spec: RoadSpec = serde_json::from_value(raw.clone()).ok()?;
        let left_hand = migration::infer_traffic(&spec, sli, spec.left_hand, map_left_hand);
        if raw.get("strips").is_none() { spec.rebuild_strips(left_hand); }
        spec.left_hand = Some(left_hand);
        if let Ok(img) = image::open(sli.with_extension("marks.png")) {
            let img = img.to_rgba8();
            if (img.width(), img.height()) == (HAND_W, HAND_H) {
                spec.hand = Some(std::sync::Arc::new(Hand { img }));
            }
        }
        spec.bus_paths = spec.bus_path_indices();
        spec.bay_paths = spec.bay_path_indices();
        // (a road saved in advanced mode stays there; others are advanced only when the simple
        // mode cannot show them)
        spec.advanced = spec.advanced || spec.imported_sli || !spec.simple_mode_issues().is_empty();
        if !spec.advanced {
            // Controls are a projection; the saved strips remain authoritative.
            spec = spec.projection();
        }
        Some(spec)
    }
}

/// How junctions treat a road type.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JunctionStyle {
    /// Corners rounded larger (above 1) or tighter (below 1) than the roads' widths ask.
    pub corner: f64,
    /// New junctions with this road get traffic lights / zebra crossings on every arm.
    pub lights: bool,
    pub crossings: bool,
    /// Generate corner-to-corner AI footway paths for new junctions.
    pub corner_walks: bool,
    /// Where it meets another road a junction is made at all (else the roads only cross).
    pub junctions: bool,
}

impl Default for JunctionStyle {
    fn default() -> Self {
        JunctionStyle { corner: 1.0, lights: false, crossings: false, corner_walks: true, junctions: true }
    }
}

/// The styles of the road types, by relative path (lower case), and the junction piece each
/// one is joined with by preference (the object's relative path).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Styles {
    #[serde(default)]
    pub styles: HashMap<String, JunctionStyle>,
    #[serde(default)]
    pub pieces: HashMap<String, String>,
    /// The traffic rules its roads are built with, for the road types that have them.
    #[serde(default)]
    pub rules: HashMap<String, crate::road_rules::TypeRules>,
    /// The rows of objects its roads are built with (trees, lamps, the car parks of its
    /// parking lanes), for the road types that have them.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub rows: HashMap<String, crate::road_type_rows::TypeRows>,
}

impl Styles {
    fn path(content: &Path) -> PathBuf {
        content.join("openMapper").join("road_styles.json")
    }

    pub fn load(content: &Path) -> Styles {
        let Ok(text) = std::fs::read_to_string(Self::path(content)) else { return Styles::default() };
        if let Ok(s) = serde_json::from_str::<Styles>(&text) {
            // (the first versions kept just the styles, as a plain map: a style of a road type
            // is an object with "corner" in it, which the named fields do not hold)
            if !s.styles.is_empty() || !s.pieces.is_empty() || !s.rules.is_empty() || !s.rows.is_empty() || text.contains("\"styles\"") {
                return s;
            }
        }
        serde_json::from_str::<HashMap<String, JunctionStyle>>(&text).map(|styles| Styles { styles, ..Default::default() }).unwrap_or_default()
    }

    pub fn save(&self, content: &Path) -> std::io::Result<()> {
        let p = Self::path(content);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        crate::doc::safe::write_atomic(&p, serde_json::to_string_pretty(self).unwrap_or_default().as_bytes())
    }

    pub fn get(&self, rel: &str) -> JunctionStyle {
        self.styles.get(&rel.to_lowercase()).copied().unwrap_or_default()
    }

    pub fn set(&mut self, rel: &str, s: JunctionStyle) {
        if s == JunctionStyle::default() {
            self.styles.remove(&rel.to_lowercase());
        } else {
            self.styles.insert(rel.to_lowercase(), s);
        }
    }

    /// The junction piece a road type is joined with by preference.
    pub fn piece(&self, rel: &str) -> Option<&str> {
        self.pieces.get(&rel.to_lowercase()).map(String::as_str)
    }

    pub fn set_piece(&mut self, rel: &str, piece: Option<String>) {
        match piece {
            Some(p) => self.pieces.insert(rel.to_lowercase(), p),
            None => self.pieces.remove(&rel.to_lowercase()),
        };
    }

    /// The traffic rules a road type's roads are built with (None: it has none).
    pub fn rules(&self, rel: &str) -> Option<&crate::road_rules::TypeRules> {
        self.rules.get(&rel.to_lowercase())
    }

    pub fn set_rules(&mut self, rel: &str, r: crate::road_rules::TypeRules) {
        if r.is_empty() {
            self.rules.remove(&rel.to_lowercase());
        } else {
            self.rules.insert(rel.to_lowercase(), r);
        }
    }

    /// The rows of objects a road type's roads are built with (None: it has none, and never
    /// had).
    pub fn rows(&self, rel: &str) -> Option<&crate::road_type_rows::TypeRows> {
        self.rows.get(&rel.to_lowercase())
    }

    pub fn set_rows(&mut self, rel: &str, r: crate::road_type_rows::TypeRows) {
        if r.is_empty() {
            self.rows.remove(&rel.to_lowercase());
        } else {
            self.rows.insert(rel.to_lowercase(), r);
        }
    }

    /// Whether some road type gives the roads built of it something (rules, rows): the
    /// history then keeps what each edit built.
    pub fn wants_built(&self) -> bool {
        !self.rules.is_empty() || self.rows.values().any(|r| !r.rows.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_hand_traffic_reverses_vehicle_paths_in_the_written_sli() {
        let dir = std::env::temp_dir().join(format!("om-roadmaker-lht-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let texture = dir.join("asph.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([80, 80, 80, 255])).save(&texture).unwrap();
        for (name, lanes_fwd, lanes_back, pocket, directions) in [
            ("symmetric", 1, 1, 0.0, vec![2, 1, 0, 2]),
            ("asymmetric with pocket", 2, 1, 3.0, vec![2, 1, 0, 0, 0, 2]),
            ("forward only", 2, 0, 0.0, vec![2, 0, 0, 2]),
            ("backward only", 0, 2, 0.0, vec![2, 1, 1, 2]),
        ] {
            let spec = RoadSpec {
                name: name.into(),
                lanes_fwd,
                lanes_back,
                pocket,
                roadway_tex: texture.clone(),
                ..Default::default()
            };
            let read = |left_hand| {
                let content = dir.join(if left_hand { "lht" } else { "rht" });
                spec.write_with_traffic(&content, left_hand).unwrap();
                let path = content.join("Splines/openMapper").join(format!("{}.sli", spec.file_stem()));
                let json = std::fs::read(path.with_extension("road.json")).unwrap();
                let text = std::fs::read_to_string(&path).unwrap();
                let spline = omsi_scenery::Spline::load(&path).unwrap();
                (json, text, spline.paths)
            };
            let (rht_json, rht_text, rht_paths) = read(false);
            let (lht_json, lht_text, lht_paths) = read(true);
            let (rht_geometry, rht_blocks) = rht_text.split_once("[path]").unwrap();
            let (lht_geometry, lht_blocks) = lht_text.split_once("[path]").unwrap();
            println!("{name} RHT:\n[path]{rht_blocks}{name} LHT:\n[path]{lht_blocks}");
            let rht_json: serde_json::Value = serde_json::from_slice(&rht_json).unwrap();
            let lht_json: serde_json::Value = serde_json::from_slice(&lht_json).unwrap();
            assert_eq!(rht_json["left_hand"], false);
            assert_eq!(lht_json["left_hand"], true);
            assert!(rht_json["strips"].is_array());
            assert!(lht_json["strips"].is_array());
            assert_eq!(lht_geometry, rht_geometry);
            assert_eq!(rht_paths.iter().map(|path| path.direction).collect::<Vec<_>>(), directions);
            assert_eq!(lht_paths.len(), rht_paths.len());
            for (rht, lht) in rht_paths.iter().zip(&lht_paths) {
                assert_eq!(lht.kind, rht.kind);
                assert_eq!(lht.start, rht.start);
                assert_eq!(lht.width, rht.width);
                let expected = if rht.kind == 0 { 1 - rht.direction } else { rht.direction };
                assert_eq!(lht.direction, expected);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_made_road_reads_back_as_omsi_reads_it() {
        let dir = std::env::temp_dir().join(format!("om-roadmaker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tex = dir.join("asph.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([80, 80, 80, 255])).save(&tex).unwrap();
        let side = dir.join("side.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([150, 150, 150, 255])).save(&side).unwrap();
        let spec = RoadSpec { name: "Main street 4".into(), lanes_fwd: 2, lanes_back: 2, lane_width: 3.25, median: 1.0, footway: 2.5, kerb: 0.15, roadway_tex: tex, footway_tex: side, ..Default::default() };
        let content = dir.join("content");
        let rel = spec.write(&content).unwrap();
        assert_eq!(rel, "Splines\\openMapper\\Main_street_4.sli");
        let path = content.join("Splines/openMapper/Main_street_4.sli");
        let s = omsi_scenery::Spline::load(&path).unwrap();
        // four car lanes (two each way), two footways
        let cars: Vec<_> = s.paths.iter().filter(|p| p.kind == 0).collect();
        assert_eq!(cars.len(), 4);
        assert_eq!(s.paths.iter().filter(|p| p.kind == 1).count(), 2);
        assert_eq!(cars.iter().filter(|p| p.start[0] > 0.0 && p.direction == 0).count(), 2, "with the road's way: right of its middle");
        // the roadway spans 4 lanes and the median; the kerbs stand at its edges
        let half = spec.roadway_width() / 2.0;
        assert!((half - 7.0).abs() < 1e-6);
        assert!(s.profiles.iter().any(|p| p.points.iter().any(|q| (q.x - half).abs() < 1e-3)));
        assert!(content.join("Splines/openMapper/texture/asph.png").is_file());
        assert_eq!(RoadSpec::of(&path).unwrap(), spec.normalised(false).projection());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_left_hand_road_has_its_lanes_turned_round_and_a_right_footway_its_own_texture() {
        // (fork: the traffic side is the writer's argument; the road keeps none of its own here)
        let mk = |_left: bool| RoadSpec { lanes_fwd: 2, lanes_back: 2, footway: 2.0, footway_right: Some(3.0), footway_tex: PathBuf::from("a.png"), footway_right_tex: PathBuf::from("grass.png"), roadway_tex: PathBuf::from("r.png"), ..Default::default() };
        let (right_text, left_text) = (mk(false).sli(false), mk(true).sli(true));
        let dirs = |t: &str| -> Vec<(bool, bool)> {
            // (is it right of the middle, does it run with the road) of every car lane
            let mut out = Vec::new();
            let parts: Vec<&str> = t.split("[path]").skip(1).collect();
            for p in parts {
                let v: Vec<&str> = p.lines().filter(|l| !l.trim().is_empty()).take(5).collect();
                if v[0].trim() == "0" {
                    out.push((v[1].trim().parse::<f32>().unwrap() > 0.0, v[4].trim() == "0"));
                }
            }
            out
        };
        assert!(dirs(&right_text).iter().all(|(r, with)| r == with), "right of the middle runs with the road");
        assert!(dirs(&left_text).iter().all(|(r, with)| r != with), "left of the middle runs with the road");
        // the right footway has a texture of its own, the left one's stays the first
        assert!(right_text.contains("[texture]\ngrass.png") && right_text.contains("[texture]\na.png"));
        let same = RoadSpec { footway_right: None, ..mk(false) };
        assert!(!same.sli(false).contains("grass.png"));
        // a one-way road keeps its way
        // (fork: on a left-hand map the maker's "the way the road is drawn" lanes are `lanes_back`,
        // so a one-way road made there keeps its way)
        let one = RoadSpec { lanes_fwd: 0, ..mk(false) };
        assert!(dirs(&one.sli(true)).iter().all(|(_, with)| *with));
    }

    #[test]
    fn a_road_with_a_green_strip_and_one_footway_reads_back() {
        let dir = std::env::temp_dir().join(format!("om-roadmaker2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mk = |n: &str, c: u8| {
            let p = dir.join(n);
            image::RgbaImage::from_pixel(4, 4, image::Rgba([c, c, c, 255])).save(&p).unwrap();
            p
        };
        let mut spec = RoadSpec { name: "Avenue".into(), lanes_fwd: 2, lanes_back: 2, lane_width: 3.25, median: 4.0, median_raised: true, ..Default::default() };
        spec.footway = 0.0;
        spec.footway_right = Some(2.0);
        spec.roadway_tex = mk("a.png", 80);
        spec.footway_tex = mk("f.png", 150);
        spec.median_tex = mk("g.png", 100);
        let content = dir.join("content");
        spec.write(&content).unwrap();
        let s = omsi_scenery::Spline::load(&content.join("Splines/openMapper/Avenue.sli")).unwrap();
        assert_eq!(s.paths.iter().filter(|p| p.kind == 0).count(), 4);
        // one footway only, on the right
        let walks: Vec<_> = s.paths.iter().filter(|p| p.kind == 1).collect();
        assert_eq!(walks.len(), 1);
        assert!(walks[0].start[0] > 0.0);
        assert!(content.join("Splines/openMapper/texture/g.png").is_file());
        assert_eq!(RoadSpec::of(&content.join("Splines/openMapper/Avenue.sli")).unwrap(), spec.normalised(false).projection());
        // an old spec file (before these fields) still reads
        let old: RoadSpec = serde_json::from_str("{\"name\":\"x\",\"lanes_fwd\":1,\"lanes_back\":1}").unwrap();
        assert_eq!(old.footway_right(), old.footway);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn more_lanes_one_way_than_the_other_fill_the_roadway_beside_the_strip() {
        let dir = std::env::temp_dir().join(format!("om-roadmaker-uneven-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mk = |n: &str, c: u8| {
            let p = dir.join(n);
            image::RgbaImage::from_pixel(4, 4, image::Rgba([c, c, c, 255])).save(&p).unwrap();
            p
        };
        let spec = RoadSpec { name: "Uneven".into(), lanes_fwd: 2, lanes_back: 3, lane_width: 3.0, median: 2.0, median_raised: true, footway: 2.0, roadway_tex: mk("a.png", 80), footway_tex: mk("f.png", 150), median_tex: mk("g.png", 100), ..Default::default() };
        let content = dir.join("content");
        spec.write(&content).unwrap();
        let s = omsi_scenery::Spline::load(&content.join("Splines/openMapper/Uneven.sli")).unwrap();
        let half = spec.roadway_width() / 2.0;
        let (ml, mr) = spec.median_edges();
        // the strip stands between the ways: three lanes left of it, two right, none on it
        assert!((ml - (-half + 3.0 * 3.0)).abs() < 1e-4 && (mr - (half - 2.0 * 3.0)).abs() < 1e-4);
        let cars: Vec<_> = s.paths.iter().filter(|p| p.kind == 0).collect();
        assert_eq!(cars.len(), 5);
        for p in &cars {
            let x = p.start[0];
            assert!(x > -half && x < half && (x < ml || x > mr), "lane at {x} lies on the strip or off the roadway");
        }
        assert_eq!(cars.iter().filter(|p| p.start[0] < ml && p.direction == 1).count(), 3);
        assert_eq!(cars.iter().filter(|p| p.start[0] > mr && p.direction == 0).count(), 2);
        // the strip's kerbs stand at its edges, not about the roadway's middle
        assert!(s.profiles.iter().any(|p| p.points.iter().any(|q| (q.x - ml).abs() < 1e-3)));
        assert!(s.profiles.iter().any(|p| p.points.iter().any(|q| (q.x - mr).abs() < 1e-3)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_road_with_a_bus_pocket_has_a_lane_for_it_before_the_footway() {
        let dir = std::env::temp_dir().join(format!("om-roadmaker3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mk = |n: &str, c: u8| {
            let p = dir.join(n);
            image::RgbaImage::from_pixel(4, 4, image::Rgba([c, c, c, 255])).save(&p).unwrap();
            p
        };
        let spec = RoadSpec { name: "Bay".into(), pocket: 3.0, footway: 2.0, roadway_tex: mk("a.png", 80), footway_tex: mk("f.png", 150), ..Default::default() };
        assert!((spec.total_width() - (7.0 + 3.0 + 4.0)).abs() < 1e-6);
        let content = dir.join("content");
        spec.write(&content).unwrap();
        let s = omsi_scenery::Spline::load(&content.join("Splines/openMapper/Bay.sli")).unwrap();
        // the two through lanes and the pocket's, with the road's way, right of the roadway's edge (3.5)
        let cars: Vec<_> = s.paths.iter().filter(|p| p.kind == 0).collect();
        assert_eq!(cars.len(), 3);
        assert!(cars.iter().any(|p| (p.start[0] - 5.0).abs() < 1e-3 && p.direction == 0), "the pocket's lane in the middle of 3.5..6.5");
        // the right footway starts past the pocket
        let walk = s.paths.iter().find(|p| p.kind == 1 && p.start[0] > 0.0).unwrap();
        assert!((walk.start[0] - 7.5).abs() < 1e-3, "{}", walk.start[0]);
        let right = s.profiles.iter().flat_map(|p| p.points.iter()).map(|q| q.x).fold(f32::MIN, f32::max);
        assert!((right - 8.5).abs() < 1e-3, "{right}");
        // the spec reads back, and an old file without a pocket has none
        assert_eq!(RoadSpec::of(&content.join("Splines/openMapper/Bay.sli")).unwrap(), spec.normalised(false).projection());
        let old: RoadSpec = serde_json::from_str("{\"name\":\"x\"}").unwrap();
        assert_eq!(old.pocket, 0.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn painted_markings_are_in_the_roadway_texture_and_the_road_reads_back() {
        let dir = std::env::temp_dir().join(format!("om-roadmaker4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tex = dir.join("a.png");
        image::RgbaImage::from_pixel(16, 16, image::Rgba([80, 80, 80, 255])).save(&tex).unwrap();
        let mut spec = RoadSpec { name: "Lined".into(), roadway_tex: tex, marked: true, ..Default::default() };
        spec.markings = spec.standard_markings();
        // two-way, no strip: a double yellow in the middle and an edge line each side
        assert!(spec.markings.iter().any(|m| m.style == MarkStyle::Double && m.x == 0.0));
        let img = spec.painted_roadway().unwrap();
        let at = (spec.roadway_u(0.11) * img.width() as f32) as u32;
        let yellow_at_middle = (0..img.height()).any(|y| img.get_pixel(at, y).0[0] > 150);
        // (the gap between the two lines is asphalt)
        assert_eq!(img.get_pixel(img.width() / 2, 3).0[0], 80);
        assert!(yellow_at_middle);
        // (and plain asphalt where no line is)
        assert_eq!(img.get_pixel(img.width() / 4, 3).0[0], 80);
        let content = dir.join("content");
        spec.write(&content).unwrap();
        assert!(content.join("Splines/openMapper/texture/Lined_lines.bmp").is_file());
        let s = omsi_scenery::Spline::load(&content.join("Splines/openMapper/Lined.sli")).unwrap();
        assert!(s.textures[0].file.eq_ignore_ascii_case("Lined_lines.bmp"), "{}", s.textures[0].file);
        assert_eq!(RoadSpec::of(&content.join("Splines/openMapper/Lined.sli")).unwrap(), spec.normalised(false).projection());
        // a dashed line's dashes come a whole number to the texture
        let d = Marking { style: MarkStyle::Dashed, dash: 3.0, gap: 6.0, ..Default::default() };
        let spec2 = RoadSpec { markings: vec![d.clone()], ..spec.clone() };
        assert!((spec2.mark_period() / spec2.dash_period(&d) - (spec2.mark_period() / spec2.dash_period(&d)).round()).abs() < 1e-4);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn styles_keep_only_what_differs() {
        let mut st = Styles::default();
        st.set("Splines\\A.sli", JunctionStyle { lights: true, ..Default::default() });
        st.set("Splines\\B.sli", JunctionStyle::default());
        assert!(st.get("splines\\a.sli").lights);
        assert_eq!(st.styles.len(), 1);
        st.set_piece("Splines\\A.sli", Some("Sceneryobjects\\x.sco".into()));
        assert_eq!(st.piece("splines\\a.sli"), Some("Sceneryobjects\\x.sco"));
        // the file kept by the first versions (the plain map of styles) still loads
        let dir = std::env::temp_dir().join(format!("om-styles-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("openMapper")).unwrap();
        std::fs::write(dir.join("openMapper/road_styles.json"), "{\"splines\\\\a.sli\": {\"corner\": 2.0, \"lights\": true, \"crossings\": false, \"junctions\": true}}").unwrap();
        assert!(Styles::load(&dir).get("splines\\a.sli").lights);
        st.save(&dir).unwrap();
        assert_eq!(Styles::load(&dir).piece("splines\\a.sli"), Some("Sceneryobjects\\x.sco"));
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod compat_tests;

#[cfg(test)]
mod layout_tests;

#[cfg(test)]
mod review_tests;

#[cfg(test)]
mod advanced_tests;
