//! Shared bridge and tunnel cross sections. Points run with the visible face on the left.

use super::*;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deck {
    #[serde(default, skip_serializing_if = "empty_texture")]
    pub tex: PathBuf,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TunnelMode {
    #[default]
    Full,
    End,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TunnelShell {
    #[serde(default, skip_serializing_if = "full")]
    pub mode: TunnelMode,
    #[serde(default = "ceiling", skip_serializing_if = "default_ceiling")]
    pub ceiling: f32,
    #[serde(default = "chamfer", skip_serializing_if = "default_chamfer")]
    pub chamfer: f32,
    #[serde(default, skip_serializing_if = "empty_texture")]
    pub wall_tex: PathBuf,
    #[serde(default, skip_serializing_if = "empty_texture")]
    pub foot_tex: PathBuf,
    #[serde(default = "foot_run", skip_serializing_if = "default_foot_run")]
    pub foot_run: f32,
    #[serde(default = "foot_rise", skip_serializing_if = "default_foot_rise")]
    pub foot_rise: f32,
    #[serde(default, skip_serializing_if = "empty_texture")]
    pub ceiling_tex: PathBuf,
    #[serde(default, skip_serializing_if = "empty_texture")]
    pub lamp_tex: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lamp: Option<Lamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_path: Option<AirPath>,
    #[serde(default = "end_cap", skip_serializing_if = "default_end_cap")]
    pub end_cap: f32,
}

impl Default for TunnelShell {
    fn default() -> Self {
        Self {
            mode: TunnelMode::Full,
            ceiling: ceiling(),
            chamfer: chamfer(),
            wall_tex: PathBuf::new(),
            foot_tex: PathBuf::new(),
            foot_run: foot_run(),
            foot_rise: foot_rise(),
            ceiling_tex: PathBuf::new(),
            lamp_tex: PathBuf::new(),
            lamp: None,
            air_path: None,
            end_cap: end_cap(),
        }
    }
}

fn full(mode: &TunnelMode) -> bool {
    *mode == TunnelMode::Full
}
fn empty_texture(path: &Path) -> bool {
    path.as_os_str().is_empty()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lamp {
    #[serde(default = "lamp_width", skip_serializing_if = "default_lamp_width")]
    pub width: f32,
    #[serde(default = "lamp_drop", skip_serializing_if = "default_lamp_drop")]
    pub drop: f32,
}

impl Default for Lamp {
    fn default() -> Self {
        Self {
            width: lamp_width(),
            drop: lamp_drop(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AirPath {
    #[serde(default = "air_z", skip_serializing_if = "default_air_z")]
    pub z: f32,
    #[serde(default = "air_width", skip_serializing_if = "default_air_width")]
    pub width: f32,
}

impl Default for AirPath {
    fn default() -> Self {
        Self {
            z: air_z(),
            width: air_width(),
        }
    }
}

macro_rules! scalar_defaults {
    ($($name:ident, $check:ident, $value:expr);+ $(;)?) => {
        $(
            fn $name() -> f32 { $value }
            fn $check(value: &f32) -> bool { *value == $name() }
        )+
    };
}

scalar_defaults! {
    ceiling, default_ceiling, 5.1;
    chamfer, default_chamfer, 0.1;
    end_cap, default_end_cap, 0.5;
    foot_run, default_foot_run, 0.2;
    foot_rise, default_foot_rise, 0.85;
    lamp_width, default_lamp_width, 0.4;
    lamp_drop, default_lamp_drop, 0.2;
    air_z, default_air_z, 6.9;
    air_width, default_air_width, 1.0;
}

pub(crate) type Point = (f32, f32, f32, f32);
pub(crate) type Face<'a> = (&'a Path, Point, Point);

fn profile<'a>(faces: &mut Vec<Face<'a>>, tex: &'a Path, v: f32, points: &[(f32, f32, f32)]) {
    for pair in points.windows(2) {
        let &[(x0, y0, u0), (x1, y1, u1)] = pair else {
            continue;
        };
        if (x0, y0) != (x1, y1) {
            faces.push((tex, (x0, y0, u0, v), (x1, y1, u1, v)));
        }
    }
}

/// Place an outside-edge profile defined in right-side offsets. Reflection reverses winding.
fn edge<'a>(
    faces: &mut Vec<Face<'a>>,
    tex: &'a Path,
    v: f32,
    outer: f32,
    left: bool,
    offsets: &[(f32, f32, f32)],
) {
    let mut points: Vec<_> = offsets
        .iter()
        .map(|&(dx, y, u)| (if left { outer - dx } else { outer + dx }, y, u))
        .collect();
    if left {
        points.reverse();
    }
    profile(faces, tex, v, &points);
}

pub(crate) fn midpoint(positions: &[(f32, f32)]) -> f32 {
    match (positions.first(), positions.last()) {
        (Some(&(lo, _)), Some(&(_, hi))) => (lo + hi) / 2.0,
        _ => 0.0,
    }
}

pub(super) fn air_path(spec: &RoadSpec, positions: &[(f32, f32)]) -> Option<(f32, AirPath)> {
    let shell = spec
        .tunnel
        .as_ref()
        .filter(|shell| shell.mode == TunnelMode::Full)?;
    Some((midpoint(positions), shell.air_path?))
}

/// Join the foot to its neighbour, with the visible face looking toward the lower side.
fn join<'a>(
    faces: &mut Vec<Face<'a>>,
    tex: &'a Path,
    x: f32,
    foot: f32,
    u: f32,
    neighbour: f32,
    neighbour_left: bool,
) {
    if (neighbour - foot).abs() <= 1e-6 {
        return;
    }
    let mut points = [
        (x, foot, u),
        (x, neighbour, u - (neighbour - foot).abs() / 6.0),
    ];
    // From the left strip to the right strip, rising faces look left and falling faces look right.
    if neighbour_left {
        points.reverse();
    }
    profile(faces, tex, 0.167, &points);
}

fn bridge_edge<'a>(
    faces: &mut Vec<Face<'a>>,
    deck: &'a Deck,
    strip: &'a Strip,
    outer: f32,
    left: bool,
    h: f32,
    centre: f32,
) {
    let end = if left { outer - centre } else { centre - outer };
    let (tex, points) = match strip {
        Strip::Barrier {
            kind: BarrierKind::A,
            tex,
        } => (
            tex,
            [
                (0.0, 0.25, 2.38333),
                (0.0, -0.15, 2.33333),
                (-0.5, -0.65, 2.25),
                (end, -0.65, 0.0),
            ],
        ),
        Strip::Barrier {
            kind: BarrierKind::B,
            tex,
        } => (
            tex,
            [
                (0.0, 0.25, 0.825),
                (0.0, -0.15, 0.758),
                (-0.5, -0.65, 0.675),
                (end, -0.65, 0.0),
            ],
        ),
        _ => {
            let vertical = (h + 0.15).abs();
            let bevel = vertical + 0.5_f32.hypot(0.5);
            (
                &deck.tex,
                [
                    (0.0, h, 0.0),
                    (0.0, -0.15, vertical / 6.0),
                    (-0.5, -0.65, bevel / 6.0),
                    (end, -0.65, (bevel + (end + 0.5).abs()) / 6.0),
                ],
            )
        }
    };
    edge(faces, tex, 0.167, outer, left, &points);
}

fn tunnel_edge<'a>(
    faces: &mut Vec<Face<'a>>,
    shell: &'a TunnelShell,
    outer: f32,
    left: bool,
    h: f32,
    centre: f32,
) {
    let top = h + shell.foot_rise;
    let run = shell.foot_run;
    edge(
        faces,
        &shell.foot_tex,
        0.2,
        outer,
        left,
        &[(0.0, h, 0.6), (run, top, 0.17)],
    );

    let wall = if left { outer - run } else { outer + run };
    if shell.mode == TunnelMode::End {
        edge(
            faces,
            &shell.foot_tex,
            0.2,
            wall,
            left,
            &[(0.0, top, 0.17), (shell.end_cap, top, 0.0)],
        );
        return;
    }
    let y = shell.ceiling;
    let cut = shell.chamfer;
    edge(
        faces,
        &shell.wall_tex,
        0.2,
        wall,
        left,
        &[(0.0, top, 1.0), (0.0, y - cut, 0.03), (-cut, y, 0.0)],
    );
    let half_lamp = shell.lamp.map_or(0.0, |lamp| lamp.width / 2.0);
    let inner = (if left { wall - centre } else { centre - wall }) + half_lamp;
    let (outer_u, inner_u) = if left { (1.0, 0.5) } else { (0.5, 1.0) };
    edge(
        faces,
        &shell.ceiling_tex,
        0.1,
        wall,
        left,
        &[(-cut, y, outer_u), (inner, y, inner_u)],
    );
}

pub(super) fn faces<'a>(
    spec: &'a RoadSpec,
    strips: &'a [Strip],
    positions: &[(f32, f32)],
) -> Vec<Face<'a>> {
    let centre = midpoint(positions);
    let mut faces = Vec::new();
    let section = strips.iter().zip(positions);
    let heights = |strip: &Strip, bounds| strip.edge_heights(bounds, spec.kerb, centre);
    for (left, endpoint) in [
        (true, section.clone().next()),
        (false, section.clone().next_back()),
    ] {
        let Some((strip, &(lo, hi))) = endpoint else {
            continue;
        };
        let (a, b) = heights(strip, (lo, hi));
        let (outer, h) = if left { (lo, a) } else { (hi, b) };
        if let Some(deck) = &spec.deck {
            bridge_edge(&mut faces, deck, strip, outer, left, h, centre);
        }
        if let Some(shell) = &spec.tunnel {
            tunnel_edge(&mut faces, shell, outer, left, h, centre);
        }
    }
    for (i, (strip, &(lo, hi))) in section.enumerate() {
        let left = Strip::is_left_of((lo, hi), centre);
        let outer = if left { lo } else { hi };
        let neighbour = |on_left: bool| {
            let index = if on_left { i.checked_sub(1)? } else { i + 1 };
            let (a, b) = heights(strips.get(index)?, *positions.get(index)?);
            Some(if on_left { b } else { a })
        };
        match strip {
            Strip::Barrier { kind, tex } => {
                let foot = kind.foot();
                let (inner_u, rail) = match kind {
                    BarrierKind::A => (
                        2.63333,
                        [
                            (-0.75, foot, 2.63333),
                            (-0.5, 1.1, 2.56666),
                            (-0.2, 1.1, 2.51666),
                            (0.0, 0.25, 2.38333),
                        ],
                    ),
                    BarrierKind::B => (
                        0.80833,
                        [
                            (-0.5, foot, 0.80833),
                            (-0.3, 1.1, 0.93333),
                            (-0.2, 1.1, 0.95),
                            (0.0, 0.25, 0.825),
                        ],
                    ),
                };
                edge(&mut faces, tex, 0.167, outer, left, &rail);
                if let Some(h) = neighbour(!left) {
                    join(
                        &mut faces,
                        tex,
                        if left { hi } else { lo },
                        foot,
                        inner_u,
                        h,
                        !left,
                    );
                }
            }
            Strip::CentreBarrier { tex } => {
                let c = (lo + hi) / 2.0;
                profile(
                    &mut faces,
                    tex,
                    0.167,
                    &[
                        (lo, 0.10, 0.55),
                        (c - 0.5, 0.25, 0.216667),
                        (c - 0.3, 1.1, 0.05),
                        (c, 1.1, 0.0),
                        (c + 0.3, 1.1, 0.05),
                        (c + 0.5, 0.25, 0.216667),
                        (hi, 0.10, 0.55),
                    ],
                );
                for (on_left, x) in [(true, lo), (false, hi)] {
                    if let Some(h) = neighbour(on_left) {
                        join(&mut faces, tex, x, 0.10, 0.55, h, on_left);
                    }
                }
            }
            _ => {}
        }
    }
    for (x, z, track) in tram::tracks(spec, strips, positions) {
        for rail in [&tram::LEFT_RAIL, &tram::RIGHT_RAIL] {
            let points: Vec<_> = rail.iter().map(|&(dx, dy, u)| (x + dx, z + dy, u)).collect();
            profile(&mut faces, &track.rail_tex, tram::RAIL_V, &points);
        }
    }
    if let Some(shell) = spec
        .tunnel
        .as_ref()
        .filter(|shell| shell.mode == TunnelMode::Full)
    {
        if let Some(lamp) = shell.lamp {
            let (l, r) = (centre - lamp.width / 2.0, centre + lamp.width / 2.0);
            let y = shell.ceiling;
            profile(
                &mut faces,
                &shell.lamp_tex,
                0.4,
                &[
                    (r, y, 0.0),
                    (r, y - lamp.drop, 1.0 / 3.0),
                    (l, y - lamp.drop, 2.0 / 3.0),
                    (l, y, 1.0),
                ],
            );
        }
    }
    faces
}
