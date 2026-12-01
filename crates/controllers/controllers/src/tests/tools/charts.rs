//! The agent's charts: added, read back and ranged with no approval, kept with the session.

use groove_types::{Attached, ChartRange, ClusterChange, MetricsService, SessionId};
use serde_json::{Value, json};
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{asked, waiting};
use crate::tests::fixture::{self, kubeconfig};
use crate::{AppState, Command as Cmd, Services, SyncSpawner, dispatch};

const PROXY: &str =
    "/api/v1/namespaces/monitoring/services/http:thanos-query:9090/proxy/api/v1/query_range";

/// A cluster whose Thanos answers one series rising from 1 to 3.
fn server(spawner: &SyncSpawner) -> MockServer {
    spawner.block_on(async {
        let server = MockServer::start().await;
        let now = groove_types::Timestamp::now().seconds();
        let matrix = json!({ "status": "success", "data": { "resultType": "matrix",
            "result": [{ "metric": { "pod": "web-0" },
                "values": [[now - 120, "1"], [now - 60, "2"], [now, "3"]] }] } });
        Mock::given(path(PROXY))
            .respond_with(ResponseTemplate::new(200).set_body_json(matrix))
            .mount(&server)
            .await;
        server
    })
}

/// An explorer holding the whole `kind` context; its metrics service set when `metrics`.
fn session(
    home: &std::path::Path,
    server: &MockServer,
    (state, services, spawner): (&mut AppState, &Services, &SyncSpawner),
    metrics: bool,
) -> String {
    kubeconfig(home, &server.uri());
    let mut run = |command| {
        dispatch(command, state, services, spawner);
        spawner.drain(state, services);
    };
    run(Cmd::Cluster(crate::cluster::Command::ScanContexts));
    run(Cmd::Config(crate::config::Command::AddCluster {
        context: "kind".into(),
    }));
    if metrics {
        let thanos = MetricsService {
            namespace: "monitoring".into(),
            name: "thanos-query".into(),
            scheme: "http".into(),
            port: 9090,
        };
        run(Cmd::Config(crate::config::Command::SetCluster {
            context: "kind".into(),
            change: ClusterChange::Metrics(Some(thanos)),
        }));
    }
    let id = fixture::explorer(state, services, spawner);
    let open = state.session.get_mut(&id).expect("the explorer");
    open.clusters.push(Attached {
        context: "kind".into(),
        namespace: None,
    });
    id.as_str().to_string()
}

fn up() -> Value {
    json!({ "contexts": ["kind"], "promql": "sum by (pod) (up)", "title": "Up", "unit": "pods" })
}

#[test]
fn the_agent_adds_a_chart_and_reads_it_back_without_asking_the_user() {
    let (home, spawner, services, mut state) = fixture::fresh();
    let server = server(&spawner);
    let id = session(
        home.path(),
        &server,
        (&mut state, &services, &spawner),
        true,
    );

    let added = asked(&mut state, &services, &spawner, &id, "chart_add", up());
    assert!(!added.failed, "{}", added.text);
    assert!(added.text.starts_with("added chart #"), "{}", added.text);
    assert!(waiting(&state, &id).is_empty(), "a chart asks nobody");

    let read = asked(
        &mut state,
        &services,
        &spawner,
        &id,
        "chart_read",
        json!({}),
    );
    assert!(!read.failed, "{}", read.text);
    assert!(
        read.text
            .contains("kind {pod=\"web-0\"} min 1 max 3 last 3 rising"),
        "{}",
        read.text
    );
    let session = SessionId::new(&id);
    let chart = state.session.get(&session).expect("the session").charts[0].id;
    let plot = (session, chart, "kind".to_string());
    let kept = state
        .cluster
        .store
        .graphs
        .get(&plot)
        .expect("the panel keeps the read");
    assert_eq!(kept.series.len(), 1);
}

#[test]
fn a_chart_on_a_context_with_no_metrics_service_is_refused() {
    let (home, spawner, services, mut state) = fixture::fresh();
    let server = server(&spawner);
    let id = session(
        home.path(),
        &server,
        (&mut state, &services, &spawner),
        false,
    );
    let added = asked(&mut state, &services, &spawner, &id, "chart_add", up());
    assert!(
        added.failed && added.text.contains("no metrics service"),
        "{}",
        added.text
    );
}

#[test]
fn the_charts_and_their_one_range_stay_with_the_session() {
    let (home, spawner, services, mut state) = fixture::fresh();
    let server = server(&spawner);
    let id = session(
        home.path(),
        &server,
        (&mut state, &services, &spawner),
        true,
    );
    asked(&mut state, &services, &spawner, &id, "chart_add", up());
    let ranged = asked(
        &mut state,
        &services,
        &spawner,
        &id,
        "chart_range",
        json!({ "last": "6h" }),
    );
    assert!(!ranged.failed, "{}", ranged.text);

    let session = SessionId::new(&id);
    let six = ChartRange::Last { seconds: 6 * 3600 };
    assert_eq!(
        state
            .session
            .get(&session)
            .expect("the session")
            .chart_range,
        six
    );
    let stored = spawner
        .block_on(services.session.contents(&session))
        .expect("contents");
    assert_eq!(stored.chart_range, six);
    assert_eq!(stored.charts.len(), 1);
    assert_eq!(stored.charts[0].title, "Up");

    let removed = json!({ "chart_id": stored.charts[0].id });
    asked(
        &mut state,
        &services,
        &spawner,
        &id,
        "chart_remove",
        removed,
    );
    let stored = spawner
        .block_on(services.session.contents(&session))
        .expect("contents");
    assert!(stored.charts.is_empty());
}

#[test]
fn the_panel_reads_each_chart_once_until_its_next_refresh() {
    let (home, spawner, services, mut state) = fixture::fresh();
    let server = server(&spawner);
    let id = session(
        home.path(),
        &server,
        (&mut state, &services, &spawner),
        true,
    );
    asked(&mut state, &services, &spawner, &id, "chart_add", up());
    let session = SessionId::new(&id);
    let now = groove_types::Timestamp::now();

    let wanted = crate::chart::wanted(&state, &session, now);
    assert_eq!(wanted.len(), 1, "one chart on one context");
    for one in wanted {
        dispatch(Cmd::Chart(one), &mut state, &services, &spawner);
    }
    spawner.drain(&mut state, &services);
    assert!(crate::chart::wanted(&state, &session, now).is_empty());
    let next = crate::chart::due(&state, &session).expect("a next read");
    assert!(next.seconds() >= now.seconds() + groove_cluster_service::REFRESH);
}
