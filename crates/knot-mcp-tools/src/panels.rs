use std::path::Path;

use knot_agents::AgentStore;
use knot_mcp::ToolCallResult;

use crate::args::{optional_bool, optional_str, require_str};
use crate::lookup::{agent_not_found, find_by_name_or_id};
use crate::responses::{ShowMarkdownResponse, ShowMermaidResponse, success};

pub fn display_markdown(store: &mut AgentStore, arguments: &serde_json::Value) -> ToolCallResult {
    let agent_id_str = match require_str(arguments, "agentId") {
        Ok(v) => v,
        Err(err) => return err,
    };
    let file_path = match require_str(arguments, "filePath") {
        Ok(v) => v,
        Err(err) => return err,
    };

    let Some(agent) = find_by_name_or_id(store, agent_id_str)
    else {
        return agent_not_found(store, agent_id_str);
    };
    let id = agent.id;

    if !Path::new(file_path).exists() {
        return ToolCallResult::error(format!("File not found: {file_path}"));
    }

    let maximized = optional_bool(arguments, "maximized").unwrap_or(false);
    store.set_markdown_panel(id, std::path::PathBuf::from(file_path), maximized)
         .ok();

    success(&ShowMarkdownResponse { success: true,
                                    message: format!("Markdown panel opened for: {file_path}. Inform the user they can highlight text in the preview to make comments, then click 'Submit Review' to send them to you."), })
}

pub fn view_mermaid(store: &mut AgentStore, arguments: &serde_json::Value) -> ToolCallResult {
    let agent_id_str = match require_str(arguments, "agentId") {
        Ok(v) => v,
        Err(err) => return err,
    };
    let source = match require_str(arguments, "source") {
        Ok(v) => v,
        Err(err) => return err,
    };
    // Refused here rather than stored and then not drawn: the agent learns
    // at once, and nothing that large reaches the pane.
    let limit = knot_core::consts::MERMAID_MAX_SOURCE_BYTES;
    if source.len() > limit {
        return ToolCallResult::error(format!("The diagram source is {} bytes; the limit is {limit}. \
                                              Send a smaller diagram.",
                                             source.len()));
    }

    let Some(agent) = find_by_name_or_id(store, agent_id_str)
    else {
        return agent_not_found(store, agent_id_str);
    };
    let id = agent.id;

    let title = optional_str(arguments, "title").map(str::to_string);
    store.set_mermaid_panel(id, source.to_string(), title).ok();

    success(&ShowMermaidResponse {
        success: true,
        message: "Mermaid diagram panel opened. Supported diagram types: flowcharts, state, sequence, class, and ER diagrams.".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use knot_agents::CreateOptions;
    use serde_json::json;

    use super::*;

    #[test]
    fn display_markdown_missing_file_errors() {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());

        let result = display_markdown(&mut store,
                                      &json!({"agentId": id.to_string(), "filePath": "/definitely/missing.md"}));

        assert_eq!(result.is_error, Some(true));
        assert!(result.content[0].text.contains("File not found"));
    }

    #[test]
    fn display_markdown_missing_agent_errors() {
        let mut store = AgentStore::new();
        let file = tempfile::NamedTempFile::new().unwrap();

        let result = display_markdown(&mut store,
                                      &json!({"agentId": "nope", "filePath": file.path().to_str().unwrap()}));

        assert_eq!(result.is_error, Some(true));
    }

    #[test]
    fn display_markdown_success_updates_panel_state() {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_str().unwrap().to_string();

        let result = display_markdown(&mut store,
                                      &json!({"agentId": id.to_string(), "filePath": path, "maximized": true}));

        assert_eq!(result.is_error, None);
        let agent = store.agent(id).unwrap();
        assert_eq!(agent.markdown_file, Some(std::path::PathBuf::from(&path)));
        assert!(agent.markdown_maximized);
    }

    #[test]
    fn view_mermaid_success_updates_panel_state() {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());

        let result = view_mermaid(&mut store,
                                  &json!({"agentId": id.to_string(), "source": "graph TD; A-->B;", "title": "Flow"}));

        assert_eq!(result.is_error, None);
        let agent = store.agent(id).unwrap();
        assert_eq!(agent.mermaid_source.as_deref(), Some("graph TD; A-->B;"));
        assert_eq!(agent.mermaid_title.as_deref(), Some("Flow"));
    }

    /// A source over the limit is refused and nothing is stored, so the pane
    /// never holds it.
    #[test]
    fn view_mermaid_refuses_a_source_over_the_limit() {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());
        let at_limit = "x".repeat(knot_core::consts::MERMAID_MAX_SOURCE_BYTES);
        let over = format!("{at_limit}x");

        let refused = view_mermaid(&mut store,
                                   &json!({"agentId": id.to_string(), "source": over}));
        assert_eq!(refused.is_error, Some(true));
        assert_eq!(store.agent(id).unwrap().mermaid_source, None);

        let accepted = view_mermaid(&mut store,
                                    &json!({"agentId": id.to_string(), "source": at_limit}));
        assert_eq!(accepted.is_error, None, "the limit itself is accepted");
    }

    /// The two tools are independent: showing a diagram does not close the
    /// file, and showing a file does not drop the diagram. Before the
    /// artifact panel the UI could only draw one of them, which made this
    /// easy to assume the other way round.
    #[test]
    fn a_diagram_and_a_file_can_be_open_at_once() {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());
        let file = std::env::temp_dir().join("knot-artifact-both.md");
        std::fs::write(&file, "# both").unwrap();

        let shown = display_markdown(&mut store,
                                     &json!({"agentId": id.to_string(),
                                             "filePath": file.to_string_lossy()}));
        let drawn = view_mermaid(&mut store,
                                 &json!({"agentId": id.to_string(),
                                         "source": "graph TD; A-->B;"}));

        assert_eq!(shown.is_error, None);
        assert_eq!(drawn.is_error, None);
        let agent = store.agent(id).unwrap();
        assert_eq!(agent.markdown_file.as_deref(),
                   Some(file.as_path()),
                   "the diagram must not have closed the file");
        assert_eq!(agent.mermaid_source.as_deref(), Some("graph TD; A-->B;"));

        let _ = std::fs::remove_file(&file);
    }

    /// `maximized` is what the artifact panel takes its expanded state from,
    /// so a call carrying it has to be distinguishable from one that does
    /// not - on every call, not only the one that opens the panel.
    #[test]
    fn maximized_is_recorded_on_every_call_that_carries_it() {
        let mut store = AgentStore::new();
        let id = store.create("/tmp/a", CreateOptions::default());
        let file = std::env::temp_dir().join("knot-artifact-maximized.md");
        std::fs::write(&file, "# max").unwrap();
        let path = file.to_string_lossy().to_string();

        display_markdown(&mut store,
                         &json!({"agentId": id.to_string(), "filePath": path}));
        assert!(!store.agent(id).unwrap().markdown_maximized);

        display_markdown(&mut store,
                         &json!({"agentId": id.to_string(), "filePath": path,
                                 "maximized": true}));
        assert!(store.agent(id).unwrap().markdown_maximized,
                "re-showing the open file with maximized has to be recorded, or the panel can \
                 never be expanded by a second call");

        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn view_mermaid_missing_agent_errors() {
        let mut store = AgentStore::new();
        let result = view_mermaid(&mut store,
                                  &json!({"agentId": "nope", "source": "graph TD;"}));
        assert_eq!(result.is_error, Some(true));
    }
}
