//! The form over the charts: a chart's title, query, unit and contexts, or the range's window.

use groove_gfx::{Edges, Rect};
use groove_ui_kit::base::style::Role;
use groove_ui_kit::layout::{Spec, column_of};
use groove_ui_kit::text::Label;
use groove_ui_kit::widgets::{Button, glass_field, panel_head, sunk_pane, typed_line};

use super::{ChartHit, Form, Formed};
use crate::ctx::Ctx;
use crate::hit::Target;

/// Its head, a line a field, a line for why it was refused, its buttons, and room round them.
pub(super) fn height(ctx: &Ctx, form: &Form) -> f32 {
    let lines = form.fields.len() + 3;
    ctx.tokens.glass_row * lines as f32 + ctx.tokens.md * 2.0
}

pub(super) fn draw(ctx: &mut Ctx, rect: Rect, form: &Form) {
    let (row, sm) = (ctx.tokens.glass_row, ctx.tokens.sm);
    let card = rect.pad(Edges {
        bottom: ctx.tokens.md,
        ..Edges::all(0.0)
    });
    sunk_pane(ctx, card);
    let specs = vec![Spec::default().height(row); form.fields.len() + 3];
    let lines = column_of(card, &specs);
    panel_head(ctx, lines[0], false);
    let title = match form.of {
        Formed::Chart(None) => "NEW CHART",
        Formed::Chart(Some(_)) => "EDIT CHART",
        Formed::Between => "FROM – TO, UTC",
    };
    Label::new(title, ctx.styles.small(Role::Accent))
        .draw(ctx, lines[0].pad(Edges::across(sm, sm)));
    for (at, (label, field)) in form.labels().iter().zip(&form.fields).enumerate() {
        let mut room = lines[at + 1].pad(Edges::across(sm, sm));
        Label::new(label, ctx.styles.small(Role::Faint)).left(ctx, &mut room, sm);
        let target = Target::Chart(ChartHit::Field(at));
        ctx.hit(room, target);
        let inside = glass_field(ctx, room);
        let caret = (at == form.at).then(|| field.before().chars().count());
        let style = ctx.styles.code(Role::Text);
        typed_line(
            ctx,
            inside.pad(Edges::across(sm, sm)),
            (field.text(), style),
            (caret, None),
        );
    }
    let said = lines[form.fields.len() + 1].pad(Edges::across(sm, sm));
    if let Some(why) = &form.refused {
        Label::new(why, ctx.styles.small(Role::Bad)).draw(ctx, said);
    }
    let mut buttons = lines[form.fields.len() + 2].pad(Edges::across(sm, sm));
    let apply = Button::glass(
        "Apply · enter",
        Target::Chart(ChartHit::Apply),
        Role::Accent,
        &ctx.styles,
    );
    apply.right(ctx, &mut buttons, sm);
    let cancel = Button::glass(
        "Cancel · esc",
        Target::Chart(ChartHit::Cancel),
        Role::Muted,
        &ctx.styles,
    );
    cancel.right(ctx, &mut buttons, sm);
    let hint = "tab steps through the fields; contexts are written apart by commas";
    Label::new(hint, ctx.styles.small(Role::Ghost)).left(ctx, &mut buttons, sm);
}
