//! What the graphs tab remembers between frames: the cursor, and the form being typed.

use groove_controllers::{Command, chart};
use groove_types::{Chart, ChartOrigin, ChartRange, NewChart, SessionId, Timestamp};
use groove_ui_kit::widgets::Field;

/// What a click on the graphs tab lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartHit {
    /// A span back from now, in seconds.
    Last(i64),
    /// The fixed window, its fields opened.
    Between,
    New,
    Edit(i64),
    Remove(i64),
    /// A chart's lines, where the pointer moves the shared cursor.
    Plot(i64),
    Field(usize),
    Apply,
    Cancel,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct GraphsUi {
    /// The moment the shared cursor stands on, while the pointer is over a chart.
    pub cursor: Option<i64>,
    pub form: Option<Form>,
}

/// What a form is typed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formed {
    /// A chart: a new one, or the one edited and who put it there.
    Chart(Option<(i64, ChartOrigin)>),
    Between,
}

/// A form: its fields, the one with the keys, and why it was refused last.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub of: Formed,
    pub fields: Vec<Field>,
    pub at: usize,
    pub refused: Option<String>,
}

const CHART: [&str; 4] = ["Title", "PromQL", "Unit", "Contexts"];
const BETWEEN: [&str; 2] = ["From", "To"];

impl Form {
    /// A chart's form, filled from `chart`, or empty on the contexts the session holds.
    pub fn chart(chart: Option<&Chart>, held: &[String]) -> Self {
        let values = match chart {
            Some(one) => [
                one.title.clone(),
                one.promql.clone(),
                one.unit.clone(),
                one.contexts.join(", "),
            ],
            None => [String::new(), String::new(), String::new(), held.join(", ")],
        };
        let of = Formed::Chart(chart.map(|one| (one.id, one.origin)));
        Self::filled(of, &values)
    }

    /// The fixed window's form, filled from the range shown at `now`.
    pub fn between(range: ChartRange, now: Timestamp) -> Self {
        let (from, to) = range.window(now);
        let values = [from, to].map(|one| Timestamp::new(one).rfc3339());
        Self::filled(Formed::Between, &values)
    }

    fn filled(of: Formed, values: &[String]) -> Self {
        let fields = values
            .iter()
            .map(|one| {
                let mut field = Field::default();
                field.set(one);
                field
            })
            .collect();
        Self {
            of,
            fields,
            at: 0,
            refused: None,
        }
    }

    pub fn labels(&self) -> &'static [&'static str] {
        match self.of {
            Formed::Chart(_) => &CHART,
            Formed::Between => &BETWEEN,
        }
    }

    pub fn field(&mut self) -> &mut Field {
        let at = self.at.min(self.fields.len().saturating_sub(1));
        &mut self.fields[at]
    }

    /// The field after the one with the keys, or before it, round.
    pub fn step(&mut self, forward: bool) {
        let len = self.fields.len().max(1);
        self.at = match forward {
            true => (self.at + 1) % len,
            false => (self.at + len - 1) % len,
        };
    }

    fn text(&self, at: usize) -> String {
        self.fields
            .get(at)
            .map(|one| one.text().trim().to_string())
            .unwrap_or_default()
    }

    /// What it asks of `session`, or why it cannot.
    pub fn command(&self, session: &SessionId) -> Result<Command, String> {
        let session = session.clone();
        let asked = match self.of {
            Formed::Between => {
                let time = |at| Timestamp::parse(&self.text(at)).map_err(|e| e.message);
                let (from, to) = (time(0)?, time(1)?);
                if to <= from {
                    return Err("the end comes before the start".into());
                }
                let range = ChartRange::Between { from, to };
                chart::Command::Range { session, range }
            }
            Formed::Chart(held) => {
                let written = self.text(3);
                let contexts = written.split([',', ' ']).filter(|one| !one.is_empty());
                let new = NewChart {
                    title: self.text(0),
                    promql: self.text(1),
                    unit: self.text(2),
                    contexts: contexts.map(str::to_string).collect(),
                    origin: held.map_or(ChartOrigin::User, |(_, origin)| origin),
                };
                if new.title.is_empty() || new.promql.is_empty() || new.contexts.is_empty() {
                    return Err("a chart needs a title, a query and a context".into());
                }
                match held {
                    None => chart::Command::Add {
                        session,
                        chart: new,
                    },
                    Some((id, _)) => chart::Command::Edit {
                        session,
                        chart: Chart {
                            id,
                            title: new.title,
                            unit: new.unit,
                            promql: new.promql,
                            contexts: new.contexts,
                            origin: new.origin,
                        },
                    },
                }
            }
        };
        Ok(Command::Chart(asked))
    }
}

/// What a container's describe offers to chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Cpu,
    Memory,
    Restarts,
}

/// Where a container stands: its context, namespace, pod and name.
pub struct Placed<'a> {
    pub context: &'a str,
    pub namespace: &'a str,
    pub pod: &'a str,
    pub container: &'a str,
}

impl Metric {
    /// The chart of this metric for one container, as describe puts it on the panel.
    pub fn chart(self, at: &Placed<'_>) -> NewChart {
        let Placed {
            context,
            namespace,
            pod,
            container,
        } = at;
        let labels = format!("namespace=\"{namespace}\", pod=\"{pod}\", container=\"{container}\"");
        let (title, unit, promql) = match self {
            Metric::Cpu => (
                "CPU",
                "cores",
                format!("sum(rate(container_cpu_usage_seconds_total{{{labels}}}[2m]))"),
            ),
            Metric::Memory => (
                "memory",
                "MiB",
                format!("sum(container_memory_working_set_bytes{{{labels}}}) / 2^20"),
            ),
            Metric::Restarts => (
                "restarts",
                "",
                format!("sum(kube_pod_container_status_restarts_total{{{labels}}})"),
            ),
        };
        NewChart {
            title: format!("{container} {title} · {pod}"),
            unit: unit.into(),
            promql,
            contexts: vec![context.to_string()],
            origin: ChartOrigin::Describe,
        }
    }
}
