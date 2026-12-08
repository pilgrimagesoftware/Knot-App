//! The Conflicts and Behind badges in the real Pull Requests view (#547;
//! `pull-request-tracking`, "An open pull request says when its branch
//! needs work").
//!
//! The states are written straight into the window's cache, and the forge
//! probe is answered up front, so no `gh` runs.

use knot_forge::{ForgeAvailability, Mergeability, PullRequestState, PullRequestStatus};

use super::WorkspaceViewMode;
use super::changes_tab::ChangesTab;
use super::shortcuts_tests::window_with_agents;
use crate::pull_request_state::PullRequestLookup;

const CONFLICTING: &str = "https://github.com/acme/widget/pull/1";
const BEHIND: &str = "https://github.com/acme/widget/pull/2";
const MERGEABLE: &str = "https://github.com/acme/widget/pull/3";
const UNKNOWN: &str = "https://github.com/acme/widget/pull/4";
const MERGED: &str = "https://github.com/acme/widget/pull/5";

fn open(number: u64, mergeable: Mergeability) -> PullRequestState {
    PullRequestState { number: Some(number),
                       title: Some(format!("Change {number}")),
                       status: PullRequestStatus::Open,
                       checks: None,
                       mergeable,
                       merged_at: None }
}

#[gpui_kit::test]
fn only_a_conflicting_or_behind_open_pull_request_shows_a_badge(cx: &mut gpui_kit::TestAppContext) {
    let mut fixture = window_with_agents(1, cx);
    let agent = fixture.agents[0];
    let states = [(CONFLICTING, open(1, Mergeability::Conflicting)),
                  (BEHIND, open(2, Mergeability::Behind)),
                  (MERGEABLE, open(3, Mergeability::Mergeable)),
                  (UNKNOWN, open(4, Mergeability::Unknown)),
                  (MERGED,
                   PullRequestState { status: PullRequestStatus::Merged,
                                      // GitHub's answer for a merged one;
                                      // the badge must not trust it.
                                      ..open(5, Mergeability::Conflicting) })];
    fixture.view.update(&mut fixture.window, |view, cx| {
                    if let Some(writer) = view.forge_status.claim_probe(std::time::Duration::ZERO) {
                        writer.record(ForgeAvailability::Ready);
                    }
                    for (url, state) in states {
                        view.store.lock().record_pull_request(agent, url);
                        view.pull_request_states
                            .claim_refresh(url.to_owned(), std::time::Duration::ZERO)
                            .expect("nothing asked yet")
                            .record(PullRequestLookup::Known(state));
                    }
                    view.view_mode = WorkspaceViewMode::Changes;
                    view.changes_view.tab = ChangesTab::PullRequests;
                    cx.notify();
                });
    fixture.window.run_until_parked();

    let mut shown = |selector: &'static str| fixture.window.debug_bounds(selector).is_some();
    assert!(shown("pull-request-merge-badge-pull_requests.conflicts-https://github.com/acme/widget/pull/1"));
    assert!(shown("pull-request-merge-badge-pull_requests.behind-https://github.com/acme/widget/pull/2"));
    for url in [MERGEABLE, UNKNOWN, MERGED] {
        for key in ["pull_requests.conflicts", "pull_requests.behind"] {
            let selector: &'static str =
                Box::leak(format!("pull-request-merge-badge-{key}-{url}").into_boxed_str());
            assert!(!shown(selector), "{url} shows no {key} badge");
        }
    }
}
