//! The response's hold control and the strip above the composer.

use gpui_kit::TestAppContext;

use super::fixture;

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

/// Messages arrive off the main thread; the strip's count follows them.
#[gpui_kit::test]
fn a_message_for_a_held_agent_repaints_once(cx: &mut TestAppContext) {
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
