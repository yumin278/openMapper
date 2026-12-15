//! Ordered road cross sections. Coordinates are relative to the through roadway.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Actual OMSI travel direction, independent of traffic handedness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Fwd,
    Back,
}

impl Direction {
    pub fn path_direction(self) -> u8 {
        match self {
            Self::Fwd => 0,
            Self::Back => 1,
        }
    }
}

/// A tram track: two rails and a kind 2 path, laid as `rail_ks.sli` lays them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    /// The rails' texture (empty: texture 0, with a warning).
    pub rail_tex: PathBuf,
    /// Rail-only lanes do not emit a parallel motor vehicle path.
    #[serde(default, skip_serializing_if = "super::is_false")]
    pub tram_only: bool,
    /// Explicit imported track direction; legacy manually made tracks remain bidirectional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Strip {
    Lane {
        dir: Direction,
        width: f32,
        bus_only: bool,
        /// Imported path position relative to the lane centre, in metres.
        #[serde(default, skip_serializing_if = "super::zero_offset")]
        path_offset: f32,
        /// A tram track laid in the lane.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<Track>,
        /// openOMSI's trolleybus overhead wire runs over this lane (data only: the Trolleybus wire
        /// tool reads it; it changes nothing in the .sli).
        #[serde(default, skip_serializing_if = "super::is_false")]
        trolley_wire: bool,
    },
    Median {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outer_height: Option<f32>,
        /// A tram track laid in the strip.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<Track>,
        width: f32,
        raised: bool,
        tex: PathBuf,
        /// The strip's height (m) above the ground; `None` derives it from `raised`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uv: Option<StripUv>,
    },
    Footway {
        width: f32,
        tex: PathBuf,
        /// Whether the footway gets an AI path (`[path]`) of its own.
        #[serde(default = "path_default", skip_serializing_if = "path_is_default")]
        path: bool,
        #[serde(default, skip_serializing_if = "super::zero_offset")]
        path_offset: f32,
        /// The footway's height (m) above the ground; `None` derives it from the kerb.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uv: Option<StripUv>,
    },
    Barrier {
        #[serde(default, skip_serializing_if = "BarrierKind::is_default")]
        kind: BarrierKind,
        #[serde(default, skip_serializing_if = "texture_is_empty")]
        tex: PathBuf,
    },
    CentreBarrier {
        #[serde(default, skip_serializing_if = "texture_is_empty")]
        tex: PathBuf,
    },
    BusBay {
        width: f32,
    },
}

fn texture_is_empty(path: &std::path::Path) -> bool {
    path.as_os_str().is_empty()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarrierKind {
    #[default]
    A,
    B,
}

impl BarrierKind {
    pub(super) fn foot(self) -> f32 {
        match self { Self::A => 0.10, Self::B => 0.25 }
    }

    fn is_default(&self) -> bool { *self == Self::default() }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StripUv {
    #[serde(default, skip_serializing_if = "super::zero_offset")]
    pub v: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_bottom: Option<f32>,
    #[serde(default, skip_serializing_if = "super::zero_offset")]
    pub inner_top: f32,
    #[serde(default, skip_serializing_if = "super::zero_offset")]
    pub outer_top: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_bottom: Option<f32>,
}

fn path_default() -> bool {
    true
}

fn path_is_default(path: &bool) -> bool {
    *path
}

impl Strip {
    pub(crate) fn is_structure(&self) -> bool {
        matches!(self, Self::Barrier { .. } | Self::CentreBarrier { .. })
    }

    pub(super) fn uv(&self) -> Option<&StripUv> {
        match self {
            Self::Median { uv, .. } | Self::Footway { uv, .. } => uv.as_ref(),
            _ => None,
        }
    }

    pub(super) fn texture(&self) -> Option<&PathBuf> {
        match self {
            Self::Median { tex, .. } | Self::Footway { tex, .. } | Self::Barrier { tex, .. }
            | Self::CentreBarrier { tex } => Some(tex),
            _ => None,
        }
    }

    fn cuts_canvas(&self) -> bool {
        matches!(self, Self::CentreBarrier { .. })
            || matches!(self, Self::Median { tex, .. } if !tex.as_os_str().is_empty())
    }

    pub fn track(&self) -> Option<&Track> {
        match self {
            Self::Lane { track, .. } | Self::Median { track, .. } => track.as_ref(),
            _ => None,
        }
    }

    /// Where a track's centre and path lie across the section (layout x) and how high.
    /// A sloped median is interpolated at the centre.
    pub(crate) fn track_origin(&self, bounds: (f32, f32), kerb: f32, section_centre: f32) -> Option<(f32, f32)> {
        self.track()?;
        let (lo, hi) = bounds;
        let x = match self {
            Self::Lane { .. } => super::RoadSpec::strip_path_center(self, lo, hi),
            _ => (lo + hi) / 2.0,
        };
        let (a, b) = self.edge_heights(bounds, kerb, section_centre);
        let z = if hi - lo > 1e-6 { a + (b - a) * ((x - lo) / (hi - lo)) } else { a };
        Some((x, z))
    }

    pub(super) fn path_offset(&self) -> f32 {
        match self {
            Self::Lane { path_offset, .. } | Self::Footway { path_offset, .. } => *path_offset,
            _ => 0.0,
        }
    }

    pub fn width(&self) -> f32 {
        match self {
            Self::Lane { width, .. }
            | Self::Median { width, .. }
            | Self::Footway { width, .. }
            | Self::BusBay { width } => *width,
            Self::Barrier { kind: BarrierKind::A, .. } => 0.75,
            Self::Barrier { kind: BarrierKind::B, .. } => 0.5,
            Self::CentreBarrier { .. } => 4.0,
        }
    }

    pub fn height(&self, kerb: f32) -> f32 {
        match self {
            Self::Footway { height: Some(h), .. } | Self::Median { height: Some(h), .. } => *h,
            Self::Footway { .. } | Self::Median { raised: true, .. } => super::ROAD_H + kerb,
            _ => super::ROAD_H,
        }
    }

    /// Whether this strip writes a `[path]` of its own: every strip but a middle strip and a
    /// footway whose AI path is turned off.
    pub fn has_ai_path(&self) -> bool {
        match self {
            Self::Median { .. } | Self::Barrier { .. } | Self::CentreBarrier { .. } => false,
            Self::Footway { path, .. } => *path,
            Self::Lane { track: Some(t), .. } if t.tram_only => false,
            _ => true,
        }
    }

    pub(crate) fn is_left_of(bounds: (f32, f32), centre: f32) -> bool {
        (bounds.0 + bounds.1) / 2.0 < centre
    }

    pub(crate) fn outer_height(&self) -> Option<f32> {
        match self {
            Self::Median { outer_height, .. } => *outer_height,
            _ => None,
        }
    }

    /// Heights at the ordered left and right edges, in the same frame as StripUv.
    pub(crate) fn edge_heights(&self, bounds: (f32, f32), kerb: f32, section_centre: f32) -> (f32, f32) {
        let inner = self.height(kerb);
        let outer = self.outer_height().unwrap_or(inner);
        match self {
            Self::Barrier { kind, .. } => {
                let foot = kind.foot();
                if Self::is_left_of(bounds, section_centre) { (0.25, foot) } else { (foot, 0.25) }
            }
            _ if Self::is_left_of(bounds, 0.0) => (outer, inner),
            _ => (inner, outer),
        }
    }

    /// Distance to a strip interval, including reversed bounds in a warned layout.
    pub(crate) fn distance_to_span(x: f32, (a, b): (f32, f32)) -> f32 {
        (x - x.max(a.min(b)).min(a.max(b))).abs()
    }

    pub fn is_roadway(&self) -> bool {
        matches!(self, Self::Lane { .. } | Self::Median { .. } | Self::CentreBarrier { .. })
    }
}

pub(super) fn warnings(strips: &[Strip], kerb: f32) -> Vec<String> {
    use crate::i18n::tr;
    let mut warnings = Vec::new();
    if !strips.iter().any(|s| matches!(s, Strip::Lane { .. })) {
        warnings.push(tr("A road needs at least one Lane", "Дороге нужна хотя бы одна полоса движения").into());
    }
    for (i, strip) in strips.iter().enumerate() {
        let w = strip.width();
        let number = (i + 1).to_string();
        if !w.is_finite() || w < 0.0 || (w == 0.0 && !matches!(strip, Strip::Median { .. })) {
            warnings.push(tr("Strip {} has an invalid width", "Недопустимая ширина полосы {}").replace("{}", &number));
        }
        if !strip.height(kerb).is_finite() || strip.outer_height().is_some_and(|h| !h.is_finite()) {
            warnings.push(tr("Strip {} has an invalid height", "Недопустимая высота полосы {}").replace("{}", &number));
        }
        if !strip.path_offset().is_finite() || strip.path_offset().abs() > w / 2.0 {
            warnings.push(super::sli_import::invalid_paths().into());
        }
        if strip.track().is_some_and(|t| t.rail_tex.as_os_str().is_empty()) {
            warnings.push(tr("Strip {} has a tram track without a rail texture", "У полосы {} путь трамвая без текстуры рельсов").replace("{}", &number));
        }
        if let Some(uv) = strip.uv() {
            if ![Some(uv.v), Some(uv.inner_top), Some(uv.outer_top), uv.inner_bottom, uv.outer_bottom]
                .into_iter().flatten().all(f32::is_finite)
            {
                warnings.push(tr("Strip UV values must be finite", "Координаты UV полосы должны быть конечными").into());
            }
        }
    }
    warnings
}

/// Each strip's left and right edges, accumulated from its actual width.
pub fn positions(strips: &[Strip]) -> Vec<(f32, f32)> {
    let roadway: f32 = strips
        .iter()
        .filter(|s| s.is_roadway())
        .map(Strip::width)
        .sum();
    let before: f32 = strips
        .iter()
        .take_while(|s| !s.is_roadway())
        .map(Strip::width)
        .sum();
    let mut x = -roadway / 2.0 - before;
    strips
        .iter()
        .map(|s| {
            let start = x;
            x += s.width();
            (start, x)
        })
        .collect()
}

pub fn roadway_width(strips: &[Strip]) -> f32 {
    strips
        .iter()
        .filter(|s| s.is_roadway())
        .map(Strip::width)
        .sum()
}

pub fn canvas_width(strips: &[Strip]) -> f32 {
    strips
        .iter()
        .filter(|s| s.is_roadway())
        .filter(|s| !s.cuts_canvas())
        .map(Strip::width)
        .sum::<f32>()
        .max(0.5)
}

pub fn roadway_u(strips: &[Strip], x: f32) -> f32 {
    let mut used = x + roadway_width(strips) / 2.0;
    let mut removed = 0.0;
    for (strip, (lo, _)) in strips.iter().zip(positions(strips)) {
        if strip.cuts_canvas() {
            let width = strip.width();
            used -= (x - lo).clamp(0.0, width.max(0.0));
            removed += width;
        }
    }
    used / (roadway_width(strips) - removed).max(0.1)
}

/// Boundaries of the divider between the two directional lane groups.
pub fn median_edges(strips: &[Strip], left_hand: bool) -> (f32, f32) {
    let left_dir = if left_hand {
        Direction::Fwd
    } else {
        Direction::Back
    };
    let mut left_end = -roadway_width(strips) / 2.0;
    let mut right_start = roadway_width(strips) / 2.0;
    for (strip, (lo, hi)) in strips.iter().zip(positions(strips)) {
        if let Strip::Lane { dir, .. } = strip {
            if *dir == left_dir {
                left_end = hi;
            } else {
                right_start = lo;
                break;
            }
        }
    }
    (left_end, right_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(dir: Direction, width: f32) -> Strip {
        Strip::Lane {
            dir,
            width,
            bus_only: false,
            path_offset: 0.0, track: None, trolley_wire: false,
        }
    }

    #[test]
    fn widths_and_origin_exclude_bays_and_footways() {
        let strips = vec![
            Strip::Footway { uv: None, path_offset: 0.0,
                width: 2.0,
                tex: "side.png".into(),
                path: true,
                height: None,
            },
            Strip::BusBay { width: 3.0 },
            lane(Direction::Back, 3.0),
            Strip::Median { outer_height: None, uv: None,
                width: 2.0,
                raised: true,
                tex: "grass.png".into(),
                height: None, track: None,
            },
            lane(Direction::Fwd, 4.0),
            Strip::BusBay { width: 2.5 },
        ];
        assert_eq!(roadway_width(&strips), 9.0);
        assert_eq!(canvas_width(&strips), 7.0);
        assert_eq!(
            positions(&strips),
            vec![
                (-9.5, -7.5),
                (-7.5, -4.5),
                (-4.5, -1.5),
                (-1.5, 0.5),
                (0.5, 4.5),
                (4.5, 7.0)
            ]
        );
        assert_eq!(median_edges(&strips, false), (-1.5, 0.5));
        assert_eq!(roadway_u(&strips, -4.5), 0.0);
        assert_eq!(roadway_u(&strips, 4.5), 1.0);
        assert_eq!(roadway_u(&strips, -1.5), roadway_u(&strips, 0.5));
        assert!(warnings(&strips, 0.15).is_empty());
    }

    #[test]
    fn accepts_arbitrary_order_and_warns_about_invalid_values() {
        let foot = Strip::Footway { uv: None, width: 2.0, tex: PathBuf::new(), path: true, height: Some(-0.1), path_offset: 0.5 };
        let median = Strip::Median { outer_height: None, uv: None, width: 2.0, raised: true, tex: PathBuf::new(), height: None, track: None };
        assert!(warnings(&[foot.clone(), median, lane(Direction::Fwd, 3.0), foot, Strip::BusBay { width: 3.0 }, lane(Direction::Back, 3.0)], 0.15).is_empty());
        for strips in [vec![], vec![lane(Direction::Fwd, f32::NAN)], vec![lane(Direction::Fwd, -1.0)], vec![Strip::Lane { dir: Direction::Fwd, width: 3.0, bus_only: false, path_offset: 2.0, track: None, trolley_wire: false }], vec![lane(Direction::Fwd, 3.0), Strip::Footway { uv: None, width: 2.0, tex: PathBuf::new(), path: true, height: None, path_offset: 1.1 }]] {
            let spec = super::super::RoadSpec { strips, left_hand: Some(false), ..Default::default() };
            assert!(!spec.warnings().is_empty());
            assert_eq!(spec.sli(false).is_empty(), spec.strips.is_empty());
        }
    }

    #[test]
    fn a_specified_height_overrides_raised_and_the_kerb() {
        let foot = Strip::Footway { uv: None, path_offset: 0.0,
            width: 2.0,
            tex: PathBuf::new(),
            path: true,
            height: Some(0.30),
        };
        let raised = Strip::Median { outer_height: None, uv: None,
            width: 2.0,
            raised: true,
            tex: PathBuf::new(),
            height: Some(0.25), track: None,
        };
        assert_eq!(foot.height(0.15), 0.30);
        assert_eq!(raised.height(0.15), 0.25);
        // `raised` is ignored once a height is set.
        let level = Strip::Median { outer_height: None, uv: None,
            width: 2.0,
            raised: false,
            tex: PathBuf::new(),
            height: Some(0.25), track: None,
        };
        assert_eq!(level.height(0.15), 0.25);
        // Without a height the old behaviour holds.
        let plain = Strip::Median { outer_height: None, uv: None,
            width: 2.0,
            raised: false,
            tex: PathBuf::new(),
            height: None, track: None,
        };
        assert_eq!(plain.height(0.15), 0.10);
    }
}
