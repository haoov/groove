//! The controllers: commands go down, continuations come back, events arrive, on one thread.

pub mod agent;
pub mod alert;
pub mod asker;
pub mod chart;
pub mod cluster;
pub mod config;
pub mod delivery;
pub mod routine;
pub mod session;
pub mod shell;
pub mod task;
pub mod tools;
pub mod workspace;

mod command;
mod event;
mod grid;
mod services;
mod spawn;
mod state;
mod timeline;

#[cfg(test)]
mod tests;

pub use command::{Command, dispatch};
pub use event::{Event, Window, apply};
pub use services::Services;
pub use spawn::{Continuation, Deliver, Detached, Spawner, SyncSpawner, TokioSpawner};
pub use state::{AppState, Env, Pending, Told};

pub use groove_agent_service as agent_service;
pub use groove_alert_service as alert_service;
pub use groove_cluster_service as cluster_service;
pub use groove_config_service as config_service;
pub use groove_delivery_service as delivery_service;
pub use groove_routine_service as routine_service;
pub use groove_session_service as session_service;
pub use groove_shell_service as shell_service;
pub use groove_skill_service as skill_service;
pub use groove_task_service as task_service;
pub use groove_workspace_service as workspace_service;
