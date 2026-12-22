//! The in-window menu button drawn into a real window (#622): choosing an
//! item dispatches its action from the window's root, where the workspace
//! window registers its handlers.
//!
//! The dispatch test runs on every platform through `menu_dropdown`, the
//! button without its platform check. Only the check itself, that the title
//! bar carries the button at all, is off-macOS, so the Linux and Windows jobs
//! run it.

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

use crate::app_bootstrap::OpenSettings;
use crate::in_window_menu::InWindowMenus;
use crate::in_window_menu::menu_dropdown;

/// A window whose root handles Settings, as the workspace window's root
/// handles its own items, with the menu button at its top-left corner.
///
/// The button sits in a sibling of the handler, under its own focus, so the
/// action reaches the handler only when it is dispatched from `root` - the
/// `action_context` the button is given - and not from wherever focus is.
struct MenuWindow {
    root:       FocusHandle,
    elsewhere:  FocusHandle,
    gated:      bool,
    dispatched: Rc<Cell<usize>>,
}

impl gpui_kit::Render for MenuWindow {
    fn render(&mut self, _: &mut gpui_kit::Window, _: &mut gpui_kit::Context<Self>)
              -> impl IntoElement {
        let dispatched = Rc::clone(&self.dispatched);
        let context = Some(self.root.clone());
        let bar = gpui_kit::div().track_focus(&self.elsewhere);
        let bar = if self.gated {
            bar.children(crate::in_window_menu::menu_button("test-menu", context))
        }
        else {
            bar.child(menu_dropdown("test-menu", context))
        };
        gpui_kit::div().size_full()
                       .child(bar)
                       .child(gpui_kit::div().size_full()
                                             .track_focus(&self.root)
                                             .on_action(move |_: &OpenSettings, _, _| {
                                                 dispatched.set(dispatched.get() + 1);
                                             }))
    }
}

/// Opens a window with the button, its menus one "Knot" menu holding
/// Settings.
fn open(cx: &mut TestAppContext, gated: bool) -> (Rc<Cell<usize>>, VisualTestContext) {
    cx.update(|cx| {
          gpui_kit::init(cx);
          let knot = Menu::new("Knot").items([MenuItem::action("Settings", OpenSettings)]);
          cx.set_global(InWindowMenus(vec![knot.owned()]));
      });
    let dispatched = Rc::new(Cell::new(0));
    let counter = Rc::clone(&dispatched);
    let window = cx.add_window(move |_, cx| MenuWindow { root: cx.focus_handle(),
                                                         elsewhere: cx.focus_handle(),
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

/// Opens the dropdown with a click on the button, then walks into the Knot
/// menu and chooses Settings from the keyboard.
fn choose_settings(cx: &mut VisualTestContext) {
    cx.simulate_click(gpui_kit::point(gpui_kit::px(8.), gpui_kit::px(8.)),
                      gpui_kit::Modifiers::default());
    cx.run_until_parked();
    for key in ["down", "right", "enter"] {
        press(cx, key);
    }
}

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
