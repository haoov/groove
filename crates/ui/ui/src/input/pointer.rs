//! What a press, a drag and a click do, through what the last frame drew.

mod agent;
mod alerts;
mod board;
mod clusters;
mod drag;
mod focus;
mod graphs;
mod menu;
mod rail;
mod resources;
mod settings;
mod shell;
mod sidebar;
mod skilled;
mod surface;

pub(super) use graphs::{applied as graph_applied, pointed as graph_pointed};
pub(super) use menu::asked;
pub(super) use sidebar::act_on;
pub(super) use surface::{at, middle};

use groove_controllers::{AppState, Command, delivery, task, workspace};
use groove_types::DiffView;

use self::board::{carried, opened_session, takes};
pub(super) use self::board::{opened_from_board, reads as board_reads};
pub(super) use self::drag::nudged;
use self::drag::{counted, drag_to, grab};
use self::focus::focused;
use self::menu::{chosen, lose, palette_row, select_worktree};
use self::sidebar::{finding, narrowing, note_at, paned, twisty};
use self::surface::{
    blamed, closing, defined, extended, folded, in_files, jump, landed, lensed, reached, switch,
    unfolded,
};
use super::selection;
use crate::hit::{Hits, Target};
use crate::views::session::Tab;
use crate::{Held, Overlay, Ui};
use groove_ui_kit::base::ctx::Metrics;

/// A press on a boundary takes hold of it; anywhere else is a click.
pub(super) fn press(
    x: f32,
    y: f32,
    mods: super::Modifiers,
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    metrics: Metrics,
) -> Vec<Command> {
    ui.clicked = Some(counted(ui.clicked, x, y, metrics));
    ui.agent.bypassed = mods.shift;
    match hits.at(x, y) {
        Some(Target::Split(edge)) => grab(ui, edge, x, y, metrics),
        Some(Target::Place(id)) => takes(ui, id),
        Some(Target::ResourceEdge(label)) => resources::held(ui, app, hits, (label, x)),
        Some(Target::AlertEdge(label)) => alerts::held(ui, hits, (label, x)),
        Some(Target::ResourceCopy(_, Some(opens))) if mods.ctrl => resources::followed(ui, *opens),
        Some(target) if mods.ctrl && board::opens(&target) => opened_from_board(target, ui, false),
        Some(Target::Code) if mods.ctrl => defined(ui, app, hits, metrics, (x, y)),
        Some(Target::Session(id)) => {
            rail::takes(ui, app, &id, (x, y), metrics);
            click(x, y, ui, app, hits, metrics)
        }
        _ => click(x, y, ui, app, hits, metrics),
    }
}

/// The pointer let go: whatever a drag carried lands.
pub(super) fn dropped(ui: &mut Ui, app: &AppState) -> Vec<Command> {
    let mut out = board::dropped(ui, app);
    out.extend(rail::dropped(ui, app));
    out
}

/// The pointer moved: a boundary follows it, or the open file holds more.
pub(super) fn moved(
    x: f32,
    y: f32,
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    metrics: Metrics,
) -> Vec<Command> {
    match &ui.held {
        Some(Held::Edge(_)) => drag_to(ui, x, y, metrics),
        Some(Held::Task(_)) => carried(x, y, ui, app, metrics),
        Some(Held::Session { .. }) => rail::carried(y, ui, app, metrics),
        Some(Held::Lens) => lensed(y, ui, app, hits, metrics),
        Some(Held::Clicking(_) | Held::Selecting(_)) => {
            return selection::carried(ui, app, (x, y), hits, metrics);
        }
        Some(Held::Text) => return extended((x, y), ui, app, hits, metrics),
        Some(Held::Column(_)) => resources::dragged(ui, x, metrics),
        None => {
            graphs::pointed(ui, app, hits, (x, y));
        }
    }
    Vec::new()
}

/// What was drawn under the point, acted on. Anywhere else closes the palette.
fn click(
    x: f32,
    y: f32,
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    metrics: Metrics,
) -> Vec<Command> {
    let target = hits.at(x, y);
    let inside = matches!(target, Some(Target::Palette | Target::PaletteRow(_)));
    if ui.palette().is_some() && !inside {
        ui.overlay = None;
        return Vec::new();
    }
    if ui.menu().is_some() || matches!(ui.overlay, Some(Overlay::Scope(_))) {
        return chosen(target, ui, app);
    }
    focused(&target, ui);
    acted(target, (x, y), ui, app, hits, metrics)
}

/// What one target does when it is clicked.
fn acted(
    target: Option<Target>,
    point: (f32, f32),
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    metrics: Metrics,
) -> Vec<Command> {
    if let Some(commands) = elsewhere(target.as_ref(), point, ui, app, hits, metrics) {
        return commands;
    }
    match target {
        Some(Target::Tab(tab)) => tabbed(ui, tab),
        Some(Target::Fold) => aside(ui),
        Some(Target::Worktree(worktree)) => select_worktree(app, worktree),
        Some(Target::File(path)) => opened(ui, app, path, metrics),
        Some(Target::View(view)) => viewing(ui, app, view, (hits, metrics)),
        Some(Target::Mode(mode)) => vec![Command::Workspace(workspace::Command::SetMode { mode })],
        Some(Target::Code) => selecting(point, ui, app, hits, metrics),
        Some(Target::Read(path)) => one(workspace::Command::MarkRead { path }),
        Some(Target::Note(origin, button)) => surface::noted(ui, app, origin, button),
        Some(Target::Compose(asked)) => surface::composing(ui, asked),
        Some(Target::Head(path)) => folded(ui, app, metrics, path),
        Some(Target::Gap { row, way }) => one(workspace::Command::OpenGap { row, way }),
        Some(Target::Term(term)) => narrowing(ui, term),
        Some(Target::Finding) => finding(ui),
        Some(Target::Found(at)) => reached(ui, app, (hits, metrics), at),
        Some(Target::FoundIn(path)) => shut(ui, path),
        Some(Target::Map) => mapping(point.1, ui, app, hits, metrics),
        Some(Target::PaletteRow(at)) => palette_row(at, ui, app),
        Some(target @ (Target::Pane(_) | Target::Showing(_))) => paned(ui, target),
        Some(Target::NoteAt(at)) => note_at(ui, app, metrics, at),
        Some(Target::Commit(sha)) => one(workspace::Command::OpenCommit { sha }),
        Some(Target::Blamed(sha)) => blamed(ui, sha),
        Some(Target::Working) => one(workspace::Command::LeaveCommit),
        Some(target @ (Target::Dir(_) | Target::Group(_))) => twisty(ui, target),
        Some(target @ Target::Review(..)) => opened_from_board(target, ui, true),
        one => tasked(one, ui, app),
    }
}

/// What the task and its MR are asked from the pages that show them.
fn tasked(target: Option<Target>, ui: &mut Ui, app: &AppState) -> Vec<Command> {
    match target {
        Some(Target::Refresh) => vec![Command::Delivery(delivery::Command::RefreshMr)],
        Some(Target::MrPage(url)) => vec![Command::Delivery(delivery::Command::BrowseMr { url })],
        Some(Target::TaskPage(url) | Target::Link(url)) => one_task(task::Command::Browse { url }),
        Some(Target::LogRemove(entry)) => removed(app, entry),
        Some(Target::Chart(hit)) => graphs::clicked(hit, ui, app),
        Some(one @ (Target::ChartThis(..) | Target::ContainerUsage(..))) => {
            graphs::this(one, ui, app)
        }
        one => staging(one, ui, app),
    }
}

/// What the change itself is asked to keep or give up.
fn staging(target: Option<Target>, ui: &mut Ui, app: &AppState) -> Vec<Command> {
    match target {
        Some(Target::OpenTab(path)) => in_files(ui, app, path),
        Some(Target::CloseTab(path)) => closing(ui, app, path),
        Some(Target::Stage(path)) => one(workspace::Command::Stage { path }),
        Some(Target::Unstage(path)) => one(workspace::Command::Unstage { path }),
        Some(Target::Discard) => lose(ui),
        Some(Target::Keep) => kept(ui),
        Some(Target::Step(by)) => stepped(ui, by),
        Some(Target::Block(line)) => surface::fold(ui, app, line),
        _ => Vec::new(),
    }
}

/// One entry off the selected session's log.
fn removed(app: &AppState, entry: i64) -> Vec<Command> {
    let Some(session) = app.session.selected.clone() else {
        return Vec::new();
    };
    let remove = groove_controllers::session::Command::RemoveLogEntry { session, entry };
    vec![Command::Session(remove)]
}

fn one(command: workspace::Command) -> Vec<Command> {
    vec![Command::Workspace(command)]
}

fn one_task(command: task::Command) -> Vec<Command> {
    vec![Command::Task(command)]
}
fn tabbed(ui: &mut Ui, tab: Tab) -> Vec<Command> {
    if tab == ui.session.tab && !ui.session.stowed {
        ui.session.stowed = true;
        ui.focus = crate::Focus::Agent;
        return Vec::new();
    }
    (ui.session.tab, ui.session.going) = (tab, None);
    ui.session.stowed = false;
    Vec::new()
}

/// The sidebar folded away, or back.
fn aside(ui: &mut Ui) -> Vec<Command> {
    ui.session.folded = !ui.session.folded;
    Vec::new()
}

/// In the diff, the stream at the file's rows; anything else, the file in the Files tab.
fn opened(ui: &mut Ui, app: &AppState, path: String, metrics: Metrics) -> Vec<Command> {
    if ui.session.tab == Tab::Diff && jump(ui, app, &path, metrics) {
        return unfolded(app, path);
    }
    in_files(ui, app, path)
}

fn viewing(ui: &mut Ui, app: &AppState, view: DiffView, at: (&Hits, Metrics)) -> Vec<Command> {
    switch(ui, app, view, at);
    Vec::new()
}

/// A press in the rows lands the caret and starts a selection.
fn selecting(
    point: (f32, f32),
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    metrics: Metrics,
) -> Vec<Command> {
    ui.held = Some(Held::Text);
    landed(ui, app, hits, metrics, point)
}

/// One file's found lines hidden under their own row, or shown again.
fn shut(ui: &mut Ui, path: String) -> Vec<Command> {
    groove_types::toggle(&mut ui.session.shut, path);
    Vec::new()
}

/// A press on the change column takes hold of the lens.
fn mapping(y: f32, ui: &mut Ui, app: &AppState, hits: &Hits, metrics: Metrics) -> Vec<Command> {
    ui.held = Some(Held::Lens);
    lensed(y, ui, app, hits, metrics);
    Vec::new()
}

/// The scale a row asks, one step down or up.
fn stepped(ui: &mut Ui, by: i32) -> Vec<Command> {
    if let Some(Overlay::Losing(crate::Losing::Row(written))) = &mut ui.overlay
        && let crate::views::session::resources::Write::Scale(count) = &mut written.write
    {
        *count = count.saturating_add_signed(by);
    }
    Vec::new()
}

fn kept(ui: &mut Ui) -> Vec<Command> {
    ui.close(|one| matches!(one, Overlay::Losing(_)));
    Vec::new()
}

/// What another surface answers for: the board's own rows, or the rail's.
fn elsewhere(
    target: Option<&Target>,
    point: (f32, f32),
    ui: &mut Ui,
    app: &AppState,
    hits: &Hits,
    metrics: Metrics,
) -> Option<Vec<Command>> {
    let target = target?;
    board::acted(target, ui)
        .or_else(|| rail::acted(target, ui, app))
        .or_else(|| alerts::acted(target, ui, app))
        .or_else(|| agent::acted(target, point, ui, app, metrics))
        .or_else(|| shell::acted(target, point, ui, app, (hits, metrics)))
        .or_else(|| settings::acted(target, ui, app, hits))
        .or_else(|| resources::acted(target, ui, app, hits))
}
