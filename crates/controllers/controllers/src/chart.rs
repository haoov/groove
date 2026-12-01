//! The `chart` controller: a session's graphs panel, its charts and the range they share.

mod cards;
mod reads;
mod services;
mod told;

use groove_types::{Chart, ChartRange, NewChart, SessionId, Timestamp};

use crate::{AppState, Services, Spawner};

pub(crate) use cards::{add, checked, range as set_range, remove as remove_one};
pub(crate) use reads::read_all;
pub use reads::{due, wanted};
pub(crate) use services::services as seek;
pub use told::{MARKED, events};
pub(crate) use told::{marked, told};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `chart.add`: a chart put on a session's panel.
    Add { session: SessionId, chart: NewChart },
    /// `chart.edit`: a chart's title, unit, query or contexts changed, its reads dropped.
    Edit { session: SessionId, chart: Chart },
    /// `chart.remove`: a chart taken off a session's panel.
    Remove { session: SessionId, chart: i64 },
    /// `chart.range`: the one range every chart of a session shows.
    Range {
        session: SessionId,
        range: ChartRange,
    },
    /// `chart.refresh`: one chart read on one context, when it is due.
    Refresh {
        session: SessionId,
        chart: i64,
        context: String,
        now: Timestamp,
    },
    /// `chart.services`: the metrics services a context runs, and whether the one set may be read.
    Services { context: String },
}

impl Command {
    pub fn id(&self) -> &'static str {
        match self {
            Command::Add { .. } => "chart.add",
            Command::Edit { .. } => "chart.edit",
            Command::Remove { .. } => "chart.remove",
            Command::Range { .. } => "chart.range",
            Command::Refresh { .. } => "chart.refresh",
            Command::Services { .. } => "chart.services",
        }
    }
}

pub fn dispatch(
    command: Command,
    state: &mut AppState,
    services: &Services,
    spawner: &dyn Spawner,
) {
    match command {
        Command::Add { session, chart } => {
            let failed = |state: &mut AppState, e| state.failed(e);
            add(
                state,
                services,
                spawner,
                (session, chart),
                move |state, added| {
                    if let Err(e) = added {
                        failed(state, e);
                    }
                },
            );
        }
        Command::Edit { session, chart } => cards::edit(state, services, spawner, &session, chart),
        Command::Remove { session, chart } => {
            cards::remove(state, services, spawner, &session, chart)
        }
        Command::Range { session, range } => {
            cards::range(state, services, spawner, &session, range)
        }
        Command::Refresh {
            session,
            chart,
            context,
            now,
        } => reads::refresh(state, spawner, (session, chart, context), now),
        Command::Services { context } => services::services(state, spawner, context),
    }
}
