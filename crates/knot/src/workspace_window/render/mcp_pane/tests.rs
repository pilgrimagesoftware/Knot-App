use std::time::Duration;

use knot_core::ViewMode;

use super::{section_is_shown, taken_ago_text};

/// Panel mode only. A Terminal agent has a real PTY, so its own `/mcp` works
/// there and a second way to ask would be two answers to one question.
#[test]
fn the_section_is_panel_mode_only() {
    assert!(section_is_shown(ViewMode::Panel, false, false));
    assert!(!section_is_shown(ViewMode::Terminal, false, false));
}

/// A takeover, or an expanded artifact panel holding the content area, is not
/// the agent's session, so the section does not belong under either.
#[test]
fn the_section_is_absent_over_a_takeover_or_an_expanded_artifact_panel() {
    assert!(!section_is_shown(ViewMode::Panel, true, false));
    assert!(!section_is_shown(ViewMode::Panel, false, true));
    assert!(!section_is_shown(ViewMode::Panel, true, true));
}

#[test]
fn every_age_shape_resolves_from_the_catalog() {
    for elapsed in [Duration::from_secs(0),
                    Duration::from_secs(4),
                    Duration::from_secs(30),
                    Duration::from_secs(90),
                    Duration::from_secs(7_200)]
    {
        let text = taken_ago_text(elapsed);

        assert!(!text.starts_with("mcp."), "unresolved catalog key: {text}");
        assert!(!text.is_empty());
    }
}

/// A probe that just landed should not read as "checked 0s ago" - that
/// phrasing makes a fresh answer look like a stale one.
#[test]
fn a_fresh_probe_reads_as_just_now() {
    let just_now = taken_ago_text(Duration::from_secs(0));

    assert_eq!(taken_ago_text(Duration::from_secs(4)), just_now);
    assert_ne!(taken_ago_text(Duration::from_secs(30)), just_now);
}

/// The number has to survive substitution, or the row says "checked  ago".
#[test]
fn the_age_carries_its_number() {
    assert!(taken_ago_text(Duration::from_secs(42)).contains("42"));
    assert!(taken_ago_text(Duration::from_secs(300)).contains('5'),
            "five minutes");
    assert!(taken_ago_text(Duration::from_secs(10_800)).contains('3'),
            "three hours");
}

/// #40: every string the tools list can show resolves, and the failure line
/// keeps the error it was given.
#[test]
fn every_tools_string_resolves_from_the_catalog() {
    for key in ["mcp.tools_show",
                "mcp.tools_hide",
                "mcp.tools_listing",
                "mcp.tools_none",
                "mcp.tools_not_connected",
                "mcp.tools_no_launch"]
    {
        assert_ne!(knot_core::l10n::t(key), key, "unresolved catalog key");
    }
    let failed = knot_core::l10n::t_with("mcp.tools_failed", &[("error", "HTTP 401")]);
    assert!(failed.contains("HTTP 401"), "{failed}");
    assert!(!failed.contains("%{"), "{failed}");
}

/// #549's strings resolve, and every value survives substitution.
#[test]
fn the_cli_copy_strings_resolve_with_their_values() {
    let detail = knot_core::l10n::t_with("mcp.cli_copy_needs_attention",
                                         &[("agent", "Claude"),
                                           ("name", "knot"),
                                           ("state", "Needs authentication")]);
    let tooltip = knot_core::l10n::t_with("mcp.action_remove_cli_copy",
                                          &[("name", "knot"), ("agent", "Claude")]);
    let title = knot_core::l10n::t_with("mcp.remove_cli_copy_title", &[("agent", "Claude")]);
    let failed = knot_core::l10n::t_with("mcp.remove_cli_copy_failed",
                                         &[("agent", "Claude"), ("failures", "project: boom")]);
    let note = knot_core::l10n::t("mcp.remove_cli_copy_project_note");

    for (text, values) in [(&detail, &["Claude", "knot", "Needs authentication"][..]),
                           (&tooltip, &["knot", "Claude"][..]),
                           (&title, &["Claude"][..]),
                           (&failed, &["Claude", "project: boom"][..]),
                           (&note, &[][..])]
    {
        assert!(!text.starts_with("mcp.") && !text.contains("%{"), "{text}");
        for value in values {
            assert!(text.contains(value), "{value} lost from {text}");
        }
    }
}

fn scoped(scope: knot_mcp_probe::ConfigScope, name: &str) -> knot_mcp_probe::ScopedRemoval {
    let args = ["mcp", "remove", "--scope", scope.as_str(), "--", name];
    knot_mcp_probe::ScopedRemoval { scope,
                                    command:
                                        knot_mcp_probe::ProbeCommand::new("claude",
                                                                          args.iter()
                                                                              .map(|arg| {
                                                                                  (*arg).to_owned()
                                                                              })
                                                                              .collect(),
                                                                          "/projects/api") }
}

/// #570 review: the confirmation shows each command on its own line, quoted
/// so its word boundaries are the arguments that run - a name holding spaces
/// or `&&` reads as one argument, not as shell.
#[test]
fn the_confirmation_shows_each_command_with_its_real_word_boundaries() {
    use knot_mcp_probe::ConfigScope;
    let removal = [scoped(ConfigScope::Local, "my knot && rm -rf ~"),
                   scoped(ConfigScope::User, "knot")];

    let text = super::knot_copy::removal_commands_text(&removal);

    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines,
               ["claude mcp remove --scope local -- 'my knot && rm -rf ~'",
                "claude mcp remove --scope user -- knot"]);
    for (line, removal) in lines.iter().zip(&removal) {
        let words = shell_words::split(line).expect("splits");
        let mut argv = vec![removal.command.program.clone()];
        argv.extend(removal.command.args.iter().cloned());
        assert_eq!(words, argv, "what is shown reads back to what runs");
    }
}

/// The project scope is a file usually committed to the repository, and the
/// confirmation says so - only when that scope is one being removed from.
#[test]
fn the_confirmation_warns_about_the_projects_shared_file() {
    use knot_mcp_probe::ConfigScope;
    let note = knot_core::l10n::t("mcp.remove_cli_copy_project_note");

    let with_project =
        super::knot_copy::removal_body(&[scoped(ConfigScope::Project, "knot")], "Claude");
    let user_only = super::knot_copy::removal_body(&[scoped(ConfigScope::User, "knot")], "Claude");

    assert!(with_project.contains(&note), "{with_project}");
    assert!(!user_only.contains(&note), "{user_only}");
    assert!(user_only.contains("claude mcp remove --scope user -- knot"),
            "{user_only}");
}
