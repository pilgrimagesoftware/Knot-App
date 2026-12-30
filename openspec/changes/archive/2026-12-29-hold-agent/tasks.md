# Tasks

## 0. Approval

- [x] 0.1 Paul decides the four choices in `proposal.md`; the deltas are
      updated to match

## 1. State

- [x] 1.1 `Agent::held`, with a store setter that moves the revision only on a
      change; cleared by restart and deactivation; not saved, forked or
      duplicated
- [x] 1.2 Tests: set, clear, restart and deactivation clear it, not in the
      saved roster

## 2. MCP

- [x] 2.1 `check-messages` withholds every unread message from a held agent
      and leaves it unread, in every mode; hold notice
- [x] 2.2 A held agent with a fresh restart due gets the hold notice, never
      the one promising a restart
- [x] 2.3 `held` in `list-agents` and `describe-agents`
- [x] 2.4 `close-agent` refuses a held target, after the ownership check
- [x] 2.5 Tests: withheld and still unread with each option, read messages
      still listed with `includeRead`, listed after release, the notice for
      hold alone and for hold plus restart
- [x] 2.6 Tests: `close-agent` on a held agent removes neither it nor its
      companions, and works after release; a caller that did not create it
      still gets the permission message
- [x] 2.7 The registry ranks a held agent with the busy ones, for
      `describe-agents` and for `dispatch-task`'s pick by capability
- [x] 2.8 Tests: the ranking held and released; a task by capability goes to
      a free agent; one naming a held agent, or that only it can do, is
      delivered and waits

## 3. Window

- [x] 3.1 Hold: set the flag, withdraw queued nudges and forget them, stop
      following output
- [x] 3.2 Release by the user; release when a user prompt is handed over, by
      direct send, queue or steer
- [x] 3.3 `NudgeCheck` gains `held`; no nudge while it is set
- [x] 3.4 The fresh-context restart waits while held, and while a turn is
      active or a user prompt is queued
- [x] 3.5 `SkipReason::Held` from `scheduled_run_blocker`, which also keeps
      the idle policy away
- [x] 3.6 Autopilot's reply is dropped, with a notice, while held

## 4. View

- [x] 4.1 Hold and Release button in the response action bar
- [x] 4.2 The strip above the composer: waiting count, pending restart,
      Release
- [x] 4.3 Sidebar "Held" line, and the compact sidebar's tooltip
- [x] 4.4 `en.yml` keys for every new string

## 5. Window tests

- [x] 5.1 Held: no nudge for a new message, nor for one already queued
- [x] 5.2 Release: exactly one nudge
- [x] 5.3 Submit: the user's prompt goes before the nudge, for an idle agent
      and for one in a turn with a nudge already queued
- [x] 5.4 A queued prompt that is deleted leaves the agent held
- [x] 5.5 The restart waits while held, happens after release, and does not
      cut off the user's prompt while the store still says Idle
- [x] 5.6 A scheduled start is skipped and an idle reset does not happen
      while held
- [x] 5.7 An Autopilot reply is not sent while held
- [x] 5.8 The button and the strip's Release are reached with Tab and pressed
      from the keyboard

## 6. Docs

- [x] 6.1 `docs/site/latest/agents.md`: holding an agent
- [x] 6.2 `docs/site/latest/coordination.md`: what a sender and a held agent
      see

## 7. Review round 1

- [x] 7.1 A message withheld from the turn its nudge started is nudged again
      after release
- [x] 7.2 Holding withdraws a queued Autopilot reply, with the notice
- [x] 7.3 The restart does not wait for a prompt behind a usage limit or a
      failed one, and keeps the queue
- [x] 7.4 "Yes, Continue" releases and sends, tested
- [x] 7.5 A hold survives a reopened window only if the conversation resumed
- [x] 7.6 A broadcast ends each recipient's hold: spec, docs, test
- [x] 7.7 An Autopilot reply a steer hands back during a hold is withdrawn

## 8. Usability pass

- [x] 8.1 Hold Agent and Release Agent in the agent's context menu and the
      Agents menu, since a response's button is hidden while a turn runs
      (#708); tests, docs
