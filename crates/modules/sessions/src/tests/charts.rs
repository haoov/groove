use crate::Stored as _;
use groove_types::{Chart, ChartOrigin, ChartRange, NewChart, Timestamp};

use super::store::explorer;
use crate::Store;

fn latency() -> NewChart {
    NewChart {
        title: "p99 latency".into(),
        unit: "ms".into(),
        promql: "histogram_quantile(0.99, rate(x[5m]))".into(),
        contexts: vec!["elpis".into(), "staging".into()],
        origin: ChartOrigin::Agent,
    }
}

#[tokio::test]
async fn a_session_s_charts_and_their_range_stay_until_removed() {
    let store = Store::in_memory().await.unwrap();
    let session = explorer("explorer-1", 1);
    store.create_explorer(&session).await.unwrap();
    let added = store
        .add_chart(&session.id, &latency(), Timestamp::new(5))
        .await
        .unwrap();
    let edited = Chart {
        title: "p95 latency".into(),
        ..added.clone()
    };
    store.update_chart(&session.id, &edited).await.unwrap();
    assert_eq!(store.charts_of(&session.id).await.unwrap(), [edited]);

    assert_eq!(
        store.chart_range_of(&session.id).await.unwrap(),
        ChartRange::default()
    );
    let between = ChartRange::Between {
        from: Timestamp::new(100),
        to: Timestamp::new(200),
    };
    store.set_chart_range(&session.id, between).await.unwrap();
    assert_eq!(store.chart_range_of(&session.id).await.unwrap(), between);

    store.remove_chart(&session.id, added.id).await.unwrap();
    assert!(store.charts_of(&session.id).await.unwrap().is_empty());
}
