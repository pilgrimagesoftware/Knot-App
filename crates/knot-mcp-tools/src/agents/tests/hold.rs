//! What other agents see of a held agent, and that they cannot close it
//! (`agent-hold`: "Another agent cannot close a held agent").

use knot_mcp::ToolCallResult;

use super::*;

/// A caller, and an agent it created with a shell companion of its own,
/// which the user is holding.
struct Fixture {
    store:     AgentStore,
    caller:    Uuid,
    held:      Uuid,
    companion: Uuid,
}

fn fixture() -> Fixture {
    let mut store = AgentStore::new();
    let caller = store.create("/tmp/caller", CreateOptions::default());
    let held = store.create("/tmp/held",
                            CreateOptions { created_by: Some(caller),
                                            insert_after: Some(caller),
                                            ..Default::default() });
    let companion = store.create_shell_companion(held).unwrap();
    store.set_held(held, true);
    Fixture { store,
              caller,
              held,
              companion }
}

fn body(result: &ToolCallResult) -> serde_json::Value {
    assert_eq!(result.is_error, None);
    serde_json::from_str(&result.content[0].text).expect("the tool answers JSON")
}

fn close(store: &mut AgentStore, caller: Uuid, target: Uuid) -> serde_json::Value {
    body(&close_agent(store,
                      &json!({"agentId": caller.to_string(), "target": target.to_string()})))
}

#[test]
fn a_held_agent_and_its_companions_survive_close_agent() {
    let mut fx = fixture();

    let refused = close(&mut fx.store, fx.caller, fx.held);

    assert_eq!(refused["success"], false);
    let message = refused["message"].as_str().unwrap();
    assert!(message.contains("'held'") && message.contains("hold"),
            "it names the agent and the reason: {message}");
    assert!(fx.store.agent(fx.held).is_some_and(|agent| agent.held));
    assert!(fx.store.agent(fx.companion).is_some());
}

#[test]
fn it_can_be_closed_after_release() {
    let mut fx = fixture();
    fx.store.set_held(fx.held, false);

    assert_eq!(close(&mut fx.store, fx.caller, fx.held)["success"], true);

    assert!(fx.store.agent(fx.held).is_none());
    assert!(fx.store.agent(fx.companion).is_none());
}

/// Told to try again after release, such a caller would only be refused then
/// too.
#[test]
fn a_caller_that_did_not_create_it_is_still_told_so() {
    let mut fx = fixture();
    let other = fx.store.create("/tmp/other",
                                CreateOptions { insert_after: Some(fx.caller),
                                                ..Default::default() });

    let refused = close(&mut fx.store, other, fx.held);

    assert_eq!(refused["success"], false);
    assert!(refused["message"].as_str()
                              .unwrap()
                              .contains("Permission denied"));
    assert!(fx.store.agent(fx.held).is_some());
}

#[test]
fn both_listings_report_the_hold() {
    let fx = fixture();
    let arguments = json!({"agentId": fx.caller.to_string()});
    let listed = body(&list_agents(&fx.store, &arguments));
    let described =
        body(&describe_agents(&fx.store,
                              &[BenchAgent::new(Uuid::new_v4(), "Ghost", None, "/tmp")],
                              &arguments));

    for (tool, entries) in [("list-agents", &listed["agents"]),
                            ("describe-agents", &described["candidates"])]
    {
        let entries = entries.as_array().unwrap();
        assert!(entries.len() > 1, "{tool}");
        for entry in entries {
            assert_eq!(entry["held"],
                       entry["id"] == fx.held.to_string(),
                       "{tool}: {}",
                       entry["name"]);
        }
    }
}
