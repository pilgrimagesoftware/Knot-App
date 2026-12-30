//! A task's fresh-context restart against a hold and the answer that ends it.

use gpui_kit::TestAppContext;
use uuid::Uuid;

use super::fixture;
use crate::workspace_window::prompt_queue::PromptOrigin;

/// The restart waits for the release, then happens.
#[gpui_kit::test]
fn a_fresh_context_restart_waits_for_the_release(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    fixture.store
           .lock()
           .request_fresh_context(fixture.agent, Uuid::new_v4());
    assert!(!fixture.restart_for_fresh_context());
    fixture.store
           .lock()
           .set_state(fixture.agent, knot_agents::AgentState::Error);
    assert!(!fixture.restart_for_fresh_context(), "in error too");

    fixture.release();
    assert!(fixture.restart_for_fresh_context());
}

/// "The user's answer is not cut off": the store still says Idle when the
/// next tick looks, and the answer may still be queued.
#[gpui_kit::test]
fn a_restart_does_not_cut_off_the_users_answer(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.hold();
    fixture.store
           .lock()
           .request_fresh_context(fixture.agent, Uuid::new_v4());
    fixture.send("my answer", PromptOrigin::User);
    assert!(!fixture.held());
    assert!(!fixture.restart_for_fresh_context(), "its turn is running");

    fixture.send("and another", PromptOrigin::User);
    fixture.state.lock().turn_active = false;
    assert!(!fixture.restart_for_fresh_context(), "one is still queued");

    assert!(fixture.end_turn());
    assert!(!fixture.end_turn());
    assert!(fixture.restart_for_fresh_context());
}

/// A prompt that failed, or whose session ended, is never sent, so it does
/// not hold the restart - and the task waiting on it - for good (#625).
#[gpui_kit::test]
fn an_answer_that_will_not_be_sent_does_not_block_the_restart(cx: &mut TestAppContext) {
    for ended in [false, true] {
        let mut fixture = fixture(cx);
        let agent = fixture.agent;
        fixture.state.lock().turn_active = true;
        fixture.send("my answer", PromptOrigin::User);
        fixture.store
               .lock()
               .request_fresh_context(agent, Uuid::new_v4());
        assert!(!fixture.restart_for_fresh_context());

        if ended {
            fixture.state.lock().ended =
                Some(knot_acp::SessionEndCause::ProcessExited { code: Some(0) });
        }
        else {
            fixture.state.lock().turn_active = false;
            fixture.update(|view, _| {
                       view.panel_prompt_queues.get_mut(&agent).unwrap()[0].failed = true;
                   });
        }

        assert!(fixture.restart_for_fresh_context(), "ended: {ended}");
        fixture.window.update(|window, _| window.remove_window());
        fixture.window.run_until_parked();
    }
}
