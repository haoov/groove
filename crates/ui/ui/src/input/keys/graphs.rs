//! The keys while a form of the graphs tab is typed in.

use groove_controllers::{AppState, Command};

use super::super::{Key, Modifiers};
use super::typing;
use crate::Ui;

pub(super) fn in_form(key: Key, mods: Modifiers, ui: &mut Ui, app: &AppState) -> Vec<Command> {
    let Some(form) = ui.session.graphs.form.as_mut() else {
        return Vec::new();
    };
    match key {
        Key::Escape => ui.session.graphs.form = None,
        Key::Enter => return crate::input::pointer::graph_applied(ui, app),
        Key::Tab => form.step(!mods.shift),
        key => {
            form.refused = None;
            typing(key, mods, form.field());
        }
    }
    Vec::new()
}
