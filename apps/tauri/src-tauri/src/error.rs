//! `CommandError`: how every command fails (spec §13).

use hkf_app::session::SessionError;
use hkf_core::error::{GameError, RulesError, RulesField, StoreError, ValidationIssue};
use hkf_core::game::Game;
use serde::Serialize;
use ts_rs::TS;

/// What every command returns on failure (spec §13): `{ kind, message, details }`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct CommandError {
    pub kind: ErrorKind,
    /// The `Display` text, so the frontend never re-implements the English.
    pub message: String,
    pub details: Option<ErrorDetails>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Conflict,
    Deleted,
    NotFound,
    Validation,
    Rules,
    Roster,
    Game,
    Theme,
    UnsupportedSchema,
    BuiltinReadOnly,
    Store,
}

/// JSON: `{ "issues": [...] }` | `{ "rules": [...] }` | `{ "pending": Game }`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum ErrorDetails {
    Issues {
        issues: Vec<ValidationIssue>,
    },
    Rules {
        rules: Vec<RulesProblem>,
    },
    /// Our version of the game, for "Overwrite with mine" / "Keep it".
    Pending {
        pending: Box<Game>,
    },
}

/// A rule-set problem with the field it belongs to (spec §10 follow-up).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RulesProblem {
    pub field: RulesField,
    pub message: String,
}

impl CommandError {
    fn new(kind: ErrorKind, message: String, details: Option<ErrorDetails>) -> Self {
        Self {
            kind,
            message,
            details,
        }
    }

    /// A roster edit was refused (e.g. a blank name).
    pub fn roster(message: String) -> Self {
        Self::new(ErrorKind::Roster, message, None)
    }

    /// Kind `store`, no details: an I/O failure outside the store (reading an upload, opening a folder).
    pub fn store(message: String) -> Self {
        Self::new(ErrorKind::Store, message, None)
    }

    /// The same error with `prefix` before its message, e.g. "Couldn't add ocean.css: ".
    pub fn with_prefix(mut self, prefix: &str) -> Self {
        self.message = format!("{prefix}{}", self.message);
        self
    }

    /// Kind `rules`; the message is the first problem's; `details.rules` lists every one, in form order.
    pub fn invalid_rules(errors: &[RulesError]) -> Self {
        let rules: Vec<RulesProblem> = errors.iter().map(RulesProblem::from).collect();
        let message = rules.first().map(|p| p.message.clone()).unwrap_or_default();
        Self::new(
            ErrorKind::Rules,
            message,
            Some(ErrorDetails::Rules { rules }),
        )
    }
}

impl From<&RulesError> for RulesProblem {
    fn from(e: &RulesError) -> Self {
        Self {
            field: e.field(),
            message: e.to_string(),
        }
    }
}

impl From<StoreError> for CommandError {
    fn from(e: StoreError) -> Self {
        let kind = match &e {
            StoreError::Conflict { .. } => ErrorKind::Conflict,
            StoreError::Deleted { .. } => ErrorKind::Deleted,
            StoreError::NotFound(_) => ErrorKind::NotFound,
            StoreError::UnsupportedSchema { .. } => ErrorKind::UnsupportedSchema,
            StoreError::BuiltinReadOnly => ErrorKind::BuiltinReadOnly,
            StoreError::Rules(rules) => {
                return Self::invalid_rules(std::slice::from_ref(rules));
            }
            StoreError::Theme(_) => ErrorKind::Theme,
            StoreError::Io(_)
            | StoreError::Parse { .. }
            | StoreError::InvalidId(_)
            | StoreError::NoDataDir => ErrorKind::Store,
        };
        Self::new(kind, e.to_string(), None)
    }
}

impl From<GameError> for CommandError {
    fn from(e: GameError) -> Self {
        let message = e.to_string();
        match e {
            GameError::Validation(v) => Self::new(
                ErrorKind::Validation,
                message,
                Some(ErrorDetails::Issues { issues: v.0 }),
            ),
            GameError::Rules(rules) => Self::invalid_rules(std::slice::from_ref(&rules)),
            _ => Self::new(ErrorKind::Game, message, None),
        }
    }
}

impl From<SessionError> for CommandError {
    fn from(e: SessionError) -> Self {
        let message = e.to_string();
        match e {
            SessionError::Game(e) => e.into(),
            SessionError::Conflict { pending } => Self::new(
                ErrorKind::Conflict,
                message,
                Some(ErrorDetails::Pending { pending }),
            ),
            SessionError::Deleted { pending } => Self::new(
                ErrorKind::Deleted,
                message,
                Some(ErrorDetails::Pending { pending }),
            ),
            SessionError::Store(e) => e.into(),
        }
    }
}
