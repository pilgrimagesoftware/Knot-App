//! The confirmation dialog resolves the request it shows (`mcp-auth` task
//! 5.2): only a click on Allow answers yes; Enter, Escape and dismissing
//! answer no; and the window leaves another workspace's requests queued.
//! `typing` has the keys that must not answer.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::TestAppContext;
use gpui_kit::component::WindowExt;
use knot_mcp_tools::{ConfirmationQueue, ConfirmationRequest, PendingConfirmation};
use tokio::sync::oneshot;
use tokio::sync::oneshot::error::TryRecvError;
use uuid::Uuid;

use crate::consts::MCP_CONFIRM_ALLOW_DELAY;
use crate::workspace_window::WorkspaceWindow;
use crate::workspace_window::shortcuts_tests::{Fixture, window_with_agents};

mod notify;
mod typing;

fn request(requester: Uuid) -> ConfirmationRequest {
    ConfirmationRequest { requester,
                          requester_name: "Builder".to_owned(),
                          command: Some("make test".to_owned()),
                          folder: PathBuf::from("/tmp/project"),
                          distant_worktree: false }
}

/// A window over one agent with `queue` installed, and a request from that
/// agent queued on it.
///
/// Motion is reduced so the dialog is drawn where it rests from its first
/// frame (#546). Its entrance animation runs on the test clock, but a test
/// window only redraws when something dirties it: once the clock had moved
/// on, `debug_bounds` still reported the entrance's first frame, the mouse
/// down redrew the dialog further along its slide, and the mouse up landed
/// beside Allow. Nothing here is about the animation.
fn queued(cx: &mut TestAppContext) -> (Fixture, ConfirmationQueue, oneshot::Receiver<bool>) {
    let fixture = window_with_agents(1, cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let queue = ConfirmationQueue::default();
    cx.update(|cx| cx.set_global(crate::app_support::Confirmations(Arc::clone(&queue))));
    let (pending, answered) = PendingConfirmation::new(request(fixture.agents[0]));
    queue.lock().push(pending);
    (fixture, queue, answered)
}

fn shown(fixture: &mut Fixture) -> bool {
    fixture.view.update(&mut fixture.window, |view, cx| {
                    view.show_mcp_confirmations(cx)
                });
    fixture.window.run_until_parked();
    fixture.window
           .update(|window, cx| window.has_active_dialog(cx))
}

/// Where Allow is drawn now. The window is redrawn first, so the bounds come
/// from a frame laid out at the current clock rather than from whichever
/// frame last happened to be dirtied.
fn allow_bounds(fixture: &mut Fixture) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    fixture.window.update(|window, _| window.refresh());
    fixture.window.run_until_parked();
    fixture.window.debug_bounds("mcp-confirm-allow")
}

/// Queues one more request behind those already waiting.
fn queue_another(fixture: &Fixture, queue: &ConfirmationQueue) -> oneshot::Receiver<bool> {
    let (pending, answered) = PendingConfirmation::new(request(fixture.agents[0]));
    queue.lock().push(pending);
    answered
}

/// Moves the clock on in frames, with the window's own repaint poll running,
/// so animations play and the next request is picked up as in the app.
fn wait(fixture: &mut Fixture, time: Duration) {
    let frame = Duration::from_millis(10);
    let mut waited = Duration::ZERO;
    while waited < time {
        fixture.window.executor().advance_clock(frame);
        waited += frame;
        fixture.window.update(|window, _| window.refresh());
        fixture.window.run_until_parked();
    }
}

fn dialog_open(fixture: &mut Fixture) -> bool {
    fixture.window.update(WindowExt::has_active_dialog)
}

fn click(fixture: &mut Fixture, at: gpui_kit::Point<gpui_kit::Pixels>) {
    fixture.window
           .simulate_click(at, gpui_kit::Modifiers::none());
    fixture.window.run_until_parked();
}

/// Presses and releases `key`: a focused button answers on the release, which
/// `simulate_keystrokes` never sends.
fn press(fixture: &mut Fixture, key: &'static str) {
    fixture.window.simulate_keystrokes(key);
    fixture.window.simulate_event(gpui_kit::KeyUpEvent {
        keystroke: gpui_kit::Keystroke::parse(key).expect("a key"),
    });
}

/// Review of #522: Enter denies, never allows.
#[gpui_kit::test]
fn enter_denies(cx: &mut TestAppContext) {
    let (mut fixture, queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture), "the dialog opens");
    assert!(queue.lock().is_empty(),
            "the window claimed its agent's request");

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY);
    press(&mut fixture, "enter");
    fixture.window.run_until_parked();

    assert_eq!(answered.try_recv(), Ok(false));
}

/// Tab then Enter is what someone types to pick a lookup entry and send, so
/// no way of moving the focus may reach Allow either.
#[gpui_kit::test]
fn no_keystrokes_allow(cx: &mut TestAppContext) {
    for keys in [["tab", "enter"],
                 ["tab", "space"],
                 ["shift-tab", "enter"],
                 ["shift-tab", "space"],
                 ["right", "enter"],
                 ["down", "space"]]
    {
        let (mut fixture, _queue, mut answered) = queued(cx);
        assert!(shown(&mut fixture), "the dialog opens");

        for key in keys {
            wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY);
            press(&mut fixture, key);
            fixture.window.run_until_parked();
        }

        assert_eq!(answered.try_recv(), Ok(false), "{keys:?}");
        fixture.window.update(|window, _| window.remove_window());
        fixture.window.run_until_parked();
    }
}

#[gpui_kit::test]
fn only_a_click_on_allow_answers_yes(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    // Time passes before the user clicks, as it did on a loaded CI runner
    // (#546): the expiry watch ticks and the window's repaint poll runs.
    // Driven here rather than left to the runner, so the click is tested
    // against the dialog as it is after that time, every run.
    fixture.window
           .executor()
           .advance_clock(crate::consts::MCP_CONFIRM_EXPIRY_POLL_INTERVAL * 2);
    fixture.window.run_until_parked();
    let allow = allow_bounds(&mut fixture).expect("the Allow button is drawn");

    fixture.window
           .simulate_click(allow.center(), gpui_kit::Modifiers::none());
    fixture.window.run_until_parked();

    assert_eq!(answered.try_recv(), Ok(true));
    assert!(!fixture.window
                    .update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui_kit::test]
fn dismissing_answers_no(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));

    fixture.window.simulate_keystrokes("escape");
    fixture.window.run_until_parked();

    assert!(!fixture.window
                    .update(|window, cx| window.has_active_dialog(cx)));
    assert_ne!(answered.try_recv(), Ok(true), "a dismissal is never a yes");
}

#[gpui_kit::test]
fn another_workspaces_request_stays_queued(cx: &mut TestAppContext) {
    let mut fixture = window_with_agents(1, cx);
    let queue = ConfirmationQueue::default();
    cx.update(|cx| cx.set_global(crate::app_support::Confirmations(Arc::clone(&queue))));
    let elsewhere = fixture.view.update(&mut fixture.window, |view, _| {
                                    let mut store = view.store.lock();
                                    let space = crate::tests::workspace("Elsewhere");
                                    let workspace_id = space.id;
                                    store.add_workspace(space);
                                    store.create("/tmp/elsewhere",
                                            knot_agents::CreateOptions { workspace_id:
                                                                             Some(workspace_id),
                                                                         ..Default::default() })
                                });
    let (pending, _answered) = PendingConfirmation::new(request(elsewhere));
    queue.lock().push(pending);

    assert!(!shown(&mut fixture));
    assert_eq!(queue.lock().len(),
               1,
               "left for the window that owns the agent");
}

#[test]
fn the_body_names_the_agent_the_command_and_the_folder() {
    let mut request = request(Uuid::new_v4());
    let body = super::body(&request);
    for part in ["Builder", "make test", "/tmp/project"] {
        assert!(body.contains(part), "{part} missing: {body}");
    }
    assert!(!body.contains("mcp_confirm."), "the keys resolve: {body}");

    request.command = None;
    request.distant_worktree = true;
    let body = super::body(&request);
    assert!(body.contains("Builder") && body.contains("/tmp/project"),
            "{body}");
    assert!(!body.contains("mcp_confirm."), "{body}");
}

/// Security review of #516: a command cannot hide part of itself from the
/// person approving it - control and format characters are written out.
#[test]
fn control_and_format_characters_are_shown_not_obeyed() {
    let mut request = request(Uuid::new_v4());
    request.command = Some("echo safe\r\x1b[2Krm -rf ~\u{202e}txt.sh\u{7f}".to_owned());
    request.folder = PathBuf::from("/tmp/pro\u{200b}ject\u{0}");
    request.requester_name = "Build\u{2066}er".to_owned();

    let body = super::body(&request);

    for hidden in ['\r', '\u{1b}', '\u{202e}', '\u{7f}', '\u{200b}', '\u{0}', '\u{2066}'] {
        assert!(!body.contains(hidden),
                "{hidden:?} reached the dialog: {body:?}");
    }
    for shown in ["\\u{d}",
                  "\\u{1b}",
                  "\\u{202e}",
                  "\\u{7f}",
                  "\\u{200b}",
                  "\\u{0}",
                  "\\u{2066}"]
    {
        assert!(body.contains(shown), "{shown} missing: {body}");
    }
    assert!(body.contains("rm -rf ~"),
            "the visible text is kept: {body}");
    // The template's own line breaks are the dialog's, not the command's.
    assert_eq!(super::visible("make\ntest"), "make\\u{a}test");
}

/// A request whose call stopped waiting is dropped, not shown: Allow could
/// not reach anyone.
#[gpui_kit::test]
fn an_abandoned_request_is_never_shown(cx: &mut TestAppContext) {
    let (mut fixture, queue, answered) = queued(cx);
    drop(answered);

    assert!(!shown(&mut fixture));
    assert!(queue.lock().is_empty(), "nor kept for another window");
}

/// The call timed out while the dialog was open: it says the request
/// expired, and Allow no longer answers or closes it.
#[gpui_kit::test]
fn an_open_dialog_stops_offering_allow_once_its_call_gives_up(cx: &mut TestAppContext) {
    let (mut fixture, _queue, answered) = queued(cx);
    assert!(shown(&mut fixture));

    drop(answered);
    fixture.window
           .executor()
           .advance_clock(crate::consts::MCP_CONFIRM_EXPIRY_POLL_INTERVAL * 2);
    fixture.window.run_until_parked();
    let allow = allow_bounds(&mut fixture).expect("the Allow button is still drawn");
    fixture.window
           .simulate_click(allow.center(), gpui_kit::Modifiers::none());
    fixture.window.run_until_parked();

    assert!(fixture.window
                   .update(|window, cx| window.has_active_dialog(cx)),
            "a disabled Allow does nothing");
}

#[test]
fn the_expired_notice_resolves() {
    let notice = knot_core::l10n::t("mcp_confirm.expired");
    assert!(!notice.contains("mcp_confirm."), "{notice}");
}

/// A window shows one confirmation at a time, and a click answers only the
/// one on screen. The next can be allowed once it has been up for a moment.
fn one_click_answers_one(reduce_motion: bool, cx: &mut TestAppContext) {
    let (mut fixture, queue, mut first) = queued(cx);
    fixture.window
           .update(|_, cx| cx.set_reduce_motion(reduce_motion));
    let mut second = queue_another(&fixture, &queue);
    assert!(shown(&mut fixture));
    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);
    let allow = allow_bounds(&mut fixture).expect("Allow is drawn");
    let point = gpui_kit::point(allow.center().x, allow.top() + allow.size.height / 4.);

    for _ in 0..8 {
        click(&mut fixture, point);
        wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY / 10);
    }

    assert_eq!(first.try_recv(), Ok(true));
    assert_eq!(second.try_recv(), Err(TryRecvError::Empty));

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);
    assert!(dialog_open(&mut fixture), "the second has its own dialog");
    click(&mut fixture, point);
    assert_eq!(second.try_recv(), Ok(true));
}

#[gpui_kit::test]
fn a_click_answers_one_confirmation(cx: &mut TestAppContext) {
    one_click_answers_one(false, cx);
}

#[gpui_kit::test]
fn a_click_answers_one_confirmation_with_reduced_motion(cx: &mut TestAppContext) {
    one_click_answers_one(true, cx);
}

/// Allow waits, from the first frame; Deny does not.
#[gpui_kit::test]
fn allow_starts_after_its_delay(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    let allow = allow_bounds(&mut fixture).expect("Allow is drawn").center();

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY / 10 * 9);
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY / 10);
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Ok(true));
}

/// Nothing but the delay redraws an idle window, so Allow has to ask for the
/// frame that enables it.
#[gpui_kit::test]
fn allow_is_enabled_without_other_redraws(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    let allow = fixture.window
                       .debug_bounds("mcp-confirm-allow")
                       .expect("Allow is drawn")
                       .center();

    fixture.window
           .executor()
           .advance_clock(MCP_CONFIRM_ALLOW_DELAY);
    fixture.window.run_until_parked();
    click(&mut fixture, allow);

    assert_eq!(answered.try_recv(), Ok(true));
}

#[gpui_kit::test]
fn deny_works_at_once(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    let deny = fixture.window
                      .debug_bounds("mcp-confirm-deny")
                      .expect("Deny is drawn")
                      .center();

    click(&mut fixture, deny);

    assert_eq!(answered.try_recv(), Ok(false));
}

/// Another dialog over the confirmation starts the delay again when it goes.
#[gpui_kit::test]
fn allow_waits_again_after_another_dialog(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    assert!(shown(&mut fixture));
    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);
    let allow = allow_bounds(&mut fixture).expect("Allow is drawn").center();
    fixture.window.update(|window, cx| {
                      window.open_alert_dialog(cx, |alert, _, _| alert.title("Another"));
                  });
    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);
    fixture.window.update(WindowExt::close_dialog);
    fixture.window.run_until_parked();

    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Ok(true));
}

/// The delay runs only while the window is active.
#[gpui_kit::test]
fn allow_waits_for_the_window_to_be_active(cx: &mut TestAppContext) {
    let (mut fixture, _queue, mut answered) = queued(cx);
    fixture.window.deactivate_window();
    assert!(shown(&mut fixture));
    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY * 2);
    let allow = allow_bounds(&mut fixture).expect("Allow is drawn").center();

    fixture.window.update(|window, _| window.activate_window());
    fixture.window.run_until_parked();
    assert!(fixture.window.update(|window, _| window.is_window_active()));
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY);
    click(&mut fixture, allow);
    assert_eq!(answered.try_recv(), Ok(true));
}

/// However each dialog closes, the next request in line follows it; one that
/// expired while waiting is passed over.
#[gpui_kit::test]
fn confirmations_keep_their_order(cx: &mut TestAppContext) {
    let (mut fixture, queue, mut first) = queued(cx);
    let mut second = queue_another(&fixture, &queue);
    let expired = queue_another(&fixture, &queue);
    let mut last = queue_another(&fixture, &queue);
    let brief = Duration::from_millis(100);
    assert!(shown(&mut fixture));
    wait(&mut fixture, brief);
    assert_eq!(queue.lock().len(), 3, "the rest wait on the queue");

    press(&mut fixture, "escape");
    wait(&mut fixture, brief);
    assert_eq!(first.try_recv(), Ok(false));
    assert_eq!(second.try_recv(), Err(TryRecvError::Empty));
    assert_eq!(queue.lock().len(), 2);

    drop(expired);
    wait(&mut fixture, brief);
    assert_eq!(queue.lock().len(), 1, "the expired one is dropped");

    fixture.window.update(WindowExt::close_all_dialogs);
    wait(&mut fixture, brief);
    assert_eq!(second.try_recv(),
               Err(TryRecvError::Closed),
               "closed without an answer, which denies");
    assert_eq!(last.try_recv(), Err(TryRecvError::Empty));
    assert!(queue.lock().is_empty());

    wait(&mut fixture, MCP_CONFIRM_ALLOW_DELAY);
    press(&mut fixture, "enter");
    wait(&mut fixture, brief);
    assert_eq!(last.try_recv(), Ok(false));
    assert!(!dialog_open(&mut fixture));
}

/// A request a closing window can't show goes back to the head of the queue.
#[gpui_kit::test]
fn a_closed_window_leaves_requests_queued_in_order(cx: &mut TestAppContext) {
    let (mut fixture, queue, mut first) = queued(cx);
    let mut second = queue_another(&fixture, &queue);
    fixture.window.update(|window, _| window.remove_window());

    let view = fixture.view.clone();
    cx.update(|cx| view.update(cx, WorkspaceWindow::show_mcp_confirmations));
    cx.run_until_parked();

    assert_eq!(first.try_recv(), Err(TryRecvError::Empty));
    assert_eq!(second.try_recv(), Err(TryRecvError::Empty));
    let mut queue = queue.lock();
    assert_eq!(queue.len(), 2);
    queue.remove(0).answer(true);
    assert_eq!(first.try_recv(), Ok(true), "the first is still first");
}
