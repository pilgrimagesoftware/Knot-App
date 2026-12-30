# Spec Delta

## MODIFIED Requirements

### Requirement: Capability query returns ranked candidates

The registry SHALL answer a query for a set of capability tags with the
entries that carry **every** requested tag and that the caller is permitted
to see. Visibility SHALL follow the rules already governing agent listing:
the caller's own workspace, and companion agents only where the caller owns
them. A query with no tags SHALL return every visible entry.

Results SHALL be ordered so the cheapest agent able to start soonest comes
first: live agents that are Idle and not held (`agent-hold`), then every
other live agent, then deployable bench templates; within each group by
ascending cost tier (`low`, `medium`, `high`), and then by name. Ordering is
a recommendation, not an assignment — the caller still chooses.

A query naming a tag no entry carries SHALL return an empty list and SHALL
NOT be an error, so an orchestrator discovering it has no reviewer gets an
answer it can act on rather than a failure.

#### Scenario: Cheapest idle candidate ranks first

- **WHEN** an agent queries for the tag `code-review` and two idle agents
  carry it, one at cost tier `low` and one at `high`
- **THEN** the `low` agent is listed before the `high` one

#### Scenario: A busy agent ranks below an idle one regardless of cost

- **WHEN** a `high` cost tier agent carrying the tag is Idle and a `low` one
  carrying the same tag is Working
- **THEN** the idle `high` agent is listed first

#### Scenario: All requested tags must match

- **WHEN** the query asks for both `rust` and `testing`, and an agent carries
  only `rust`
- **THEN** that agent is not among the candidates

#### Scenario: No candidate is an empty answer, not a failure

- **WHEN** the query asks for a tag no visible entry carries
- **THEN** the result is an empty candidate list and the call succeeds

#### Scenario: Companion visibility is unchanged

- **WHEN** an agent queries for a tag carried by a companion it does not own
- **THEN** that companion is not among the candidates

#### Scenario: A held agent ranks with the busy ones

- **WHEN** the user is holding an idle `low` cost tier agent carrying the tag
  and an idle `high` one carries it too
- **THEN** the `high` agent is listed first, and the held one after it

#### Scenario: A task only a held agent can do

- **WHEN** a task is dispatched by a tag only a held agent carries, or names
  that agent
- **THEN** the task is delivered to it and waits unread until the hold ends
