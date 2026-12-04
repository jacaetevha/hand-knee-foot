//! What the commands return: views the core computes, so the frontend
//! never scores anything itself (spec §13).

use hkf_app::history::HistoryRow;
use hkf_app::session::{player_names, round_progress, team_label};
use hkf_app::stats::StatsRow;
use hkf_core::Points;
use hkf_core::book::BookField;
use hkf_core::error::ValidationIssue;
use hkf_core::game::{Game, GamePhase, Standing};
use hkf_core::ids::{GameId, PlayerId, TeamId};
use hkf_core::roster::Roster;
use hkf_core::rules::{BookKind, RuleSet};
use hkf_core::scoring::{BookLine, RoundEntry, RoundScore, score_entry};
use hkf_core::theme::ThemeMeta;
use hkf_core::validate::validate_round;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The active theme: its slug, and its CSS (`""` = Midnight felt).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ActiveTheme {
    pub slug: String,
    pub css: String,
}

/// What the app needs before the first screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Startup {
    pub roster: Roster,
    pub theme: ActiveTheme,
    pub notices: Vec<String>,
}

/// Home: the game to resume, if any.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Home {
    pub resume: Option<GameView>,
    pub notices: Vec<String>,
}

/// The rule sets to start a game with.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Presets {
    pub presets: Vec<RuleSet>,
    pub notices: Vec<String>,
}

/// History: every saved game, newest first (`hkf_app::history::history_rows`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct HistoryList {
    pub rows: Vec<HistoryRow>,
    pub notices: Vec<String>,
}

/// Players & Stats: finished-game stats, optionally for one rule set.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct StatsTable {
    pub rows: Vec<StatsRow>,
    /// Rule-set names of finished games, for the filter (`rules_played`).
    pub rules_played: Vec<String>,
    pub notices: Vec<String>,
}

/// A rule set on the Rules screen, with its one-line summary (`hkf_app::rules_form::summary`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct PresetCard {
    pub rules: RuleSet,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct RulesList {
    pub presets: Vec<PresetCard>,
    pub notices: Vec<String>,
}

/// A theme with its CSS (`""` for Midnight felt), for its preview.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ThemeCard {
    pub meta: ThemeMeta,
    pub css: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ThemeList {
    pub themes: Vec<ThemeCard>,
    pub notices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct SettingsInfo {
    /// For the theme menu: Midnight felt first, then by name.
    pub themes: Vec<ThemeMeta>,
    /// `store.root()`, shown as text.
    pub data_dir: String,
    /// `CARGO_PKG_VERSION`.
    pub version: String,
    pub notices: Vec<String>,
}

/// A team as New Game sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
pub struct NewTeam {
    pub name: String,
    pub players: Vec<PlayerId>,
}

/// A player found or added, with the roster as it now is.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct PlayerAdded {
    pub id: PlayerId,
    pub roster: Roster,
}

/// Everything the game screens show that the core computes (spec §13: no
/// scoring in TypeScript).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct GameView {
    pub id: GameId,
    pub rules_name: String,
    pub phase: GamePhase,
    pub finished: bool,
    /// `hkf_app::session::round_progress`, e.g. "Round 2 of 4 (+1 optional)".
    pub progress: String,
    /// The next round's meld minimum (`Game::current_round_rule`), if any.
    pub meld_minimum: Option<u32>,
    /// In team order.
    pub teams: Vec<TeamView>,
    /// `Game::standings`: ranked, ties share a rank.
    pub standings: Vec<Standing>,
    /// `rounds[i][t]`: round `i`'s total for team `t` (team order), 0 if missing.
    pub rounds: Vec<Vec<Points>>,
    /// `Game::totals`, in team order.
    pub totals: Vec<Points>,
    /// `Game::winners` when finished, else empty.
    pub winners: Vec<TeamId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct TeamView {
    pub id: TeamId,
    /// `team_label`: the name, or the players, or "Team".
    pub label: String,
    /// `player_names`: "Ann & Bo".
    pub players: String,
}

impl GameView {
    pub fn new(game: &Game, roster: &Roster) -> Self {
        let finished = game.is_finished();
        Self {
            id: game.id,
            rules_name: game.rules.name.clone(),
            phase: game.phase(),
            finished,
            progress: round_progress(game),
            meld_minimum: game.current_round_rule().map(|r| r.meld_minimum),
            teams: game
                .teams
                .iter()
                .map(|team| TeamView {
                    id: team.id,
                    label: team_label(team, roster),
                    players: player_names(roster, &team.players),
                })
                .collect(),
            standings: game.standings(),
            rounds: (0..game.rounds.len())
                .map(|i| {
                    game.teams
                        .iter()
                        .map(|team| game.round_score(i, team.id).map_or(0, |s| s.total))
                        .collect()
                })
                .collect(),
            totals: game.totals().into_iter().map(|(_, total)| total).collect(),
            winners: if finished { game.winners() } else { Vec::new() },
        }
    }
}

/// The live score of a round being entered.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct RoundPreview {
    /// Same order as the entries sent.
    pub teams: Vec<TeamPreview>,
    /// `validate_round`: empty means Save may be enabled.
    pub issues: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct TeamPreview {
    pub score: RoundScore,
    pub books: Vec<BookPreview>,
}

/// What `BookLine` doesn't say in words (spec §10 follow-up): one per book.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct BookPreview {
    /// The derived book's kind (rules.book_type(value.book_type).kind); None when invalid.
    pub kind: Option<BookKind>,
    /// For an invalid book, which control to outline: `BookError::field()`.
    pub fix: Option<BookField>,
    /// For an invalid book, `BookError`'s Display text.
    pub error: Option<String>,
}

/// Score each entry and validate the round, as the core would on save.
pub fn preview(rules: &RuleSet, teams: &[TeamId], entries: &[RoundEntry]) -> RoundPreview {
    let teams_preview = entries
        .iter()
        .map(|entry| {
            let score = score_entry(rules, entry);
            let books = score
                .books
                .iter()
                .map(|line| match line {
                    BookLine::Valid(value) => BookPreview {
                        kind: rules.book_type(&value.book_type).map(|t| t.kind),
                        fix: None,
                        error: None,
                    },
                    BookLine::Invalid { error } => BookPreview {
                        kind: None,
                        fix: Some(error.field()),
                        error: Some(error.to_string()),
                    },
                })
                .collect();
            TeamPreview { score, books }
        })
        .collect();
    RoundPreview {
        teams: teams_preview,
        issues: validate_round(rules, teams, entries),
    }
}
