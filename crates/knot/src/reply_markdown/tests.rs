use gpui_kit::AppContext;
use gpui_kit::TestAppContext;
use gpui_kit::component::text::TextViewState;

use super::own_line_code_spans;

const OPEN: &str = "`★ Insight ─────────────────────────────────────`";
const CLOSE: &str = "`─────────────────────────────────────────────────`";

/// The issue's block as Claude writes it: rules on their own lines, a list
/// between them, blank lines around the block.
fn insight_with_list() -> String {
    format!("Some text.\n\n{OPEN}\n- point one\n- point two\n{CLOSE}\n\nText after.\n")
}

/// The same with no blank lines around the rules and plain lines inside.
fn insight_tight() -> String {
    format!("Some text.\n{OPEN}\nline one\nline two\n{CLOSE}\nText after.\n")
}

/// The lines `source` renders as, through a real `TextViewState`.
fn rendered_lines(source: &str, cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| {
          gpui_kit::init(cx);
          let state = cx.new(|cx| TextViewState::markdown(source, cx));
          state.read(cx)
               .rendered_text()
               .as_str()
               .lines()
               .map(str::to_owned)
               .collect()
      })
}

/// A rule's text as it renders: the code span's content, without backticks.
fn rule(span: &str) -> String {
    span.trim_matches('`').to_owned()
}

/// The defect, pinned against the toolkit: without the fix, the closing rule
/// lands on the line before it. If this ever fails, the renderer has started
/// breaking lines itself and the fix may no longer be needed.
#[gpui_kit::test]
fn unfixed_the_closing_rule_joins_the_line_before_it(cx: &mut TestAppContext) {
    let lines = rendered_lines(&insight_with_list(), cx);
    assert!(lines.iter()
                 .any(|line| line.starts_with("point two") && line.contains(&rule(CLOSE))),
            "{lines:#?}");
}

#[gpui_kit::test]
fn each_rule_renders_on_its_own_line(cx: &mut TestAppContext) {
    for source in [insight_with_list(), insight_tight()] {
        let lines = rendered_lines(&own_line_code_spans(&source), cx);
        for span in [OPEN, CLOSE] {
            assert!(lines.contains(&rule(span)), "{span} alone:\n{lines:#?}");
        }
        assert!(lines.iter().any(|line| line == "Text after."),
                "the text after is not joined on:\n{lines:#?}");
    }
}

#[test]
fn the_list_block_gets_blank_lines_around_its_closing_rule() {
    assert_eq!(own_line_code_spans(&insight_with_list()),
               format!("Some text.\n\n{OPEN}\n\n- point one\n- point two\n\n{CLOSE}\n\nText after.\n"));
}

#[test]
fn the_tight_block_gets_blank_lines_around_both_rules() {
    assert_eq!(own_line_code_spans(&insight_tight()),
               format!("Some text.\n\n{OPEN}\n\nline one\nline two\n\n{CLOSE}\n\nText after.\n"));
}

/// What must not change: prose wrapped across lines, lists, code in a
/// sentence, and anything inside a code block.
#[test]
fn ordinary_markdown_is_left_alone() {
    for source in ["a paragraph\nwrapped across\nthree lines",
                   "- one\n- two\n  - nested",
                   "run `make test` now\nand then `make lint`",
                   "```\n`only code`\n```\nafter",
                   "~~~text\n`inside`\n~~~",
                   "    `indented code`",
                   "`a` and `b`",
                   "``",
                   "`unclosed span"]
    {
        assert!(matches!(own_line_code_spans(source), std::borrow::Cow::Borrowed(_)),
                "{source:?} changed to {:?}",
                own_line_code_spans(source));
    }
}

/// A backtick fence's info string cannot hold a backtick, so this line is a
/// code span, not the start of a code block that swallows the rest.
#[test]
fn a_triple_backtick_span_on_its_own_line_is_a_span() {
    assert_eq!(own_line_code_spans("text\n```x```\nmore"),
               "text\n\n```x```\n\nmore");
}

#[test]
fn a_span_written_with_double_backticks_counts() {
    assert_eq!(own_line_code_spans("text\n`` a ` b ``\nmore"),
               "text\n\n`` a ` b ``\n\nmore");
}

/// A reply streams in: the rule arriving as the last, unfinished line is set
/// apart from the line above, and nothing is added after it yet.
#[test]
fn a_rule_still_streaming_in_is_set_apart_from_the_line_above() {
    let streamed = format!("- point two\n{CLOSE}");
    assert_eq!(own_line_code_spans(&streamed),
               format!("- point two\n\n{CLOSE}"));
}

#[test]
fn crlf_line_endings_are_kept() {
    assert_eq!(own_line_code_spans("text\r\n`rule`\r\nmore\r\n"),
               "text\r\n\n`rule`\r\n\nmore\r\n");
}

/// Four spaces or more is code, or a nested list's text, and is left as it
/// is - with neighbours on both sides, so a blank line would show.
#[test]
fn a_span_line_indented_four_spaces_or_more_is_left_alone() {
    for source in ["A paragraph.\n\n    let x = 1;\n    `only code`\n    let y = 2;\n\nafter",
                   "- outer\n  - inner\n    text\n    `rule`\n    more",
                   "- outer\n  - inner\n     `rule`\n     more"]
    {
        assert!(matches!(own_line_code_spans(source), std::borrow::Cow::Borrowed(_)),
                "{source:?} changed to {:?}",
                own_line_code_spans(source));
    }
}

/// Up to three spaces is still a line of its own, and is set apart.
#[test]
fn a_span_line_indented_three_spaces_is_set_apart() {
    assert_eq!(own_line_code_spans("text\n   `rule`\nmore"),
               "text\n\n   `rule`\n\nmore");
}

/// #579: a line that starts with a backtick and ends inside a multi-byte
/// char cut that char when the closing run was sliced off by byte count,
/// which aborted the app on the render path. Each is returned unchanged.
#[test]
fn a_line_ending_in_a_multi_byte_char_does_not_panic() {
    for line in ["`a é", "`😀", "``é", "`─", "— `x`", "`x`—", "   `★", "```é", "~~~😀", "`é` é"]
    {
        for source in [line.to_owned(), format!("text\n{line}\nmore\n")] {
            assert!(matches!(own_line_code_spans(&source), std::borrow::Cow::Borrowed(_)),
                    "{source:?} changed to {:?}",
                    own_line_code_spans(&source));
        }
    }
}

/// Non-ASCII inside a span still makes it a span of its own.
#[test]
fn a_span_holding_multi_byte_chars_is_set_apart() {
    assert_eq!(own_line_code_spans("text\n`é`\nmore"),
               "text\n\n`é`\n\nmore");
    assert_eq!(own_line_code_spans("text\n``😀 ` ★``\nmore"),
               "text\n\n``😀 ` ★``\n\nmore");
}

proptest::proptest! {
    /// No reply text panics the render path, whatever it holds (#579).
    #[test]
    fn any_text_is_handled_without_panicking(text in "(\\PC|[`~ \t\n\r]){0,64}") {
        let _ = own_line_code_spans(&text);
    }

    /// Lines built around backtick runs and multi-byte chars, the shapes the
    /// span and fence checks slice, are handled without panicking.
    #[test]
    fn backtick_lines_are_handled_without_panicking(
        lines in proptest::collection::vec("[ \t]{0,5}[`~]{0,4}[a é😀─`~]{0,6}[`~]{0,4}[ é]{0,2}", 1..8)
    ) {
        let _ = own_line_code_spans(&lines.join("\n"));
    }
}
