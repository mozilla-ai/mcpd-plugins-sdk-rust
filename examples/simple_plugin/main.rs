//! Simple plugin that adds a custom header to all requests.
//!
//! This demonstrates the minimal implementation of a plugin that processes
//! HTTP requests and adds custom metadata.

use std::collections::HashMap;

use mcpd_plugins_sdk::{
    serve, Capabilities, HeaderValues, HttpRequest, HttpResponse, Metadata, Plugin, RequestChange,
    FLOW_REQUEST,
};
use tonic::{Request, Response, Status};

struct SimplePlugin;

#[tonic::async_trait]
impl Plugin for SimplePlugin {
    async fn get_metadata(&self, _request: Request<()>) -> Result<Response<Metadata>, Status> {
        Ok(Response::new(Metadata {
            name: "simple-plugin".to_string(),
            version: "1.0.0".to_string(),
            description: "A simple plugin that adds custom headers".to_string(),
            commit_hash: env!("CARGO_PKG_VERSION").to_string(),
            build_date: env!("CARGO_PKG_VERSION").to_string(),
        }))
    }

    async fn get_capabilities(
        &self,
        _request: Request<()>,
    ) -> Result<Response<Capabilities>, Status> {
        Ok(Response::new(Capabilities {
            flows: vec![FLOW_REQUEST as i32],
        }))
    }

    async fn handle_request(
        &self,
        request: Request<HttpRequest>,
    ) -> Result<Response<HttpResponse>, Status> {
        let mut req = request.into_inner();

        // Log the request.
        tracing::info!("Processing {} request to {}", req.method, req.path);

        // Name only the headers this plugin sets, so the host applies nothing else.
        let mut set_headers = HashMap::new();
        set_headers.insert(
            "X-Simple-Plugin".to_string(),
            HeaderValues {
                values: vec!["processed".to_string()],
            },
        );
        set_headers.insert(
            "X-Plugin-Version".to_string(),
            HeaderValues {
                values: vec![env!("CARGO_PKG_VERSION").to_string()],
            },
        );

        // NOTE: A host that predates request_change reads only the whole-request
        // field, so the same edit has to go in both. Each name is set in headers
        // as well, for a reader that knows only that field.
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

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing.
    tracing_subscriber::fmt()
        .with_target(false)
        .with_level(true)
        .init();

    tracing::info!("Starting simple plugin");

    // Serve the plugin.
    serve(SimplePlugin, None).await?;

    Ok(())
}
