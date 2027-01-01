use gpui_kit::Context;
use gpui_kit::InteractiveElement;
use gpui_kit::IntoElement;
use gpui_kit::ParentElement;
use gpui_kit::Styled;
use gpui_kit::base::Disableable;
use gpui_kit::base::v_flex;
use gpui_kit::component::switch::Switch;
use gpui_kit::div;
use knot_core::AppearanceMode;
use knot_core::schedule::{IdleAction, IdleRule};

use crate::settings_window::SettingsWindow;

impl SettingsWindow {
    /// Exhaustive: adding a variant to [`AppearanceMode`] fails to compile
    /// here rather than silently rendering as "Auto".
    pub(crate) fn appearance_label(mode: AppearanceMode) -> &'static str {
        match mode {
            AppearanceMode::Auto => "Auto",
            AppearanceMode::System => "System",
            AppearanceMode::Light => "Light",
            AppearanceMode::Dark => "Dark",
        }
    }

    /// "Restore last conversation" only takes effect when layout restore is
    /// on; gate its toggle on that rather than hiding it.
    pub(crate) fn restore_conversation_toggle_enabled(restore_layout_on_launch: bool) -> bool {
        restore_layout_on_launch
    }

    /// "Re-open workspaces on launch" has nothing to reopen unless agent
    /// restore brought the workspaces back; gated the same way.
    pub(crate) fn reopen_workspaces_toggle_enabled(restore_layout_on_launch: bool) -> bool {
        restore_layout_on_launch
    }

    /// The idle durations offered, in minutes. A fixed list: the per-agent
    /// override in the agent editor takes any number.
    const IDLE_MINUTES: [u32; 7] = [15, 30, 45, 60, 90, 120, 240];

    /// The idle default's action, as the picker words it. `None` is off.
    fn idle_action_label(action: Option<IdleAction>) -> String {
        knot_core::l10n::t(match action {
                               None => "settings.general.idle_action_off",
                               Some(IdleAction::Deactivate) => {
                                   "settings.general.idle_action_deactivate"
                               }
                               Some(IdleAction::Reset) => "settings.general.idle_action_reset",
                           })
    }

    fn idle_minutes_label(minutes: u32) -> String {
        knot_core::l10n::t_with("settings.general.idle_minutes",
                                &[("minutes", &minutes.to_string())])
    }

    /// What happens to an agent that has been idle, for every agent whose
    /// own setting follows the default (#404).
    fn idle_group(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let current = crate::settings_global::read(cx).idle_default;
        let action = current.map(IdleRule::action);
        let minutes = current.map_or(30, IdleRule::after_minutes);
        let actions = [None, Some(IdleAction::Deactivate), Some(IdleAction::Reset)];
        let mut group = crate::controls::group(knot_core::l10n::t("settings.general.idle"))
            .child(Self::row(
                knot_core::l10n::t("settings.general.idle_action"),
                Self::dropdown("idle-action-picker",
                               Self::idle_action_label(action),
                               actions.iter()
                                      .map(|action| (Self::idle_action_label(*action).into(), *action))
                                      .collect(),
                               settings_window.clone(),
                               move |view, action, _, cx| {
                                   crate::settings_global::write(cx, |settings| {
                                       settings.idle_default =
                                           action.and_then(|action| IdleRule::new(minutes, action));
                                   });
                                   view.persist(cx);
                               }),
            ));
        if let Some(action) = action {
            group = group.child(Self::row(
                knot_core::l10n::t("settings.general.idle_after"),
                Self::dropdown("idle-minutes-picker",
                               Self::idle_minutes_label(minutes),
                               Self::IDLE_MINUTES.iter()
                                                 .map(|minutes| (Self::idle_minutes_label(*minutes).into(), *minutes))
                                                 .collect(),
                               settings_window,
                               move |view, minutes, _, cx| {
                                   crate::settings_global::write(cx, |settings| {
                                       settings.idle_default = IdleRule::new(*minutes, action);
                                   });
                                   view.persist(cx);
                               }),
            ));
        }
        group.child(Self::hint(cx, knot_core::l10n::t("settings.general.idle_hint")))
    }

    /// How the window looks.
    fn appearance_group(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let appearance_label =
            Self::appearance_label(crate::settings_global::read(cx).appearance_mode);
        crate::controls::group(knot_core::l10n::t("settings.general.appearance"))
                    .child(Self::row(
                        knot_core::l10n::t("settings.general.appearance"),
                        // Driven off `AppearanceMode::ALL`, so a new variant
                        // appears in the picker without anyone remembering to
                        // add it.
                        Self::dropdown("appearance-picker",
                                       appearance_label,
                                       AppearanceMode::ALL.iter()
                                                          .copied()
                                                          .map(|mode| {
                                                              (Self::appearance_label(mode).into(),
                                                               mode)
                                                          })
                                                          .collect(),
                                       settings_window.clone(),
                                       |view, mode, _, cx| {
                                           crate::settings_global::write(cx, |settings| {
                                               settings.appearance_mode = *mode;
                                           });
                                           // Writes, then hands the new
                                           // preferences to open workspace
                                           // windows (#238).
                                           view.persist(cx);
                                           // Still needed alongside it: the
                                           // broadcast refreshes workspace
                                           // windows' settings snapshots,
                                           // and the theme is an app-wide
                                           // global that no snapshot owns.
                                           // Persisting alone is what made
                                           // this picker inert.
                                           crate::appearance::set(*mode, cx);
                                       }),
                    ))
                    .child(Self::hint(
                        cx,
                        knot_core::l10n::t("settings.general.appearance_hint"),
                    ))
    }

    /// What the app restores when it launches.
    fn startup_group(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let restore_layout_on_launch = crate::settings_global::read(cx).restore_layout_on_launch;
        let restore_conversation_on_launch =
            crate::settings_global::read(cx).restore_conversation_on_launch;
        let reopen_workspaces_on_launch =
            crate::settings_global::read(cx).reopen_workspaces_on_launch;
        crate::controls::group(knot_core::l10n::t("settings.general.startup"))
                    .child(Self::row(
                        knot_core::l10n::t("settings.general.restore_agents"),
                        Switch::new("restore-layout-on-launch")
                            .checked(restore_layout_on_launch)
                            .on_click({
                                let settings_window = settings_window.clone();
                                move |checked, _, app| {
                                    let checked = *checked;
                                    settings_window.update(app, |view, cx| {
                                        crate::settings_global::write(cx, |settings| {
                                            settings.restore_layout_on_launch = checked;
                                        });
                                        view.persist(cx);
                                    })
                                }
                            }),
                    ))
                    .child(Self::row(
                        knot_core::l10n::t("settings.general.restore_conversation"),
                        Switch::new("restore-conversation-on-launch")
                            .checked(restore_conversation_on_launch)
                            .disabled(!Self::restore_conversation_toggle_enabled(
                                restore_layout_on_launch,
                            ))
                            .on_click({
                                let settings_window = settings_window.clone();
                                move |checked, _, app| {
                                    let checked = *checked;
                                    settings_window.update(app, |view, cx| {
                                        crate::settings_global::write(cx, |settings| {
                                            settings.restore_conversation_on_launch = checked;
                                        });
                                        view.persist(cx);
                                    })
                                }
                            }),
                    ))
                    .child(Self::row(
                        knot_core::l10n::t("settings.general.reopen_workspaces"),
                        Switch::new("reopen-workspaces-on-launch")
                            .checked(reopen_workspaces_on_launch)
                            .disabled(!Self::reopen_workspaces_toggle_enabled(
                                restore_layout_on_launch,
                            ))
                            .on_click({
                                let settings_window = settings_window.clone();
                                move |checked, _, app| {
                                    let checked = *checked;
                                    settings_window.update(app, |view, cx| {
                                        crate::settings_global::write(cx, |settings| {
                                            settings.reopen_workspaces_on_launch = checked;
                                        });
                                        view.persist(cx);
                                    })
                                }
                            }),
                    ))
    }

    /// Whether an agent waiting for input raises a desktop notification.
    fn notifications_group(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let desktop_notifications_enabled =
            crate::settings_global::read(cx).desktop_notifications_enabled;
        crate::controls::group(knot_core::l10n::t("settings.general.notifications")).child(Self::row(
                    knot_core::l10n::t("settings.general.desktop_notifications"),
                    Switch::new("desktop-notifications-enabled")
                        .checked(desktop_notifications_enabled)
                        .on_click({
                            let settings_window = settings_window.clone();
                            move |checked, _, app| {
                                let checked = *checked;
                                settings_window.update(app, |view, cx| {
                                    crate::settings_global::write(cx, |settings| {
                                        settings.desktop_notifications_enabled = checked;
                                    });
                                    view.persist(cx);
                                })
                            }
                        }),
                ))
    }

    /// How the agent panel's composer and tool calls behave.
    fn agent_panel_group(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let agent_panel_shift_enter_sends =
            crate::settings_global::read(cx).agent_panel_shift_enter_sends;
        let agent_panel_compact_tool_calls =
            crate::settings_global::read(cx).agent_panel_compact_tool_calls;
        // Bound here rather than inline: `row`/`hint` borrow their text,
        // so a `t(..)` temporary in the call would not outlive it.
        let compact_tool_calls_label = knot_core::l10n::t("settings.compact_tool_calls");
        let compact_tool_calls_hint = knot_core::l10n::t("settings.compact_tool_calls_hint");
        crate::controls::group(knot_core::l10n::t("settings.general.agent_panel"))
                    .child(Self::row(
                        knot_core::l10n::t("settings.general.shift_enter_to_send"),
                        Switch::new("agent-panel-shift-enter-sends")
                            .checked(agent_panel_shift_enter_sends)
                            .on_click({
                                let settings_window = settings_window.clone();
                                move |checked, _, app| {
                                    let checked = *checked;
                                    settings_window.update(app, |view, cx| {
                                        crate::settings_global::write(cx, |settings| {
                                            settings.agent_panel_shift_enter_sends = checked;
                                        });
                                        view.persist(cx);
                                    })
                                }
                            }),
                    ))
                    .child(Self::hint(
                        cx,
                        knot_core::l10n::t("settings.general.shift_enter_hint"),
                    ))
                    // New copy goes through the catalogue, per
                    // `.claude/rules/rust-structure.md` - this pane's older
                    // literals are the pattern not to follow.
                    .child(Self::row(
                        compact_tool_calls_label,
                        Switch::new("agent-panel-compact-tool-calls")
                            .checked(agent_panel_compact_tool_calls)
                            .on_click({
                                let settings_window = settings_window.clone();
                                move |checked, _, app| {
                                    let checked = *checked;
                                    settings_window.update(app, |view, cx| {
                                        crate::settings_global::write(cx, |settings| {
                                            settings.agent_panel_compact_tool_calls = checked;
                                        });
                                        view.persist(cx);
                                    })
                                }
                            }),
                    ))
                    .child(Self::hint(
                        cx,
                        compact_tool_calls_hint,
                    ))
    }

    /// Whether Knot reports its errors. Offered only by a build that has
    /// somewhere to send them.
    fn reporting_group(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings_window = cx.entity();
        let enabled = crate::settings_global::read(cx).error_reporting;
        crate::controls::group(knot_core::l10n::t("settings.general.reporting"))
            .child(Self::row(
                knot_core::l10n::t("settings.general.error_reporting"),
                Switch::new("error-reporting")
                    .checked(enabled)
                    .on_click(move |checked, _, app| {
                        let checked = *checked;
                        settings_window.update(app, |view, cx| {
                            crate::settings_global::write(cx, |settings| {
                                settings.error_reporting = checked;
                            });
                            knot_telemetry::set_enabled(checked);
                            view.persist(cx);
                        });
                    }),
            ))
            .child(Self::hint(
                cx,
                knot_core::l10n::t("settings.general.error_reporting_hint"),
            ))
    }

    pub(crate) fn render_general(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().gap_3()
                .child(self.appearance_group(cx))
                .child(self.startup_group(cx))
                .child(div().debug_selector(|| "general-notifications".into())
                            .child(self.notifications_group(cx)))
                .child(Self::updates_group(cx))
                .child(self.agent_panel_group(cx))
                .child(self.idle_group(cx))
                .children(knot_telemetry::available().then(|| Self::reporting_group(cx)))
    }
}
