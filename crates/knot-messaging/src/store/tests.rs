//! Unit tests for [`super::MessageStore`].

use super::*;

fn msg(to: Uuid) -> Message {
    Message::new(Uuid::new_v4(), to, "hi")
}

#[test]
fn unread_filters_by_recipient_and_read_flag() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    let other = Uuid::new_v4();
    store.add(msg(agent));
    store.add(msg(other));

    let unread = store.unread_for(agent);

    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].to, agent);
}

#[test]
fn mark_read_clears_has_unread() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    store.add(msg(agent));

    assert!(store.has_unread(agent));
    store.mark_read(agent);
    assert!(!store.has_unread(agent));
}

#[test]
fn unread_count_tracks_only_unread_messages_for_recipient() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    let other = Uuid::new_v4();
    store.add(msg(agent));
    store.add(msg(agent));
    store.add(msg(other));

    assert_eq!(store.unread_count(agent), 2);
    store.mark_read(agent);
    assert_eq!(store.unread_count(agent), 0);
}

#[test]
fn latest_unread_id_is_the_most_recent() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    store.add(msg(agent));
    let second = msg(agent);
    let second_id = second.id;
    store.add(second);

    assert_eq!(store.latest_unread_id(agent), Some(second_id));
}

#[test]
fn cleanup_prunes_oldest_read_messages_keeping_unread() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    let mut unread_ids = Vec::new();
    for _ in 0..5 {
        let m = msg(agent);
        unread_ids.push(m.id);
        store.add(m);
    }
    for _ in 0..150 {
        let mut m = msg(agent);
        m.is_read = true;
        store.add(m);
    }

    store.cleanup();

    let read_count = store.messages.iter().filter(|m| m.is_read).count();
    assert_eq!(read_count, READ_RETENTION_LIMIT);
    for id in unread_ids {
        assert!(store.messages.iter().any(|m| m.id == id));
    }
}

#[test]
fn read_history_is_bounded_without_an_explicit_cleanup_call() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    for _ in 0..(READ_RETENTION_LIMIT * 3) {
        let mut message = msg(agent);
        message.is_read = true;
        store.add(message);
    }

    assert_eq!(store.messages.len(), READ_RETENTION_LIMIT);
}

#[test]
fn marking_read_prunes_the_history_it_just_created() {
    let mut store = MessageStore::new();
    let agent = Uuid::new_v4();
    for _ in 0..(READ_RETENTION_LIMIT * 2) {
        store.add(msg(agent));
    }
    assert_eq!(store.messages.len(), READ_RETENTION_LIMIT * 2);

    store.mark_read(agent);

    assert_eq!(store.messages.len(), READ_RETENTION_LIMIT);
}

/// #405: what a reset must not lose - a brief that was read and not yet
/// answered.
mod unanswered {
    use std::time::Duration;

    use super::*;

    fn store_with_brief() -> (MessageStore, Uuid, Uuid) {
        let mut store = MessageStore::new();
        let (sender, agent) = (Uuid::new_v4(), Uuid::new_v4());
        store.add(Message::new(sender, agent, "the brief"));
        (store, sender, agent)
    }

    #[test]
    fn an_unread_brief_is_not_yet_owed_a_reply() {
        let (store, _, agent) = store_with_brief();
        assert!(!store.has_unanswered(agent, |_| true),
                "unread is the inbox's job, not this");
    }

    #[test]
    fn a_read_brief_is_unanswered_until_its_sender_hears_back() {
        let (mut store, sender, agent) = store_with_brief();
        store.mark_read(agent);
        assert_eq!(store.unanswered_for(agent, |_| true, RepliesFrom::Sent)
                        .len(),
                   1);

        store.add(Message::new(agent, sender, "done"));
        assert!(!store.has_unanswered(agent, |_| true));
    }

    /// A store where `agent` has read a brief sent at `brief_sent` and has
    /// written to its sender once, at `reply_sent`. The read is stamped now,
    /// after both.
    fn store_with_brief_and_reply(brief_sent: SystemTime, reply_sent: SystemTime)
                                  -> (MessageStore, Uuid) {
        let mut store = MessageStore::new();
        let (sender, agent) = (Uuid::new_v4(), Uuid::new_v4());
        store.add(Message { timestamp: brief_sent,
                            ..Message::new(sender, agent, "the brief") });
        store.add(Message { timestamp: reply_sent,
                            ..Message::new(agent, sender, "the report") });
        store.mark_read(agent);
        (store, agent)
    }

    /// #626: the agent reported, then checked its inbox. The read is later
    /// than the reply, and the brief must not hold the agent for good. A reset
    /// still hands it over, once: the report may have been about something
    /// else.
    #[test]
    fn a_reply_sent_before_the_brief_is_read_stops_it_holding_the_agent() {
        let reply_sent = SystemTime::now() - Duration::from_secs(1);
        let brief_sent = reply_sent - Duration::from_secs(300);
        let (mut store, agent) = store_with_brief_and_reply(brief_sent, reply_sent);
        assert!(!store.has_unanswered(agent, |_| true));
        assert_eq!(store.reopen_unanswered(agent, |_| true).len(), 1);

        store.mark_read(agent);
        assert!(store.reopen_unanswered(agent, |_| true).is_empty(),
                "the second reset leaves it read");
    }

    /// The limit is for a brief with a reply: one that got none comes back on
    /// every reset, and those do not use up its one handover despite a reply.
    #[test]
    fn a_brief_with_no_reply_is_reopened_on_every_reset() {
        let now = SystemTime::now();
        let mut store = MessageStore::new();
        let (sender, agent) = (Uuid::new_v4(), Uuid::new_v4());
        store.add(Message { timestamp: now - Duration::from_secs(300),
                            ..Message::new(sender, agent, "the brief") });
        for reset in 1..=3 {
            store.mark_read(agent);
            assert_eq!(store.reopen_unanswered(agent, |_| true).len(),
                       1,
                       "reset {reset}");
        }

        // Clearly before the read below: at the same instant it would count as
        // sent since the read.
        store.add(Message { timestamp: now - Duration::from_secs(1),
                            ..Message::new(agent, sender, "about something else") });
        store.mark_read(agent);
        assert_eq!(store.reopen_unanswered(agent, |_| true).len(),
                   1,
                   "the first handover despite a reply");
    }

    /// #626 review: a second brief sent while the agent works on the first
    /// crosses with its report on the first. Reset after reading the second,
    /// it must get that one back, and not the one it did answer.
    #[test]
    fn a_brief_that_crossed_with_a_report_is_reopened() {
        let start = SystemTime::now() - Duration::from_secs(600);
        let at = |secs| start + Duration::from_secs(secs);
        let mut store = MessageStore::new();
        let (sender, agent) = (Uuid::new_v4(), Uuid::new_v4());
        store.add(Message { timestamp: at(0),
                            is_read: true,
                            read_at: Some(at(10)),
                            ..Message::new(sender, agent, "first") });
        store.add(Message { timestamp: at(20),
                            is_read: true,
                            read_at: Some(at(40)),
                            ..Message::new(sender, agent, "second") });
        store.add(Message { timestamp: at(30),
                            ..Message::new(agent, sender, "report on the first") });

        let reopened = store.reopen_unanswered(agent, |_| true);

        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened[0].content, "second");
    }

    #[test]
    fn a_reply_older_than_the_brief_does_not_answer_it() {
        let brief_sent = SystemTime::now() - Duration::from_secs(1);
        let reply_sent = brief_sent - Duration::from_secs(300);
        let (store, agent) = store_with_brief_and_reply(brief_sent, reply_sent);
        assert!(store.has_unanswered(agent, |_| true));
    }

    #[test]
    fn writing_to_someone_else_does_not_answer_it() {
        let (mut store, _, agent) = store_with_brief();
        store.mark_read(agent);
        store.add(Message::new(agent, Uuid::new_v4(), "to a third agent"));
        assert!(store.has_unanswered(agent, |_| true));
    }

    #[test]
    fn a_broadcast_is_never_owed_a_reply() {
        let mut store = MessageStore::new();
        let agent = Uuid::new_v4();
        store.add(Message::broadcast(Uuid::new_v4(), agent, "fyi"));
        store.mark_read(agent);
        assert!(!store.has_unanswered(agent, |_| true));
    }

    #[test]
    fn reopening_puts_the_brief_back_in_the_inbox() {
        let (mut store, _, agent) = store_with_brief();
        store.mark_read(agent);

        let reopened = store.reopen_unanswered(agent, |_| true);

        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened[0].content, "the brief");
        assert_eq!(store.unread_count(agent), 1);
        assert_eq!(store.unread_for(agent)[0].read_at, None);
        assert!(!store.has_unanswered(agent, |_| true),
                "unread again, so not owed yet");
    }

    #[test]
    fn read_messages_are_listed_only_when_asked_for() {
        let (mut store, _, agent) = store_with_brief();
        store.mark_read(agent);
        assert!(store.for_agent(agent, false, None).is_empty());
        assert_eq!(store.for_agent(agent, true, None).len(), 1);
        let later = SystemTime::now() + Duration::from_secs(60);
        assert!(store.for_agent(agent, true, Some(later)).is_empty(),
                "`since` drops what was sent before it");
    }

    /// #405 review: `dispatch-task` delivers its goal as a message, and the
    /// worker reports the task with `complete-task`, which writes nothing
    /// back. A goal that was owed a reply would hold every later reset.
    #[test]
    fn a_dispatched_tasks_goal_is_never_owed_a_reply() {
        let (mut store, sender, agent) = store_with_brief();
        let goal = Message::new(sender, agent, "the task's goal");
        let goal_id = goal.id;
        store.add(goal);
        store.mark_task(goal_id);
        store.mark_read(agent);

        let owed = store.unanswered_for(agent, |_| true, RepliesFrom::Sent);
        assert_eq!(owed.len(), 1, "only the plain brief is owed");
        assert_eq!(owed[0].content, "the brief");
    }

    /// A sender that is gone can never be answered.
    #[test]
    fn a_brief_from_an_agent_that_is_gone_is_not_owed() {
        let (mut store, sender, agent) = store_with_brief();
        store.mark_read(agent);

        assert!(!store.has_unanswered(agent, |id| id != sender));
        assert!(store.reopen_unanswered(agent, |id| id != sender).is_empty());
    }

    /// #405 item 4: the notice Knot sends a sender on the reset agent's
    /// behalf asks nothing, so it is never owed a reply.
    #[test]
    fn a_notice_is_never_owed_a_reply() {
        let mut store = MessageStore::new();
        let (agent, sender) = (Uuid::new_v4(), Uuid::new_v4());
        store.add(Message::notice(agent, sender, "agent was reset"));
        store.mark_read(sender);
        assert!(!store.has_unanswered(sender, |_| true));
    }

    /// Nor is it the reset agent answering: the agent did not write it, and
    /// counting it would settle the very brief it reports reopened.
    #[test]
    fn a_notice_does_not_answer_the_brief() {
        let (mut store, sender, agent) = store_with_brief();
        store.mark_read(agent);
        store.add(Message::notice(agent, sender, "agent was reset"));
        assert!(store.has_unanswered(agent, |_| true));
    }
}
