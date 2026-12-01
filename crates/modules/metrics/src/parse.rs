//! A query_range answer read into series, capped.

use groove_types::{Error, Result, SERIES_MAX, Series};
use serde_json::Value;

use crate::Read;

pub(crate) fn matrix(context: &str, body: &str) -> Result<Read> {
    let answer: Value = serde_json::from_str(body)
        .map_err(|e| Error::invalid(format!("{context} answered no JSON: {e}")))?;
    if answer["status"] != "success" {
        return Err(Error::invalid(refusal(body)));
    }
    let result = answer["data"]["result"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let dropped = result.len().saturating_sub(SERIES_MAX);
    let series = result
        .iter()
        .take(SERIES_MAX)
        .map(|one| series(context, one))
        .collect();
    Ok(Read { series, dropped })
}

fn series(context: &str, one: &Value) -> Series {
    let labels = one["metric"]
        .as_object()
        .map(|all| {
            let pairs = all
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().into()));
            pairs.collect()
        })
        .unwrap_or_default();
    let values = one["values"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let points = values.iter().filter_map(point).collect();
    Series {
        context: context.to_string(),
        labels,
        points,
    }
}

/// `[1700000000.5, "1.25"]` as whole seconds and a finite value.
fn point(pair: &Value) -> Option<(i64, f64)> {
    let at = pair[0].as_f64()?;
    let value: f64 = pair[1].as_str()?.parse().ok()?;
    value.is_finite().then_some((at as i64, value))
}

/// Prometheus' own `errorType: error` from a refusal, or the body as it came.
pub(crate) fn refusal(body: &str) -> String {
    let answer = serde_json::from_str::<Value>(body).ok();
    let said = answer.and_then(|one| {
        let kind = one["errorType"].as_str()?.to_string();
        Some(format!(
            "{kind}: {}",
            one["error"].as_str().unwrap_or_default()
        ))
    });
    said.unwrap_or_else(|| body.to_string())
}
