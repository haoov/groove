//! Data and pure rules. No IO, no async, nothing with a side effect.

mod activity;
mod aging;
mod alert;
mod annotation;
mod approval;
mod argo;
mod attention;
mod cells;
mod chart;
mod chord;
mod cluster;
mod config;
mod delivery;
mod described;
mod diagnostic;
mod diff;
mod editing;
mod environment;
mod error;
pub mod front_matter;
mod health;
mod ids;
pub mod json;
mod logs;
mod mapping;
mod mr;
mod naming;
mod narrowing;
mod note;
mod panes;
mod quantity;
mod repo;
mod review;
mod routine;
mod secret;
mod session;
mod sought;
mod syntax;
mod task;
mod terminal;
mod time;
mod timeline;
mod toggle;

#[cfg(test)]
mod tests;

pub use activity::{AgentStatus, Ask, AttentionClass, HookKind, SessionActivity, ToolCall};
pub use aging::{Aging, agings, human_age, tells_time};
pub use alert::{Alert, AlertChild, AlertsConfig};
pub use annotation::{Annotation, AnnotationStatus};
pub use approval::{Approval, Decision, Origin};
pub use argo::{
    AppCondition, AppPart, AppResource, AppSource, Destination, Operation, SyncedResource,
    server_of, sync_policy,
};
pub use attention::{Attention, MrFacts, Thresholds, attention, starts_today};
pub use cells::{cell_value, compare_cells};
pub use chart::{
    Chart, ChartOrigin, ChartRange, MetricsService, NewChart, POINTS, SERIES_MAX, Series, Summary,
    Trend, expression_of, tail,
};
pub use chord::{Chord, Stroke};
pub use cluster::{
    Attached, Builtin, KindHeading, KubeAuth, KubeContext, KubeKind, Login, ObjectRow, TableColumn,
    Target, WatchKey,
};
pub use config::{
    ClusterChange, ClusterConfig, Config, ConfigView, EstimateUnit, FilterConfig, FontFamily,
    GitConfig, GithubConfig, GithubView, Hue, LanguageServer, NotionConfig, NotionView,
    Preferences, PriorityMap, PropertyNames, REDACTED, RoutinesConfig, SharedConfig, StatusMap,
    ThemeName, UiConfig,
};
pub use delivery::{MrDelivery, Standing, Step, WorktreeDelivery};
pub use described::{
    Condition, Container, Described, Ended, EventRow, FollowKey, Owner, PodPart, State, Usage, Used,
};
pub use diagnostic::{Completion, Diagnostic, Location, Severity};
pub use diff::{
    BlameLine, CommitEntry, DiffMode, DiffView, FileDiff, FileStatus, Hunk, LineMark, RepoDiff,
    Row, RowKind, TEXT_MAX_BYTES, is_sha, short_sha, subject_of,
};
pub use editing::{Caret, Edit, Indent, Motion, Selection};
pub use environment::{Found, Tool};
pub use error::{Error, ErrorKind, Result};
pub use health::{Health, count_health, ready_health, status_health};
pub use ids::{AnnotationId, ApprovalId, ExternalId, MrId, RepoId, SessionId, WorktreeId};
pub use logs::{Level, LogKey, LogLine, LogRange, LogSource, LogTime, level, log_time};
pub use mapping::{Kind, Mapped, Mapping, Property};
pub use mr::{
    CiState, CiStatus, Forge, Mr, MrApproval, MrDetails, MrNote, MrState, MrThread, NotePosition,
    ReviewState, ReviewVerdict, Reviewer,
};
pub use naming::{explorer_branch, is_explorer_branch, names_session};
pub use narrowing::{fuzzy, narrows, occurrences, score};
pub use note::{Anchor, LABELS, Labelled, Note, NoteOrigin, Said, decorated, labelled};
pub use panes::Panes;
pub use quantity::{Gauge, Pressure, bytes, cores, gauge, quantity};
pub use repo::{PoolEntry, Repo, Worktree, WorktreeSpec, WorktreeStatus};
pub use review::{ReviewMr, review_for, review_of};
pub use routine::{Action, Routine, RoutineKind, Trigger};
pub use secret::Secret;
pub use session::{LogEntry, Section, Session, SessionKind, SessionState, Skill};
pub use sought::{Sought, ranked, runs, sought, spans};
pub use syntax::{Capture, Highlight, spans_within};
pub use task::{Priority, ProviderId, StatusIntent, Task, TaskDates, TaskKey, TimeSummary, hours};
pub use terminal::{AnsiPalette, Rgb, Screen, ScreenCell, Selected};
pub use time::{Day, Timestamp};
pub use timeline::{TimelineEvent, TimelineKind};
pub use toggle::toggle;
