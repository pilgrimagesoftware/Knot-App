use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::consts;
use crate::log::{Logger, Subject, describe_call, describe_caller};
use crate::protocol_version;
use crate::tools::{Caller, ToolCatalog};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JsonRpcId {
    String(String),
    Int(i64),
}

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    #[serde(default)]
    pub jsonrpc: String,
    #[serde(default)]
    pub id:      Option<JsonRpcId>,
    pub method:  String,
    #[serde(default)]
    pub params:  Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id:      Option<JsonRpcId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result:  Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error:   Option<JsonRpcError>,
}

impl JsonRpcResponse {
    pub fn success(id: Option<JsonRpcId>, result: impl Serialize) -> Self {
        Self { jsonrpc: "2.0",
               id,
               result: serde_json::to_value(result).ok(),
               error: None }
    }

    pub fn error(id: Option<JsonRpcId>, code: i64, message: impl Into<String>) -> Self {
        Self { jsonrpc: "2.0",
               id,
               result: None,
               error: Some(JsonRpcError { code,
                                          message: message.into(),
                                          data: None }) }
    }
}

#[derive(Debug, Serialize)]
pub struct JsonRpcError {
    pub code:    i64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data:    Option<Value>,
}

/// The version an `initialize` request asks for, from
/// `params.protocolVersion`.
fn requested_version(request: &JsonRpcRequest) -> Option<&str> {
    request.params.as_ref()?.get("protocolVersion")?.as_str()
}

const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Dispatches a parsed JSON-RPC request to the built-in MCP lifecycle
/// methods, routing `tools/list`/`tools/call` through `catalog`.
///
/// `log` is `None` only where no log has been started - the crate's own unit
/// tests. A running server always has one.
pub async fn dispatch(request: &JsonRpcRequest, catalog: &dyn ToolCatalog, log: Option<&Logger>,
                      caller: &Caller)
                      -> JsonRpcResponse {
    match request.method.as_str() {
        "initialize" => JsonRpcResponse::success(request.id.clone(),
                                                 serde_json::json!({
                                                     "protocolVersion": protocol_version::negotiate(requested_version(request)),
                                                     "capabilities": { "tools": { "listChanged": false } },
                                                     "serverInfo": { "name": consts::SERVER_NAME, "version": consts::SERVER_VERSION },
                                                 })),
        "tools/list" => {
            let tools = catalog.list();
            let names = tools.iter()
                             .map(|tool| tool.name.as_str())
                             .collect::<Vec<_>>()
                             .join(", ");
            eprintln!("knot-mcp: tools/list -> {} tools: {names}", tools.len());
            if let Some(log) = log {
                log.info(Subject::Tool,
                         format!("tools/list -> {} tools", tools.len()));
            }
            JsonRpcResponse::success(request.id.clone(), serde_json::json!({ "tools": tools }))
        }
        "tools/call" => {
            let Some(name) = request.params
                                    .as_ref()
                                    .and_then(|p| p.get("name"))
                                    .and_then(Value::as_str)
            else {
                return JsonRpcResponse::error(request.id.clone(),
                                              INVALID_PARAMS,
                                              "Invalid params: missing tool name");
            };
            let arguments = request.params
                                   .as_ref()
                                   .and_then(|p| p.get("arguments"))
                                   .cloned()
                                   .unwrap_or_else(|| serde_json::json!({}));
            // Both destinations get the call's shape and none of its
            // content: the arguments are message bodies and prompts, and
            // either log can end up in a public bug report.
            let described = format!("{} from {}",
                                    describe_call(name, &arguments),
                                    describe_caller(caller));
            eprintln!("knot-mcp: {described}");
            if let Some(log) = log {
                log.info(Subject::Tool, described);
            }
            let result = catalog.call_as(name, arguments, caller).await;
            JsonRpcResponse::success(request.id.clone(), result)
        }
        "shutdown" => JsonRpcResponse::success(request.id.clone(), serde_json::json!({})),
        other => JsonRpcResponse::error(request.id.clone(),
                                        METHOD_NOT_FOUND,
                                        format!("Method not found: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;
    use crate::tools::{EmptyCatalog, ToolCallResult, ToolDefinition, ToolInputSchema};

    fn request(method: &str, params: Option<Value>) -> JsonRpcRequest {
        JsonRpcRequest { jsonrpc: "2.0".to_string(),
                         id: Some(JsonRpcId::Int(1)),
                         method: method.to_string(),
                         params }
    }

    #[test]
    fn json_rpc_id_round_trips_string_and_int() {
        let string_id: JsonRpcId = serde_json::from_str("\"abc\"").unwrap();
        assert_eq!(string_id, JsonRpcId::String("abc".to_string()));
        assert_eq!(serde_json::to_string(&string_id).unwrap(), "\"abc\"");

        let int_id: JsonRpcId = serde_json::from_str("42").unwrap();
        assert_eq!(int_id, JsonRpcId::Int(42));
        assert_eq!(serde_json::to_string(&int_id).unwrap(), "42");
    }

    #[tokio::test]
    async fn initialize_returns_protocol_and_server_info() {
        let response = dispatch(&request("initialize", None),
                                &EmptyCatalog,
                                None,
                                &Caller::default()).await;
        let result = response.result.unwrap();
        assert_eq!(result["protocolVersion"],
                   consts::PROTOCOL_VERSIONS[0],
                   "no version asked for gets the newest");
        assert!(result["capabilities"]["tools"].is_object());
        assert_eq!(result["serverInfo"]["name"], consts::SERVER_NAME);
    }

    #[tokio::test]
    async fn unknown_method_is_method_not_found() {
        let response = dispatch(&request("nonexistent", None),
                                &EmptyCatalog,
                                None,
                                &Caller::default()).await;
        let error = response.error.unwrap();
        assert_eq!(error.code, METHOD_NOT_FOUND);
        assert_eq!(response.id, Some(JsonRpcId::Int(1)));
    }

    struct OneToolCatalog;

    #[async_trait]
    impl ToolCatalog for OneToolCatalog {
        fn list(&self) -> Vec<ToolDefinition> {
            vec![ToolDefinition { name:         "ping".to_string(),
                                  description:  "Replies pong".to_string(),
                                  input_schema: ToolInputSchema::default(), }]
        }

        async fn call(&self, _name: &str, _arguments: Value) -> ToolCallResult {
            ToolCallResult::ok("pong")
        }
    }

    /// MCP spells this field `inputSchema`. Under the snake_case
    /// spelling a validating client drops every tool in the list, which
    /// made Knot's whole tool set invisible to ACP-launched agents while a
    /// same-named MCP server elsewhere in the user's config still
    /// answered - so this asserts the wire key, not the Rust field.
    #[tokio::test]
    async fn tools_list_names_the_schema_field_the_way_mcp_does() {
        let response = dispatch(&request("tools/list", None),
                                &OneToolCatalog,
                                None,
                                &Caller::default()).await;
        let tool = &response.result.unwrap()["tools"][0];

        assert!(tool.get("inputSchema").is_some(),
                "tools/list must carry `inputSchema`, got {tool}");
        assert!(tool.get("input_schema").is_none(),
                "the snake_case spelling must not reach the wire");
        assert_eq!(tool["inputSchema"]["type"], "object");
    }

    #[tokio::test]
    async fn tool_call_result_has_one_text_content_item() {
        let params = serde_json::json!({ "name": "ping", "arguments": {} });
        let response = dispatch(&request("tools/call", Some(params)),
                                &OneToolCatalog,
                                None,
                                &Caller::default()).await;
        let result = response.result.unwrap();
        assert_eq!(result["content"].as_array().unwrap().len(), 1);
        assert!(result.get("isError").is_none());
    }
}
