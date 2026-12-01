//! Prometheus and Thanos, read through the API server's service proxy as the signed-in user.

mod found;
mod parse;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use groove_kube::{Client, Proxied};
use groove_types::{ChartRange, Error, ErrorKind, MetricsService, Result, Series, Timestamp};

pub use found::found;

/// How long Prometheus may spend on one query before it gives up.
const TIMEOUT: &str = "20s";

/// One read of a query: the series kept, and how many the cap left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub series: Vec<Series>,
    pub dropped: usize,
}

/// One query over `range` at `now`, from `since` on when only the tail is wanted.
pub struct Asked<'a> {
    pub context: &'a str,
    pub service: &'a MetricsService,
    pub promql: &'a str,
    pub range: ChartRange,
    pub now: Timestamp,
    pub since: Option<i64>,
}

/// The series `asked` answers. A query the service refuses is `Invalid` and not worth asking
/// again; a service that does not answer is `Io`.
pub async fn range(paths: &[PathBuf], asked: Asked<'_>) -> Result<Read> {
    let client = Client::shared(paths, asked.context)
        .await
        .map_err(unreachable)?;
    let body = client
        .proxy_get(&proxied(asked.service), &path(&asked))
        .await
        .map_err(refused)?;
    parse::matrix(asked.context, &body)
}

/// Whether the signed-in user may read `service` through the proxy.
pub async fn may_read(paths: &[PathBuf], context: &str, service: &MetricsService) -> Result<bool> {
    let client = Client::shared(paths, context).await.map_err(unreachable)?;
    let asked = client.may_proxy(&service.namespace, &service.name).await;
    asked.map_err(unreachable)
}

fn proxied(service: &MetricsService) -> Proxied {
    Proxied {
        namespace: service.namespace.clone(),
        name: service.name.clone(),
        scheme: service.scheme.clone(),
        port: service.port,
    }
}

fn path(asked: &Asked<'_>) -> String {
    let (start, end) = asked.range.window(asked.now);
    let step = asked.range.step();
    let start = asked.since.map_or(start, |since| since.max(start));
    let mut path = format!(
        "/api/v1/query_range?query={}&start={start}&end={end}&step={step}&timeout={TIMEOUT}",
        encoded(asked.promql)
    );
    if asked.range.coarse() {
        path.push_str("&max_source_resolution=auto");
    }
    path
}

/// `text` safe in a query string.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn unreachable(error: groove_kube::Error) -> Error {
    Error::new(ErrorKind::Io, error.to_string())
}

/// A 400 or 422 is the query's fault; anything else may pass on a later try.
fn refused(error: groove_kube::Error) -> Error {
    match error {
        groove_kube::Error::Api {
            status: 400 | 422,
            message,
            ..
        } => Error::invalid(parse::refusal(&message)),
        other => unreachable(other),
    }
}
