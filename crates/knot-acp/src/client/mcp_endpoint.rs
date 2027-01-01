//! Knot's MCP server as one `mcpServers` entry of a session request.

use std::fmt;
use std::time::Duration;

use serde_json::{Value, json};

use crate::protocol::MCP_SERVER_NAME;

/// Where an agent reaches Knot's MCP server, and the bearer credential it
/// presents there (`openspec/changes/mcp-auth/design.md` D3).
///
/// The credential travels in the entry's `headers` - ACP's `McpServerHttp`
/// carries `HttpHeader { name, value }` pairs
/// (<https://agentclientprotocol.com/protocol/v1/schema>) - never in the
/// URL. Its `Debug` leaves the credential out, so logging a request target
/// cannot leak it.
#[derive(Clone, Copy)]
pub struct McpEndpoint<'a> {
    /// The server's URL, with the agent's `?agent=` hint.
    pub url:                 &'a str,
    /// The agent's tool credential, sent as `Authorization: Bearer`.
    pub bearer:              Option<&'a str>,
    /// How long the agent waits on one tool call, for `claude-agent-acp`
    /// only. ACP's server entry has no timeout field, so with this set the
    /// server travels as a Claude SDK option in `_meta` instead, which keeps
    /// the limit to Knot's server.
    pub claude_tool_timeout: Option<Duration>,
}

impl McpEndpoint<'_> {
    /// Moves Knot's server into `params._meta` as a Claude SDK server with
    /// `timeout`. The adapter lets an ACP entry replace an SDK one of the
    /// same name, so `mcpServers` has to be empty.
    pub(super) fn add_claude_server(&self, params: &mut Value, timeout: Duration) {
        let millis = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
        let mut server = json!({ "type": "http", "url": self.url, "timeout": millis });
        if let Some(credential) = self.bearer {
            server["headers"] = json!({ "Authorization": format!("Bearer {credential}") });
        }
        params["mcpServers"] = json!([]);
        params["_meta"]["claudeCode"]["options"]["mcpServers"][MCP_SERVER_NAME] = server;
    }

    /// The entry's `headers` array: the `Authorization` header when there is
    /// a credential, and empty otherwise - ACP requires the key either way.
    pub(super) fn headers(&self) -> Value {
        match self.bearer {
            Some(credential) => {
                json!([{ "name": "Authorization", "value": format!("Bearer {credential}") }])
            }
            None => json!([]),
        }
    }
}

impl fmt::Debug for McpEndpoint<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpEndpoint")
         .field("url", &self.url)
         .field("bearer", &self.bearer.map(|_| "<redacted>"))
         .field("claude_tool_timeout", &self.claude_tool_timeout)
         .finish()
    }
}
