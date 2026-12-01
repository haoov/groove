//! Range queries through a fake API server's service proxy.

use std::path::PathBuf;

use groove_types::{ChartRange, ErrorKind, MetricsService, SERIES_MAX, Timestamp};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::{Asked, found, range};

const PROXY: &str = "/api/v1/namespaces/monitoring/services/http:thanos-query:9090/proxy";

fn kubeconfig(dir: &std::path::Path, server: &str) -> PathBuf {
    let yaml = format!(
        "apiVersion: v1\nkind: Config\nclusters:\n- name: kind\n  cluster:\n    server: {server}\n\
users:\n- name: kind\n  user:\n    token: not-a-real-token\n\
contexts:\n- name: kind\n  context:\n    cluster: kind\n    user: kind\n"
    );
    let path = dir.join("config");
    std::fs::write(&path, yaml).expect("a kubeconfig written");
    path
}

fn thanos() -> MetricsService {
    MetricsService {
        namespace: "monitoring".into(),
        name: "thanos-query".into(),
        scheme: "http".into(),
        port: 9090,
    }
}

fn asked<'a>(service: &'a MetricsService, range: ChartRange) -> Asked<'a> {
    Asked {
        context: "kind",
        service,
        promql: "sum by (pod) (up{job=\"web\"})",
        range,
        now: Timestamp::new(10_000),
        since: None,
    }
}

fn matrix(count: usize) -> serde_json::Value {
    let one = |at: usize| {
        serde_json::json!({ "metric": { "pod": format!("web-{at}") },
        "values": [[6400.0, "1"], [6412.0, "NaN"], [6424.0, "3.5"]] })
    };
    serde_json::json!({ "status": "success",
        "data": { "resultType": "matrix", "result": (0..count).map(one).collect::<Vec<_>>() } })
}

#[tokio::test]
async fn a_range_query_asks_about_three_hundred_points_and_keeps_the_finite_ones() {
    let server = MockServer::start().await;
    Mock::given(path(format!("{PROXY}/api/v1/query_range")))
        .and(query_param("query", "sum by (pod) (up{job=\"web\"})"))
        .and(query_param("start", "6400"))
        .and(query_param("end", "10000"))
        .and(query_param("step", "12"))
        .and(query_param("timeout", "20s"))
        .respond_with(ResponseTemplate::new(200).set_body_json(matrix(1)))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().expect("a temp dir");
    let paths = [kubeconfig(dir.path(), &server.uri())];
    let service = thanos();
    let read = range(&paths, asked(&service, ChartRange::Last { seconds: 3600 })).await;
    let read = read.expect("a read");
    assert_eq!(read.series.len(), 1);
    assert_eq!(read.series[0].context, "kind");
    assert_eq!(read.series[0].points, [(6400, 1.0), (6424, 3.5)]);
}

#[tokio::test]
async fn a_long_range_reads_downsampled_data_and_the_series_stop_at_the_cap() {
    let server = MockServer::start().await;
    Mock::given(path(format!("{PROXY}/api/v1/query_range")))
        .and(query_param("max_source_resolution", "auto"))
        .respond_with(ResponseTemplate::new(200).set_body_json(matrix(SERIES_MAX + 3)))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().expect("a temp dir");
    let paths = [kubeconfig(dir.path(), &server.uri())];
    let service = thanos();
    let week = ChartRange::Last {
        seconds: 7 * 86_400,
    };
    let read = range(&paths, asked(&service, week)).await.expect("a read");
    assert_eq!(read.series.len(), SERIES_MAX);
    assert_eq!(read.dropped, 3);
}

#[tokio::test]
async fn a_refused_query_is_invalid_and_a_silent_service_is_io() {
    let server = MockServer::start().await;
    let bad = serde_json::json!({ "status": "error", "errorType": "bad_data",
        "error": "parse error at char 3" });
    Mock::given(path(format!("{PROXY}/api/v1/query_range")))
        .and(query_param("query", "up{"))
        .respond_with(ResponseTemplate::new(400).set_body_json(bad))
        .mount(&server)
        .await;
    Mock::given(path(format!("{PROXY}/api/v1/query_range")))
        .and(query_param("query", "up"))
        .respond_with(ResponseTemplate::new(503).set_body_string("no endpoints"))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().expect("a temp dir");
    let paths = [kubeconfig(dir.path(), &server.uri())];
    let service = thanos();
    let mut one = asked(&service, ChartRange::default());
    one.promql = "up{";
    let refused = range(&paths, one).await.expect_err("a refusal");
    assert_eq!(refused.kind, ErrorKind::Invalid);
    assert_eq!(refused.message, "bad_data: parse error at char 3");
    let mut two = asked(&service, ChartRange::default());
    two.promql = "up";
    let silent = range(&paths, two).await.expect_err("no answer");
    assert_eq!(silent.kind, ErrorKind::Io);
}

#[tokio::test]
async fn the_query_services_are_found_by_their_labels_thanos_first() {
    let server = MockServer::start().await;
    let service = |ns: &str, name: &str, labels: serde_json::Value, port: (&str, u16)| {
        serde_json::json!({ "metadata": { "namespace": ns, "name": name, "labels": labels },
            "spec": { "ports": [{ "name": port.0, "port": port.1 }] } })
    };
    let named = serde_json::json!({ "kind": "ServiceList", "apiVersion": "v1", "metadata": {},
        "items": [
            service("monitoring", "thanos-store", serde_json::json!({
                "app.kubernetes.io/name": "thanos", "app.kubernetes.io/component": "storegateway" }),
                ("grpc", 10901)),
            service("monitoring", "thanos-query", serde_json::json!({
                "app.kubernetes.io/name": "thanos", "app.kubernetes.io/component": "query" }),
                ("http", 9090)),
        ] });
    let operated = serde_json::json!({ "kind": "ServiceList", "apiVersion": "v1", "metadata": {},
        "items": [service("monitoring", "prometheus-operated",
            serde_json::json!({ "operated-prometheus": "true" }), ("web", 9090))] });
    Mock::given(path("/api/v1/services"))
        .and(query_param("labelSelector", "operated-prometheus=true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(operated))
        .mount(&server)
        .await;
    Mock::given(path("/api/v1/services"))
        .respond_with(ResponseTemplate::new(200).set_body_json(named))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().expect("a temp dir");
    let paths = [kubeconfig(dir.path(), &server.uri())];
    let services = found(&paths, "kind").await.expect("the services");
    let labels: Vec<String> = services.iter().map(MetricsService::label).collect();
    assert_eq!(
        labels,
        [
            "monitoring/thanos-query:9090",
            "monitoring/prometheus-operated:9090"
        ]
    );
}
