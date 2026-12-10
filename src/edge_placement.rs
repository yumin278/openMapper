//! Cross-section arithmetic for placing one spline beside another.

/// An extent in the coordinate frame of a spline, measured to its right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub min: f64,
    pub max: f64,
}

impl Extent {
    /// Transform an extent into a frame whose right axis points the other way when
    /// exactly one of `reverse` and `mirror` is set.
    pub fn transformed(self, reverse: bool, mirror: bool) -> Self {
        if reverse ^ mirror {
            Self { min: -self.max, max: -self.min }
        } else {
            self
        }
    }

    /// Offsets of the target origin to either side of this source extent.
    pub fn offsets(self, target: Self, gap: f64) -> (f64, f64) {
        (self.min - target.max - gap, self.max - target.min + gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_and_mirror_are_independent() {
        let source = Extent { min: -5.0, max: 5.0 };
        let target = Extent { min: 0.0, max: 3.0 };
        for (reverse, mirror, expected) in [
            (false, false, (-8.0, 5.0)),
            (true, false, (-5.0, 8.0)),
            (false, true, (-5.0, 8.0)),
            (true, true, (-8.0, 5.0)),
        ] {
            assert_eq!(source.offsets(target.transformed(reverse, mirror), 0.0), expected);
        }
    }

    #[test]
    fn asymmetric_source_and_gap_are_respected() {
        let source = Extent { min: -2.0, max: 5.0 }.transformed(false, true);
        let target = Extent { min: -1.0, max: 3.0 };
        assert_eq!(source.offsets(target, 0.5), (-8.5, 3.5));
    }

    #[test]
    fn centered_target_is_unchanged_by_transform() {
        let source = Extent { min: -5.0, max: 5.0 };
        let target = Extent { min: -1.5, max: 1.5 };
        for reverse in [false, true] {
            for mirror in [false, true] {
                assert_eq!(source.offsets(target.transformed(reverse, mirror), 0.0), (-6.5, 6.5));
            }
        }
    }
}
