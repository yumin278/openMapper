//! Shared bridge and tunnel cross sections. Points run with the visible face on the left.

use super::*;
use crate::i18n::tr;

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Deck {}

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
    lamp_width, default_lamp_width, 0.4;
    lamp_drop, default_lamp_drop, 0.2;
    air_z, default_air_z, 6.9;
    air_width, default_air_width, 1.0;
}

pub(crate) type Point = (f32, f32, f32, f32);
pub(crate) type Face<'a> = (&'a Path, Point, Point);

fn profile<'a>(faces: &mut Vec<Face<'a>>, tex: &'a Path, v: f32, points: &[(f32, f32, f32)]) {
    for pair in points.windows(2) {
        let [(x0, y0, u0), (x1, y1, u1)] = [pair[0], pair[1]];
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

fn wall_rise(kind: WallFoot) -> f32 {
    match kind {
        WallFoot::Ramp => 1.1,
        WallFoot::Step => 0.85,
    }
}

fn midpoint(positions: &[(f32, f32)]) -> f32 {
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

pub(super) fn faces<'a>(
    spec: &'a RoadSpec,
    strips: &'a [Strip],
    positions: &[(f32, f32)],
) -> Vec<Face<'a>> {
    let centre = midpoint(positions);
    let mut faces = Vec::new();
    for (i, (strip, &(lo, hi))) in strips.iter().zip(positions).enumerate() {
        let left = i == 0;
        let outer = if left { lo } else { hi };
        let toward_centre = if left { outer - centre } else { centre - outer };
        match strip {
            Strip::Barrier { kind, tex } => {
                let (rail, deck) = match kind {
                    BarrierKind::A => (
                        [
                            (-0.75, 0.10, 2.63333),
                            (-0.5, 1.1, 2.56666),
                            (-0.2, 1.1, 2.51666),
                            (0.0, 0.25, 2.38333),
                        ],
                        [
                            (0.0, 0.25, 2.38333),
                            (0.0, -0.15, 2.33333),
                            (-0.5, -0.65, 2.25),
                            (toward_centre, -0.65, 0.0),
                        ],
                    ),
                    BarrierKind::B => (
                        [
                            (-0.5, 0.25, 0.80833),
                            (-0.3, 1.1, 0.93333),
                            (-0.2, 1.1, 0.95),
                            (0.0, 0.25, 0.825),
                        ],
                        [
                            (0.0, 0.25, 0.825),
                            (0.0, -0.15, 0.758),
                            (-0.5, -0.65, 0.675),
                            (toward_centre, -0.65, 0.0),
                        ],
                    ),
                };
                edge(&mut faces, tex, 0.167, outer, left, &rail);
                if spec.deck.is_some() {
                    edge(&mut faces, tex, 0.167, outer, left, &deck);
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
            }
            Strip::TunnelWall { kind, tex } => {
                let neighbor = if left {
                    strips.get(1)
                } else {
                    strips.get(i - 1)
                };
                let Some(neighbor) = neighbor else { continue };
                let h = neighbor.height(spec.kerb);
                let top = h + wall_rise(*kind);
                let ramp = [(-0.95, h, 1.0), (-0.2, h + 0.25, 0.6), (0.0, top, 0.17)];
                let step = [(-0.2, h, 0.6), (0.0, top, 0.17)];
                let foot: &[_] = match kind {
                    WallFoot::Ramp => &ramp,
                    WallFoot::Step => &step,
                };
                edge(&mut faces, tex, 0.2, outer, left, foot);
                if let Some(shell) = &spec.tunnel {
                    if shell.mode == TunnelMode::End {
                        edge(
                            &mut faces,
                            tex,
                            0.2,
                            outer,
                            left,
                            &[(0.0, top, 0.17), (shell.end_cap, top, 0.0)],
                        );
                        continue;
                    }
                    let y = shell.ceiling;
                    let cut = shell.chamfer;
                    let half_lamp = shell.lamp.map_or(0.0, |lamp| lamp.width / 2.0);
                    edge(
                        &mut faces,
                        &shell.wall_tex,
                        0.2,
                        outer,
                        left,
                        &[(0.0, top, 1.0), (0.0, y - cut, 0.03), (-cut, y, 0.0)],
                    );
                    let inner = toward_centre + half_lamp;
                    let (outer_u, inner_u) = if left { (1.0, 0.5) } else { (0.5, 1.0) };
                    edge(
                        &mut faces,
                        &shell.ceiling_tex,
                        0.1,
                        outer,
                        left,
                        &[(-cut, y, outer_u), (inner, y, inner_u)],
                    );
                }
            }
            _ => {}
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

pub(super) fn validate(spec: &RoadSpec, strips: &[Strip]) -> Result<(), String> {
    let at_height = |strip: Option<&Strip>, height: f32| {
        strip.is_some_and(|s| !s.is_structure() && (s.height(spec.kerb) - height).abs() <= 0.001)
    };
    let ends_match = |predicate: fn(&Strip) -> bool| {
        strips.first().is_some_and(predicate) && strips.last().is_some_and(predicate)
    };
    let mut wall_top = f32::NEG_INFINITY;
    for (i, strip) in strips.iter().enumerate() {
        if let Some(uv) = strip.uv() {
            if ![
                Some(uv.v),
                Some(uv.inner_top),
                Some(uv.outer_top),
                uv.inner_bottom,
                uv.outer_bottom,
            ]
            .into_iter()
            .flatten()
            .all(f32::is_finite)
            {
                return Err(tr(
                    "Strip UV values must be finite",
                    "Координаты UV полосы должны быть конечными",
                )
                .into());
            }
        }
        let before = i.checked_sub(1).and_then(|j| strips.get(j));
        let after = strips.get(i + 1);
        let neighbor = if i == 0 { after } else { before };
        if matches!(strip, Strip::Barrier { .. } | Strip::TunnelWall { .. })
            && (before.is_some() && after.is_some() || !neighbor.is_some_and(|s| !s.is_structure()))
        {
            return Err(tr(
                "Barriers and tunnel walls require an outside edge and a surface beside them",
                "Ограждения и стены тоннеля должны примыкать к поверхности с внешней стороны",
            )
            .into());
        }
        match strip {
            Strip::Barrier { kind, .. } => {
                let height = if *kind == BarrierKind::A { 0.10 } else { 0.25 };
                if !at_height(neighbor, height) {
                    return Err(tr(
                        "Barrier A needs a 0.10 m neighbour and B needs a 0.25 m neighbour",
                        "Ограждению A нужна соседняя полоса высотой 0,10 м, а B — 0,25 м",
                    )
                    .into());
                }
            }
            Strip::CentreBarrier { .. }
                if !at_height(before, ROAD_H) || !at_height(after, ROAD_H) =>
            {
                return Err(tr(
                    "A centre barrier needs a 0.10 m surface on both sides",
                    "Центральному ограждению нужны полосы высотой 0,10 м с обеих сторон",
                )
                .into());
            }
            Strip::TunnelWall { kind, .. } => {
                if let Some(neighbor) = neighbor {
                    wall_top = wall_top.max(neighbor.height(spec.kerb) + wall_rise(*kind));
                }
            }
            _ => {}
        }
    }
    if spec.deck.is_some() && !ends_match(|s| matches!(s, Strip::Barrier { .. })) {
        return Err(tr(
            "A bridge deck needs a barrier at each edge",
            "Мостовому настилу нужны ограждения по краям",
        )
        .into());
    }
    if let Some(shell) = &spec.tunnel {
        if !ends_match(|s| matches!(s, Strip::TunnelWall { .. })) {
            return Err(tr(
                "A tunnel shell needs a tunnel wall at each edge",
                "Оболочке тоннеля нужны стены по краям",
            )
            .into());
        }
        let positive = |v: f32| v.is_finite() && v > 0.0;
        let nonnegative = |v: f32| v.is_finite() && v >= 0.0;
        let valid = match shell.mode {
            TunnelMode::End => nonnegative(shell.end_cap),
            TunnelMode::Full => {
                let half_width = strips.iter().map(Strip::width).sum::<f32>() / 2.0;
                shell.ceiling.is_finite()
                    && nonnegative(shell.chamfer)
                    && shell.ceiling - shell.chamfer > wall_top
                    && half_width > shell.chamfer + shell.lamp.map_or(0.0, |lamp| lamp.width / 2.0)
                    && shell.lamp.is_none_or(|lamp| {
                        positive(lamp.width)
                            && nonnegative(lamp.drop)
                            && shell.ceiling - lamp.drop > wall_top
                    })
                    && shell
                        .air_path
                        .is_none_or(|air| air.z.is_finite() && positive(air.width))
            }
        };
        if !valid {
            return Err(tr(
                "The tunnel dimensions are invalid",
                "Недопустимые размеры тоннеля",
            )
            .into());
        }
    }
    Ok(())
}
