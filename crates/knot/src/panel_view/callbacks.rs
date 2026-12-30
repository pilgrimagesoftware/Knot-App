//! The panel's interaction callbacks - what a row, a message or the
//! permission prompt calls back into when the user acts on it.

use std::rc::Rc;

use gpui_kit::App;
use gpui_kit::Window;
use knot_acp::PermissionDecision;
use uuid::Uuid;

/// Quotes one finished response into the composer. Takes the window because
/// it has to focus the composer.
pub(crate) type ReplyCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// Recalls one prompt, by its index (#561). Takes the window because it
/// fills and focuses the composer.
pub(crate) type RecallCallback = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The panel's interaction callbacks, grouped rather than threaded through
/// the row renderer and message renderer as four separate parameters. Wrapped
/// in `Rc` so the list's row closure can hand cheap clones to each row it
/// materializes; `PanelState` remains the only thing shared with the ACP
/// reader thread, so this stays on the UI thread.
#[derive(Clone)]
pub(crate) struct PanelCallbacks {
    pub(crate) on_permission_decision: Rc<dyn Fn(PermissionDecision)>,
    pub(crate) on_toggle_track:        Rc<dyn Fn()>,
    pub(crate) on_toggle_tool_call:    Rc<dyn Fn(String)>,
    /// Opens or closes one compact summary's run, keyed by the id of its
    /// first tool call.
    pub(crate) on_toggle_tool_run:     Rc<dyn Fn(String)>,
    pub(crate) on_manual_scroll:       Rc<dyn Fn()>,
    /// Stops one running `!` command, by its card id.
    pub(crate) on_cancel_shell:        Rc<dyn Fn(Uuid)>,
    /// Drops one finished `!` command's pending result, by its card id.
    pub(crate) on_discard_shell:       Rc<dyn Fn(Uuid)>,
    /// Quotes one finished response into the composer to reply to it.
    pub(crate) on_reply:               ReplyCallback,
    /// Pins or unpins one message, by its index (#526).
    pub(crate) on_toggle_pin:          Rc<dyn Fn(usize)>,
    /// Recalls the prompt whose turn is running, by its index (#561).
    pub(crate) on_recall:              RecallCallback,
    /// Opens or closes one context summary, by its index (#610).
    pub(crate) on_toggle_summary:      Rc<dyn Fn(usize)>,
    /// Holds or releases the agent (#589); `None` where there is no agent to
    /// hold, and then no control is drawn.
    pub(crate) hold:                   Option<super::hold::HoldControl>,
    /// The question card's controls, when the window lends them.
    pub(crate) question:               Option<super::question_card::QuestionHooks>,
}

impl PanelCallbacks {
    pub(crate) fn new(on_permission_decision: impl Fn(PermissionDecision) + 'static,
                      on_toggle_track: impl Fn() + 'static,
                      on_toggle_tool_call: impl Fn(String) + 'static,
                      on_toggle_tool_run: impl Fn(String) + 'static,
                      on_manual_scroll: impl Fn() + 'static)
                      -> Self {
        Self { on_permission_decision: Rc::new(on_permission_decision),
               on_toggle_track:        Rc::new(on_toggle_track),
               on_toggle_tool_call:    Rc::new(on_toggle_tool_call),
               on_toggle_tool_run:     Rc::new(on_toggle_tool_run),
               on_manual_scroll:       Rc::new(on_manual_scroll),
               on_cancel_shell:        Rc::new(|_| {}),
               on_discard_shell:       Rc::new(|_| {}),
               on_reply:               Rc::new(|_, _, _| {}),
               on_toggle_pin:          Rc::new(|_| {}),
               on_recall:              Rc::new(|_, _, _| {}),
               on_toggle_summary:      Rc::new(|_| {}),
               hold:                   None,
               question:               None, }
    }

    /// Adds the `!` command controls.
    ///
    /// Chained rather than two more parameters on [`Self::new`], which is
    /// already at the workspace's limit on argument count, and defaulted to
    /// no-ops so a surface that renders a conversation without owning the
    /// runs - a test, a future read-only view - does not have to invent them.
    pub(crate) fn with_shell(mut self, on_cancel: impl Fn(Uuid) + 'static,
                             on_discard: impl Fn(Uuid) + 'static)
                             -> Self {
        self.on_cancel_shell = Rc::new(on_cancel);
        self.on_discard_shell = Rc::new(on_discard);
        self
    }

    /// Adds the question card's controls (#430). Without them a card shows
    /// its questions but cannot be answered.
    pub(crate) fn with_question(mut self, hooks: Option<super::question_card::QuestionHooks>)
                                -> Self {
        self.question = hooks;
        self
    }

    /// Adds the response action bar's Reply control (#559).
    ///
    /// Chained for the same reason as [`Self::with_shell`], and a no-op by
    /// default: a surface with no composer has nowhere to put the quote.
    pub(crate) fn with_reply(mut self,
                             on_reply: impl Fn(String, &mut Window, &mut App) + 'static)
                             -> Self {
        self.on_reply = Rc::new(on_reply);
        self
    }

    /// Adds the pin control on prompts and responses (#526). A no-op by
    /// default, for the reason given on [`Self::with_shell`].
    pub(crate) fn with_pins(mut self, on_toggle_pin: impl Fn(usize) + 'static) -> Self {
        self.on_toggle_pin = Rc::new(on_toggle_pin);
        self
    }

    /// Adds the recall control on the running turn's prompt (#561). A no-op
    /// by default, for the reason given on [`Self::with_reply`].
    pub(crate) fn with_recall(mut self,
                              on_recall: impl Fn(usize, &mut Window, &mut App) + 'static)
                              -> Self {
        self.on_recall = Rc::new(on_recall);
        self
    }

    /// Adds the hold control on responses (#589).
    pub(crate) fn with_hold(mut self, hold: super::hold::HoldControl) -> Self {
        self.hold = Some(hold);
        self
    }

    /// Adds the context summary's open/close control (#610). A no-op by
    /// default, for the reason given on [`Self::with_shell`].
    pub(crate) fn with_context_summary(mut self, on_toggle: impl Fn(usize) + 'static) -> Self {
        self.on_toggle_summary = Rc::new(on_toggle);
        self
    }
}
