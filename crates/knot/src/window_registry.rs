//! Which window is open for what, so a second request to open something
//! raises the window that already exists instead of making another.
//!
//! The routes that open a window (`workspace_manager`, `command_center`, the
//! agent editor's post-create jump, a menu action) belong to no single owner
//! that could hold its handle, so the map lives here as a global.
//!
//! Liveness is asked by updating the handle: a closed window fails its update.
//! That is why no close observer is needed - a stale entry is noticed and
//! dropped on the next request for its key.
//!
//! gpui opens a window in a later task, so between a request and its window
//! there is nothing to raise. The key is marked as opening for that time, and
//! what arrives meanwhile waits and is applied in order once the window is
//! there. The mark outlasts the window's creation by a moment, so every
//! request asks about it before it looks for a window: one that found the
//! window first would overtake those still waiting.
//!
//! Contract: `openspec/specs/window-lifecycle/spec.md`.

use std::collections::HashMap;

use gpui_kit::AnyWindowHandle;
use gpui_kit::App;
use gpui_kit::Entity;
use gpui_kit::Task;
use gpui_kit::WeakEntity;
use gpui_kit::WindowHandle;
use uuid::Uuid;

use crate::workspace_window::WorkspaceWindow;

/// What a window is open *for*, which is what a repeat request names.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum WindowKey {
    Workspace(Uuid),
    CommandCenter,
    WorkspaceManager,
    Personas,
    Prompts,
    Bench,
    About,
    Settings,
    Import,
    Update,
}

/// Something to do once a window that is opening is open.
type AfterOpen = Box<dyn FnOnce(&mut App)>;

/// One open window.
///
/// `workspace` is the window's `WorkspaceWindow` entity, held weakly so a
/// registry entry never keeps a closed window's view alive. It is `None` for
/// the Command Center and the workspace manager, which have no per-window
/// state a caller needs to reach on the raise path.
///
/// The entity is kept rather than recovered from the handle because
/// `cx.open_window` hands back a `WindowHandle<Root>` - the root entity is the
/// `Root` wrapper, not the view inside it - so `AnyWindowHandle::downcast` to
/// `WorkspaceWindow` never matches.
struct Registered {
    handle:    AnyWindowHandle,
    workspace: Option<WeakEntity<WorkspaceWindow>>,
}

/// The open windows, keyed by what they are open for.
#[derive(Default)]
pub(crate) struct WindowRegistry {
    windows: HashMap<WindowKey, Registered>,
    /// The windows requested but not open yet, with what waits for each.
    opening: HashMap<WindowKey, Vec<AfterOpen>>,
}

impl gpui_kit::Global for WindowRegistry {}

impl WindowRegistry {
    /// Installs the registry, if it is not installed already.
    ///
    /// Every operation below is total on a missing global, so this is only
    /// needed to make the first `register` land somewhere. Tests that open
    /// windows without going through `run` get the same behaviour either way.
    pub(crate) fn install(cx: &mut App) {
        if !cx.has_global::<Self>() {
            cx.set_global(Self::default());
        }
    }

    /// Raises the window open for `key`, reporting whether there was one.
    ///
    /// A handle whose update fails belongs to a window that has since closed;
    /// its entry is dropped here, which is what keeps `Workspace` entries from
    /// accumulating across a long session.
    pub(crate) fn activate(key: WindowKey, cx: &mut App) -> bool {
        let Some(handle) = Self::handle(key, cx)
        else {
            return false;
        };
        if handle.update(cx, |_, window, _| window.activate_window())
                 .is_ok()
        {
            return true;
        }
        Self::forget(key, cx);
        false
    }

    /// Redraws the window open for `key`, if one is, so it shows what has
    /// changed under it - a window drawn from settings another window just
    /// wrote. A closed window's entry is dropped, as in [`Self::activate`].
    pub(crate) fn refresh(key: WindowKey, cx: &mut App) {
        let Some(handle) = Self::handle(key, cx)
        else {
            return;
        };
        if handle.update(cx, |_, window, _| window.refresh()).is_err() {
            Self::forget(key, cx);
        }
    }

    /// The workspace window open for `key`, if one still is.
    ///
    /// Callers that also need to change what the raised window is showing - a
    /// Command Center card naming an agent - go through this after `activate`.
    pub(crate) fn workspace_view(key: WindowKey, cx: &mut App) -> Option<Entity<WorkspaceWindow>> {
        cx.try_global::<Self>()?
          .windows
          .get(&key)?
          .workspace
          .as_ref()?
          .upgrade()
    }

    /// Records a window that has just opened.
    ///
    /// `workspace` is the view for a workspace window and `None` for the
    /// others. Registering over an existing key replaces it, which is what
    /// makes a re-open after a close land on the new window rather than the
    /// handle of the old one.
    pub(crate) fn register(key: WindowKey, handle: AnyWindowHandle,
                           workspace: Option<WeakEntity<WorkspaceWindow>>, cx: &mut App) {
        Self::install(cx);
        cx.global_mut::<Self>()
          .windows
          .insert(key, Registered { handle, workspace });
    }

    /// Drops `key`'s entry, so the next request opens a window.
    pub(crate) fn forget(key: WindowKey, cx: &mut App) {
        if cx.has_global::<Self>() {
            cx.global_mut::<Self>().windows.remove(&key);
        }
    }

    /// The workspaces with a window open now, for the Window menu.
    ///
    /// Read against `cx.windows()` rather than trusted from the map: an
    /// entry is only dropped when a raise finds its window gone, so a
    /// workspace whose window was closed is still listed here until then.
    pub(crate) fn open_workspaces(cx: &App) -> Vec<Uuid> {
        let Some(registry) = cx.try_global::<Self>()
        else {
            return Vec::new();
        };
        let live = cx.windows();
        registry.windows
                .iter()
                .filter(|(_, registered)| live.contains(&registered.handle))
                .filter_map(|(key, _)| match key {
                    WindowKey::Workspace(id) => Some(*id),
                    WindowKey::CommandCenter
                    | WindowKey::WorkspaceManager
                    | WindowKey::Personas
                    | WindowKey::Prompts
                    | WindowKey::Bench
                    | WindowKey::About
                    | WindowKey::Settings
                    | WindowKey::Import
                    | WindowKey::Update => None,
                })
                .collect()
    }

    /// Whether `key`'s window has been requested and is not open yet.
    pub(crate) fn is_opening(key: WindowKey, cx: &App) -> bool {
        cx.try_global::<Self>()
          .is_some_and(|registry| registry.opening.contains_key(&key))
    }

    /// Queues `then` until `key`'s window is open, if it is opening; hands
    /// `then` back if it is not. A failed open drops what waited for it.
    pub(crate) fn wait_for<F>(key: WindowKey, cx: &mut App, then: F) -> Result<(), F>
        where F: FnOnce(&mut App) + 'static {
        if !Self::is_opening(key, cx) {
            return Err(then);
        }
        cx.global_mut::<Self>()
          .opening
          .entry(key)
          .or_default()
          .push(Box::new(then));
        Ok(())
    }

    /// Runs `then` with workspace `id`'s view: now if its window is open,
    /// once it is if it is opening, and never if it is neither.
    pub(crate) fn with_workspace(id: Uuid, cx: &mut App,
                                 then: impl FnOnce(Entity<WorkspaceWindow>, &mut App) + 'static)
    {
        let key = WindowKey::Workspace(id);
        let then = move |cx: &mut App| {
            if let Some(view) = Self::workspace_view(key, cx) {
                then(view, cx);
            }
        };
        if let Err(then) = Self::wait_for(key, cx, then) {
            then(cx);
        }
    }

    /// Follows `task`, the open just requested for `key`: once the window is
    /// there, runs `on_open` with it and then everything that waited.
    pub(crate) fn track_opening<V>(key: WindowKey,
                                   task: Task<gpui_kit::Result<WindowHandle<V>>>,
                                   on_open: impl FnOnce(WindowHandle<V>, &mut App) + 'static,
                                   cx: &mut App)
        where V: 'static {
        Self::install(cx);
        cx.global_mut::<Self>().opening.insert(key, Vec::new());
        cx.spawn(async move |cx| {
              let opened = task.await;
              cx.update(|cx| {
                    let waiting = cx.global_mut::<Self>()
                                    .opening
                                    .remove(&key)
                                    .unwrap_or_default();
                    match opened {
                        Ok(window) => {
                            on_open(window, cx);
                            for then in waiting {
                                then(cx);
                            }
                        }
                        Err(error) => eprintln!("failed to open window {key:?}: {error}"),
                    }
                });
          })
          .detach();
    }

    /// `key`'s handle, without asking whether its window is still open.
    fn handle(key: WindowKey, cx: &App) -> Option<AnyWindowHandle> {
        Some(cx.try_global::<Self>()?.windows.get(&key)?.handle)
    }
}

/// Raises the window open for `key`, or opens one with `open` and records it,
/// reporting whether this call is the one that opens it.
///
/// A window that fails to open is not recorded, so the next request tries
/// again.
///
/// For windows with no per-window state a caller reaches on the raise path,
/// which is every one but a workspace window. A workspace window registers
/// itself from inside its open closure, where its view is in scope.
pub(crate) fn activate_or_open<V>(key: WindowKey, cx: &mut App,
                                  open: impl FnOnce(&mut App)
                                         -> Task<gpui_kit::Result<WindowHandle<V>>>)
                                  -> bool
    where V: 'static {
    let raise = move |cx: &mut App| {
        WindowRegistry::activate(key, cx);
    };
    if WindowRegistry::wait_for(key, cx, raise).is_ok() || WindowRegistry::activate(key, cx) {
        return false;
    }
    let task = open(cx);
    WindowRegistry::track_opening(key,
                                  task,
                                  move |window, cx| {
                                      WindowRegistry::register(key, window.into(), None, cx);
                                  },
                                  cx);
    true
}

/// Lets `task`'s window open on its own, logging a failure under `name`. For
/// a window opened afresh on every request, which nothing looks up later.
/// Dropping the task instead would cancel the open.
pub(crate) fn open_unregistered<V>(name: &'static str,
                                   task: Task<gpui_kit::Result<WindowHandle<V>>>, cx: &mut App)
    where V: 'static {
    cx.spawn(async move |_| {
          if let Err(error) = task.await {
              eprintln!("failed to open the {name} window: {error}");
          }
      })
      .detach();
}
