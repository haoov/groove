//! The graphs tab: the range every chart shares over the charts, each a card of its lines.

mod band;
mod card;
mod form;
mod state;

pub use state::{ChartHit, Form, Formed, GraphsUi, Metric, Placed};

use groove_controllers::AppState;
use groove_controllers::session_service::Open;
use groove_gfx::{Edges, Rect};
use groove_ui_kit::base::style::Role;
use groove_ui_kit::layout::{Spec, column_from, column_in, row_in};
use groove_ui_kit::text::Label;
use groove_ui_kit::widgets::CARD_ROWS;

use crate::Ui;
use crate::ctx::Ctx;
use crate::hit::{Scroller, Target};

/// How many rows of cards share the height before the tab scrolls.
const CARDS_DOWN: u8 = 3;

/// The band, the form while one is typed, then the cards two abreast where they fit.
pub fn draw(ctx: &mut Ctx, app: &AppState, ui: &Ui, body: Rect) {
    let Some(open) = app.session.selected() else {
        return;
    };
    let pad = ctx.tokens.md;
    let body = body.pad(Edges::across(pad, pad));
    let tall = ctx.tokens.row + ctx.tokens.sm * 2.0;
    let [line, rest] = column_in(body, [Spec::default().height(tall), Spec::fill()]);
    band::draw(ctx, open, line, ctx.now);
    let rest = match &ui.session.graphs.form {
        Some(form) => {
            let high = form::height(ctx, form);
            let [held, rest] = column_in(rest, [Spec::default().height(high), Spec::fill()]);
            form::draw(ctx, held, form);
            rest
        }
        None => rest,
    };
    match open.charts.is_empty() {
        true => empty(ctx, rest),
        false => cards(ctx, app, (open, ui), rest),
    }
}

fn cards(ctx: &mut Ctx, app: &AppState, (open, ui): (&Open, &Ui), area: Rect) {
    let gap = ctx.tokens.md;
    let two = area.w >= ctx.tokens.aside_far * 2.0;
    let across = if two { 2 } else { 1 };
    let rows = open.charts.len().div_ceil(across);
    let least = ctx.tokens.row * f32::from(CARD_ROWS);
    let shown = rows.min(usize::from(CARDS_DOWN)) as f32;
    let high = least.max((area.h - gap * shown) / shown);
    let specs = vec![Spec::default().height(high).gap(gap); rows];
    let lines = column_from(area, ui.session.graphs_scroll, &specs);
    let tall = (high + gap) * rows as f32;
    ctx.app
        .hits
        .scrolls(Scroller::Graphs, (tall - area.h).max(0.0));
    ctx.clipped(area, |ctx| {
        for (at, line) in lines.iter().enumerate() {
            let held = &open.charts[at * across..(at * across + across).min(open.charts.len())];
            let slots: Vec<Rect> = match across {
                2 => row_in(*line, [Spec::fill().gap(gap), Spec::fill()]).to_vec(),
                _ => vec![*line],
            };
            for (chart, slot) in held.iter().zip(slots) {
                card::draw(ctx, app, (open, ui), chart, slot);
            }
        }
    });
}

/// No chart yet: how one comes.
fn empty(ctx: &mut Ctx, area: Rect) {
    let [line, _] = column_in(
        area,
        [Spec::default().height(ctx.tokens.row * 2.0), Spec::fill()],
    );
    let said = "No chart yet. The agent adds one with chart_add; you add one with + Chart.";
    Label::new(said, ctx.styles.body(Role::Faint)).draw(ctx, line);
    ctx.hit(area, Target::Overview);
}
