//! The in-window menu button drawn into a real window (#622): choosing an
//! item dispatches its action from the window's root, where the workspace
//! window registers its handlers; an item nothing handles is disabled
//! (#662); and F10 opens the menu (#664).
//!
//! The dispatch tests run on every platform through
//! `AppMenuButton::render_on_any_platform`, the button without its platform
//! check. The check itself, that the title bar carries the button at all, and
//! the F10 key, bound only off macOS, are tested off-macOS, so the Linux and
//! Windows jobs run them.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::FocusHandle;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::Keystroke;
use gpui_kit::Menu;
use gpui_kit::MenuItem;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;

use crate::app_bootstrap::FindFile;
use crate::app_bootstrap::NewAgent;
use crate::app_bootstrap::OpenSettings;
use crate::in_window_menu::AppMenuButton;
use crate::in_window_menu::InWindowMenus;
use crate::in_window_menu::NATIVE_APP_MENUS;
use crate::in_window_menu::OpenAppMenu;
use crate::in_window_menu::is_item_available;

/// A window whose root handles Settings, as the workspace window's root
/// handles its own items, with the menu button at its top-left corner.
///
/// The button sits in a sibling of the handler, under its own focus, so the
/// action reaches the handler only when it is dispatched from `root` - the
/// `action_context` the button is given - and not from wherever focus is.
/// F10's handler is on the outermost element, as the real windows register
/// it, so it hears the key wherever focus is.
struct MenuWindow {
    root:       FocusHandle,
    elsewhere:  FocusHandle,
    menu:       AppMenuButton,
    gated:      bool,
    dispatched: Rc<Cell<usize>>,
}

impl gpui_kit::Render for MenuWindow {
    fn render(&mut self, _: &mut gpui_kit::Window, cx: &mut gpui_kit::Context<Self>)
              -> impl IntoElement {
        let dispatched = Rc::clone(&self.dispatched);
        let context = Some(self.root.clone());
        let bar = gpui_kit::div().track_focus(&self.elsewhere);
        let bar = if self.gated {
            bar.children(self.menu.render("test-menu", context))
        }
        else {
            bar.child(self.menu.render_on_any_platform("test-menu", context))
        };
        gpui_kit::div().size_full()
                       .on_action(cx.listener(|view, _: &OpenAppMenu, window, cx| {
                                        view.menu.open(window, cx);
                                    }))
                       .child(bar)
                       .child(gpui_kit::div().size_full()
                                             .track_focus(&self.root)
                                             .on_action(move |_: &OpenSettings, _, _| {
                                                 dispatched.set(dispatched.get() + 1);
                                             }))
    }
}

/// Opens a window with the button, its menus one "Knot" menu holding New
/// Agent, which nothing in the window handles, then Settings.
fn open(cx: &mut TestAppContext, gated: bool) -> (Rc<Cell<usize>>, VisualTestContext) {
    cx.update(|cx| {
          gpui_kit::init(cx);
          cx.bind_keys(crate::keymap::fixed_bindings().into_iter()
                                                      .map(|fixed| fixed.binding));
          let knot = Menu::new("Knot").items([MenuItem::action("New Agent", NewAgent),
                                              MenuItem::action("Settings", OpenSettings)]);
          cx.set_global(InWindowMenus(vec![knot.owned()]));
      });
    let dispatched = Rc::new(Cell::new(0));
    let counter = Rc::clone(&dispatched);
    let window = cx.add_window(move |_, cx| MenuWindow { root: cx.focus_handle(),
                                                         elsewhere: cx.focus_handle(),
                                                         menu: AppMenuButton::new(cx),
                                                         gated,
                                                         dispatched: counter });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    // Focus away from the handler, as it is while typing in the composer.
    window.update(&mut cx, |view, window, cx| view.elsewhere.focus(window, cx))
          .expect("the window is open");
    cx.run_until_parked();
    (dispatched, cx)
}

fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = Keystroke::parse(key).expect("a valid keystroke");
    cx.simulate_event(gpui_kit::KeyDownEvent { keystroke:              keystroke.clone(),
                                               is_held:                false,
                                               prefer_character_input: false, });
    cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// Opens the dropdown with a click on the button, then chooses Settings.
fn choose_settings(cx: &mut VisualTestContext) {
    cx.simulate_click(gpui_kit::point(gpui_kit::px(8.), gpui_kit::px(8.)),
                      gpui_kit::Modifiers::default());
    cx.run_until_parked();
    choose_first_enabled_item(cx);
}

/// With the dropdown open, walks into the Knot menu and chooses its first
/// enabled item from the keyboard. That is Settings only because New Agent,
/// above it, is disabled: the menu's keyboard selection skips disabled
/// items, and Enter on an enabled New Agent would dispatch to nothing.
fn choose_first_enabled_item(cx: &mut VisualTestContext) {
    for key in ["down", "right", "enter"] {
        press(cx, key);
    }
}

/// Choosing reaches the root's handler, and an item nothing handles is
/// passed over as disabled (#662).
#[gpui_kit::test]
fn choosing_an_item_dispatches_its_action_to_the_window(cx: &mut TestAppContext) {
    let (dispatched, mut cx) = open(cx, false);

    choose_settings(&mut cx);

    assert_eq!(dispatched.get(),
               1,
               "Settings reached the window's root handler");
}

/// Off macOS the title bar carries the button, and it works there too.
#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn off_macos_the_menu_button_renders_and_dispatches(cx: &mut TestAppContext) {
    let (dispatched, mut cx) = open(cx, true);

    choose_settings(&mut cx);

    assert_eq!(dispatched.get(),
               1,
               "Settings reached the window's root handler");
}

/// On macOS the system bar shows the menus, so the window draws no button
/// and a click where it would be does nothing.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn on_macos_no_menu_button_is_drawn(cx: &mut TestAppContext) {
    let (dispatched, mut cx) = open(cx, true);

    choose_settings(&mut cx);

    assert_eq!(dispatched.get(), 0);
}

/// F10's action opens the dropdown wherever focus is (#664).
#[gpui_kit::test]
fn open_app_menu_opens_the_dropdown(cx: &mut TestAppContext) {
    let (dispatched, mut cx) = open(cx, false);

    cx.dispatch_action(OpenAppMenu);
    cx.run_until_parked();
    choose_first_enabled_item(&mut cx);

    assert_eq!(dispatched.get(),
               1,
               "Settings reached the window's root handler");
}

/// F10's action again closes the dropdown: the keys that chose Settings
/// above then have no menu to walk.
#[gpui_kit::test]
fn open_app_menu_again_closes_the_dropdown(cx: &mut TestAppContext) {
    let (dispatched, mut cx) = open(cx, false);

    cx.dispatch_action(OpenAppMenu);
    cx.run_until_parked();
    cx.dispatch_action(OpenAppMenu);
    cx.run_until_parked();
    choose_first_enabled_item(&mut cx);

    assert_eq!(dispatched.get(), 0, "the dropdown stayed open");
}

/// Off macOS, F10 itself is bound, and opens the title bar's menu.
#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn off_macos_f10_opens_the_menu(cx: &mut TestAppContext) {
    let (dispatched, mut cx) = open(cx, true);

    press(&mut cx, "f10");
    choose_first_enabled_item(&mut cx);

    assert_eq!(dispatched.get(),
               1,
               "Settings reached the window's root handler");
}

/// F10 is a fixed binding exactly where there is a menu button for it to
/// open: macOS keeps the key free.
#[test]
fn f10_is_bound_only_off_macos() {
    let bound = crate::keymap::fixed_bindings().iter().any(|fixed| {
                                                          fixed.binding
                                                               .action()
                                                               .as_any()
                                                               .is::<OpenAppMenu>()
                                                      });
    assert_eq!(bound, !NATIVE_APP_MENUS);
}

/// The workspace manager handles none of the window-scoped items, so its
/// menu draws New Agent and Find File disabled (#662), while an item with an
/// app-wide handler stays enabled. Its button has no action context.
#[gpui_kit::test]
fn the_workspace_manager_disables_items_it_cannot_handle(cx: &mut TestAppContext) {
    let (_, mut window, _) = super::workspace_dialog::manager(cx);
    window.update(|_, cx| {
              cx.on_action(|_: &OpenSettings, _| {});
          });
    window.run_until_parked();

    let available = |action: &dyn gpui_kit::Action, window: &mut VisualTestContext| {
        window.update(|window, cx| is_item_available(action, None, window, cx))
    };
    assert!(!available(&NewAgent, &mut window), "New Agent is enabled");
    assert!(!available(&FindFile, &mut window), "Find File is enabled");
    assert!(available(&OpenSettings, &mut window),
            "Settings is disabled");
}
