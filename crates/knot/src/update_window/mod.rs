//! The update window (`app-updates`: "The update window offers install,
//! later or skip"): what a check found, and the choices that go with it.
//!
//! A single instance, opened when the user asks for a check and kept in step
//! with [`crate::app_updates::AppUpdates`] by observing it. `content` decides
//! what to show for a state, `pane` draws it, `window` opens and owns it.

mod content;
mod pane;
mod window;

pub(crate) use window::check_and_show;
// Only the macOS install reports a failed update at launch.
#[cfg(target_os = "macos")]
pub(crate) use window::open;
