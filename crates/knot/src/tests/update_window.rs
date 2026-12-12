//! The update window opens on Check for Updates…, follows the check to its
//! result, and is a single instance (#9; `app-updates`).

use gpui_kit::TestAppContext;

use crate::app_bootstrap::CheckForUpdates;

fn app(cx: &mut TestAppContext) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary settings root");
    let settings = knot_core::Settings::with_store_root(dir.path());
    let store = std::sync::Arc::new(parking_lot::Mutex::new(knot_agents::AgentStore::new()));
    cx.update(|cx| {
          gpui_kit::init(cx);
          crate::settings_global::install(settings.clone(), cx);
          crate::app_bootstrap::install_actions_and_keys(&settings, store, cx);
      });
    dir
}

#[gpui_kit::test]
fn check_for_updates_opens_one_window(cx: &mut TestAppContext) {
    let _dir = app(cx);

    cx.update(|cx| cx.dispatch_action(&CheckForUpdates));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);

    cx.update(|cx| cx.dispatch_action(&CheckForUpdates));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(),
               1,
               "a second choice raises the open window");
}
