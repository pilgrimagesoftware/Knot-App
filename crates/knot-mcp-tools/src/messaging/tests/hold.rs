//! `check-messages` while the user holds the agent (`agent-hold`:
//! "check-messages during a hold").

use knot_messaging::Message;
use uuid::Uuid;

use super::*;

/// An agent with one message already read and one waiting, then held.
struct Fixture {
    agents:   AgentStore,
    messages: MessageStore,
    sender:   Uuid,
    held:     Uuid,
}

fn fixture() -> Fixture {
    let mut agents = AgentStore::new();
    let sender = registered(&mut agents, "/tmp/a");
    let held = registered(&mut agents, "/tmp/b");
    let mut fx = Fixture { agents,
                           messages: MessageStore::new(),
                           sender,
                           held };
    fx.messages.add(Message::new(sender, held, "read before"));
    fx.check(json!({}));
    fx.messages.add(Message::new(sender, held, "waiting"));
    fx.agents.set_held(held, true);
    fx
}

impl Fixture {
    fn check(&mut self, mut options: serde_json::Value) -> serde_json::Value {
        options["agentId"] = json!(self.held.to_string());
        let result = check_messages(&self.agents, &mut self.messages, &options);
        assert_eq!(result.is_error, None);
        serde_json::from_str(&result.content[0].text).expect("check-messages answers JSON")
    }

    fn unread(&self) -> Vec<&str> {
        self.messages
            .unread_for(self.held)
            .into_iter()
            .map(|message| message.content.as_str())
            .collect()
    }
}

fn contents(checked: &serde_json::Value) -> Vec<&str> {
    checked["messages"].as_array()
                       .unwrap()
                       .iter()
                       .map(|message| message["content"].as_str().unwrap())
                       .collect()
}

#[test]
fn unread_messages_wait_whatever_the_options() {
    for (options, listed) in [(json!({}), vec![]),
                              (json!({"markAsRead": false}), vec![]),
                              (json!({"since": "2000-01-01T00:00:00Z"}), vec![]),
                              (json!({"includeRead": true}), vec!["read before"])]
    {
        let mut fx = fixture();

        let seen = fx.check(options.clone());

        assert_eq!(contents(&seen), listed, "{options}");
        assert_eq!(seen["notice"], consts::AGENT_HELD_NOTICE, "{options}");
        assert_eq!(fx.unread(), ["waiting"], "{options}");
    }
}

/// Sending to a held agent works as usual, and what is sent joins the wait.
#[test]
fn a_message_sent_during_the_hold_waits_too() {
    let mut fx = fixture();

    let sent = send_message(&fx.agents,
                            &mut fx.messages,
                            &NoopNotifier,
                            None,
                            &json!({"from": fx.sender.to_string(), "to": fx.held.to_string(),
                                    "content": "later"}));

    assert_eq!(sent.is_error, None);
    assert_eq!(contents(&fx.check(json!({}))), [""; 0]);
    assert_eq!(fx.unread(), ["waiting", "later"]);
}

#[test]
fn release_lists_them_in_order_and_drops_the_notice() {
    let mut fx = fixture();
    fx.messages.add(Message::new(fx.sender, fx.held, "later"));
    fx.check(json!({}));

    fx.agents.set_held(fx.held, false);

    let seen = fx.check(json!({}));
    assert_eq!(contents(&seen), ["waiting", "later"]);
    assert!(seen.get("notice").is_none());
    assert_eq!(fx.unread(), [""; 0]);
}

/// An agent waiting for a reply would otherwise poll through the whole hold.
#[test]
fn the_notice_is_given_with_an_empty_inbox() {
    let mut fx = fixture();
    fx.messages.mark_read(fx.held);

    assert_eq!(fx.check(json!({}))["notice"], consts::AGENT_HELD_NOTICE);
}

/// A restart due as well waits for the release, so the notice promising one
/// comes back only then.
#[test]
fn a_restart_due_as_well_is_not_promised_until_release() {
    let mut fx = fixture();
    let task = Message::new(fx.sender, fx.held, "the task");
    let task_id = task.id;
    fx.messages.add(task);
    fx.agents.request_fresh_context(fx.held, task_id);

    let during = fx.check(json!({}));
    assert_eq!(contents(&during), [""; 0]);
    assert_eq!(during["notice"], consts::AGENT_HELD_NOTICE);

    fx.agents.set_held(fx.held, false);
    let after = fx.check(json!({}));
    assert_eq!(contents(&after),
               ["waiting"],
               "the task still waits for its restart");
    assert_eq!(after["notice"], consts::TASK_HELD_NOTICE);
}
