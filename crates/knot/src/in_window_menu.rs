//! The application menus inside the window, for Windows and Linux (#622,
//! #557).
//!
//! gpui draws `cx.set_menus` only on macOS, where `AppKit` owns the bar, so on
//! the other platforms Knot's menus - and with them the only way to
//! Settings, Personas, Prompts, Bench and Report an Issue - were simply
//! absent. Each window's title bar there carries a menu button instead,
//! whose dropdown opens the same menus as submenus.
//!
//! One source of truth: [`set_app_menus`](crate::app_bootstrap::set_app_menus)
//! hands this module the menus it gives the system bar, so an item added
//! there appears in both without touching this file. A button rather than a
//! row of menus because the workspace window's title bar is only as wide as
//! its sidebar, which seven menu titles do not fit.
//!
//! Two things the macOS bar does for free are done here by hand (#662,
//! #664). An item is drawn disabled when nothing would handle it, which
//! `AppKit` asks of gpui through `validateMenuItem` and gpui-component's
//! `PopupMenu` never asks at all. And F10, the key Windows and Linux use to
//! reach a window's menus, opens the dropdown: [`OpenAppMenu`].

use gpui_kit::Action;
use gpui_kit::App;
use gpui_kit::Context;
use gpui_kit::FocusHandle;
use gpui_kit::Global;
use gpui_kit::IntoElement;
use gpui_kit::OwnedMenu;
use gpui_kit::OwnedMenuItem;
use gpui_kit::Window;
use gpui_kit::actions;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::IconName;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::menu::PopupMenuItem;

use crate::app_bootstrap::HideApp;
use crate::app_bootstrap::HideOthers;
use crate::app_bootstrap::ShowAllWindows;

// F10 off macOS (#664): opens the focused window's application menu, as F10
// reaches a window's menu bar on Windows and in GNOME and KDE apps. Each
// window with a menu button handles it on its root element, where it reaches
// that window's own button.
actions!(knot_app, [OpenAppMenu]);

/// Whether this platform draws the application menus itself. Only macOS
/// does; everywhere else the windows carry [`menu_button`].
pub(crate) const NATIVE_APP_MENUS: bool = cfg!(target_os = "macos");

/// Whether `action` is one of the application menu's macOS-only items:
/// Hide Knot, Hide Others and Show All act on `AppKit`'s application-level
/// visibility, which Windows and Linux have no counterpart for, so the
/// in-window menus leave them out rather than show items that do nothing.
pub(crate) fn is_mac_only(action: &dyn Action) -> bool {
    let name = action.name();
    name == HideApp.name() || name == HideOthers.name() || name == ShowAllWindows.name()
}

/// The in-window model: `menus` without the macOS-only items or the system
/// menus (Services), and without a separator their removal leaves doubled,
/// leading or trailing.
pub(crate) fn in_window_menus(menus: Vec<OwnedMenu>) -> Vec<OwnedMenu> {
    menus.into_iter().map(in_window_menu).collect()
}

fn in_window_menu(menu: OwnedMenu) -> OwnedMenu {
    let mut items: Vec<OwnedMenuItem> = Vec::with_capacity(menu.items.len());
    for item in menu.items {
        let item = match item {
            OwnedMenuItem::SystemMenu(_) => continue,
            OwnedMenuItem::Action { ref action, .. } if is_mac_only(action.as_ref()) => continue,
            OwnedMenuItem::Submenu(submenu) => OwnedMenuItem::Submenu(in_window_menu(submenu)),
            other => other,
        };
        let is_separator = matches!(item, OwnedMenuItem::Separator);
        let after_separator = matches!(items.last(), None | Some(OwnedMenuItem::Separator));
        if is_separator && after_separator {
            continue;
        }
        items.push(item);
    }
    if matches!(items.last(), Some(OwnedMenuItem::Separator)) {
        items.pop();
    }
    OwnedMenu { items, ..menu }
}

/// The menus the button opens, as of the last rebuild of the menu bar.
#[derive(Default)]
pub(crate) struct InWindowMenus(pub(crate) Vec<OwnedMenu>);

impl Global for InWindowMenus {}

/// Makes `menus` what every window's menu button opens. A dropdown builds
/// its items each time it opens, so the next open shows them; nothing open
/// needs telling.
pub(crate) fn publish(menus: Vec<OwnedMenu>, cx: &mut App) {
    cx.set_global(InWindowMenus(in_window_menus(menus)));
}

/// One window's menu button, and the focus its trigger tracks, so
/// [`OpenAppMenu`] can open it from the keyboard.
///
/// The dropdown's open state belongs to gpui-component's popover, which
/// takes no outside control; what it does take is `Confirm` dispatched to
/// its trigger, the action Enter and Space send a focused button. Owning the
/// trigger's focus handle is what lets [`open`](Self::open) send it.
pub(crate) struct AppMenuButton {
    trigger: FocusHandle,
}

impl AppMenuButton {
    pub(crate) fn new(cx: &App) -> Self {
        Self { trigger: cx.focus_handle(), }
    }

    /// The title-bar button that opens the application menus, or `None` on
    /// macOS, where the system bar shows them.
    ///
    /// `action_context` is where the chosen item's action is dispatched
    /// from, and where its availability is asked. The workspace window
    /// passes its root focus, so an item whose handler it registers on its
    /// root element (New Agent, Find File, the Agents menu) reaches it as a
    /// key binding would. `None` dispatches from wherever focus is, which
    /// reaches the app-wide handlers - every item a window without its own
    /// handlers can offer.
    pub(crate) fn render(&self, id: &'static str, action_context: Option<FocusHandle>)
                         -> Option<impl IntoElement> {
        (!NATIVE_APP_MENUS).then(|| self.render_on_any_platform(id, action_context))
    }

    /// [`render`](Self::render) without the platform check. Apart so the
    /// window tests can drive the dropdown on the macOS CI job as well,
    /// where `render` draws nothing.
    pub(crate) fn render_on_any_platform(&self, id: &'static str,
                                         action_context: Option<FocusHandle>)
                                         -> impl IntoElement {
        let label = knot_core::l10n::t("menu.in_window");
        Button::new(id).icon(IconName::Menu)
                       .ghost()
                       .small()
                       .track_focus(&self.trigger)
                       .tooltip(label.clone())
                       .accessibility_label(label)
                       .dropdown_menu(move |menu, window, cx| {
                           build_menu(menu, action_context.as_ref(), window, cx)
                       })
    }

    /// Opens the dropdown, or closes it when it is open: Confirm on the
    /// trigger toggles, as Enter on the focused button does. Nothing happens
    /// on macOS, where no trigger is drawn for the action to reach.
    pub(crate) fn open(&self, window: &mut Window, cx: &mut App) {
        self.trigger.focus(window, cx);
        self.trigger
            .dispatch_action(&Confirm { secondary: false }, window, cx);
    }
}

/// The dropdown's contents: each application menu as a submenu.
fn build_menu(menu: PopupMenu, action_context: Option<&FocusHandle>, window: &mut Window,
              cx: &mut Context<PopupMenu>)
              -> PopupMenu {
    let menus = cx.try_global::<InWindowMenus>()
                  .map_or_else(Vec::new, |menus| menus.0.clone());
    let menu = match action_context {
        Some(handle) => menu.action_context(handle.clone()),
        None => menu,
    };
    menus.into_iter().fold(menu, |menu, top| {
                         let items = top.items;
                         let context = action_context.cloned();
                         menu.submenu(top.name, window, cx, move |sub, window, cx| {
                                 with_items(sub, &items, context.as_ref(), window, cx)
                             })
                     })
}

/// Whether choosing `action` would reach a handler, the question macOS asks
/// before drawing a menu item enabled: one registered along the dispatch path
/// from `action_context` (from the focused element when there is none), or an
/// app-wide one.
///
/// The app-wide half comes from `App::is_action_available`, the call
/// `AppKit`'s validation makes. It also asks the active window, by updating it;
/// that is this window, already being updated while its menu is built, so
/// gpui refuses the nested update and that half answers for the app-wide
/// handlers alone. The window half is asked here directly instead, from the
/// right focus.
///
/// That refusal is what this relies on. If the OS-active window were a
/// different Knot window when the menu is built, the update would succeed
/// and the app-wide half would also answer for that other window's
/// handlers. A menu opened by a click or F10 is built in the active window,
/// so this does not arise in practice.
pub(crate) fn is_item_available(action: &dyn Action, action_context: Option<&FocusHandle>,
                                window: &Window, cx: &mut App)
                                -> bool {
    let in_window = match action_context {
        Some(handle) => window.is_action_available_in(action, handle, cx),
        None => window.is_action_available(action, cx),
    };
    in_window || cx.is_action_available(action)
}

/// `items` added to `menu`, submenus nested the same way. An item nothing
/// would handle is drawn disabled, as it is in the macOS bar. A system menu
/// has nothing to draw here; [`in_window_menus`] has already dropped them.
fn with_items(mut menu: PopupMenu, items: &[OwnedMenuItem],
              action_context: Option<&FocusHandle>, window: &mut Window,
              cx: &mut Context<PopupMenu>)
              -> PopupMenu {
    for item in items {
        menu = match item {
            OwnedMenuItem::Action { name,
                                    action,
                                    checked,
                                    disabled,
                                    .. } => {
                let available = is_item_available(action.as_ref(), action_context, window, cx);
                menu.item(PopupMenuItem::new(name.clone()).action(action.boxed_clone())
                                                          .disabled(*disabled || !available)
                                                          .checked(*checked))
            }
            OwnedMenuItem::Separator => menu.separator(),
            OwnedMenuItem::Submenu(submenu) => {
                let nested = submenu.items.clone();
                let context = action_context.cloned();
                menu.submenu(submenu.name.clone(), window, cx, move |sub, window, cx| {
                        with_items(sub, &nested, context.as_ref(), window, cx)
                    })
            }
            OwnedMenuItem::SystemMenu(_) => menu,
        };
    }
    menu
}
