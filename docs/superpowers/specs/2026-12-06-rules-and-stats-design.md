# Rules and Stats Changes — Design

Date: 2026-12-06. Builds on [the scorer design](2026-12-02-hand-knee-foot-scorer-design.md)
(§3 rules, §4 scoring, §6 stats, §9 storage), which this updates where noted.

## 1. Goals

1. New defaults: going down first is worth 100 in Hand & Foot too, and Hand & Foot requires one
   Clean and one Dirty book to go out.
2. A black-3 meld when going out: 3 or 4 black 3s, each count with its own bonus.
3. Going down first is always recorded, whatever the bonus.
4. The built-in rule sets can be edited, and reset to the app's defaults.
5. Stats per game type: going down first, going out, books by type, total points, and average
   points per game and per round, for players and for teams.

Out of scope: changing how existing games score (they keep their rules snapshot), new `.hkf`
file versions, stats for unfinished games.

## 2. Defaults (updates scorer spec §3.2)

| | Hand & Foot | Hand, Knee & Foot |
|---|---|---|
| Going down first bonus | **100** (was 0) | 100 |
| Required books ("making book") | **1 Clean, 1 Dirty** (was none) | 1 each of Clean, Dirty, Wild, 5s, 7s |
| Black-3 meld bonus (3 / 4) | **+100 / +200** (new) | **+100 / +200** (new) |

Everything else in §3.2 is unchanged. Notes text:

- Hand & Foot: "Making book: one clean and one dirty book are required before going out. Dirty
  books may contain at most 3 wild cards. Black 3s can only be melded when going out, three or
  four at a time."
- Hand, Knee & Foot: its current notes, plus "Black 3s can only be melded when going out, three
  or four at a time."

## 3. Black-3 meld

### 3.1 Rules

`RuleSet` gains:

```rust
#[derive(Default, PartialEq, Eq)]
pub struct BlackThreeMeld { pub three: i32, pub four: i32 }

#[serde(default, skip_serializing_if = "BlackThreeMeld::is_off")]
pub black_three_meld: BlackThreeMeld,
```

- Each count is allowed only when its bonus isn't 0: `allows(3)` is `three != 0`, `allows(4)` is
  `four != 0`. `is_off()` (both 0) means the meld isn't allowed at all and the UI hides it.
- `#[serde(default)]` means rule sets and games saved before this change load with 0/0: their
  scores don't change.
- Negative values are accepted, like other bonuses in custom rules.

### 3.2 Round entry

`RoundEntry` gains
`#[serde(default, skip_serializing_if = "is_zero")] pub black_threes_melded: u8`: 0, 3 or 4. Old
games load with 0.

Both new fields are left out of saved JSON when they're 0, so a file without them saves back
byte-for-byte the same. That keeps `crates/hkf-core/tests/format_v1.rs` (which round-trips the v1
fixtures and must not change) passing, and is why the schema version stays 1.

### 3.3 Scoring (updates scorer spec §4.3)

```text
black_three_meld = match black_threes_melded {
    3 => rules.black_three_meld.three + 3 × card_values.black_three,
    4 => rules.black_three_meld.four  + 4 × card_values.black_three,
    _ => 0,
}
total += black_three_meld
```

`RoundScore` gains `black_three_meld: Points` for the breakdown. The cards' own value is counted
here, so the player must not also include them in "other cards on the table". The score screen
says so next to the control.

### 3.4 Validation (updates scorer spec §4.4)

New `ValidationIssue`s on `Field::BlackThrees` (new `Field` variant):

- `black_threes_melded` is not 0, 3 or 4 → "black 3s are melded in threes or fours"
- non-zero and the team didn't go out → "only the team that goes out can meld black 3s"
- 3 or 4 and the rules don't allow that count (its bonus is 0) → "these rules don't allow
  melding 3 black 3s" (or 4).

These block saving a round, like other round issues. A saved game that fails them still loads
(scorer spec §9: saved data is never rejected for newer checks).

### 3.5 UI

- Score Round: unless `black_three_meld.is_off()`, each team column shows "Black 3s melded
  going out" with a choice of None plus each allowed count (segmented buttons), with the bonus in
  the label, e.g. "3 (+100) · 4 (+200)", and the hint "Their card points are included; don't count
  them in other cards." Issues on `Field::BlackThrees` show under it and are left out of the
  column's general issue list (like book issues today).
- Round summary and scoreboard breakdowns show the black-3 line when non-zero.
- Rule editor: "Black 3 meld bonus" with two number fields, "3 black 3s" and "4 black 3s", in
  the bonuses section, with the hint "0 and 0 turns the meld off."

## 4. Going down first is always recorded

- Score Round always shows the "Went down first" checkbox. The bonus appears in the label only
  when it isn't 0: "Went down first (+100)" or just "Went down first".
- Scoring and validation are unchanged (at most one team per round).

## 5. Editing the built-in rule sets (updates scorer spec §3, §8.8, §9)

### 5.1 Storage

- An edited built-in is saved as `presets/<builtin id>.json` (`builtin-hf.json`,
  `builtin-hkf.json`) with the same envelope as custom presets. That file is the built-in's
  **override**.
- `RuleSet.builtin` stays `true` for built-ins, edited or not.
- `Store::list_presets`: built-ins first, in their fixed order, each taken from its override file
  when one exists and is readable, else from code; then custom presets by name. Override files
  are never listed as custom presets. `Listing` gains `edited: Vec<PresetId>`: the built-ins whose
  override was used (an override identical to the default still counts as edited; Reset removes
  it).
- `Store::load_preset(builtin id)`: the override with its revision; the code default with an
  absent revision when there's no override; an unreadable override is quarantined and the default
  returned (absent revision); an override from a newer app version returns `UnsupportedSchema`
  (the editor shows its error and doesn't offer saving, so the newer file is never overwritten).
  It no longer returns `BuiltinReadOnly`.
- `Store::save_preset` / `save_preset_overwrite`: a preset whose id is a built-in id is saved as
  that built-in's override only if `builtin == true` and its name equals the code default's name;
  `builtin == true` with any other id, or a changed name, returns `BuiltinReadOnly`. Revision checks
  as for custom presets.
- New `Store::reset_builtin_preset(id)`: deletes the override file if present (no file is not an
  error). For an id that isn't a built-in it returns the new `StoreError::NotBuiltin`.
  An override from a newer app version is refused (`UnsupportedSchema`) and left in place.
- `Store::delete_preset(builtin id)` still refuses (`BuiltinReadOnly`).
- An unreadable override is quarantined, as for any preset, and the code default is used.
- An override from a newer app version is left in place and reported in `newer`, and the code
  default is used.

### 5.2 UI

- Rules list: built-ins show "Edit" (was only "Duplicate") and keep "Duplicate". An edited
  built-in shows the tag "Built in · edited". No Delete.
- Rule editor for a built-in: the name field is read-only, there's no Delete, and there's a
  "Reset to default" button (only when an override exists). It asks first ("Reset Hand & Foot to
  the app's rules? Your changes to it are lost.") and then reloads the editor with the defaults.
- New Game offers the edited version. Games already started keep their own rules snapshot.
- Stats group by rule-set name, and built-in names can't change, so edits don't split stats.

## 6. Stats (updates scorer spec §6)

### 6.1 What's counted

Finished games only. "Game type" is the rule set's name.

Per player (team results credited to every player on the team, as today) and per team:

- games, wins (rank 1, ties count), win rate
- total points (sum of the team's final totals)
- average points per game, average points per round
- went out, went down first (counts of rounds)
- books by type: for each book type, the number of valid books of that type, using the book's
  scored type (`BookValue`'s book type), so a 5s book counts as 5s

"Books per game" is dropped.

### 6.2 Teams

A team is identified by its **set of player ids** (sorted), whatever the team was named in a
game. Its label is the players' current roster names, sorted and joined with " & " (unknown ids
show "Unknown player"). Teams of one are included.

### 6.3 Core and app

- `hkf-core/src/stats.rs`:
  - `PlayerStats` gains `total_points`, `avg_game_points`, `avg_round_points` (renamed from
    `avg_round_score`), `books_by_type: BTreeMap<BookTypeId, u32>`; `books_per_game` is removed;
    `books` stays (total of all types).
  - New `TeamStats` with `players: Vec<PlayerId>` (sorted) and the same counters.
  - `compute_stats(games, preset_name)` returns both:
    `Stats { players: Vec<PlayerStats>, teams: Vec<TeamStats> }`.
- `hkf-app/src/stats.rs`:
  - `StatsRow` (players) and `TeamRow` (teams), formatted like today (points with separators,
    one-decimal averages, percentages).
  - `book_columns(games, preset_name) -> Vec<(BookTypeId, String)>`: every book type that appears
    in the finished games of that type, in the order of the most recently finished game's rules
    snapshot, then any others in the order first seen (newest games first), labelled from the
    newest snapshot that has them; empty for "All games".
  - Rows sorted by most wins, then win rate, then name (players) or label (teams).

### 6.4 UI (Players & Stats)

- A game-type selector: every rule-set name with finished games, plus "All games". Defaults to
  the most-played type (a change: today it defaults to "All games" and lives in the screen); the
  choice is kept in app state for the session.
- Rows keep today's `archived` marker for archived players.
- Player table columns: Player, Games, Wins, Win rate, Total, Avg game, Avg round, Went out,
  Down first, then one column per book type (or one "Books" column under "All games").
- Team table below it, titled "Teams", with the same columns and "Team" first.
- Both tables scroll sideways when narrow.

## 7. Compatibility

- Saved games, presets and `.hkf` files from before this change load unchanged
  (`#[serde(default)]` on the new fields); schema version stays 1.
- A game file written by this version and read by an older one: older versions ignore unknown
  fields (serde default), so the black-3 points would be missing from its scores there. Accepted.
- An older app version would list an override file (`presets/builtin-hf.json`) as a second
  custom "Hand & Foot". Accepted.

## 8. Testing

### 8.1 Existing tests this changes

- Code that builds `RoundEntry` or `RoundScore` without `..` gains the new fields (e.g.
  `crates/hkf-core/tests/properties.rs` `entry()`; its strategy should also generate
  `black_threes_melded` from {0, 3, 4}).
- Hand & Foot now requires a Clean and a Dirty book to go out, so tests where a Hand & Foot team
  goes out without both must change: give that team the books, or use a test rule set with no
  required books. Known: `tests/golden.rs` `hand_and_foot_full_game` (rework its hand-checked
  totals), `hkf-core` `stats.rs` `games()`, `validate.rs` `valid_round_has_no_issues`,
  `scoring.rs` `going_down_first_bonus_depends_on_rules` (H&F now gives 100), `hkf-app`
  `stats.rs` tests, and `apps/dioxus/src/snapshots.rs`. Search for `hand_and_foot()` with
  `went_out: true` to find the rest.
- `format_v1.rs` must pass unchanged (§3.2).

### 8.2 New tests

- **Core:**
  - scoring: black-3 meld adds bonus plus card values for 3 and 4; 0 adds nothing.
  - validation: the three black-3 issues; going out still enforced with Hand & Foot's new
    required books.
  - serde: a game and a preset without the new fields load with 0 / 0.
  - presets: the new Hand & Foot defaults; both rule sets valid.
  - store: built-in override save / load / list / reset; list never shows an override as custom;
    name or id change of a built-in refused; delete refused; corrupt override quarantined and
    default used.
  - stats: books by type; same players under different team names are one team; per-game and
    per-round averages; unfinished games ignored.
- **App:** book columns follow the rule set's order; "All games" has one Books column; team labels
  sorted.
- **Dioxus (SSR):** score round always shows "Went down first", with "(+100)" only when non-zero;
  black-3 control appears only when allowed; rule editor for a built-in has a read-only name and
  "Reset to default"; Players & Stats shows both tables with book-type columns.
- **Smoke test** additions: edit Hand & Foot, start a game, reset; score a round with a black-3
  meld; stats tables per game type.
