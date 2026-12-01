use crate::{
    AppState, Services, Spawner, agent, alert, chart, cluster, config, delivery, session, shell,
    task, workspace,
};

/// One variant per controller function, grouped by controller.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Task(task::Command),
    Session(session::Command),
    Workspace(workspace::Command),
    Delivery(delivery::Command),
    Agent(agent::Command),
    Shell(shell::Command),
    Config(config::Command),
    Cluster(cluster::Command),
    Alert(alert::Command),
    Chart(chart::Command),
}

impl Command {
    /// `controller.function`: the palette entry, the tool name, the timeline label.
    pub fn id(&self) -> &'static str {
        match self {
            Command::Task(c) => c.id(),
            Command::Session(c) => c.id(),
            Command::Workspace(c) => c.id(),
            Command::Delivery(c) => c.id(),
            Command::Agent(c) => c.id(),
            Command::Shell(c) => c.id(),
            Command::Config(c) => c.id(),
            Command::Cluster(c) => c.id(),
            Command::Alert(c) => c.id(),
            Command::Chart(c) => c.id(),
        }
    }
}

/// The one match. The sync part runs now; the async part goes through the spawner.
pub fn dispatch(
    command: Command,
    state: &mut AppState,
    services: &Services,
    spawner: &dyn Spawner,
) {
    match command {
        Command::Task(c) => task::dispatch(c, state, services, spawner),
        Command::Session(c) => session::dispatch(c, state, services, spawner),
        Command::Workspace(c) => workspace::dispatch(c, state, services, spawner),
        Command::Delivery(c) => delivery::dispatch(c, state, services, spawner),
        Command::Agent(c) => agent::dispatch(c, state, services, spawner),
        Command::Shell(c) => shell::dispatch(c, state, services, spawner),
        Command::Config(c) => config::dispatch(c, state, services, spawner),
        Command::Cluster(c) => cluster::dispatch(c, state, services, spawner),
        Command::Alert(c) => alert::dispatch(c, state, services, spawner),
        Command::Chart(c) => chart::dispatch(c, state, services, spawner),
    }
}
