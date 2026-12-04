//! A transforming plugin has to describe its edit twice. `request_change` is
//! the field the schema prefers, and `modified_request` is the only one a host
//! built before that field existed can read, so an edit present in just one of
//! them reaches only some hosts. These tests hold both views in step.

use std::collections::HashMap;

use mcpd_plugins_sdk::{HeaderValues, HttpRequest, HttpResponse, Plugin, RequestChange};
use tonic::{Request, Response, Status};

const SET_BY_PLUGIN: [(&str, &str); 2] = [("X-Tagged", "yes"), ("X-Stage", "request")];

/// Adds headers the way a transforming plugin is expected to: named in the
/// change, and mirrored into the whole request for an older host.
struct Tagger;

#[tonic::async_trait]
impl Plugin for Tagger {
    async fn handle_request(
        &self,
        request: Request<HttpRequest>,
    ) -> Result<Response<HttpResponse>, Status> {
        let mut req = request.into_inner();

        let mut set_headers = HashMap::new();
        for (name, value) in SET_BY_PLUGIN {
            set_headers.insert(
                name.to_string(),
                HeaderValues {
                    values: vec![value.to_string()],
                },
            );
        }

        for (name, header) in &set_headers {
            req.headers.insert(name.clone(), header.values.join(","));
            req.header_values.insert(name.clone(), header.clone());
        }

        #[allow(deprecated)]
        let response = HttpResponse {
            r#continue: true,
            request_change: Some(RequestChange {
                set_headers,
                ..Default::default()
            }),
            modified_request: Some(req),
            ..Default::default()
        };
        Ok(Response::new(response))
    }
}

fn incoming() -> HttpRequest {
    // NOTE: The schema asks a sender to set both header views for every name,
    // so a request carrying only one is not the shape a host sends.
    HttpRequest {
        method: "POST".to_string(),
        path: "/submit".to_string(),
        headers: HashMap::from([("Content-Type".to_string(), "application/json".to_string())]),
        header_values: HashMap::from([(
            "Content-Type".to_string(),
            HeaderValues {
                values: vec!["application/json".to_string()],
            },
        )]),
        body: b"{}".to_vec(),
        ..Default::default()
    }
}

async fn transform() -> HttpResponse {
    Tagger
        .handle_request(Request::new(incoming()))
        .await
        .expect("the plugin returns a response")
        .into_inner()
}

#[tokio::test]
async fn the_change_names_exactly_the_headers_the_plugin_sets() {
    let response = transform().await;
    assert!(response.r#continue, "a transform still continues the chain");

    let change = response
        .request_change
        .expect("a transforming plugin states its change");

    let mut named: Vec<&str> = change.set_headers.keys().map(String::as_str).collect();
    named.sort_unstable();
    let mut expected: Vec<&str> = SET_BY_PLUGIN.iter().map(|(name, _)| *name).collect();
    expected.sort_unstable();
    assert_eq!(
        named, expected,
        "the change must name the headers the plugin sets, and nothing else"
    );

    assert!(
        change.remove_headers.is_empty(),
        "this plugin removes no header"
    );
    assert!(change.body.is_none(), "this plugin leaves the body alone");
}

#[tokio::test]
async fn the_whole_request_carries_the_same_edit() {
    let response = transform().await;

    #[allow(deprecated)]
    let modified = response
        .modified_request
        .expect("a host without the change field reads the whole request instead");

    for (name, value) in SET_BY_PLUGIN {
        assert_eq!(
            modified.headers.get(name).map(String::as_str),
            Some(value),
            "{name} is missing from the whole request a host would read"
        );
        assert_eq!(
            modified
                .header_values
                .get(name)
                .map(|header| header.values.as_slice()),
            Some([value.to_string()].as_slice()),
            "{name} is missing from the multi-valued view of the same request"
        );
    }

    let original = incoming();
    for (name, value) in &original.headers {
        assert_eq!(
            modified.headers.get(name),
            Some(value),
            "a transform must not drop the header {name} it was given"
        );
    }
    for (name, header) in &original.header_values {
        assert_eq!(
            modified.header_values.get(name),
            Some(header),
            "a transform must not drop the multi-valued view of {name}"
        );
    }
    assert_eq!(modified.method, original.method);
    assert_eq!(modified.path, original.path);
    assert_eq!(modified.body, original.body);
}

#[tokio::test]
async fn the_two_views_of_the_edit_agree() {
    let response = transform().await;

    let change = response
        .request_change
        .clone()
        .expect("a transforming plugin states its change");
    #[allow(deprecated)]
    let modified = response
        .modified_request
        .expect("a host without the change field reads the whole request instead");

    for (name, header) in &change.set_headers {
        assert_eq!(
            modified.headers.get(name),
            Some(&header.values.join(",")),
            "the change sets {name}, so the whole request must carry it too"
        );
        assert_eq!(
            modified.header_values.get(name),
            Some(header),
            "the two views of {name} disagree"
        );
    }
}
