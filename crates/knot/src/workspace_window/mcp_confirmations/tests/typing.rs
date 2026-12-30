//! The dialog can open while the user is typing (#707): Space and Return
//! don't answer it until the keyboard has been quiet for the delay. Escape
//! and the mouse aren't affected.

use std::time::Duration;

use gpui_kit::component::WindowExt;
use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext};
use tokio::sync::oneshot::error::TryRecvError;

use super::{Fixture, allow_bounds, click, dialog_open, press, queue_another, queued, shown, wait};
use crate::consts::MCP_CONFIRM_ALLOW_DELAY;

/// Between two keys of someone typing: shorter than the delay.
const TYPING: Duration = Duration::from_millis(100);

/// One key-down of `key`, held down when `is_held`: an auto-repeat.
fn key_down(fixture: &mut Fixture, key: &'static str, is_held: bool) {
    fixture.window
           .simulate_event(KeyDownEvent { keystroke: Keystroke::parse(key).expect("a key"),
                                          is_held,
                                          prefer_character_input: false });
}

fn key_up(fixture: &mut Fixture, key: &'static str) {
    fixture.window
           .simulate_event(KeyUpEvent { keystroke: Keystroke::parse(key).expect("a key"), });
    fixture.window.run_until_parked();
}

/// "Including when typing goes on past the first half second", then "after a
/// pause".
#[gpui_kit::test]
fn typing_does_not_answer_until_it_pauses(cx: &mut TestAppContext) {
    for key in ["space", "enter"] {
        let (mut fixture, _queue, mut answered) = queued(cx);
        assert!(shown(&mut fixture));

        let mut typed = Duration::ZERO;
        while typed < MCP_CONFIRM_ALLOW_DELAY * 3 {
            for key in ["a", key] {
                press(&mut fixture, key);
                assert_eq!(answered.try_recv(),
                           Err(TryRecvError::Empty),
                           "{key} after {typed:?}");
                wait(&mut fixture, TYPING);
                typed += TYPING;
            }
        }
        assert!(dialog_open(&mut fixture));

        wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY);
        press(&mut fixture, key);
        assert_eq!(answered.try_recv(), Ok(false), "{key} after a pause");
        fixture.window.update(|window, _| window.remove_window());
        fixture.window.run_until_parked();
    }
}

/// A key already down when the dialog opens repeats into it. The first repeat
/// can come after the delay, and releasing the key must not answer.
#[gpui_kit::test]
fn a_key_held_since_before_the_dialog_does_not_answer(cx: &mut TestAppContext) {
    for key in ["space", "enter"] {
        let (mut fixture, _queue, mut answered) = queued(cx);
        assert!(shown(&mut fixture));
        wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);

        for _ in 0..3 {
            key_down(&mut fixture, key, true);
            wait(&mut fixture, Duration::from_millis(30));
        }
        key_up(&mut fixture, key);

        assert_eq!(answered.try_recv(), Err(TryRecvError::Empty), "{key}");
        fixture.window.update(|window, _| window.remove_window());
        fixture.window.run_until_parked();
    }
}

/// Each request waits for its own pause, so one key press can't deny those
/// queued behind it.
#[gpui_kit::test]
fn a_key_that_denies_one_request_leaves_the_next(cx: &mut TestAppContext) {
    let (mut fixture, queue, mut first) = queued(cx);
    let mut second = queue_another(&fixture, &queue);
    assert!(shown(&mut fixture));
    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY);

    for _ in 0..8 {
        press(&mut fixture, "space");
        wait(&mut fixture, TYPING);
    }

    assert_eq!(first.try_recv(), Ok(false));
    assert!(dialog_open(&mut fixture), "the second has its own dialog");
    assert_eq!(second.try_recv(), Err(TryRecvError::Empty));
}

/// Typing holds back Space and Return only.
#[gpui_kit::test]
fn escape_and_clicking_deny_work_while_typing(cx: &mut TestAppContext) {
    for escape in [true, false] {
        let (mut fixture, _queue, mut answered) = queued(cx);
        assert!(shown(&mut fixture));
        press(&mut fixture, "a");
        if escape {
            press(&mut fixture, "escape");
            fixture.window.run_until_parked();
        }
        else {
            let deny = fixture.window
                              .debug_bounds("mcp-confirm-deny")
                              .expect("Deny is drawn")
                              .center();
            click(&mut fixture, deny);
        }
        assert_eq!(answered.try_recv(), Ok(false), "escape: {escape}");
        fixture.window.update(|window, _| window.remove_window());
        fixture.window.run_until_parked();
    }
}

/// Typing neither brings Allow forward nor holds it back.
#[gpui_kit::test]
fn typing_does_not_move_allows_delay(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    let allow = allow_bounds(&mut fixture).expect("Allow is drawn").center();

    for _ in 0..4 {
        press(&mut fixture, "space");
        wait(&mut fixture, TYPING);
    }
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));

    press(&mut fixture, "space");
    wait(&mut fixture, TYPING);
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Ok(true));
}

/// The dialog's hold on Space and Return ends with it, and another dialog
/// over it takes them as usual.
#[gpui_kit::test]
fn other_dialogs_take_keys_at_once(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    fixture.window.update(|window, cx| {
                      window.open_alert_dialog(cx, |alert, _, _| alert.title("Another"));
                  });
    fixture.window.run_until_parked();
    let top = fixture.window.update(WindowExt::active_dialog);

    press(&mut fixture, "enter");
    fixture.window.run_until_parked();

    assert_ne!(fixture.window.update(WindowExt::active_dialog),
               top,
               "Return closed the other dialog");
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
    assert!(dialog_open(&mut fixture));
}
