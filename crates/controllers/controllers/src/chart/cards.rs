//! The charts of a session's panel: added once checked, edited, removed, and their range.

use groove_types::{Chart, ChartRange, Error, NewChart, SessionId};

use crate::{AppState, Continuation, Services, Spawner};

/// Why `new` cannot go on `session`'s panel: a context it does not hold, or with no metrics service.
pub(crate) fn checked(state: &AppState, session: &SessionId, new: &NewChart) -> Result<(), Error> {
    let open = state
        .session
        .get(session)
        .ok_or_else(|| Error::not_found(crate::tools::NO_SESSION))?;
    if new.promql.trim().is_empty() || new.title.trim().is_empty() {
        return Err(Error::invalid("a chart needs a title and a PromQL query"));
    }
    if new.contexts.is_empty() {
        return Err(Error::invalid("a chart needs at least one context"));
    }
    for context in &new.contexts {
        if !open.holds(context) {
            return Err(Error::invalid(format!(
                "this session does not hold {context}: attach it first"
            )));
        }
        let config = state.config.known_cluster(context)?;
        if config.metrics.is_none() {
            return Err(Error::invalid(format!(
                "Settings › Clusters gives {context} no metrics service"
            )));
        }
    }
    Ok(())
}

/// The chart stored, then on the panel; `then` hears how it went.
pub(crate) fn add(
    state: &mut AppState,
    services: &Services,
    spawner: &dyn Spawner,
    (session, new): (SessionId, NewChart),
    then: impl FnOnce(&mut AppState, Result<Chart, Error>) + Send + 'static,
) {
    if let Err(e) = checked(state, &session, &new) {
        return then(state, Err(e));
    }
    let service = services.session.clone();
    spawner.spawn(Box::pin(async move {
        let added = service.add_chart(&session, &new).await;
        Box::new(move |state: &mut AppState, _: &Services, _: &dyn Spawner| {
            if let (Ok(chart), Some(open)) = (&added, state.session.get_mut(&session)) {
                open.charts.push(chart.clone());
            }
            then(state, added);
        }) as Continuation
    }));
}

pub(super) fn edit(
    state: &mut AppState,
    services: &Services,
    spawner: &dyn Spawner,
    session: &SessionId,
    chart: Chart,
) {
    let new = NewChart {
        title: chart.title.clone(),
        unit: chart.unit.clone(),
        promql: chart.promql.clone(),
        contexts: chart.contexts.clone(),
        origin: chart.origin,
    };
    if let Err(e) = checked(state, session, &new) {
        return state.failed(e);
    }
    let Some(open) = state.session.get_mut(session) else {
        return;
    };
    let Some(held) = open.charts.iter_mut().find(|one| one.id == chart.id) else {
        return;
    };
    *held = chart.clone();
    state.cluster.store.graphs.forget(session, chart.id);
    let (service, session) = (services.session.clone(), session.clone());
    stored(spawner, async move {
        service.update_chart(&session, &chart).await
    });
}

pub(crate) fn remove(
    state: &mut AppState,
    services: &Services,
    spawner: &dyn Spawner,
    session: &SessionId,
    chart: i64,
) {
    if let Some(open) = state.session.get_mut(session) {
        open.charts.retain(|one| one.id != chart);
    }
    state.cluster.store.graphs.forget(session, chart);
    let (service, session) = (services.session.clone(), session.clone());
    stored(spawner, async move {
        service.remove_chart(&session, chart).await
    });
}

pub(crate) fn range(
    state: &mut AppState,
    services: &Services,
    spawner: &dyn Spawner,
    session: &SessionId,
    range: ChartRange,
) {
    let Some(open) = state.session.get_mut(session) else {
        return;
    };
    open.chart_range = range;
    let (service, session) = (services.session.clone(), session.clone());
    stored(spawner, async move {
        service.set_chart_range(&session, range).await
    });
}

/// A write to disk whose failure is said.
fn stored(
    spawner: &dyn Spawner,
    write: impl std::future::Future<Output = Result<(), Error>> + Send + 'static,
) {
    spawner.spawn(Box::pin(async move {
        let written = write.await;
        Box::new(move |state: &mut AppState, _: &Services, _: &dyn Spawner| {
            if let Err(e) = written {
                state.failed(e);
            }
        }) as Continuation
    }));
}
