//! A chart's reads on one context: one at a time, the tail after the first, backing off on failure.

use groove_metrics::Read;
use groove_types::{ChartRange, Error, ErrorKind, Series, SessionId, Timestamp};

use crate::{Graphs, Plot, REFRESH};

fn plot() -> Plot {
    (SessionId::new("s"), 1, "kind".into())
}

fn read(points: &[(i64, f64)]) -> Read {
    Read {
        series: vec![Series {
            context: "kind".into(),
            labels: Vec::new(),
            points: points.to_vec(),
        }],
        dropped: 0,
    }
}

const HOUR: ChartRange = ChartRange::Last { seconds: 3600 };

#[test]
fn a_live_chart_is_read_once_at_a_time_then_only_for_its_tail() {
    let (mut graphs, now) = (Graphs::default(), Timestamp::new(10_000));
    assert!(graphs.due(&plot(), "up", HOUR, now), "never read: due");
    assert_eq!(
        graphs.begin(&plot(), "up", HOUR),
        None,
        "the first read is whole"
    );
    assert!(!graphs.due(&plot(), "up", HOUR, now), "one read at a time");
    graphs.landed(
        &plot(),
        ("up".into(), HOUR),
        read(&[(9000, 1.0), (9990, 2.0)]),
        now,
    );
    assert!(!graphs.due(&plot(), "up", HOUR, now));
    let later = Timestamp::new(now.seconds() + REFRESH);
    assert!(graphs.due(&plot(), "up", HOUR, later));
    assert_eq!(
        graphs.begin(&plot(), "up", HOUR),
        Some(9990),
        "then from its last point"
    );
    assert!(
        graphs.due(&plot(), "sum(up)", HOUR, now),
        "another query reads again"
    );
}

#[test]
fn a_failed_read_backs_off_and_a_refused_query_waits_for_an_edit() {
    let (mut graphs, now) = (Graphs::default(), Timestamp::new(10_000));
    let asked = || ("up".to_string(), HOUR);
    for wait in [10, 20, 40] {
        graphs.begin(&plot(), "up", HOUR);
        let gone = Error::new(ErrorKind::Io, "503");
        graphs.failed(&plot(), asked(), gone, now);
        assert_eq!(graphs.get(&plot()).expect("held").due, now.seconds() + wait);
    }
    graphs.begin(&plot(), "up", HOUR);
    graphs.failed(&plot(), asked(), Error::invalid("bad_data"), now);
    let held = graphs.get(&plot()).expect("held");
    assert!(held.refused());
    assert!(!graphs.due(&plot(), "up", HOUR, Timestamp::new(i64::MAX - 1)));
    assert!(
        graphs.due(&plot(), "up{job=\"a\"}", HOUR, now),
        "an edit reads again"
    );
}

#[test]
fn a_fixed_window_is_read_once() {
    let (mut graphs, now) = (Graphs::default(), Timestamp::new(10_000));
    let fixed = ChartRange::Between {
        from: Timestamp::new(100),
        to: Timestamp::new(400),
    };
    graphs.begin(&plot(), "up", fixed);
    graphs.landed(&plot(), ("up".into(), fixed), read(&[(100, 1.0)]), now);
    assert!(!graphs.due(&plot(), "up", fixed, Timestamp::new(now.seconds() + 3600)));
    assert_eq!(graphs.next(&[plot()]), None, "nothing to wake for");
}
