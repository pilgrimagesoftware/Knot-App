//! The workspace window's two context menus.
//!
//! Both follow the same shape: a `*Targets` struct carrying what a handler
//! needs to act (the store, the window, the workspace), a `*_facts` reader
//! that snapshots the state the menu's contents depend on, a builder, and a
//! runner. The decision of *which entries exist and which are enabled* is
//! not here - it lives in [`crate::app_state`], where it is pure and tested.

mod agent_row;
mod agent_row_actions;
mod alternate_line;
mod confirm;
mod menu_bar;
#[cfg(test)]
mod move_tests;
mod sidebar;

pub(crate) use agent_row::*;
pub(crate) use alternate_line::alternate_line_key_bindings;
#[cfg(test)]
pub(in crate::workspace_window) use alternate_line::line_selector;
pub(in crate::workspace_window) use confirm::*;
pub(in crate::workspace_window) use menu_bar::*;
pub(crate) use sidebar::*;
