//! Benching and deploying through a real workspace window: that the entry is
//! written before the agent closes, that a failed write keeps it, and that a
//! deployed entry lands in this workspace or, when stale, stays on the bench
//! behind a toast that can remove it or point it at another folder (#611).
//!
//! Every test roots its settings in a temporary directory: the window
//! persists the roster, and a `Settings::default()` writes over the user's
//! own.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::WindowExt;
use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use knot_core::{BenchAgent, StartupPrompt};
use parking_lot::Mutex;
use tempfile::TempDir;
use uuid::Uuid;

use crate::settings_global;
use crate::window_registry::{WindowKey, WindowRegistry};
use crate::workspace_window::WorkspaceWindow;

struct Fixture {
    window:        VisualTestContext,
    view:          Entity<WorkspaceWindow>,
    store:         Arc<Mutex<knot_agents::AgentStore>>,
    workspace:     Uuid,
    agent:         Uuid,
    folder:        TempDir,
    settings_root: TempDir,
}

/// A window over one workspace holding one agent in a real folder. With
/// `broken_store`, the settings root is a file, so every settings write
/// fails.
fn open_window(cx: &mut TestAppContext, broken_store: bool) -> Fixture {
    let folder = TempDir::new().expect("an agent folder");
    let mut store = knot_agents::AgentStore::new();
    let space = knot_core::Workspace { id:        Uuid::new_v4(),
                                       name:      "Only".to_string(),
                                       color_hex: "#123456".to_string(),
                                       agent_ids: Vec::new(), };
    let workspace = space.id;
    store.add_workspace(space);
    store.set_current_workspace(workspace);
    let agent = store.create(folder.path().to_string_lossy().into_owned(),
                        knot_agents::CreateOptions { name: Some("Worker".into()),
                                                     startup_prompt: StartupPrompt::custom("go"),
                                                     workspace_id: Some(workspace),
                                                     ..Default::default() });
    let store = Arc::new(Mutex::new(store));
    let messages = Arc::new(Mutex::new(knot_messaging::MessageStore::new()));
    let dir = TempDir::new().expect("a temporary settings root");
    let root = if broken_store {
        let file = dir.path().join("not-a-directory");
        std::fs::write(&file, "").unwrap();
        file
    }
    else {
        dir.path().to_path_buf()
    };
    cx.update(|cx| {
          gpui_kit::init(cx);
          // The toast tests run the window until parked, which draws it,
          // and the draw reads the menu bar's state.
          cx.set_global(crate::menu_bar::MenuBarState::default());
          WindowRegistry::install(cx);
          settings_global::install(knot_core::Settings::with_store_root(&root), cx);
          WorkspaceWindow::open(Arc::clone(&store),
                                Arc::clone(&messages),
                                workspace,
                                crate::workspace_window::OpenRoute::Manager,
                                cx);
      });
    cx.run_until_parked();
    let view = cx.update(|cx| WindowRegistry::workspace_view(WindowKey::Workspace(workspace), cx))
                 .expect("opening a workspace registers its view");
    let handle = cx.update(|cx| *cx.windows().first().expect("the workspace window"));
    Fixture { window: VisualTestContext::from_window(handle, cx),
              view,
              store,
              workspace,
              agent,
              folder,
              settings_root: dir }
}

#[gpui_kit::test]
fn benching_saves_the_agent_then_closes_it(cx: &mut TestAppContext) {
    let fixture = open_window(cx, false);
    let agent = fixture.agent;

    cx.update(|cx| {
          fixture.view
                 .update(cx, |view, cx| view.bench_agent(agent, cx))
                 .expect("the bench write succeeds");
          let bench = settings_global::read(cx).bench_agents.clone();
          assert_eq!(bench.len(), 1);
          assert_eq!(bench[0].name, "Worker");
          assert_eq!(bench[0].startup_prompt, StartupPrompt::custom("go"));
      });
    assert!(fixture.store.lock().agent(agent).is_none());
}

#[gpui_kit::test]
fn a_failed_bench_write_keeps_the_agent(cx: &mut TestAppContext) {
    let fixture = open_window(cx, true);
    let agent = fixture.agent;

    cx.update(|cx| {
          let result = fixture.view
                              .update(cx, |view, cx| view.bench_agent(agent, cx));
          assert!(result.is_err());
      });
    assert!(fixture.store.lock().agent(agent).is_some(),
            "an agent whose bench entry was not written must not be closed");
}

#[gpui_kit::test]
fn benching_an_owner_closes_its_companion_and_benches_only_the_owner(cx: &mut TestAppContext) {
    let fixture = open_window(cx, false);
    let agent = fixture.agent;
    let companion = fixture.store.lock().create_shell_companion(agent).unwrap();

    cx.update(|cx| {
          fixture.view
                 .update(cx, |view, cx| view.bench_agent(agent, cx))
                 .expect("the bench write succeeds");
          assert_eq!(settings_global::read(cx).bench_agents.len(), 1);
      });
    let store = fixture.store.lock();
    assert!(store.agent(agent).is_none() && store.agent(companion).is_none());
}

impl Fixture {
    fn deploy(&mut self, entry: &BenchAgent) {
        self.view.update_in(&mut self.window, |view, window, cx| {
                     view.deploy_bench_entry(entry, window, cx);
                 });
    }

    /// Toasts still on screen, after any close has finished animating: a
    /// closing toast stays in the list until its exit transition ends.
    fn toasts(&mut self) -> usize {
        self.window.executor().advance_clock(Duration::from_secs(2));
        self.window.run_until_parked();
        self.window
            .update(|window, cx| window.notifications(cx).len())
    }

    /// A bench holding `entry`, whose folder does not exist.
    fn bench_stale(&mut self) -> BenchAgent {
        let entry = BenchAgent::new(Uuid::new_v4(), "Gone", None, "/definitely/not/here");
        self.window.update(|_, cx| {
                       settings_global::write_persisting(cx, |settings| {
                           settings.add_bench_agent(entry.clone())
                       }).unwrap();
                   });
        entry
    }

    /// Makes every settings write fail from here on, with the bench as it
    /// is: replacing the settings root with a file breaks the write path.
    fn break_store(&mut self) {
        let root = self.settings_root.path().to_path_buf();
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::write(&root, "").unwrap();
    }

    fn bench(&mut self) -> Vec<BenchAgent> {
        self.window
            .update(|_, cx| settings_global::read(cx).bench_agents.clone())
    }
}

#[gpui_kit::test]
fn deploying_an_entry_creates_and_selects_it_in_this_workspace(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let mut entry = BenchAgent::new(Uuid::new_v4(),
                                    "From bench",
                                    None,
                                    fixture.folder.path().to_string_lossy());
    entry.startup_prompt = StartupPrompt::custom("hello");

    fixture.deploy(&entry);

    let created = cx.update(|cx| fixture.view.read(cx).selected_agent)
                    .expect("the deployed agent is selected");
    let store = fixture.store.lock();
    let agent = store.agent(created).unwrap();
    assert_eq!(agent.name, "From bench");
    assert_eq!(agent.startup_prompt, StartupPrompt::custom("hello"));
    assert!(store.workspaces()
                 .iter()
                 .find(|workspace| workspace.id == fixture.workspace)
                 .is_some_and(|workspace| workspace.agent_ids.contains(&created)));
}

#[gpui_kit::test]
fn a_stale_entry_is_kept_and_reported_in_one_toast(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let entry = fixture.bench_stale();
    let before = fixture.store.lock().agents().len();

    fixture.deploy(&entry);
    // A second click on the same entry replaces its toast, not stacks one.
    fixture.deploy(&entry);

    assert_eq!(fixture.bench(), [entry], "the entry stays on the bench");
    assert_eq!(fixture.toasts(), 1);
    cx.update(|cx| {
          assert_eq!(fixture.view.read(cx).error,
                     None,
                     "the sidebar's error line is not where this goes");
      });
    assert_eq!(fixture.store.lock().agents().len(), before);
}

#[gpui_kit::test]
fn removing_a_stale_entry_prunes_it_and_closes_its_toast(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let entry = fixture.bench_stale();
    fixture.deploy(&entry);
    assert_eq!(fixture.toasts(), 1);

    fixture.window.update(|window, cx| {
                      super::missing_folder::remove_missing_bench_entry(entry.id, window, cx);
                  });

    assert_eq!(fixture.bench(), []);
    assert_eq!(fixture.toasts(), 0);
}

#[gpui_kit::test]
fn choosing_a_folder_records_it_and_deploys_from_there(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let entry = fixture.bench_stale();
    fixture.deploy(&entry);
    let folder = fixture.folder.path().to_path_buf();

    fixture.view
           .update_in(&mut fixture.window, |view, window, cx| {
               view.relocate_bench_entry(entry.clone(), &folder, window, cx);
           });

    let bench = fixture.bench();
    assert_eq!(bench.len(), 1);
    assert_eq!(bench[0].folder, folder.to_string_lossy());
    assert_eq!(fixture.toasts(), 0);
    let created = cx.update(|cx| fixture.view.read(cx).selected_agent)
                    .expect("the relocated entry deploys and is selected");
    assert_eq!(fixture.store.lock().agent(created).unwrap().name, "Gone");
}

#[gpui_kit::test]
fn a_failed_relocation_deploys_nothing_and_keeps_the_toast(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let entry = fixture.bench_stale();
    fixture.deploy(&entry);
    // Broken only now, with the entry on the bench.
    fixture.break_store();
    let before = fixture.store.lock().agents().len();
    let folder = fixture.folder.path().to_path_buf();

    fixture.view
           .update_in(&mut fixture.window, |view, window, cx| {
               view.relocate_bench_entry(entry.clone(), &folder, window, cx);
           });

    assert_eq!(fixture.store.lock().agents().len(), before);
    assert_eq!(fixture.toasts(),
               2,
               "the missing-folder toast stays, beside the write failure's");
}

/// The entry was removed elsewhere (the Bench window, the popover) while its
/// toast was open: Choose Folder… closes the toast and deploys nothing.
#[gpui_kit::test]
fn relocating_an_entry_removed_meanwhile_deploys_nothing(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let entry = fixture.bench_stale();
    fixture.deploy(&entry);
    fixture.window.update(|_, cx| {
                      settings_global::write_persisting(cx, |settings| {
                          settings.remove_bench_agent(entry.id)
                      }).unwrap();
                  });
    let before = fixture.store.lock().agents().len();
    let folder = fixture.folder.path().to_path_buf();

    fixture.view
           .update_in(&mut fixture.window, |view, window, cx| {
               view.relocate_bench_entry(entry.clone(), &folder, window, cx);
           });

    assert_eq!(fixture.store.lock().agents().len(), before);
    assert_eq!(fixture.bench(), [], "nothing is put back on the bench");
    assert_eq!(fixture.toasts(), 0, "the toast has nothing left to fix");
}

#[gpui_kit::test]
fn a_failed_remove_keeps_the_entry_and_its_toast(cx: &mut TestAppContext) {
    let mut fixture = open_window(cx, false);
    let entry = fixture.bench_stale();
    fixture.deploy(&entry);
    fixture.break_store();

    fixture.window.update(|window, cx| {
                      super::missing_folder::remove_missing_bench_entry(entry.id, window, cx);
                  });

    assert_eq!(fixture.toasts(),
               2,
               "the missing-folder toast stays, beside the write failure's");
}

#[test]
fn the_toast_text_resolves_and_names_the_entry() {
    for key in ["sidebar.bench_missing.title",
                "sidebar.bench_missing.choose",
                "sidebar.bench_missing.choose_prompt",
                "sidebar.bench_missing.remove"]
    {
        assert_ne!(knot_core::l10n::t(key), key, "{key} resolves");
    }
    let message = knot_core::l10n::t_with("sidebar.bench_missing.message",
                                          &[("name", "Gone"), ("folder", "/not/here")]);
    assert!(message.contains("Gone") && message.contains("/not/here"),
            "{message}");
    let failed = knot_core::l10n::t_with("sidebar.bench_missing.write_failed",
                                         &[("error", "disk full")]);
    assert!(failed.contains("disk full"), "{failed}");
}
