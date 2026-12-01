//! The clipboard into whatever holds the keyboard, and where a paste would land.

use groove_controllers::{AppState, Command, agent};

use super::keys;
use super::typed::{self, Typed};
use crate::hit::Hits;
use crate::{Focus, Overlay, Surface, Ui};
use groove_ui_kit::base::ctx::Metrics;

type Seen<'a> = (&'a Hits, Metrics);

/// What holds the keyboard for a paste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sink {
    Scope,
    Palette,
    Settings,
    Field(Typed),
    Find,
    Agent,
    Terminal,
    Buffer,
}

/// Where a paste would land now: the field, the session, and the shell for a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aim {
    sink: Option<Sink>,
    session: Option<groove_types::SessionId>,
    shell: Option<u64>,
}

pub fn aim(ui: &Ui, app: &AppState) -> Aim {
    let sink = sink(ui, app);
    let session = app.session.selected.clone();
    let shell = match sink {
        Some(Sink::Terminal) => session
            .as_ref()
            .and_then(|one| app.shell.shells(one))
            .and_then(|one| one.focused()),
        _ => None,
    };
    Aim {
        sink,
        session,
        shell,
    }
}

fn sink(ui: &Ui, app: &AppState) -> Option<Sink> {
    if matches!(ui.overlay, Some(Overlay::Scope(_))) {
        return Some(Sink::Scope);
    }
    if ui.palette().is_some() {
        return Some(Sink::Palette);
    }
    if ui.settings.open {
        return Some(Sink::Settings);
    }
    if ui.showing(app) == Surface::Board {
        return None;
    }
    if let Some(typed) = typed::keyed(ui, app) {
        return Some(Sink::Field(typed));
    }
    let session = &ui.session;
    if session.finds() && session.find.as_ref().is_some_and(|find| find.typing) {
        return Some(Sink::Find);
    }
    Some(match ui.focus {
        Focus::Agent => Sink::Agent,
        Focus::Terminal => Sink::Terminal,
        _ => Sink::Buffer,
    })
}

/// The clipboard into whatever holds the keyboard: a field here, a buffer by command.
pub(super) fn pasted(text: &str, ui: &mut Ui, app: &AppState, seen: Seen) -> Vec<Command> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    match sink(ui, app) {
        Some(Sink::Scope) => {
            if let Some(Overlay::Scope(scoping)) = &mut ui.overlay {
                scoping.query.paste(text);
            }
            keys::scope_changed(ui);
        }
        Some(Sink::Palette) => {
            if let Some(palette) = ui.palette_mut() {
                palette.query.paste(text);
                palette.selected = 0;
            }
        }
        Some(Sink::Settings) => return pasted_in_settings(text, ui, app),
        Some(Sink::Field(typed)) => return pasted_in_field(typed, text, ui),
        Some(Sink::Find) => return pasted_in_find(text, ui, app, seen),
        Some(Sink::Agent) => return typed_at_agent(text, app),
        Some(Sink::Terminal) => return typed_at_shell(text, app),
        Some(Sink::Buffer) => return pasted_in_buffer(text, ui, app),
        None => {}
    }
    Vec::new()
}

/// The clipboard into the session's field that has the keys, as typing it would.
fn pasted_in_field(typed: Typed, text: &str, ui: &mut Ui) -> Vec<Command> {
    let session = &mut ui.session;
    match typed {
        Typed::Naming => {
            if let Some(naming) = session.naming.as_mut() {
                naming.field.paste(text);
            }
        }
        Typed::Chart => {
            if let Some(form) = session.graphs.form.as_mut() {
                form.field().paste(text);
            }
        }
        Typed::Noting => {
            if let Some(noting) = session.noting.as_mut() {
                noting.buffer.edit(&lines(text));
            }
        }
        Typed::Bar(term) => {
            session.bar.of(term).paste(text);
            return keys::searches(ui);
        }
        Typed::Search => {
            session.resources.search.paste(text);
            keys::search_changed(ui);
        }
        Typed::ArgoSearch => {
            if let Some(tab) = session.resources.tab_mut() {
                tab.argo.search.paste(text);
                tab.scroll = 0.0;
            }
        }
    }
    Vec::new()
}

/// Text for a buffer of many lines: as pasted, its carriage returns gone.
fn lines(text: &str) -> groove_types::Edit {
    groove_types::Edit::Insert(text.replace('\r', ""))
}

fn pasted_in_find(text: &str, ui: &mut Ui, app: &AppState, seen: Seen) -> Vec<Command> {
    if let Some(find) = ui.session.find.as_mut() {
        find.query.paste(text);
    }
    keys::refound(ui, app, seen)
}

/// The clipboard into the buffer the keyboard edits.
fn pasted_in_buffer(text: &str, ui: &Ui, app: &AppState) -> Vec<Command> {
    crate::editor::Editing::keyed(app, ui)
        .and_then(|one| one.pasted(text))
        .into_iter()
        .collect()
}

/// The clipboard in the search while typing, else at a running sign-in.
fn pasted_in_settings(text: &str, ui: &mut Ui, app: &AppState) -> Vec<Command> {
    if ui.settings.typing {
        ui.settings.search.paste(text);
        return Vec::new();
    }
    if let Some(field) = ui.settings.draft.as_mut().and_then(|one| one.focused()) {
        field.paste(text.trim());
        return Vec::new();
    }
    if app.config.login.is_none() {
        return Vec::new();
    }
    let paste = groove_controllers::config::Command::PasteLogin {
        text: text.to_string(),
    };
    vec![Command::Config(paste)]
}

/// The clipboard at the open session's selected terminal.
fn typed_at_shell(text: &str, app: &AppState) -> Vec<Command> {
    let Some(session) = app.session.selected.clone() else {
        return Vec::new();
    };
    let Some(id) = app.shell.shells(&session).and_then(|one| one.focused()) else {
        return Vec::new();
    };
    let text = text.to_string();
    vec![Command::Shell(groove_controllers::shell::Command::Paste {
        session,
        id,
        text,
    })]
}

/// The clipboard at the agent of the open session.
fn typed_at_agent(text: &str, app: &AppState) -> Vec<Command> {
    let Some(session) = app.session.selected.clone() else {
        return Vec::new();
    };
    vec![Command::Agent(agent::Command::Paste {
        session,
        text: text.to_string(),
    })]
}
