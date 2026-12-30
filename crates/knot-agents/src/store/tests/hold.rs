//! `AgentStore::set_held`: the user holding an agent while they read it
//! (`agent-hold`: "Holding an agent"), ended by every restart and by
//! deactivation, and never saved or copied.

use super::super::*;

/// A way of ending an agent's session, with the name a failure shows.
type Ending = (&'static str, fn(&mut AgentStore, Uuid));

fn held_agent() -> (AgentStore, Uuid) {
    let mut store = AgentStore::new();
    let id = store.create("/tmp/a", CreateOptions::default());
    store.set_held(id, true);
    (store, id)
}

fn held(store: &AgentStore, id: Uuid) -> bool {
    store.agent(id).expect("the agent").held
}

#[test]
fn a_new_agent_is_not_held() {
    let mut store = AgentStore::new();
    let id = store.create("/tmp/a", CreateOptions::default());
    assert!(!held(&store, id));
}

#[test]
fn a_hold_is_set_and_released() {
    let (mut store, id) = held_agent();
    assert!(held(&store, id));

    store.set_held(id, false);
    assert!(!held(&store, id));
}

#[test]
fn a_change_moves_the_revision_and_a_repeat_does_not() {
    let (mut store, id) = held_agent();
    let start = store.revision();

    store.set_held(id, true);
    assert_eq!(store.revision(), start, "already held");

    store.set_held(id, false);
    assert_ne!(store.revision(), start, "the agent's row has to redraw");
}

#[test]
fn every_restart_ends_it() {
    let restarts: [Ending; 3] = [("restart", |store, id| store.restart(id).unwrap()),
                                 ("restart keeping the conversation",
                                  |store, id| store.restart_keeping_conversation(id).unwrap()),
                                 ("resume another session",
                                  |store, id| store.resume_session(id, "s1").unwrap())];
    for (name, restart) in restarts {
        let (mut store, id) = held_agent();
        let before = store.revision();

        restart(&mut store, id);

        assert!(!held(&store, id), "{name}");
        assert_ne!(store.revision(), before, "{name}: the row redraws");
    }
}

#[test]
fn deactivating_ends_it() {
    let deactivations: [Ending; 2] = [("deactivate", |store, id| drop(store.deactivate(id))),
                                      ("deactivate with a new session",
                                       |store, id| drop(store.deactivate_fresh(id)))];
    for (name, deactivate) in deactivations {
        let (mut store, id) = held_agent();
        let before = store.revision();

        deactivate(&mut store, id);

        assert!(!held(&store, id), "{name}");
        assert_ne!(store.revision(), before, "{name}: the row redraws");
    }
}

/// A state change is not a restart: an agent whose session fails while the
/// user reads it stays held.
#[test]
fn a_state_change_leaves_it() {
    let (mut store, id) = held_agent();
    store.set_state(id, AgentState::Error);
    assert!(held(&store, id));
}

#[test]
fn it_is_not_saved() {
    let (store, id) = held_agent();
    let saved = crate::to_saved(store.agent(id).unwrap(), true);

    let restored = AgentStore::from_saved(&[saved], Vec::new());

    assert!(!held(&restored, id));
}

#[test]
fn a_duplicate_is_not_held() {
    let (mut store, id) = held_agent();
    let copy = store.duplicate(id).unwrap();
    assert!(!held(&store, copy));
    assert!(held(&store, id), "the source still is");
}

/// A window closed on a held agent and opened again: the hold lasts as long as
/// the conversation it was set on.
#[test]
fn a_reopened_session_keeps_it_only_if_the_conversation_resumed() {
    for resumed in [true, false] {
        let (mut store, id) = held_agent();
        let token = store.agent(id).unwrap().restart_token;

        assert!(store.record_opened_session(id, token, "s1".into(), resumed));

        assert_eq!(held(&store, id), resumed);
        assert_eq!(store.agent(id).unwrap().acp_session_id.as_deref(),
                   Some("s1"));
    }
}

/// A connection from before a restart says nothing about the session the user
/// is holding now.
#[test]
fn a_late_connection_leaves_it() {
    let (mut store, id) = held_agent();
    assert!(!store.record_opened_session(id, Uuid::new_v4(), "old".into(), false));
    assert!(held(&store, id));
}
