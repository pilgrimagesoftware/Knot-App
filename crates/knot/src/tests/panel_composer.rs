//! What the panel composer does before the rich-input change touches it.
//!
//! These are the behaviours the `Textarea` -> `Editor` migration has to
//! preserve (`openspec/changes/rich-prompt-composer`, "The composer stays a
//! composer"), written against the production constructor rather than
//! against a hand-built entity, so the swap is exercised where it happens
//! rather than where a test happens to duplicate it.
//!
//! Two of the behaviours the change names are already pinned elsewhere and
//! are not repeated here: focus on selecting a Panel-mode agent is
//! [`super::composer_focus`], and the lookup's own keys are
//! [`super::panel_lookup`].
//!
//! Since the swap to `EditorState`, this module also carries
//! `panel-rich-input`'s "The composer stays a composer" - the guard that
//! the widget underneath is an editor and the thing on screen is not.

use gpui_kit::AppContext;
use gpui_kit::Context;
use gpui_kit::Entity;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Render;
use gpui_kit::Styled;
use gpui_kit::TestAppContext;
use gpui_kit::VisualTestContext;
use gpui_kit::Window;
use gpui_kit::WindowOptions;
use gpui_kit::component::Root;
use gpui_kit::div;

use crate::composer_scan::Construct;
use crate::composer_style::ComposerStyling;
use crate::composer_style::Palette;
use crate::tests::support::Slot;
use crate::tests::support::opened;
use crate::workspace_window::panel::prompt::PANEL_INPUT_ROWS_COLLAPSED;
use crate::workspace_window::panel::prompt::PANEL_INPUT_ROWS_EXPANDED;
use crate::workspace_window::panel::prompt::PanelInput;
use crate::workspace_window::panel::prompt::PanelInputState;
use crate::workspace_window::panel::prompt::new_panel_input;
use crate::workspace_window::panel::prompt::panel_input_max_rows;
use crate::workspace_window::panel::prompt::sends_on;
use crate::workspace_window::panel::reply::insert_reply_quote;

/// A window holding just the composer.
///
/// The composer has to be drawn and focused for a keystroke to reach it at
/// all: the input's key bindings live in its own key context, so a state
/// entity with no element on screen sees nothing. What sends is
/// the window's business, tested there
/// (`workspace_window::panel::send_key_tests`).
struct ComposerProbe {
    input: Entity<PanelInputState>,
}

impl Render for ComposerProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
             .child(PanelInput::new(&self.input).w_full())
    }
}

/// A focused composer built the way the window builds it.
fn composer(cx: &mut TestAppContext) -> (VisualTestContext, Entity<PanelInputState>) {
    let input = Slot::new();
    let input_slot = input.clone();
    let window = opened(cx.update(|cx| {
                              gpui_kit::init(cx);
                              cx.open_window(WindowOptions::default(), move |window, cx| {
                                    let input =
                                        new_panel_input(panel_input_max_rows(false), window, cx);
                                    input_slot.set(input.clone());
                                    let view = cx.new(|_| ComposerProbe { input });
                                    cx.new(|cx| Root::new(view, window, cx))
                                })
                          }),
                        cx);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let input = input.take();
    input.update_in(&mut cx, |state, window, cx| state.focus(window, cx));
    cx.run_until_parked();
    (cx, input)
}

/// The composer's text, as the agent would receive it.
fn value(cx: &mut VisualTestContext, input: &Entity<PanelInputState>) -> String {
    cx.update(|_, cx| input.read(cx).value().to_string())
}

/// The send chord itself, which is the predicate and nothing else.
#[test]
fn the_send_chord_follows_the_setting() {
    assert!(sends_on(false, false),
            "Enter sends when the setting is off");
    assert!(!sends_on(false, true),
            "Shift+Enter is the newline when the setting is off");
    assert!(sends_on(true, true),
            "Shift+Enter sends when the setting is on");
    assert!(!sends_on(true, false),
            "Enter is the newline when the setting is on");
}

/// Ordinary characters reach the buffer.
#[gpui_kit::test]
fn typing_reaches_the_buffer(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    cx.simulate_keystrokes("h i");
    cx.run_until_parked();

    assert_eq!(value(&mut cx, &input), "hi");
}

/// The expand control re-issues the auto-grow bound, so collapsed and
/// expanded have to resolve to the two different constants - the one
/// decision both the constructor and the toggle read.
///
/// The bound is asserted at its source rather than read back off the
/// entity: `max_rows()` is `pub(super)` in `gpui-base`, so the live value
/// is not observable from here.
///
/// The ordering check is a `const` block because both sides are constants:
/// expanded has to be the larger of the two, or the control reads
/// backwards.
#[test]
fn expanding_and_collapsing_pick_the_two_row_bounds() {
    assert_eq!(panel_input_max_rows(false), PANEL_INPUT_ROWS_COLLAPSED);
    assert_eq!(panel_input_max_rows(true), PANEL_INPUT_ROWS_EXPANDED);
    const { assert!(PANEL_INPUT_ROWS_COLLAPSED < PANEL_INPUT_ROWS_EXPANDED) };
}

/// A composer is an editor that is not laid out as one, and the whole of
/// "no line numbers, no gutter, no indent guides, no fold controls" rests
/// on that: every one of them is a field of `LayoutMode::CodeEditor`, which
/// [`new_panel_input`] leaves by calling `auto_grow` last.
///
/// `is_code_editor()` cannot be asked - it answers from the mode *marker*,
/// so it is `true` for any `EditorState` however it is laid out. What the
/// layout decides is observable through behaviour instead, which is what
/// the tests below do.
#[gpui_kit::test]
fn the_composer_is_an_editor_that_is_not_laid_out_as_one(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    assert!(cx.update(|_, cx| input.read(cx).is_code_editor()),
            "the state is an EditorState - that is what carries decorations, and the reason for \
             the swap");
    assert!(cx.update(|_, cx| input.read(cx).is_multi_line()),
            "and it is multi-line, which is what makes the row sizing apply at all");
}

/// `panel-rich-input`: "A bracket is not auto-closed".
///
/// Auto-closing is keyed to the layout (`LayoutMode::is_auto_close`), so
/// leaving the code-editor layout is what turns it off - no flag is set.
#[gpui_kit::test]
fn typing_an_opening_bracket_leaves_it_alone(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    cx.simulate_keystrokes("(");
    cx.run_until_parked();

    assert_eq!(value(&mut cx, &input),
               "(",
               "a composer that closes brackets is a code editor wearing a composer's layout");
}

/// `panel-rich-input`: the composer must not "re-indent on newline".
///
/// This one is not free. `enter()` upstream decides to indent from
/// `self.is_code_editor()` - the mode marker, not the layout - so before
/// the fork's second commit a newline here inherited the previous line's
/// indent, and `"    indented"` became `"    indented\n    "`. The fork
/// keys it to the layout, like the auto-close beside it; this is what says
/// so, and what fails if a bump loses that commit.
#[gpui_kit::test]
fn a_newline_does_not_inherit_the_previous_lines_indent(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    input.update_in(&mut cx, |state, window, cx| {
             state.set_value("    indented", window, cx);
             let end = state.value().len();
             state.set_selected_range(end..end, cx);
         });
    cx.run_until_parked();

    cx.simulate_keystrokes("shift-enter");
    cx.run_until_parked();

    assert_eq!(value(&mut cx, &input),
               "    indented\n",
               "the newline is bare - a prompt is prose, and what the user typed is what the \
                agent receives");
}

/// A prompt is written left to right and wrapped, not scrolled sideways.
/// Soft wrap is `gpui-base`'s default for a multi-line input and the
/// composer never turns it off; this is the guard on that default.
#[gpui_kit::test]
fn a_long_line_is_not_turned_into_a_horizontal_scroll(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    let long = "wrap ".repeat(200);
    input.update_in(&mut cx, |state, window, cx| {
             state.set_value(long.clone(), window, cx);
         });
    cx.run_until_parked();

    assert_eq!(value(&mut cx, &input),
               long,
               "wrapping is presentation: the buffer holds one line however it is drawn");
}

/// The styling for a composer holding `text`, and the composer itself.
///
/// Built the way the window builds it: the text is in the buffer *before*
/// the styling exists, which is the shape a restored draft arrives in.
fn styled(cx: &mut TestAppContext, text: &str)
          -> (VisualTestContext, Entity<PanelInputState>, ComposerStyling) {
    let (mut cx, input) = composer(cx);
    let text = text.to_string();
    input.update_in(&mut cx, |state, window, cx| {
             state.set_value(text, window, cx)
         });
    cx.run_until_parked();
    let styling = cx.update(|_, cx| {
                        let palette = Palette::of(cx);
                        ComposerStyling::new(&input,
                                             &[],
                                             palette,
                                             knot_core::agent_type::Invocation::SLASH,
                                             cx)
                    });
    (cx, input, styling)
}

/// Which constructs the styling currently paints.
fn constructs(styling: &ComposerStyling) -> Vec<Construct> {
    let mut found: Vec<Construct> = styling.spans().iter().map(|span| span.construct).collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// `panel-rich-input`: "A restored draft is styled" - without the user
/// editing it, which is what makes this a test about arrival rather than
/// about change.
#[gpui_kit::test]
fn a_restored_draft_is_styled_on_arrival(cx: &mut TestAppContext) {
    let (_cx, _input, styling) = styled(cx, "# Plan\n\nSend `make lint` and **fix** it.");

    assert_eq!(constructs(&styling),
               vec![Construct::Strong, Construct::InlineCode, Construct::Heading],
               "every construct in the restored text should be styled with no edit to trigger it");
}

/// `panel-rich-input`: "Styling survives every way the composer changes".
///
/// Typing, a multi-line paste and a cut are all one path - the buffer
/// changed - so what this checks is that the path is actually taken and
/// lands on the same answer a fresh scan would.
#[gpui_kit::test]
fn styling_follows_the_buffer_however_it_changes(cx: &mut TestAppContext) {
    let (mut cx, input, mut styling) = styled(cx, "plain prose");
    assert!(constructs(&styling).is_empty(),
            "the fixture starts unstyled");

    // Typed.
    cx.simulate_keystrokes("space * a *");
    cx.run_until_parked();
    let changed = cx.update(|_, cx| styling.on_change(&input, &[], cx));
    assert!(changed,
            "typing changed the buffer, so it has to have restyled");
    assert_eq!(constructs(&styling), vec![Construct::Emphasis]);

    // Pasted, as a whole document arriving at once.
    input.update_in(&mut cx, |state, window, cx| {
             state.set_value("## Title\n\n- one\n\n```\ncode\n```".to_string(),
                             window,
                             cx);
         });
    cx.run_until_parked();
    cx.update(|_, cx| styling.on_change(&input, &[], cx));
    assert_eq!(constructs(&styling),
               vec![Construct::CodeFence,
                    Construct::Heading,
                    Construct::ListMarker],
               "a pasted document is styled as though it had been typed");

    // Cut back to nothing.
    input.update_in(&mut cx, |state, window, cx| {
             state.set_value(String::new(), window, cx);
         });
    cx.run_until_parked();
    cx.update(|_, cx| styling.on_change(&input, &[], cx));
    assert!(constructs(&styling).is_empty(),
            "an emptied buffer keeps no spans from what used to be in it");
}

/// A buffer that did not change must not cost a rescan - this is the
/// guard on the composer re-rendering per keystroke.
#[gpui_kit::test]
fn an_unchanged_buffer_is_not_restyled(cx: &mut TestAppContext) {
    let (mut cx, input, mut styling) = styled(cx, "**unchanged**");

    let changed = cx.update(|_, cx| styling.on_change(&input, &[], cx));

    assert!(!changed,
            "nothing changed, so nothing should have been repainted");
}

/// `panel-rich-input`: "Styling never changes the text".
///
/// The strongest form available without a live agent: the buffer is
/// compared byte for byte across a full styling pass, markers included.
/// That the *agent* receives it unchanged follows from `send_panel_prompt`
/// reading this same value, and is walked through by hand in a debug
/// build.
#[gpui_kit::test]
fn styling_leaves_the_buffer_byte_identical(cx: &mut TestAppContext) {
    let original = "# Heading\n\n**ship it** with `code`, a [link](a.md) and /review @lib.rs";
    let (mut cx, input, mut styling) = styled(cx, original);

    assert!(!constructs(&styling).is_empty(),
            "the fixture has to be styled, or this is vacuous");

    cx.update(|_, cx| styling.on_change(&input, &[], cx));
    let after = value(&mut cx, &input);

    assert_eq!(after, original,
               "styling is presentation: not one marker character may be added, removed or moved");
}

/// An appearance switch repaints without touching the spans, which is what
/// lets it hang off the frame GPUI already draws.
#[gpui_kit::test]
fn an_appearance_switch_repaints_without_rescanning(cx: &mut TestAppContext) {
    let (mut cx, _input, mut styling) = styled(cx, "**ship it**");
    let before = styling.spans().to_vec();

    let same = cx.update(|_, cx| {
                     let palette = Palette::of(cx);
                     styling.on_palette(palette, cx)
                 });
    assert!(!same, "the same palette is not a repaint");

    let flipped = cx.update(|_, cx| {
                        let mut palette = Palette::of(cx);
                        palette.is_dark = !palette.is_dark;
                        palette.foreground = gpui_kit::hsla(0.5, 0.5, 0.5, 1.);
                        styling.on_palette(palette, cx)
                    });

    assert!(flipped, "a different appearance has to repaint");
    assert_eq!(styling.spans(),
               before,
               "the spans do not depend on the theme, so a repaint must not have moved them");
}

/// Reply (#559): the quote goes in, and what the user types next lands on
/// the line below it - the caret is at the end and the composer has focus.
/// Typed rather than read off `cursor()`, because typing is what the
/// requirement is about.
#[gpui_kit::test]
fn a_reply_quotes_the_response_and_types_below_it(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    input.update_in(&mut cx, |state, window, cx| {
             insert_reply_quote(state, "first line\nsecond line", window, cx);
         });
    cx.run_until_parked();
    cx.simulate_input("my reply");
    cx.run_until_parked();

    assert_eq!(value(&mut cx, &input),
               "> first line\n> second line\n\nmy reply");
}

/// A draft the user had begun is kept, with the quote a paragraph below it.
#[gpui_kit::test]
fn a_reply_keeps_the_draft_already_in_the_composer(cx: &mut TestAppContext) {
    let (mut cx, input) = composer(cx);

    input.update_in(&mut cx, |state, window, cx| {
             state.set_value("a draft", window, cx);
             insert_reply_quote(state, "the response", window, cx);
         });
    cx.run_until_parked();
    cx.simulate_input("reply");
    cx.run_until_parked();

    assert_eq!(value(&mut cx, &input), "a draft\n\n> the response\n\nreply");
}
