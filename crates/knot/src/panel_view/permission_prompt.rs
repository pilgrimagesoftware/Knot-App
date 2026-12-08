//! The inline permission prompt: what the agent asks to do, and a control
//! for each answer it offers.
//!
//! Everything in the prompt that the agent wrote - the call's name, what it
//! would run with, an option's wording - is the agent's to choose, so none of
//! it is trusted to say what a button does. Each is shown on one line, capped,
//! through [`knot_git::visible`], so a bidirectional override or a zero-width
//! character cannot disguise it. A button's label comes from its option's
//! *kind* ("Allow once", "Always allow", "Deny"), which is what the answer
//! means; the agent's own wording is only its tooltip. An option without a
//! kind is labelled with its (escaped) name, and none of those is made the
//! default.
//!
//! Contract: `openspec/specs/acp-panel-ui/spec.md`, "Permission prompts show
//! what the answer means".

use std::rc::Rc;

use gpui_kit::base::h_flex;
use gpui_kit::base::v_flex;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{ClickEvent, IntoElement, ParentElement, SharedString, Styled, Window, div, rgb};
use knot_acp::PermissionDecision;
use knot_acp::PermissionOptionKind;
use knot_acp::PermissionRequest;
use serde_json::Value;

use super::style::MUTED;
use super::style::PanelStyle;
use super::style::risk_color;
use crate::app_bootstrap::PanelPermissionAllow;
use crate::app_bootstrap::PanelPermissionAllowAlways;
use crate::app_bootstrap::PanelPermissionDeny;
use crate::consts::{
    PERMISSION_INPUT_MAX_CHARS, PERMISSION_OPTION_MAX_CHARS, PERMISSION_TITLE_MAX_CHARS,
};
use crate::panel_state::PanelState;
use crate::panel_state::PermissionSubject;

/// An inline permission request with a control for each option the agent
/// offers, per `acp-panel-ui`'s permission-prompts requirement. Sending
/// further prompts is blocked by the caller while this is rendered (the
/// caller checks `PanelState::has_pending_input` before calling `prompt`).
///
/// A button carries the keystroke that answers with its option, per
/// `permission-prompt-ui`'s keyboard-operability requirement - Allow,
/// Always Allow and Deny each land on the option of their kind (#530). The
/// lookup is against the live keymap rather than a hard-coded string, so a
/// rebinding moves the hint with it, and an action with nothing bound yields
/// `None` - which `children` draws as nothing at all, leaving the plain
/// button.
pub(super) fn render_permission_prompt(panel_state: &PanelState, request: &PermissionRequest,
                                       style: &PanelStyle,
                                       on_decision: &Rc<dyn Fn(PermissionDecision)>,
                                       window: &Window)
                                       -> impl IntoElement + use<> {
    let text = prompt_text(&panel_state.permission_subject(request));
    v_flex().gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(risk_color(style.permission_risk).unwrap_or(0x003B_82F6)))
            .child(div().text_sm().min_w_0().child(text.title))
            .children(text.detail.map(|detail| {
                                     div().min_w_0()
                                          .text_xs()
                                          .font_family(style.mono_font_family.clone())
                                          .text_color(rgb(MUTED))
                                          .child(detail)
                                 }))
            .children(agent_worded(request).then(|| {
                                               div().text_xs()
                                                     .text_color(rgb(MUTED))
                                                     .child(knot_core::l10n::t(
                    "panel.permission_agent_options",
                ))
                                           }))
            .child(h_flex().flex_wrap()
                           .gap_2()
                           .children(permission_buttons(request, on_decision, window)))
}

/// Whether the buttons carry the agent's own words: options that say
/// nothing of what they do, so each is labelled with its name. The prompt
/// says so above them, so the words are not taken for Knot's.
pub(super) fn agent_worded(request: &PermissionRequest) -> bool {
    !request.options.is_empty() && !request.has_kinds()
}

/// What the prompt says above its buttons, escaped and capped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PromptText {
    /// "Permission requested for <the call's name>".
    pub(super) title:  String,
    /// The tool's kind and what it would run with, when the agent says.
    pub(super) detail: Option<String>,
}

/// The prompt's text for `subject`.
pub(super) fn prompt_text(subject: &PermissionSubject) -> PromptText {
    let title = knot_core::l10n::t_with("panel.permission_requested_for",
                                        &[("title",
                                           &shown(&subject.title, PERMISSION_TITLE_MAX_CHARS))]);
    let input = subject.input
                       .as_ref()
                       .map(|input| shown(&input_text(input), PERMISSION_INPUT_MAX_CHARS));
    let kind = subject.kind
                      .as_deref()
                      .map(|kind| shown(kind, PERMISSION_OPTION_MAX_CHARS));
    let detail = match (kind, input) {
        (Some(kind), Some(input)) => Some(knot_core::l10n::t_with("panel.permission_detail",
                                                                  &[("kind", &kind),
                                                                    ("input", &input)])),
        (Some(only), None) | (None, Some(only)) => Some(only),
        (None, None) => None,
    };
    PromptText { title, detail }
}

/// What a tool would run with, as one string: a shell command as itself,
/// a bare string as itself, anything else as compact JSON.
fn input_text(input: &Value) -> String {
    input.get("command")
         .and_then(Value::as_str)
         .or_else(|| input.as_str())
         .map_or_else(|| input.to_string(), str::to_owned)
}

/// The agent's `text` as the prompt shows it: at most `max` characters, then
/// every character that could hide or reorder it written out - line breaks
/// included, so it stays on one line - and an ellipsis where it was cut.
pub(super) fn shown(text: &str, max: usize) -> String {
    let cut: String = text.chars().take(max).collect();
    let mut shown = knot_git::visible(&cut);
    if cut.len() < text.len() {
        shown.push('…');
    }
    shown
}

/// How a choice is drawn: allow once is the answer most prompts want;
/// always is the same answer for longer, so it is set apart without
/// competing; a refusal stays quiet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChoiceLook {
    Primary,
    Outline,
    Quiet,
}

/// The key whose hint a choice carries - the decision key that answers with
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChoiceKey {
    Allow,
    AllowAlways,
    Deny,
}

/// One control in the permission prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PromptChoice {
    /// What the button says. From the option's kind when it has one.
    pub(super) label:    String,
    /// The agent's own wording for the option, escaped, when the label is
    /// not already it. Shown as the button's tooltip.
    pub(super) agents:   Option<String>,
    pub(super) decision: PermissionDecision,
    pub(super) look:     ChoiceLook,
    pub(super) key:      Option<ChoiceKey>,
}

/// What the prompt offers: one choice per option, in the agent's order.
///
/// An option with a kind is labelled by its kind, with the agent's wording
/// beside it as secondary text, so an option called "Allow once" that would
/// allow always says "Always allow". An option without one is labelled with
/// its escaped name, and none of those is drawn as the default or answers
/// the Allow key: which of them allows once is not known. When no option is
/// a refusal - a request with no options included - Knot's own Deny is added,
/// and there is no Allow.
pub(super) fn prompt_choices(request: &PermissionRequest) -> Vec<PromptChoice> {
    let picks = |decision: PermissionDecision| decision.option_index(&request.options);
    let keys = [(picks(PermissionDecision::Allow), ChoiceKey::Allow),
                (picks(PermissionDecision::AllowAlways), ChoiceKey::AllowAlways),
                (picks(PermissionDecision::Deny), ChoiceKey::Deny)];
    request.options
           .iter()
           .enumerate()
           .map(|(index, option)| {
               let name = shown(&option.name, PERMISSION_OPTION_MAX_CHARS);
               let (label, agents) = match option.kind {
                   Some(kind) => {
                       let label = knot_core::l10n::t(kind_label_key(kind));
                       let agents = (name != label && !name.is_empty()).then_some(name);
                       (label, agents)
                   }
                   None => (name, None),
               };
               PromptChoice { label,
                              agents,
                              decision: PermissionDecision::Choose(index),
                              look: match option.kind {
                                  Some(PermissionOptionKind::AllowOnce) => ChoiceLook::Primary,
                                  Some(PermissionOptionKind::AllowAlways) | None => {
                                      ChoiceLook::Outline
                                  }
                                  Some(PermissionOptionKind::RejectOnce
                                       | PermissionOptionKind::RejectAlways) => ChoiceLook::Quiet,
                              },
                              key: keys.iter()
                                       .find(|(picked, _)| *picked == Some(index))
                                       .map(|(_, key)| *key) }
           })
           .chain(picks(PermissionDecision::Deny).is_none().then(knot_deny))
           .collect()
}

/// Knot's own Deny, for a request where no option the agent offered is a
/// refusal - none at all, or none that says so. It refuses without choosing
/// one of the agent's options (ACP's `cancelled`), so the user can always
/// say no, and the Deny key always has somewhere to land.
fn knot_deny() -> PromptChoice {
    PromptChoice { label:    knot_core::l10n::t("panel.deny"),
                   agents:   None,
                   decision: PermissionDecision::Deny,
                   look:     ChoiceLook::Quiet,
                   key:      Some(ChoiceKey::Deny), }
}

/// The catalogue key naming what an option of `kind` does.
pub(super) fn kind_label_key(kind: PermissionOptionKind) -> &'static str {
    match kind {
        PermissionOptionKind::AllowOnce => "panel.permission_kind.allow_once",
        PermissionOptionKind::AllowAlways => "panel.permission_kind.allow_always",
        PermissionOptionKind::RejectOnce => "panel.permission_kind.reject_once",
        PermissionOptionKind::RejectAlways => "panel.permission_kind.reject_always",
    }
}

/// The prompt's buttons, drawn from [`prompt_choices`].
fn permission_buttons(request: &PermissionRequest, on_decision: &Rc<dyn Fn(PermissionDecision)>,
                      window: &Window)
                      -> Vec<Button> {
    prompt_choices(request).into_iter()
                           .enumerate()
                           .map(|(index, choice)| {
                               let on_decision = on_decision.clone();
                               let decision = choice.decision;
                               let button =
                                   Button::new(SharedString::from(format!("panel-permission-{index}")))
                                       .label(choice.label)
                                       .small()
                                       .on_click(move |_: &ClickEvent, _, _| on_decision(decision));
                               let button = match choice.agents {
                                   Some(agents) => button.tooltip(agents),
                                   None => button,
                               };
                               let button = match choice.look {
                                   ChoiceLook::Primary => button.primary(),
                                   ChoiceLook::Outline => button.outline(),
                                   ChoiceLook::Quiet => button.ghost(),
                               };
                               button.children(choice.key.and_then(|key| match key {
                                   ChoiceKey::Allow => {
                                       Kbd::global_binding_for_action(&PanelPermissionAllow, window)
                                   }
                                   ChoiceKey::AllowAlways => {
                                       Kbd::global_binding_for_action(&PanelPermissionAllowAlways,
                                                                      window)
                                   }
                                   ChoiceKey::Deny => {
                                       Kbd::global_binding_for_action(&PanelPermissionDeny, window)
                                   }
                               }))
                           })
                           .collect()
}
