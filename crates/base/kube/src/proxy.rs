//! A service inside the cluster, reached through the API server's service proxy.

use http::header::ACCEPT;
use k8s_openapi::api::authorization::v1::{
    ResourceAttributes, SelfSubjectAccessReview, SelfSubjectAccessReviewSpec,
};
use k8s_openapi::api::core::v1::Service;
use kube::Api;
use kube::api::{ListParams, PostParams};
use serde_json::Value;

use crate::{Client, Error, Result};

/// A service by namespace, name and port, and the scheme the proxy speaks to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proxied {
    pub namespace: String,
    pub name: String,
    pub scheme: String,
    pub port: u16,
}

/// A service found by its labels: where it stands, its ports, and its labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub namespace: String,
    pub name: String,
    pub ports: Vec<(String, u16)>,
    pub labels: Vec<(String, String)>,
}

impl Proxied {
    fn uri(&self, path: &str) -> String {
        let Proxied {
            namespace,
            name,
            scheme,
            port,
        } = self;
        format!("/api/v1/namespaces/{namespace}/services/{scheme}:{name}:{port}/proxy{path}")
    }
}

impl Client {
    /// The body `service` answers at `path`; a status it sends back is `Api`, its body the message.
    pub async fn proxy_get(&self, service: &Proxied, path: &str) -> Result<String> {
        let request = http::Request::get(service.uri(path))
            .header(ACCEPT, "application/json")
            .body(kube::client::Body::empty())
            .map_err(|e| Error::Kubeconfig(e.to_string()))?;
        self.answered(async {
            let sent = self.inner.send(request).await;
            let response = sent.map_err(|e| Error::of(&self.context, e))?;
            let status = response.status().as_u16();
            let bytes = response.into_body().collect_bytes().await;
            let bytes = bytes.map_err(|e| Error::of(&self.context, e))?;
            let body = String::from_utf8_lossy(&bytes).into_owned();
            match status {
                200..=299 => Ok(body),
                _ => Err(Error::Api {
                    context: self.context.clone(),
                    status,
                    message: said(body),
                }),
            }
        })
        .await
    }

    /// Every service, in any namespace, whose labels match `selector`.
    pub async fn services(&self, selector: &str) -> Result<Vec<Found>> {
        let api: Api<Service> = Api::all(self.inner.clone());
        let params = ListParams::default().labels(selector);
        let listed = self
            .answered(async {
                let asked = api.list(&params).await;
                asked.map_err(|e| Error::of(&self.context, e))
            })
            .await?;
        Ok(listed.items.into_iter().map(found).collect())
    }

    /// Whether the signed-in user may `get` the proxy of the service `name` in `namespace`.
    pub async fn may_proxy(&self, namespace: &str, name: &str) -> Result<bool> {
        let api: Api<SelfSubjectAccessReview> = Api::all(self.inner.clone());
        let review = SelfSubjectAccessReview {
            spec: SelfSubjectAccessReviewSpec {
                resource_attributes: Some(ResourceAttributes {
                    namespace: Some(namespace.to_string()),
                    verb: Some("get".into()),
                    resource: Some("services".into()),
                    subresource: Some("proxy".into()),
                    name: Some(name.to_string()),
                    ..ResourceAttributes::default()
                }),
                ..SelfSubjectAccessReviewSpec::default()
            },
            ..SelfSubjectAccessReview::default()
        };
        let made = self
            .answered(async {
                let asked = api.create(&PostParams::default(), &review).await;
                asked.map_err(|e| Error::of(&self.context, e))
            })
            .await?;
        Ok(made.status.is_some_and(|status| status.allowed))
    }
}

/// The API server's own message when it refused the request, else the service's body.
fn said(body: String) -> String {
    let status = serde_json::from_str::<Value>(&body).ok();
    let message = status
        .filter(|one| one["kind"] == "Status")
        .and_then(|one| one["message"].as_str().map(str::to_string));
    message.unwrap_or(body)
}

fn found(service: Service) -> Found {
    let metadata = service.metadata;
    let ports = service.spec.and_then(|spec| spec.ports).unwrap_or_default();
    Found {
        namespace: metadata.namespace.unwrap_or_default(),
        name: metadata.name.unwrap_or_default(),
        ports: ports
            .into_iter()
            .filter_map(|one| Some((one.name.unwrap_or_default(), u16::try_from(one.port).ok()?)))
            .collect(),
        labels: metadata.labels.unwrap_or_default().into_iter().collect(),
    }
}
