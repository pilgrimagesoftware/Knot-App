//! Decides how to launch an agent - a shell agent's terminal command, or a
//! non-shell agent's ACP adapter - and builds the registration prompts sent
//! to it, and the startup prompt that follows them.
//!
//! Contract: `openspec/specs/agent-launch-command/spec.md` and
//! `openspec/specs/prompt-library/spec.md`.

mod adapter;
mod adapter_env;
mod agent_options;
mod builders;
mod capabilities;
mod consts;
mod credential_exposure;
mod default_mode;
mod escape;
mod handoff;
mod instructions;
mod mcp_wait;
mod registration;
mod startup;
mod user_inputs;
mod variables;

pub use adapter::{AdapterConfig, InstallMethod, acp_adapter};
pub use adapter_env::AdapterEnv;
pub use agent_options::{AdapterOptions, adapter_options};
pub use builders::{
    LaunchPlan, LaunchRequest, agent_mcp_url, build_agent_command, build_initialization_command,
    mcp_url, mcp_url_for_port, plan_launch, server_url_for_port,
};
pub use capabilities::{keeps_mcp_query, supports_inline_registration};
pub use consts::AGENT_FOLDER_ENV;
pub use credential_exposure::{CommandLineDelivery, command_line_delivery};
pub use default_mode::{DefaultMode, unconfigured_default_mode};
pub use escape::persona_prompt;
pub use handoff::{OpenThread, handoff_note, reset_notice};
pub use instructions::{
    DeliveryRequest, InstructionCarrier, InstructionDelivery, InstructionsFile,
    instruction_carrier, instruction_delivery, merge_session_meta, standing_instructions,
};
pub use mcp_wait::claude_tool_timeout;
pub use registration::{
    acp_registration_prompt, knot_instructions, registration_prompt, registration_user_prompt,
    resume_registration_prompt,
};
pub use startup::{ContextSource, read_context, resolve_startup_prompt};
pub use user_inputs::{InputValues, MAX_PROMPT_INPUTS, UserInput, malformed_inputs, user_inputs};
pub use variables::{
    PromptContext, PromptVariable, UnknownVariable, expand, unknown_variables, uses_variable,
};
