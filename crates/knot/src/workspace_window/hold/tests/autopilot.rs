//! Autopilot's replies and a hold: its own are dropped, the user's is sent.

use gpui_kit::TestAppContext;
use knot_mcp_tools::AutopilotEffect;

use super::{Fixture, fixture};
use crate::panel_state::PanelMessage;
use crate::workspace_window::prompt_queue::PromptOrigin;

fn says_it_did_not_reply(fixture: &Fixture) -> bool {
    let notice = PanelMessage::Notice(knot_core::l10n::t("autopilot.notice.held"));
    fixture.state.lock().messages.contains(&notice)
}

/// "A reply lands during a hold": not sent, then or after the release.
#[gpui_kit::test]
fn autopilot_does_not_answer_for_a_held_agent(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let agent = fixture.agent;
    fixture.hold();

    fixture.update(|view, cx| {
               view.apply_autopilot_effect(agent, AutopilotEffect::InjectText("go on".into()), cx);
           });
    fixture.release();
    fixture.end_turn();

    assert_eq!(fixture.delivered(), [""; 0]);
    assert_eq!(fixture.state.lock().messages.last(),
               Some(&PanelMessage::Notice(knot_core::l10n::t("autopilot.notice.held"))));
}

/// A reply already queued behind the turn is withdrawn by the hold, and the
/// user's own prompt beside it stays.
#[gpui_kit::test]
fn a_queued_reply_is_withdrawn(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.state.lock().turn_active = true;
    fixture.send("go on", PromptOrigin::Autopilot);
    fixture.send("my answer", PromptOrigin::User);

    fixture.hold();

    assert_eq!(fixture.queued(), [PromptOrigin::User]);
    assert!(says_it_did_not_reply(&fixture));
    assert!(fixture.end_turn());
    assert_eq!(fixture.delivered(), ["my answer"]);
}

/// A hold with nothing to withdraw says nothing about Autopilot.
#[gpui_kit::test]
fn a_hold_with_no_reply_queued_adds_no_notice(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    assert!(!says_it_did_not_reply(&fixture));
}

/// "The user continues from the dialog".
#[gpui_kit::test]
fn the_users_go_ahead_releases_and_is_sent(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    let agent = fixture.agent;
    fixture.hold();

    fixture.update(|view, _| view.continue_from_autopilot(agent));

    assert!(!fixture.held());
    assert_eq!(fixture.delivered(), ["yes, continue"]);
    assert!(!says_it_did_not_reply(&fixture));
}
