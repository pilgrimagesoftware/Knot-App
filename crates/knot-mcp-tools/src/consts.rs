pub const REGISTER_AGENT: &str = "register-agent";
pub const LIST_AGENTS: &str = "list-agents";
pub const DESCRIBE_AGENTS: &str = "describe-agents";
pub const SEND_MESSAGE: &str = "send-message";
pub const CHECK_MESSAGES: &str = "check-messages";
pub const BROADCAST_MESSAGE: &str = "broadcast-message";
pub const LIST_REPOS: &str = "list-repos";
pub const LIST_WORKTREES: &str = "list-worktrees";
pub const CREATE_AGENT: &str = "create-agent";
pub const CLOSE_AGENT: &str = "close-agent";
pub const CREATE_WORKTREE: &str = "create-worktree";
pub const SET_STATUS: &str = "set-status";
pub const SET_WORKING_DIRECTORY: &str = "set-working-directory";
pub const DISPLAY_MARKDOWN: &str = "display-markdown";
pub const VIEW_MERMAID: &str = "view-mermaid";
pub const SHOW_CHECKLIST: &str = "show-checklist";
pub const GET_CHECKLIST: &str = "get-checklist";
pub const PLAN_TASKS: &str = "plan-tasks";
pub const DISPATCH_TASK: &str = "dispatch-task";
pub const COMPLETE_TASK: &str = "complete-task";
pub const TASK_STATUS: &str = "task-status";

/// How long an MCP call waits for the user to confirm it (D9) before it is
/// refused. Long enough to read the dialog; short enough that an agent
/// whose user is away gets an answer it can act on.
pub const CONFIRMATION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// What `check-messages` says while it holds back a task that is to start on
/// a fresh conversation (#627). It has to stop the agent polling: only its
/// turn ending lets the restart happen.
pub const TASK_HELD_NOTICE: &str = "A task is waiting for you and is not listed here, because it is to start in a new \
     conversation. Finish what you are doing, including anything these messages ask for, then end \
     your turn. Knot will restart you and deliver the task. Checking again will not show it.";

/// What `check-messages` says to an agent the user is holding (#589), whether
/// or not messages are waiting: an agent expecting a reply would otherwise
/// poll for it through the whole hold.
pub const AGENT_HELD_NOTICE: &str = "The user is reading this conversation and has put you on hold. New messages are not listed \
     here. End your turn now. Knot will prompt you to check your inbox after the user replies or \
     releases you. Checking again will not show them.";
