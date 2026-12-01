//! The agent's charts: added, read back, removed, and the range they share; reads, never asked.

use groove_agent_service::Call;
use groove_types::{ChartOrigin, ChartRange, NewChart, TimelineKind, Timestamp};

use crate::{AppState, Services, Spawner, chart};

pub(super) fn add(state: &mut AppState, services: &Services, spawner: &dyn Spawner, call: Call) {
    let session = super::session(&call);
    let new = NewChart {
        title: call.text("title").unwrap_or_default().trim().to_string(),
        unit: call.text("unit").unwrap_or_default().trim().to_string(),
        promql: call.text("promql").unwrap_or_default().trim().to_string(),
        contexts: call.texts("contexts").unwrap_or_default(),
        origin: ChartOrigin::Agent,
    };
    if let Err(e) = chart::checked(state, &session, &new) {
        return call.reply.failed(e.message);
    }
    let said = format!("chart added · {}", new.title);
    crate::timeline::said(services, spawner, &session, TimelineKind::ClusterRead, said);
    chart::add(
        state,
        services,
        spawner,
        (session, new),
        move |_, added| match added {
            Ok(one) => call
                .reply
                .said(format!("added chart #{} · {}", one.id, one.title)),
            Err(e) => call.reply.failed(e.message),
        },
    );
}

pub(super) fn read(state: &mut AppState, spawner: &dyn Spawner, call: Call) {
    let session = super::session(&call);
    let Some(open) = state.session.get(&session) else {
        return call.reply.failed(super::NO_SESSION);
    };
    let charts = match call.number("chart_id") {
        Some(id) => match open.chart(id) {
            Some(one) => vec![one.clone()],
            None => {
                return call
                    .reply
                    .failed(format!("this session has no chart #{id}"));
            }
        },
        None => open.charts.clone(),
    };
    if charts.is_empty() {
        return call
            .reply
            .said("this session's panel holds no chart: add one with chart_add");
    }
    let range = open.chart_range;
    let held = session.clone();
    chart::read_all(state, spawner, (session, charts), move |state, read| {
        let mut out: String = read
            .iter()
            .map(|(one, plots)| chart::told(one, range, plots))
            .collect::<Vec<_>>()
            .join("\n");
        let window = range.window(Timestamp::now());
        out.push('\n');
        out.push_str(&chart::marked(&chart::events(state, &held, window)));
        call.reply.said(out);
    });
}

pub(super) fn remove(state: &mut AppState, services: &Services, spawner: &dyn Spawner, call: Call) {
    let session = super::session(&call);
    let Some(id) = call.number("chart_id") else {
        return call
            .reply
            .failed("chart_remove needs chart_id, as chart_add answered");
    };
    let held = state.session.get(&session).and_then(|open| open.chart(id));
    let Some(title) = held.map(|one| one.title.clone()) else {
        return call
            .reply
            .failed(format!("this session has no chart #{id}"));
    };
    chart::remove_one(state, services, spawner, &session, id);
    call.reply.said(format!("removed chart #{id} · {title}"));
}

pub(super) fn range(state: &mut AppState, services: &Services, spawner: &dyn Spawner, call: Call) {
    let session = super::session(&call);
    if state.session.get(&session).is_none() {
        return call.reply.failed(super::NO_SESSION);
    }
    let asked = match (call.text("last"), call.text("from"), call.text("to")) {
        (Some(last), None, None) => ChartRange::parse_span(last)
            .map(|seconds| ChartRange::Last { seconds })
            .ok_or_else(|| format!("not a span: {last}; write 15m, 1h, 6h, 1d or 7d")),
        (None, Some(from), Some(to)) => between(from, to),
        _ => Err("chart_range takes either `last`, or both `from` and `to`".to_string()),
    };
    match asked {
        Ok(range) => {
            chart::set_range(state, services, spawner, &session, range);
            call.reply
                .said(format!("every chart shows {}", told(range)));
        }
        Err(e) => call.reply.failed(e),
    }
}

fn between(from: &str, to: &str) -> Result<ChartRange, String> {
    let from = Timestamp::parse(from).map_err(|e| e.message)?;
    let to = Timestamp::parse(to).map_err(|e| e.message)?;
    if to <= from {
        return Err("`to` must come after `from`".into());
    }
    Ok(ChartRange::Between { from, to })
}

fn told(range: ChartRange) -> String {
    match range {
        ChartRange::Last { seconds } => format!("the last {}", ChartRange::short(seconds)),
        ChartRange::Between { from, to } => {
            format!("{} to {}", from.rfc3339(), to.rfc3339())
        }
    }
}
