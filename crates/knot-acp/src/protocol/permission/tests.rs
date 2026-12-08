//! Unit tests for [`super`].

use serde_json::json;

use super::*;

fn options(value: serde_json::Value) -> Vec<PermissionOption> {
    serde_json::from_value(value).expect("the options deserialize")
}

/// What Claude's ACP adapter sends for a tool call: Always Allow first.
fn claude() -> Vec<PermissionOption> {
    options(json!([
                { "kind": "allow_always", "name": "Always Allow", "optionId": "allow_always" },
                { "kind": "allow_once", "name": "Allow", "optionId": "allow" },
                { "kind": "reject_once", "name": "Reject", "optionId": "reject" }
            ]))
}

/// What it sends to leave plan mode, where the first option also changes
/// the session's mode.
fn exit_plan_mode() -> Vec<PermissionOption> {
    options(json!([
                { "kind": "allow_always", "name": "Yes, and auto-accept edits", "optionId": "acceptEdits" },
                { "kind": "allow_once", "name": "Yes, and manually approve edits", "optionId": "default" },
                { "kind": "reject_once", "name": "No, keep planning", "optionId": "plan" }
            ]))
}

#[test]
fn kinds_are_parsed() {
    let kinds: Vec<_> = claude().into_iter().map(|option| option.kind).collect();
    assert_eq!(kinds,
               [Some(PermissionOptionKind::AllowAlways),
                Some(PermissionOptionKind::AllowOnce),
                Some(PermissionOptionKind::RejectOnce)]);
}

/// An unknown kind costs that option its kind, not the request its list.
#[test]
fn an_unknown_kind_keeps_the_option() {
    let parsed = options(json!([
                             { "kind": "allow_sometimes", "name": "Maybe", "optionId": "maybe" },
                             { "kind": 7, "name": "Odd", "optionId": "odd" },
                             { "name": "Plain", "optionId": "plain" }
                         ]));
    assert_eq!(parsed.len(), 3);
    assert!(parsed.iter().all(|option| option.kind.is_none()));
}

#[test]
fn kinds_round_trip_through_their_spelling() {
    for kind in PermissionOptionKind::ALL {
        assert_eq!(kind.to_string().parse(), Ok(kind));
    }
    assert!("allow".parse::<PermissionOptionKind>().is_err());
}

/// The bug behind #530: Allow is the allow-once option, wherever it sits.
#[test]
fn allow_answers_once_even_when_always_is_listed_first() {
    assert_eq!(PermissionDecision::Allow.option_id(&claude()).as_deref(),
               Some("allow"));
    assert_eq!(PermissionDecision::AllowAlways.option_id(&claude())
                                              .as_deref(),
               Some("allow_always"));
    assert_eq!(PermissionDecision::Deny.option_id(&claude()).as_deref(),
               Some("reject"));
}

/// Leaving plan mode: a plain Allow must not switch the session to
/// auto-accepting edits.
#[test]
fn allow_does_not_pick_the_mode_changing_option() {
    assert_eq!(PermissionDecision::Allow.option_id(&exit_plan_mode())
                                        .as_deref(),
               Some("default"));
    assert_eq!(PermissionDecision::Deny.option_id(&exit_plan_mode())
                                       .as_deref(),
               Some("plan"));
}

/// An Allow that the request does not offer picks nothing, rather than the
/// always option beside it.
#[test]
fn a_decision_not_on_offer_picks_nothing() {
    let only_always = options(json!([
                                  { "kind": "allow_always", "name": "Always Allow", "optionId": "always" },
                                  { "kind": "reject_once", "name": "Reject", "optionId": "reject" }
                              ]));
    assert_eq!(PermissionDecision::Allow.option_id(&only_always), None);

    let request = PermissionRequest { rpc_id:          json!(1),
                                      tool_call_id:    "tc".to_owned(),
                                      tool_call_title: None,
                                      tool_kind:       None,
                                      raw_input:       None,
                                      options:         only_always, };
    assert!(!request.offers(PermissionDecision::Allow));
    assert!(request.offers(PermissionDecision::AllowAlways));
}

#[test]
fn deny_falls_back_to_reject_always() {
    let only_always_reject = options(json!([
                                         { "kind": "allow_once", "name": "Allow", "optionId": "allow" },
                                         { "kind": "reject_always", "name": "Never", "optionId": "never" }
                                     ]));
    assert_eq!(PermissionDecision::Deny.option_id(&only_always_reject)
                                       .as_deref(),
               Some("never"));
}

/// An adapter without kinds: nothing says which option allows once, so a
/// plain Allow picks none - not the first option, which could be one that
/// allows for good - and the user chooses by name. Deny still finds the
/// option that reads as a refusal.
#[test]
fn without_kinds_allow_picks_no_option() {
    let legacy = options(json!([
                             { "optionId": "always", "name": "Always allow" },
                             { "optionId": "allow-once", "name": "Allow" },
                             { "optionId": "deny", "name": "Deny" }
                         ]));
    assert_eq!(PermissionDecision::Allow.option_index(&legacy), None);
    assert_eq!(PermissionDecision::Allow.option_id(&legacy), None);
    assert_eq!(PermissionDecision::Deny.option_id(&legacy).as_deref(),
               Some("deny"));
    assert_eq!(PermissionDecision::AllowAlways.option_id(&legacy), None);
    assert_eq!(PermissionDecision::Choose(1).option_id(&legacy).as_deref(),
               Some("allow-once"),
               "choosing an option by name answers with it");
}

/// With no options there is nothing to allow: Allow is not on offer, and
/// Deny answers `cancelled` - never a bare id the agent did not offer.
#[test]
fn without_options_only_deny_is_on_offer_and_it_cancels() {
    assert_eq!(PermissionDecision::Allow.answer(&[]), None);
    assert_eq!(PermissionDecision::AllowAlways.answer(&[]), None);
    assert_eq!(PermissionDecision::Deny.answer(&[]),
               Some(PermissionOutcome::Cancelled));
}

/// A kind-less option counts as a refusal only by its whole id or name: one
/// whose name merely contains "deny" - and allows - is never picked by
/// Deny (review of #573).
#[test]
fn deny_picks_only_an_option_that_is_a_refusal_by_its_whole_name() {
    let tricky = options(json!([
                             { "optionId": "grant", "name": "Never deny again (allow always)" },
                             { "optionId": "no", "name": "No" }
                         ]));
    assert_eq!(PermissionDecision::Deny.option_id(&tricky).as_deref(),
               Some("no"));

    let no_refusal = options(json!([
                                 { "optionId": "grant", "name": "Never deny again (allow always)" },
                                 { "optionId": "ok", "name": "Fine" }
                             ]));
    assert_eq!(PermissionDecision::Deny.option_id(&no_refusal), None);
    assert_eq!(PermissionDecision::Deny.answer(&no_refusal),
               Some(PermissionOutcome::Cancelled),
               "refused without choosing one of the agent's options");
    assert_eq!(PermissionDecision::Allow.answer(&no_refusal), None);
}

/// An option is not a refusal when either its id or its name reads as
/// allowing, whatever the other says: id `allow_always` named "No" allows,
/// so Deny does not pick it and answers `cancelled` (review of #573).
#[test]
fn an_option_that_also_reads_as_allow_is_not_a_refusal() {
    let mixed = options(json!([
                            { "optionId": "allow_always", "name": "No" },
                            { "optionId": "deny", "name": "Yes" }
                        ]));
    assert_eq!(PermissionDecision::Deny.option_id(&mixed), None);
    assert_eq!(PermissionDecision::Deny.answer(&mixed),
               Some(PermissionOutcome::Cancelled));

    let plain = options(json!([
                            { "optionId": "allow_always", "name": "Always" },
                            { "optionId": "reject", "name": "No" }
                        ]));
    assert_eq!(PermissionDecision::Deny.option_id(&plain).as_deref(),
               Some("reject"));
}

/// One option that does not parse is dropped; the others are still offered.
#[test]
fn an_option_that_does_not_parse_is_dropped_alone() {
    let params = json!({ "toolCall": { "toolCallId": "tc" },
                         "options": [
                             { "optionId": "once", "name": "Allow", "kind": "allow_once" },
                             { "name": 5 },
                             { "optionId": "no", "name": "Reject", "kind": "reject_once" }
                         ] });

    let request = PermissionRequest::from_params(json!(1), &params);

    let ids: Vec<&str> = request.options
                                .iter()
                                .map(|option| option.option_id.as_str())
                                .collect();
    assert_eq!(ids, ["once", "no"]);
}

#[test]
fn choosing_an_option_answers_with_it() {
    assert_eq!(PermissionDecision::Choose(0).option_id(&exit_plan_mode())
                                            .as_deref(),
               Some("acceptEdits"));
    assert_eq!(PermissionDecision::Choose(9).option_id(&exit_plan_mode()),
               None);
}

/// The spec's `session/request_permission` example, with the
/// `ToolCallUpdate` fields a real adapter fills in
/// (<https://agentclientprotocol.com/protocol/tool-calls>).
#[test]
fn a_request_reads_its_tool_calls_kind_and_raw_input() {
    let params = json!({
        "sessionId": "sess_abc123def456",
        "toolCall": {
            "toolCallId": "call_001",
            "title": "Run the tests",
            "kind": "execute",
            "rawInput": { "command": "cargo test" }
        },
        "options": [
            { "optionId": "allow-once", "name": "Allow once", "kind": "allow_once" },
            { "optionId": "reject-once", "name": "Reject", "kind": "reject_once" }
        ]
    });

    let request = PermissionRequest::from_params(json!(5), &params);

    assert_eq!(request.tool_call_id, "call_001");
    assert_eq!(request.tool_call_title.as_deref(), Some("Run the tests"));
    assert_eq!(request.tool_kind.as_deref(), Some("execute"));
    assert_eq!(request.raw_input, Some(json!({ "command": "cargo test" })));
    assert_eq!(request.options.len(), 2);
}

#[test]
fn a_request_without_the_optional_fields_still_reads() {
    let request = PermissionRequest::from_params(json!(1),
                                                 &json!({ "toolCallId": "flat", "options": "bad" }));

    assert_eq!(request.tool_call_id, "flat");
    assert_eq!((request.tool_kind, request.raw_input), (None, None));
    assert_eq!(request.options, Vec::<PermissionOption>::new());
}
