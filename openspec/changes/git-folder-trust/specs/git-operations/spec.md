## Purpose

Adds repository trust to `git-operations`: git runs no program that a
repository's own configuration names until the user trusts that repository.

## ADDED Requirements

### Requirement: Repository trust

Before running git in a folder, the system SHALL read the repository's own
configuration entries (scopes `local` and `worktree`, following includes)
and find the keys that name a program for git to run. If there are any and
the trust policy doesn't trust the repository with exactly those entries,
the call SHALL NOT run, SHALL fail with an untrusted-repository error, and
SHALL be reported to the policy.

#### Scenario: An untrusted clean filter

- **WHEN** a repository configures `filter.x.clean` for a file and Knot
  stages that file before the repository is trusted
- **THEN** the filter does not run and the call fails as untrusted

#### Scenario: A trusted clean filter

- **WHEN** the user has trusted the repository with that filter
- **THEN** staging the file runs the filter

#### Scenario: A program added after trust

- **WHEN** a trusted repository's configuration gains another program entry
- **THEN** the next git call there fails as untrusted until it is trusted
  again

#### Scenario: A hook defined in configuration

- **WHEN** a repository configures `hook.<name>.command`
- **THEN** git calls there fail as untrusted until it is trusted

#### Scenario: A repository that names no programs

- **WHEN** a repository's own configuration names no programs
- **THEN** git runs there without asking

### Requirement: Where a folder's repository is

Before each check, the system SHALL know which repository the folder resolves
to now, and SHALL check it as that repository. It MAY reuse an earlier
resolution only while the folder resolves to the same canonical path and
every file it was resolved through is unchanged: the
`.git` of the folder and of each folder above it up to the first that exists,
and the git dir's `commondir` and `gitdir` pointer files.

#### Scenario: A worktree pointed at another repository

- **WHEN** a worktree's `.git` file is rewritten to point at another
  repository, at the same length and with its modification time put back
- **THEN** the next check reads the other repository's configuration

#### Scenario: A folder reached through a repointed link

- **WHEN** a folder is reached through a link into one repository, and the
  link is pointed into another
- **THEN** the next check reads the other repository's configuration

#### Scenario: A worktree redirected through its commondir

- **WHEN** a linked worktree's `commondir` is rewritten to name another
  repository
- **THEN** a program later added to that repository's configuration is seen

### Requirement: A rewritten file reads as changed

A file a resolution was read through SHALL count as changed when its inode or
status-change time changes, even if its length and modification time are put
back. Where a file carries neither, no resolution SHALL be reused.

#### Scenario: A rewrite with its time put back

- **WHEN** a worktree's `.git` file is rewritten at the same length with its
  modification time restored
- **THEN** the folder is resolved again

### Requirement: An unresolvable repository fails closed

When git cannot resolve a folder that holds a `.git`, the check SHALL fail and
the call SHALL NOT run. A folder found to be in no repository SHALL NOT be
remembered as such.

#### Scenario: A broken pointer

- **WHEN** a folder holds a `.git` that git cannot open
- **THEN** the check fails and the git call does not run

### Requirement: Keys that name programs

The keys checked SHALL include `filter.*.{clean,smudge,process}`,
`diff.*.command`, `merge.*.driver`,
`core.{sshCommand,editor,pager,askPass,gitProxy,alternateRefsCommand}`,
`credential[.*].helper`, `gpg[.*].program`, `gpg.ssh.defaultKeyCommand`,
`hook.*.command`, `sequence.editor`, `pager.*`,
`remote.*.{uploadpack,receivepack,vcs}`, `trailer.*.{cmd,command}`,
`include.path`, `includeIf.*.path`, and `protocol` settings that enable `ext`.

#### Scenario: A filter driver

- **WHEN** a repository configures `filter.x.smudge`
- **THEN** it names a program

### Requirement: Keys Knot already turns off do not prompt

Keys Knot turns off on every call it makes on its own - `core.hooksPath`,
`core.fsmonitor`, `diff.external`, `diff.*.textconv` - SHALL NOT be
checked.

#### Scenario: A hooks folder alone

- **WHEN** a repository's only such setting is `core.hooksPath`
- **THEN** git runs there without asking, and the folder's hooks do not run
  on Knot's own calls

#### Scenario: A textconv alone

- **WHEN** a repository's only such setting is `diff.x.textconv`
- **THEN** Knot reads its diffs without asking and without running it

### Requirement: Submodules answer with their repository

The configuration of each checked-out submodule - named in `.gitmodules`
or present only as a gitlink in the index - nested ones included, SHALL be
checked with the repository's own, each entry tagged with the submodule's
path. A checked-out submodule nested deeper than Knot reads SHALL count as
naming a program.

#### Scenario: A submodule's clean filter

- **WHEN** a checked-out submodule configures a clean filter for a changed
  file and Knot reads the repository's status
- **THEN** the filter does not run until the repository is trusted

#### Scenario: A submodule missing from .gitmodules

- **WHEN** the index holds a populated gitlink that `.gitmodules` doesn't
  name, and that submodule configures a clean filter
- **THEN** the filter does not run until the repository is trusted

#### Scenario: A submodule nested too deep to read

- **WHEN** a checked-out submodule is nested deeper than Knot reads
- **THEN** the repository needs trust

### Requirement: Asking the user

The workspace window SHALL show the first repository waiting for an answer,
listing each configured program with control characters shown as `\xNN`,
with Trust and Not now. Trust SHALL be saved per repository with the
entries it was given. Not now SHALL stop asking until the next launch,
and the git panel SHALL offer to review such a repository again. Settings
SHALL list trusted repositories, each removable after confirmation.

#### Scenario: Trusting from the banner

- **WHEN** the user chooses Trust on the banner
- **THEN** the repository and its entries are saved and the banner closes

#### Scenario: Reviewing a repository after Not now

- **WHEN** the user chose Not now and then chooses Review in the git panel
- **THEN** the banner asks about the repository again

#### Scenario: Removing trust

- **WHEN** the user removes a trusted repository in Settings and confirms
- **THEN** the next git call there is refused and asked about again
