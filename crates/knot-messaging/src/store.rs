use std::time::SystemTime;

use uuid::Uuid;

use crate::consts::READ_RETENTION_LIMIT;
use crate::message::{Message, MessageKind};

/// The moment from which a message to a brief's sender counts as answering it.
///
/// Two rules, because the two questions fail in opposite directions. They
/// differ only for a reply sent before the brief was read, which either
/// answered it unread or crossed with it; messages carry no thread, so the
/// store cannot tell which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepliesFrom {
    /// When the brief was sent: for whether it holds the agent back. An agent
    /// that reports first and checks its inbox second would otherwise owe a
    /// reply for good, and be held for good (#626).
    Sent,
    /// When the brief was read: for whether a reset hands it over. Counting
    /// from the send would lose a brief that crossed with a report on an
    /// earlier one (#405). A brief answered before it was read therefore
    /// comes back too, but only once: an agent with nothing to add writes to
    /// nobody, and would get it back on every idle reset. The remaining cost
    /// is that a crossed brief can be lost on a second reset, if the agent
    /// wrote nothing to its sender in between.
    Read,
}

/// In-memory message queue. No persistence: a fresh `MessageStore` is the
/// entire history on every app restart.
#[derive(Debug, Clone, Default)]
pub struct MessageStore {
    messages: Vec<Message>,
}

impl MessageStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a message, pruning read history past
    /// [`READ_RETENTION_LIMIT`] on the way.
    ///
    /// The prune happens here rather than being left to a caller: nothing
    /// in the app called [`MessageStore::cleanup`], so `messages` grew
    /// without bound for the whole life of the process. Every operation
    /// that can enlarge the prunable set - this and
    /// [`MessageStore::mark_read`] - sweeps, so the retention bound holds
    /// without a caller having to remember to ask for it.
    pub fn add(&mut self, message: Message) {
        self.messages.push(message);
        self.cleanup();
    }

    pub fn unread_for(&self, agent_id: Uuid) -> Vec<&Message> {
        self.messages
            .iter()
            .filter(|m| m.to == agent_id && !m.is_read)
            .collect()
    }

    pub fn unread_count(&self, agent_id: Uuid) -> usize {
        self.messages
            .iter()
            .filter(|message| message.to == agent_id && !message.is_read)
            .count()
    }

    /// Marks every message for `agent_id` read, stamping when, then prunes -
    /// marking is the other way the prunable set grows. See
    /// [`MessageStore::add`].
    pub fn mark_read(&mut self, agent_id: Uuid) {
        let now = SystemTime::now();
        for m in self.messages
                     .iter_mut()
                     .filter(|m| m.to == agent_id && !m.is_read)
        {
            m.is_read = true;
            m.read_at = Some(now);
        }
        self.cleanup();
    }

    /// Marks the messages `ids` names read, stamping when, then prunes. For
    /// a check that returned only some of an agent's unread messages: one
    /// it filtered out was never shown, so it stays unread (#405).
    pub fn mark_read_ids(&mut self, ids: &[Uuid]) {
        let now = SystemTime::now();
        for m in self.messages
                     .iter_mut()
                     .filter(|m| !m.is_read && ids.contains(&m.id))
        {
            m.is_read = true;
            m.read_at = Some(now);
        }
        self.cleanup();
    }

    /// `agent_id`'s messages, oldest first: the unread ones, and the read
    /// ones too when `include_read`, each sent at or after `since` when it
    /// is given. What `check-messages` returns, so a conversation that
    /// started after a brief was read can still find it (#405).
    pub fn for_agent(&self, agent_id: Uuid, include_read: bool, since: Option<SystemTime>)
                     -> Vec<&Message> {
        self.messages
            .iter()
            .filter(|m| m.to == agent_id && (include_read || !m.is_read))
            .filter(|m| since.is_none_or(|since| m.timestamp >= since))
            .collect()
    }

    /// Marks message `id` as a dispatched task's goal, which is never owed
    /// a reply (see [`MessageKind::Task`]).
    pub fn mark_task(&mut self, id: Uuid) {
        if let Some(message) = self.messages.iter_mut().find(|m| m.id == id) {
            message.kind = MessageKind::Task;
        }
    }

    /// The messages `agent_id` has read and not answered, oldest first: sent
    /// to it directly by another agent that `sender_present` says still
    /// exists, of a kind owed a reply (see [`MessageKind::owes_reply`]), with
    /// no message from it back to that sender since `counted_from` (#405).
    ///
    /// A reply is any message to the sender, not one that quotes the brief:
    /// messages carry no thread, and an agent reports back to whoever
    /// briefed it. So one reply settles every earlier message from that
    /// sender. A sender that is gone can never be answered, so its briefs
    /// are not owed - holding a reset for them would hold it forever.
    fn unanswered_for(&self, agent_id: Uuid, sender_present: impl Fn(Uuid) -> bool,
                      counted_from: RepliesFrom)
                      -> Vec<&Message> {
        self.messages
            .iter()
            .filter(|m| m.to == agent_id && m.is_read && m.kind.owes_reply() && m.from != agent_id)
            .filter(|m| sender_present(m.from))
            .filter(|m| !self.answered(m, counted_from))
            .collect()
    }

    /// Whether `agent_id` holds a message it has read and not answered, which
    /// holds back a fresh-context restart, a scheduled run and an idle stop.
    /// Counts replies from [`RepliesFrom::Sent`], so it can be false while
    /// [`Self::reopen_unanswered`] still has something to hand over.
    pub fn has_unanswered(&self, agent_id: Uuid, sender_present: impl Fn(Uuid) -> bool) -> bool {
        !self.unanswered_for(agent_id, sender_present, RepliesFrom::Sent)
             .is_empty()
    }

    /// Marks the messages `agent_id` has not answered since reading them
    /// unread again and hands them back, for a conversation that is about to
    /// be replaced: the new one finds them in its inbox, whole, rather than
    /// not at all (#405). Counts replies from [`RepliesFrom::Read`], and hands
    /// over a message with a reply since [`RepliesFrom::Sent`] only once.
    pub fn reopen_unanswered(&mut self, agent_id: Uuid, sender_present: impl Fn(Uuid) -> bool)
                             -> Vec<Message> {
        let due: Vec<(Uuid, bool)> =
            self.unanswered_for(agent_id, sender_present, RepliesFrom::Read)
                .iter()
                .map(|m| (m, self.answered(m, RepliesFrom::Sent)))
                .filter(|(m, despite_reply)| !(*despite_reply && m.reopened_despite_reply))
                .map(|(m, despite_reply)| (m.id, despite_reply))
                .collect();
        let mut reopened = Vec::with_capacity(due.len());
        for m in &mut self.messages {
            let Some((_, despite_reply)) = due.iter().find(|(id, _)| *id == m.id)
            else {
                continue;
            };
            m.is_read = false;
            m.read_at = None;
            m.reopened_despite_reply |= *despite_reply;
            reopened.push(m.clone());
        }
        reopened
    }

    /// Whether `message`'s recipient has written to its sender since
    /// `counted_from`.
    fn answered(&self, message: &Message, counted_from: RepliesFrom) -> bool {
        let since = match counted_from {
            RepliesFrom::Sent => message.timestamp,
            RepliesFrom::Read => message.read_at.unwrap_or(message.timestamp),
        };
        self.messages.iter().any(|reply| {
                                reply.kind.answers()
                                && reply.from == message.to
                                && reply.to == message.from
                                && reply.timestamp >= since
                            })
    }

    /// When message `id` was sent, or `None` if it is not held here.
    #[must_use]
    pub fn sent_at(&self, id: Uuid) -> Option<SystemTime> {
        self.messages
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.timestamp)
    }

    pub fn has_unread(&self, agent_id: Uuid) -> bool {
        self.messages.iter().any(|m| m.to == agent_id && !m.is_read)
    }

    pub fn latest_unread_id(&self, agent_id: Uuid) -> Option<Uuid> {
        self.messages
            .iter()
            .rev()
            .find(|m| m.to == agent_id && !m.is_read)
            .map(|m| m.id)
    }

    /// Prunes the oldest read messages beyond [`READ_RETENTION_LIMIT`].
    /// Unread messages are never touched.
    pub fn cleanup(&mut self) {
        let read_count = self.messages.iter().filter(|m| m.is_read).count();
        if read_count <= READ_RETENTION_LIMIT {
            return;
        }
        let mut to_remove = read_count - READ_RETENTION_LIMIT;
        self.messages.retain(|m| {
                         if m.is_read && to_remove > 0 {
                             to_remove -= 1;
                             false
                         }
                         else {
                             true
                         }
                     });
    }
}

#[cfg(test)]
mod tests;
