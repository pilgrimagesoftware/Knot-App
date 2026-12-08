//! The pin strip in a real workspace window (#526; `acp-panel-ui`, "Pinning
//! messages").
//!
//! The agent uses an agent type with no terminal process and no ACP adapter,
//! so nothing launches; its conversation is written straight into the
//! connected fake session's state, as the find bar's tests do.

use std::sync::Arc;

use gpui_kit::Entity;
use gpui_kit::Modifiers;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use parking_lot::Mutex;
use tempfile::TempDir;
use uuid::Uuid;

use crate::panel_session::PanelSessionSlot;
use crate::panel_state::PanelMessage;
use crate::panel_state::PanelState;
use crate::window_registry::WindowKey;
use crate::window_registry::WindowRegistry;
use crate::workspace_window::WorkspaceWindow;

const INERT_AGENT_TYPE: &str = "pin-strip-test-inert";

pub(in crate::workspace_window::panel) struct Fixture {
    pub(in crate::workspace_window::panel) window: VisualTestContext,
    pub(in crate::workspace_window::panel) view: Entity<WorkspaceWindow>,
    pub(in crate::workspace_window::panel) agent: Uuid,
    state: Arc<Mutex<PanelState>>,
    _settings: TempDir,
    _folder: TempDir,
    _runtime: tokio::runtime::Runtime,
}

/// A conversation long enough to scroll: `count` prompt/response pairs.
fn conversation(count: usize) -> Vec<PanelMessage> {
    (0..count).flat_map(|turn| {
                  [PanelMessage::User(format!("prompt {turn}")),
                   PanelMessage::Assistant(format!("response {turn}\n\nwith a second paragraph"))]
              })
              .collect()
}

/// A workspace window over one agent whose conversation is `messages`.
pub(in crate::workspace_window::panel) fn window_with(cx: &mut TestAppContext,
                                                      messages: Vec<PanelMessage>)
                                                      -> Fixture {
    let runtime = tokio::runtime::Runtime::new().expect("a tokio runtime");
    let slot = crate::workspace_window::panel::input::tests::ready_slot(&runtime);
    let state = match &*slot.lock() {
        PanelSessionSlot::Ready(handle) => handle.state(),
        _ => unreachable!("ready_slot is ready"),
    };
    state.lock().messages = messages;
    let folder = TempDir::new().expect("a temporary agent folder");
    let mut store = knot_agents::AgentStore::new();
    let space = crate::tests::workspace("Only");
    let workspace_id = space.id;
    store.add_workspace(space);
    let agent = store.create(folder.path().to_string_lossy().into_owned(),
                             knot_agents::CreateOptions { agent_type:
                                                              Some(INERT_AGENT_TYPE.into()),
                                                          workspace_id: Some(workspace_id),
                                                          ..Default::default() });
    let store = Arc::new(Mutex::new(store));
    let inbox = Arc::new(Mutex::new(knot_messaging::MessageStore::new()));
    let settings_dir = TempDir::new().expect("a temporary settings root");
    let settings = knot_core::Settings::with_store_root(settings_dir.path());
    let view = cx.update(|cx| {
                     gpui_kit::init(cx);
                     WindowRegistry::install(cx);
                     crate::settings_global::install(settings, cx);
                     WorkspaceWindow::open(store,
                                           inbox,
                                           workspace_id,
                                           crate::workspace_window::OpenRoute::Manager,
                                           cx);
                     WindowRegistry::workspace_view(WindowKey::Workspace(workspace_id), cx)
                         .expect("opening a workspace registers its view")
                 });
    let handle = cx.update(|cx| *cx.windows().first().expect("the workspace window"));
    let mut window = VisualTestContext::from_window(handle, cx);
    view.update(&mut window, |view, cx| {
            view.panel_sessions.insert(agent, slot);
            view.store.lock().set_activated(agent, true);
            view.selected_agent = Some(agent);
            cx.notify();
        });
    window.run_until_parked();
    Fixture { window,
              view,
              agent,
              state,
              _settings: settings_dir,
              _folder: folder,
              _runtime: runtime }
}

impl Fixture {
    /// Changes the conversation's state, then draws the window again.
    fn edit(&mut self, change: impl FnOnce(&mut PanelState)) {
        change(&mut self.state.lock());
        self.view.update(&mut self.window, |_, cx| cx.notify());
        self.window.run_until_parked();
    }

    fn shown(&mut self, selector: &'static str) -> bool {
        self.window.debug_bounds(selector).is_some()
    }

    fn click(&mut self, selector: &'static str) {
        let at = self.window
                     .debug_bounds(selector)
                     .unwrap_or_else(|| panic!("{selector} is drawn"))
                     .center();
        self.window.simulate_click(at, Modifiers::none());
        self.window.run_until_parked();
    }

    fn top_message(&mut self) -> usize {
        let agent = self.agent;
        self.view.read_with(&self.window, |view, _| {
                     view.panel_lists[&agent].list.logical_scroll_top().item_ix
                 })
    }

    fn revealed(&mut self) -> Option<usize> {
        let agent = self.agent;
        self.view.read_with(&self.window, |view, _| {
                     view.panel_lists[&agent].pins.revealed()
                 })
    }
}

/// "Pinning a response": the latest response's action bar pins it, and the
/// strip appears.
#[gpui_kit::test]
fn the_response_pin_control_pins_it_into_the_strip(cx: &mut TestAppContext) {
    let mut fixture = window_with(cx, conversation(3));
    assert!(!fixture.shown("panel-pin-strip"),
            "nothing pinned, no strip");

    fixture.click("panel-pin-response-5");

    assert!(fixture.state.lock().is_pinned(5));
    assert!(fixture.shown("panel-pin-strip"));
    assert!(fixture.shown("panel-pin-jump-5"));
}

/// "Jumping to a pinned message": the conversation opens at its end, and a
/// click on a pin far above takes it there, highlights it and stops
/// following new output.
#[gpui_kit::test]
fn clicking_a_pin_scrolls_to_its_message_and_stops_following(cx: &mut TestAppContext) {
    let mut fixture = window_with(cx, conversation(40));
    fixture.edit(|state| {
               state.toggle_pin(2);
               state.turn_active = true;
               state.tracking = true;
           });
    assert!(fixture.top_message() > 2,
            "the conversation opens at its end");

    fixture.click("panel-pin-jump-2");

    assert_eq!(fixture.top_message(), 2);
    assert_eq!(fixture.revealed(), Some(2));
    assert!(!fixture.state.lock().tracking, "a jump stops following");
}

/// "Unpinning": the strip's unpin control takes the message out, and with
/// nothing left the strip goes.
#[gpui_kit::test]
fn unpinning_the_last_pin_removes_the_strip(cx: &mut TestAppContext) {
    let mut fixture = window_with(cx, conversation(3));
    fixture.edit(|state| state.toggle_pin(1));
    assert!(fixture.shown("panel-pin-strip"));

    fixture.click("panel-pin-unpin-1");

    assert!(!fixture.state.lock().is_pinned(1));
    assert!(!fixture.shown("panel-pin-strip"));
}

/// "More pins than fit": three show, the newest first, and the control
/// shows the rest.
#[gpui_kit::test]
fn more_than_three_pins_collapse_behind_a_control(cx: &mut TestAppContext) {
    let mut fixture = window_with(cx, conversation(5));
    fixture.edit(|state| {
               for index in 0..5 {
                   state.toggle_pin(index);
               }
           });
    assert!(fixture.shown("panel-pin-jump-4"), "the newest pin shows");
    assert!(fixture.shown("panel-pin-jump-2"));
    assert!(!fixture.shown("panel-pin-jump-1"),
            "the fourth waits behind the control");

    fixture.click("panel-pin-more");

    assert!(fixture.shown("panel-pin-jump-1"));
    assert!(fixture.shown("panel-pin-jump-0"));
}

/// Every string the pin controls and the strip draw is in the catalogue, and
/// the "more" count survives substitution in both forms.
#[test]
fn every_pin_key_resolves_and_keeps_its_count() {
    for key in ["panel.pin_message",
                "panel.unpin_message",
                "panel.pin_author_prompt",
                "panel.pin_author_response",
                "panel.pins_fewer",
                "panel.pins_more_one",
                "panel.pins_more_other"]
    {
        assert_ne!(knot_core::l10n::t(key), key);
    }
    for count in [1_u64, 4] {
        assert!(knot_core::l10n::t_count("panel.pins_more", count, &[]).contains(&count.to_string()));
    }
}
