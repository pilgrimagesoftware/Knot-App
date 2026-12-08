//! The badge an open pull request's row carries when it cannot merge as it
//! stands because of its branch (#547): **Conflicts** when it conflicts with
//! its base, **Behind** when its base has moved on.
//!
//! The row's colour already says "cannot land", but a conflict and every
//! other block (a draft, red checks, a required review) share it, and a
//! conflict is the one the author has to fix in the branch. So it gets a
//! word, a tooltip saying what to do, and the danger colour. Behind comes
//! with it because the forge already reports it and it, too, is fixed in the
//! branch. Nothing else gets a badge: those states have the checks line, the
//! draft icon, or the forge's own review page.
//!
//! Mergeability GitHub has not computed yet ([`Mergeability::Unknown`]) gets
//! no badge either way - neither a conflict nor a clean bill. The state is
//! fetched again on the cache's normal refresh, which answers it.

use gpui_kit::assets::IconName;
use gpui_kit::base::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};
use knot_forge::{Mergeability, PullRequestStatus};

use crate::workspace_window::WorkspaceWindow;

/// What an open pull request's branch needs before it can merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MergeBadge {
    /// It conflicts with its base branch.
    Conflicts,
    /// Its base branch has commits it does not.
    Behind,
}

impl MergeBadge {
    /// The badge for a pull request in `status` whose mergeability is
    /// `mergeable`, if it gets one. `None` for one that is merged, closed or
    /// not fetched yet, whatever the mergeability says.
    pub(super) fn of(status: Option<PullRequestStatus>, mergeable: Mergeability) -> Option<Self> {
        if !status?.is_open() {
            return None;
        }
        match mergeable {
            Mergeability::Conflicting => Some(Self::Conflicts),
            Mergeability::Behind => Some(Self::Behind),
            Mergeability::Mergeable
            | Mergeability::Blocked
            | Mergeability::ChecksRunning
            | Mergeability::Unknown => None,
        }
    }

    pub(super) fn label_key(self) -> &'static str {
        match self {
            Self::Conflicts => "pull_requests.conflicts",
            Self::Behind => "pull_requests.behind",
        }
    }

    pub(super) fn tooltip_key(self) -> &'static str {
        match self {
            Self::Conflicts => "pull_requests.conflicts_tooltip",
            Self::Behind => "pull_requests.behind_tooltip",
        }
    }

    /// The badge on the row for the pull request at `url`.
    pub(super) fn render(self, url: &str, cx: &Context<WorkspaceWindow>) -> impl IntoElement {
        let palette = crate::status_palette::status_palette(cx);
        let (color, icon) = match self {
            Self::Conflicts => (cx.theme().danger, Some(IconName::TriangleAlert)),
            Self::Behind => (gpui_kit::rgb(palette.pull_request_behind).into(), None),
        };
        let tooltip = self.tooltip_key();
        let selector = format!("pull-request-merge-badge-{}-{url}", self.label_key());
        h_flex().id(gpui_kit::SharedString::from(format!("merge-badge-{url}")))
                .debug_selector(move || selector.clone())
                .flex_shrink_0()
                .gap_1()
                .items_center()
                .px_1p5()
                .rounded_sm()
                .border_1()
                .border_color(color)
                .text_xs()
                .text_color(color)
                .children(icon.map(|icon| Icon::new(icon).xsmall().text_color(color)))
                .child(div().child(knot_core::l10n::t(self.label_key())))
                .tooltip(move |window, cx| {
                    Tooltip::new(knot_core::l10n::t(tooltip)).build(window, cx)
                })
    }
}

#[cfg(test)]
mod tests;
