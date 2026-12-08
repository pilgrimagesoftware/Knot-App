//! The working turn's elapsed time and estimated tokens (#35).

use std::time::{Duration, SystemTime};

use knot_acp::{SessionEvent, SessionUpdate};

use super::*;

fn streamed(state: &mut PanelState, text: &str) {
    state.apply(SessionEvent::Update(SessionUpdate::TextDelta { text: text.to_owned(),
                                                                meta: None, }));
}

#[test]
fn a_running_turn_reports_its_time_and_what_it_has_written() {
    let mut state = PanelState::new();
    state.push_user_message("go".to_string());
    let started = state.turn_started_at.expect("the prompt starts the turn");
    streamed(&mut state, &"x".repeat(4_000));
    streamed(&mut state, &"y".repeat(801));

    let progress = state.turn_progress(started + Duration::from_secs(42))
                        .expect("a turn is running");

    assert_eq!(progress.elapsed, Duration::from_secs(42));
    assert_eq!(progress.approx_tokens, 1_201,
               "4,801 characters, rounded up");
}

/// A new turn starts counting afresh; no turn, no progress.
#[test]
fn the_count_is_per_turn_and_ends_with_it() {
    let mut state = PanelState::new();
    assert_eq!(state.turn_progress(SystemTime::now()), None);

    state.push_user_message("first".to_string());
    streamed(&mut state, &"x".repeat(400));
    state.apply(SessionEvent::Update(SessionUpdate::TurnEnd { stop_reason: knot_acp::StopReason::EndTurn, }));
    assert_eq!(state.turn_progress(SystemTime::now()),
               None,
               "the turn has ended");

    state.push_user_message("second".to_string());
    let started = state.turn_started_at.expect("a new turn");
    assert_eq!(state.turn_progress(started)
                    .map(|progress| progress.approx_tokens),
               Some(0),
               "the last turn's text is not this one's");
}

#[test]
fn the_label_reads_like_the_cli() {
    let at = |seconds, tokens| {
        TurnProgress { elapsed:       Duration::from_secs(seconds),
                       approx_tokens: tokens, }.label()
    };

    assert_eq!(at(42, 0), "42s", "nothing written yet: just the time");
    let label = at(185, 1_201);
    assert!(label.contains("3m 5s") && label.contains("1.2k") && !label.contains("%{"),
            "{label}");
    assert!(at(3_725, 34_567).contains("1h 2m"));
    assert!(at(3_725, 34_567).contains("34k"));
    assert!(at(9, 950).contains("950"));
}

/// No zero-padding, and a zero minor unit is left out (#396).
#[test]
fn the_time_drops_padding_and_zero_units() {
    let cases = [(0, "0s"),
                 (59, "59s"),
                 (60, "1m"),
                 (65, "1m 5s"),
                 (239, "3m 59s"),
                 (240, "4m"),
                 (241, "4m 1s"),
                 (3_599, "59m 59s"),
                 (3_600, "1h"),
                 (3_659, "1h"),
                 (3_725, "1h 2m"),
                 (36_000, "10h")];
    for (seconds, expected) in cases {
        assert_eq!(format_elapsed(Duration::from_secs(seconds)),
                   expected,
                   "{seconds}s");
    }
}

fn tool_call_starts(state: &mut PanelState, id: &str, input: serde_json::Value) {
    state.apply(SessionEvent::Update(SessionUpdate::ToolCallStart { tool_call_id: id.to_owned(),
                                                                    kind:
                                                                        "execute".to_owned(),
                                                                    title:        "Run".to_owned(),
                                                                    status:
                                                                        "in_progress".to_owned(),
                                                                    content:      Vec::new(),
                                                                    raw_input:    Some(input),
                                                                    meta:         None, }));
}

/// The output so far, as a `tool_call_update` carries it: the whole of it,
/// not what is new since the last update.
fn tool_output_so_far(state: &mut PanelState, id: &str, output: &str) {
    state.apply(SessionEvent::Update(SessionUpdate::ToolCallUpdate { tool_call_id: id.to_owned(),
                                                                     status:       None,
                                                                     title:        None,
                                                                     content:      vec![knot_acp::ToolCallContent::Text(output.to_owned())],
                                                                     raw_input:    None,
                                                                     meta:         None, }));
}

fn usage(state: &mut PanelState, used: u64) {
    state.apply(SessionEvent::Update(SessionUpdate::Usage { used,
                                                            size: 200_000 }));
}

fn tokens_now(state: &PanelState) -> usize {
    state.turn_progress(SystemTime::now())
         .expect("a turn is running")
         .approx_tokens
}

/// #531: a turn that ran a long command and wrote one line read "~60
/// tokens", because only the agent's prose was counted.
#[test]
fn a_tool_calls_input_and_streamed_output_count() {
    let mut state = PanelState::new();
    state.push_user_message("build it".to_string());
    streamed(&mut state, &"x".repeat(40));
    let input = serde_json::json!({ "command": "make" });
    let input_chars = input.to_string().len();
    tool_call_starts(&mut state, "t1", input);

    let mut output = String::new();
    for _ in 0..3 {
        output.push_str(&"o".repeat(4_000));
        tool_output_so_far(&mut state, "t1", &output);
    }

    assert_eq!(tokens_now(&state),
               (40 + input_chars + 12_000).div_ceil(4),
               "the prose, the input, and the output once - each update \
                replaces the last, so its first lines are not counted three times");
}

#[test]
fn a_subagents_text_counts_too() {
    let mut state = PanelState::new();
    state.push_user_message("delegate".to_string());
    state.apply(SessionEvent::Update(SessionUpdate::TextDelta {
        text: "s".repeat(400),
        meta: Some(serde_json::json!({ "claudeCode": { "parentToolUseId": "task-1" } })),
    }));

    assert_eq!(tokens_now(&state), 100);
}

/// The agent's own usage readings cover what never reaches the panel as
/// text (thinking, a file the tool read but did not echo).
#[test]
fn the_contexts_measured_growth_wins_when_larger() {
    let mut state = PanelState::new();
    usage(&mut state, 50_000);
    state.push_user_message("go".to_string());
    streamed(&mut state, &"x".repeat(400));
    usage(&mut state, 58_000);

    assert_eq!(tokens_now(&state),
               8_000,
               "grown from the 50,000 in use when the turn began");

    // A compaction shrinks the context: a new baseline, not a negative.
    usage(&mut state, 20_000);
    usage(&mut state, 21_500);
    assert_eq!(tokens_now(&state), 9_500);
}

#[test]
fn the_estimate_wins_when_the_agent_reports_no_growth() {
    let mut state = PanelState::new();
    usage(&mut state, 50_000);
    state.push_user_message("go".to_string());
    streamed(&mut state, &"x".repeat(4_000));
    usage(&mut state, 50_100);

    assert_eq!(tokens_now(&state), 1_000);
}

/// A replayed conversation is no turn's work.
#[test]
fn nothing_counts_between_turns() {
    let mut state = PanelState::new();
    usage(&mut state, 10_000);
    tool_call_starts(&mut state, "old", serde_json::json!({ "command": "ls" }));
    streamed(&mut state, &"x".repeat(4_000));
    usage(&mut state, 90_000);

    state.push_user_message("go".to_string());
    assert_eq!(tokens_now(&state), 0);
}

/// The running total, kept by recounting only what each update carried,
/// equals measuring every card whole after each step (the security review's
/// LOW 5: counting each update's whole card was quadratic for streamed
/// output). Covers a start with input, streamed output replacing itself,
/// input arriving late, an appended result and an appended diff - with and
/// without input, where a diff counts only without.
#[test]
fn the_running_count_matches_measuring_every_card_whole() {
    fn whole(state: &PanelState) -> usize {
        state.messages
             .iter()
             .filter_map(|message| match message {
                 crate::panel_state::PanelMessage::ToolCall(card) => Some(tool_call_chars(card)),
                 _ => None,
             })
             .sum()
    }
    fn check(state: &PanelState, step: &str) {
        assert_eq!(state.turn_tally.tool_total, whole(state), "after {step}");
    }

    let mut state = PanelState::new();
    state.push_user_message("go".to_string());

    tool_call_starts(&mut state,
                     "a",
                     serde_json::json!({ "command": "make test", "note": "é" }));
    check(&state, "a start with input");
    for output in ["line 1", "line 1\nline 2", "line 1\nline 2\nline 3 ✓"] {
        tool_output_so_far(&mut state, "a", output);
        check(&state, "output replacing itself");
    }

    state.apply(SessionEvent::Update(SessionUpdate::ToolCallStart { tool_call_id: "b".to_owned(),
                                                                    kind:         "edit".to_owned(),
                                                                    title:        "Edit".to_owned(),
                                                                    status:
                                                                        "pending".to_owned(),
                                                                    content:      Vec::new(),
                                                                    raw_input:    None,
                                                                    meta:         None, }));
    state.apply(SessionEvent::Update(SessionUpdate::Diff { path: "src/lib.rs".to_owned(),
                                                           diff: "fn new() {}".to_owned(), }));
    check(&state, "a diff on a call with no input");
    state.apply(SessionEvent::Update(SessionUpdate::ToolCallUpdate {
                    tool_call_id: "b".to_owned(),
                    status:       None,
                    title:        None,
                    content:      Vec::new(),
                    raw_input:    Some(serde_json::json!({ "path": "src/lib.rs" })),
                    meta:         None,
                }));
    check(&state, "input arriving after a diff");
    state.apply(SessionEvent::Update(SessionUpdate::ToolCallResult {
                    tool_call_id: "a".to_owned(),
                    output:       serde_json::json!({ "exit": 0 }),
                }));
    check(&state, "an appended result");
    assert!(state.turn_tally.tool_total > 0);
}
