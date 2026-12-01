//! One chart's card: its title and contexts, its lines over the shared range, its query.

use groove_controllers::cluster_service::Plotted;
use groove_controllers::session_service::Open;
use groove_controllers::{AppState, chart};
use groove_gfx::{Edges, Rect};
use groove_types::{Chart, Hue, Series, TimelineKind, Timestamp};
use groove_ui_kit::base::mark::Mark;
use groove_ui_kit::base::style::Role;
use groove_ui_kit::layout::{Spec, column_in};
use groove_ui_kit::text::{Label, elide};
use groove_ui_kit::widgets::{Badge, Button, Drawn, Plot, panel_head, plot, short, sunk_pane};

use super::ChartHit;
use crate::Ui;
use crate::ctx::Ctx;
use crate::hit::Target;

/// One line drawn: its series, its colour, and what the cursor's tip calls it.
struct Line<'a> {
    series: &'a Series,
    role: Role,
    name: String,
}

pub(super) fn draw(
    ctx: &mut Ctx,
    app: &AppState,
    (open, ui): (&Open, &Ui),
    one: &Chart,
    slot: Rect,
) {
    sunk_pane(ctx, slot);
    let (row, sm) = (ctx.tokens.row, ctx.tokens.sm);
    let [head, body, foot] = column_in(
        slot,
        [
            Spec::default().height(row + sm),
            Spec::fill(),
            Spec::default().height(row),
        ],
    );
    panel_head(ctx, head, false);
    let read = plotted(app, open, one);
    let lines = lines(app, one, &read);
    heading(ctx, app, (one, &lines), head);
    let window = open.chart_range.window(Timestamp::now());
    let drawn: Vec<Drawn> = lines
        .iter()
        .map(|line| Drawn {
            points: &line.series.points,
            color: ctx.styles.color(line.role),
        })
        .collect();
    let marks = marks(ctx, app, open, window);
    let cursor = ui
        .session
        .graphs
        .cursor
        .filter(|at| (window.0..=window.1).contains(at));
    let tip = tip(ctx, one, &lines, cursor);
    let shown = Plot {
        window,
        lines: &drawn,
        marks: &marks,
        cursor,
        tip: &tip,
    };
    let area = plot(ctx, body.pad(Edges::across(sm, sm)), &shown);
    ctx.hit(area, Target::Chart(ChartHit::Plot(one.id)));
    footed(ctx, one, &read, foot.pad(Edges::across(sm, sm)));
}

/// Each context's read of the chart, those not read yet left out.
fn plotted<'a>(app: &'a AppState, open: &Open, one: &Chart) -> Vec<(&'a str, &'a Plotted)> {
    let graphs = &app.cluster.store.graphs;
    let read = |context: &String| {
        let plot = (open.session.id.clone(), one.id, context.clone());
        let held = graphs.get(&plot)?;
        Some((
            app.config
                .cluster(context)
                .map_or("", |c| c.context.as_str()),
            held,
        ))
    };
    one.contexts.iter().filter_map(read).collect()
}

/// One context draws its series in turn through the hues; several draw each in its own hue.
fn lines<'a>(app: &AppState, one: &Chart, read: &[(&str, &'a Plotted)]) -> Vec<Line<'a>> {
    let several = one.contexts.len() > 1;
    let mut out = Vec::new();
    for (context, held) in read {
        let hue = app.config.cluster(context).map(|c| c.hue);
        for (at, series) in held.series.iter().enumerate() {
            let role = match (several, hue) {
                (true, Some(hue)) => Role::Hue(hue),
                _ => Role::Hue(Hue::ALL[(out.len() + at) % Hue::ALL.len()]),
            };
            let name = match several {
                true => format!("{context} {}", series.name()),
                false => series.name(),
            };
            out.push(Line { series, role, name });
        }
    }
    out
}

/// The title, its contexts each in its hue, the unit, then what it reads now and its buttons.
fn heading(ctx: &mut Ctx, app: &AppState, (one, lines): (&Chart, &[Line]), head: Rect) {
    let (xs, sm) = (ctx.tokens.xs, ctx.tokens.sm);
    let mut room = head.pad(Edges::across(sm, xs));
    let close = Button::icon(
        Mark::Close,
        0,
        Target::Chart(ChartHit::Remove(one.id)),
        Role::Faint,
    );
    close.right(ctx, &mut room, xs);
    let edit = Button::icon(
        Mark::Note,
        0,
        Target::Chart(ChartHit::Edit(one.id)),
        Role::Faint,
    );
    edit.right(ctx, &mut room, sm);
    let stat = match lines {
        [line] => line
            .series
            .summary()
            .map(|s| format!("last {} · {}", short(s.last), s.trend.name())),
        _ => Some(format!("{} series", lines.len())),
    };
    if let Some(stat) = stat {
        Label::new(&stat, ctx.styles.small(Role::Muted)).right(ctx, &mut room, sm);
    }
    Label::new(&one.title, ctx.styles.label(Role::Text)).left(ctx, &mut room, sm);
    for context in &one.contexts {
        let role = app
            .config
            .cluster(context)
            .map_or(Role::Muted, |c| Role::Hue(c.hue));
        Badge::new(context, role).left(ctx, &mut room, xs);
    }
    if !one.unit.is_empty() {
        Label::new(&one.unit, ctx.styles.small(Role::Faint)).left(ctx, &mut room, sm);
    }
}

/// The session's pushes and cluster writes in the range, each in its colour.
fn marks(
    ctx: &Ctx,
    app: &AppState,
    open: &Open,
    window: (i64, i64),
) -> Vec<(i64, groove_gfx::Color)> {
    let events = chart::events(app, &open.session.id, window);
    let role = |kind| match kind {
        TimelineKind::Push => super::band::MARKS[0].1,
        _ => super::band::MARKS[1].1,
    };
    events
        .iter()
        .map(|one| (one.at.seconds(), ctx.styles.color(role(one.kind))))
        .collect()
}

/// What each line reads at the cursor.
fn tip(
    ctx: &Ctx,
    one: &Chart,
    lines: &[Line],
    cursor: Option<i64>,
) -> Vec<(String, String, groove_gfx::Color)> {
    let Some(at) = cursor else {
        return Vec::new();
    };
    let unit = match one.unit.is_empty() {
        true => String::new(),
        false => format!(" {}", one.unit),
    };
    let read = |line: &Line| {
        let value = line
            .series
            .at(at)
            .map_or("–".into(), |v| format!("{}{unit}", short(v)));
        (line.name.clone(), value, ctx.styles.color(line.role))
    };
    lines
        .iter()
        .take(groove_types::SERIES_MAX)
        .map(read)
        .collect()
}

/// Who put it here and its query; or why its last read failed, and what the cap left out.
fn footed(ctx: &mut Ctx, one: &Chart, read: &[(&str, &Plotted)], foot: Rect) {
    let mut room = foot;
    Badge::new(one.origin.name(), Role::Faint).left(ctx, &mut room, ctx.tokens.sm);
    let failed = read
        .iter()
        .find_map(|(context, held)| Some((context, held, held.failed.as_ref()?)));
    let dropped: usize = read.iter().map(|(_, held)| held.dropped).sum();
    let (said, role) = match failed {
        Some((context, held, e)) if held.refused() => (
            format!("{context}: {} · edit the query", e.message),
            Role::Bad,
        ),
        Some((context, held, e)) => {
            let wait = (held.due - Timestamp::now().seconds()).max(0);
            (
                format!("{context}: {} · again in {wait} s", e.message),
                Role::Bad,
            )
        }
        None if dropped > 0 => (
            format!("{dropped} more series left out · narrow the query"),
            Role::Warn,
        ),
        None => (one.promql.clone(), Role::Faint),
    };
    let style = ctx.styles.small(role);
    let cut = elide(ctx, &said, &style, room.w);
    Label::new(&cut, style).draw(ctx, room);
}
