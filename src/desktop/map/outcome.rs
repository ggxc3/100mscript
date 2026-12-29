//! Shared result classification for both renderers.
use super::Reading;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Good,
    Partial,
    Poor,
    Gap,
    Measured,
}
impl Outcome {
    pub(super) fn of(reading: Reading, filters: bool, indoor: bool) -> Self {
        match reading {
            Reading::Generated => Self::Gap,
            Reading::Combined { measured: 0, .. } => Self::Gap,
            Reading::Combined {
                outside, inside, ..
            } => {
                if (if indoor { inside } else { outside }) > 0 {
                    Self::Good
                } else {
                    Self::Poor
                }
            }
            Reading::Indication { outside, inside }
            | Reading::Coverage {
                outside, inside, ..
            } => {
                if if indoor { inside } else { outside } {
                    Self::Good
                } else {
                    Self::Poor
                }
            }
            Reading::Signal { good: true, .. } => Self::Good,
            Reading::Signal { good: false, .. } => Self::Poor,
            Reading::Frequencies { .. } if !filters => Self::Measured,
            Reading::Frequencies { matching_bw: 0, .. } => Self::Poor,
            Reading::Frequencies {
                channels,
                matching_bw,
                ..
            } if channels == matching_bw => Self::Good,
            Reading::Frequencies { .. } => Self::Partial,
        }
    }
}
