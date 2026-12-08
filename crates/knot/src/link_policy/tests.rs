//! Which clicked links Knot opens.

use gpui_kit::ClickEvent;
use gpui_kit::KeyboardClickEvent;
use gpui_kit::MouseButton;
use gpui_kit::MouseClickEvent;
use gpui_kit::MouseUpEvent;

use super::{ClickOutcome, click_outcome, is_web_url};

fn mouse(button: MouseButton) -> ClickEvent {
    ClickEvent::Mouse(MouseClickEvent { up: MouseUpEvent { button,
                                                           ..Default::default() },
                                        ..Default::default() })
}

#[test]
fn web_links_with_a_host_open() {
    for url in ["https://github.com/pilgrimagesoftware/Knot-App/pull/1",
                "http://localhost:8080/health",
                "HTTPS://Example.com",
                "https://user:secret@example.com/path",
                "https://[::1]:8443/",
                "https://example.com?q=1#top"]
    {
        assert!(is_web_url(url), "{url} should open");
    }
}

#[test]
fn every_other_scheme_is_refused() {
    for url in ["file:///tmp/x.command",
                "FILE:///Applications/Calculator.app",
                "vscode://file/etc/passwd",
                "x-apple.systempreferences:com.apple.preference.security",
                "javascript:alert(1)",
                "mailto:someone@example.com",
                "ftp://example.com/file",
                "/tmp/x.command",
                "relative/path",
                "-a Terminal",
                ""]
    {
        assert!(!is_web_url(url), "{url} should be refused");
    }
}

#[test]
fn a_web_scheme_without_a_host_is_refused() {
    for url in ["https:",
                "https:/example.com",
                "https:///etc/passwd",
                "http://@/",
                "https://:80/",
                "https://[]/"]
    {
        assert!(!is_web_url(url), "{url} should be refused");
    }
}

#[test]
fn whitespace_or_control_characters_are_refused() {
    for url in ["https://example.com/a b",
                "https://example.com\n/../file",
                "https://exa\u{7}mple.com",
                " https://example.com"]
    {
        assert!(!is_web_url(url), "{url:?} should be refused");
    }
}

#[test]
fn the_link_keys_resolve_and_keep_the_address() {
    let refused = knot_core::l10n::t_with("markdown.link_refused", &[("url", "file:///tmp/x")]);
    assert_ne!(refused, "markdown.link_refused");
    assert!(refused.contains("file:///tmp/x"));
}

#[test]
fn a_click_opens_a_web_link_and_refuses_anything_else() {
    let left = mouse(MouseButton::Left);
    assert_eq!(click_outcome("https://example.com", &left),
               ClickOutcome::Open);
    assert_eq!(click_outcome("file:///tmp/x.command", &left),
               ClickOutcome::Refuse);
    assert_eq!(click_outcome("file:///tmp/x.command", &mouse(MouseButton::Middle)),
               ClickOutcome::Refuse);
    let key = ClickEvent::Keyboard(KeyboardClickEvent::default());
    assert_eq!(click_outcome("vscode://file/x", &key), ClickOutcome::Refuse);
}

#[test]
fn a_right_click_on_a_link_does_nothing() {
    assert_eq!(click_outcome("https://example.com", &mouse(MouseButton::Right)),
               ClickOutcome::Ignore);
}

/// A right-to-left override or a zero-width space can make an address read
/// as somewhere it does not go; such a link is refused, not opened.
#[test]
fn invisible_or_reordering_characters_are_refused() {
    for url in ["https://example.com/\u{202e}fdp.exe",
                "https://exa\u{200b}mple.com/",
                "https://example.com/?q=\u{2066}x\u{2069}",
                "https://\u{feff}example.com/"]
    {
        assert!(!is_web_url(url), "{url:?}");
    }
    assert!(is_web_url("https://example.com/naïve/日本"),
            "ordinary non-ASCII text is not hidden");
}
