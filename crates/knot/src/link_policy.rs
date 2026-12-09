//! Which links Knot opens when one is clicked in rendered Markdown - an
//! agent's reply, the Markdown pane, the artifact panel.
//!
//! Only web links: `http` or `https` with a host. Everything else - a
//! `file:` URL, an application's custom scheme, a bare path - is refused
//! with a notification showing the address, never handed to the system to
//! open. The text of a reply is the agent's, so a link in it is the agent's
//! choice of what to launch, and opening a local file or another app's URL
//! scheme on one click is more than following a link.
//!
//! A web link opens the way gpui-kit's default handler opened every link,
//! through the platform's opener. [`crate::open_in::open_url`] applies the
//! same check, so a link that reaches it some other way is refused there too.

use gpui_kit::App;
use gpui_kit::ClickEvent;
use gpui_kit::MouseButton;
use gpui_kit::SharedString;
use gpui_kit::Window;
use gpui_kit::component::WindowExt;
use gpui_kit::component::notification::Notification;

/// Whether `url` is a web link Knot may open: an `http` or `https` URL, in
/// any letter case, with a non-empty host and nothing in it that a browser
/// would not keep in an address, or that would show differently from what
/// it is: whitespace, control characters, and the invisible and
/// reordering characters [`knot_git::visible`] writes out (bidirectional
/// overrides, zero-width characters).
pub(crate) fn is_web_url(url: &str) -> bool {
    if url.chars().any(char::is_whitespace) || knot_git::has_hidden_text(url) {
        return false;
    }
    let Some((scheme, rest)) = url.split_once(':')
    else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let Some(after_slashes) = rest.strip_prefix("//")
    else {
        return false;
    };
    let authority = after_slashes.split(['/', '?', '#'])
                                 .next()
                                 .unwrap_or_default();
    // Credentials before an `@` are not the host.
    let host_and_port = authority.rsplit('@').next().unwrap_or_default();
    let host = if host_and_port.starts_with('[') {
        // An IPv6 literal: `[::1]:8080`.
        host_and_port.split(']')
                     .next()
                     .unwrap_or_default()
                     .trim_start_matches('[')
    }
    else {
        host_and_port.split(':').next().unwrap_or_default()
    };
    !host.is_empty()
}

/// What a click on a link does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClickOutcome {
    /// Not a click that follows links - a right click, a long press.
    Ignore,
    /// A web link: opened in the user's browser.
    Open,
    /// Anything else: not opened, and the user is told so.
    Refuse,
}

/// What a click on `url` does. A click follows a link when it is the primary
/// or middle button, a key press, or a tap that was not a long press - what
/// gpui-kit's own link handling followed before Knot took it over.
pub(crate) fn click_outcome(url: &str, event: &ClickEvent) -> ClickOutcome {
    let follows = match event {
        ClickEvent::Mouse(click) => {
            matches!(click.up.button, MouseButton::Left | MouseButton::Middle)
        }
        ClickEvent::Keyboard(_) => true,
        ClickEvent::Touch(click) => !click.long_press,
    };
    if !follows {
        ClickOutcome::Ignore
    }
    else if is_web_url(url) {
        ClickOutcome::Open
    }
    else {
        ClickOutcome::Refuse
    }
}

/// The link handler every Markdown view is built with: opens `url` if it is
/// a web link, and otherwise says it was not opened and what it was.
pub(crate) fn open_link(url: &SharedString, event: &ClickEvent, window: &mut Window, cx: &mut App) {
    match click_outcome(url, event) {
        ClickOutcome::Ignore => {}
        // The platform's own opener, as gpui-kit's default handler used:
        // the browser the user chose, without a process of Knot's own.
        ClickOutcome::Open => cx.open_url(url),
        ClickOutcome::Refuse => {
            let shown = knot_git::visible(url);
            window.push_notification(Notification::warning(knot_core::l10n::t_with("markdown.link_refused",
                                                                                 &[("url", &shown)])),
                                     cx);
        }
    }
}

#[cfg(test)]
mod tests;
