//! Pinning messages (#526): `acp-panel-ui`, "Pinning messages".

use super::*;
use crate::panel_state::ToolCallCard;

fn conversation() -> PanelState {
    let mut state = PanelState::new();
    state.push_user_message("first prompt".into());
    state.push_message(PanelMessage::Assistant("## Heading\n\nbody".into()));
    state.push_message(PanelMessage::ToolCall(Box::new(ToolCallCard { id:        "t1".into(),
                                                                      kind:      "read".into(),
                                                                      title:     "Read".into(),
                                                                      status:    "completed".into(),
                                                                      content:   Vec::new(),
                                                                      raw_input: None,
                                                                      meta:      None,
                                                                      subagent:  Vec::new(), })));
    state.push_notice("a notice".into());
    state.push_user_message("second prompt".into());
    state
}

#[test]
fn a_pinned_response_shows_its_author_and_first_line() {
    let mut state = conversation();
    state.toggle_pin(1);
    let pinned = state.pinned_messages();
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].index, 1);
    assert_eq!(pinned[0].author, PinAuthor::Agent);
    assert_eq!(pinned[0].preview, "Heading");
    assert!(pinned[0].sent_at.is_some());
}

#[test]
fn the_most_recent_pin_comes_first_and_re_pinning_moves_it_up() {
    let mut state = conversation();
    state.toggle_pin(0);
    state.toggle_pin(4);
    let order = |state: &PanelState| -> Vec<usize> {
        state.pinned_messages()
             .iter()
             .map(|pin| pin.index)
             .collect()
    };
    assert_eq!(order(&state), [4, 0]);
    state.toggle_pin(0);
    state.toggle_pin(0);
    assert_eq!(order(&state), [0, 4]);
}

#[test]
fn toggling_a_pinned_message_unpins_it() {
    let mut state = conversation();
    state.toggle_pin(0);
    state.toggle_pin(0);
    assert!(!state.is_pinned(0));
    assert!(state.pinned_messages().is_empty());
}

#[test]
fn unpin_removes_only_that_message() {
    let mut state = conversation();
    state.toggle_pin(0);
    state.toggle_pin(1);
    state.unpin(0);
    state.unpin(3);
    assert!(!state.is_pinned(0));
    assert!(state.is_pinned(1));
}

#[test]
fn cards_notices_and_missing_indices_cannot_be_pinned() {
    let mut state = conversation();
    state.toggle_pin(2);
    state.toggle_pin(3);
    state.toggle_pin(99);
    state.push_error("refused".into());
    state.toggle_pin(5);
    assert!(state.pinned_messages().is_empty());
}

#[test]
fn a_reply_pinned_while_streaming_shows_its_latest_text() {
    let mut state = PanelState::new();
    state.push_message(PanelMessage::Assistant(String::new()));
    state.toggle_pin(0);
    assert_eq!(state.pinned_messages()[0].preview, "");
    if let Some(PanelMessage::Assistant(text)) = state.messages.get_mut(0) {
        text.push_str("now it says something");
    }
    assert_eq!(state.pinned_messages()[0].preview, "now it says something");
}

#[test]
fn the_first_line_skips_blank_lines_and_markers_and_is_bounded() {
    assert_eq!(first_line("\n\n  > quoted line\nnext"), "quoted line");
    assert_eq!(first_line("- item"), "item");
    assert_eq!(first_line(""), "");
    let long = "x".repeat(PIN_PREVIEW_MAX_CHARS * 2);
    assert_eq!(first_line(&long).chars().count(), PIN_PREVIEW_MAX_CHARS);
}
