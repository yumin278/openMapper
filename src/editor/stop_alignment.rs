//! The Logic stop tool's placement-only alignment target.
use super::*;

pub(super) const DEFAULT_STOP_OFFSET: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopSnapKind {
    #[default]
    Car,
    Rail,
}

impl StopSnapKind {
    pub(super) fn path_kind(self) -> i32 {
        match self {
            Self::Car => 0,
            Self::Rail => 2,
        }
    }
}

impl Editor {
    /// Switching targets invalidates the previous Alt lock and placement preview.
    pub fn set_stop_snap_kind(&mut self, target: StopSnapKind) {
        if self.stop_snap_kind == target {
            return;
        }
        self.stop_snap_kind = target;
        self.stop_lateral = None;
        self.stop_hover_lane = None;
        self.stop_lateral_offset = DEFAULT_STOP_OFFSET;
        self.stop_twin = None;
        self.ghost_pos = None;
        self.align_guide = None;
    }
}

#[cfg(test)]
#[path = "stop_alignment_tests.rs"]
mod tests;
