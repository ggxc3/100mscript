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
        let (channel, measured, outside, inside) = match reading {
            Reading::Generated => (0, 0, 0, 0),
            Reading::Combined {
                measured,
                outside,
                inside,
            } => (0, measured as u64, outside as u64, inside as u64),
            Reading::Indication { outside, inside }
            | Reading::Coverage {
                outside, inside, ..
            } => (0, 1, u64::from(outside), u64::from(inside)),
            Reading::Signal { good, .. } => (0, 1, u64::from(good), u64::from(good)),
            Reading::Frequencies {
                channels,
                matching_bw,
                ..
            } => (1, channels as u64, matching_bw as u64, 0),
        };
        let kind = measurements::blood::map_outcome(
            channel,
            measured,
            outside,
            inside,
            indoor.into(),
            filters.into(),
        );
        [
            Self::Good,
            Self::Partial,
            Self::Poor,
            Self::Gap,
            Self::Measured,
        ][kind as usize]
    }
}
