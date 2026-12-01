//! What each chart read on each context: its series, how its last read went, when to read again.

use std::collections::{BTreeMap, BTreeSet};

use groove_metrics::Read;
use groove_types::{
    ChartRange, Error, ErrorKind, MetricsService, Series, SessionId, Timestamp, tail,
};

/// One chart on one context: the session, the chart's id, the context.
pub type Plot = (SessionId, i64, String);

/// How often a live range is read again while it shows.
pub const REFRESH: i64 = 30;
/// The wait after a first failure, doubled with each one after it up to `LATEST`.
const BACKOFF: i64 = 10;
const LATEST: i64 = 300;

/// One plot's series and how its reads go.
#[derive(Debug, Default)]
pub struct Plotted {
    pub series: Vec<Series>,
    pub dropped: usize,
    /// The last read's failure, until one lands.
    pub failed: Option<Error>,
    pub failures: u32,
    pub asking: bool,
    /// When it may be read next.
    pub due: i64,
    /// The query and range its series answer.
    asked: Option<(String, ChartRange)>,
}

impl Plotted {
    /// Whether a refused query waits for an edit rather than a retry.
    pub fn refused(&self) -> bool {
        self.failed
            .as_ref()
            .is_some_and(|e| e.kind == ErrorKind::Invalid)
    }
}

/// What a context runs to query, and whether the user may read the one Settings gives.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sought {
    pub services: Option<Result<Vec<MetricsService>, String>>,
    pub allowed: Option<Result<bool, String>>,
}

#[derive(Debug, Default)]
pub struct Graphs {
    plots: BTreeMap<Plot, Plotted>,
    sought: BTreeMap<String, Sought>,
    seeking: BTreeSet<String>,
}

impl Graphs {
    pub fn get(&self, plot: &Plot) -> Option<&Plotted> {
        self.plots.get(plot)
    }

    /// Whether `plot` wants a read at `now` for `promql` over `range`.
    pub fn due(&self, plot: &Plot, promql: &str, range: ChartRange, now: Timestamp) -> bool {
        let Some(held) = self.plots.get(plot) else {
            return true;
        };
        let same = held.asked.as_ref() == Some(&(promql.to_string(), range));
        !held.asking && (!same || held.due <= now.seconds())
    }

    /// When the next of `plots` wants a read, those asking aside.
    pub fn next(&self, plots: &[Plot]) -> Option<i64> {
        let waiting = plots.iter().filter_map(|one| self.plots.get(one));
        let due = waiting.filter(|one| !one.asking && one.due < i64::MAX);
        due.map(|one| one.due).min()
    }

    /// A read begun; where it starts when only the tail is wanted.
    pub fn begin(&mut self, plot: &Plot, promql: &str, range: ChartRange) -> Option<i64> {
        let held = self.plots.entry(plot.clone()).or_default();
        held.asking = true;
        let same = held.asked.as_ref() == Some(&(promql.to_string(), range));
        let last = held.series.iter().filter_map(|one| one.points.last());
        let since = last.map(|(at, _)| *at).max();
        (same && range.live()).then_some(since).flatten()
    }

    /// A read landed: its points join those held, the range's start drops the oldest.
    pub fn landed(&mut self, plot: &Plot, asked: (String, ChartRange), read: Read, now: Timestamp) {
        let held = self.plots.entry(plot.clone()).or_default();
        let (from, _) = asked.1.window(now);
        let same = held.asked.as_ref() == Some(&asked);
        held.series = match same {
            true => tail(&held.series, read.series, from),
            false => read.series,
        };
        held.dropped = read.dropped;
        (held.failed, held.failures, held.asking) = (None, 0, false);
        held.due = match asked.1.live() {
            true => now.seconds() + REFRESH,
            false => i64::MAX,
        };
        held.asked = Some(asked);
    }

    /// A read failed; a refused query waits for an edit, any other failure backs off.
    pub fn failed(
        &mut self,
        plot: &Plot,
        asked: (String, ChartRange),
        error: Error,
        now: Timestamp,
    ) {
        let held = self.plots.entry(plot.clone()).or_default();
        if held.asked.as_ref() != Some(&asked) {
            held.series.clear();
        }
        held.failures += 1;
        let wait = BACKOFF.saturating_mul(1 << held.failures.saturating_sub(1).min(8));
        held.due = match error.kind {
            ErrorKind::Invalid => i64::MAX,
            _ => now.seconds() + wait.min(LATEST),
        };
        (held.failed, held.asking, held.asked) = (Some(error), false, Some(asked));
    }

    /// The plots of `chart` in `session` dropped, on an edit or a removal.
    pub fn forget(&mut self, session: &SessionId, chart: i64) {
        self.plots
            .retain(|(s, c, _), _| s != session || *c != chart);
    }

    pub fn forget_session(&mut self, session: &SessionId) {
        self.plots.retain(|(s, _, _), _| s != session);
    }

    pub fn sought(&self, context: &str) -> Option<&Sought> {
        self.sought.get(context)
    }

    /// Marks a search of `context` begun. False while one already runs.
    pub fn seek(&mut self, context: &str) -> bool {
        self.seeking.insert(context.to_string())
    }

    pub fn seeking(&self, context: &str) -> bool {
        self.seeking.contains(context)
    }

    pub fn found(&mut self, context: &str, sought: Sought) {
        self.seeking.remove(context);
        self.sought.insert(context.to_string(), sought);
    }
}
