//! A name made from the cross section: `{structure}_{lanes}[_tram]_W{width}_{section}[_{shift}]`.

use super::*;

fn cm(metres: f32) -> i64 {
    (metres * 100.0).round() as i64
}

impl RoadSpec {
    pub(crate) fn structure_code(&self) -> String {
        let mut structure = String::new();
        if self.deck.is_some() {
            structure.push_str("BR");
        }
        if let Some(shell) = &self.tunnel {
            structure.push_str(if shell.mode == TunnelMode::End { "TE" } else { "TN" });
        }
        structure
    }

    /// A name that tells the layout, in ASCII letters, digits, `_` and `-` only.
    pub fn layout_name(&self) -> String {
        let strips = self.effective_strips();
        let structure = self.structure_code();
        let (mut back, mut fwd) = (0, 0);
        for strip in strips.iter() {
            if let Strip::Lane { dir, .. } = strip {
                if *dir == Direction::Back { back += 1 } else { fwd += 1 }
            }
        }
        let lanes = match (back, fwd) {
            (0, 0) => "0x0".to_string(),
            (b, 0) => format!("OW{b}"),
            (0, f) => format!("OW{f}"),
            (b, f) => format!("{b}x{f}"),
        };
        let total: f32 = strips.iter().map(Strip::width).sum();
        let section = strips.iter().map(|strip| self.section_code(strip)).collect::<Vec<_>>().join("-");
        let mut name = String::new();
        if !structure.is_empty() {
            name.push_str(&structure);
            name.push('_');
        }
        name.push_str(&lanes);
        if strips.iter().any(|s| s.track().is_some()) {
            name.push_str("_tram");
        }
        let _ = write!(name, "_W{}_{section}", cm(total));
        if self.x_offset != 0.0 && self.x_offset.is_finite() {
            let _ = write!(name, "_X{}{}", if self.x_offset > 0.0 { 'R' } else { 'L' }, cm(self.x_offset.abs()));
        }
        name
    }

    fn section_code(&self, strip: &Strip) -> String {
        let t = if strip.track().is_some() { "t" } else { "" };
        let w = cm(strip.width());
        match strip {
            Strip::Lane { dir, bus_only, .. } => {
                let kind = if *bus_only { 'B' } else { 'L' };
                let side = if *dir == Direction::Back { 'b' } else { 'f' };
                format!("{kind}{side}{t}{w}")
            }
            Strip::BusBay { .. } => format!("P{w}"),
            Strip::Footway { .. } => format!("F{w}"),
            Strip::Median { outer_height, .. } => {
                let high = if strip.height(self.kerb) > 0.10 + 0.001 { "h" } else { "" };
                let sloped = if outer_height.is_some() { "s" } else { "" };
                format!("M{high}{sloped}{t}{w}")
            }
            Strip::CentreBarrier { .. } => format!("C{w}"),
            Strip::Barrier { kind: BarrierKind::A, .. } => "GA".into(),
            Strip::Barrier { kind: BarrierKind::B, .. } => "GB".into(),
        }
    }
}
