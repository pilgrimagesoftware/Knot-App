//! The in-window menus Windows and Linux open from the title bar (#622,
//! #557): built from the same definitions as the macOS menu bar, so every
//! action there is reachable here except the macOS-only ones.
//!
//! These run on every platform. The model is a pure function of the menu
//! bar's definitions, so the macOS CI job checks the Windows and Linux menus
//! too.

use gpui_kit::Action;
use gpui_kit::Menu;
use gpui_kit::OwnedMenu;
use gpui_kit::OwnedMenuItem;
use gpui_kit::TestAppContext;

use crate::app_bootstrap::HideApp;
use crate::app_bootstrap::HideOthers;
use crate::app_bootstrap::OpenBench;
use crate::app_bootstrap::OpenPersonas;
use crate::app_bootstrap::OpenPrompts;
use crate::app_bootstrap::OpenSettings;
use crate::app_bootstrap::ReportIssue;
use crate::app_bootstrap::ShowAllWindows;
use crate::app_bootstrap::app_menus;
use crate::in_window_menu::InWindowMenus;
use crate::in_window_menu::in_window_menus;
use crate::in_window_menu::is_mac_only;
use crate::menu_bar::MenuBarSnapshot;

fn bar() -> Vec<OwnedMenu> {
    app_menus(&MenuBarSnapshot::default()).into_iter()
                                          .map(Menu::owned)
                                          .collect()
}

/// Every action's name in `menus`, submenus included, in order.
fn action_names(menus: &[OwnedMenu]) -> Vec<&'static str> {
    fn walk(items: &[OwnedMenuItem], names: &mut Vec<&'static str>) {
        for item in items {
            match item {
                OwnedMenuItem::Action { action, .. } => names.push(action.name()),
                OwnedMenuItem::Submenu(menu) => walk(&menu.items, names),
                OwnedMenuItem::Separator | OwnedMenuItem::SystemMenu(_) => {}
            }
        }
    }
    let mut names = Vec::new();
    for menu in menus {
        walk(&menu.items, &mut names);
    }
    names
}

/// The acceptance test for #622: the in-window model holds every action
/// `set_app_menus` gives the system bar, but for the named macOS-only
/// ones.
#[test]
fn in_window_menus_hold_every_application_menu_action() {
    let native = bar();
    let in_window = in_window_menus(bar());
    let reachable = action_names(&in_window);
    let missing: Vec<&str> = action_names(&native).into_iter()
                                                  .filter(|name| !reachable.contains(name))
                                                  .collect();
    let expected = [HideApp.name(), HideOthers.name(), ShowAllWindows.name()];
    assert_eq!(missing, expected,
               "only the macOS-only items may be left out");
}

/// The items the issue names, which had no other way in on Windows.
#[test]
fn issue_622_destinations_are_reachable() {
    let reachable = action_names(&in_window_menus(bar()));
    for action in [&OpenPersonas as &dyn Action,
                   &OpenPrompts,
                   &OpenBench,
                   &ReportIssue,
                   &OpenSettings]
    {
        assert!(reachable.contains(&action.name()),
                "{} is not in the in-window menus",
                action.name());
    }
}

/// Same menus, same order: the in-window bar is the system bar, not a
/// second list that can drift from it.
#[test]
fn in_window_menus_keep_the_menu_titles_in_order() {
    let titles = |menus: &[OwnedMenu]| {
        menus.iter()
             .map(|menu| menu.name.to_string())
             .collect::<Vec<_>>()
    };
    assert_eq!(titles(&in_window_menus(bar())), titles(&bar()));
}

/// Dropping Services and the Hide items leaves no separator doubled,
/// leading or trailing, at any depth.
#[test]
fn removed_items_leave_no_stray_separators() {
    fn check(menu: &OwnedMenu) {
        let separator = |item: &OwnedMenuItem| matches!(item, OwnedMenuItem::Separator);
        assert!(!menu.items.first().is_some_and(separator),
                "{} starts with a separator",
                menu.name);
        assert!(!menu.items.last().is_some_and(separator),
                "{} ends with a separator",
                menu.name);
        assert!(!menu.items
                     .windows(2)
                     .any(|pair| separator(&pair[0]) && separator(&pair[1])),
                "{} has a doubled separator",
                menu.name);
        assert!(!menu.items
                     .iter()
                     .any(|item| matches!(item, OwnedMenuItem::SystemMenu(_))),
                "{} still holds a system menu",
                menu.name);
        for item in &menu.items {
            if let OwnedMenuItem::Submenu(submenu) = item {
                check(submenu);
            }
        }
    }
    in_window_menus(bar()).iter().for_each(check);
}

#[test]
fn only_the_application_visibility_items_are_mac_only() {
    assert!(is_mac_only(&HideApp));
    assert!(is_mac_only(&HideOthers));
    assert!(is_mac_only(&ShowAllWindows));
    assert!(!is_mac_only(&OpenSettings));
    assert!(!is_mac_only(&ReportIssue));
}

/// The button's label goes through the catalogue.
#[test]
fn menu_button_label_resolves() {
    assert_ne!(knot_core::l10n::t("menu.in_window"), "menu.in_window");
}

/// A rebuild of the menu bar reaches the in-window menus on the platforms
/// that draw them, so a submenu (Move to Workspace, the Window list) never
/// shows a stale snapshot there. macOS has no in-window menus to update.
#[gpui_kit::test]
fn set_app_menus_publishes_the_in_window_menus_off_macos(cx: &mut TestAppContext) {
    cx.update(|cx| {
          crate::app_bootstrap::set_app_menus(&MenuBarSnapshot::default(), cx);
          let published = cx.try_global::<InWindowMenus>()
                            .map_or_else(Vec::new, |menus| action_names(&menus.0));
          if crate::in_window_menu::NATIVE_APP_MENUS {
              assert_eq!(published, Vec::<&str>::new());
          }
          else {
              assert_eq!(published, action_names(&in_window_menus(bar())));
          }
      });
}

/// What `publish` stores is the filtered model, on every platform, so the
/// button's dropdown never offers a macOS-only item.
#[gpui_kit::test]
fn publish_stores_the_in_window_model(cx: &mut TestAppContext) {
    cx.update(|cx| {
          crate::in_window_menu::publish(bar(), cx);
          let published = action_names(&cx.global::<InWindowMenus>().0);
          assert_eq!(published, action_names(&in_window_menus(bar())));
          assert!(!published.contains(&HideApp.name()));
      });
}
