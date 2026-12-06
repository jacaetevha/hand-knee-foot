//! Every error type in the crate.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::TeamId;

/// A `RuleSet` breaks one of its invariants.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RulesError {
    #[error("the rule set needs a name")]
    EmptyName,
    #[error("the rule set needs at least one round")]
    NoRounds,
    #[error("round 1 cannot be optional")]
    FirstRoundOptional,
    /// Round number, 1-based as shown to the user.
    #[error("optional rounds must come after every required round (round {0} is required)")]
    OptionalBeforeRequired(usize),
    #[error("the rule set needs at least one pile")]
    NoPiles,
    #[error("each pile can only be listed once")]
    DuplicatePile,
    #[error("a book must have at least 3 cards")]
    BookSizeTooSmall,
    #[error("the wild-card limit for dirty books must be smaller than the book size")]
    TooManyWildsAllowed,
    #[error("every book type needs an id and a label")]
    UnnamedBookType,
    #[error("book type id `{0}` is used more than once")]
    DuplicateBookType(String),
    #[error("expected exactly one {kind} book type, found {found}")]
    WrongKindCount { kind: String, found: usize },
    #[error("at most one wild-card book type is allowed")]
    MultipleWild,
    #[error("rank {rank} must map to a special book type, but `{book_type}` is not one")]
    SpecialRankNotSpecial { rank: String, book_type: String },
    #[error("rank {0} is mapped to more than one special book type")]
    DuplicateSpecialRank(String),
    #[error("special book type `{0}` has no rank mapped to it, so it can never be made")]
    UnmappedSpecialType(String),
    #[error("required book type `{0}` does not exist")]
    UnknownRequiredBook(String),
    #[error("required book type `{0}` is listed more than once")]
    DuplicateRequiredBook(String),
    #[error("required book type `{0}` needs a count of at least 1")]
    ZeroRequiredBooks(String),
}

impl RulesError {
    /// The rule-editor field (or section) this problem belongs to.
    pub fn field(&self) -> RulesField {
        match self {
            RulesError::EmptyName => RulesField::Name,
            RulesError::NoRounds
            | RulesError::FirstRoundOptional
            | RulesError::OptionalBeforeRequired(_) => RulesField::Rounds,
            RulesError::NoPiles | RulesError::DuplicatePile => RulesField::Piles,
            RulesError::BookSizeTooSmall => RulesField::BookSize,
            RulesError::TooManyWildsAllowed => RulesField::MaxWildsInDirty,
            RulesError::UnnamedBookType
            | RulesError::DuplicateBookType(_)
            | RulesError::WrongKindCount { .. }
            | RulesError::MultipleWild => RulesField::BookTypes,
            RulesError::SpecialRankNotSpecial { .. }
            | RulesError::DuplicateSpecialRank(_)
            | RulesError::UnmappedSpecialType(_) => RulesField::SpecialRanks,
            RulesError::UnknownRequiredBook(_)
            | RulesError::DuplicateRequiredBook(_)
            | RulesError::ZeroRequiredBooks(_) => RulesField::RequiredBooks,
        }
    }
}

/// Which part of a `RuleSet` a `RulesError` points at, so both UIs can put
/// the message next to the right control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RulesField {
    Name,
    Rounds,
    Piles,
    BookSize,
    MaxWildsInDirty,
    BookTypes,
    SpecialRanks,
    RequiredBooks,
}

/// Which part of a round entry a validation issue points at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Field {
    /// The set of entries itself (missing, duplicate or unknown team).
    Entries,
    /// A book, by its index in `RoundEntry::books`.
    Book {
        index: usize,
    },
    WentOut,
    WentDownFirst,
    /// The black 3s melded going out.
    BlackThrees,
}

/// One field-addressable problem with a round entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub team: Option<TeamId>,
    pub field: Field,
    pub message: String,
}

/// Returned when an invalid round is saved.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the round has {} problem(s)", .0.len())]
pub struct ValidationError(pub Vec<ValidationIssue>);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GameError {
    #[error(transparent)]
    Rules(#[from] RulesError),
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("a game needs at least two teams")]
    NeedTwoTeams,
    /// Team number, 1-based as shown to the user.
    #[error("team {0} has no players")]
    EmptyTeam(usize),
    #[error("a player can only be on one team")]
    PlayerOnTwoTeams,
    #[error("two teams have the same id")]
    DuplicateTeamId,
    #[error("the game is already finished")]
    AlreadyFinished,
    #[error("every round in these rules has been played")]
    NoMoreRounds,
    /// 0-based round index (the message shows it 1-based).
    #[error("round {} has not been played", .0 + 1)]
    RoundNotFound(usize),
    #[error("record at least one round before finishing")]
    NoRoundsToFinish,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RosterError {
    #[error("a player needs a name")]
    EmptyName,
    #[error("there is already a player named {0}")]
    DuplicateName(String),
    #[error("player not found")]
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ThemeError {
    #[error("the CSS could not be parsed: {0}")]
    Parse(String),
    #[error("themes cannot use @import")]
    ForbiddenImport,
    #[error("themes may only use data: URLs and relative paths (found `{0}`)")]
    RemoteUrl(String),
    #[error("themes cannot contain `</style`")]
    ClosesStyleElement,
    #[error("the built-in theme cannot be changed or deleted")]
    BuiltinReadOnly,
    #[error("theme `{0}` not found")]
    NotFound(String),
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{file} could not be read: {message}")]
    Parse { file: String, message: String },
    #[error("{file} was changed by another window or app")]
    Conflict { file: String },
    #[error("{file} was deleted by another window or app")]
    Deleted { file: String },
    #[error(
        "{file} was saved by a newer version of the app (format {found}; this app supports up to {supported})"
    )]
    UnsupportedSchema {
        file: String,
        found: u32,
        supported: u32,
    },
    #[error("{0} not found")]
    NotFound(String),
    #[error("built-in rule sets keep their name and id, and can't be deleted")]
    BuiltinReadOnly,
    #[error("`{0}` is not a built-in rule set")]
    NotBuiltin(String),
    #[error("`{0}` is not a valid id")]
    InvalidId(String),
    #[error("no data folder is available on this system")]
    NoDataDir,
    #[error(transparent)]
    Rules(#[from] RulesError),
    #[error(transparent)]
    Theme(#[from] ThemeError),
}

/// A `.hkf` game file that can't be imported, or a game that can't be exported.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExchangeError {
    #[error("This isn't a Hand, Knee & Foot game file.")]
    NotAGameFile,
    #[error("This game was made by a newer version of the app. Update the app to open it.")]
    NewerVersion { found: u32, supported: u32 },
    #[error("This game file can't be used: {0}")]
    Invalid(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_error_reports_issue_count() {
        let issue = ValidationIssue {
            team: None,
            field: Field::Entries,
            message: "x".into(),
        };
        let err = ValidationError(vec![issue.clone(), issue]);
        assert_eq!(err.to_string(), "the round has 2 problem(s)");
    }

    #[test]
    fn field_serializes_with_kind_tag() {
        let json = serde_json::to_string(&Field::Book { index: 2 }).unwrap();
        assert_eq!(json, r#"{"kind":"book","index":2}"#);
    }
}
