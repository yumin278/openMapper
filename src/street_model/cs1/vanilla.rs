//! CS1 Vanilla road markings, ported from Blank Road Builder's Vanilla style.
//!
//! Source: https://github.com/asventura96/CSBlankRoadBuilder
//! Commit: bdf0bc34d83e05859792c7f0ff247abaa68c6279
//! (LaneType.cs, BuilderLaneInfo.cs, MarkingsUtil.cs, Styles/Vanilla.cs)
//!
//! MIT License
//!
//! Copyright (c) 2022 Nick Morrison
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

use super::Lane;
use crate::road_maker::{Marking, MarkStyle};

// LaneType flags (Blank RoadBuilder/ThumbnailMaker/LaneType.cs).
const LANE_FILLER: u32 = 1;
const LANE_CURB: u32 = 2;
const LANE_PEDESTRIAN: u32 = 4;
const LANE_BIKE: u32 = 16;
const LANE_CAR: u32 = 32;
const LANE_TRAM: u32 = 64;
const LANE_BUS: u32 = 128;
const LANE_TROLLEY: u32 = 256;
const LANE_EMERGENCY: u32 = 512;
const LANE_PARKING: u32 = 2048;

// GenericMarkingType flags (Blank RoadBuilder/Domain/GenericMarkingType.cs).
const MARK_NONE: u32 = 0;
const MARK_NORMAL: u32 = 1;
const MARK_FLIPPED: u32 = 2;
const MARK_END: u32 = 4;
const MARK_HARD: u32 = 8;
const MARK_SOFT: u32 = 16;
const MARK_PARKING: u32 = 32;
const MARK_BIKE: u32 = 64;

/// One resolved physical strip fed from `cs1.rs`.
#[derive(Clone, Copy)]
pub(super) struct Band<'a> {
    /// The original CS1 lane entries merged into this strip: one normally, the
    /// shared entries at the same x for a combined lane (for example Car and
    /// Tram), or a synthetic None lane for a flat median inserted into a gap.
    /// The first entry supplies the direction; all entries' Type flags are
    /// unioned.
    pub(super) lanes: &'a [Lane],
    /// Whether this strip is a raised pedestrian/filler band (real or merged).
    pub(super) raised: bool,
    /// Resolved strip edges in CS1 way-axis coordinates, left to right.
    pub(super) lo: f32,
    pub(super) hi: f32,
}

impl<'a> Band<'a> {
    pub(super) fn new(lanes: &'a [Lane], raised: bool, lo: f32, hi: f32) -> Self {
        Self { lanes, raised, lo, hi }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaneDirection {
    Both,
    Backwards,
    Forward,
    None,
}

impl LaneDirection {
    fn from_lane(lanes: &[Lane]) -> Self {
        match lanes.first().map(|l| l.dir) {
            Some('F') => Self::Forward,
            Some('B') => Self::Backwards,
            Some('2') => Self::Both,
            Some('0') | None => Self::None,
            Some(_) => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Unknown,
    Filler,
    Pedestrian,
    Parking,
    Vehicle,
    Bike,
    Tram,
}

impl Category {
    fn code(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::Filler => 1,
            Self::Pedestrian => 2,
            Self::Parking => 3,
            Self::Vehicle => 4,
            Self::Bike => 64,
            Self::Tram => 128,
        }
    }
}

#[derive(Clone, Copy)]
struct RoadLane {
    lane_type: u32,
    direction: LaneDirection,
    lo: f32,
    hi: f32,
}

impl RoadLane {
    fn category(self) -> Category {
        let ty = self.lane_type;
        if ty == LANE_FILLER || ty == LANE_CURB {
            Category::Filler
        } else if ty == LANE_BIKE {
            Category::Bike
        } else if ty == LANE_PEDESTRIAN {
            Category::Pedestrian
        } else if ty == LANE_PARKING {
            Category::Parking
        } else if ty & LANE_TRAM != 0 {
            Category::Tram
        } else if ty & (LANE_CAR | LANE_BUS | LANE_TROLLEY | LANE_EMERGENCY) != 0 {
            Category::Vehicle
        } else {
            Category::Unknown
        }
    }
}

fn vehicle_flags(lane: &Lane, include_car: bool) -> u32 {
    let has = |name: &str| lane.vehicles.iter().any(|v| v == name);
    let mut ty = 0;
    if include_car && has("Car") {
        ty |= LANE_CAR;
    }
    if has("Tram") {
        ty |= LANE_TRAM;
    }
    if has("Trolleybus") {
        ty |= LANE_TROLLEY;
    }
    if has("Bicycle") {
        ty |= LANE_BIKE;
    }
    ty
}

/// Convert the original CS1 entries of one strip into BRB LaneType flags.
fn lane_type(lanes: &[Lane]) -> u32 {
    if lanes.is_empty() {
        // A marking-type median inserted between two lanes is a Filler band.
        return LANE_FILLER;
    }
    let mut ty = 0;
    for lane in lanes {
        ty |= match lane.kind.as_str() {
            "Pedestrian" => LANE_PEDESTRIAN,
            "Parking" => LANE_PARKING,
            "None" => LANE_FILLER,
            "Vehicle" => vehicle_flags(lane, true),
            "TransportVehicle" => {
                // Bus and Car are distinct LaneType flags in BRB: a
                // TransportVehicle/Car lane is Bus (not Car), so the
                // Bus/Car boundary uses the Hard marking. Tram, Trolleybus
                // and Bicycle flags still apply when present.
                let mut ty = vehicle_flags(lane, false);
                if lane.vehicles.iter().any(|v| v == "Car") {
                    ty |= LANE_BUS;
                }
                ty
            }
            _ => 0,
        };
    }
    ty
}

/// Turn resolved bands into the physical BRB list, inserting zero-width Curb
/// lanes wherever a raised band meets a surface/flat band.
fn road_lanes(bands: &[Band<'_>]) -> Vec<RoadLane> {
    let mut lanes = Vec::with_capacity(bands.len() * 2);
    let mut previous: Option<(f32, bool)> = None;
    for band in bands {
        let lane_type = lane_type(band.lanes);
        let raised = band.raised || lane_type & LANE_PEDESTRIAN != 0;
        if let Some((prev_hi, prev_raised)) = previous {
            if prev_raised != raised {
                let boundary = if raised { band.lo } else { prev_hi };
                lanes.push(RoadLane {
                    lane_type: LANE_CURB,
                    direction: LaneDirection::None,
                    lo: boundary,
                    hi: boundary,
                });
            }
        }
        lanes.push(RoadLane {
            lane_type,
            direction: LaneDirection::from_lane(band.lanes),
            lo: band.lo,
            hi: band.hi,
        });
        previous = Some((band.hi, raised));
    }
    lanes
}

/// The C# `GenerateLaneMarkings` loop for one lane (including a virtual Curb).
fn generate_lane_markings(lanes: &[RoadLane], index: usize) -> Vec<(f32, u32)> {
    let lane = lanes[index];
    let current = lane.category();
    let physical_left = index.checked_sub(1);
    let physical_right = lanes.get(index + 1).map(|_| index + 1);
    let (left, right) = if lane.direction == LaneDirection::Backwards {
        (physical_right, physical_left)
    } else {
        (physical_left, physical_right)
    };
    let left_lane = left.map(|i| lanes[i]);
    let right_lane = right.map(|i| lanes[i]);
    let left_category = left_lane.map(RoadLane::category).unwrap_or(Category::Unknown);
    let right_category = right_lane.map(RoadLane::category).unwrap_or(Category::Unknown);

    let mut out = Vec::new();
    let mut add = |r: bool, marking: u32| {
        let neighbor = if r { right_lane } else { left_lane };
        // BufferWidth is always 0 for CS1, so lines directly against a
        // virtual Curb are suppressed.
        let marking = if neighbor.is_some_and(|n| n.lane_type == LANE_CURB) {
            MARK_NONE
        } else {
            marking
        };
        if marking == MARK_NONE {
            return;
        }
        let x = if r == (lane.direction != LaneDirection::Backwards) {
            lane.hi
        } else {
            lane.lo
        };
        out.push((x, marking));
    };

    if matches!(current, Category::Vehicle | Category::Bike | Category::Tram) {
        if right_category != current
            && (right_category.code() <= Category::Pedestrian.code()
                || right_lane.map(|l| l.direction) != left_lane.map(|l| l.direction))
        {
            add(true, MARK_END);
        }
        if left_category != current && left_category != Category::Parking {
            let marking = if current != Category::Vehicle {
                MARK_END
            } else if left_lane.map(|l| l.direction) == Some(lane.direction) {
                MARK_NORMAL | MARK_HARD
            } else {
                MARK_FLIPPED | MARK_END
            };
            add(false, marking);
        }
    }

    if current == Category::Parking {
        if left_category == Category::Vehicle {
            add(false, MARK_PARKING);
        }
        if right_category == Category::Vehicle {
            add(true, MARK_PARKING);
        }
    } else {
        if current == left_category
            && left_lane.map(|l| l.direction) != Some(lane.direction)
            && lane.direction != LaneDirection::Backwards
        {
            let marking = MARK_FLIPPED
                | if current == Category::Vehicle {
                    MARK_HARD
                } else {
                    current.code()
                };
            add(false, marking);
        }
        if current == left_category && left_lane.map(|l| l.direction) == Some(lane.direction) {
            let marking = MARK_NORMAL
                | if current == Category::Vehicle {
                    let left_type = left_lane.map(|l| l.lane_type).unwrap_or(0);
                    let right_type = lane.lane_type;
                    let overlap = left_type & right_type;
                    if overlap == right_type || overlap == left_type {
                        MARK_SOFT
                    } else {
                        MARK_HARD
                    }
                } else {
                    current.code()
                };
            add(false, marking);
        }
    }

    out
}

fn insert_point(points: &mut Vec<(f32, u32)>, x: f32, marking: u32) {
    if marking == MARK_NONE {
        return;
    }
    if let Some((_, existing)) = points
        .iter_mut()
        .find(|(point_x, _)| (*point_x - x).abs() <= 1e-4)
    {
        if marking > *existing {
            *existing = marking;
        }
    } else {
        points.push((x, marking));
    }
}

#[derive(Clone, Copy)]
struct LineStyle {
    style: MarkStyle,
    width: f32,
    dash: f32,
    gap: f32,
    spacing: Option<f32>,
}

impl LineStyle {
    const fn solid(width: f32) -> Self {
        Self {
            style: MarkStyle::Solid,
            width,
            dash: 0.0,
            gap: 0.0,
            spacing: Some(0.15),
        }
    }

    const fn dashed(width: f32, dash: f32, gap: f32) -> Self {
        Self {
            style: MarkStyle::Dashed,
            width,
            dash,
            gap,
            spacing: Some(0.15),
        }
    }

    const fn double(width: f32, spacing: f32) -> Self {
        Self {
            style: MarkStyle::Double,
            width,
            dash: 0.0,
            gap: 0.0,
            spacing: Some(spacing),
        }
    }
}

struct StyleTable {
    color: [u8; 3],
    lines: &'static [(u32, LineStyle)],
}

impl StyleTable {
    fn line(&self, marking: u32) -> Option<LineStyle> {
        self.lines
            .iter()
            .find(|(flags, _)| *flags == marking)
            .map(|(_, style)| *style)
    }
}

const VANILLA_WHITE: [u8; 3] = [200, 200, 200];

// Blank RoadBuilder/Util/Markings/Styles/Vanilla.cs, MarkingType.AN.
const VANILLA_LINES: &[(u32, LineStyle)] = &[
    (MARK_END, LineStyle::solid(0.15)),
    (MARK_END | MARK_FLIPPED, LineStyle::solid(0.15)),
    (MARK_HARD | MARK_NORMAL, LineStyle::solid(0.15)),
    (MARK_HARD | MARK_FLIPPED, LineStyle::double(0.15, 0.15)),
    (MARK_SOFT | MARK_NORMAL, LineStyle::dashed(0.15, 1.5, 2.0)),
    (MARK_BIKE | MARK_FLIPPED, LineStyle::dashed(0.15, 0.75, 1.0)),
    // A parking strip is not evidence of paint. Leave MARK_PARKING unstyled
    // after priority resolution so a competing End cannot replace it either.
];

const VANILLA: StyleTable = StyleTable {
    color: VANILLA_WHITE,
    lines: VANILLA_LINES,
};

/// Generate the BRB Vanilla markings for resolved CS1 bands.
///
/// `x_offset` is `RoadSpec::x_offset`: band boundaries are converted to
/// `Marking.x` coordinates (roadway centre 0, right positive) as
/// `boundary - x_offset`. Results are sorted left to right and duplicate
/// boundaries keep the numerically largest GenericMarkingType, as BRB does.
pub(super) fn markings(bands: &[Band<'_>], x_offset: f32) -> Vec<Marking> {
    markings_with_style(bands, x_offset, &VANILLA)
}

fn markings_with_style(bands: &[Band<'_>], x_offset: f32, style: &StyleTable) -> Vec<Marking> {
    let lanes = road_lanes(bands);
    let mut points = Vec::new();

    for index in 0..lanes.len() {
        for (x, marking) in generate_lane_markings(&lanes, index) {
            insert_point(&mut points, x, marking);
        }
    }

    // BRB swaps logical left/right for Backwards lanes and only emits
    // Flipped from a lane whose direction is not Backwards. In the CS1 BUS
    // cross-section the forward carriageway is physically on the left and
    // the backward carriageway on the right: the centre F/B boundary lies on
    // the logical right of both cars, so the literal C# port emits nothing
    // there. Mirror that missing case for Vehicle lanes: adjacent Vehicle
    // lanes with a Forward left lane and a Backwards right lane
    // get Flipped|Hard (the centre double solid line
    // required by the BUS regression).
    for pair in lanes.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if left.category() == Category::Vehicle
            && right.category() == Category::Vehicle
            && right.direction == LaneDirection::Backwards
            && left.direction == LaneDirection::Forward
        {
            insert_point(&mut points, left.hi, MARK_FLIPPED | MARK_HARD);
        }
    }

    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points
        .into_iter()
        .filter_map(|(x, marking)| {
            let line = style.line(marking)?;
            Some(Marking {
                x: x - x_offset,
                style: line.style,
                color: style.color,
                width: line.width,
                dash: line.dash,
                gap: line.gap,
                spacing: line.spacing,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn single_bands(lanes: &[Lane]) -> Vec<Band<'_>> {
        lanes
            .iter()
            .map(|lane| {
                let raised = lane.kind == "Pedestrian" || lane.kind == "None";
                Band::new(
                    std::slice::from_ref(lane),
                    raised,
                    lane.x - lane.width / 2.0,
                    lane.x + lane.width / 2.0,
                )
            })
            .collect()
    }

    #[test]
    fn only_opposing_bikes_get_the_short_dashes() {
        let lanes = parse("Vehicle/Bicycle/B/-1/2;Vehicle/Bicycle/F/1/2;Vehicle/Bicycle/F/3/2").unwrap();
        let lines = markings(&single_bands(&lanes), 0.);
        let centre = lines.iter().find(|m| m.x == 0.).unwrap();
        assert_eq!((centre.style, centre.dash, centre.gap), (MarkStyle::Dashed, 0.75, 1.));
        assert!(lines.iter().all(|m| m.x != 2.));
    }

    #[test]
    fn shared_lane_unions_flags_and_takes_tram_category() {
        let lanes = parse("Vehicle/Car/F/-1.5/3;Vehicle/Tram/F/-1.5/3").unwrap();
        assert_eq!(lane_type(&lanes), LANE_CAR | LANE_TRAM);
        let road = road_lanes(&[Band::new(&lanes, false, -3.0, 0.0)]);
        assert_eq!(road[0].category(), Category::Tram);

        let bus = parse("TransportVehicle/Car/F/-1.5/3").unwrap();
        assert_eq!(lane_type(&bus), LANE_BUS);

        let synthetic = road_lanes(&[Band::new(&[], false, 0.0, 4.0)]);
        assert_eq!(synthetic[0].lane_type, LANE_FILLER);
    }
}
