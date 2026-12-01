use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::tests::{file, token_context};
use crate::{Client, Error, Proxied};

async fn client(server: &MockServer) -> (tempfile::TempDir, Client) {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = file(dir.path(), "config", &token_context("kind", &server.uri()));
    let client = Client::connect(&[path], "kind").await.expect("a client");
    (dir, client)
}

fn thanos() -> Proxied {
    Proxied {
        namespace: "monitoring".into(),
        name: "thanos-query".into(),
        scheme: "http".into(),
        port: 9090,
    }
}

const PROXY: &str = "/api/v1/namespaces/monitoring/services/http:thanos-query:9090/proxy";

#[tokio::test]
async fn a_service_answers_through_the_api_server_s_proxy_with_its_query() {
    let server = MockServer::start().await;
    Mock::given(path(format!("{PROXY}/api/v1/query")))
        .and(query_param("query", "up"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{\"status\":\"success\"}"))
        .mount(&server)
        .await;
    let (_dir, client) = client(&server).await;
    let body = client.proxy_get(&thanos(), "/api/v1/query?query=up").await;
    assert_eq!(body.expect("an answer"), "{\"status\":\"success\"}");
}

#[tokio::test]
async fn a_service_s_refusal_keeps_its_status_and_its_body() {
    let server = MockServer::start().await;
    let said = "{\"status\":\"error\",\"errorType\":\"bad_data\",\"error\":\"parse error\"}";
    Mock::given(path(format!("{PROXY}/api/v1/query")))
        .respond_with(ResponseTemplate::new(400).set_body_string(said))
        .mount(&server)
        .await;
    let (_dir, client) = client(&server).await;
    let refused = client.proxy_get(&thanos(), "/api/v1/query?query=(").await;
    match refused {
        Err(Error::Api {
            status: 400,
            message,
            ..
        }) => assert_eq!(message, said),
        other => panic!("not the service's refusal: {other:?}"),
    }
}

#[tokio::test]
async fn the_api_server_s_refusal_reads_as_its_own_message() {
    let server = MockServer::start().await;
    let status = serde_json::json!({ "kind": "Status", "apiVersion": "v1", "status": "Failure",
        "message": "services \"thanos-query\" is forbidden", "code": 403 });
    Mock::given(path(format!("{PROXY}/api/v1/query")))
        .respond_with(ResponseTemplate::new(403).set_body_json(status))
        .mount(&server)
        .await;
    let (_dir, client) = client(&server).await;
    let refused = client.proxy_get(&thanos(), "/api/v1/query?query=up").await;
    match refused {
        Err(Error::Api {
            status: 403,
            message,
            ..
        }) => assert_eq!(message, "services \"thanos-query\" is forbidden"),
        other => panic!("not the server's refusal: {other:?}"),
    }
}

#[tokio::test]
async fn an_access_review_says_whether_the_proxy_may_be_read() {
    let server = MockServer::start().await;
    let answer = serde_json::json!({ "apiVersion": "authorization.k8s.io/v1",
        "kind": "SelfSubjectAccessReview", "spec": {}, "status": { "allowed": true } });
    Mock::given(method("POST"))
        .and(path(
            "/apis/authorization.k8s.io/v1/selfsubjectaccessreviews",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(answer))
        .mount(&server)
        .await;
    let (_dir, client) = client(&server).await;
    let allowed = client.may_proxy("monitoring", "thanos-query").await;
    assert!(allowed.expect("a review"));
}
