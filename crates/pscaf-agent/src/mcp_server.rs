//! MCP server for pscaf.
//!
//! Serves stdio by default using rmcp 3.x's `serve_server` over an
//! `AsyncRwTransport`. All tools mirror host capabilities and are
//! feature-gated behind the `agent` feature.

use std::sync::Arc;

use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
        PaginatedRequestParams, Tool,
    },
    serve_server,
    service::{RequestContext, ServerInitializeError},
    RoleServer, ServerHandler,
};

use crate::Capabilities;

/// Build the static list of MCP tools exposed by pscaf.
fn tool_definitions() -> Vec<Tool> {
    fn tool(
        name: &'static str,
        title: &'static str,
        description: &'static str,
        input_schema: serde_json::Value,
    ) -> Tool {
        let mut t = Tool::default();
        t.name = name.into();
        t.title = Some(title.to_string());
        t.description = Some(description.into());
        t.input_schema = Arc::new(serde_json::from_value(input_schema).unwrap());
        t
    }

    vec![
        tool(
            "pscaf.stacks.list",
            "List Stacks",
            "List all registered stacks",
            serde_json::json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
        tool(
            "pscaf.doctor.diagnose",
            "Doctor Diagnose",
            "Diagnose a project with pscaf doctor (read-only)",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Project root path" },
                    "stack": { "type": "string", "description": "Optional stack name" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "pscaf.doctor.fix",
            "Doctor Fix",
            "Fix issues with pscaf doctor --fix (mutating)",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Project root path" },
                    "stack": { "type": "string", "description": "Optional stack name" },
                    "yes": { "type": "boolean", "description": "Skip confirmation" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "pscaf.update.plan",
            "Update Plan",
            "Plan an pscaf update (read-only, dry-run)",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Project root path" },
                    "stack": { "type": "string", "description": "Optional stack name" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "pscaf.update.apply",
            "Update Apply",
            "Apply an pscaf update (mutating)",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Project root path" },
                    "stack": { "type": "string", "description": "Optional stack name" },
                    "force": { "type": "boolean", "description": "Overwrite modified files" },
                    "dry_run": { "type": "boolean", "description": "Dry run without writing" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        tool(
            "pscaf.version.check",
            "Version Check",
            "Check version consistency (read-only)",
            serde_json::json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
        tool(
            "pscaf.plugin.list",
            "Plugin List",
            "List discovered plugins (read-only)",
            serde_json::json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
    ]
}

/// MCP request context carrying the capability surface.
struct McpContext {
    caps: Arc<Capabilities>,
}

impl McpContext {
    fn new() -> Self {
        Self {
            caps: Arc::new(Capabilities::new()),
        }
    }
}

impl ServerHandler for McpContext {
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, rmcp::ErrorData> {
        let tools = tool_definitions();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let caps = self.caps.clone();
        let name = request.name;
        let args = request.arguments;

        let result = match name.as_ref() {
            "pscaf.stacks.list" => {
                let stacks = caps.list_stacks();
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&stacks).unwrap_or_default(),
                )])
            }
            "pscaf.doctor.diagnose" => {
                let args = args.as_ref().cloned().unwrap_or_default();
                let path = args
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".")
                    .to_string();
                let stack = args.get("stack").and_then(|v| v.as_str());
                let report = caps.doctor_diagnose(std::path::Path::new(&path), stack);
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&report).unwrap_or_default(),
                )])
            }
            "pscaf.doctor.fix" => {
                let args = args.as_ref().cloned().unwrap_or_default();
                let path = args
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".")
                    .to_string();
                let stack = args.get("stack").and_then(|v| v.as_str());
                let _yes = args.get("yes").and_then(|v| v.as_bool()).unwrap_or(false);
                let report = caps.doctor_fix(std::path::Path::new(&path), stack, _yes);
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&report).unwrap_or_default(),
                )])
            }
            "pscaf.update.plan" => {
                let args = args.as_ref().cloned().unwrap_or_default();
                let path = args
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".")
                    .to_string();
                let stack = args.get("stack").and_then(|v| v.as_str());
                let plan = caps.update_plan(std::path::Path::new(&path), stack);
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&plan).unwrap_or_default(),
                )])
            }
            "pscaf.update.apply" => {
                let args = args.as_ref().cloned().unwrap_or_default();
                let path = args
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".")
                    .to_string();
                let stack = args.get("stack").and_then(|v| v.as_str());
                let force = args.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
                let dry_run = args
                    .get("dry_run")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let result = caps.update_apply(std::path::Path::new(&path), stack, force, dry_run);
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&result).unwrap_or_default(),
                )])
            }
            "pscaf.version.check" => {
                let info = caps.version_check();
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&info).unwrap_or_default(),
                )])
            }
            "pscaf.plugin.list" => {
                let plugins = caps.plugin_list();
                CallToolResult::success(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&plugins).unwrap_or_default(),
                )])
            }
            other => {
                CallToolResult::error(vec![ContentBlock::text(format!("unknown tool: {other}"))])
            }
        };

        Ok(CallToolResponse::Complete(result))
    }
}

/// Start the MCP server over stdio.
///
/// This is the entry point for `pscaf mcp serve`. It runs the rmcp server
/// over stdio, serving MCP tools to a connected client (agent, IDE, etc.).
#[allow(clippy::result_large_err)]
pub async fn serve_stdio() -> Result<(), ServerInitializeError> {
    let ctx = McpContext::new();
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    serve_server(ctx, (stdin, stdout)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_definitions_has_seven_tools() {
        let tools = tool_definitions();
        assert_eq!(tools.len(), 7);
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        assert!(names.contains(&"pscaf.stacks.list"));
        assert!(names.contains(&"pscaf.doctor.diagnose"));
        assert!(names.contains(&"pscaf.doctor.fix"));
        assert!(names.contains(&"pscaf.update.plan"));
        assert!(names.contains(&"pscaf.update.apply"));
        assert!(names.contains(&"pscaf.version.check"));
        assert!(names.contains(&"pscaf.plugin.list"));
    }
}
