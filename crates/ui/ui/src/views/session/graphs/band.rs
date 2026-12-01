//! The band over the charts: the range back from now or fixed, the marks' legend, a new chart.

use groove_controllers::session_service::Open;
use groove_gfx::{Edges, Rect};
use groove_types::{ChartRange, Timestamp};
use groove_ui_kit::base::style::Role;
use groove_ui_kit::shape::from_left;
use groove_ui_kit::text::Label;
use groove_ui_kit::widgets::{Button, Side, Tab, dot, tab_group};

use super::ChartHit;
use crate::ctx::Ctx;
use crate::hit::Target;

/// The marks on the time axis: what each is, and its colour.
/// The presets' labels, as `ChartRange::PRESETS` orders them.
const PRESETS: [&str; 5] = ["15m", "1h", "6h", "1d", "7d"];

pub const MARKS: [(&str, Role); 2] = [("push", Role::Working), ("cluster write", Role::Attention)];

pub(super) fn draw(ctx: &mut Ctx, open: &Open, line: Rect, now: Timestamp) {
    let (xs, sm) = (ctx.tokens.xs, ctx.tokens.sm);
    let mut room = line.pad(Edges::xy(0.0, sm));
    let range = open.chart_range;
    Label::new("LAST", ctx.styles.small(Role::Faint)).left(ctx, &mut room, sm);
    let tabs: Vec<_> = ChartRange::PRESETS
        .iter()
        .zip(PRESETS)
        .map(|(seconds, label)| {
            let on = range == ChartRange::Last { seconds: *seconds };
            Tab::new(label, Target::Chart(ChartHit::Last(*seconds)), on)
        })
        .collect();
    tab_group(ctx, &mut room, tabs, (Side::Left, sm));
    let fixed = !range.live();
    let role = if fixed { Role::Accent } else { Role::Muted };
    let between = Button::glass(
        "From–to",
        Target::Chart(ChartHit::Between),
        role,
        &ctx.styles,
    );
    between.left(ctx, &mut room, sm);
    let (from, to) = range.window(now);
    let window = format!("{} – {} UTC", clock(from), clock(to));
    Label::new(&window, ctx.styles.small(Role::Faint)).left(ctx, &mut room, sm);
    let (said, role) = match fixed {
        true => ("fixed · read once", Role::Faint),
        false => ("live · 30 s", Role::Ok),
    };
    let mark = from_left(&mut room, ctx.tokens.sm, xs);
    dot(ctx, mark, role, fixed);
    Label::new(said, ctx.styles.small(role)).left(ctx, &mut room, sm);
    let add = Button::glass(
        "+ Chart",
        Target::Chart(ChartHit::New),
        Role::Muted,
        &ctx.styles,
    );
    add.right(ctx, &mut room, sm * 2.0);
    for (name, role) in MARKS.iter().rev() {
        Label::new(name, ctx.styles.small(Role::Muted)).right(ctx, &mut room, xs);
        let slot = groove_ui_kit::shape::from_right(&mut room, ctx.tokens.sm, sm);
        dot(ctx, slot, *role, false);
    }
}

/// `11-25 14:30`.
fn clock(seconds: i64) -> String {
    let stamp = Timestamp::new(seconds).rfc3339();
    let (date, time) = stamp.split_once('T').unwrap_or_default();
    format!(
        "{} {}",
        date.get(5..).unwrap_or_default(),
        time.get(..5).unwrap_or_default()
    )
}
