//! The response's hold control and the strip above the composer.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::TestAppContext;

use super::{Fixture, fixture};
use crate::agent_processes::SamplingClaim;
use crate::workspace_window::mcp_panel::state::ProbeClaim;

/// The response's control holds, the strip appears and releases.
#[gpui_kit::test]
fn the_response_control_holds_and_the_strip_releases(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    assert!(!fixture.shown("panel-hold-strip"));

    fixture.click("panel-hold-response-1");
    assert!(fixture.held());
    assert!(fixture.shown("panel-hold-strip"));

    fixture.click("panel-hold-release");
    assert!(!fixture.held());
    assert!(!fixture.shown("panel-hold-strip"));
    assert!(fixture.composer_focused(),
            "the focused button went with the strip");

    fixture.click("panel-hold-response-1");
    fixture.click("panel-hold-response-1");
    assert!(!fixture.held(), "the response's control releases too");
}

/// "Keyboard": both controls are tab stops, and Enter and Space press them.
#[gpui_kit::test]
fn both_controls_work_from_the_keyboard(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    for key in ["enter", "space"] {
        assert!(fixture.press_back_from_composer(key, true),
                "{key} on the response's control holds");
        assert!(fixture.press_back_from_composer(key, false),
                "{key} on the strip's Release releases");
    }
}

/// Keeps the poll's own background reads from landing while the result is
/// held: the `ps` sample, the agent's MCP probe and its folder's diff stats.
/// Each runs on a real thread and redraws once when it lands, whichever tick
/// that is, so a test counting redraws has to hold their claims.
fn hold_background_reads(fixture: &mut Fixture) -> impl Sized + use<> {
    let agent = fixture.agent;
    fixture.update(|view, _| {
               // The first frame has asked for the stats already, and a
               // forgotten claim can no longer record.
               view.diff_stats.forget(&agent);
               (SamplingClaim::claim(&view.process_sampling).expect("no tick has sampled yet"),
                ProbeClaim::claim(&view.mcp_in_flight, &view.mcp_results, agent)
                    .expect("no tick has probed yet"),
                view.diff_stats
                    .claim_refresh(agent, crate::diff_stats::MAX_AGE)
                    .expect("just forgotten"))
           })
}

/// A message arrives on the MCP server's thread, with nothing to notify from:
/// the poll has to redraw the strip counting it, and only once.
#[gpui_kit::test]
fn the_poll_redraws_the_strip_for_a_message_that_arrives(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.window
           .update(|_, cx| cx.set_global(crate::menu_bar::MenuBarState::default()));
    let _reads = hold_background_reads(&mut fixture);
    fixture.hold();
    let redraws = Rc::new(Cell::new(0));
    let counted = Rc::clone(&redraws);
    let view = fixture.view.clone();
    let _observing =
        fixture.window
               .update(|_, cx| cx.observe(&view, move |_, _| counted.set(counted.get() + 1)));
    let tick = |fixture: &mut Fixture| {
        redraws.set(0);
        fixture.window
               .executor()
               .advance_clock(crate::consts::REPAINT_POLL_INTERVAL);
        fixture.window.run_until_parked();
        redraws.get()
    };
    // What the hold itself and opening the window left to draw.
    for _ in 0..3 {
        tick(&mut fixture);
    }
    assert_eq!(tick(&mut fixture), 0, "nothing changed, so nothing redraws");

    fixture.receive("during the hold");

    assert_eq!(tick(&mut fixture), 1);
    assert_eq!(tick(&mut fixture), 0, "once");
}

/// What the poll asks: whether the count waiting on holds has changed.
#[gpui_kit::test]
fn only_a_message_to_a_held_agent_changes_the_waiting_count(cx: &mut TestAppContext) {
    let mut fixture = fixture(cx);
    fixture.receive("before the hold");
    assert!(!fixture.update(|view, _| view.held_messages_changed()));
    fixture.hold();
    assert!(fixture.update(|view, _| view.held_messages_changed()));
    fixture.receive("during it");
    assert!(fixture.update(|view, _| view.held_messages_changed()));
    assert!(!fixture.update(|view, _| view.held_messages_changed()));
}

#[test]
fn the_hold_texts_resolve() {
    use knot_core::l10n::{t, t_count};
    for key in ["panel.hold_agent",
                "panel.release_agent",
                "panel.hold_strip",
                "panel.hold_restart_due"]
    {
        assert_ne!(t(key), key, "{key} must resolve");
    }
    for count in [1, 3] {
        let text = t_count("panel.hold_waiting", count, &[]);
        assert!(text.contains(&count.to_string()), "{text}");
    }
}
