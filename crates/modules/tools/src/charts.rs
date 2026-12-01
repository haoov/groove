//! The charts of the session's graphs panel: added, read back, removed, and the range they share.

use crate::{Tool, number, strings, takes, text};

fn chart_add() -> Tool {
    Tool {
        name: "chart_add",
        description: "Add a chart to this session's graphs panel: one PromQL query run on each \
             context named, through that context's Prometheus or Thanos, as the user. Each \
             context must be one the session holds and one Settings gives a metrics service. \
             The chart shows the panel's range; set it with chart_range. Answers the chart's \
             id. Read it back with chart_read."
            .to_string(),
        schema: takes(
            &["contexts", "promql", "title"],
            vec![
                (
                    "contexts",
                    strings("The kubeconfig contexts to run the query on, each one a series set."),
                ),
                ("promql", text("The PromQL query, as Prometheus reads it.")),
                (
                    "title",
                    text("A short title for the card: `Webserver p99 latency`."),
                ),
                (
                    "unit",
                    text("The unit of the values: `ms`, `cores`, `MiB`, `req/s`."),
                ),
            ],
        ),
        writes: false,
        verb: "read",
        subject: &["title"],
    }
}

fn chart_read() -> Tool {
    Tool {
        name: "chart_read",
        description: "Read a chart of this session's graphs panel again, over the panel's \
             range. Answers each series by context and labels with its min, max, last value \
             and trend, then the session's pushes and cluster writes in the range. Omit \
             chart_id to read every chart."
            .to_string(),
        schema: takes(
            &[],
            vec![("chart_id", number("The chart, as chart_add answered."))],
        ),
        writes: false,
        verb: "read",
        subject: &["chart_id"],
    }
}

fn chart_remove() -> Tool {
    Tool {
        name: "chart_remove",
        description: "Remove a chart from this session's graphs panel.".to_string(),
        schema: takes(
            &["chart_id"],
            vec![("chart_id", number("The chart, as chart_add answered."))],
        ),
        writes: false,
        verb: "read",
        subject: &["chart_id"],
    }
}

fn chart_range() -> Tool {
    Tool {
        name: "chart_range",
        description: "Set the one range every chart of this session's panel shows: `last` \
             back from now (15m, 1h, 6h, 1d, 7d), read again every 30 s, or a fixed window \
             from `from` to `to` (RFC 3339 times), read once."
            .to_string(),
        schema: takes(
            &[],
            vec![
                ("last", text("A span back from now: 15m, 1h, 6h, 1d, 7d.")),
                (
                    "from",
                    text("The window's start, RFC 3339: 2026-11-25T03:10:00Z."),
                ),
                ("to", text("The window's end, RFC 3339.")),
            ],
        ),
        writes: false,
        verb: "read",
        subject: &["last", "from"],
    }
}

pub(crate) fn all() -> Vec<Tool> {
    vec![chart_add(), chart_read(), chart_remove(), chart_range()]
}
