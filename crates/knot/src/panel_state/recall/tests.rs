use std::path::PathBuf;

use super::*;

fn draft(text: &str) -> PromptDraft {
    PromptDraft { text:        text.to_owned(),
                  attachments: vec![PathBuf::from("/repo/notes.md")], }
}

/// A state whose running turn was started by `text`, sent with its draft.
fn running(text: &str) -> PanelState {
    let mut state = PanelState::new();
    state.push_user_message("earlier".into());
    state.messages.push(PanelMessage::Assistant("done".into()));
    state.turn_active = false;
    state.push_recallable_prompt(format!("{text}\n\nAttached: /repo/notes.md"),
                                 true,
                                 draft(text));
    state.messages
         .push(PanelMessage::Assistant("half an ans".into()));
    state
}

#[test]
fn the_running_turns_prompt_can_be_recalled_once_with_its_draft() {
    let mut state = running("fix teh bug");
    assert_eq!(state.recallable_prompt(), Some(2));

    let recalled = state.recall(2).expect("the running prompt is recallable");
    assert_eq!(recalled,
               draft("fix teh bug"),
               "the draft, not the prompt as sent");
    assert!(state.is_recalled(2));
    assert_eq!(state.recallable_prompt(), None, "recalled once");
    assert_eq!(state.recall(2), None, "a second press does nothing");
    // Nothing is removed: the agent saw the prompt and its partial answer.
    assert_eq!(state.messages.len(), 4);
}

#[test]
fn only_the_running_turns_prompt_can_be_recalled() {
    let mut state = running("fix it");
    assert_eq!(state.recall(0),
               None,
               "an older prompt is #520's edit, not recall");
    assert!(!state.is_recalled(0));
    assert_eq!(state.recallable_prompt(), Some(2));
}

#[test]
fn a_finished_turns_prompt_cannot_be_recalled() {
    let mut state = running("fix it");
    state.turn_active = false;
    assert_eq!(state.recallable_prompt(), None);
    assert_eq!(state.recall(2), None);
    assert!(!state.is_recalled(2));
}

#[test]
fn a_prompt_steered_in_after_it_ends_recall() {
    let mut state = running("fix it");
    state.push_steered_prompt("and the tests".into());
    assert_eq!(state.recallable_prompt(), None);
}

#[test]
fn a_prompt_sent_without_a_draft_cannot_be_recalled() {
    let mut state = PanelState::new();
    state.push_prompt("check your inbox".into(), false);
    assert!(state.turn_active);
    assert_eq!(state.recallable_prompt(), None);
}

#[test]
fn the_next_turn_replaces_what_can_be_recalled() {
    let mut state = running("first");
    state.turn_active = false;
    state.push_recallable_prompt("second".into(), true, PromptDraft::text("second"));
    assert_eq!(state.recallable_prompt(), Some(4));
    assert_eq!(state.recall(4), Some(PromptDraft::text("second")));
}

#[test]
fn a_recalled_prompt_goes_before_the_draft_in_the_composer() {
    let recalled = PromptDraft::text("fix teh bug");
    assert_eq!(recalled.merged_with(""), "fix teh bug");
    assert_eq!(recalled.merged_with("  \n"),
               "fix teh bug",
               "a blank composer holds no draft");
    assert_eq!(recalled.merged_with("also this\n"),
               "fix teh bug\n\nalso this");
}
