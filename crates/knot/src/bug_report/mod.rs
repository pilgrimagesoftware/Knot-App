//! Help > Report an Issue (`openspec/specs/bug-reporting`). The dialog,
//! scrubbing and filing are Postillion's; this module hands it Knot's
//! repository, text, logs and diagnostics.

mod diagnostics;
mod report_issue;

pub(crate) use report_issue::register_report_issue_action;
#[cfg(test)]
pub(crate) use report_issue::{context, lookup, register_report_issue_action_with};
