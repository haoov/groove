//! A chart a session keeps: one PromQL read on one or more contexts, and what it read.

mod range;
mod series;

pub use range::{ChartRange, POINTS};
pub use series::{SERIES_MAX, Series, Summary, Trend, tail};

/// The Prometheus or Thanos service of a context, reached through the API server's proxy.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MetricsService {
    pub namespace: String,
    pub name: String,
    #[serde(default = "http")]
    pub scheme: String,
    pub port: u16,
}

fn http() -> String {
    "http".into()
}

impl MetricsService {
    /// `namespace/name:port`, as Settings shows it.
    pub fn label(&self) -> String {
        format!("{}/{}:{}", self.namespace, self.name, self.port)
    }
}

/// Who put a chart on the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartOrigin {
    #[default]
    Agent,
    User,
    Describe,
    Alert,
}

impl ChartOrigin {
    pub fn name(self) -> &'static str {
        match self {
            ChartOrigin::Agent => "agent",
            ChartOrigin::User => "you",
            ChartOrigin::Describe => "describe",
            ChartOrigin::Alert => "alert",
        }
    }

    pub fn parse(name: &str) -> Self {
        match name {
            "you" | "user" => ChartOrigin::User,
            "describe" => ChartOrigin::Describe,
            "alert" => ChartOrigin::Alert,
            _ => ChartOrigin::Agent,
        }
    }
}

/// One card of a session's graphs panel.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chart {
    pub id: i64,
    pub title: String,
    pub unit: String,
    pub promql: String,
    /// The contexts the query runs on, each drawn in its hue.
    pub contexts: Vec<String>,
    pub origin: ChartOrigin,
}

/// A chart not stored yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewChart {
    pub title: String,
    pub unit: String,
    pub promql: String,
    pub contexts: Vec<String>,
    pub origin: ChartOrigin,
}

/// The PromQL a Prometheus graph link carries in `g0.expr`, as Alertmanager links an alert.
pub fn expression_of(url: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    let query = query.split('#').next().unwrap_or_default();
    let expr = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("g0.expr="))?;
    let decoded = decoded(expr)?;
    (!decoded.trim().is_empty()).then_some(decoded)
}

fn decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = text.get(at + 1..at + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                at += 2;
            }
            other => out.push(other),
        }
        at += 1;
    }
    String::from_utf8(out).ok()
}
