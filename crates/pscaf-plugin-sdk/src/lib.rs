//! Wire types and helpers for the pscaf plugin hook protocol.
//!
//! Hooks speak JSON-RPC 2.0 over stdio: the host sends `hello`, the plugin
//! answers with its identity and capabilities, the host sends a `ready`
//! notification, and capabilities are then invoked one request at a time.
//! This crate is pure data: no I/O, no process handling.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The hook protocol version implemented here.
pub const PROTOCOL_VERSION: &str = "1.0";

/// The JSON-RPC version string.
pub const JSONRPC_VERSION: &str = "2.0";

/// Identity of the host process.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostInfo {
    pub name: String,
    pub version: String,
}

/// Parameters of the `hello` request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloParams {
    pub protocol: String,
    pub host: HostInfo,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
}

/// Result of the `hello` request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloResult {
    pub protocol: String,
    pub plugin_id: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

/// Parameters of an `invoke` request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvokeParams {
    pub capability: String,
    pub version: String,
    #[serde(default)]
    pub input: Value,
}

/// Result of an `invoke` request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvokeResult {
    #[serde(default = "default_ok")]
    pub ok: bool,
    #[serde(default)]
    pub output: Value,
}

fn default_ok() -> bool {
    true
}

/// A JSON-RPC error object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcError {
    /// A standard "method not found" error.
    pub fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("method not found: {method}"),
            data: None,
        }
    }
}

/// Build a JSON-RPC request.
pub fn request(id: u64, method: &str, params: Value) -> Value {
    serde_json::json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "method": method,
        "params": params,
    })
}

/// Build a JSON-RPC notification (no id, no response expected).
pub fn notification(method: &str, params: Value) -> Value {
    serde_json::json!({
        "jsonrpc": JSONRPC_VERSION,
        "method": method,
        "params": params,
    })
}

/// Build a successful JSON-RPC response.
pub fn response(id: u64, result: Value) -> Value {
    serde_json::json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "result": result,
    })
}

/// Build a JSON-RPC error response.
pub fn error_response(id: u64, error: &RpcError) -> Value {
    serde_json::json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "error": error,
    })
}

/// Interpret a message as the response to `expected_id`.
///
/// Returns `None` for notifications and responses to other requests,
/// which a client simply ignores.
pub fn parse_response(message: &Value, expected_id: u64) -> Option<Result<Value, RpcError>> {
    if message.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC_VERSION) {
        return None;
    }
    if message.get("id").and_then(Value::as_u64) != Some(expected_id) {
        return None;
    }
    if let Some(error) = message.get("error") {
        let error = serde_json::from_value(error.clone()).unwrap_or_else(|_| RpcError {
            code: -32603,
            message: "malformed error object".to_string(),
            data: None,
        });
        return Some(Err(error));
    }
    Some(Ok(message.get("result").cloned().unwrap_or(Value::Null)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_round_trips_with_camel_case() {
        let params = HelloParams {
            protocol: PROTOCOL_VERSION.to_string(),
            host: HostInfo {
                name: "pscaf".to_string(),
                version: "2.0.0".to_string(),
            },
            project_root: Some("/tmp/project".to_string()),
        };
        let value = serde_json::to_value(&params).unwrap();
        assert_eq!(value["projectRoot"], "/tmp/project");
        assert_eq!(value["host"]["name"], "pscaf");
        let parsed: HelloParams = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, params);
    }

    #[test]
    fn parses_matching_responses_and_ignores_others() {
        let message = response(7, serde_json::json!({"ok": true}));
        assert_eq!(
            parse_response(&message, 7),
            Some(Ok(serde_json::json!({"ok": true})))
        );
        assert_eq!(parse_response(&message, 8), None);
        let note = notification("ready", Value::Null);
        assert_eq!(parse_response(&note, 7), None);
    }

    #[test]
    fn surfaces_error_objects() {
        let message = error_response(3, &RpcError::method_not_found("nope"));
        match parse_response(&message, 3) {
            Some(Err(error)) => assert_eq!(error.code, -32601),
            other => panic!("unexpected {other:?}"),
        }
    }
}
