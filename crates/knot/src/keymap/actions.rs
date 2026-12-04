//! The configurable shortcuts' actions.
//!
//! The numbered families are nine unit actions each rather than one action
//! carrying an index. Moving a binding unbinds it by action *name*
//! (`gpui::Unbind`), and a payload action would give all nine one name, so
//! unbinding one digit would unbind every digit.

use gpui_kit::Action;
use gpui_kit::actions;

actions!(knot_app,
         [SelectWorkspace1,
          SelectWorkspace2,
          SelectWorkspace3,
          SelectWorkspace4,
          SelectWorkspace5,
          SelectWorkspace6,
          SelectWorkspace7,
          SelectWorkspace8,
          SelectWorkspace9,
          SelectAgent1,
          SelectAgent2,
          SelectAgent3,
          SelectAgent4,
          SelectAgent5,
          SelectAgent6,
          SelectAgent7,
          SelectAgent8,
          SelectAgent9,
          FocusAgentInput,
          ToggleDashboard,
          TogglePullRequests,
          JumpToBottom,
          ToggleArtifacts,
          InsertPrompt]);

/// Builds one bindable action; the chord is bound to it at apply time.
pub(crate) type BindFn = fn() -> Box<dyn Action>;

/// The workspace family's binders, index 0 for digit 1.
pub(crate) const SELECT_WORKSPACE: [BindFn; 9] = [|| Box::new(SelectWorkspace1),
                                                  || Box::new(SelectWorkspace2),
                                                  || Box::new(SelectWorkspace3),
                                                  || Box::new(SelectWorkspace4),
                                                  || Box::new(SelectWorkspace5),
                                                  || Box::new(SelectWorkspace6),
                                                  || Box::new(SelectWorkspace7),
                                                  || Box::new(SelectWorkspace8),
                                                  || Box::new(SelectWorkspace9)];

/// The agent family's binders, index 0 for digit 1.
pub(crate) const SELECT_AGENT: [BindFn; 9] = [|| Box::new(SelectAgent1),
                                              || Box::new(SelectAgent2),
                                              || Box::new(SelectAgent3),
                                              || Box::new(SelectAgent4),
                                              || Box::new(SelectAgent5),
                                              || Box::new(SelectAgent6),
                                              || Box::new(SelectAgent7),
                                              || Box::new(SelectAgent8),
                                              || Box::new(SelectAgent9)];
