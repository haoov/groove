//! The Prometheus and Thanos query services a context runs, found by their labels.

use std::path::PathBuf;

use groove_kube::Client;
use groove_types::{MetricsService, Result};

use crate::unreachable;

const SELECTORS: [&str; 2] = [
    "app.kubernetes.io/name in (prometheus,thanos-query,thanos)",
    "operated-prometheus=true",
];

/// Thanos query first, then Prometheus, one entry a service.
pub async fn found(paths: &[PathBuf], context: &str) -> Result<Vec<MetricsService>> {
    let client = Client::shared(paths, context).await.map_err(unreachable)?;
    let mut all = Vec::new();
    for selector in SELECTORS {
        let listed = client.services(selector).await.map_err(unreachable)?;
        all.extend(listed.into_iter().filter(queries));
    }
    let mut services: Vec<MetricsService> = all.iter().filter_map(service).collect();
    services.sort_by_key(|one| (!one.name.contains("thanos"), one.label()));
    services.dedup();
    Ok(services)
}

/// Thanos' other parts, the store and the compactor among them, answer no query.
fn queries(found: &groove_kube::Found) -> bool {
    let label = |key: &str| {
        let held = found.labels.iter().find(|(k, _)| k == key);
        held.map(|(_, v)| v.as_str())
    };
    label("app.kubernetes.io/name") != Some("thanos")
        || matches!(
            label("app.kubernetes.io/component"),
            Some("query" | "query-frontend")
        )
}

fn service(found: &groove_kube::Found) -> Option<MetricsService> {
    let named = |name: &str| found.ports.iter().find(|(n, _)| n == name);
    let port = ["http", "web", "http-query"]
        .into_iter()
        .find_map(named)
        .or_else(|| found.ports.iter().find(|(_, p)| *p == 9090))
        .or(found.ports.first())?;
    Some(MetricsService {
        namespace: found.namespace.clone(),
        name: found.name.clone(),
        scheme: "http".into(),
        port: port.1,
    })
}
