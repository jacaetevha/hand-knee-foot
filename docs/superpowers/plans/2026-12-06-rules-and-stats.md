# Rules and Stats Changes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** New Hand & Foot defaults (going down first 100, making book Clean + Dirty), a black-3 meld bonus when going out, an always-shown "Went down first", editable and resettable built-in rule sets, and per-game-type stats for players and teams (totals, averages, books by type).

**Architecture:** All rules, scoring, validation, storage and stats live in `hkf-core` (`rules.rs`, `scoring.rs`, `validate.rs`, `presets.rs`, `store.rs`, `stats.rs`). `hkf-app/src/stats.rs` turns the core's stats into formatted rows and book-type columns. The Dioxus app only renders: Score Round (black-3 control, went-down-first label), round summary and scoreboard (black-3 line), the rule editor and rules list (built-in editing, reset, meld fields), and Players & Stats (game-type choice kept in `AppState`, player and team tables).

**Tech Stack:** Rust 2024 (MSRV 1.89), Dioxus 0.7.10 desktop + `dioxus-ssr` 0.7.10 for tests, serde / serde_json, proptest, chrono. No new crates.

**Spec:** `docs/superpowers/specs/2026-12-06-rules-and-stats-design.md`.

---

## Before you start

- Branch: `rules-and-stats` (already checked out). Don't switch or create branches.
- **No new crates and no new features on existing crates.** If something seems to need one, stop and ask.
- Stage files **by explicit path** as each Commit step shows. Never `git add -A` or `git add .`. Never stage `summary.md` (an untracked file in the repo root that isn't part of this work).
- After each task: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the tests named in the task. Run `cargo fmt --all` if the check fails (rsx! blocks aren't formatted by rustfmt: indent them by hand like the surrounding code).
- If clippy reports that an `hkf-core` or `hkf-app` item you just added is missing (or an old one still exists), the build cache is stale: `touch crates/hkf-core/src/lib.rs crates/hkf-app/src/lib.rs` and run it again.
- Commit messages: Conventional Commits, exactly as given, with no AI attribution lines. Don't bypass hooks (`--no-verify`).
- Every task leaves the whole workspace building with all tests green. `cargo test --workspace` before each commit is the safe habit.

## Things that will surprise you

- **Hooks run before any early return** in a component (Dioxus rule). New `use_signal`s in `RuleEditor` go next to the existing ones, above the `match loaded { … Err(message) => return … }`.
- **Render tests go through a `VirtualDom`**: `crate::testing::render` (one component) or `render_route` (the whole app at a URL over a temp store), never `dioxus_ssr::render_element`. `render_route` turns `&amp;`/`&#38;` back into `&` and `&#39;` into `'`, so assertions can say `">Ann & Bo<"` and `"don't"`.
- **SSR writes true boolean attributes and drops false ones**: `readonly: true` renders ` readonly=true`, `readonly: false` renders nothing (same as `disabled`), so tests check `contains("readonly")`. `select { value: … }` does **not** select an option in SSR: put `selected:` on each `option`.
- **Don't hold a signal borrow across a write.** `match &*sig.peek() { … sig.set(…) }` panics at runtime (already borrowed). Take what you need into a `let` first (`let id = draft.peek().id.clone();`), then write.
- **Closures that call `.set()`/`.write()` on a captured signal need the outer binding to be `let mut`**, even though `Signal` is `Copy` (each `move` closure gets its own copy, but Rust still checks the original binding's mutability).
- **Keys only compare between list siblings** (children of a `for`). A `key` on a component's root node does nothing; see `Scoreboard` in `screens/scoreboard.rs`.
- **`format_v1.rs` must pass unchanged.** Both new fields use `#[serde(default, skip_serializing_if = …)]`, so a file without them re-saves byte-for-byte equal JSON. If `format_v1` fails, a field is being written when it is 0/off: fix the serde attribute, never the fixture.
- **Hand & Foot now requires a Clean and a Dirty book to go out** (Task 3). Any test that ticks `went_out` for a Hand & Foot team with fewer books now gets "can't go out yet; needs: …". Task 3 lists every one found; if a test still fails with that message, give the team both books or clear `rules.required_books` (keeping the name "Hand & Foot" when stats filter by it).
- **`Listing<T>` is generic**: `list_games` returns one too. Its new `edited` field is always empty for games.
- **`PlayerStats::total_round_points` becomes `total_points`.** The spec says `PlayerStats` "gains `total_points`"; the old field was already the sum of the team's round scores, which is the sum of its final totals, so it is renamed rather than duplicated.
- **Nothing itemises a round score today** outside Score Round (round summary cards and the scoreboard grid show totals only). The spec's "breakdowns show the black-3 line" is done as a "Black 3s +115" line on the round summary card, a tooltip on the scoreboard grid cell, and a line in the Score Round column.
- **Task 4 touches the Dioxus rule editor** even though it's a core task: once `Store::load_preset` stops refusing built-ins, the editor's `built_in_rules_cannot_be_edited` test would fail, so Task 4 updates it (Task 8 does the real editor work).
- **The stats `StatsRow` change breaks `players.rs`**, so Task 6 does the `hkf-app` rows and the Players & Stats screen together. Task 5 (core stats) makes a three-line change in `hkf-app/src/stats.rs` just to keep it compiling.
- **`snapshots.rs` is `#[ignore]`d** (a visual-review tool) but still compiles and runs on demand; Task 3 fixes its finished game, which (a) went out without a Dirty book and (b) used 21 Jacks with 5 decks.

## File structure

| File | Responsibility |
|------|----------------|
| `crates/hkf-core/src/rules.rs` (modify) | `BlackThreeMeld`, `RuleSet::black_three_meld` |
| `crates/hkf-core/src/scoring.rs` (modify) | `RoundEntry::black_threes_melded`, `RoundScore::black_three_meld` |
| `crates/hkf-core/src/error.rs` (modify) | `Field::BlackThrees`, `StoreError::NotBuiltin`, new `BuiltinReadOnly` text |
| `crates/hkf-core/src/validate.rs` (modify) | Black-3 issues |
| `crates/hkf-core/src/presets.rs` (modify) | New defaults and notes |
| `crates/hkf-core/src/store.rs` (modify) | Built-in overrides: list, load, save, reset |
| `crates/hkf-core/src/stats.rs` (rewrite) | `PlayerStats`, `TeamStats`, `Stats` |
| `crates/hkf-core/src/game.rs` (modify, tests) | Old-game load test; one test's rules |
| `crates/hkf-core/tests/golden.rs`, `properties.rs` (modify) | New defaults, black-3 meld |
| `crates/hkf-app/src/format.rs` (modify) | `one_decimal` |
| `crates/hkf-app/src/stats.rs` (rewrite) | `StatsCells`, `StatsRow`, `TeamRow`, `stats_tables`, `book_columns`, `most_played` |
| `crates/hkf-app/src/rules_form.rs` (modify, test) | H&F summary now says "making book" |
| `apps/dioxus/src/state.rs` (modify) | `AppState::stats_rules` |
| `apps/dioxus/src/model/round_draft.rs` (modify) | `set_black_threes`, choice and label helpers |
| `apps/dioxus/src/model/rules_form.rs` (modify, test) | Test starts with no required books |
| `apps/dioxus/src/screens/score_round.rs` (modify) | Black-3 control, went-down-first label |
| `apps/dioxus/src/screens/round_summary.rs`, `scoreboard.rs` (modify) | Black-3 line / tooltip |
| `apps/dioxus/src/screens/mod.rs` (modify) | `list_presets_with_edits` |
| `apps/dioxus/src/screens/rules.rs` (rewrite) | Edit for every set, "Built in · edited" |
| `apps/dioxus/src/screens/rule_editor.rs` (modify) | Built-in editing, reset, meld fields |
| `apps/dioxus/src/screens/players.rs` (modify) | Game-type choice, player and team tables |
| `apps/dioxus/src/routes.rs` (modify) | Doc comment |
| `apps/dioxus/src/snapshots.rs` (modify) | Valid finished game |
| `docs/smoke-test.md` (modify) | Items 15, 16 updated; 23–25 added |

No CSS changes: the black-3 control reuses `.chips` / `.chip` / `button.selected`, and the tables reuse `table.stats` inside `.table-scroll`. The README doesn't describe rules or stats, so it stays as is.

---

### Task 1: Black-3 meld in the rules, the round entry and scoring

**Files:**
- Modify: `crates/hkf-core/src/rules.rs`
- Modify: `crates/hkf-core/src/scoring.rs`
- Modify: `crates/hkf-core/src/game.rs` (tests only)
- Modify: `crates/hkf-core/tests/properties.rs`

- [ ] **Step 1: Write the failing tests.** Add to the `tests` module in `crates/hkf-core/src/rules.rs`:

```rust
    #[test]
    fn black_three_meld_allows_each_count_that_has_a_bonus() {
        let meld = BlackThreeMeld {
            three: 100,
            four: 0,
        };
        assert!(meld.allows(3));
        assert!(!meld.allows(4));
        assert!(!meld.allows(2));
        assert!(!meld.is_off());
        assert!(BlackThreeMeld::default().is_off());
        // Negative bonuses are allowed, like other bonuses in custom rules.
        assert!(
            BlackThreeMeld {
                three: -50,
                four: 0
            }
            .allows(3)
        );
    }

    #[test]
    fn rules_without_a_black_three_meld_save_and_load_without_it() {
        let mut rules = hand_knee_and_foot();
        rules.black_three_meld = BlackThreeMeld::default();
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("black_three_meld").is_none(), "{json}");
        let back: RuleSet = serde_json::from_value(json).unwrap();
        assert_eq!(back, rules);

        rules.black_three_meld = BlackThreeMeld {
            three: 100,
            four: 200,
        };
        let json = serde_json::to_value(&rules).unwrap();
        assert_eq!(json["black_three_meld"]["four"], 200);
    }

    #[test]
    fn a_preset_saved_before_black_threes_loads_with_the_meld_off() {
        let text = include_str!("../tests/fixtures/v1/preset.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let rules: RuleSet = serde_json::from_value(file["data"].clone()).unwrap();
        assert!(rules.black_three_meld.is_off());
    }
```

Add to the `tests` module in `crates/hkf-core/src/scoring.rs` (after `going_down_first_bonus_depends_on_rules`):

```rust
    #[test]
    fn black_three_meld_adds_its_bonus_and_the_cards() {
        use crate::rules::BlackThreeMeld;

        let mut rules = hand_and_foot();
        rules.black_three_meld = BlackThreeMeld {
            three: 100,
            four: 200,
        };
        let entry = |n| RoundEntry {
            black_threes_melded: n,
            ..RoundEntry::empty(TeamId::new())
        };
        let three = score_entry(&rules, &entry(3));
        assert_eq!(three.black_three_meld, 115); // 100 + 3 × 5
        assert_eq!(three.total, 115);
        assert_eq!(score_entry(&rules, &entry(4)).black_three_meld, 220); // 200 + 4 × 5
        let none = score_entry(&rules, &entry(0));
        assert_eq!((none.black_three_meld, none.total), (0, 0));
    }

    #[test]
    fn black_threes_melded_is_left_out_of_json_when_zero() {
        let entry = RoundEntry::empty(TeamId::new());
        let json = serde_json::to_value(&entry).unwrap();
        assert!(json.get("black_threes_melded").is_none(), "{json}");
        let back: RoundEntry = serde_json::from_value(json).unwrap();
        assert_eq!(back.black_threes_melded, 0);
        let melded = RoundEntry {
            black_threes_melded: 4,
            ..entry
        };
        assert_eq!(
            serde_json::to_value(&melded).unwrap()["black_threes_melded"],
            4
        );
    }
```

Add to the `tests` module in `crates/hkf-core/src/game.rs`:

```rust
    #[test]
    fn a_game_saved_before_black_threes_loads_with_them_off() {
        let text = include_str!("../tests/fixtures/v1/game.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let game: Game = serde_json::from_value(file["data"].clone()).unwrap();
        assert!(game.rules.black_three_meld.is_off());
        assert!(!game.rounds.is_empty());
        assert!(
            game.rounds
                .iter()
                .flat_map(|r| &r.entries)
                .all(|e| e.black_threes_melded == 0)
        );
    }
```

- [ ] **Step 2: Run them to see them fail.**

Run: `cargo test -p hkf-core --lib`
Expected: compile errors: `cannot find struct BlackThreeMeld`, `no field black_threes_melded`, `no field black_three_meld`.

- [ ] **Step 3: Add `BlackThreeMeld` to the rules.** In `crates/hkf-core/src/rules.rs`, add after the `RequiredBook` struct:

```rust
/// Bonus for melding black 3s when going out, three or four at a time.
/// A count whose bonus is 0 isn't allowed; both 0 means no black-3 meld at
/// all (the UI hides it). Negative values are allowed, like other bonuses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackThreeMeld {
    pub three: i32,
    pub four: i32,
}

impl BlackThreeMeld {
    /// Neither count is allowed.
    pub fn is_off(&self) -> bool {
        self.three == 0 && self.four == 0
    }

    /// May `count` black 3s be melded? Only 3 or 4, and only with a bonus.
    pub fn allows(&self, count: u8) -> bool {
        self.bonus(count) != 0
    }

    /// The bonus for melding `count` black 3s (0 for any other count).
    pub fn bonus(&self, count: u8) -> i32 {
        match count {
            3 => self.three,
            4 => self.four,
            _ => 0,
        }
    }
}
```

In `RuleSet`, add after `pub going_down_first_bonus: i32,`:

```rust
    /// Black-3 meld bonuses. Absent in files saved before it existed (both
    /// 0, so their scores don't change), and left out again when both are 0.
    #[serde(default, skip_serializing_if = "BlackThreeMeld::is_off")]
    pub black_three_meld: BlackThreeMeld,
```

In `crates/hkf-core/src/presets.rs`, add `BlackThreeMeld` to the `use crate::rules::{…}` list and `black_three_meld: BlackThreeMeld::default(),` after `going_down_first_bonus: …,` in **both** `hand_and_foot()` and `hand_knee_and_foot()` (Task 3 sets the real values).

- [ ] **Step 4: Add the field to the round entry and the score.** In `crates/hkf-core/src/scoring.rs`:

In `RoundEntry`, after `pub went_out: bool,`:

```rust
    /// Black 3s melded when going out: 0, 3 or 4. Absent in older files.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub black_threes_melded: u8,
```

Add below the `RoundEntry` struct (before `impl RoundEntry`):

```rust
fn is_zero(n: &u8) -> bool {
    *n == 0
}
```

In `RoundEntry::empty`, after `went_out: false,`: `black_threes_melded: 0,`.

In `RoundScore`, after `pub going_out_bonus: Points,`:

```rust
    /// The black-3 meld bonus plus the melded cards' own value.
    pub black_three_meld: Points,
```

In `score_entry`, after the `going_out_bonus` binding:

```rust
    // The cards' own value is counted here, so the players must not also
    // count them in "other cards on the table".
    let black_three_meld = match entry.black_threes_melded {
        count @ (3 | 4) => Points::from(rules.black_three_meld.bonus(count)).saturating_add(pts(
            u32::from(count),
            rules.card_values.black_three,
        )),
        _ => 0,
    };
```

Add `black_three_meld,` to the `total` array (after `going_out_bonus,`) and to the `RoundScore { … }` literal (after `going_out_bonus,`).

- [ ] **Step 5: Generate the new fields in the property tests.** In `crates/hkf-core/tests/properties.rs`:

Change the import to `use hkf_core::rules::{BlackThreeMeld, BookKind, RuleSet};`.

Replace `mutated_rules` with:

```rust
/// A preset with its numbers and book sizes varied; only valid rule sets.
fn mutated_rules() -> impl Strategy<Value = RuleSet> {
    let points = || -1000i32..=1000;
    let sizes = (3u8..=12).prop_flat_map(|size| (Just(size), 0..size));
    let values = (points(), points(), points(), points(), points(), points());
    let books = (
        prop::collection::vec(points(), 5),
        prop::collection::vec(any::<bool>(), 5),
    );
    let meld = (prop_oneof![Just(0), points()], prop_oneof![Just(0), points()]);
    (preset(), sizes, values, books, meld)
        .prop_map(
            |(mut rules, (book_size, max_wilds), v, (book_points, allow_wilds), (three, four))| {
                rules.book_size = book_size;
                rules.max_wilds_in_dirty = max_wilds;
                rules.card_values = CardValues {
                    joker: v.0,
                    two: v.1,
                    ace: v.2,
                    eight_to_king: v.3,
                    four_to_seven: v.4,
                    black_three: v.5,
                };
                for (i, book_type) in rules.book_types.iter_mut().enumerate() {
                    book_type.points = book_points[i % book_points.len()];
                    if book_type.kind == BookKind::Special {
                        book_type.allow_wilds = allow_wilds[i % allow_wilds.len()];
                    }
                }
                rules.black_three_meld = BlackThreeMeld { three, four };
                rules
            },
        )
        .prop_filter("rule set must validate", |rules| rules.validate().is_ok())
}
```

Replace `entry` with:

```rust
fn entry() -> impl Strategy<Value = RoundEntry> {
    (
        prop_oneof![Just(A), Just(B)],
        prop::collection::vec(book(), 0..8),
        any::<u8>(),
        any::<u8>(),
        any::<u32>(),
        any::<u32>(),
        any::<bool>(),
        any::<bool>(),
        prop::sample::select(vec![0u8, 3, 4]),
    )
        .prop_map(
            |(team, books, laid, caught, other, held, first, out, black_threes)| RoundEntry {
                team,
                books,
                red_threes_laid: laid,
                red_threes_caught: caught,
                other_table_points: other,
                held_points: held,
                went_down_first: first,
                went_out: out,
                black_threes_melded: black_threes,
            },
        )
}
```

- [ ] **Step 6: Run the tests.**

Run: `cargo test -p hkf-core`
Expected: all PASS, including the 6 new tests and `format_v1`'s 4 round-trip tests (unchanged file: `git diff --stat crates/hkf-core/tests/format_v1.rs crates/hkf-core/tests/fixtures` prints nothing).

Run: `cargo test --workspace`
Expected: all PASS (the app crates only build `RoundEntry` with `..RoundEntry::empty(…)`).

- [ ] **Step 7: Commit.**

```bash
git add crates/hkf-core/src/rules.rs crates/hkf-core/src/presets.rs crates/hkf-core/src/scoring.rs crates/hkf-core/src/game.rs crates/hkf-core/tests/properties.rs
git commit -m "feat(core): black-3 meld in rules, round entries and scoring"
```

---

### Task 2: Validate black-3 melds

**Files:**
- Modify: `crates/hkf-core/src/error.rs`
- Modify: `crates/hkf-core/src/validate.rs`

- [ ] **Step 1: Write the failing test.** Add to the `tests` module in `crates/hkf-core/src/validate.rs`:

```rust
    #[test]
    fn black_three_melds_are_three_or_four_by_the_team_going_out_as_the_rules_allow() {
        use crate::rules::BlackThreeMeld;

        let (a, b) = teams();
        let rules = {
            let mut rules = hand_and_foot();
            rules.required_books.clear(); // going out alone is fine here
            rules.black_three_meld = BlackThreeMeld {
                three: 100,
                four: 0,
            };
            rules
        };
        let check = |rules: &RuleSet, melded: u8, went_out: bool| -> Vec<String> {
            let entry = RoundEntry {
                black_threes_melded: melded,
                went_out,
                ..RoundEntry::empty(a)
            };
            validate_round(rules, &[a, b], &[entry, RoundEntry::empty(b)], 5)
                .into_iter()
                .map(|i| {
                    assert_eq!((i.team, i.field.clone()), (Some(a), Field::BlackThrees));
                    i.message
                })
                .collect()
        };
        assert!(check(&rules, 3, true).is_empty());
        assert!(check(&rules, 0, false).is_empty());
        assert_eq!(
            check(&rules, 2, true),
            ["Black 3s are melded in threes or fours."]
        );
        assert_eq!(
            check(&rules, 4, true),
            ["These rules don't allow melding 4 black 3s."]
        );
        assert_eq!(
            check(&rules, 3, false),
            ["Only the team that goes out can meld black 3s."]
        );
        assert_eq!(
            check(&rules, 5, false),
            [
                "Black 3s are melded in threes or fours.",
                "Only the team that goes out can meld black 3s."
            ]
        );
        let off = RuleSet {
            black_three_meld: BlackThreeMeld::default(),
            ..rules.clone()
        };
        assert_eq!(
            check(&off, 3, true),
            ["These rules don't allow melding 3 black 3s."]
        );
    }
```

- [ ] **Step 2: Run it to see it fail.**

Run: `cargo test -p hkf-core --lib black_three_melds`
Expected: compile error, `no variant named BlackThrees found for enum Field`.

- [ ] **Step 3: Add the field.** In `crates/hkf-core/src/error.rs`, in `enum Field`, after `WentDownFirst,`:

```rust
    /// The black 3s melded going out.
    BlackThrees,
```

- [ ] **Step 4: Report the issues.** In `crates/hkf-core/src/validate.rs`, add after `missing_required_books`:

```rust
/// Black 3s are melded only when going out, three or four at a time, and
/// only in a count the rules give a bonus (spec 2026-12-06 §3.4).
fn black_three_issues(rules: &RuleSet, entry: &RoundEntry) -> Vec<ValidationIssue> {
    let count = entry.black_threes_melded;
    let mut issues = Vec::new();
    if count == 0 {
        return issues;
    }
    let team = Some(entry.team);
    if count != 3 && count != 4 {
        issues.push(issue(
            team,
            Field::BlackThrees,
            "Black 3s are melded in threes or fours.",
        ));
    } else if !rules.black_three_meld.allows(count) {
        issues.push(issue(
            team,
            Field::BlackThrees,
            format!("These rules don't allow melding {count} black 3s."),
        ));
    }
    if !entry.went_out {
        issues.push(issue(
            team,
            Field::BlackThrees,
            "Only the team that goes out can meld black 3s.",
        ));
    }
    issues
}
```

In `validate_round`, inside `for entry in entries { … }` (the loop that checks books and going out), add at the end of the loop body, after the `if entry.went_out { … }` block:

```rust
        issues.extend(black_three_issues(rules, entry));
```

- [ ] **Step 5: Run the tests.**

Run: `cargo test -p hkf-core`
Expected: all PASS.

- [ ] **Step 6: Commit.**

```bash
git add crates/hkf-core/src/error.rs crates/hkf-core/src/validate.rs
git commit -m "feat(core): validate black-3 melds"
```

---

### Task 3: New defaults, and the tests they change

**Files:**
- Modify: `crates/hkf-core/src/presets.rs`
- Modify: `crates/hkf-core/src/scoring.rs`, `validate.rs`, `game.rs`, `stats.rs` (tests only)
- Modify: `crates/hkf-core/tests/golden.rs`
- Modify: `crates/hkf-app/src/stats.rs`, `crates/hkf-app/src/rules_form.rs` (tests only)
- Modify: `apps/dioxus/src/model/rules_form.rs` (test only)
- Modify: `apps/dioxus/src/snapshots.rs`

- [ ] **Step 1: Write the failing preset tests.** Append to `crates/hkf-core/src/presets.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const MELD: BlackThreeMeld = BlackThreeMeld {
        three: 100,
        four: 200,
    };

    #[test]
    fn hand_and_foot_defaults() {
        let hf = hand_and_foot();
        assert_eq!(hf.going_down_first_bonus, 100);
        let required: Vec<(&str, u8)> = hf
            .required_books
            .iter()
            .map(|r| (r.book_type.as_str(), r.count))
            .collect();
        assert_eq!(required, [("clean", 1), ("dirty", 1)]);
        assert_eq!(hf.black_three_meld, MELD);
        assert_eq!(
            hf.notes,
            "Making book: one clean and one dirty book are required before going out. Dirty \
             books may contain at most 3 wild cards. Black 3s can only be melded when going \
             out, three or four at a time."
        );
    }

    #[test]
    fn hand_knee_and_foot_gains_the_black_three_meld() {
        let hkf = hand_knee_and_foot();
        assert_eq!(hkf.black_three_meld, MELD);
        assert_eq!(hkf.going_down_first_bonus, 100);
        assert!(
            hkf.notes.ends_with(
                "Dirty books may contain at most 3 wild cards. Black 3s can only be melded \
                 when going out, three or four at a time."
            ),
            "{}",
            hkf.notes
        );
    }

    #[test]
    fn built_ins_are_valid() {
        for rules in builtin_presets() {
            rules.validate().unwrap();
        }
    }
}
```

Add to the `tests` module in `crates/hkf-core/src/validate.rs`:

```rust
    #[test]
    fn hand_and_foot_needs_a_clean_and_a_dirty_book_to_go_out() {
        let hf = hand_and_foot();
        let (a, b) = teams();
        let out = |books| RoundEntry {
            books,
            went_out: true,
            ..RoundEntry::empty(a)
        };
        let issues = validate_round(
            &hf,
            &[a, b],
            &[out(vec![BookEntry::clean(Rank::Eight)]), RoundEntry::empty(b)],
            5,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].field, Field::WentOut);
        assert!(
            issues[0].message.contains("needs: Dirty book"),
            "{}",
            issues[0].message
        );
        let both = vec![
            BookEntry::clean(Rank::Eight),
            BookEntry::dirty(Rank::King, 2, 0),
        ];
        assert!(validate_round(&hf, &[a, b], &[out(both), RoundEntry::empty(b)], 5).is_empty());
    }
```

- [ ] **Step 2: Run them to see them fail.**

Run: `cargo test -p hkf-core --lib -- presets hand_and_foot_needs`
Expected: `hand_and_foot_defaults`, `hand_knee_and_foot_gains_the_black_three_meld` and `hand_and_foot_needs_a_clean_and_a_dirty_book_to_go_out` FAIL (old defaults); `built_ins_are_valid` passes.

- [ ] **Step 3: Set the new defaults.** In `crates/hkf-core/src/presets.rs`:

Add above `pub fn hand_and_foot()`:

```rust
/// Both built-ins: +100 for three black 3s, +200 for four.
const BLACK_THREE_MELD: BlackThreeMeld = BlackThreeMeld {
    three: 100,
    four: 200,
};

/// One of each listed book type is needed before going out.
fn one_each(ids: &[&str]) -> Vec<RequiredBook> {
    ids.iter()
        .map(|id| RequiredBook {
            book_type: BookTypeId::new(*id),
            count: 1,
        })
        .collect()
}
```

In `hand_and_foot()`, replace the lines from `required_books: vec![],` to the end of `notes` with:

```rust
        required_books: one_each(&["clean", "dirty"]),
        going_out_bonus: 100,
        going_down_first_bonus: 100,
        black_three_meld: BLACK_THREE_MELD,
        notes: "Making book: one clean and one dirty book are required before going out. Dirty \
                books may contain at most 3 wild cards. Black 3s can only be melded when going \
                out, three or four at a time."
            .to_string(),
```

In `hand_knee_and_foot()`, delete the `let required = …collect();` statement at the top, and replace the lines from `required_books: required,` to the end of `notes` with:

```rust
        required_books: one_each(&["clean", "dirty", "wild", "fives", "sevens"]),
        going_out_bonus: 100,
        going_down_first_bonus: 100,
        black_three_meld: BLACK_THREE_MELD,
        notes: "Making book: one clean, one dirty, one wild-card, one 5s and one 7s book are \
                required before going out. Dirty books may contain at most 3 wild cards. Black \
                3s can only be melded when going out, three or four at a time."
            .to_string(),
```

- [ ] **Step 4: Update the core unit tests the new defaults break.**

`crates/hkf-core/src/scoring.rs`, test `going_down_first_bonus_depends_on_rules`: replace its two `assert_eq!` lines with:

```rust
        assert_eq!(score_entry(&hand_and_foot(), &entry).total, 100);
        assert_eq!(score_entry(&hand_knee_and_foot(), &entry).total, 100);
        let mut no_bonus = hand_and_foot();
        no_bonus.going_down_first_bonus = 0;
        assert_eq!(score_entry(&no_bonus, &entry).total, 0);
```

`crates/hkf-core/src/validate.rs`:

In `valid_round_has_no_issues`, replace

```rust
            RoundEntry {
                went_out: true,
                ..RoundEntry::empty(a)
            },
```

with

```rust
            RoundEntry {
                books: vec![
                    BookEntry::clean(Rank::Eight),
                    BookEntry::dirty(Rank::King, 2, 0),
                ],
                went_out: true,
                ..RoundEntry::empty(a)
            },
```

In `only_one_team_goes_out_and_one_goes_down_first`, replace

```rust
        let issues = validate_round(&hand_and_foot(), &[a, b], &[entry(a), entry(b)], 5);
```

with

```rust
        // No making book, so the only problems are the doubled flags.
        let mut rules = hand_and_foot();
        rules.required_books.clear();
        let issues = validate_round(&rules, &[a, b], &[entry(a), entry(b)], 5);
```

In `missing_counts_are_pluralized`, replace `rules.required_books.push(crate::rules::RequiredBook {` with `rules.required_books = vec![crate::rules::RequiredBook {`, and the `});` that closes it with `}];`.

`crates/hkf-core/src/game.rs`, test `invalid_round_is_rejected_and_not_recorded`: replace

```rust
    fn invalid_round_is_rejected_and_not_recorded() {
        let mut game = Game::new(hand_and_foot(), two_teams(), now()).unwrap();
```

with

```rust
    fn invalid_round_is_rejected_and_not_recorded() {
        // No making book, so the only problem is that both teams went out.
        let mut rules = hand_and_foot();
        rules.required_books.clear();
        let mut game = Game::new(rules, two_teams(), now()).unwrap();
```

`crates/hkf-core/src/stats.rs` (Task 5 rewrites these tests; this keeps them green until then): in the `tests` module add

```rust
    /// Hand & Foot without making book, so a team can go out with no books.
    fn open_hand_and_foot() -> crate::rules::RuleSet {
        let mut rules = hand_and_foot();
        rules.required_books.clear();
        rules
    }
```

and in `games()`, in the `let mut g1 = Game::new(` call, change `hand_and_foot(),` to `open_hand_and_foot(),`.

- [ ] **Step 5: Rework the Hand & Foot golden game.** In `crates/hkf-core/tests/golden.rs`, replace the whole `hand_and_foot_full_game` function with:

```rust
#[test]
fn hand_and_foot_full_game() {
    let (mut game, a, b) = start(hand_and_foot());

    // R1 A: 570 + 390 + 100 (red 3) + 85 + 100 (out) = 1245
    //    B: 640 − 100 (caught) + 60 − 135 = 465
    play(
        &mut game,
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::King, 2, 0),
            ],
            red_threes_laid: 1,
            other_table_points: 85,
            went_out: true,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![BookEntry::clean(Rank::Ace)],
            red_threes_caught: 1,
            other_table_points: 60,
            held_points: 135,
            ..RoundEntry::empty(b)
        },
        (1245, 465),
    );
    // R2 A: 410 (dirty Q, 1 joker) + 40 − 210 = 240
    //    B: 535 + 380 (dirty 9, one 2: 300 + 60 + 20) + 120 + 100 (out) + 100 (first) = 1235
    play(
        &mut game,
        RoundEntry {
            books: vec![BookEntry::dirty(Rank::Queen, 0, 1)],
            other_table_points: 40,
            held_points: 210,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Four),
                BookEntry::dirty(Rank::Nine, 1, 0),
            ],
            other_table_points: 120,
            went_out: true,
            went_down_first: true,
            ..RoundEntry::empty(b)
        },
        (240, 1235),
    );
    // R3 A: 570 + 535 + 380 (dirty 5, three 2s) + 200 (2 red 3s) + 100 (out)
    //       + 115 (3 black 3s: 100 + 3 × 5) = 1900
    //    B: 420 (dirty 10, one 2 + one joker) + 95 − 320 = 195
    play(
        &mut game,
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Jack),
                BookEntry::clean(Rank::Six),
                BookEntry::dirty(Rank::Five, 3, 0),
            ],
            red_threes_laid: 2,
            went_out: true,
            black_threes_melded: 3,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![BookEntry::dirty(Rank::Ten, 1, 1)],
            other_table_points: 95,
            held_points: 320,
            ..RoundEntry::empty(b)
        },
        (1900, 195),
    );
    // R4 A: 150 − 455 = −305
    //    B: 570 + 535 + 500 (dirty A, two jokers) + 100 (red 3) + 100 (out) + 30 = 1835
    play(
        &mut game,
        RoundEntry {
            other_table_points: 150,
            held_points: 455,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::King),
                BookEntry::clean(Rank::Seven),
                BookEntry::dirty(Rank::Ace, 0, 2),
            ],
            red_threes_laid: 1,
            other_table_points: 30,
            went_out: true,
            ..RoundEntry::empty(b)
        },
        (-305, 1835),
    );

    assert!(game.is_finished());
    // A: 1245 + 240 + 1900 − 305 = 3080; B: 465 + 1235 + 195 + 1835 = 3730
    assert_eq!(game.totals(), vec![(a, 3080), (b, 3730)]);
    assert_eq!(game.winners(), vec![b]);
}
```

In `hand_knee_and_foot_full_game_with_optional_fifth_round`, replace from the `// R5 (optional)` comment to the end of the function with:

```rust
    // R5 (optional) A: 90 − 60 = 30
    //    B: 570 + 390 + 1670 (6 twos + 1 joker) + 1035 + 1035 + 100 + 100
    //       + 220 (4 black 3s: 200 + 4 × 5) = 5120
    play(
        &mut game,
        RoundEntry {
            other_table_points: 90,
            held_points: 60,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: made_book(vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::Nine, 2, 0),
                BookEntry::wild(6, 1),
            ]),
            went_out: true,
            went_down_first: true,
            black_threes_melded: 4,
            ..RoundEntry::empty(b)
        },
        (30, 5120),
    );

    assert!(game.is_finished());
    // A: 10335 + 30 = 10365; B: 5790 + 5120 = 10910
    assert_eq!(game.totals(), vec![(a, 10365), (b, 10910)]);
    assert_eq!(game.winners(), vec![b]);
}
```

- [ ] **Step 6: Update the app-crate tests the new defaults break.**

`crates/hkf-app/src/rules_form.rs`, test `summaries`: change the expected Hand & Foot summary to `"4 rounds · Hand, Foot · making book"`.

`crates/hkf-app/src/stats.rs`, test helper `finished`: change its doc comment to `/// A one-round finished game in which the first team makes a clean and a dirty book and goes out.` and replace

```rust
        entries[0].books.push(BookEntry::clean(Rank::King));
```

with

```rust
        entries[0].books = vec![
            BookEntry::clean(Rank::King),
            BookEntry::dirty(Rank::Queen, 1, 0),
        ];
```

and in `rows_rank_winners_first_and_filter_by_rules` change `assert_eq!(rows[0].books_per_game, "0.7");` to `assert_eq!(rows[0].books_per_game, "1.3");` (Ann: 2 books in each of 2 games, 0 in the third: 4 / 3).

`apps/dioxus/src/model/rules_form.rs`, test `required_books_are_added_once_per_type`: insert as the line after `let mut rules = hand_and_foot();`:

```rust
        rules.required_books.clear();
```

`apps/dioxus/src/snapshots.rs`: replace

```rust
    play_round(&store, done.id, |i| RoundEntry {
        books: vec![BookEntry::clean(Rank::Jack); 2 - i],
        went_out: i == 0,
```

with

```rust
    play_round(&store, done.id, |i| RoundEntry {
        // Going out in Hand & Foot needs a clean and a dirty book; and 5
        // decks hold only 20 Jacks, so no third Jack book.
        books: if i == 0 {
            vec![
                BookEntry::clean(Rank::Jack),
                BookEntry::dirty(Rank::Queen, 1, 0),
            ]
        } else {
            vec![BookEntry::clean(Rank::Jack)]
        },
        went_out: i == 0,
        black_threes_melded: if i == 0 { 3 } else { 0 },
```

- [ ] **Step 7: Look for any test this missed.**

Run: `rg -n "went_out: true|went_out = true|\.went_out = true" --type rust`
Expected: every Hand & Foot hit now has a clean and a dirty book, or rules with `required_books` cleared. (HKF hits already make book.)

- [ ] **Step 8: Run the tests.**

Run: `cargo test --workspace`
Expected: all PASS.

Run: `HKF_SNAPSHOT_DIR=$(mktemp -d) cargo test -p hkf-dioxus write_snapshots -- --ignored`
Expected: `1 passed`.

- [ ] **Step 9: Commit.**

```bash
git add crates/hkf-core/src/presets.rs crates/hkf-core/src/scoring.rs crates/hkf-core/src/validate.rs crates/hkf-core/src/game.rs crates/hkf-core/src/stats.rs crates/hkf-core/tests/golden.rs crates/hkf-app/src/stats.rs crates/hkf-app/src/rules_form.rs apps/dioxus/src/model/rules_form.rs apps/dioxus/src/snapshots.rs
git commit -m "feat(core): Hand & Foot needs clean and dirty books, 100 for going down first, black-3 meld bonuses"
```

---

### Task 4: Editable built-in rule sets in the store

**Files:**
- Modify: `crates/hkf-core/src/error.rs`
- Modify: `crates/hkf-core/src/store.rs`
- Modify: `apps/dioxus/src/screens/rule_editor.rs` (the `load` helper and one test)

- [ ] **Step 1: Write the failing store tests.** In the `tests` module of `crates/hkf-core/src/store.rs`:

Change `use crate::presets::{HAND_AND_FOOT_ID, hand_knee_and_foot};` to:

```rust
    use crate::presets::{HAND_AND_FOOT_ID, HAND_KNEE_AND_FOOT_ID, hand_knee_and_foot};

    fn hf() -> PresetId {
        PresetId::new(HAND_AND_FOOT_ID)
    }
```

Delete the test `builtin_presets_are_read_only` and add these instead:

```rust
    #[test]
    fn an_edited_built_in_is_saved_as_its_override_and_listed_in_its_place() {
        let (dir, store) = store();
        let loaded = store.load_preset(&hf()).unwrap();
        assert_eq!(loaded.value, hand_and_foot());
        assert!(loaded.revision.is_absent());

        let mut edited = loaded.value.clone();
        edited.going_out_bonus = 250;
        let revision = store.save_preset(&edited, &loaded.revision).unwrap();
        assert!(dir.path().join("presets/builtin-hf.json").is_file());
        let again = store.load_preset(&hf()).unwrap();
        assert_eq!(again.value, edited);
        assert_eq!(again.revision, revision);
        // Saving as if there were no override is a conflict, like any preset.
        assert!(matches!(
            store.save_preset(&edited, &Revision::absent()),
            Err(StoreError::Conflict { .. })
        ));

        let listing = store.list_presets().unwrap();
        let names: Vec<&str> = listing.items.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Hand & Foot", "Hand, Knee & Foot"]); // never a custom preset
        assert_eq!(listing.items[0], edited);
        assert_eq!(listing.edited, [hf()]);
    }

    #[test]
    fn reset_removes_the_override_even_when_it_matches_the_default() {
        let (dir, store) = store();
        store
            .save_preset(&hand_and_foot(), &Revision::absent())
            .unwrap();
        assert_eq!(store.list_presets().unwrap().edited, [hf()]);
        store.reset_builtin_preset(&hf()).unwrap();
        assert!(!dir.path().join("presets/builtin-hf.json").exists());
        assert!(store.list_presets().unwrap().edited.is_empty());
        assert!(store.load_preset(&hf()).unwrap().revision.is_absent());
        store.reset_builtin_preset(&hf()).unwrap(); // nothing to remove: fine
        let custom = hand_and_foot().duplicate("Mine");
        assert!(matches!(
            store.reset_builtin_preset(&custom.id),
            Err(StoreError::NotBuiltin(_))
        ));
    }

    #[test]
    fn built_ins_keep_their_id_and_name_and_cannot_be_deleted() {
        let (_dir, store) = store();
        let mut renamed = hand_and_foot();
        renamed.name = "My Hand & Foot".into();
        assert!(matches!(
            store.save_preset(&renamed, &Revision::absent()),
            Err(StoreError::BuiltinReadOnly)
        ));
        let mut moved = hand_and_foot();
        moved.id = PresetId::new("my-hf");
        assert!(matches!(
            store.save_preset_overwrite(&moved),
            Err(StoreError::BuiltinReadOnly)
        ));
        let mut sneaky = hand_and_foot().duplicate("x");
        sneaky.id = hf();
        assert!(matches!(
            store.save_preset_overwrite(&sneaky),
            Err(StoreError::BuiltinReadOnly)
        ));
        assert!(matches!(
            store.delete_preset(&hf()),
            Err(StoreError::BuiltinReadOnly)
        ));
        store
            .save_preset(&hand_and_foot(), &Revision::absent())
            .unwrap();
        assert!(matches!(
            store.delete_preset(&hf()),
            Err(StoreError::BuiltinReadOnly)
        ));
    }

    #[test]
    fn a_corrupt_override_is_quarantined_and_the_default_used() {
        let (dir, store) = store();
        let path = dir.path().join("presets/builtin-hkf.json");
        fs::write(&path, "not json").unwrap();
        let listing = store.list_presets().unwrap();
        assert_eq!(listing.quarantined, ["builtin-hkf.json".to_string()]);
        assert_eq!(listing.items[1], hand_knee_and_foot());
        assert!(listing.edited.is_empty());
        assert!(quarantine_has(dir.path(), "-builtin-hkf.json"));

        fs::write(&path, "not json").unwrap();
        let loaded = store
            .load_preset(&PresetId::new(HAND_KNEE_AND_FOOT_ID))
            .unwrap();
        assert_eq!(loaded.value, hand_knee_and_foot());
        assert!(loaded.revision.is_absent());
        assert!(!path.exists());
    }

    #[test]
    fn a_newer_override_is_reported_left_alone_and_never_replaced() {
        let (dir, store) = store();
        let path = dir.path().join("presets/builtin-hf.json");
        fs::write(&path, r#"{"schema_version": 2, "data": {}}"#).unwrap();
        let listing = store.list_presets().unwrap();
        assert_eq!(listing.newer, ["builtin-hf.json".to_string()]);
        assert_eq!(listing.items[0], hand_and_foot());
        assert!(listing.edited.is_empty());
        assert!(matches!(
            store.load_preset(&hf()),
            Err(StoreError::UnsupportedSchema { .. })
        ));
        assert!(matches!(
            store.save_preset_overwrite(&hand_and_foot()),
            Err(StoreError::UnsupportedSchema { .. })
        ));
        assert!(path.exists());
    }

    #[test]
    fn an_override_always_keeps_its_built_ins_id_and_name() {
        let (dir, store) = store();
        let mut odd = hand_and_foot().duplicate("Renamed by hand");
        odd.going_out_bonus = 300;
        store
            .write_versioned(&dir.path().join("presets/builtin-hf.json"), &odd, None)
            .unwrap();
        let loaded = store.load_preset(&hf()).unwrap();
        assert_eq!(loaded.value.id, hf());
        assert_eq!(loaded.value.name, "Hand & Foot");
        assert!(loaded.value.builtin);
        assert_eq!(loaded.value.going_out_bonus, 300);
        assert_eq!(store.list_presets().unwrap().items[0], loaded.value);
    }
```

In `preset_saves_detect_changes_and_deletes_made_elsewhere`, replace its last statement

```rust
        assert!(matches!(
            store.load_preset(&PresetId::new(HAND_AND_FOOT_ID)),
            Err(StoreError::BuiltinReadOnly)
        ));
```

with

```rust
        // A built-in without an override is the app's own version.
        let builtin = store.load_preset(&hf()).unwrap();
        assert_eq!(builtin.value, hand_and_foot());
        assert!(builtin.revision.is_absent());
```

- [ ] **Step 2: Run them to see them fail.**

Run: `cargo test -p hkf-core --lib store`
Expected: compile errors: no field `edited` on `Listing`, no method `reset_builtin_preset`, no variant `NotBuiltin`.

- [ ] **Step 3: Errors.** In `crates/hkf-core/src/error.rs`, in `StoreError`, replace

```rust
    #[error("built-in presets cannot be changed or deleted")]
    BuiltinReadOnly,
```

with

```rust
    #[error("built-in rule sets keep their name and id, and can't be deleted")]
    BuiltinReadOnly,
    #[error("`{0}` is not a built-in rule set")]
    NotBuiltin(String),
```

- [ ] **Step 4: `Listing::edited`.** In `crates/hkf-core/src/store.rs`, add to `struct Listing<T>` after `pub newer: Vec<String>,`:

```rust
    /// Built-in presets whose override file was used (`list_presets` only;
    /// always empty for games).
    pub edited: Vec<PresetId>,
```

and `edited: Vec::new(),` to its `Default` impl after `newer: Vec::new(),`.

- [ ] **Step 5: Overrides.** In `crates/hkf-core/src/store.rs`, replace everything from `    fn is_builtin_preset(id: &PresetId) -> bool {` up to (not including) `    fn theme_path(&self, slug: &str)` with:

```rust
    /// The app's own version of a built-in preset, if `id` is one.
    fn builtin_default(id: &PresetId) -> Option<RuleSet> {
        builtin_presets().into_iter().find(|p| &p.id == id)
    }

    /// An override always keeps its built-in's id, name and flag, whatever
    /// the file says: stats group by name, and the editor keys on the id.
    fn as_builtin(mut rules: RuleSet, default: &RuleSet) -> RuleSet {
        rules.id = default.id.clone();
        rules.name = default.name.clone();
        rules.builtin = true;
        rules
    }

    /// Built-ins first, in their fixed order, each from its override file
    /// (`presets/<builtin id>.json`) when there is a readable one, else from
    /// code; then custom presets by name. Unreadable files are quarantined;
    /// files from a newer app version are reported in `newer` and left in
    /// place (a built-in whose override is one of them shows its default).
    /// `edited` lists the built-ins whose override was used.
    pub fn list_presets(&self) -> Result<Listing<RuleSet>, StoreError> {
        let mut builtins = builtin_presets();
        let mut overridden = Vec::new();
        let mut custom = Vec::new();
        let mut quarantined = Vec::new();
        let mut newer = Vec::new();
        for entry in fs::read_dir(self.root.join("presets"))? {
            let path = entry?.path();
            if !has_extension(&path, "json") {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            match self.read_versioned::<RuleSet>(&path) {
                Ok(loaded) => match builtins.iter_mut().find(|b| b.id.as_str() == stem) {
                    Some(builtin) => {
                        *builtin = Self::as_builtin(loaded.value, builtin);
                        overridden.push(builtin.id.clone());
                    }
                    None => custom.push(loaded.value),
                },
                Err(StoreError::Parse { .. }) => quarantined.push(self.quarantine(&path)?),
                Err(StoreError::UnsupportedSchema { file, .. }) => newer.push(file), // left in place
                Err(StoreError::NotFound(_)) => {} // removed since read_dir
                Err(e) => return Err(e),
            }
        }
        custom.sort_by_key(|r| r.name.to_lowercase());
        let edited = builtins
            .iter()
            .filter(|b| overridden.contains(&b.id))
            .map(|b| b.id.clone())
            .collect();
        let mut items = builtins;
        items.extend(custom);
        Ok(Listing {
            items,
            quarantined,
            newer,
            edited,
        })
    }

    /// A preset with its revision, for editing (spec §9). A built-in comes
    /// from its override when there is one; otherwise it is the code default
    /// with an absent revision (an unreadable override is quarantined first).
    /// An override from a newer app version is an `UnsupportedSchema` error,
    /// so the editor never offers to replace it.
    pub fn load_preset(&self, id: &PresetId) -> Result<Loaded<RuleSet>, StoreError> {
        let path = self.preset_path(id)?;
        let Some(default) = Self::builtin_default(id) else {
            return self.read_versioned(&path);
        };
        match self.read_versioned::<RuleSet>(&path) {
            Ok(loaded) => Ok(Loaded {
                value: Self::as_builtin(loaded.value, &default),
                revision: loaded.revision,
            }),
            Err(StoreError::NotFound(_)) => Ok(Loaded {
                value: default,
                revision: Revision::absent(),
            }),
            Err(StoreError::Parse { .. }) => {
                self.quarantine(&path)?;
                Ok(Loaded {
                    value: default,
                    revision: Revision::absent(),
                })
            }
            Err(e) => Err(e),
        }
    }

    /// Save if the file is still at `expected` (`Revision::absent()` for a
    /// new preset, or a built-in that has no override yet); otherwise
    /// `Conflict` or `Deleted`, like games. A built-in is saved as its
    /// override.
    pub fn save_preset(
        &self,
        rules: &RuleSet,
        expected: &Revision,
    ) -> Result<Revision, StoreError> {
        self.write_preset(rules, Some(expected))
    }

    /// Save whatever is on disk now (the conflict dialog's "Overwrite").
    pub fn save_preset_overwrite(&self, rules: &RuleSet) -> Result<Revision, StoreError> {
        self.write_preset(rules, None)
    }

    /// A built-in id is saved as that built-in's override, but only as
    /// itself: `builtin` set and its own name. `builtin` on any other id is
    /// refused too.
    fn write_preset(
        &self,
        rules: &RuleSet,
        expected: Option<&Revision>,
    ) -> Result<Revision, StoreError> {
        let allowed = match Self::builtin_default(&rules.id) {
            Some(default) => rules.builtin && rules.name == default.name,
            None => !rules.builtin,
        };
        if !allowed {
            return Err(StoreError::BuiltinReadOnly);
        }
        rules.validate()?;
        let path = self.preset_path(&rules.id)?;
        self.write_versioned(&path, rules, expected)
    }

    /// Back to the app's own rules: removes the built-in's override, if it
    /// has one. `NotBuiltin` for any other id.
    pub fn reset_builtin_preset(&self, id: &PresetId) -> Result<(), StoreError> {
        if Self::builtin_default(id).is_none() {
            return Err(StoreError::NotBuiltin(id.to_string()));
        }
        match fs::remove_file(self.preset_path(id)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Games keep their own rules snapshot, so deleting a preset is always
    /// safe. Built-ins can't be deleted (reset them instead).
    pub fn delete_preset(&self, id: &PresetId) -> Result<(), StoreError> {
        if Self::builtin_default(id).is_some() {
            return Err(StoreError::BuiltinReadOnly);
        }
        let path = self.preset_path(id)?;
        if !path.exists() {
            return Err(StoreError::NotFound(file_label(&path)));
        }
        fs::remove_file(&path)?;
        Ok(())
    }

```

- [ ] **Step 6: Keep the Dioxus rule editor's tests green.** In `apps/dioxus/src/screens/rule_editor.rs`, replace the `load` function with:

```rust
/// Rules with their revision (spec §9), or why they can't be edited.
fn load(app: &AppState, id: &PresetId) -> Result<Loaded<RuleSet>, String> {
    match app.store().load_preset(id) {
        Ok(loaded) => Ok(loaded),
        Err(StoreError::NotFound(_)) => Err("These rules don't exist any more.".into()),
        Err(e) => Err(e.to_string()),
    }
}
```

and replace the test `built_in_rules_cannot_be_edited` with:

```rust
    #[test]
    fn built_in_rules_open_in_the_editor() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/rules/builtin-hkf");
        assert!(html.contains("Edit rules"), "{html}");
        assert!(html.contains(r#"value="Hand, Knee & Foot""#), "{html}");
        let html = render_route(&store, "/rules/no-such-rules");
        assert!(html.contains("don't exist"), "{html}");
    }
```

- [ ] **Step 7: Run the tests.**

Run: `cargo test -p hkf-core`
Expected: all PASS (including `format_v1`).

Run: `cargo test --workspace`
Expected: all PASS.

- [ ] **Step 8: Commit.**

```bash
git add crates/hkf-core/src/error.rs crates/hkf-core/src/store.rs apps/dioxus/src/screens/rule_editor.rs
git commit -m "feat(core): built-in rule sets can be edited as overrides and reset"
```

---

### Task 5: Stats in the core: teams, books by type, point averages

**Files:**
- Rewrite: `crates/hkf-core/src/stats.rs`
- Modify: `crates/hkf-app/src/stats.rs` (three lines, to keep it compiling)

- [ ] **Step 1: Write the new module with its tests.** Replace the whole of `crates/hkf-core/src/stats.rs` with:

```rust
//! Player and team stats, derived from finished games (never stored).
//! "Game type" is the rule set's name (spec 2026-12-06 §6).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Points;
use crate::game::{Game, Team};
use crate::ids::{BookTypeId, PlayerId};
use crate::scoring::{BookLine, score_entry};

/// One player's record: each team result is credited to every player on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub player: PlayerId,
    pub games_played: u32,
    /// Rank 1 at the end of the game; ties count.
    pub wins: u32,
    /// Fraction of games won, 0.0–1.0.
    pub win_rate: f64,
    pub rounds_played: u32,
    /// Sum of the final totals of the player's teams.
    pub total_points: Points,
    pub avg_game_points: f64,
    pub avg_round_points: f64,
    /// Valid books of every type.
    pub books: u32,
    /// Valid books by their scored type (a 5s book counts as 5s).
    pub books_by_type: BTreeMap<BookTypeId, u32>,
    /// Rounds in which the player's team went out.
    pub went_out: u32,
    /// Rounds in which the player's team went down first.
    pub went_down_first: u32,
}

/// A team's record. A team is its set of players, whatever it was called.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamStats {
    /// Sorted.
    pub players: Vec<PlayerId>,
    pub games_played: u32,
    pub wins: u32,
    pub win_rate: f64,
    pub rounds_played: u32,
    pub total_points: Points,
    pub avg_game_points: f64,
    pub avg_round_points: f64,
    pub books: u32,
    pub books_by_type: BTreeMap<BookTypeId, u32>,
    pub went_out: u32,
    pub went_down_first: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    /// By player id.
    pub players: Vec<PlayerStats>,
    /// By sorted player ids.
    pub teams: Vec<TeamStats>,
}

/// Running totals for one player or team; also one team's result in one game.
#[derive(Default)]
struct Tally {
    games: u32,
    wins: u32,
    rounds: u32,
    points: Points,
    books_by_type: BTreeMap<BookTypeId, u32>,
    went_out: u32,
    went_down_first: u32,
}

fn average(total: f64, count: u32) -> f64 {
    if count == 0 {
        0.0
    } else {
        total / f64::from(count)
    }
}

impl Tally {
    /// `team`'s result in a finished `game`.
    fn of_game(game: &Game, team: &Team, won: bool) -> Self {
        let mut result = Tally {
            games: 1,
            wins: u32::from(won),
            rounds: u32::try_from(game.rounds.len()).unwrap_or(u32::MAX),
            ..Tally::default()
        };
        let entries = game
            .rounds
            .iter()
            .filter_map(|round| round.entries.iter().find(|e| e.team == team.id));
        for entry in entries {
            let score = score_entry(&game.rules, entry);
            result.points = result.points.saturating_add(score.total);
            for book in score.books.iter().filter_map(BookLine::value) {
                *result
                    .books_by_type
                    .entry(book.book_type.clone())
                    .or_default() += 1;
            }
            result.went_out += u32::from(entry.went_out);
            result.went_down_first += u32::from(entry.went_down_first);
        }
        result
    }

    fn add(&mut self, other: &Tally) {
        self.games += other.games;
        self.wins += other.wins;
        self.rounds += other.rounds;
        self.points = self.points.saturating_add(other.points);
        for (book_type, n) in &other.books_by_type {
            *self.books_by_type.entry(book_type.clone()).or_default() += n;
        }
        self.went_out += other.went_out;
        self.went_down_first += other.went_down_first;
    }

    fn books(&self) -> u32 {
        self.books_by_type.values().sum()
    }

    fn player(self, player: PlayerId) -> PlayerStats {
        let books = self.books();
        PlayerStats {
            player,
            games_played: self.games,
            wins: self.wins,
            win_rate: average(f64::from(self.wins), self.games),
            rounds_played: self.rounds,
            total_points: self.points,
            avg_game_points: average(self.points as f64, self.games),
            avg_round_points: average(self.points as f64, self.rounds),
            books,
            books_by_type: self.books_by_type,
            went_out: self.went_out,
            went_down_first: self.went_down_first,
        }
    }

    fn team(self, players: Vec<PlayerId>) -> TeamStats {
        let books = self.books();
        TeamStats {
            players,
            games_played: self.games,
            wins: self.wins,
            win_rate: average(f64::from(self.wins), self.games),
            rounds_played: self.rounds,
            total_points: self.points,
            avg_game_points: average(self.points as f64, self.games),
            avg_round_points: average(self.points as f64, self.rounds),
            books,
            books_by_type: self.books_by_type,
            went_out: self.went_out,
            went_down_first: self.went_down_first,
        }
    }
}

/// Stats for every player and team in the finished games. `preset_name`
/// limits them to games played with that rule-set name.
pub fn compute_stats(games: &[Game], preset_name: Option<&str>) -> Stats {
    let mut players: BTreeMap<PlayerId, Tally> = BTreeMap::new();
    let mut teams: BTreeMap<Vec<PlayerId>, Tally> = BTreeMap::new();
    let selected = games
        .iter()
        .filter(|g| g.is_finished())
        .filter(|g| preset_name.is_none_or(|name| g.rules.name == name));

    for game in selected {
        let winners = game.winners();
        for team in &game.teams {
            let result = Tally::of_game(game, team, winners.contains(&team.id));
            for player in &team.players {
                players.entry(*player).or_default().add(&result);
            }
            let mut members = team.players.clone();
            members.sort();
            teams.entry(members).or_default().add(&result);
        }
    }

    Stats {
        players: players
            .into_iter()
            .map(|(player, tally)| tally.player(player))
            .collect(),
        teams: teams
            .into_iter()
            .map(|(members, tally)| tally.team(members))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::BookEntry;
    use crate::cards::Rank;
    use crate::ids::TeamId;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};
    use crate::scoring::RoundEntry;
    use chrono::{TimeZone, Utc};

    fn now() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 2, 19, 0, 0).unwrap()
    }

    fn simple(team: TeamId, other: u32) -> RoundEntry {
        RoundEntry {
            other_table_points: other,
            ..RoundEntry::empty(team)
        }
    }

    fn sorted(mut players: Vec<PlayerId>) -> Vec<PlayerId> {
        players.sort();
        players
    }

    /// p0..p3. Game 1: A [p0, p1] beat B [p2, p3]. Game 2: the same pairs,
    /// named "Kim & Jason" [p1, p0] and "Pat & Lee" [p3, p2], tie (finished
    /// early). Game 3, [p0] vs [p1], is still in progress and is ignored.
    fn games() -> (Vec<PlayerId>, Vec<Game>) {
        let p: Vec<PlayerId> = (0..4).map(|_| PlayerId::new()).collect();

        let mut g1 = Game::new(
            hand_and_foot(),
            vec![
                Team::new("A", vec![p[0], p[1]]),
                Team::new("B", vec![p[2], p[3]]),
            ],
            now(),
        )
        .unwrap();
        let (a, b) = (g1.teams[0].id, g1.teams[1].id);
        // A: 570 (clean 8) + 390 (dirty K, two 2s) + 100 (out) + 100 (first) = 1160; B: 50.
        let first = vec![
            RoundEntry {
                books: vec![
                    BookEntry::clean(Rank::Eight),
                    BookEntry::dirty(Rank::King, 2, 0),
                ],
                went_out: true,
                went_down_first: true,
                ..RoundEntry::empty(a)
            },
            simple(b, 50),
        ];
        g1.record_round(first, now()).unwrap();
        for _ in 0..3 {
            g1.record_round(vec![simple(a, 100), simple(b, 50)], now())
                .unwrap();
        } // A 1460, B 200; finished after round 4

        let mut g2 = Game::new(
            hand_and_foot(),
            vec![
                Team::new("Kim & Jason", vec![p[1], p[0]]),
                Team::new("Pat & Lee", vec![p[3], p[2]]),
            ],
            now(),
        )
        .unwrap();
        let (c, d) = (g2.teams[0].id, g2.teams[1].id);
        g2.record_round(vec![simple(c, 100), simple(d, 100)], now())
            .unwrap();
        g2.finish(now()).unwrap();

        let mut g3 = Game::new(
            hand_and_foot(),
            vec![Team::new("E", vec![p[0]]), Team::new("F", vec![p[1]])],
            now(),
        )
        .unwrap();
        let (e, f) = (g3.teams[0].id, g3.teams[1].id);
        g3.record_round(vec![simple(e, 999), simple(f, 0)], now())
            .unwrap();

        (p, vec![g1, g2, g3])
    }

    fn of(stats: &Stats, player: PlayerId) -> &PlayerStats {
        stats.players.iter().find(|s| s.player == player).unwrap()
    }

    #[test]
    fn player_stats_from_finished_games_only() {
        let (p, games) = games();
        let stats = compute_stats(&games, None);
        assert_eq!(stats.players.len(), 4);

        let p0 = of(&stats, p[0]);
        assert_eq!((p0.games_played, p0.wins), (2, 2));
        assert_eq!(p0.win_rate, 1.0);
        assert_eq!(p0.rounds_played, 5);
        assert_eq!(p0.total_points, 1560); // 1460 + 100
        assert_eq!(p0.avg_game_points, 780.0);
        assert_eq!(p0.avg_round_points, 312.0);
        assert_eq!(p0.books, 2);
        assert_eq!(
            p0.books_by_type,
            BTreeMap::from([(BookTypeId::new("clean"), 1), (BookTypeId::new("dirty"), 1)])
        );
        assert_eq!((p0.went_out, p0.went_down_first), (1, 1));

        let p3 = of(&stats, p[3]);
        assert_eq!((p3.games_played, p3.wins), (2, 1)); // the tie counts as a win
        assert_eq!(p3.total_points, 300); // 200 + 100
        assert_eq!(p3.avg_game_points, 150.0);
        assert_eq!(p3.avg_round_points, 60.0);
        assert_eq!(p3.books, 0);
        assert!(p3.books_by_type.is_empty());
        assert_eq!((p3.went_out, p3.went_down_first), (0, 0));
    }

    #[test]
    fn the_same_players_are_one_team_whatever_the_team_was_called() {
        let (p, games) = games();
        let stats = compute_stats(&games, None);
        assert_eq!(stats.teams.len(), 2); // game 3's teams of one aren't finished
        let first = stats
            .teams
            .iter()
            .find(|t| t.players == sorted(vec![p[0], p[1]]))
            .unwrap();
        assert_eq!((first.games_played, first.wins), (2, 2));
        assert_eq!(first.total_points, 1560);
        assert_eq!(first.avg_round_points, 312.0);
        assert_eq!(first.went_down_first, 1);
        let second = stats
            .teams
            .iter()
            .find(|t| t.players == sorted(vec![p[2], p[3]]))
            .unwrap();
        assert_eq!((second.games_played, second.wins), (2, 1));
        assert_eq!(second.win_rate, 0.5);
    }

    #[test]
    fn books_count_by_their_scored_type() {
        let (x, y) = (PlayerId::new(), PlayerId::new());
        let mut game = Game::new(
            hand_knee_and_foot(),
            vec![Team::new("X", vec![x]), Team::new("Y", vec![y])],
            now(),
        )
        .unwrap();
        let (tx, ty) = (game.teams[0].id, game.teams[1].id);
        let made = RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::clean(Rank::Nine),
                BookEntry::dirty(Rank::King, 2, 0),
                BookEntry::wild(4, 3),
                BookEntry::clean(Rank::Five),
                BookEntry::clean(Rank::Seven),
            ],
            went_out: true,
            ..RoundEntry::empty(tx)
        };
        game.record_round(vec![made, RoundEntry::empty(ty)], now())
            .unwrap();
        game.finish(now()).unwrap();

        let stats = compute_stats(&[game], None);
        let px = of(&stats, x);
        let count = |id: &str| px.books_by_type.get(&BookTypeId::new(id)).copied();
        assert_eq!(count("clean"), Some(2));
        assert_eq!(count("dirty"), Some(1));
        assert_eq!(count("wild"), Some(1));
        assert_eq!(count("fives"), Some(1)); // a 5s book is 5s, not clean
        assert_eq!(count("sevens"), Some(1));
        assert_eq!(px.books, 6);
    }

    #[test]
    fn filter_by_preset_name() {
        let (_, games) = games();
        let hkf = compute_stats(&games, Some("Hand, Knee & Foot"));
        assert!(hkf.players.is_empty() && hkf.teams.is_empty());
        let hf = compute_stats(&games, Some("Hand & Foot"));
        assert_eq!((hf.players.len(), hf.teams.len()), (4, 2));
    }
}
```

(The test module no longer needs `open_hand_and_foot` from Task 3: these games give every team that goes out both books.)

- [ ] **Step 2: Keep `hkf-app` compiling.** In `crates/hkf-app/src/stats.rs`, in `stats_rows`, replace

```rust
    let mut rows: Vec<(f64, StatsRow)> = compute_stats(games, rules)
        .into_iter()
```

with

```rust
    let mut rows: Vec<(f64, StatsRow)> = compute_stats(games, rules)
        .players
        .into_iter()
```

and replace

```rust
                avg_round: format::points(s.avg_round_score.round() as i64),
                books_per_game: format!("{:.1}", s.books_per_game),
```

with

```rust
                avg_round: format::points(s.avg_round_points.round() as i64),
                books_per_game: format!(
                    "{:.1}",
                    f64::from(s.books) / f64::from(s.games_played.max(1))
                ),
```

(Task 6 replaces this function.)

- [ ] **Step 3: Run the tests.**

Run: `cargo test -p hkf-core --lib stats`
Expected: 4 tests PASS. (They were written with the code; if any fails, fix the code, not the test.)

Run: `cargo test --workspace`
Expected: all PASS.

- [ ] **Step 4: Commit.**

```bash
git add crates/hkf-core/src/stats.rs crates/hkf-app/src/stats.rs
git commit -m "feat(core): team stats, books by type and point averages"
```

---

### Task 6: Stats tables in `hkf-app` and on Players & Stats

**Files:**
- Modify: `crates/hkf-app/src/format.rs`
- Rewrite: `crates/hkf-app/src/stats.rs`
- Modify: `apps/dioxus/src/state.rs`
- Modify: `apps/dioxus/src/screens/players.rs`

- [ ] **Step 1: Write the failing format test.** Add to the `tests` module in `crates/hkf-app/src/format.rs`:

```rust
    #[test]
    fn one_decimal_rounds_and_groups() {
        assert_eq!(one_decimal(0.0), "0.0");
        assert_eq!(one_decimal(780.0), "780.0");
        assert_eq!(one_decimal(3120.46), "3,120.5");
        assert_eq!(one_decimal(-0.46), "-0.5");
        assert_eq!(one_decimal(-0.01), "0.0");
    }
```

Run: `cargo test -p hkf-app one_decimal`
Expected: compile error, `cannot find function one_decimal`.

- [ ] **Step 2: Add `one_decimal`.** In `crates/hkf-app/src/format.rs`, after `signed`:

```rust
/// One decimal place, with thousands separators: `3120.46` → `"3,120.5"`,
/// `-0.46` → `"-0.5"`. For averages.
pub fn one_decimal(value: f64) -> String {
    let tenths = (value * 10.0).round();
    let sign = if tenths < 0.0 { "-" } else { "" };
    // `as` saturates at the i64 limits; averages never get near them.
    let tenths = tenths.abs() as i64;
    format!("{sign}{}.{}", points(tenths / 10), tenths % 10)
}
```

Run: `cargo test -p hkf-app one_decimal`
Expected: 1 test PASS.

- [ ] **Step 3: Rewrite the stats rows, tests first.** Replace the whole of `crates/hkf-app/src/stats.rs` with:

```rust
//! The stats tables (spec 2026-12-06 §6): finished games only. Player rows
//! credit a team's results to each of its players; team rows group games by
//! the set of players, whatever the team was called.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use hkf_core::game::Game;
use hkf_core::ids::{BookTypeId, PlayerId};
use hkf_core::roster::Roster;
use hkf_core::stats::compute_stats;
use serde::Serialize;

use crate::format;

/// The numbers in a stats row, formatted for display.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsCells {
    pub games: u32,
    pub wins: u32,
    /// e.g. "67%".
    pub win_rate: String,
    /// Sum of final totals, e.g. "12,480".
    pub total: String,
    /// Points per game, one decimal, e.g. "3,120.5".
    pub avg_game: String,
    /// Points per round, one decimal.
    pub avg_round: String,
    pub went_out: u32,
    pub went_down_first: u32,
    /// Books of every type together.
    pub books: u32,
    pub books_by_type: BTreeMap<BookTypeId, u32>,
}

impl StatsCells {
    /// Books of one type (0 if none were made).
    pub fn books_of(&self, book_type: &BookTypeId) -> u32 {
        self.books_by_type.get(book_type).copied().unwrap_or(0)
    }
}

/// `PlayerStats` and `TeamStats` have the same counters.
macro_rules! cells {
    ($s:expr) => {
        StatsCells {
            games: $s.games_played,
            wins: $s.wins,
            win_rate: format!("{:.0}%", $s.win_rate * 100.0),
            total: format::points($s.total_points),
            avg_game: format::one_decimal($s.avg_game_points),
            avg_round: format::one_decimal($s.avg_round_points),
            went_out: $s.went_out,
            went_down_first: $s.went_down_first,
            books: $s.books,
            books_by_type: $s.books_by_type.clone(),
        }
    };
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsRow {
    pub player: PlayerId,
    pub name: String,
    pub archived: bool,
    pub cells: StatsCells,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamRow {
    /// Sorted; identifies the team.
    pub players: Vec<PlayerId>,
    /// The players' current names, sorted, joined with " & ".
    pub label: String,
    pub cells: StatsCells,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsTables {
    pub players: Vec<StatsRow>,
    pub teams: Vec<TeamRow>,
}

fn name_of(roster: &Roster, player: PlayerId) -> String {
    roster
        .get(player)
        .map_or_else(|| "Unknown player".to_string(), |p| p.name.clone())
}

/// Most wins, then best win rate, then name (ignoring case).
fn best_first(a: (u32, f64, &str), b: (u32, f64, &str)) -> Ordering {
    b.0.cmp(&a.0)
        .then(b.1.total_cmp(&a.1))
        .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
}

/// Both tables, best first. `rules` limits them to games played with that
/// rule-set name.
pub fn stats_tables(games: &[Game], roster: &Roster, rules: Option<&str>) -> StatsTables {
    let stats = compute_stats(games, rules);

    let mut players: Vec<(f64, StatsRow)> = stats
        .players
        .iter()
        .map(|s| {
            let row = StatsRow {
                player: s.player,
                name: name_of(roster, s.player),
                archived: roster.get(s.player).is_some_and(|p| p.archived),
                cells: cells!(s),
            };
            (s.win_rate, row)
        })
        .collect();
    players.sort_by(|(rate_a, a), (rate_b, b)| {
        best_first(
            (a.cells.wins, *rate_a, a.name.as_str()),
            (b.cells.wins, *rate_b, b.name.as_str()),
        )
    });

    let mut teams: Vec<(f64, TeamRow)> = stats
        .teams
        .iter()
        .map(|s| {
            let mut names: Vec<String> = s.players.iter().map(|p| name_of(roster, *p)).collect();
            names.sort_by_key(|n| n.to_lowercase());
            let row = TeamRow {
                players: s.players.clone(),
                label: names.join(" & "),
                cells: cells!(s),
            };
            (s.win_rate, row)
        })
        .collect();
    teams.sort_by(|(rate_a, a), (rate_b, b)| {
        best_first(
            (a.cells.wins, *rate_a, a.label.as_str()),
            (b.cells.wins, *rate_b, b.label.as_str()),
        )
    });

    StatsTables {
        players: players.into_iter().map(|(_, row)| row).collect(),
        teams: teams.into_iter().map(|(_, row)| row).collect(),
    }
}

/// One column per book type for the finished games played with `rules`:
/// the most recently finished game's types in its order, then any others in
/// the order first seen going back in time, each labelled from the newest
/// game that has it. Empty for all games together (one "Books" column then).
pub fn book_columns(games: &[Game], rules: Option<&str>) -> Vec<(BookTypeId, String)> {
    let Some(name) = rules else {
        return Vec::new();
    };
    let mut finished: Vec<&Game> = games
        .iter()
        .filter(|g| g.is_finished() && g.rules.name == name)
        .collect();
    finished.sort_by_key(|g| std::cmp::Reverse(g.finished_at));
    let mut columns: Vec<(BookTypeId, String)> = Vec::new();
    for game in finished {
        for book_type in &game.rules.book_types {
            if !columns.iter().any(|(id, _)| *id == book_type.id) {
                columns.push((book_type.id.clone(), book_type.label.clone()));
            }
        }
    }
    columns
}

/// The rule-set names of finished games, for the game-type choice.
pub fn rules_played(games: &[Game]) -> Vec<String> {
    games
        .iter()
        .filter(|g| g.is_finished())
        .map(|g| g.rules.name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The rule-set name with the most finished games (a tie goes to the first
/// name alphabetically), or `None` before any game is finished.
pub fn most_played(games: &[Game]) -> Option<String> {
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    for game in games.iter().filter(|g| g.is_finished()) {
        *counts.entry(game.rules.name.as_str()).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(name, _)| name.to_string())
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::game::Team;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
    use hkf_core::rules::{BookKind, BookType, RuleSet, SpecialRank};
    use hkf_core::scoring::RoundEntry;

    use super::*;

    /// A one-round finished game in which the first team makes a clean and
    /// a dirty book and goes out: 570 + 380 + 100 = 1,050 to 0.
    fn finished_teams(rules: RuleSet, teams: Vec<Team>) -> Game {
        let mut game = Game::new(rules, teams, Utc::now()).unwrap();
        let ids = game.team_ids();
        let mut entries: Vec<RoundEntry> = ids.iter().map(|t| RoundEntry::empty(*t)).collect();
        entries[0].books = vec![
            BookEntry::clean(Rank::King),
            BookEntry::dirty(Rank::Queen, 1, 0),
        ];
        entries[0].went_out = true;
        game.record_round(entries, Utc::now()).unwrap();
        game.finish(Utc::now()).unwrap();
        game
    }

    /// The same, one player per team.
    fn finished(rules: RuleSet, players: [PlayerId; 2]) -> Game {
        finished_teams(
            rules,
            players.iter().map(|p| Team::new("", vec![*p])).collect(),
        )
    }

    /// A one-round finished game in which nobody scores.
    fn finished_empty(rules: RuleSet, players: [PlayerId; 2]) -> Game {
        let teams = players.iter().map(|p| Team::new("", vec![*p])).collect();
        let mut game = Game::new(rules, teams, Utc::now()).unwrap();
        let entries = game.team_ids().into_iter().map(RoundEntry::empty).collect();
        game.record_round(entries, Utc::now()).unwrap();
        game.finish(Utc::now()).unwrap();
        game
    }

    #[test]
    fn player_rows_rank_winners_first_with_totals_averages_and_books() {
        let mut roster = Roster::default();
        let ann = roster.add("Ann", Utc::now()).unwrap();
        let bo = roster.add("Bo", Utc::now()).unwrap();
        roster.set_archived(bo, true).unwrap();
        let games = vec![
            finished(hand_and_foot(), [ann, bo]),
            finished(hand_and_foot(), [bo, ann]),
            finished(hand_and_foot(), [ann, bo]),
        ];

        let rows = stats_tables(&games, &roster, None).players;
        assert_eq!(rows[0].name, "Ann");
        let cells = &rows[0].cells;
        assert_eq!((cells.games, cells.wins), (3, 2));
        assert_eq!(cells.win_rate, "67%");
        assert_eq!(cells.total, "2,100");
        assert_eq!(cells.avg_game, "700.0");
        assert_eq!(cells.avg_round, "700.0");
        assert_eq!(cells.went_out, 2);
        assert_eq!(cells.books, 4);
        assert_eq!(cells.books_of(&BookTypeId::new("clean")), 2);
        assert_eq!(cells.books_of(&BookTypeId::new("wild")), 0);
        assert_eq!(rows[1].name, "Bo");
        assert!(rows[1].archived);

        let hkf = stats_tables(&games, &roster, Some("Hand, Knee & Foot"));
        assert!(hkf.players.is_empty() && hkf.teams.is_empty());
    }

    #[test]
    fn team_rows_group_the_same_players_under_any_team_name() {
        let mut roster = Roster::default();
        let [bo, ann, cy, di] = ["Bo", "Ann", "Cy", "Di"].map(|n| roster.add(n, Utc::now()).unwrap());
        let games = vec![
            finished_teams(
                hand_and_foot(),
                vec![
                    Team::new("Sharks", vec![bo, ann]),
                    Team::new("Jets", vec![cy, di]),
                ],
            ),
            finished_teams(
                hand_and_foot(),
                vec![
                    Team::new("Jets", vec![di, cy]),
                    Team::new("Ann & Bo", vec![ann, bo]),
                ],
            ),
        ];
        let teams = stats_tables(&games, &roster, None).teams;
        let labels: Vec<&str> = teams.iter().map(|t| t.label.as_str()).collect();
        // One win each, so the same rate: ordered by label.
        assert_eq!(labels, ["Ann & Bo", "Cy & Di"]);
        assert_eq!((teams[0].cells.games, teams[0].cells.wins), (2, 1));
        let mut pair = vec![ann, bo];
        pair.sort();
        assert_eq!(teams[0].players, pair);
    }

    #[test]
    fn book_columns_follow_the_newest_rules_then_older_types() {
        let (a, b) = (PlayerId::new(), PlayerId::new());
        let mut older_rules = hand_knee_and_foot();
        older_rules.book_types[3].label = "Fives".to_string();
        older_rules.book_types.push(BookType {
            id: BookTypeId::new("aces"),
            label: "Aces".to_string(),
            color: "red".to_string(),
            points: 1000,
            kind: BookKind::Special,
            allow_wilds: false,
        });
        older_rules.special_ranks.push(SpecialRank {
            rank: Rank::Ace,
            book_type: BookTypeId::new("aces"),
        });
        let mut older = finished_empty(older_rules, [a, b]);
        older.finished_at = Some(Utc::now() - Duration::days(1));
        let newer = finished_empty(hand_knee_and_foot(), [a, b]);
        let games = vec![older, newer, finished_empty(hand_and_foot(), [a, b])];

        let columns = book_columns(&games, Some("Hand, Knee & Foot"));
        let labels: Vec<&str> = columns.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(labels, ["Clean", "Dirty", "Wild", "5s", "7s", "Aces"]);
        assert_eq!(columns[3].0, BookTypeId::new("fives"));
        let hf = book_columns(&games, Some("Hand & Foot"));
        assert_eq!(hf.len(), 2);
        assert!(book_columns(&games, None).is_empty());
    }

    #[test]
    fn most_played_counts_finished_games() {
        let (a, b) = (PlayerId::new(), PlayerId::new());
        assert_eq!(most_played(&[]), None);
        let unfinished = Game::new(
            hand_knee_and_foot(),
            vec![Team::new("", vec![a]), Team::new("", vec![b])],
            Utc::now(),
        )
        .unwrap();
        let games = vec![
            finished_empty(hand_knee_and_foot(), [a, b]),
            finished_empty(hand_and_foot(), [a, b]),
            finished_empty(hand_and_foot(), [a, b]),
            unfinished.clone(),
            unfinished,
        ];
        assert_eq!(most_played(&games).as_deref(), Some("Hand & Foot"));
        // One each: the first name alphabetically.
        assert_eq!(most_played(&games[..2]).as_deref(), Some("Hand & Foot"));
    }

    #[test]
    fn rules_played_lists_finished_games_only_once() {
        let mut roster = Roster::default();
        let ann = roster.add("Ann", Utc::now()).unwrap();
        let bo = roster.add("Bo", Utc::now()).unwrap();
        let unfinished = Game::new(
            hand_knee_and_foot(),
            vec![Team::new("", vec![ann]), Team::new("", vec![bo])],
            Utc::now(),
        )
        .unwrap();
        let games = vec![
            finished(hand_and_foot(), [ann, bo]),
            finished(hand_and_foot(), [ann, bo]),
            unfinished,
        ];
        assert_eq!(rules_played(&games), ["Hand & Foot"]);
    }
}
```

Run: `cargo test -p hkf-app stats`
Expected: 5 tests PASS. `cargo build -p hkf-dioxus` now fails in `screens/players.rs` (`stats_rows` not found): the next steps fix it.

- [ ] **Step 4: Keep the game-type choice in the app state.** In `apps/dioxus/src/state.rs`, add to `struct AppState` after `pub open_dialogs: Signal<u32>,`:

```rust
    /// The game type picked on Players & Stats this run: `None` until one is
    /// picked (the most played type is shown), `Some("")` for All games.
    pub stats_rules: Signal<Option<String>>,
```

and in `AppState::load`, after `open_dialogs: Signal::new(0),`:

```rust
            stats_rules: Signal::new(None),
```

- [ ] **Step 5: Write the failing screen test.** In `apps/dioxus/src/screens/players.rs`, replace the whole `#[cfg(test)] mod tests { … }` with:

```rust
#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    use crate::model::session::GameSession;
    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn players_lists_the_roster_and_stats_tables_for_the_most_played_type() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/players");
        assert!(html.contains("No players yet"), "{html}");
        assert!(
            html.contains("Stats appear once a game is finished"),
            "{html}"
        );

        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        // Ann & Bo: 640 (clean A) + 380 (dirty K, one 2) + 100 (out) = 1,120.
        play_round(&store, game.id, |i| RoundEntry {
            books: if i == 0 {
                vec![
                    BookEntry::clean(Rank::Ace),
                    BookEntry::dirty(Rank::King, 1, 0),
                ]
            } else {
                vec![]
            },
            went_out: i == 0,
            ..RoundEntry::empty(teams[i])
        });
        let mut session = GameSession::load(&store, game.id).unwrap();
        session.update(&store, |g| g.finish(Utc::now())).unwrap();

        let html = render_route(&store, "/players");
        for name in ["Ann", "Bo", "Cy", "Di"] {
            assert!(html.contains(&format!(">{name}<")), "{name}: {html}");
        }
        for text in [
            "Win rate",
            ">Total<",
            "Avg game",
            "Avg round",
            ">Teams<",
            ">Ann & Bo<",
            ">Cy & Di<",
            ">Clean<",
            ">Dirty<",
            ">100%<",
            ">1,120<",
            ">All games<",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        // Hand & Foot is the most played type, so books get a column per type.
        assert!(!html.contains(">Books<"), "{html}");
    }
}
```

- [ ] **Step 6: Render the tables.** In `apps/dioxus/src/screens/players.rs`:

Replace the imports at the top (from `use chrono::Utc;` to `use crate::state::use_app;`) with:

```rust
use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::ids::{BookTypeId, PlayerId};
use hkf_core::roster::Player;

use crate::model::stats::{StatsCells, book_columns, most_played, rules_played, stats_tables};
use crate::screens::list_games;
use crate::state::use_app;
```

Change the module doc's first line to `//! Players & Stats: the roster and the stats tables (spec §6, §8.7; rules-and-stats spec §6.4).`

Delete the line `    let mut rules_filter = use_signal(String::new);`.

Replace

```rust
    let filter = rules_filter();
    let rows = stats_rows(
        &games,
        &roster,
        (!filter.is_empty()).then_some(filter.as_str()),
    );
    let rules_names = rules_played(&games);
```

with

```rust
    // The game type picked this run; until then the most played one.
    // "" is All games.
    let chosen = app.stats_rules.read().clone();
    let filter = chosen.unwrap_or_else(|| most_played(&games).unwrap_or_default());
    let rules = (!filter.is_empty()).then_some(filter.as_str());
    let tables = stats_tables(&games, &roster, rules);
    let columns = book_columns(&games, rules);
    let player_rows: Vec<TableRow> = tables
        .players
        .into_iter()
        .map(|row| TableRow {
            key: row.player.to_string(),
            label: row.name,
            archived: row.archived,
            cells: row.cells,
        })
        .collect();
    let team_rows: Vec<TableRow> = tables
        .teams
        .into_iter()
        .map(|row| TableRow {
            key: row
                .players
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("+"),
            label: row.label,
            archived: false,
            cells: row.cells,
        })
        .collect();
    let rules_names = rules_played(&games);
```

Replace the whole Stats section — from `            section { class: "card",` (the one whose first child is `div { class: "card-title", h2 { "Stats" }`) through its closing `}` just before the closing `}` of `main` — with:

```rust
            section { class: "card",
                div { class: "card-title",
                    h2 { "Stats" }
                    select {
                        "aria-label": "Game type",
                        onchange: move |e| app.stats_rules.set(Some(e.value())),
                        option { value: "", selected: filter.is_empty(), "All games" }
                        for name in rules_names {
                            option { value: "{name}", selected: name == filter, "{name}" }
                        }
                    }
                }
                if player_rows.is_empty() {
                    p { class: "muted", "Stats appear once a game is finished." }
                } else {
                    StatsTable { first: "Player", rows: player_rows, columns: columns.clone() }
                    h3 { "Teams" }
                    StatsTable { first: "Team", rows: team_rows, columns }
                }
            }
```

Add after the `Players` component (before `#[cfg(test)]`):

```rust
/// One row of a stats table.
#[derive(Debug, Clone, PartialEq)]
struct TableRow {
    key: String,
    label: String,
    archived: bool,
    cells: StatsCells,
}

/// The player or team table: the counts, then one column per book type
/// (one "Books" column when `columns` is empty, i.e. All games). Scrolls
/// sideways when narrow.
#[component]
fn StatsTable(first: String, rows: Vec<TableRow>, columns: Vec<(BookTypeId, String)>) -> Element {
    rsx! {
        div { class: "table-scroll",
            table { class: "stats",
                thead {
                    tr {
                        th { "{first}" }
                        th { "Games" }
                        th { "Wins" }
                        th { "Win rate" }
                        th { title: "Total points", "Total" }
                        th { title: "Average points per game", "Avg game" }
                        th { title: "Average points per round", "Avg round" }
                        th { "Went out" }
                        th { "Down first" }
                        if columns.is_empty() {
                            th { "Books" }
                        }
                        for (id , name) in columns.iter() {
                            th { key: "{id}", title: "{name} books", "{name}" }
                        }
                    }
                }
                tbody {
                    for row in rows {
                        tr { key: "{row.key}",
                            td {
                                "{row.label}"
                                if row.archived { span { class: "faint", " (archived)" } }
                            }
                            td { "{row.cells.games}" }
                            td { "{row.cells.wins}" }
                            td { "{row.cells.win_rate}" }
                            td { "{row.cells.total}" }
                            td { "{row.cells.avg_game}" }
                            td { "{row.cells.avg_round}" }
                            td { "{row.cells.went_out}" }
                            td { "{row.cells.went_down_first}" }
                            if columns.is_empty() {
                                td { "{row.cells.books}" }
                            }
                            for (id , _) in columns.iter() {
                                td { key: "{id}", "{row.cells.books_of(id)}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 7: Run the tests.**

Run: `cargo test -p hkf-dioxus players`
Expected: PASS.

Run: `cargo test --workspace`
Expected: all PASS.

- [ ] **Step 8: Commit.**

```bash
git add crates/hkf-app/src/format.rs crates/hkf-app/src/stats.rs apps/dioxus/src/state.rs apps/dioxus/src/screens/players.rs
git commit -m "feat: player and team stats tables per game type"
```

---

### Task 7: Score Round: black-3 meld and an always-shown "Went down first"

**Files:**
- Modify: `apps/dioxus/src/model/round_draft.rs`
- Modify: `apps/dioxus/src/screens/score_round.rs`
- Modify: `apps/dioxus/src/screens/round_summary.rs`
- Modify: `apps/dioxus/src/screens/scoreboard.rs`

- [ ] **Step 1: Write the failing draft tests.** Add to the `tests` module in `apps/dioxus/src/model/round_draft.rs`:

```rust
    #[test]
    fn black_threes_and_the_labels_around_them() {
        let t = teams();
        let mut draft = RoundDraft::new(&t);
        draft.set_black_threes(t[1], 4);
        assert_eq!(draft.entries[1].black_threes_melded, 4);
        assert_eq!(draft.entries[0].black_threes_melded, 0);

        let both = black_three_choices(&BlackThreeMeld {
            three: 100,
            four: 200,
        });
        assert_eq!(
            both,
            [
                (0, "None".to_string()),
                (3, "3 (+100)".to_string()),
                (4, "4 (+200)".to_string())
            ]
        );
        let only_four = black_three_choices(&BlackThreeMeld {
            three: 0,
            four: -50,
        });
        assert_eq!(only_four, [(0, "None".to_string()), (4, "4 (-50)".to_string())]);

        assert_eq!(went_down_first_label(100), "Went down first (+100)");
        assert_eq!(went_down_first_label(0), "Went down first");
    }

    #[test]
    fn black_three_issues_are_picked_out() {
        let t = teams();
        let rules = hand_and_foot();
        let mut draft = RoundDraft::new(&t);
        draft.set_black_threes(t[0], 3); // without going out
        let issues = issues_for(&draft.issues(&rules, &t, 5), t[0]);
        assert_eq!(
            black_three_issues(&issues),
            ["Only the team that goes out can meld black 3s."]
        );
    }
```

Run: `cargo test -p hkf-dioxus round_draft`
Expected: compile errors (`set_black_threes`, `black_three_choices`, `went_down_first_label`, `black_three_issues` not found).

- [ ] **Step 2: Add the helpers.** In `apps/dioxus/src/model/round_draft.rs`:

Change the imports to:

```rust
use hkf_core::Points;
use hkf_core::book::{BookEntry, BookFace};
use hkf_core::error::{Field, ValidationIssue};
use hkf_core::ids::TeamId;
use hkf_core::rules::{BlackThreeMeld, RuleSet};
use hkf_core::scoring::{RoundEntry, RoundScore, score_entry};
use hkf_core::validate::validate_round;

use crate::model::format;
```

Add to `impl RoundDraft`, after `set_went_down_first`:

```rust
    /// Black 3s melded going out: 0 (none), 3 or 4. The core says when that
    /// isn't allowed.
    pub fn set_black_threes(&mut self, team: TeamId, count: u8) {
        self.edit(team, |e| e.black_threes_melded = count);
    }
```

Add after `book_issue`:

```rust
/// The messages for the black-3 control (from one team's issues).
pub fn black_three_issues(issues: &[ValidationIssue]) -> Vec<String> {
    issues
        .iter()
        .filter(|i| i.field == Field::BlackThrees)
        .map(|i| i.message.clone())
        .collect()
}

/// The black-3 choices: None, then each count the rules allow, with its
/// bonus, e.g. `[(0, "None"), (3, "3 (+100)"), (4, "4 (+200)")]`.
pub fn black_three_choices(meld: &BlackThreeMeld) -> Vec<(u8, String)> {
    let mut choices = vec![(0, "None".to_string())];
    for (count, bonus) in [(3u8, meld.three), (4, meld.four)] {
        if meld.allows(count) {
            choices.push((
                count,
                format!("{count} ({})", format::signed(Points::from(bonus))),
            ));
        }
    }
    choices
}

/// "Went down first (+100)", or just "Went down first" when it's worth nothing.
pub fn went_down_first_label(bonus: i32) -> String {
    if bonus == 0 {
        "Went down first".to_string()
    } else {
        format!("Went down first ({})", format::signed(Points::from(bonus)))
    }
}
```

Run: `cargo test -p hkf-dioxus round_draft`
Expected: all PASS.

- [ ] **Step 3: Write the failing screen tests.** Add to the `tests` module in `apps/dioxus/src/screens/score_round.rs`:

```rust
    #[test]
    fn went_down_first_is_always_offered_with_its_bonus_when_it_has_one() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(html.contains("Went down first (+100)"), "{html}");

        let mut rules = hand_and_foot();
        rules.going_down_first_bonus = 0;
        let game = saved_game(&store, rules);
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(html.contains("Went down first"), "{html}");
        assert!(!html.contains("Went down first ("), "{html}");
    }

    #[test]
    fn the_black_three_control_offers_only_the_counts_the_rules_allow() {
        use hkf_core::rules::BlackThreeMeld;

        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        for text in [
            "Black 3s melded going out",
            ">None<",
            ">3 (+100)<",
            ">4 (+200)<",
            "Their card points are included; don't count them in other cards.",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }

        let mut rules = hand_and_foot();
        rules.black_three_meld.four = 0;
        let game = saved_game(&store, rules);
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(html.contains(">3 (+100)<"), "{html}");
        assert!(!html.contains("4 (+"), "{html}");

        let mut rules = hand_and_foot();
        rules.black_three_meld = BlackThreeMeld::default();
        let game = saved_game(&store, rules);
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(!html.contains("Black 3s melded"), "{html}");
    }

    #[test]
    fn black_three_problems_show_under_the_control_only() {
        use hkf_core::game::RoundRecord;
        use hkf_core::scoring::RoundEntry;

        let (_dir, store) = temp_store();
        let mut game = saved_game(&store, hand_and_foot());
        let mut entries: Vec<RoundEntry> =
            game.team_ids().into_iter().map(RoundEntry::empty).collect();
        entries[0].black_threes_melded = 3; // without going out
        game.rounds.push(RoundRecord { entries });
        store.save_game_overwrite(&game).unwrap();

        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert_eq!(
            html.matches("Only the team that goes out can meld black 3s.")
                .count(),
            1,
            "{html}"
        );
        assert!(html.contains("Fix 1 problem to save"), "{html}");
        assert!(html.contains(">Black 3s<"), "the +115 line: {html}");
    }
```

Run: `cargo test -p hkf-dioxus score_round`
Expected: the three new tests FAIL (no control; "Went down first" hidden at 0).

- [ ] **Step 4: Change the Score Round column.** In `apps/dioxus/src/screens/score_round.rs`:

Change `use hkf_core::error::{GameError, ValidationIssue};` to `use hkf_core::error::{Field, GameError, ValidationIssue};` and the round-draft import to:

```rust
use crate::model::round_draft::{
    RoundDraft, black_three_choices, black_three_issues, book_issue, issues_for,
    went_down_first_label,
};
```

In `TeamColumn`, replace

```rust
    let field_issues: Vec<String> = issues
        .iter()
        .filter(|i| !matches!(i.field, hkf_core::error::Field::Book { .. }))
        .map(|i| i.message.clone())
        .collect();
```

with

```rust
    // Book and black-3 problems show next to their own controls.
    let field_issues: Vec<String> = issues
        .iter()
        .filter(|i| !matches!(i.field, Field::Book { .. } | Field::BlackThrees))
        .map(|i| i.message.clone())
        .collect();
    let black_issues = black_three_issues(&issues);
    let black_choices = black_three_choices(&rules.black_three_meld);
```

Replace

```rust
            div { class: "stack",
                if rules.going_down_first_bonus != 0 {
                    label { class: "check",
                        input {
                            r#type: "checkbox",
                            checked: entry.went_down_first,
                            onchange: move |e| draft.write().set_went_down_first(team, e.checked()),
                        }
                        "Went down first ({format::signed(rules.going_down_first_bonus.into())})"
                    }
                }
                label { class: "check",
```

with

```rust
            div { class: "stack",
                // Always recorded (for stats), whatever the bonus.
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: entry.went_down_first,
                        onchange: move |e| draft.write().set_went_down_first(team, e.checked()),
                    }
                    "{went_down_first_label(rules.going_down_first_bonus)}"
                }
                label { class: "check",
```

Replace

```rust
                    "Went out ({format::signed(rules.going_out_bonus.into())})"
                }
            }

            if !field_issues.is_empty() {
```

with

```rust
                    "Went out ({format::signed(rules.going_out_bonus.into())})"
                }
            }

            if !rules.black_three_meld.is_off() {
                div { class: "stack",
                    strong { "Black 3s melded going out" }
                    div { class: "chips", role: "group", "aria-label": "Black 3s melded going out",
                        for (count , text) in black_choices {
                            button {
                                key: "{count}",
                                class: if entry.black_threes_melded == count { "chip selected" } else { "chip" },
                                "aria-pressed": if entry.black_threes_melded == count { "true" } else { "false" },
                                onclick: move |_| draft.write().set_black_threes(team, count),
                                "{text}"
                            }
                        }
                    }
                    span { class: "faint", "Their card points are included; don't count them in other cards." }
                    if score.black_three_meld != 0 {
                        div { class: "stepper-row",
                            span { class: "muted", "Black 3s" }
                            strong { class: "num", "{format::signed(score.black_three_meld)}" }
                        }
                    }
                    if !black_issues.is_empty() {
                        ul { class: "issues",
                            for message in black_issues {
                                li { "{message}" }
                            }
                        }
                    }
                }
            }

            if !field_issues.is_empty() {
```

Run: `cargo test -p hkf-dioxus score_round`
Expected: all PASS.

- [ ] **Step 5: Black 3s on the round summary and the scoreboard.** Add to the `tests` module in `apps/dioxus/src/screens/round_summary.rs`:

```rust
    #[test]
    fn the_summary_shows_black_threes_melded() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry {
            books: if i == 0 {
                vec![
                    BookEntry::clean(Rank::Ace),
                    BookEntry::dirty(Rank::King, 1, 0),
                ]
            } else {
                vec![]
            },
            went_out: i == 0,
            black_threes_melded: if i == 0 { 4 } else { 0 },
            ..RoundEntry::empty(teams[i])
        });
        let html = render_route(&store, &format!("/game/{}/summary/0", game.id));
        assert!(html.contains("Black 3s +220"), "{html}");
    }
```

Add to the `tests` module in `apps/dioxus/src/screens/scoreboard.rs`:

```rust
    #[test]
    fn a_round_with_black_threes_says_so_on_its_cell() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry {
            books: if i == 0 {
                vec![
                    BookEntry::clean(Rank::Ace),
                    BookEntry::dirty(Rank::King, 1, 0),
                ]
            } else {
                vec![]
            },
            went_out: i == 0,
            black_threes_melded: if i == 0 { 3 } else { 0 },
            ..RoundEntry::empty(teams[i])
        });
        let html = render_route(&store, &format!("/game/{}", game.id));
        assert!(
            html.contains(r#"title="Includes black 3s +115""#),
            "{html}"
        );
    }
```

Run: `cargo test -p hkf-dioxus black_threes`
Expected: `the_summary_shows_black_threes_melded` and `a_round_with_black_threes_says_so_on_its_cell` FAIL (the round-draft test with a similar name passes).

In `apps/dioxus/src/screens/round_summary.rs`, replace the `RoundScores` component with:

```rust
#[component]
fn RoundScores(game: Game, index: usize) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    // (team, name, round total, black-3 meld points)
    let mut rows: Vec<(TeamId, String, i64, i64)> = game
        .teams
        .iter()
        .map(|t| {
            let score = game.round_score(index, t.id);
            let total = score.as_ref().map_or(0, |s| s.total);
            let black_threes = score.map_or(0, |s| s.black_three_meld);
            (t.id, team_label(t, &roster), total, black_threes)
        })
        .collect();
    rows.sort_by_key(|(_, _, total, _)| std::cmp::Reverse(*total));
    rsx! {
        div { class: "grid",
            for (team , name , total , black_threes) in rows {
                div { key: "{team}", class: "card reveal",
                    span { class: "muted", "{name}" }
                    span {
                        class: if total < 0 { "round-total num neg" } else { "round-total num" },
                        "{format::signed(total)}"
                    }
                    if black_threes != 0 {
                        span { class: "faint", "Black 3s {format::signed(black_threes)}" }
                    }
                }
            }
        }
    }
}
```

In `apps/dioxus/src/screens/scoreboard.rs`, in `RoundGrid`, replace

```rust
                                {
                                    let total = game.round_score(index, team.id).map_or(0, |s| s.total);
                                    rsx! {
                                        td { key: "{team.id}", class: if total < 0 { "neg" } else { "" }, "{format::signed(total)}" }
                                    }
                                }
```

with

```rust
                                {
                                    let score = game.round_score(index, team.id);
                                    let total = score.as_ref().map_or(0, |s| s.total);
                                    let black_threes = score.map_or(0, |s| s.black_three_meld);
                                    let note = if black_threes == 0 {
                                        String::new()
                                    } else {
                                        format!("Includes black 3s {}", format::signed(black_threes))
                                    };
                                    rsx! {
                                        td { key: "{team.id}", class: if total < 0 { "neg" } else { "" }, title: "{note}", "{format::signed(total)}" }
                                    }
                                }
```

- [ ] **Step 6: Run the tests.**

Run: `cargo test -p hkf-dioxus`
Expected: all PASS.

Run: `cargo test --workspace`
Expected: all PASS.

- [ ] **Step 7: Commit.**

```bash
git add apps/dioxus/src/model/round_draft.rs apps/dioxus/src/screens/score_round.rs apps/dioxus/src/screens/round_summary.rs apps/dioxus/src/screens/scoreboard.rs
git commit -m "feat(dioxus): black-3 meld and an always-shown went down first when scoring"
```

---

### Task 8: Rule editor and rules list: edit and reset built-ins, black-3 bonuses

**Files:**
- Modify: `apps/dioxus/src/screens/mod.rs`
- Rewrite: `apps/dioxus/src/screens/rules.rs`
- Modify: `apps/dioxus/src/screens/rule_editor.rs`
- Modify: `apps/dioxus/src/routes.rs` (doc comment)

- [ ] **Step 1: Write the failing tests.** In `apps/dioxus/src/screens/rule_editor.rs`, in the test `the_editor_shows_every_section_for_custom_rules`, add to the `for text in [ … ]` list after `"Going down first bonus",`:

```rust
            "Black 3 meld bonus",
            "3 black 3s",
            "4 black 3s",
            "0 and 0 turns the meld off.",
```

and after the `for` loop:

```rust
        assert!(!html.contains("readonly"), "custom names can change: {html}");
        assert!(!html.contains("Reset to default"), "{html}");
```

Add to its `tests` module (change `use hkf_core::presets::hand_knee_and_foot;` to `use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};`):

```rust
    #[test]
    fn a_built_in_keeps_its_name_and_offers_reset_once_edited() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/rules/builtin-hf");
        assert!(html.contains("Edit rules"), "{html}");
        assert!(html.contains(r#"value="Hand & Foot""#), "{html}");
        assert!(html.contains("readonly"), "{html}");
        assert!(!html.contains("Reset to default"), "nothing to reset yet: {html}");

        let mut edited = hand_and_foot();
        edited.going_out_bonus = 250;
        store.save_preset(&edited, &Revision::absent()).unwrap();
        let html = render_route(&store, "/rules/builtin-hf");
        assert!(html.contains("Reset to default"), "{html}");
        assert!(html.contains(r#"value="250""#), "{html}");
    }
```

In `apps/dioxus/src/screens/rules.rs`, replace the whole `tests` module with:

```rust
#[cfg(test)]
mod tests {
    use hkf_core::presets::hand_and_foot;
    use hkf_core::store::Revision;

    use crate::testing::{render_route, temp_store};

    #[test]
    fn every_rule_set_can_be_edited_and_edited_built_ins_are_tagged() {
        let (_dir, store) = temp_store();
        let mine = hand_and_foot().duplicate("House rules");
        store.save_preset(&mine, &Revision::absent()).unwrap();
        let html = render_route(&store, "/rules");
        assert!(html.contains(">Hand & Foot<"), "{html}");
        assert!(
            html.contains("4 rounds + 1 optional · Hand, Knee, Foot · making book"),
            "{html}"
        );
        assert!(html.contains(">House rules<"), "{html}");
        assert_eq!(html.matches(">Built in<").count(), 2, "{html}");
        assert!(html.contains(r#"href="/rules/builtin-hf""#), "{html}");
        assert!(
            html.contains(&format!(r#"href="/rules/{}""#, mine.id)),
            "{html}"
        );
        assert_eq!(html.matches(">Edit<").count(), 3, "{html}");
        assert_eq!(html.matches(">Duplicate<").count(), 3, "{html}");
        assert_eq!(html.matches(">Delete…<").count(), 1, "custom only: {html}");

        let mut edited = hand_and_foot();
        edited.going_out_bonus = 250;
        store.save_preset(&edited, &Revision::absent()).unwrap();
        let html = render_route(&store, "/rules");
        assert!(html.contains(">Built in · edited<"), "{html}");
        assert_eq!(html.matches(">Built in<").count(), 1, "{html}");
    }
}
```

Run: `cargo test -p hkf-dioxus rule`
Expected: `the_editor_shows_every_section_for_custom_rules`, `a_built_in_keeps_its_name_and_offers_reset_once_edited` and `every_rule_set_can_be_edited_and_edited_built_ins_are_tagged` FAIL.

- [ ] **Step 2: List which built-ins are edited.** In `apps/dioxus/src/screens/mod.rs`, change `use hkf_core::ids::GameId;` to `use hkf_core::ids::{GameId, PresetId};`, and replace the `list_presets` function with:

```rust
/// Built-in and custom rule sets, and the built-ins that have been edited,
/// with a toast for any file set aside. On error, the built-ins alone (they
/// need no files).
pub fn list_presets_with_edits(app: &mut AppState) -> (Vec<RuleSet>, Vec<PresetId>) {
    match app.store().list_presets() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A rule set was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() && !*app.warned_newer_presets.peek() {
                app.warned_newer_presets.set(true);
                app.error(format!(
                    "{} rule set(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            (listing.items, listing.edited)
        }
        Err(e) => {
            app.error(format!("Couldn't list rule sets: {e}"));
            (hkf_core::presets::builtin_presets(), Vec::new())
        }
    }
}

/// [`list_presets_with_edits`] without the edits (New Game).
pub fn list_presets(app: &mut AppState) -> Vec<RuleSet> {
    list_presets_with_edits(app).0
}
```

- [ ] **Step 3: The rules list.** In `apps/dioxus/src/screens/rules.rs`, replace everything above `#[cfg(test)]` with:

```rust
//! Rules: every rule set. Edit or duplicate any; delete custom ones. An
//! edited built-in is tagged, and its editor can reset it (spec §8.8;
//! rules-and-stats spec §5.2).

use dioxus::prelude::*;
use hkf_core::error::StoreError;
use hkf_core::ids::PresetId;
use hkf_core::rules::RuleSet;
use hkf_core::store::Revision;

use crate::app::Route;
use crate::model::rules_form::summary;
use crate::screens::list_presets_with_edits;
use crate::state::use_app;

#[component]
pub fn Rules() -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    // Every rule set, and the built-ins that have been edited.
    let mut presets = use_signal(move || list_presets_with_edits(&mut app));
    let mut confirming = use_signal(|| None::<PresetId>);

    // A copy is saved at once and opened in the editor.
    let mut duplicate = move |rules: RuleSet| {
        let copy = rules.duplicate(format!("{} (copy)", rules.name));
        match app.store().save_preset(&copy, &Revision::absent()) {
            Ok(_) => {
                nav.push(Route::RuleEditor { id: copy.id });
            }
            Err(e) => app.error(format!("Couldn't copy the rules: {e}")),
        }
    };
    let mut delete = move |id: PresetId| {
        match app.store().delete_preset(&id) {
            Ok(()) | Err(StoreError::NotFound(_)) => {
                presets.write().0.retain(|p| p.id != id);
                app.info("Rules deleted. Games played with them keep their own copy.");
            }
            Err(e) => app.error(format!("Couldn't delete the rules: {e}")),
        }
        confirming.set(None);
    };
    let (sets, edited) = presets();

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "Rules" }
                p { class: "muted", "Games already started keep the rules they began with." }
            }
            div { class: "columns",
                for rules in sets {
                    div { key: "{rules.id}", class: "card",
                        div { class: "card-title",
                            h2 { "{rules.name}" }
                            if rules.builtin {
                                span { class: "tag",
                                    {if edited.contains(&rules.id) { "Built in · edited" } else { "Built in" }}
                                }
                            }
                        }
                        p { class: "muted", "{summary(&rules)}" }
                        if !rules.notes.is_empty() {
                            p { class: "faint", "{rules.notes}" }
                        }
                        div { class: "row",
                            Link { class: "button primary", to: Route::RuleEditor { id: rules.id.clone() }, "Edit" }
                            button {
                                onclick: {
                                    let rules = rules.clone();
                                    move |_| duplicate(rules.clone())
                                },
                                "Duplicate"
                            }
                            if !rules.builtin {
                                if confirming() == Some(rules.id.clone()) {
                                    span { class: "error", "Delete these rules?" }
                                    button {
                                        class: "danger",
                                        onclick: {
                                            let id = rules.id.clone();
                                            move |_| delete(id.clone())
                                        },
                                        "Delete"
                                    }
                                    button { class: "ghost", onclick: move |_| confirming.set(None), "Keep" }
                                } else {
                                    button {
                                        class: "ghost",
                                        onclick: {
                                            let id = rules.id.clone();
                                            move |_| confirming.set(Some(id.clone()))
                                        },
                                        "Delete…"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

```

- [ ] **Step 4: The rule editor.** In `apps/dioxus/src/screens/rule_editor.rs`:

Change the module doc to:

```rust
//! Rule editor: every `RuleSet` field, with the core's problems shown next
//! to the section they belong to (spec §3.1, §8.8). A built-in keeps its
//! name, has no Delete, and can be reset to the app's rules once edited
//! (rules-and-stats spec §5.2).
```

After `let mut conflict = use_signal(|| None::<ConflictKind>);` add:

```rust
    // "Reset to default" asks first.
    let mut confirm_reset = use_signal(|| false);
```

Replace

```rust
    let loaded = stored.read().clone();
    let saved = match loaded {
        Ok(loaded) => loaded.value,
```

with

```rust
    let loaded = stored.read().clone();
    let (saved, revision) = match loaded {
        Ok(loaded) => (loaded.value, loaded.revision),
```

After `let rules = draft();` add:

```rust
    let builtin = saved.builtin;
    // Only an edited built-in has a file (its override) to reset.
    let can_reset = builtin && !revision.is_absent();
```

After the `let mine = move |_| { … };` closure add:

```rust
    // Remove the override and show the app's own rules.
    let reset = move |_: MouseEvent| {
        confirm_reset.set(false);
        let id = draft.peek().id.clone();
        let store = app.store();
        match store
            .reset_builtin_preset(&id)
            .and_then(|()| store.load_preset(&id))
        {
            Ok(loaded) => {
                draft.set(loaded.value.clone());
                stored.set(Ok(loaded));
                app.info("Back to the app's rules.");
            }
            Err(e) => app.error(format!("Couldn't reset the rules: {e}")),
        }
    };
```

Replace the name field

```rust
                label { class: "field",
                    "Name"
                    input { value: "{rules.name}", oninput: move |e| draft.write().name = e.value() }
                }
                Problems { messages: messages(&errors, RulesField::Name) }
```

with

```rust
                label { class: "field",
                    "Name"
                    input { value: "{rules.name}", readonly: builtin, oninput: move |e| draft.write().name = e.value() }
                }
                if builtin {
                    p { class: "faint", "Built-in rules keep their name. Duplicate them to make a set of your own." }
                }
                Problems { messages: messages(&errors, RulesField::Name) }
```

and after the notes `label { class: "field", "Notes (shown while scoring; not enforced)" textarea { … } }` (still inside the "Name and notes" section) add:

```rust
                if can_reset {
                    div { class: "row",
                        if confirm_reset() {
                            span { class: "error", "Reset {saved.name} to the app's rules? Your changes to it are lost." }
                            button { class: "danger", onclick: reset, "Reset" }
                            button { class: "ghost", onclick: move |_| confirm_reset.set(false), "Keep my changes" }
                        } else {
                            button { onclick: move |_| confirm_reset.set(true), "Reset to default" }
                        }
                    }
                }
```

Replace the end of the Scoring section

```rust
                    ValueField { label: "Going down first bonus", value: rules.going_down_first_bonus, on_change: move |n| draft.write().going_down_first_bonus = n }
                }
            }
```

with

```rust
                    ValueField { label: "Going down first bonus", value: rules.going_down_first_bonus, on_change: move |n| draft.write().going_down_first_bonus = n }
                }
                h3 { "Black 3 meld bonus" }
                p { class: "muted",
                    "For black 3s melded when going out, three or four at a time; their card points are added too. "
                    "A count worth 0 can't be melded. 0 and 0 turns the meld off."
                }
                div { class: "score-grid",
                    ValueField { label: "3 black 3s", value: rules.black_three_meld.three, on_change: move |n| draft.write().black_three_meld.three = n }
                    ValueField { label: "4 black 3s", value: rules.black_three_meld.four, on_change: move |n| draft.write().black_three_meld.four = n }
                }
            }
```

In `apps/dioxus/src/routes.rs`, change `        /// Custom presets only; built-ins are duplicated, not edited.` to `        /// Any rule set; a built-in keeps its name and can be reset.`

- [ ] **Step 5: Run the tests.**

Run: `cargo test -p hkf-dioxus`
Expected: all PASS (including `new_game_lists_both_presets_and_seats`, which still goes through `list_presets`).

Run: `cargo test --workspace`
Expected: all PASS.

- [ ] **Step 6: Commit.**

```bash
git add apps/dioxus/src/screens/mod.rs apps/dioxus/src/screens/rules.rs apps/dioxus/src/screens/rule_editor.rs apps/dioxus/src/routes.rs
git commit -m "feat(dioxus): edit and reset built-in rules, black-3 bonuses in the editor"
```

---

### Task 9: Smoke test

**Files:**
- Modify: `docs/smoke-test.md`

- [ ] **Step 1: Update the items this changes.** In `docs/smoke-test.md`:

In item 15, replace `Stats list finished games only; the rules filter narrows them.` with `Stats list finished games only (item 25 covers the tables).`

In item 16, replace `**Rules:** built-ins have only Duplicate.` with `**Rules:** every rule set has Edit and Duplicate; only custom ones have Delete….`

- [ ] **Step 2: Append the new items** after item 22:

```markdown
23. **Edit a built-in:** Rules › Hand & Foot › Edit: the name can't be changed, there's no
    Delete and no "Reset to default" yet. Set "Going out bonus" to 150 and save: Rules tags it
    "Built in · edited". New Game offers Hand & Foot; score a round where a team goes out:
    "Went out (+150)". Back in the editor, "Reset to default" asks "Reset Hand & Foot to the
    app's rules? Your changes to it are lost."; "Keep my changes" cancels, "Reset" puts the
    bonus back to 100 and Rules shows plain "Built in". The game just played still has +150
    (it keeps its own copy of the rules).
24. **Black 3s and going down first:** start a Hand & Foot game. Score Round shows "Went down
    first (+100)" and "Black 3s melded going out" with None · 3 (+100) · 4 (+200) and the hint
    about card points. Pick 3 for a team that didn't go out: "Only the team that goes out can
    meld black 3s." appears under the control (only there) and Save is disabled. Tick "Went
    out" for that team with only a clean book: "needs: Dirty book". Add a dirty book: Save is
    enabled and the column shows "Black 3s +115". Save: the summary card says "Black 3s +115",
    and on the scoreboard hovering that round's cell says "Includes black 3s +115". Duplicate
    Hand & Foot, set both black-3 bonuses and the going-down-first bonus to 0, and start a game
    with the copy: no black-3 control, and "Went down first" with no bonus.
25. **Stats tables:** with finished games of both types (more of one), Players & Stats opens
    on the most-played type. The player table has Total, Avg game, Avg round, Went out, Down
    first and one column per book type (5s and 7s for Hand, Knee & Foot); "Teams" below lists
    each pair once even if they used different team names. "All games" shows a single Books
    column instead. The choice stays while moving around the app and resets on restart.
    Narrow the window: both tables scroll sideways.
```

- [ ] **Step 3: Commit.**

```bash
git add docs/smoke-test.md
git commit -m "docs: smoke test for rule defaults, black-3 meld, editable built-ins and stats"
```

---

## Done when

- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` pass.
- `crates/hkf-core/tests/format_v1.rs` and `crates/hkf-core/tests/fixtures/` are unchanged from `master` (`git diff master --stat -- crates/hkf-core/tests/format_v1.rs crates/hkf-core/tests/fixtures` is empty) and pass.
- `HKF_SNAPSHOT_DIR=$(mktemp -d) cargo test -p hkf-dioxus write_snapshots -- --ignored` passes.
- Smoke test items 23–25 pass on macOS.
