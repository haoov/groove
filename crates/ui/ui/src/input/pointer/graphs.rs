//! The graphs tab's clicks: the range, a chart opened in its form or removed, the form's parts.

use groove_controllers::{AppState, Command, chart};
use groove_types::{ChartRange, Timestamp};

use crate::Ui;
use crate::hit::{Hits, Target};
use crate::views::session::graphs::{ChartHit, Form, Metric, Placed};

pub(in crate::input) fn clicked(hit: ChartHit, ui: &mut Ui, app: &AppState) -> Vec<Command> {
    let Some(open) = app.session.selected() else {
        return Vec::new();
    };
    let session = open.session.id.clone();
    let graphs = &mut ui.session.graphs;
    match hit {
        ChartHit::Last(seconds) => {
            let range = ChartRange::Last { seconds };
            return vec![Command::Chart(chart::Command::Range { session, range })];
        }
        ChartHit::Between => graphs.form = Some(Form::between(open.chart_range, Timestamp::now())),
        ChartHit::New => {
            let held: Vec<String> = open
                .clusters
                .iter()
                .map(|one| one.context.clone())
                .collect();
            let mut held = held;
            held.dedup();
            graphs.form = Some(Form::chart(None, &held));
        }
        ChartHit::Edit(id) => graphs.form = open.chart(id).map(|one| Form::chart(Some(one), &[])),
        ChartHit::Remove(chart) => {
            return vec![Command::Chart(chart::Command::Remove { session, chart })];
        }
        ChartHit::Field(at) => {
            if let Some(form) = graphs.form.as_mut() {
                form.at = at;
            }
        }
        ChartHit::Apply => return applied(ui, app),
        ChartHit::Cancel => graphs.form = None,
        ChartHit::Plot(_) => {}
    }
    Vec::new()
}

/// The form's ask sent and the form closed; else it stays, saying why.
pub(in crate::input) fn applied(ui: &mut Ui, app: &AppState) -> Vec<Command> {
    let Some(session) = app.session.selected.clone() else {
        return Vec::new();
    };
    let Some(form) = ui.session.graphs.form.as_mut() else {
        return Vec::new();
    };
    match form.command(&session) {
        Ok(command) => {
            ui.session.graphs.form = None;
            vec![command]
        }
        Err(why) => {
            form.refused = Some(why);
            Vec::new()
        }
    }
}

/// The shared cursor follows the pointer over a chart, and leaves with it; whether it moved.
pub(in crate::input) fn pointed(
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    (x, y): (f32, f32),
) -> bool {
    let at = match (hits.at(x, y), app.session.selected()) {
        (Some(target @ Target::Chart(ChartHit::Plot(_))), Some(open)) => {
            let window = open.chart_range.window(Timestamp::now());
            let area = hits.rect_of(&target);
            area.map(|area| groove_ui_kit::widgets::moment(area, window, x))
        }
        _ => None,
    };
    let moved = ui.session.graphs.cursor != at;
    ui.session.graphs.cursor = at;
    moved
}

/// A container's metric charted from describe, the graphs tab shown.
pub(in crate::input) fn this(target: Target, ui: &mut Ui, app: &AppState) -> Vec<Command> {
    let (container, metric) = match target {
        Target::ChartThis(name, metric) => (name, metric),
        Target::ContainerUsage(name, true) => (name, Metric::Memory),
        Target::ContainerUsage(name, false) => (name, Metric::Cpu),
        _ => return Vec::new(),
    };
    let Some(session) = app.session.selected.clone() else {
        return Vec::new();
    };
    let Some(tab) = ui.session.resources.tab() else {
        return Vec::new();
    };
    let link = &tab.link;
    let at = Placed {
        context: &link.context,
        namespace: link.namespace.as_deref().unwrap_or_default(),
        pod: &link.name,
        container: &container,
    };
    let new = metric.chart(&at);
    ui.session.tab = crate::views::session::Tab::Graphs;
    vec![Command::Chart(chart::Command::Add {
        session,
        chart: new,
    })]
}
