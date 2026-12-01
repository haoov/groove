//! A chart read back as the agent reads it: each series in numbers, then the session's events.

use groove_cluster_service::{Plot, Read};
use groove_types::{Chart, ChartRange, Error, SessionId, TimelineEvent, TimelineKind, Timestamp};

use crate::AppState;

/// The kinds of line that stand on a chart's time axis.
pub const MARKED: [TimelineKind; 2] = [TimelineKind::Push, TimelineKind::ClusterWrite];

/// The session's pushes and cluster writes between `from` and `to`, the oldest first.
pub fn events(state: &AppState, session: &SessionId, (from, to): (i64, i64)) -> Vec<TimelineEvent> {
    let mut out: Vec<TimelineEvent> = state
        .session
        .feed
        .iter()
        .filter(|line| &line.session == session && MARKED.contains(&line.kind))
        .filter(|line| (from..=to).contains(&line.at.seconds()))
        .cloned()
        .collect();
    out.sort_by_key(|line| line.at);
    out
}

/// One chart's reads, told.
pub(crate) fn told(
    chart: &Chart,
    range: ChartRange,
    plots: &[(Plot, Result<Read, Error>)],
) -> String {
    let (from, to) = range.window(Timestamp::now());
    let mut out = format!(
        "#{} {} · {} · {} – {} · step {} s\n",
        chart.id,
        chart.title,
        if chart.unit.is_empty() {
            "no unit"
        } else {
            &chart.unit
        },
        Timestamp::new(from).rfc3339(),
        Timestamp::new(to).rfc3339(),
        range.step(),
    );
    for ((_, _, context), answer) in plots {
        match answer {
            Ok(read) => out.push_str(&series(context, read)),
            Err(e) => out.push_str(&format!("{context} failed: {}\n", e.message)),
        }
    }
    if plots.is_empty() {
        out.push_str("no context of this chart can be read: none is held with a metrics service\n");
    }
    out
}

fn series(context: &str, read: &Read) -> String {
    let mut out = String::new();
    if read.series.is_empty() {
        out.push_str(&format!("{context} no series in the range\n"));
    }
    for one in &read.series {
        match one.summary() {
            Some(s) => out.push_str(&format!(
                "{context} {} min {} max {} last {} {}\n",
                one.name(),
                number(s.min),
                number(s.max),
                number(s.last),
                s.trend.name()
            )),
            None => out.push_str(&format!("{context} {} no point\n", one.name())),
        }
    }
    if read.dropped > 0 {
        out.push_str(&format!(
            "{context} {} more series left out: narrow the query\n",
            read.dropped
        ));
    }
    out
}

/// Four significant digits at most.
fn number(value: f64) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" {
        "0".into()
    } else {
        text.to_string()
    }
}

/// The events of the range, a line each.
pub(crate) fn marked(events: &[TimelineEvent]) -> String {
    if events.is_empty() {
        return "events: none in the range\n".into();
    }
    let lines: Vec<String> = events
        .iter()
        .map(|one| {
            format!(
                "  {} {} {}",
                one.at.rfc3339(),
                one.kind.label(),
                one.subject
            )
        })
        .collect();
    format!("events:\n{}\n", lines.join("\n"))
}
