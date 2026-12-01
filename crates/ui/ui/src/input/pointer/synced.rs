//! An Application's resource synced alone, from its row in the Application's tab.

use groove_controllers::AppState;
use groove_controllers::cluster_service::SyncResource;
use groove_types::{AppResource, SessionId};

use crate::hit::Target;
use crate::views::session::resources::{Write, Written};
use crate::{Losing, Ui};

/// A sync of the resource `target` stands for, when it is out of sync or to prune; else nothing.
pub(super) fn one(ui: &Ui, app: &AppState, session: &SessionId, target: &Target) -> Vec<Losing> {
    let Some(tab) = ui.session.resources.tab() else {
        return Vec::new();
    };
    let read = tab.link.read(app);
    let Some(part) = read.and_then(|one| one.app.as_deref()) else {
        return Vec::new();
    };
    let found = part.resources.iter().find(|one| stands_for(one, target));
    let Some(one) = found.filter(|one| one.out_of_sync() || one.prune) else {
        return Vec::new();
    };
    let resource = SyncResource {
        group: one.group.clone(),
        kind: one.kind.clone(),
        namespace: one.namespace.clone(),
        name: one.name.clone(),
    };
    vec![Losing::Row(Box::new(Written {
        session: session.clone(),
        uid: String::new(),
        link: tab.link.clone(),
        write: Write::Sync { prune: one.prune },
        resources: vec![resource],
    }))]
}

/// Whether the row `target` stands for is `one`: by its drift's path, or by the object it opens.
fn stands_for(one: &AppResource, target: &Target) -> bool {
    match target {
        Target::ResourceDrift(path, _) => {
            *path == groove_types::drift_path(&one.kind, one.namespace.as_deref(), &one.name)
        }
        Target::ResourceOpen(link) => {
            let kind = &link.kind;
            kind.kind == one.kind
                && kind.group == one.group
                && link.name == one.name
                && link.namespace == one.namespace
        }
        _ => false,
    }
}
