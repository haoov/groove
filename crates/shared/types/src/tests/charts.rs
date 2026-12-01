//! A chart's range, its series told in numbers, and the expression an alert links to.

use crate::{ChartRange, Series, Timestamp, Trend, expression_of, tail};

fn series(points: &[(i64, f64)]) -> Series {
    Series {
        context: "elpis".into(),
        labels: vec![("pod".into(), "web-0".into())],
        points: points.to_vec(),
    }
}

#[test]
fn a_range_takes_about_three_hundred_points_whatever_its_span() {
    let hour = ChartRange::Last { seconds: 3600 };
    assert_eq!(hour.step(), 12);
    assert_eq!(hour.window(Timestamp::new(10_000)), (6400, 10_000));
    let week = ChartRange::Last {
        seconds: 7 * 86_400,
    };
    assert_eq!(week.step(), 2016);
    assert!(week.coarse(), "a week reads downsampled data");
    assert!(!hour.coarse());
    let fixed = ChartRange::Between {
        from: Timestamp::new(100),
        to: Timestamp::new(400),
    };
    assert_eq!(fixed.step(), 1);
    assert!(!fixed.live(), "a fixed window is read once");
}

#[test]
fn a_span_reads_and_writes_in_its_largest_whole_unit() {
    assert_eq!(ChartRange::parse_span("15m"), Some(900));
    assert_eq!(ChartRange::parse_span("7d"), Some(604_800));
    assert_eq!(ChartRange::parse_span("0h"), None);
    assert_eq!(ChartRange::parse_span("soon"), None);
    assert_eq!(ChartRange::short(5400), "90m");
    assert_eq!(ChartRange::short(86_400), "1d");
}

#[test]
fn a_series_tells_its_least_its_most_its_last_and_its_trend() {
    let rising = series(&[(0, 1.0), (1, 2.0), (2, 8.0), (3, 9.0)]);
    let told = rising.summary().expect("a summary");
    assert_eq!((told.min, told.max, told.last), (1.0, 9.0, 9.0));
    assert_eq!(told.trend, Trend::Rising);
    let flat = series(&[(0, 5.0), (1, 5.0)]);
    assert_eq!(flat.summary().expect("a summary").trend, Trend::Flat);
    assert!(series(&[]).summary().is_none(), "no point, nothing to tell");
    assert_eq!(rising.at(2), Some(8.0));
    assert_eq!(rising.name(), "{pod=\"web-0\"}");
}

#[test]
fn a_tail_adds_the_new_points_and_drops_those_out_of_the_range() {
    let held = vec![series(&[(10, 1.0), (20, 2.0), (30, 3.0)])];
    let read = vec![series(&[(30, 3.5), (40, 4.0)])];
    let merged = tail(&held, read, 20);
    assert_eq!(merged[0].points, [(20, 2.0), (30, 3.5), (40, 4.0)]);
}

#[test]
fn an_alert_s_graph_link_gives_up_its_expression() {
    let url =
        "https://thanos.example.com/graph?g0.expr=increase%28restarts%5B1h%5D%29+%3E+3&g0.tab=1";
    assert_eq!(
        expression_of(url).as_deref(),
        Some("increase(restarts[1h]) > 3")
    );
    assert_eq!(expression_of("https://thanos.example.com/graph"), None);
    assert_eq!(expression_of("https://x/graph?g0.expr=&g0.tab=1"), None);
}
