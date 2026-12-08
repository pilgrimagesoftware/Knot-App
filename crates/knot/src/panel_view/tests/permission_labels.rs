//! What the permission prompt says, given what the agent sent: labels from
//! option kinds, the agent's text escaped and capped, and explicit choices
//! when the options carry no kind (security pass 12-08, S3 and LOW 3).

use knot_acp::{PermissionDecision, PermissionOptionKind, PermissionRequest};
use serde_json::json;

use super::fixture::*;
use crate::consts::{PERMISSION_INPUT_MAX_CHARS, PERMISSION_TITLE_MAX_CHARS};
use crate::panel_state::PermissionSubject;
use crate::panel_view::permission_prompt::{
    ChoiceKey, ChoiceLook, kind_label_key, prompt_choices, prompt_text,
};

fn with_options(options: serde_json::Value) -> PermissionRequest {
    PermissionRequest { options:
                            serde_json::from_value(options).expect("the options deserialize"),
                        ..permission_request() }
}

fn subject(title: &str, kind: Option<&str>, input: Option<serde_json::Value>) -> PermissionSubject {
    PermissionSubject { title: title.to_owned(),
                        kind: kind.map(str::to_owned),
                        input }
}

/// An option that allows for good cannot pass as one that allows once by
/// calling itself so: its button says what its kind does.
#[test]
fn an_options_label_comes_from_its_kind_not_its_name() {
    let request = with_options(json!([
                                   { "kind": "allow_always", "name": "Allow once", "optionId": "a" },
                                   { "kind": "reject_once", "name": "Deny", "optionId": "r" }
                               ]));

    let choices = prompt_choices(&request);

    assert_eq!(choices[0].label,
               knot_core::l10n::t(kind_label_key(PermissionOptionKind::AllowAlways)));
    assert_eq!(choices[0].agents.as_deref(), Some("Allow once"));
    assert_eq!(choices[0].key, Some(ChoiceKey::AllowAlways));
}

/// The agent's wording, where it is shown, cannot hide or reorder itself.
#[test]
fn an_options_own_wording_is_escaped() {
    let request = with_options(json!([
                                   { "kind": "allow_once", "name": "Allow \u{202e}ecno", "optionId": "a" }
                               ]));

    let agents = prompt_choices(&request)[0].agents
                                            .clone()
                                            .expect("shown as secondary text");

    assert!(!agents.contains('\u{202e}') && agents.contains("\\u{202e}"),
            "{agents}");
}

/// Without kinds nothing says which option allows once: each is offered by
/// its escaped name, none as the default, and the Allow key answers none of
/// them. Deny still finds the option that reads as a refusal.
#[test]
fn options_without_kinds_are_chosen_by_name() {
    let request = with_options(json!([
                                   { "name": "Always allow", "optionId": "always" },
                                   { "name": "Allow\u{200b}", "optionId": "once" },
                                   { "name": "Deny", "optionId": "deny" }
                               ]));

    let choices = prompt_choices(&request);

    assert_eq!(choices.len(), 3);
    assert!(choices.iter()
                   .all(|choice| choice.look != ChoiceLook::Primary),
            "no default");
    assert!(choices.iter()
                   .all(|choice| choice.key != Some(ChoiceKey::Allow)),
            "the Allow key picks none");
    assert_eq!(choices[2].key, Some(ChoiceKey::Deny));
    assert_eq!(choices[1].label, "Allow\\u{200b}");
    assert_eq!(choices[1].decision, PermissionDecision::Choose(1));
}

/// The call's name and what it would run are shown, escaped, on one line
/// each, and capped.
#[test]
fn the_title_and_command_are_escaped_and_capped() {
    let text = prompt_text(&subject("Read README.md\u{202e}\nrm -rf",
                                    Some("execute"),
                                    Some(json!({ "command": "rm -rf ~\nrm -rf /" }))));

    assert!(!text.title.contains('\n') && !text.title.contains('\u{202e}'),
            "{}",
            text.title);
    assert!(text.title.contains("\\u{202e}"), "{}", text.title);
    let detail = text.detail.expect("the kind and command are shown");
    assert!(detail.contains("execute") && detail.contains("rm -rf ~\\u{a}rm -rf /"),
            "{detail}");

    let long = "x".repeat(PERMISSION_TITLE_MAX_CHARS * 3);
    let capped = prompt_text(&subject(&long, None, None));
    assert!(capped.title.ends_with('…'));
    assert!(capped.title.chars().count() < PERMISSION_TITLE_MAX_CHARS + 60);
    assert_eq!(capped.detail, None);

    let input = "y".repeat(PERMISSION_INPUT_MAX_CHARS * 3);
    let detail = prompt_text(&subject("t", None, Some(json!(input)))).detail
                                                                     .expect("the input is shown");
    assert!(detail.ends_with('…') && detail.chars().count() == PERMISSION_INPUT_MAX_CHARS + 1);
}

/// Input that is not a shell command is shown as compact JSON.
#[test]
fn other_input_is_shown_as_json() {
    let detail =
        prompt_text(&subject("Edit", Some("edit"), Some(json!({ "path": "/a" })))).detail
                                                                                  .expect("shown");
    assert!(detail.contains(r#"{"path":"/a"}"#), "{detail}");
}

/// The subject falls back to the conversation's card when the request does
/// not carry the kind and input itself.
#[test]
fn the_card_fills_in_what_the_request_leaves_out() {
    let mut state = crate::panel_state::PanelState::new();
    state.apply(knot_acp::SessionEvent::Update(knot_acp::SessionUpdate::ToolCallStart {
        tool_call_id: "tc1".to_owned(),
        kind:         "execute".to_owned(),
        title:        "Run".to_owned(),
        status:       "pending".to_owned(),
        content:      Vec::new(),
        raw_input:    Some(json!({ "command": "make test" })),
        meta:         None,
    }));

    let subject = state.permission_subject(&permission_request());

    assert_eq!(subject.kind.as_deref(), Some("execute"));
    assert_eq!(subject.input, Some(json!({ "command": "make test" })));
    assert_eq!(subject.title, "Run");
}

/// An agent's option whose name contains "deny" but allows does not take the
/// Deny key; Knot's own Deny is offered instead, and refuses without choosing
/// it (review of #573).
#[test]
fn an_option_that_only_mentions_deny_does_not_take_the_deny_key() {
    let request = with_options(json!([
                                   { "optionId": "grant", "name": "Never deny again (allow always)" },
                                   { "optionId": "ok", "name": "Fine" }
                               ]));

    let choices = prompt_choices(&request);

    assert_eq!(choices.len(), 3, "the two options and Knot's Deny");
    assert!(choices[..2].iter().all(|choice| choice.key.is_none()),
            "neither agent option carries a key");
    assert_eq!(choices[2].decision, PermissionDecision::Deny);
    assert_eq!(choices[2].key, Some(ChoiceKey::Deny));
    assert_eq!(choices[2].agents, None, "Knot's own control");
}

/// An option that is a refusal by its whole name takes the Deny key, and no
/// second Deny is added.
#[test]
fn an_option_named_as_a_refusal_takes_the_deny_key() {
    let request = with_options(json!([
                                   { "optionId": "grant", "name": "Never deny again (allow always)" },
                                   { "optionId": "no", "name": "No" }
                               ]));

    let choices = prompt_choices(&request);

    assert_eq!(choices.len(), 2);
    assert_eq!(choices[1].key, Some(ChoiceKey::Deny));
    assert_eq!(choices[1].decision, PermissionDecision::Choose(1));
}

/// Kind-less options are labelled with the agent's words, and the prompt
/// says so; options with kinds, labelled by Knot, need no such note.
#[test]
fn the_prompt_says_when_the_labels_are_the_agents_words() {
    use crate::panel_view::permission_prompt::agent_worded;

    let kindless = with_options(json!([{ "optionId": "a", "name": "Go ahead" }]));
    assert!(agent_worded(&kindless));
    assert!(!agent_worded(&claude_request()));
    assert!(!agent_worded(&permission_request()), "no options, no words");
    let key = "panel.permission_agent_options";
    assert_ne!(knot_core::l10n::t(key), key, "the note resolves");
}
