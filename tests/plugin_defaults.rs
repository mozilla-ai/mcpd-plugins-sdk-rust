//! Two contracts that nothing else pins down: what the provided methods of
//! `Plugin` do when a plugin overrides nothing, and that the adapter routes
//! each service method to its matching plugin method.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use mcpd_plugins_sdk::proto::plugin_server::Plugin as PluginService;
use mcpd_plugins_sdk::{
    Capabilities, HttpRequest, HttpResponse, Metadata, Plugin, PluginAdapter, PluginConfig,
};
use tonic::Request;

/// A plugin that overrides nothing, so every call reaches a provided method.
struct Bare;

impl Plugin for Bare {}

#[tokio::test]
async fn capabilities_default_to_no_flows() {
    let caps = Bare.get_capabilities(Request::new(())).await.unwrap();
    assert!(
        caps.into_inner().flows.is_empty(),
        "a plugin that declares nothing must claim no flow"
    );
}

#[tokio::test]
async fn metadata_defaults_to_empty() {
    let meta = Bare.get_metadata(Request::new(())).await.unwrap();
    assert_eq!(meta.into_inner(), Metadata::default());
}

#[tokio::test]
async fn handle_request_passes_through_without_proposing_a_change() {
    let request = HttpRequest {
        method: "GET".to_string(),
        path: "/health".to_string(),
        headers: HashMap::from([("X-Trace".to_string(), "abc".to_string())]),
        body: b"payload".to_vec(),
        ..Default::default()
    };

    let response = Bare
        .handle_request(Request::new(request))
        .await
        .unwrap()
        .into_inner();

    assert!(
        response.r#continue,
        "a pass-through must continue the chain"
    );
    assert!(
        response.request_change.is_none(),
        "a plugin that was not asked to transform must propose no change"
    );
    #[allow(deprecated)]
    let modified = response.modified_request;
    assert!(
        modified.is_none(),
        "a pass-through must not send a whole replacement request either"
    );
    assert_eq!(response.status_code, 0);
    assert!(response.headers.is_empty());
    assert!(response.body.is_empty());
}

#[tokio::test]
async fn handle_response_echoes_the_response_it_was_given() {
    let given = HttpResponse {
        status_code: 418,
        headers: HashMap::from([("X-Brew".to_string(), "teapot".to_string())]),
        body: b"short and stout".to_vec(),
        ..Default::default()
    };

    let out = Bare
        .handle_response(Request::new(given.clone()))
        .await
        .unwrap()
        .into_inner();

    assert!(out.r#continue);
    assert_eq!(out.status_code, given.status_code);
    assert_eq!(out.headers, given.headers, "the headers must survive");
    assert_eq!(out.body, given.body, "the body must survive");
    assert!(out.request_change.is_none());
    assert!(out.response_change.is_none());
}

/// Records which provided method ran, so the adapter's wiring can be checked.
#[derive(Clone, Default)]
struct Recorder {
    calls: Arc<Mutex<Vec<&'static str>>>,
}

impl Recorder {
    fn note(&self, name: &'static str) {
        self.calls.lock().expect("recorder lock").push(name);
    }

    fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().expect("recorder lock").clone()
    }
}

#[tonic::async_trait]
impl Plugin for Recorder {
    async fn get_metadata(
        &self,
        _request: Request<()>,
    ) -> Result<tonic::Response<Metadata>, tonic::Status> {
        self.note("get_metadata");
        Ok(tonic::Response::new(Metadata::default()))
    }

    async fn get_capabilities(
        &self,
        _request: Request<()>,
    ) -> Result<tonic::Response<Capabilities>, tonic::Status> {
        self.note("get_capabilities");
        Ok(tonic::Response::new(Capabilities::default()))
    }

    async fn configure(
        &self,
        _request: Request<PluginConfig>,
    ) -> Result<tonic::Response<()>, tonic::Status> {
        self.note("configure");
        Ok(tonic::Response::new(()))
    }

    async fn stop(&self, _request: Request<()>) -> Result<tonic::Response<()>, tonic::Status> {
        self.note("stop");
        Ok(tonic::Response::new(()))
    }

    async fn check_health(
        &self,
        _request: Request<()>,
    ) -> Result<tonic::Response<()>, tonic::Status> {
        self.note("check_health");
        Ok(tonic::Response::new(()))
    }

    async fn check_ready(
        &self,
        _request: Request<()>,
    ) -> Result<tonic::Response<()>, tonic::Status> {
        self.note("check_ready");
        Ok(tonic::Response::new(()))
    }

    async fn handle_request(
        &self,
        _request: Request<HttpRequest>,
    ) -> Result<tonic::Response<HttpResponse>, tonic::Status> {
        self.note("handle_request");
        Ok(tonic::Response::new(HttpResponse::default()))
    }

    async fn handle_response(
        &self,
        _response: Request<HttpResponse>,
    ) -> Result<tonic::Response<HttpResponse>, tonic::Status> {
        self.note("handle_response");
        Ok(tonic::Response::new(HttpResponse::default()))
    }
}

#[tokio::test]
async fn the_adapter_routes_each_service_method_to_its_own_plugin_method() {
    let recorder = Recorder::default();
    let adapter = PluginAdapter::new(recorder.clone());

    PluginService::get_metadata(&adapter, Request::new(()))
        .await
        .unwrap();
    PluginService::get_capabilities(&adapter, Request::new(()))
        .await
        .unwrap();
    PluginService::configure(&adapter, Request::new(PluginConfig::default()))
        .await
        .unwrap();
    PluginService::stop(&adapter, Request::new(()))
        .await
        .unwrap();
    PluginService::check_health(&adapter, Request::new(()))
        .await
        .unwrap();
    PluginService::check_ready(&adapter, Request::new(()))
        .await
        .unwrap();
    PluginService::handle_request(&adapter, Request::new(HttpRequest::default()))
        .await
        .unwrap();
    PluginService::handle_response(&adapter, Request::new(HttpResponse::default()))
        .await
        .unwrap();

    assert_eq!(
        recorder.calls(),
        vec![
            "get_metadata",
            "get_capabilities",
            "configure",
            "stop",
            "check_health",
            "check_ready",
            "handle_request",
            "handle_response",
        ],
        "each service method must reach the plugin method of the same name, in order"
    );
}
