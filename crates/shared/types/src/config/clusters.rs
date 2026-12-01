//! The kubeconfig contexts Groove knows, each with a configuration of its own.

use crate::MetricsService;

/// One context added to Groove. The credentials stay in the kubeconfig.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClusterConfig {
    pub context: String,
    #[serde(default)]
    pub hue: Hue,
    /// No write at all, by the user or the agent.
    #[serde(default)]
    pub read_only: bool,
    /// Where its charts read Prometheus or Thanos; none charts nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<MetricsService>,
}

impl ClusterConfig {
    /// A context just added, in the first hue no other context holds.
    pub fn new(context: &str, taken: &[Hue]) -> Self {
        let hue = Hue::ALL
            .into_iter()
            .find(|one| !taken.contains(one))
            .unwrap_or_default();
        Self {
            context: context.to_string(),
            hue,
            read_only: false,
            metrics: None,
        }
    }

    pub fn change(&mut self, change: ClusterChange) {
        match change {
            ClusterChange::ReadOnly(on) => self.read_only = on,
            ClusterChange::Hue(hue) => self.hue = hue,
            ClusterChange::Metrics(metrics) => self.metrics = metrics,
        }
    }
}

/// One setting of a context changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClusterChange {
    ReadOnly(bool),
    Hue(Hue),
    Metrics(Option<MetricsService>),
}

/// The colour a context is drawn in, wherever it appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hue {
    #[default]
    Sapphire,
    Mauve,
    Pink,
    Teal,
    Flamingo,
    Sky,
}

impl Hue {
    pub fn name(self) -> &'static str {
        match self {
            Hue::Sapphire => "sapphire",
            Hue::Mauve => "mauve",
            Hue::Pink => "pink",
            Hue::Teal => "teal",
            Hue::Flamingo => "flamingo",
            Hue::Sky => "sky",
        }
    }
}

impl Hue {
    pub const ALL: [Hue; 6] = [
        Hue::Sapphire,
        Hue::Mauve,
        Hue::Pink,
        Hue::Teal,
        Hue::Flamingo,
        Hue::Sky,
    ];
}
