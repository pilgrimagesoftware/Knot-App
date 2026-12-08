//! `session/request_permission`: what the agent asks, the options it
//! offers, and which option a decision answers with
//! (<https://agentclientprotocol.com/protocol/tool-calls>, "Requesting
//! Permission").
//!
//! Each option carries a `kind` - allow or reject, once or always - and a
//! decision is resolved against those kinds, never against the options'
//! order or wording. Claude's adapter lists "Always Allow" first, so the
//! order-based rule this replaced answered every plain Allow as Always
//! Allow (#530).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// A `session/request_permission` request from the agent, awaiting the
/// caller's decision.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionRequest {
    pub rpc_id:          Value,
    pub tool_call_id:    String,
    pub tool_call_title: Option<String>,
    /// The tool call's `kind` (`execute`, `edit`, ...) as the request's
    /// `toolCall` gives it, when it does.
    pub tool_kind:       Option<String>,
    /// The tool call's `rawInput` as the request's `toolCall` gives it: what
    /// the tool would be run with.
    pub raw_input:       Option<Value>,
    pub options:         Vec<PermissionOption>,
}

impl PermissionRequest {
    /// Reads a `session/request_permission` request's `params`, answered by
    /// `rpc_id`.
    ///
    /// The spec nests the tool call: `params.toolCall` is a
    /// `ToolCallUpdate` with the `toolCallId` and, optionally, the call's
    /// `title`, `kind` and `rawInput`
    /// (<https://agentclientprotocol.com/protocol/tool-calls>, "Requesting
    /// Permission"). A flat `params.toolCallId` is kept as a fallback for
    /// adapters that send it. Options that will not parse leave none, so
    /// the request is still asked rather than dropped.
    #[must_use]
    pub fn from_params(rpc_id: Value, params: &Value) -> Self {
        let tool_call = params.get("toolCall");
        let text = |field: &str| {
            tool_call.and_then(|call| call.get(field))
                     .and_then(Value::as_str)
                     .map(str::to_owned)
        };
        let tool_call_id = text("toolCallId").or_else(|| {
                                                 params.get("toolCallId")
                                                       .and_then(Value::as_str)
                                                       .map(str::to_owned)
                                             })
                                             .unwrap_or_default();
        Self { rpc_id,
               tool_call_id,
               tool_call_title: text("title"),
               tool_kind: text("kind"),
               raw_input: tool_call.and_then(|call| call.get("rawInput"))
                                   .filter(|input| !input.is_null())
                                   .cloned(),
               options: parse_options(params.get("options")) }
    }

    /// Whether `decision` names an option this request offers - an Always
    /// Allow the agent did not offer is not a decision the user can make.
    #[must_use]
    pub fn offers(&self, decision: PermissionDecision) -> bool {
        decision.answer(&self.options).is_some()
    }

    /// Whether any option says what kind it is. Without kinds the options
    /// are read the way they were before kinds were parsed.
    #[must_use]
    pub fn has_kinds(&self) -> bool {
        has_kinds(&self.options)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PermissionOption {
    #[serde(rename = "optionId")]
    pub option_id: String,
    pub name:      String,
    /// What choosing this option means. `None` when the agent sent no kind,
    /// or one this client does not know - which leaves the option offered
    /// rather than failing the whole request.
    #[serde(default, deserialize_with = "known_kind")]
    pub kind:      Option<PermissionOptionKind>,
}

/// The four kinds an option can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionOptionKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
}

impl PermissionOptionKind {
    const ALL: [Self; 4] = [Self::AllowOnce,
                            Self::AllowAlways,
                            Self::RejectOnce,
                            Self::RejectAlways];

    /// The protocol's spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AllowOnce => "allow_once",
            Self::AllowAlways => "allow_always",
            Self::RejectOnce => "reject_once",
            Self::RejectAlways => "reject_always",
        }
    }
}

impl fmt::Display for PermissionOptionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An unknown kind is not one of the four.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKind(pub String);

impl FromStr for PermissionOptionKind {
    type Err = UnknownKind;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL.into_iter()
                 .find(|kind| kind.as_str() == value)
                 .ok_or_else(|| UnknownKind(value.to_owned()))
    }
}

/// Reads `kind` leniently: an unknown or malformed value is `None`, so one
/// option from a newer protocol revision cannot empty the whole list.
fn known_kind<'de, D>(deserializer: D) -> Result<Option<PermissionOptionKind>, D::Error>
    where D: Deserializer<'de> {
    let raw = Option::<Value>::deserialize(deserializer)?;
    Ok(raw.as_ref()
          .and_then(Value::as_str)
          .and_then(|kind| kind.parse().ok()))
}

/// What the user decided about a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    /// Allow this call only: the `allow_once` option.
    Allow,
    /// Allow it from now on: the `allow_always` option.
    AllowAlways,
    /// Refuse it: the `reject_once` option, else `reject_always` - refusing
    /// more than asked is the safe direction, allowing more is not.
    Deny,
    /// The option at this index, chosen by its own control.
    Choose(usize),
}

/// How a permission request is answered
/// (<https://agentclientprotocol.com/protocol/tool-calls>, "Requesting
/// Permission"): with one of the options the agent offered, or `cancelled`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionOutcome {
    /// The option with this id.
    Selected(String),
    /// No option: the request is refused without choosing one.
    Cancelled,
}

/// The names an option without a kind must have - all of its id or all of
/// its name, in any letter case - to count as a refusal. Matched whole, never
/// as a part: "Never deny again (allow always)" contains "deny" and allows.
const REFUSALS: &[&str] = &["deny", "reject", "reject_once", "no"];

/// The names that make an option without a kind read as allowing, matched
/// the same way. An option whose id or name is one of these is never taken
/// for a refusal, whatever its other field says: an option with id
/// `allow_always` and name "No" allows.
const ALLOWS: &[&str] = &["allow",
                          "allow_once",
                          "allow_always",
                          "always",
                          "always_allow",
                          "yes",
                          "approve",
                          "accept",
                          "ok"];

impl PermissionDecision {
    /// The index of the option this decision picks, when it picks one.
    ///
    /// With kinds, each decision takes its own kind and nothing else: an
    /// Allow on a request offering only Always Allow picks nothing, rather
    /// than granting more than the user chose. Without kinds nothing says
    /// what an option does, so Allow picks none and the user chooses one by
    /// name; Deny picks only an option whose whole id or name is a refusal
    /// ([`REFUSALS`]).
    #[must_use]
    pub fn option_index(self, options: &[PermissionOption]) -> Option<usize> {
        let of_kind = |wanted: PermissionOptionKind| {
            options.iter()
                   .position(|option| option.kind == Some(wanted))
        };
        if let Self::Choose(index) = self {
            return (index < options.len()).then_some(index);
        }
        if !has_kinds(options) {
            return match self {
                Self::Allow | Self::AllowAlways | Self::Choose(_) => None,
                Self::Deny => options.iter().position(is_refusal),
            };
        }
        match self {
            Self::Allow => of_kind(PermissionOptionKind::AllowOnce),
            Self::AllowAlways => of_kind(PermissionOptionKind::AllowAlways),
            Self::Deny => {
                of_kind(PermissionOptionKind::RejectOnce).or_else(|| {
                                                             of_kind(PermissionOptionKind::RejectAlways)
                                                         })
            }
            Self::Choose(_) => None,
        }
    }

    /// The id of the option this decision picks, when it picks one.
    #[must_use]
    pub fn option_id(self, options: &[PermissionOption]) -> Option<String> {
        self.option_index(options)
            .map(|index| options[index].option_id.clone())
    }

    /// How this decision answers a request offering `options`, or `None`
    /// when it is not on offer.
    ///
    /// Deny is always on offer: with no option that refuses, it answers
    /// `cancelled` rather than choosing one of the agent's. Nothing else
    /// answers with an option the agent did not offer.
    #[must_use]
    pub fn answer(self, options: &[PermissionOption]) -> Option<PermissionOutcome> {
        match self.option_id(options) {
            Some(id) => Some(PermissionOutcome::Selected(id)),
            None => (self == Self::Deny).then_some(PermissionOutcome::Cancelled),
        }
    }
}

/// Whether an option without a kind is a refusal: its whole id or name is
/// one of [`REFUSALS`], and neither is one of [`ALLOWS`].
fn is_refusal(option: &PermissionOption) -> bool {
    let names = [option.option_id.trim().to_lowercase(),
                 option.name.trim().to_lowercase()];
    names.iter().any(|name| REFUSALS.contains(&name.as_str()))
    && !names.iter().any(|name| ALLOWS.contains(&name.as_str()))
}

/// The options a request offers, each read on its own: one that will not
/// parse is dropped (and logged) rather than taking the others with it, so
/// the request is still answered by an explicit choice.
fn parse_options(options: Option<&Value>) -> Vec<PermissionOption> {
    let Some(Value::Array(options)) = options
    else {
        return Vec::new();
    };
    options.iter()
           .filter_map(|option| {
               serde_json::from_value(option.clone()).map_err(|error| {
                                                         eprintln!("knot-acp: dropped a \
                                                                    permission option that \
                                                                    did not parse: {error}");
                                                     })
                                                     .ok()
           })
           .collect()
}

fn has_kinds(options: &[PermissionOption]) -> bool {
    options.iter().any(|option| option.kind.is_some())
}

#[cfg(test)]
mod tests;
