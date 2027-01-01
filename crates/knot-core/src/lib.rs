//! Shared types, error model, constants, localization lookup, and the durable
//! settings store for the Knot Rust port.
//!
//! The `settings` module implements
//! `openspec/specs/settings-persistence/spec.md`; the `import` module
//! implements `openspec/specs/data-import/spec.md`.

rust_i18n::i18n!("locales", fallback = "en");

pub mod adapter_prefix;
pub mod agent_type;
pub mod app_data_dir;
pub mod cache_dir;
pub mod consts;
pub mod credential;
pub mod error;
pub mod exec_path;
pub mod folder_name;
pub mod import;
pub mod l10n;
pub mod log_dir;
pub mod mcp_token_path;
pub mod pull_request_url;
pub mod schedule;
pub mod settings;
#[cfg(all(unix, any(test, feature = "test-support")))]
pub mod test_script;

pub use adapter_prefix::adapter_prefix;
pub use app_data_dir::app_data_dir;
pub use cache_dir::cache_dir;
pub use error::{Error, Result};
pub use exec_path::{resolve_program, search_path};
pub use folder_name::folder_name;
pub use l10n::t;
pub use log_dir::log_dir;
pub use mcp_token_path::mcp_client_token_path;
pub use settings::{
    ActivationMode, AiProvider, AppearanceMode, AutopilotAction, BenchAgent, Capabilities,
    CostTier, KeybindingSettings, LayoutMode, Persona, PersonaState, PersonaType, Prompt,
    PromptReferences, SavedAgent, SavedPullRequest, SavedWindowBounds, Settings, SharedSettings,
    ShortcutModifiers, StartupPrompt, TrustedRepository, UnknownVariant, ViewMode, Workspace,
    WorkspaceUiState, detect_source_base_folder,
};
