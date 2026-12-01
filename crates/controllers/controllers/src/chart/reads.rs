//! A chart's reads: each context refreshed when due while the panel shows, or all read at once.

use groove_cluster_service::{Charted, Plot, Read};
use groove_types::{Chart, ChartRange, Error, MetricsService, SessionId, Timestamp};

use super::Command;
use crate::{AppState, Continuation, Services, Spawner};

/// The contexts of `chart` the session holds, each with its metrics service.
fn served(state: &AppState, session: &SessionId, chart: &Chart) -> Vec<(String, MetricsService)> {
    let Some(open) = state.session.get(session) else {
        return Vec::new();
    };
    let service = |context: &String| {
        let metrics = state.config.cluster(context)?.metrics.clone()?;
        open.holds(context).then(|| (context.clone(), metrics))
    };
    chart.contexts.iter().filter_map(service).collect()
}

/// The refreshes `session`'s panel wants at `now`, one a chart and context.
pub fn wanted(state: &AppState, session: &SessionId, now: Timestamp) -> Vec<Command> {
    let Some(open) = state.session.get(session) else {
        return Vec::new();
    };
    let graphs = &state.cluster.store.graphs;
    let mut out = Vec::new();
    for chart in &open.charts {
        for (context, _) in served(state, session, chart) {
            let plot = (session.clone(), chart.id, context.clone());
            if graphs.due(&plot, &chart.promql, open.chart_range, now) {
                out.push(Command::Refresh {
                    session: session.clone(),
                    chart: chart.id,
                    context,
                    now,
                });
            }
        }
    }
    out
}

/// When `session`'s panel next wants a read.
pub fn due(state: &AppState, session: &SessionId) -> Option<Timestamp> {
    let open = state.session.get(session)?;
    let plots: Vec<Plot> = open
        .charts
        .iter()
        .flat_map(|chart| {
            let contexts = served(state, session, chart).into_iter();
            contexts.map(|(context, _)| (session.clone(), chart.id, context))
        })
        .collect();
    state.cluster.store.graphs.next(&plots).map(Timestamp::new)
}

pub(super) fn refresh(state: &mut AppState, spawner: &dyn Spawner, plot: Plot, now: Timestamp) {
    let Some(chart) = state
        .session
        .get(&plot.0)
        .and_then(|o| o.chart(plot.1))
        .cloned()
    else {
        return;
    };
    let Some(range) = state.session.get(&plot.0).map(|open| open.chart_range) else {
        return;
    };
    let served = served(state, &plot.0, &chart);
    let Some((_, service)) = served.into_iter().find(|(context, _)| *context == plot.2) else {
        return;
    };
    let graphs = &mut state.cluster.store.graphs;
    if !graphs.due(&plot, &chart.promql, range, now) {
        return;
    }
    let since = graphs.begin(&plot, &chart.promql, range);
    let paths = state.env.kubeconfig.clone();
    spawner.spawn(Box::pin(async move {
        let asked = Charted {
            context: &plot.2,
            service: &service,
            promql: &chart.promql,
            range,
            now,
            since,
        };
        let read = groove_cluster_service::chart(paths, asked).await;
        Box::new(move |state: &mut AppState, _: &Services, _: &dyn Spawner| {
            landed(state, &plot, (chart.promql, range), read);
        }) as Continuation
    }));
}

fn landed(
    state: &mut AppState,
    plot: &Plot,
    asked: (String, ChartRange),
    read: Result<Read, Error>,
) {
    let graphs = &mut state.cluster.store.graphs;
    match read {
        Ok(read) => graphs.landed(plot, asked, read, Timestamp::now()),
        Err(e) => graphs.failed(plot, asked, e, Timestamp::now()),
    }
}

/// Every context of each of `charts` read once, whole; `then` hears them, the panel keeps them.
pub(crate) fn read_all(
    state: &mut AppState,
    spawner: &dyn Spawner,
    (session, charts): (SessionId, Vec<Chart>),
    then: impl FnOnce(&mut AppState, &[(Chart, Vec<(Plot, Result<Read, Error>)>)]) + Send + 'static,
) {
    let Some(range) = state.session.get(&session).map(|open| open.chart_range) else {
        return then(state, &[]);
    };
    let asks: Vec<(Chart, Vec<(String, MetricsService)>)> = charts
        .into_iter()
        .map(|chart| {
            let served = served(state, &session, &chart);
            (chart, served)
        })
        .collect();
    let paths = state.env.kubeconfig.clone();
    let now = Timestamp::now();
    spawner.spawn(Box::pin(async move {
        let mut read = Vec::new();
        for (chart, served) in asks {
            let mut plots = Vec::new();
            for (context, service) in served {
                let asked = Charted {
                    context: &context,
                    service: &service,
                    promql: &chart.promql,
                    range,
                    now,
                    since: None,
                };
                let answer = groove_cluster_service::chart(paths.clone(), asked).await;
                plots.push(((session.clone(), chart.id, context), answer));
            }
            read.push((chart, plots));
        }
        Box::new(move |state: &mut AppState, _: &Services, _: &dyn Spawner| {
            then(state, &read);
            for (chart, plots) in read {
                for (plot, answer) in plots {
                    landed(state, &plot, (chart.promql.clone(), range), answer);
                }
            }
        }) as Continuation
    }));
}
