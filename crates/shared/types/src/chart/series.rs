//! One series a chart read, and what the agent reads of it.

/// At most this many series a context, the rest said and not drawn.
pub const SERIES_MAX: usize = 20;

/// One series: the context it came from, its labels, its points in seconds.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Series {
    pub context: String,
    pub labels: Vec<(String, String)>,
    pub points: Vec<(i64, f64)>,
}

/// Which way a series went across the range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Rising,
    Falling,
    Flat,
}

impl Trend {
    pub fn name(self) -> &'static str {
        match self {
            Trend::Rising => "rising",
            Trend::Falling => "falling",
            Trend::Flat => "flat",
        }
    }
}

/// A series told in numbers: its least, its most, its last, and its trend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub trend: Trend,
}

impl Series {
    /// Its labels as `{a="1", b="2"}`, or `{}` when it has none.
    pub fn name(&self) -> String {
        let labels: Vec<String> = self
            .labels
            .iter()
            .filter(|(key, _)| key != "__name__")
            .map(|(key, value)| format!("{key}=\"{value}\""))
            .collect();
        format!("{{{}}}", labels.join(", "))
    }

    /// None while it has no point.
    pub fn summary(&self) -> Option<Summary> {
        let values: Vec<f64> = self.points.iter().map(|(_, v)| *v).collect();
        let last = *values.last()?;
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Some(Summary {
            min,
            max,
            last,
            trend: trend(&values, max - min),
        })
    }

    /// The value at `at`: the last point at or before it.
    pub fn at(&self, at: i64) -> Option<f64> {
        let before = self.points.iter().take_while(|(t, _)| *t <= at);
        before.last().map(|(_, v)| *v)
    }
}

/// The first quarter's mean against the last quarter's, beside the spread.
fn trend(values: &[f64], spread: f64) -> Trend {
    let quarter = (values.len() / 4).max(1);
    let mean = |part: &[f64]| part.iter().sum::<f64>() / part.len() as f64;
    let moved = mean(&values[values.len() - quarter..]) - mean(&values[..quarter]);
    if spread <= f64::EPSILON || moved.abs() < spread * 0.1 {
        Trend::Flat
    } else if moved > 0.0 {
        Trend::Rising
    } else {
        Trend::Falling
    }
}

/// `held` with the points `read` adds after its last, those before `from` dropped.
pub fn tail(held: &[Series], read: Vec<Series>, from: i64) -> Vec<Series> {
    read.into_iter()
        .map(|mut one| {
            let before = held
                .iter()
                .find(|old| old.context == one.context && old.labels == one.labels);
            if let Some(old) = before {
                let first = one.points.first().map_or(i64::MAX, |(t, _)| *t);
                let kept = old.points.iter().filter(|(t, _)| *t >= from && *t < first);
                let mut points: Vec<(i64, f64)> = kept.copied().collect();
                points.append(&mut one.points);
                one.points = points;
            }
            one
        })
        .collect()
}
