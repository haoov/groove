//! The one range every chart of a session shares.

use crate::Timestamp;

/// About how many points a series holds across the range.
pub const POINTS: i64 = 300;

/// Hours back from now, read again while shown; or a fixed window, read once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum ChartRange {
    Last { seconds: i64 },
    Between { from: Timestamp, to: Timestamp },
}

impl Default for ChartRange {
    fn default() -> Self {
        ChartRange::Last { seconds: 3600 }
    }
}

/// Past this span, Thanos reads its downsampled blocks.
const COARSE: i64 = 2 * 86_400;

impl ChartRange {
    /// The ranges the panel offers back from now.
    pub const PRESETS: [i64; 5] = [900, 3600, 6 * 3600, 86_400, 7 * 86_400];

    /// Its start and end, in seconds, at `now`.
    pub fn window(self, now: Timestamp) -> (i64, i64) {
        match self {
            ChartRange::Last { seconds } => (now.seconds() - seconds, now.seconds()),
            ChartRange::Between { from, to } => (from.seconds(), to.seconds()),
        }
    }

    /// Whether it moves with the clock.
    pub fn live(self) -> bool {
        matches!(self, ChartRange::Last { .. })
    }

    pub fn span(self) -> i64 {
        match self {
            ChartRange::Last { seconds } => seconds,
            ChartRange::Between { from, to } => to.seconds() - from.seconds(),
        }
    }

    /// The step between two points, in whole seconds, for about `POINTS` of them.
    pub fn step(self) -> i64 {
        (self.span() + POINTS - 1).div_euclid(POINTS).max(1)
    }

    /// Whether the query may read downsampled data.
    pub fn coarse(self) -> bool {
        self.span() > COARSE
    }

    /// `1h`, `90m`, `2d`: a span in its largest whole unit.
    pub fn short(seconds: i64) -> String {
        let units = [(86_400, "d"), (3600, "h"), (60, "m")];
        let unit = units
            .iter()
            .find(|(size, _)| seconds % size == 0 && seconds >= *size);
        match unit {
            Some((size, name)) => format!("{}{name}", seconds / size),
            None => format!("{seconds}s"),
        }
    }

    /// A span written as `15m`, `6h`, `7d` or plain seconds.
    pub fn parse_span(text: &str) -> Option<i64> {
        let text = text.trim();
        let (number, unit) = text.split_at(text.find(|c: char| !c.is_ascii_digit())?);
        let number: i64 = number.parse().ok()?;
        let size = match unit {
            "s" => 1,
            "m" => 60,
            "h" => 3600,
            "d" => 86_400,
            "w" => 7 * 86_400,
            _ => return None,
        };
        (number > 0).then_some(number * size)
    }
}
