//! The graphs tab: its charts under one range, a range picked, a chart typed in, one cursor.

use groove_controllers::cluster_service::Read;
use groove_controllers::{AppState, Command, chart};
use groove_types::{Chart, ChartOrigin, ChartRange, Series, SessionId, Timestamp};

use crate::Ui;
use crate::hit::Target;
use crate::input::{Input, Key, Modifiers, handle};
use crate::tests::{app, drawn, hit, press, typed, window};
use crate::views::session::Tab;
use crate::views::session::graphs::ChartHit;

fn up() -> Chart {
    Chart {
        id: 7,
        title: "Webserver up".into(),
        unit: "pods".into(),
        promql: "sum by (pod) (up)".into(),
        contexts: vec!["kind".into()],
        origin: ChartOrigin::Agent,
    }
}

/// Session `a` with one chart, read on `kind`.
fn charted() -> AppState {
    let mut app = app();
    let session = SessionId::new("a");
    app.session
        .get_mut(&session)
        .expect("the fixture's session")
        .charts = vec![up()];
    let now = Timestamp::now();
    let series = Series {
        context: "kind".into(),
        labels: vec![("pod".into(), "web-0".into())],
        points: vec![(now.seconds() - 600, 1.0), (now.seconds() - 60, 2.0)],
    };
    let read = Read {
        series: vec![series],
        dropped: 0,
    };
    let plot = (session, 7, "kind".to_string());
    let asked = (up().promql, ChartRange::default());
    app.cluster.store.graphs.landed(&plot, asked, read, now);
    app
}

fn on_graphs() -> Ui {
    let mut ui = Ui::default();
    ui.session.tab = Tab::Graphs;
    ui
}

#[test]
fn the_graphs_tab_draws_each_chart_under_the_range_they_share() {
    let (texts, hits) = drawn(&charted(), &on_graphs());
    for said in [
        "Graphs",
        "LAST",
        "1h",
        "live · 30 s",
        "Webserver up",
        "pods",
    ] {
        assert!(texts.iter().any(|one| one == said), "{said}: {texts:?}");
    }
    assert!(hits.rect_of(&Target::Chart(ChartHit::Plot(7))).is_some());
    let (texts, _) = drawn(&app(), &on_graphs());
    assert!(
        texts.iter().any(|one| one.starts_with("No chart yet")),
        "{texts:?}"
    );
}

#[test]
fn a_preset_sets_the_one_range_of_every_chart() {
    let (app, mut ui) = (charted(), on_graphs());
    let asked = hit(&Target::Chart(ChartHit::Last(6 * 3600)), &mut ui, &app);
    let range = ChartRange::Last { seconds: 6 * 3600 };
    let want = chart::Command::Range {
        session: SessionId::new("a"),
        range,
    };
    assert_eq!(asked, [Command::Chart(want)]);
}

#[test]
fn a_chart_is_typed_in_its_form_and_sent_once_whole() {
    let (app, mut ui) = (charted(), on_graphs());
    hit(&Target::Chart(ChartHit::New), &mut ui, &app);
    typed("Errors", &mut ui, &app);
    let refused = press(Key::Enter, Modifiers::default(), &mut ui, &app);
    assert!(refused.is_empty(), "no query yet");
    assert!(
        ui.session
            .graphs
            .form
            .as_ref()
            .and_then(|f| f.refused.as_ref())
            .is_some()
    );
    let tab = |ui: &mut Ui| press(Key::Tab, Modifiers::default(), ui, &app);
    tab(&mut ui);
    typed("sum(rate(errors[5m]))", &mut ui, &app);
    tab(&mut ui);
    tab(&mut ui);
    typed("kind, staging", &mut ui, &app);
    let sent = press(Key::Enter, Modifiers::default(), &mut ui, &app);
    let [Command::Chart(chart::Command::Add { chart, .. })] = sent.as_slice() else {
        panic!("not an add: {sent:?}");
    };
    assert_eq!(chart.title, "Errors");
    assert_eq!(chart.promql, "sum(rate(errors[5m]))");
    assert_eq!(chart.contexts, ["kind", "staging"]);
    assert_eq!(chart.origin, ChartOrigin::User);
    assert!(ui.session.graphs.form.is_none());
}

#[test]
fn the_pointer_over_a_chart_moves_the_one_cursor_and_its_tip_reads_the_series() {
    let (app, mut ui) = (charted(), on_graphs());
    let (_, hits) = drawn(&app, &ui);
    let area = hits
        .rect_of(&Target::Chart(ChartHit::Plot(7)))
        .expect("the plot");
    let at = Input::Move {
        x: area.x + area.w - 2.0,
        y: area.y + area.h / 2.0,
    };
    handle(at, &mut ui, &app, &hits, window());
    assert!(ui.session.graphs.cursor.is_some());
    let (frame, _) = crate::view(&app, &ui, window(), &mut groove_gfx::Fonts::embedded());
    let tip = frame.layers().iter().flat_map(|layer| &layer.texts);
    assert!(
        tip.into_iter().any(|one| one.text == "2 pods"),
        "the tip reads the value"
    );
    let away = Input::Move { x: 0.0, y: 0.0 };
    handle(away, &mut ui, &app, &hits, window());
    assert!(ui.session.graphs.cursor.is_none());
}
