//! Install in place (tasks 4.4 and 4.5, app side): Install, Install and
//! Restart through the quit warning, and the helper's report. The installer
//! records what it's asked; the file work is `knot_update::install`'s, tested
//! there.

use gpui_kit::component::{Root, WindowExt};
use gpui_kit::{
    AnyWindowHandle, AppContext, BorrowAppContext, Context, IntoElement, Render, Window, div,
};
use knot_agents::{AgentState, AgentStore, CreateOptions};

use super::*;
use crate::app_updates::log::take_for_test;
#[cfg(target_os = "macos")]
use crate::app_updates::replace::show_last_update;
use crate::app_updates::replace::{install_and_restart, prepare_install};
use crate::app_updates::state::{Installer, Staged};
use crate::quit_guard::QuitGuard;
use crate::tests::support::opened;

/// Prepares with a queued result; records helper launches.
struct FakeInstaller {
    prepared:     Mutex<Option<knot_update::Result<Staged>>>,
    launched:     Mutex<Vec<Staged>>,
    launch_fails: bool,
}

impl FakeInstaller {
    fn new(prepared: knot_update::Result<Staged>) -> Arc<Self> {
        Arc::new(Self { prepared:     Mutex::new(Some(prepared)),
                        launched:     Mutex::new(Vec::new()),
                        launch_fails: false, })
    }
}

impl Installer for FakeInstaller {
    fn prepare(&self, _: &knot_update::Checked) -> knot_update::Result<Staged> {
        self.prepared.lock().take().expect("prepared once")
    }

    fn launch_helper(&self, staged: &Staged) -> std::io::Result<()> {
        if self.launch_fails {
            return Err(std::io::Error::other("no helper"));
        }
        self.launched.lock().push(staged.clone());
        Ok(())
    }
}

fn staged(dir: &TempDir) -> Staged {
    let staging = dir.path().join(".Knot.app.update-1.47.0");
    std::fs::create_dir(&staging).expect("staging");
    Staged { staging,
             version: v("1.47.0") }
}

/// An updater offering 1.47.0 to 1.46.1, installing through `installer`.
fn offering(cx: &mut TestAppContext, installer: Arc<FakeInstaller>) -> Harness {
    let harness = app(cx, |_| {});
    let shared: Arc<dyn Installer> = installer;
    cx.update(|cx| {
          cx.update_global::<AppUpdates, _>(|updates, _| {
                updates.install = crate::app_updates::InstallMethod::InPlace;
                updates.installer = Some(shared);
            });
          record(cx, Trigger::User, Ok(checked("1.46.1", "1.47.0", &[])));
      });
    harness
}

fn state(cx: &mut TestAppContext) -> UpdateState {
    cx.update(|cx| cx.global::<AppUpdates>().state().clone())
}

fn prepare(cx: &mut TestAppContext) {
    cx.update(prepare_install);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn install_stages_the_offer_and_is_busy_meanwhile(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("temp dir");
    let _harness = offering(cx, FakeInstaller::new(Ok(staged(&dir))));
    cx.update(prepare_install);
    assert!(matches!(state(cx), UpdateState::Preparing(_)));
    assert!(cx.update(|cx| cx.global::<AppUpdates>().busy()));
    cx.run_until_parked();
    assert!(matches!(state(cx), UpdateState::Ready { staged, .. } if staged.version == v("1.47.0")));
    assert!(take_for_test().iter()
                           .any(|line| line.starts_with("1.47.0 is staged")));
    assert!(!cx.update(|cx| cx.global::<AppUpdates>().may_check()),
            "a check would forget the staged update");
}

#[gpui_kit::test]
fn a_refused_install_reports_why(cx: &mut TestAppContext) {
    let refused = UpdateError::NotWritable { path: "/Applications".into(), };
    let _harness = offering(cx, FakeInstaller::new(Err(refused)));
    prepare(cx);
    assert!(matches!(state(cx), UpdateState::InstallFailed(reason) if reason.contains("/Applications")));
    assert!(take_for_test().iter()
                           .any(|line| line.starts_with("the install failed")));
}

#[gpui_kit::test]
fn restarting_with_nothing_working_starts_the_helper(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("temp dir");
    let installer = FakeInstaller::new(Ok(staged(&dir)));
    let _harness = offering(cx, installer.clone());
    prepare(cx);
    cx.update(install_and_restart);
    assert_eq!(installer.launched.lock().len(), 1);
    assert!(take_for_test().contains(&"restarting into 1.47.0".to_owned()));
}

#[gpui_kit::test]
fn a_helper_that_wont_start_keeps_knot_running(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("temp dir");
    let installer = Arc::new(FakeInstaller { launch_fails: true,
                                             ..Arc::into_inner(FakeInstaller::new(Ok(staged(&dir))))
                                                 .expect("sole owner") });
    let _harness = offering(cx, installer);
    prepare(cx);
    cx.update(install_and_restart);
    assert!(matches!(state(cx), UpdateState::InstallFailed(_)));
    assert!(take_for_test().iter()
                           .any(|line| line.contains("didn't start")));
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// One working agent behind the quit guard, and a window for its warning.
fn with_working_agent(cx: &mut TestAppContext) -> AnyWindowHandle {
    let mut store = AgentStore::new();
    let id = store.create("/tmp/working".to_owned(), CreateOptions::default());
    store.set_activated(id, true);
    store.set_state(id, AgentState::Running);
    let store = Arc::new(Mutex::new(store));
    opened(cx.update(|cx| {
                 cx.set_global(QuitGuard::new(store));
                 cx.open_window(gpui_kit::WindowOptions::default(), move |window, cx| {
                       let view = cx.new(|_| Blank);
                       cx.new(|cx| Root::new(view, window, cx))
                   })
             }),
           cx).into()
}

#[gpui_kit::test]
fn cancelling_the_quit_warning_cancels_the_install(cx: &mut TestAppContext) {
    let dir = TempDir::new().expect("temp dir");
    let installer = FakeInstaller::new(Ok(staged(&dir)));
    let _harness = offering(cx, installer.clone());
    prepare(cx);
    let window = with_working_agent(cx);
    cx.update(install_and_restart);
    cx.run_until_parked();
    assert!(window.update(cx, |_, window, cx| window.has_active_dialog(cx))
                  .expect("window"),
            "the quit warning comes first");
    window.update(cx, |_, window, cx| window.close_dialog(cx))
          .expect("window");
    cx.run_until_parked();
    assert_eq!(installer.launched.lock().len(), 0);
    assert!(matches!(state(cx), UpdateState::Ready { .. }));
    assert!(dir.path().join(".Knot.app.update-1.47.0").is_dir(),
            "staging was touched");
    // A later, ordinary quit isn't an install either.
    cx.update(|cx| {
          crate::quit_guard::set_confirmed_for_test(cx);
          crate::quit_guard::request_quit(cx);
      });
    assert_eq!(installer.launched.lock().len(), 0);
}

// Only macOS has a helper report to show.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn an_unreadable_report_is_shown_as_an_unfinished_update(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    let dir = TempDir::new().expect("temp dir");
    std::fs::write(dir.path().join(knot_update::consts::UPDATE_RESULT_FILE),
                   b"{\"version\": \"1.4").expect("write");
    let taken = knot_update::install::Report::take(dir.path()).expect("a report was left");
    cx.update(|cx| show_last_update(cx, taken));
    let unfinished = knot_core::l10n::t("update_window.unfinished");
    assert_ne!(unfinished, "update_window.unfinished", "the key resolves");
    assert!(matches!(state(cx), UpdateState::InstallFailed(reason) if reason == unfinished));
    assert!(take_for_test().iter()
                           .any(|line| line.starts_with("the last update didn't finish")));
}

// Only macOS has a helper report to show.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_successful_report_is_only_logged(cx: &mut TestAppContext) {
    let _harness = app(cx, |_| {});
    let before = state(cx);
    let report = knot_update::install::Report { version: v("1.47.0"),
                                                error:   None, };
    cx.update(|cx| show_last_update(cx, Ok(report)));
    assert!(!matches!(state(cx), UpdateState::InstallFailed(_)),
            "was {before:?}");
    assert!(take_for_test().contains(&"updated to 1.47.0".to_owned()));
}
