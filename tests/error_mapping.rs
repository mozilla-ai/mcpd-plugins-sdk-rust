//! The gRPC code and message a plugin error becomes are what a host observes,
//! so each mapping is asserted rather than left to the conversion.

use mcpd_plugins_sdk::PluginError;
use std::io;
use tonic::{Code, Status};

#[test]
fn configuration_becomes_invalid_argument() {
    let status = Status::from(PluginError::Configuration("missing address".to_string()));
    assert_eq!(status.code(), Code::InvalidArgument);
    assert_eq!(status.message(), "missing address");
}

#[test]
fn invalid_input_becomes_invalid_argument() {
    let status = Status::from(PluginError::InvalidInput("empty path".to_string()));
    assert_eq!(status.code(), Code::InvalidArgument);
    assert_eq!(status.message(), "empty path");
}

#[test]
fn server_becomes_internal() {
    let status = Status::from(PluginError::Server("bind failed".to_string()));
    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "bind failed");
}

#[test]
fn internal_becomes_internal() {
    let status = Status::from(PluginError::Internal("unreachable state".to_string()));
    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), "unreachable state");
}

#[test]
fn io_becomes_internal_and_carries_the_io_message() {
    let io_error = io::Error::new(io::ErrorKind::PermissionDenied, "socket is not writable");
    let expected = io_error.to_string();
    let status = Status::from(PluginError::Io(io_error));
    assert_eq!(status.code(), Code::Internal);
    assert_eq!(status.message(), expected);
}

#[test]
fn an_invalid_argument_is_distinguishable_from_an_internal_error() {
    let client = Status::from(PluginError::InvalidInput("empty path".to_string()));
    let server = Status::from(PluginError::Internal("unreachable state".to_string()));
    assert_ne!(
        client.code(),
        server.code(),
        "a caller mistake and a plugin fault must not report the same code"
    );
}

#[test]
fn display_names_the_kind_of_failure() {
    assert_eq!(
        PluginError::Configuration("missing address".to_string()).to_string(),
        "Configuration error: missing address"
    );
    assert_eq!(
        PluginError::Server("bind failed".to_string()).to_string(),
        "Server error: bind failed"
    );
    assert_eq!(
        PluginError::InvalidInput("empty path".to_string()).to_string(),
        "Invalid input: empty path"
    );
    assert_eq!(
        PluginError::Internal("unreachable state".to_string()).to_string(),
        "Internal error: unreachable state"
    );
}
