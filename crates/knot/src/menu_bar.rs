//! What the menu bar was last built from, and which window it belongs to.
//!
//! Contract: `openspec/specs/app-menu/spec.md`.
//!
//! A [`gpui_kit::Menu`] is a static snapshot: submenu contents, checkmarks
//! and a submenu parent's enabled state do not re-evaluate on their own, so
//! the bar is rebuilt whenever the facts behind them change. This is the
//! record those rebuilds compare against.

use gpui_kit::App;

use crate::agent_menu::AgentMenuSnapshot;
use crate::view_menu::ViewMenuSnapshot;
use crate::window_menu::WindowMenuSnapshot;
use crate::window_menu::window_menu_snapshot;
use crate::window_registry::WindowRegistry;

/// Everything the menu bar's dynamic parts are built from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct MenuBarSnapshot {
    pub(crate) agents:       AgentMenuSnapshot,
    pub(crate) view:         ViewMenuSnapshot,
    pub(crate) window:       WindowMenuSnapshot,
    /// A check for Knot updates is running, so Check for Updates… is
    /// disabled (`app-menu`).
    pub(crate) updates_busy: bool,
}

/// Which window's state the menu bar is currently showing, and what it was
/// built from.
///
/// The menu bar is app-wide but the selection it acts on belongs to one
/// window, so ownership has to be recorded somewhere both windows can see:
/// the active window claims it, and only the window that holds it may give
/// it up. Without that, two open workspace windows would overwrite each
/// other's submenus on alternating polls.
#[derive(Default)]
pub(crate) struct MenuBarState {
    pub(crate) owner:    Option<gpui_kit::AnyWindowHandle>,
    pub(crate) snapshot: MenuBarSnapshot,
}

impl gpui_kit::Global for MenuBarState {}

/// Rebuilds the menu bar if the workspace list it shows is out of date,
/// keeping the owner and everything else it was built from.
///
/// For the workspace manager, where workspaces are created, renamed, deleted
/// and reordered. It has no poll of its own, and while it is focused no
/// workspace window owns the bar to notice the change, so the Window menu
/// would list the old names until one did (`app-menu`).
///
/// Takes the store rather than the list so the lock is released before the
/// bar is rebuilt: nothing here needs it held across a call into AppKit.
pub(crate) fn refresh_menu_bar_workspaces(store: &parking_lot::Mutex<knot_agents::AgentStore>,
                                          cx: &mut App) {
    let Some(state) = cx.try_global::<MenuBarState>()
    else {
        return;
    };
    let current = state.snapshot.window.current;
    let window = window_menu_snapshot(&store.lock(), &WindowRegistry::open_workspaces(cx), current);
    let state = cx.global::<MenuBarState>();
    if state.snapshot.window == window {
        return;
    }
    let owner = state.owner;
    let mut snapshot = state.snapshot.clone();
    snapshot.window = window;
    cx.set_global(MenuBarState { owner,
                                 snapshot: snapshot.clone() });
    crate::app_bootstrap::set_app_menus(&snapshot, cx);
}

/// Rebuilds the menu bar if Check for Updates…'s enabled state is out of
/// date. The updater has no window to rebuild from, so it calls this each
/// time a check starts or ends.
pub(crate) fn refresh_menu_bar_updates(busy: bool, cx: &mut App) {
    let Some(state) = cx.try_global::<MenuBarState>()
    else {
        return;
    };
    if state.snapshot.updates_busy == busy {
        return;
    }
    let owner = state.owner;
    let mut snapshot = state.snapshot.clone();
    snapshot.updates_busy = busy;
    cx.set_global(MenuBarState { owner,
                                 snapshot: snapshot.clone() });
    crate::app_bootstrap::set_app_menus(&snapshot, cx);
}
