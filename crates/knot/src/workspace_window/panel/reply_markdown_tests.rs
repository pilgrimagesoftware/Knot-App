//! An agent's reply in a real conversation renders its "Insight" block the
//! way the agent's terminal showed it (#552): each rule on a line of its
//! own, and the text after the block not joined on to it.

use crate::panel_state::PanelMessage;
use crate::workspace_window::panel::pins::tests::window_with;

const REPLY: &str = "Some text.\n`★ Insight ─────`\n- point one\n- point two\n`─────────────`\nText \
                     after.";

#[gpui_kit::test]
fn a_replys_insight_rules_render_on_lines_of_their_own(cx: &mut gpui_kit::TestAppContext) {
    let mut fixture = window_with(cx,
                                  vec![PanelMessage::User("explain".into()),
                                       PanelMessage::Assistant(REPLY.into())]);
    let agent = fixture.agent;
    let shown = fixture.view
                       .update(&mut fixture.window, |view, cx| {
                           view.panel_lists[&agent].markdown.rendered_text(1, cx)
                       })
                       .expect("the reply is laid out");
    let lines: Vec<&str> = shown.lines().collect();

    for rule in ["★ Insight ─────", "─────────────"] {
        assert!(lines.contains(&rule), "{rule} on its own line:\n{lines:#?}");
    }
    assert!(lines.contains(&"Text after."), "{lines:#?}");
}
