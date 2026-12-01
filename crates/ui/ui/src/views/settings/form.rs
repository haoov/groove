//! The form: the section's rows, or every row the search finds with its section beside it.

use groove_controllers::AppState;
use groove_gfx::{Edges, Rect};

use groove_controllers::agent_service::Terminal;
use groove_controllers::config_service::{Preference, SignIn};

mod agent;
mod clusters;
mod metrics;

use self::agent::{routine, skill};
use super::SettingsUi;
use super::rows::{Row, Section, Value, rows};
use crate::ctx::Ctx;
use crate::hit::{Scroller, Target};
use crate::offsets::listed;
use groove_ui_kit::base::ground::Ground;
use groove_ui_kit::base::style::Role;
use groove_ui_kit::layout::{Spec, column_in, row_in};
use groove_ui_kit::shape::Panel;
use groove_ui_kit::text::Label;
use groove_ui_kit::widgets::{Button, caret_after, picker, rounded_slice, screen};

pub(super) fn draw(ctx: &mut Ctx, area: Rect, app: &AppState, settings: &SettingsUi) {
    let band = Spec::default().height(ctx.tokens.header);
    let inner = area.pad(Edges::all(ctx.tokens.md));
    let [head, mut body] = column_in(inner, [band, Spec::fill()]);
    let query = settings.search.text();
    let searching = !query.is_empty();
    let shown: Vec<Row> = rows(app, settings)
        .into_iter()
        .filter(|row| match searching {
            true => row.matches(query),
            false => row.section == settings.section,
        })
        .collect();
    let heading = match searching {
        true => format!("{} found", shown.len()),
        false => settings.section.label().to_string(),
    };
    Label::new(&heading, ctx.styles.title(Role::Text)).draw(ctx, head);
    if !searching && settings.section == Section::Clusters {
        return clusters::draw(ctx, body, app);
    }
    let login = app.config.login.as_ref();
    if let Some(terminal) = login.filter(|_| !searching && settings.section == login_at(app)) {
        body = signing_in(ctx, inner, terminal);
    }
    let lines = lines(&shown, searching);
    let (row, heading) = (
        ctx.tokens.row + ctx.tokens.sm,
        ctx.tokens.row + ctx.tokens.md,
    );
    let height = |line: &Line| match line {
        Line::Group(_) => heading,
        Line::Setting(..) => row,
    };
    let scroller = (Scroller::Settings, settings.scroll);
    listed(
        ctx,
        body,
        scroller,
        &lines,
        height,
        |ctx, rect, line| match line {
            Line::Group(name) => group(ctx, rect, name),
            Line::Setting(one, ends) => carded(ctx, rect, (one, *ends), searching),
        },
    );
}

/// The section a running sign-in's terminal stands in.
fn login_at(app: &AppState) -> Section {
    match app.config.signing {
        SignIn::Claude => Section::Setup,
        SignIn::Inc => Section::Alerts,
    }
}

/// One line of the form: a group's heading, or a row.
enum Line<'a> {
    Group(&'static str),
    /// A row, and whether it opens and closes its group's card.
    Setting(&'a Row, (bool, bool)),
}

/// The rows, a heading wherever the group changes; none while a search mixes them.
fn lines(shown: &[Row], searching: bool) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut under = "";
    for (at, one) in shown.iter().enumerate() {
        let opens = at == 0 || !searching && one.group != under;
        if !searching && one.group != under {
            under = one.group;
            out.push(Line::Group(under));
        }
        let next = shown.get(at + 1);
        let closes = next.is_none_or(|next| !searching && next.group != one.group);
        out.push(Line::Setting(one, (opens, closes)));
    }
    out
}

/// A group's heading, at the foot of its gap.
fn group(ctx: &mut Ctx, rect: Rect, name: &str) {
    let [_, line] = column_in(rect, [Spec::fill(), Spec::default().height(ctx.tokens.row)]);
    Label::new(name, ctx.styles.label(Role::Faint)).draw(ctx, line);
}

/// The sign-in's terminal, which has the keys while it runs; returns the form's body above it.
fn signing_in(ctx: &mut Ctx, inner: Rect, terminal: &Terminal) -> Rect {
    let pane = super::login_pane(ctx.window, &ctx.tokens);
    groove_ui_kit::shape::ground(ctx, pane, Ground::Deep);
    ctx.hit(pane, Target::Login);
    let inside = pane.pad(Edges::all(ctx.tokens.sm));
    let origin = (inside.x, inside.y);
    screen(ctx, pane, origin, (&terminal.screen(), true));
    let [upper, _] = column_in(inner, [Spec::fill(), Spec::fill()]);
    let band = Spec::default().height(ctx.tokens.header);
    let [_, body] = column_in(upper, [band, Spec::fill()]);
    body
}

/// A row on its slice of its group's card.
fn carded(ctx: &mut Ctx, rect: Rect, (one, ends): (&Row, (bool, bool)), searching: bool) {
    rounded_slice(ctx, rect, ends, (ctx.styles.glass_card(), None));
    let rect = rect.pad(Edges::across(ctx.tokens.md, ctx.tokens.md));
    setting(ctx, rect, one, searching);
}

/// One row: its label, its group when a search mixes them, its value at the right.
fn setting(ctx: &mut Ctx, line: Rect, one: &Row, searching: bool) {
    let [label, room] = row_in(
        line,
        [Spec::default().width(ctx.tokens.aside_mid), Spec::fill()],
    );
    let mut label_room = label;
    Label::new(&one.label, ctx.styles.body(Role::Muted)).left(ctx, &mut label_room, ctx.tokens.sm);
    if searching {
        let from = match one.group.is_empty() {
            true => one.section.label(),
            false => one.group,
        };
        Label::new(from, ctx.styles.small(Role::Ghost)).draw(ctx, label_room);
    }
    value(ctx, room, &one.value);
}

fn value(ctx: &mut Ctx, mut room: Rect, value: &Value) {
    let sm = ctx.tokens.sm;
    match value {
        Value::Text { text, mono } => written(ctx, room, text, *mono),
        Value::Toggle { on, flip } => {
            let toggle =
                groove_ui_kit::widgets::Toggle::new(*on, Target::SetPreference(flip.clone()));
            toggle.left(ctx, &mut room, sm);
        }
        Value::Count { shown, less, more } => {
            stepped(ctx, room, shown, (less.clone(), more.clone()))
        }
        Value::State { shown, role, act } => {
            Label::new(shown, ctx.styles.body(*role)).left(ctx, &mut room, sm);
            if let Some((word, target)) = act {
                let act = Button::glass(word, target.clone(), Role::Muted, &ctx.styles);
                act.left(ctx, &mut room, sm);
            }
        }
        Value::Input {
            shown,
            caret,
            target,
        } => input(ctx, room, (shown, caret.as_deref()), target),
        Value::Picker {
            shown,
            role,
            target,
            act,
        } => picked(ctx, room, (shown, *role, target), act.as_ref()),
        Value::Choice(options) => {
            let each = options
                .iter()
                .map(|(word, held, pick)| (*word, *held, Target::SetPreference(pick.clone())));
            held_words(ctx, room, each, Role::Muted);
        }
        Value::Skill {
            id,
            on,
            said,
            deletes,
            asking,
        } => skill(ctx, room, (id, *on, said), (*deletes, *asking)),
        Value::Mapped { .. } => noted(ctx, room, value),
        Value::Routine { .. } | Value::Switch { .. } | Value::Source { .. } => {
            routine(ctx, room, value)
        }
    }
}

/// A read-only value; a path or an id in mono.
fn written(ctx: &mut Ctx, room: Rect, text: &str, mono: bool) {
    let style = match mono {
        true => ctx.styles.code(Role::Text),
        false => ctx.styles.body(Role::Text),
    };
    Label::new(text, style).draw(ctx, room);
}

/// A source's slot: its picker, then the gap's cost in its own column.
fn noted(ctx: &mut Ctx, room: Rect, value: &Value) {
    let Value::Mapped {
        shown,
        role,
        target,
        note,
    } = value
    else {
        return;
    };
    let [pick, rest] = row_in(
        room,
        [Spec::default().width(ctx.tokens.aside_mid), Spec::fill()],
    );
    picked(ctx, pick, (shown, *role, target), None);
    if let Some((note, role)) = note {
        Label::new(note, ctx.styles.small(*role)).draw(ctx, rest);
    }
}

/// A value as the picker that changes it, and the action beside it.
fn picked(
    ctx: &mut Ctx,
    mut room: Rect,
    (shown, role, target): (&str, Role, &Target),
    act: Option<&(&'static str, Target)>,
) {
    let (card, hover, sm) = (
        ctx.styles.glass_card(),
        ctx.styles.glass_hover(),
        ctx.tokens.sm,
    );
    let mut pick = picker(shown, target.clone(), role, card, hover);
    pick.glass = true;
    pick.left(ctx, &mut room, sm);
    if let Some((word, at)) = act {
        let act = Button::glass(word, at.clone(), Role::Muted, &ctx.styles);
        act.left(ctx, &mut room, sm);
    }
}

/// A count between the step down, when it has one, and the step up.
fn stepped(
    ctx: &mut Ctx,
    mut room: Rect,
    shown: &str,
    (less, more): (Option<Preference>, Preference),
) {
    let sm = ctx.tokens.sm;
    let styles = ctx.styles;
    let step = |word, to| Button::glass(word, Target::SetPreference(to), Role::Muted, &styles);
    if let Some(less) = less {
        step("−", less).left(ctx, &mut room, sm);
    }
    Label::new(shown, ctx.styles.code(Role::Text)).left(ctx, &mut room, sm);
    step("+", more).left(ctx, &mut room, sm);
}

/// A row of words, the ones held in the text's colour, the rest in `quiet`.
fn held_words(
    ctx: &mut Ctx,
    mut room: Rect,
    words: impl Iterator<Item = (&'static str, bool, Target)>,
    quiet: Role,
) {
    let sm = ctx.tokens.sm;
    for (word, held, target) in words {
        let role = if held { Role::Text } else { quiet };
        Button::glass(word, target, role, &ctx.styles).left(ctx, &mut room, sm);
    }
}

/// A field on its own ground, raised while it has the keys.
fn input(ctx: &mut Ctx, room: Rect, (shown, caret): (&str, Option<&str>), target: &Target) {
    let sm = ctx.tokens.sm;
    let field = room.pad(Edges::across(0.0, sm));
    let (ground, role) = match caret {
        Some(_) => (ctx.styles.glass_chosen(), Role::Text),
        None => (ctx.styles.glass_hover(), Role::Muted),
    };
    Panel::default().ground(ground).radius(sm).draw(ctx, field);
    ctx.hit(field, target.clone());
    let text = field.pad(Edges::across(sm, sm));
    let style = ctx.styles.code(role);
    Label::new(shown, style).draw(ctx, text);
    if let Some(before) = caret {
        caret_after(ctx, text, 0.0, before, style);
    }
}
