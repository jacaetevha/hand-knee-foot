# Dioxus app, part 2 (History, Players & Stats, Rules, Themes, Settings) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish the Dioxus app: History, Players & Stats, the Rules list and editor, the Themes manager with live previews and upload, and Settings, plus the core follow-ups they need (`RuleSet::validate_all`, a structured `BookError`).

**Architecture:** Same layers as part 1: plain-Rust `model` modules (unit-tested), small `components`, one module per screen under `screens`, routed by `routes::Route`, tested by rendering the app at a URL over a temp store. Every roster and theme change goes through `AppState` (`change_roster`, `switch_theme`) so open screens never show stale data. Theme previews are `<iframe srcdoc>` documents that receive the theme's CSS as text, never as markup.

**Tech Stack:** Rust 2024 (MSRV 1.89), Dioxus 0.7.10 (`desktop`, `router`), dioxus-ssr 0.7.10 (tests), uuid 1 (new book-type ids), chrono, tempfile (tests).

**Spec:** `docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md` (§3.1, §6, §7, §8.1, §8.6–§8.10, §10 follow-ups). Builds on part 1 (`docs/superpowers/plans/2026-12-02-dioxus-app-part1.md`), already on `master`.

---

## Before you start

- Work on the plan's branch: `git switch phase2b-dioxus` (it exists; it holds this plan).
- **Linux** needs the webview libraries: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev` (macOS and Windows need nothing extra).
- **New files** are given whole. **Changed files** are given as patches in `diff` blocks, exactly as `git diff` produced them when this plan was replayed on a fresh clone: save a block to a file and run `git apply <file>` (from the repository root), or make the same edits by hand. Apply them in order; each assumes the previous tasks are done.
- Stage files **by explicit path** as each Commit step shows. Never `git add -A` or `git add .`.
- Every task was replayed on its own on a fresh clone: it builds, passes `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and its tests. After the last task, `cargo test --workspace` runs 184 tests.

## Things that will surprise you

- **Part 1's notes still apply** (hooks before early returns, render tests through a `VirtualDom`, SSR escaping, the `Routable` lint, the CSP's `ws://127.0.0.1:*`). See part 1's plan.
- **A closure that calls another `move` closure is `FnMut`**: declare the inner one `let mut` (`let mut delete = move |id| ...`), or rustc says "cannot borrow as mutable".
- **Async event handlers** are plain closures returning a future: `onchange: move |e| async move { ... }`. File inputs give `e.files()`, and `FileData::read_string().await`.
- **`<select>`:** mark the chosen `option { selected: ... }`. Dioxus sets `selected` (and `checked`, `value`) as DOM properties, so the shown choice follows the state.
- **Theme previews.** A `srcdoc` iframe is same-origin with the app and inherits its CSP, so its inline script may read `frameElement.getAttribute("data-css")`. Only the real window can prove this works: `examples/live_check.rs` (Task 9) checks it, not the SSR tests.
- **Toasts from a hook initializer are fine** (`list_games` inside `use_hook` / `use_signal`), as part 1's Home already did.

## File map

```
crates/hkf-core/src/
  rules.rs error.rs              validate_all, RulesError::field → RulesField
  book.rs scoring.rs validate.rs BookError (+ field → BookField)
  ids.rs                         FromStr for string ids (preset ids in URLs)
shared/theme/
  base.css                       + nav, history, stats table, editor, theme cards
  preview.html                   sample scoreboard inside theme previews (shared with Tauri later)
apps/dioxus/
  examples/live_check.rs         + theme previews and switching in the real window
  src/
    os.rs                        open a folder in the system file browser
    theme.rs                     + PREVIEW_DOC, apply_theme
    state.rs                     + change_roster, active_theme, switch_theme
    app.rs routes.rs             + nav bar, the new routes
    model/  history.rs stats.rs rules_form.rs (new); players.rs (+ change); setup.rs (+ team keys)
    components/inputs.rs         + SignedInput, parse_signed
    screens/ mod.rs (+ list_games, list_presets)
      history.rs players.rs rules.rs rule_editor.rs themes.rs settings.rs (new)
      home.rs (+ nav tiles) new_game.rs (keys) score_round.rs (outline what to fix)
```

## Tasks

### Task 1: Core: every rule-set problem at once, each with its field

Spec §10 follow-up. `RuleSet::validate_all()` returns every problem in form order (a repeated one once); `validate()` keeps returning the first. `RulesError::field()` names the part of the rule set each belongs to (`RulesField`), so neither UI maps messages to form fields itself.

**Files:**
- Modify: `crates/hkf-core/src/error.rs`
- Modify: `crates/hkf-core/src/rules.rs`

- [ ] **Step 1: Change `crates/hkf-core/src/error.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/crates/hkf-core/src/error.rs b/crates/hkf-core/src/error.rs
index 57a2844..d514bf3 100644
--- a/crates/hkf-core/src/error.rs
+++ b/crates/hkf-core/src/error.rs
@@ -47,6 +47,46 @@ pub enum RulesError {
     ZeroRequiredBooks(String),
 }
 
+impl RulesError {
+    /// The rule-editor field (or section) this problem belongs to.
+    pub fn field(&self) -> RulesField {
+        match self {
+            RulesError::EmptyName => RulesField::Name,
+            RulesError::NoRounds
+            | RulesError::FirstRoundOptional
+            | RulesError::OptionalBeforeRequired(_) => RulesField::Rounds,
+            RulesError::NoPiles | RulesError::DuplicatePile => RulesField::Piles,
+            RulesError::BookSizeTooSmall => RulesField::BookSize,
+            RulesError::TooManyWildsAllowed => RulesField::MaxWildsInDirty,
+            RulesError::UnnamedBookType
+            | RulesError::DuplicateBookType(_)
+            | RulesError::WrongKindCount { .. }
+            | RulesError::MultipleWild => RulesField::BookTypes,
+            RulesError::SpecialRankNotSpecial { .. }
+            | RulesError::DuplicateSpecialRank(_)
+            | RulesError::UnmappedSpecialType(_) => RulesField::SpecialRanks,
+            RulesError::UnknownRequiredBook(_)
+            | RulesError::DuplicateRequiredBook(_)
+            | RulesError::ZeroRequiredBooks(_) => RulesField::RequiredBooks,
+        }
+    }
+}
+
+/// Which part of a `RuleSet` a `RulesError` points at, so both UIs can put
+/// the message next to the right control.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
+#[serde(rename_all = "snake_case")]
+pub enum RulesField {
+    Name,
+    Rounds,
+    Piles,
+    BookSize,
+    MaxWildsInDirty,
+    BookTypes,
+    SpecialRanks,
+    RequiredBooks,
+}
+
 /// Which part of a round entry a validation issue points at.
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 #[serde(tag = "kind", rename_all = "snake_case")]
```

- [ ] **Step 2: Change `crates/hkf-core/src/rules.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/crates/hkf-core/src/rules.rs b/crates/hkf-core/src/rules.rs
index 3c01718..edf4b9a 100644
--- a/crates/hkf-core/src/rules.rs
+++ b/crates/hkf-core/src/rules.rs
@@ -103,52 +103,68 @@ pub struct RuleSet {
 }
 
 impl RuleSet {
-    /// Check every invariant in spec §3.1.
+    /// Check every invariant in spec §3.1; the first problem found.
     pub fn validate(&self) -> Result<(), RulesError> {
-        if self.name.trim().is_empty() {
-            return Err(RulesError::EmptyName);
+        match self.validate_all().into_iter().next() {
+            Some(error) => Err(error),
+            None => Ok(()),
         }
-        if self.rounds.is_empty() {
-            return Err(RulesError::NoRounds);
+    }
+
+    /// Every problem at once, in form order, so an editor can show each one
+    /// next to its field (`RulesError::field`). Empty means valid.
+    pub fn validate_all(&self) -> Vec<RulesError> {
+        let mut errors = Vec::new();
+        let mut report = |error: RulesError| {
+            if !errors.contains(&error) {
+                errors.push(error);
+            }
+        };
+
+        if self.name.trim().is_empty() {
+            report(RulesError::EmptyName);
         }
-        if self.rounds[0].optional {
-            return Err(RulesError::FirstRoundOptional);
+        match self.rounds.first() {
+            None => report(RulesError::NoRounds),
+            Some(first) if first.optional => report(RulesError::FirstRoundOptional),
+            Some(_) => {}
         }
         let mut seen_optional = false;
         for (i, round) in self.rounds.iter().enumerate() {
             if round.optional {
                 seen_optional = true;
             } else if seen_optional {
-                return Err(RulesError::OptionalBeforeRequired(i + 1));
+                report(RulesError::OptionalBeforeRequired(i + 1));
+                break;
             }
         }
         if self.piles.is_empty() {
-            return Err(RulesError::NoPiles);
+            report(RulesError::NoPiles);
         }
         let mut piles = HashSet::new();
         if !self.piles.iter().all(|p| piles.insert(*p)) {
-            return Err(RulesError::DuplicatePile);
+            report(RulesError::DuplicatePile);
         }
         if self.book_size < 3 {
-            return Err(RulesError::BookSizeTooSmall);
+            report(RulesError::BookSizeTooSmall);
         }
         if self.max_wilds_in_dirty >= self.book_size {
-            return Err(RulesError::TooManyWildsAllowed);
+            report(RulesError::TooManyWildsAllowed);
         }
 
         let mut ids = HashSet::new();
         for book in &self.book_types {
             if book.id.as_str().trim().is_empty() || book.label.trim().is_empty() {
-                return Err(RulesError::UnnamedBookType);
+                report(RulesError::UnnamedBookType);
             }
             if !ids.insert(&book.id) {
-                return Err(RulesError::DuplicateBookType(book.id.to_string()));
+                report(RulesError::DuplicateBookType(book.id.to_string()));
             }
         }
         for kind in [BookKind::Clean, BookKind::Dirty] {
             let found = self.book_types.iter().filter(|b| b.kind == kind).count();
             if found != 1 {
-                return Err(RulesError::WrongKindCount {
+                report(RulesError::WrongKindCount {
                     kind: kind.label().to_string(),
                     found,
                 });
@@ -161,7 +177,7 @@ impl RuleSet {
             .count()
             > 1
         {
-            return Err(RulesError::MultipleWild);
+            report(RulesError::MultipleWild);
         }
 
         let mut ranks = HashSet::new();
@@ -170,13 +186,13 @@ impl RuleSet {
                 .book_type(&special.book_type)
                 .is_some_and(|b| b.kind == BookKind::Special);
             if !is_special {
-                return Err(RulesError::SpecialRankNotSpecial {
+                report(RulesError::SpecialRankNotSpecial {
                     rank: special.rank.label().to_string(),
                     book_type: special.book_type.to_string(),
                 });
             }
             if !ranks.insert(special.rank) {
-                return Err(RulesError::DuplicateSpecialRank(
+                report(RulesError::DuplicateSpecialRank(
                     special.rank.label().to_string(),
                 ));
             }
@@ -187,23 +203,23 @@ impl RuleSet {
             .filter(|b| b.kind == BookKind::Special)
         {
             if !self.special_ranks.iter().any(|s| s.book_type == book.id) {
-                return Err(RulesError::UnmappedSpecialType(book.id.to_string()));
+                report(RulesError::UnmappedSpecialType(book.id.to_string()));
             }
         }
         let mut required_ids = HashSet::new();
         for required in &self.required_books {
             let id = required.book_type.to_string();
             if self.book_type(&required.book_type).is_none() {
-                return Err(RulesError::UnknownRequiredBook(id));
+                report(RulesError::UnknownRequiredBook(id.clone()));
             }
             if !required_ids.insert(&required.book_type) {
-                return Err(RulesError::DuplicateRequiredBook(id));
+                report(RulesError::DuplicateRequiredBook(id.clone()));
             }
             if required.count == 0 {
-                return Err(RulesError::ZeroRequiredBooks(id));
+                report(RulesError::ZeroRequiredBooks(id));
             }
         }
-        Ok(())
+        errors
     }
 
     pub fn book_type(&self, id: &BookTypeId) -> Option<&BookType> {
@@ -241,6 +257,7 @@ impl RuleSet {
 #[cfg(test)]
 mod tests {
     use super::*;
+    use crate::error::RulesField;
     use crate::presets::{hand_and_foot, hand_knee_and_foot};
 
     #[test]
@@ -367,6 +384,35 @@ mod tests {
         );
     }
 
+    #[test]
+    fn validate_all_reports_every_problem_with_its_field() {
+        let mut rules = hand_knee_and_foot();
+        assert!(rules.validate_all().is_empty());
+        rules.name = " ".into();
+        rules.book_size = 2;
+        rules.required_books[0].count = 0;
+        let errors = rules.validate_all();
+        assert_eq!(
+            errors.iter().map(RulesError::field).collect::<Vec<_>>(),
+            [
+                RulesField::Name,
+                RulesField::BookSize,
+                RulesField::MaxWildsInDirty,
+                RulesField::RequiredBooks,
+            ]
+        );
+        // `validate` still gives the first one.
+        assert_eq!(rules.validate(), Err(RulesError::EmptyName));
+    }
+
+    #[test]
+    fn validate_all_reports_a_repeated_problem_once() {
+        let mut rules = hand_and_foot();
+        rules.book_types[0].label = String::new();
+        rules.book_types[1].label = String::new();
+        assert_eq!(rules.validate_all(), [RulesError::UnnamedBookType]);
+    }
+
     #[test]
     fn lookups() {
         let hkf = hand_knee_and_foot();
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p hkf-core --lib rules::`
Expected: all pass, 16 in total across the test binaries it runs.

- [ ] **Step 4: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 5: Commit**

```bash
git add crates/hkf-core/src/error.rs crates/hkf-core/src/rules.rs
git commit -m "feat(core): validate_all and a field for every rules error"
```

### Task 2: Core: a structured BookError; Score Round outlines what to fix

Spec §10 follow-up. `evaluate_book` now returns `BookError` (same messages as before) with `field()`: the face or the 2s / Jokers counts. It is serialized with a `code` tag (`kind` would clash with `NoBookOfKind`'s field). Score Round outlines that control in red.

**Files:**
- Modify: `crates/hkf-core/src/book.rs`
- Modify: `crates/hkf-core/src/scoring.rs`
- Modify: `crates/hkf-core/src/validate.rs`
- Modify: `apps/dioxus/src/screens/score_round.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Change `crates/hkf-core/src/book.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/crates/hkf-core/src/book.rs b/crates/hkf-core/src/book.rs
index 5be3ee3..97213bf 100644
--- a/crates/hkf-core/src/book.rs
+++ b/crates/hkf-core/src/book.rs
@@ -1,6 +1,7 @@
 //! Books entered by face: the app derives the type and sums the card values.
 
 use serde::{Deserialize, Serialize};
+use thiserror::Error;
 
 use crate::cards::Rank;
 use crate::ids::BookTypeId;
@@ -62,50 +63,90 @@ pub struct BookValue {
     pub total: Points,
 }
 
-/// Derive a book's type and value (spec §4.2). `Err` holds a human-readable reason.
-pub fn evaluate_book(rules: &RuleSet, book: &BookEntry) -> Result<BookValue, String> {
+/// Why a book is not valid. `field` says which control to highlight.
+// Tagged `code`, not `kind`: `NoBookOfKind` has a `kind` field.
+#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
+#[serde(tag = "code", rename_all = "snake_case")]
+pub enum BookError {
+    #[error("these rules have no wild-card book")]
+    NoWildBook,
+    /// Only reachable with rules that fail `RuleSet::validate`.
+    #[error("these rules have no {} book", .kind.label())]
+    NoBookOfKind { kind: BookKind },
+    #[error("a wild-card book needs exactly {needed} wild cards (has {found})")]
+    WrongWildCount { needed: u32, found: u32 },
+    #[error("a {r} book needs at least one natural {r}", r = .rank.label())]
+    NoNatural { rank: Rank },
+    #[error("a {label} book cannot contain wild cards")]
+    WildsNotAllowed { label: String },
+    #[error("a book may contain at most {max} wild cards")]
+    TooManyWilds { max: u32 },
+}
+
+/// The part of a book entry a `BookError` is about.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(rename_all = "snake_case")]
+pub enum BookField {
+    /// The rank or Wild chosen for the book.
+    Face,
+    /// The 2s and Jokers counts.
+    Wilds,
+}
+
+impl BookError {
+    pub fn field(&self) -> BookField {
+        match self {
+            BookError::NoWildBook | BookError::NoBookOfKind { .. } => BookField::Face,
+            BookError::WrongWildCount { .. }
+            | BookError::NoNatural { .. }
+            | BookError::WildsNotAllowed { .. }
+            | BookError::TooManyWilds { .. } => BookField::Wilds,
+        }
+    }
+}
+
+/// Derive a book's type and value (spec §4.2).
+pub fn evaluate_book(rules: &RuleSet, book: &BookEntry) -> Result<BookValue, BookError> {
     let size = u32::from(rules.book_size);
     let max_wilds = u32::from(rules.max_wilds_in_dirty);
     let wilds = book.wilds();
+    let of_kind = |kind| {
+        rules
+            .book_type_of_kind(kind)
+            .ok_or(BookError::NoBookOfKind { kind })
+    };
 
     let (book_type, naturals, rank_value) = match book.face {
         BookFace::Wild => {
             let book_type = rules
                 .book_type_of_kind(BookKind::Wild)
-                .ok_or("these rules have no wild-card book")?;
+                .ok_or(BookError::NoWildBook)?;
             if wilds != size {
-                return Err(format!(
-                    "a wild-card book needs exactly {size} wild cards (has {wilds})"
-                ));
+                return Err(BookError::WrongWildCount {
+                    needed: size,
+                    found: wilds,
+                });
             }
             (book_type, 0, 0)
         }
         BookFace::Rank(rank) => {
             if wilds >= size {
-                return Err(format!(
-                    "a {r} book needs at least one natural {r}",
-                    r = rank.label()
-                ));
+                return Err(BookError::NoNatural { rank });
             }
             let book_type = if let Some(special) = rules.special_type_for(rank) {
                 if wilds > 0 && !special.allow_wilds {
-                    return Err(format!(
-                        "a {} book cannot contain wild cards",
-                        special.label
-                    ));
+                    return Err(BookError::WildsNotAllowed {
+                        label: special.label.clone(),
+                    });
                 }
                 special
             } else if wilds == 0 {
-                rules
-                    .book_type_of_kind(BookKind::Clean)
-                    .ok_or("these rules have no clean book")?
+                of_kind(BookKind::Clean)?
             } else {
-                rules
-                    .book_type_of_kind(BookKind::Dirty)
-                    .ok_or("these rules have no dirty book")?
+                of_kind(BookKind::Dirty)?
             };
             if wilds > max_wilds {
-                return Err(format!("a book may contain at most {max_wilds} wild cards"));
+                return Err(BookError::TooManyWilds { max: max_wilds });
             }
             (book_type, size - wilds, rules.card_values.rank_value(rank))
         }
@@ -134,6 +175,15 @@ mod tests {
         evaluate_book(rules, &book).unwrap().total
     }
 
+    #[test]
+    fn book_errors_serialize_with_a_code() {
+        let json = serde_json::to_value(BookError::TooManyWilds { max: 3 }).unwrap();
+        assert_eq!(
+            json,
+            serde_json::json!({ "code": "too_many_wilds", "max": 3 })
+        );
+    }
+
     #[test]
     fn clean_books() {
         let hf = hand_and_foot();
@@ -157,21 +207,32 @@ mod tests {
     #[test]
     fn dirty_wild_limit() {
         let err = evaluate_book(&hand_and_foot(), &BookEntry::dirty(Rank::King, 3, 1)).unwrap_err();
-        assert!(err.contains("at most 3"), "{err}");
+        assert_eq!(err, BookError::TooManyWilds { max: 3 });
+        assert_eq!(err.field(), BookField::Wilds);
+        assert_eq!(err.to_string(), "a book may contain at most 3 wild cards");
     }
 
     #[test]
     fn rank_book_needs_a_natural() {
         let err = evaluate_book(&hand_and_foot(), &BookEntry::dirty(Rank::King, 4, 3)).unwrap_err();
-        assert!(err.contains("natural"), "{err}");
+        assert_eq!(err, BookError::NoNatural { rank: Rank::King });
+        assert_eq!(err.to_string(), "a K book needs at least one natural K");
     }
 
     #[test]
     fn wild_books() {
         let hkf = hand_knee_and_foot();
         assert_eq!(total(&hkf, BookEntry::wild(4, 3)), 1730); // 1500 + 80 + 150
-        assert!(evaluate_book(&hkf, &BookEntry::wild(4, 2)).is_err());
-        assert!(evaluate_book(&hand_and_foot(), &BookEntry::wild(4, 3)).is_err());
+        assert_eq!(
+            evaluate_book(&hkf, &BookEntry::wild(4, 2)),
+            Err(BookError::WrongWildCount {
+                needed: 7,
+                found: 6
+            })
+        );
+        let err = evaluate_book(&hand_and_foot(), &BookEntry::wild(4, 3)).unwrap_err();
+        assert_eq!(err, BookError::NoWildBook);
+        assert_eq!(err.field(), BookField::Face);
     }
 
     #[test]
@@ -181,7 +242,8 @@ mod tests {
         assert_eq!((v.book_type.as_str(), v.total), ("sevens", 1035));
         assert_eq!(total(&hkf, BookEntry::clean(Rank::Five)), 1035);
         let err = evaluate_book(&hkf, &BookEntry::dirty(Rank::Five, 1, 0)).unwrap_err();
-        assert!(err.contains("cannot contain wild"), "{err}");
+        assert_eq!(err.to_string(), "a 5s book cannot contain wild cards");
+        assert_eq!(err.field(), BookField::Wilds);
         // In Hand & Foot a 7s book is just a clean book.
         assert_eq!(total(&hand_and_foot(), BookEntry::clean(Rank::Seven)), 535);
     }
```

- [ ] **Step 2: Change `crates/hkf-core/src/scoring.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/crates/hkf-core/src/scoring.rs b/crates/hkf-core/src/scoring.rs
index 3530e50..ae157fd 100644
--- a/crates/hkf-core/src/scoring.rs
+++ b/crates/hkf-core/src/scoring.rs
@@ -2,7 +2,7 @@
 
 use serde::{Deserialize, Serialize};
 
-use crate::book::{BookEntry, BookValue, evaluate_book};
+use crate::book::{BookEntry, BookError, BookValue, evaluate_book};
 use crate::ids::TeamId;
 use crate::rules::RuleSet;
 use crate::{Points, pts};
@@ -43,7 +43,7 @@ impl RoundEntry {
 #[serde(tag = "status", rename_all = "snake_case")]
 pub enum BookLine {
     Valid(BookValue),
-    Invalid { error: String },
+    Invalid { error: BookError },
 }
 
 impl BookLine {
```

- [ ] **Step 3: Change `crates/hkf-core/src/validate.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/crates/hkf-core/src/validate.rs b/crates/hkf-core/src/validate.rs
index 4c2662a..174cc01 100644
--- a/crates/hkf-core/src/validate.rs
+++ b/crates/hkf-core/src/validate.rs
@@ -80,8 +80,12 @@ pub fn validate_round(
 
     for entry in entries {
         for (index, book) in entry.books.iter().enumerate() {
-            if let Err(message) = evaluate_book(rules, book) {
-                issues.push(issue(Some(entry.team), Field::Book { index }, message));
+            if let Err(error) = evaluate_book(rules, book) {
+                issues.push(issue(
+                    Some(entry.team),
+                    Field::Book { index },
+                    error.to_string(),
+                ));
             }
         }
         if entry.went_out {
```

- [ ] **Step 4: Change `apps/dioxus/src/screens/score_round.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/score_round.rs b/apps/dioxus/src/screens/score_round.rs
index b794f8a..ed049b9 100644
--- a/apps/dioxus/src/screens/score_round.rs
+++ b/apps/dioxus/src/screens/score_round.rs
@@ -5,7 +5,7 @@ use std::cmp::Ordering;
 
 use chrono::Utc;
 use dioxus::prelude::*;
-use hkf_core::book::{BookEntry, BookFace};
+use hkf_core::book::{BookEntry, BookFace, BookField};
 use hkf_core::cards::Rank;
 use hkf_core::error::{GameError, ValidationIssue};
 use hkf_core::ids::GameId;
@@ -372,20 +372,28 @@ fn BookRow(
             "—".to_string(),
         ),
     };
+    // Outline the control to fix: the face, or the 2s / Jokers steppers.
+    let (face_class, wilds_class) = match &line {
+        BookLine::Invalid { error } if error.field() == BookField::Face => {
+            ("face needs-fix", "wilds")
+        }
+        BookLine::Invalid { .. } => ("face", "wilds needs-fix"),
+        BookLine::Valid(_) => ("face", "wilds"),
+    };
     let message = problem.or(match line {
-        BookLine::Invalid { error } => Some(error),
+        BookLine::Invalid { error } => Some(error.to_string()),
         BookLine::Valid(_) => None,
     });
 
     rsx! {
         div { class: "{class}",
-            div { class: "face", "{face}" }
+            div { class: "{face_class}", "{face}" }
             div { class: "stack",
                 div { class: "kind", "{label}" }
                 if book.face == BookFace::Wild {
                     // A wild book is all wild cards: pick the jokers and the
                     // rest are 2s, so the book always stays full.
-                    div { class: "wilds",
+                    div { class: "{wilds_class}",
                         span { "Jokers " Stepper {
                             value: u32::from(book.jokers),
                             max: book_size,
@@ -399,7 +407,7 @@ fn BookRow(
                         span { class: "faint", "2s: {book.twos}" }
                     }
                 } else {
-                    div { class: "wilds",
+                    div { class: "{wilds_class}",
                         span { "2s " Stepper {
                             value: u32::from(book.twos),
                             max: book_size,
@@ -459,4 +467,32 @@ mod tests {
         let html = render_route(&store, &format!("/game/{}/round/3", game.id));
         assert!(html.contains("can't be scored"), "{html}");
     }
+
+    #[test]
+    fn an_invalid_book_outlines_the_control_to_fix() {
+        use dioxus::prelude::*;
+        use hkf_core::book::{BookEntry, evaluate_book};
+        use hkf_core::cards::Rank;
+        use hkf_core::scoring::BookLine;
+
+        fn root() -> Element {
+            let book = BookEntry::dirty(Rank::King, 3, 1);
+            let error = evaluate_book(&hand_and_foot(), &book).unwrap_err();
+            rsx! {
+                super::BookRow {
+                    kind: None,
+                    book,
+                    line: BookLine::Invalid { error },
+                    problem: None,
+                    book_size: 7,
+                    on_change: |_| {},
+                    on_remove: |_| {},
+                }
+            }
+        }
+        let html = crate::testing::render(root);
+        assert!(html.contains(r#"class="wilds needs-fix""#), "{html}");
+        assert!(html.contains(r#"class="face""#), "{html}");
+        assert!(html.contains("at most 3 wild cards"), "{html}");
+    }
 }
```

- [ ] **Step 5: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index 8e8225a..1c2a99b 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -270,6 +270,9 @@ table.rounds tfoot td { font-weight: 700; border-bottom: none; }
 .book .wilds { display: flex; gap: var(--space-3); flex-wrap: wrap; font-size: var(--text-sm); color: var(--text-muted); }
 .book .value { text-align: right; font-variant-numeric: tabular-nums; }
 .book .kind { font-size: var(--text-xs); color: var(--text-muted); }
+/* The control a book error points at. */
+.book .face.needs-fix { outline: 2px solid var(--danger); outline-offset: 2px; }
+.book .wilds.needs-fix .stepper { border-color: var(--danger); }
 
 .counter-panel { border: 1px dashed var(--border-strong); border-radius: var(--radius-sm); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
 .counter-grid { display: grid; gap: var(--space-2) var(--space-4); align-items: center; }
```

- [ ] **Step 6: Run the tests**

Run: `cargo test -p hkf-core --lib book:: && cargo test -p hkf-dioxus screens::score_round`
Expected: all pass, 11 in total across the test binaries it runs.

- [ ] **Step 7: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 8: Commit**

```bash
git add crates/hkf-core/src/book.rs crates/hkf-core/src/scoring.rs crates/hkf-core/src/validate.rs apps/dioxus/src/screens/score_round.rs shared/theme/base.css
git commit -m "feat(core): structured book errors; score round outlines the control to fix"
```

### Task 3: New Game: stable keys for team drafts

Review follow-up: team inputs were keyed by position, so removing a team moved half-typed search text into the next team's boxes. Each `TeamDraft` now has a `key` that never changes or repeats.

**Files:**
- Modify: `apps/dioxus/src/model/setup.rs`
- Modify: `apps/dioxus/src/screens/new_game.rs`

- [ ] **Step 1: Change `apps/dioxus/src/model/setup.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/model/setup.rs b/apps/dioxus/src/model/setup.rs
index 10df463..faa0825 100644
--- a/apps/dioxus/src/model/setup.rs
+++ b/apps/dioxus/src/model/setup.rs
@@ -23,6 +23,10 @@ pub const MAX_PER_TEAM: usize = 3;
 
 #[derive(Debug, Clone, PartialEq, Eq)]
 pub struct TeamDraft {
+    /// Stable for the life of the draft, unlike the team's position: the UI
+    /// keys each team's inputs by it, so removing a team never moves what
+    /// was typed into another team's boxes.
+    pub key: u64,
     /// Optional; blank means "use the players' names".
     pub name: String,
     pub seats: Vec<Option<PlayerId>>,
@@ -32,6 +36,7 @@ pub struct TeamDraft {
 pub struct NewGameDraft {
     pub preset: Option<PresetId>,
     pub teams: Vec<TeamDraft>,
+    next_key: u64,
 }
 
 impl NewGameDraft {
@@ -39,6 +44,7 @@ impl NewGameDraft {
         let mut draft = Self {
             preset: None,
             teams: Vec::new(),
+            next_key: 0,
         };
         draft.set_layout(teams, per_team);
         draft
@@ -59,14 +65,22 @@ impl NewGameDraft {
         self.teams.iter().all(|t| t.seats.len() == 1)
     }
 
+    /// A team with `seats` empty seats and a key never used before.
+    fn new_team(&mut self, seats: usize) -> TeamDraft {
+        self.next_key += 1;
+        TeamDraft {
+            key: self.next_key,
+            name: String::new(),
+            seats: vec![None; seats],
+        }
+    }
+
     /// Add a team with as many seats as the last one. Up to `MAX_TEAMS`.
     pub fn add_team(&mut self) {
         if self.teams.len() < MAX_TEAMS {
             let seats = self.teams.last().map_or(1, |t| t.seats.len());
-            self.teams.push(TeamDraft {
-                name: String::new(),
-                seats: vec![None; seats],
-            });
+            let team = self.new_team(seats);
+            self.teams.push(team);
         }
     }
 
@@ -88,10 +102,11 @@ impl NewGameDraft {
     pub fn set_layout(&mut self, teams: usize, per_team: usize) {
         let teams = teams.clamp(2, MAX_TEAMS);
         let per_team = per_team.clamp(1, MAX_PER_TEAM);
-        self.teams.resize_with(teams, || TeamDraft {
-            name: String::new(),
-            seats: Vec::new(),
-        });
+        self.teams.truncate(teams);
+        while self.teams.len() < teams {
+            let team = self.new_team(per_team);
+            self.teams.push(team);
+        }
         for team in &mut self.teams {
             team.seats.resize(per_team, None);
         }
@@ -232,6 +247,24 @@ mod tests {
         assert_eq!(two.teams.len(), 2);
     }
 
+    #[test]
+    fn team_keys_are_unique_and_survive_removing_a_team() {
+        let mut draft = NewGameDraft::new(3, 1);
+        let keys: Vec<u64> = draft.teams.iter().map(|t| t.key).collect();
+        draft.remove_team(0);
+        assert_eq!(
+            draft.teams.iter().map(|t| t.key).collect::<Vec<_>>(),
+            keys[1..]
+        );
+        draft.add_team();
+        draft.set_layout(4, 2);
+        let mut all: Vec<u64> = draft.teams.iter().map(|t| t.key).collect();
+        all.sort_unstable();
+        all.dedup();
+        assert_eq!(all.len(), 4, "keys never repeat: {all:?}");
+        assert!(!keys[1..].iter().any(|k| *k == draft.teams[2].key));
+    }
+
     #[test]
     fn seating_a_player_again_moves_them() {
         let (_, p) = roster(&["Jason"]);
```

- [ ] **Step 2: Change `apps/dioxus/src/screens/new_game.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/new_game.rs b/apps/dioxus/src/screens/new_game.rs
index 41782cc..1cbf298 100644
--- a/apps/dioxus/src/screens/new_game.rs
+++ b/apps/dioxus/src/screens/new_game.rs
@@ -131,7 +131,7 @@ pub fn NewGame() -> Element {
                 p { class: "muted", "Type to find someone, or add a new player right here." }
                 div { class: "columns",
                     for (team_index , team) in current.teams.iter().enumerate() {
-                        div { key: "{team_index}", class: "stack",
+                        div { key: "{team.key}", class: "stack",
                             div { class: "stepper-row",
                                 input {
                                     "aria-label": "Team {team_index + 1} name",
@@ -160,7 +160,7 @@ pub fn NewGame() -> Element {
                             }
                             for (seat_index , seat) in team.seats.iter().enumerate() {
                                 PlayerPicker {
-                                    key: "{team_index}-{seat_index}",
+                                    key: "{team.key}-{seat_index}",
                                     label: if individuals { format!("Player {}", team_index + 1) } else { format!("Team {} player {}", team_index + 1, seat_index + 1) },
                                     selected: *seat,
                                     taken: seated.clone(),
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p hkf-dioxus model::setup`
Expected: all pass, 7 in total across the test binaries it runs.

- [ ] **Step 4: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 5: Commit**

```bash
git add apps/dioxus/src/model/setup.rs apps/dioxus/src/screens/new_game.rs
git commit -m "fix(dioxus): key new-game team inputs by a stable id"
```

### Task 4: Routes and navigation for every section

Spec §8.1: History, Players & Stats, Rules (and `/rules/<id>` for the editor), Themes and Settings, linked from a nav bar on every page and as tiles on Home. Preset ids travel in URLs, so string ids get `FromStr`. Listing games and presets moves into `screens::list_games` / `list_presets` (with their toasts), shared by every screen that lists them. The new screens are placeholders, replaced one per task.

**Files:**
- Modify: `crates/hkf-core/src/ids.rs`
- Modify: `apps/dioxus/src/routes.rs`
- Modify: `apps/dioxus/src/app.rs`
- Modify: `apps/dioxus/src/screens/mod.rs`
- Modify: `apps/dioxus/src/screens/home.rs`
- Modify: `apps/dioxus/src/screens/new_game.rs`
- Create: `apps/dioxus/src/screens/history.rs`
- Create: `apps/dioxus/src/screens/players.rs`
- Create: `apps/dioxus/src/screens/rules.rs`
- Create: `apps/dioxus/src/screens/rule_editor.rs`
- Create: `apps/dioxus/src/screens/themes.rs`
- Create: `apps/dioxus/src/screens/settings.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Change `crates/hkf-core/src/ids.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/crates/hkf-core/src/ids.rs b/crates/hkf-core/src/ids.rs
index 94e38f9..95bd0b0 100644
--- a/crates/hkf-core/src/ids.rs
+++ b/crates/hkf-core/src/ids.rs
@@ -62,6 +62,15 @@ macro_rules! string_id {
                 f.write_str(&self.0)
             }
         }
+
+        /// Any text is a valid id here; it can travel in URLs like the uuid ids.
+        impl FromStr for $name {
+            type Err = std::convert::Infallible;
+
+            fn from_str(s: &str) -> Result<Self, Self::Err> {
+                Ok(Self(s.to_string()))
+            }
+        }
     };
 }
 
@@ -96,4 +105,10 @@ mod tests {
         assert_eq!(id.to_string().parse::<GameId>().unwrap(), id);
         assert!("not-a-uuid".parse::<GameId>().is_err());
     }
+
+    #[test]
+    fn string_ids_round_trip_through_strings() {
+        let id = PresetId::new("builtin-hkf");
+        assert_eq!(id.to_string().parse::<PresetId>(), Ok(id));
+    }
 }
```

- [ ] **Step 2: Change `apps/dioxus/src/routes.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/routes.rs b/apps/dioxus/src/routes.rs
index b054fda..40e030f 100644
--- a/apps/dioxus/src/routes.rs
+++ b/apps/dioxus/src/routes.rs
@@ -4,14 +4,20 @@
 #![allow(unreachable_code)]
 
 use dioxus::prelude::*;
-use hkf_core::ids::GameId;
+use hkf_core::ids::{GameId, PresetId};
 
 use crate::app::{NotFound, Shell};
+use crate::screens::history::History;
 use crate::screens::home::Home;
 use crate::screens::new_game::NewGame;
+use crate::screens::players::Players;
 use crate::screens::round_summary::RoundSummary;
+use crate::screens::rule_editor::RuleEditor;
+use crate::screens::rules::Rules;
 use crate::screens::score_round::ScoreRound;
 use crate::screens::scoreboard::Scoreboard;
+use crate::screens::settings::Settings;
+use crate::screens::themes::Themes;
 
 #[derive(Clone, Debug, PartialEq, Routable)]
 #[rustfmt::skip]
@@ -28,6 +34,19 @@ pub enum Route {
         ScoreRound { id: GameId, index: usize },
         #[route("/game/:id/summary/:index")]
         RoundSummary { id: GameId, index: usize },
+        #[route("/history")]
+        History {},
+        #[route("/players")]
+        Players {},
+        #[route("/rules")]
+        Rules {},
+        /// Custom presets only; built-ins are duplicated, not edited.
+        #[route("/rules/:id")]
+        RuleEditor { id: PresetId },
+        #[route("/themes")]
+        Themes {},
+        #[route("/settings")]
+        Settings {},
         #[route("/:..segments")]
         NotFound { segments: Vec<String> },
 }
```

- [ ] **Step 3: Change `apps/dioxus/src/app.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/app.rs b/apps/dioxus/src/app.rs
index 539a477..4742ea5 100644
--- a/apps/dioxus/src/app.rs
+++ b/apps/dioxus/src/app.rs
@@ -22,6 +22,12 @@ pub fn App() -> Element {
 #[component]
 pub fn Shell() -> Element {
     let app = use_app();
+    // Editing screens have their own Cancel, which asks before discarding;
+    // a nav link there would drop the edits in one click.
+    let editing = matches!(
+        use_route::<Route>(),
+        Route::ScoreRound { .. } | Route::RuleEditor { .. }
+    );
     // Theme CSS goes in as the text of a <style> element (never parsed as
     // HTML), so `</style` in a theme couldn't escape it even if it got past
     // the core's check (spec §7).
@@ -41,6 +47,13 @@ pub fn Shell() -> Element {
                     "Hand, Knee & Foot"
                 }
                 div { class: "spacer" }
+                if !editing {
+                    nav { class: "topnav", "aria-label": "Main",
+                        for (label, route) in nav_links() {
+                            Link { to: route, active_class: "active", "{label}" }
+                        }
+                    }
+                }
             }
             Outlet::<Route> {}
             Toasts {}
@@ -48,6 +61,17 @@ pub fn Shell() -> Element {
     }
 }
 
+/// Every screen you can reach from anywhere (spec §8.1).
+pub fn nav_links() -> [(&'static str, Route); 5] {
+    [
+        ("History", Route::History {}),
+        ("Players & Stats", Route::Players {}),
+        ("Rules", Route::Rules {}),
+        ("Themes", Route::Themes {}),
+        ("Settings", Route::Settings {}),
+    ]
+}
+
 #[component]
 fn Toasts() -> Element {
     let mut app = use_app();
@@ -79,7 +103,9 @@ pub fn NotFound(segments: Vec<String>) -> Element {
 
 #[cfg(test)]
 mod tests {
-    use crate::testing::{render_route, temp_store};
+    use hkf_core::presets::hand_and_foot;
+
+    use crate::testing::{render_route, saved_game, temp_store};
 
     #[test]
     fn unknown_pages_fail_gently() {
@@ -87,4 +113,26 @@ mod tests {
         let html = render_route(&store, "/no/such/page");
         assert!(html.contains("Nothing here"), "{html}");
     }
+
+    #[test]
+    fn editing_screens_hide_the_nav_so_edits_are_not_dropped() {
+        let (_dir, store) = temp_store();
+        let game = saved_game(&store, hand_and_foot());
+        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
+        assert!(!html.contains(r#"href="/history""#), "{html}");
+        let html = render_route(&store, &format!("/game/{}", game.id));
+        assert!(html.contains(r#"href="/history""#), "{html}");
+    }
+
+    #[test]
+    fn every_page_links_to_every_section() {
+        let (_dir, store) = temp_store();
+        let html = render_route(&store, "/no/such/page");
+        for path in ["/history", "/players", "/rules", "/themes", "/settings"] {
+            assert!(
+                html.contains(&format!(r#"href="{path}""#)),
+                "{path}: {html}"
+            );
+        }
+    }
 }
```

- [ ] **Step 4: Change `apps/dioxus/src/screens/mod.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/mod.rs b/apps/dioxus/src/screens/mod.rs
index d529476..66d205d 100644
--- a/apps/dioxus/src/screens/mod.rs
+++ b/apps/dioxus/src/screens/mod.rs
@@ -1,21 +1,78 @@
 //! One module per screen (spec §8), plus what the game screens share.
 
+pub mod history;
 pub mod home;
 pub mod new_game;
+pub mod players;
 pub mod round_summary;
+pub mod rule_editor;
+pub mod rules;
 pub mod score_round;
 pub mod scoreboard;
+pub mod settings;
+pub mod themes;
 
 use dioxus::prelude::*;
 use hkf_core::error::GameError;
 use hkf_core::game::Game;
 use hkf_core::ids::GameId;
+use hkf_core::rules::RuleSet;
 
 use crate::app::Route;
 use crate::components::conflict::{ConflictDialog, ConflictKind};
 use crate::model::session::{GameSession, SessionError};
 use crate::state::{AppState, use_app};
 
+/// Every saved game, with toasts for files that were set aside or are from a
+/// newer app (the "newer" notice once per run). Never fails: an error is a
+/// toast and an empty list.
+pub fn list_games(app: &mut AppState) -> Vec<Game> {
+    match app.store().list_games() {
+        Ok(listing) => {
+            for file in &listing.quarantined {
+                app.error(format!(
+                    "A saved game was unreadable and was set aside as {file}."
+                ));
+            }
+            if !listing.newer.is_empty() && !*app.warned_newer_games.peek() {
+                app.warned_newer_games.set(true);
+                app.error(format!(
+                    "{} saved game(s) are from a newer version of the app and are hidden.",
+                    listing.newer.len()
+                ));
+            }
+            listing
+                .items
+                .into_iter()
+                .map(|loaded| loaded.value)
+                .collect()
+        }
+        Err(e) => {
+            app.error(format!("Couldn't list saved games: {e}"));
+            Vec::new()
+        }
+    }
+}
+
+/// Built-in and custom rule sets, with a toast for any file set aside. On
+/// error, the built-ins alone (they need no files).
+pub fn list_presets(app: &mut AppState) -> Vec<RuleSet> {
+    match app.store().list_presets() {
+        Ok(listing) => {
+            for file in &listing.quarantined {
+                app.error(format!(
+                    "A rule set was unreadable and was set aside as {file}."
+                ));
+            }
+            listing.items
+        }
+        Err(e) => {
+            app.error(format!("Couldn't list rule sets: {e}"));
+            hkf_core::presets::builtin_presets()
+        }
+    }
+}
+
 /// A game screen's state: the loaded session (or why it couldn't load) and
 /// a save waiting on the conflict dialog.
 #[derive(Clone, Copy)]
```

- [ ] **Step 5: Change `apps/dioxus/src/screens/home.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/home.rs b/apps/dioxus/src/screens/home.rs
index ff20d9b..22b3865 100644
--- a/apps/dioxus/src/screens/home.rs
+++ b/apps/dioxus/src/screens/home.rs
@@ -3,39 +3,16 @@
 use dioxus::prelude::*;
 use hkf_core::game::Game;
 
-use crate::app::Route;
+use crate::app::{Route, nav_links};
 use crate::model::format;
 use crate::model::session::{latest_in_progress, round_progress, team_label};
+use crate::screens::list_games;
 use crate::state::use_app;
 
 #[component]
 pub fn Home() -> Element {
     let mut app = use_app();
-    let games = use_hook(move || match app.store().list_games() {
-        Ok(listing) => {
-            for file in &listing.quarantined {
-                app.error(format!(
-                    "A saved game was unreadable and was set aside as {file}."
-                ));
-            }
-            if !listing.newer.is_empty() && !*app.warned_newer_games.peek() {
-                app.warned_newer_games.set(true);
-                app.error(format!(
-                    "{} saved game(s) are from a newer version of the app and are hidden.",
-                    listing.newer.len()
-                ));
-            }
-            listing
-                .items
-                .into_iter()
-                .map(|loaded| loaded.value)
-                .collect::<Vec<Game>>()
-        }
-        Err(e) => {
-            app.error(format!("Couldn't list saved games: {e}"));
-            Vec::new()
-        }
-    });
+    let games = use_hook(move || list_games(&mut app));
     let resume = latest_in_progress(&games).cloned();
 
     rsx! {
@@ -59,6 +36,11 @@ pub fn Home() -> Element {
                     }
                 }
             }
+            nav { class: "row nav-tiles", "aria-label": "More",
+                for (label, route) in nav_links() {
+                    Link { class: "button", to: route, "{label}" }
+                }
+            }
         }
     }
 }
```

- [ ] **Step 6: Change `apps/dioxus/src/screens/new_game.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/new_game.rs b/apps/dioxus/src/screens/new_game.rs
index 1cbf298..98051f0 100644
--- a/apps/dioxus/src/screens/new_game.rs
+++ b/apps/dioxus/src/screens/new_game.rs
@@ -10,26 +10,14 @@ use crate::components::player_picker::PlayerPicker;
 use crate::model::session::GameSession;
 use crate::model::setup::{LAYOUTS, MAX_PER_TEAM, MAX_TEAMS, NewGameDraft};
 use crate::routes::Route;
+use crate::screens::list_presets;
 use crate::state::use_app;
 
 #[component]
 pub fn NewGame() -> Element {
     let mut app = use_app();
     let nav = use_navigator();
-    let presets: Vec<RuleSet> = use_hook(move || match app.store().list_presets() {
-        Ok(listing) => {
-            for file in &listing.quarantined {
-                app.error(format!(
-                    "A rule set was unreadable and was set aside as {file}."
-                ));
-            }
-            listing.items
-        }
-        Err(e) => {
-            app.error(format!("Couldn't list rule sets: {e}"));
-            hkf_core::presets::builtin_presets()
-        }
-    });
+    let presets: Vec<RuleSet> = use_hook(move || list_presets(&mut app));
     let mut draft = use_signal(|| {
         let mut draft = NewGameDraft::new(2, 2);
         draft.preset = presets.first().map(|p| p.id.clone());
```

- [ ] **Step 7: Create `apps/dioxus/src/screens/history.rs` with exactly this**

```rust
//! Placeholder until Task 5.

use dioxus::prelude::*;

#[component]
pub fn History() -> Element {
    rsx! {
        main { class: "page", h1 { "History" } }
    }
}
```

- [ ] **Step 8: Create `apps/dioxus/src/screens/players.rs` with exactly this**

```rust
//! Placeholder until Task 6.

use dioxus::prelude::*;

#[component]
pub fn Players() -> Element {
    rsx! {
        main { class: "page", h1 { "Players & Stats" } }
    }
}
```

- [ ] **Step 9: Create `apps/dioxus/src/screens/rules.rs` with exactly this**

```rust
//! Placeholder until Task 7.

use dioxus::prelude::*;

#[component]
pub fn Rules() -> Element {
    rsx! {
        main { class: "page", h1 { "Rules" } }
    }
}
```

- [ ] **Step 10: Create `apps/dioxus/src/screens/rule_editor.rs` with exactly this**

```rust
//! Placeholder until Task 8.

use dioxus::prelude::*;
use hkf_core::ids::PresetId;

#[component]
pub fn RuleEditor(id: PresetId) -> Element {
    rsx! {
        main { class: "page", h1 { "Edit rules" } }
    }
}
```

- [ ] **Step 11: Create `apps/dioxus/src/screens/themes.rs` with exactly this**

```rust
//! Placeholder until Task 9.

use dioxus::prelude::*;

#[component]
pub fn Themes() -> Element {
    rsx! {
        main { class: "page", h1 { "Themes" } }
    }
}
```

- [ ] **Step 12: Create `apps/dioxus/src/screens/settings.rs` with exactly this**

```rust
//! Placeholder until Task 10.

use dioxus::prelude::*;

#[component]
pub fn Settings() -> Element {
    rsx! {
        main { class: "page", h1 { "Settings" } }
    }
}
```

- [ ] **Step 13: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index 1c2a99b..204b544 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -122,6 +122,10 @@ a { color: var(--accent); }
 .brand { font-family: var(--font-display); font-size: var(--text-lg); color: var(--accent); text-decoration: none; }
 .brand .suits { letter-spacing: 0.15em; margin-right: var(--space-2); }
 .topbar .spacer { flex: 1; }
+.topnav { display: flex; gap: var(--space-1); flex-wrap: wrap; }
+.topnav a { color: var(--text-muted); text-decoration: none; padding: var(--space-1) var(--space-3); border-radius: var(--radius-pill); font-size: var(--text-sm); }
+.topnav a:hover { color: var(--text); background: var(--accent-soft); }
+.topnav a.active { color: var(--accent); background: var(--accent-soft); }
 
 .page { width: 100%; max-width: 1100px; margin: 0 auto; padding: var(--space-5); display: flex; flex-direction: column; gap: var(--space-5); }
 .page-header { display: flex; align-items: flex-end; justify-content: space-between; gap: var(--space-4); flex-wrap: wrap; }
```

- [ ] **Step 14: Run the tests**

Run: `cargo test -p hkf-core --lib ids:: && cargo test -p hkf-dioxus`
Expected: all pass, 52 in total across the test binaries it runs.

- [ ] **Step 15: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 16: Commit**

```bash
git add crates/hkf-core/src/ids.rs apps/dioxus/src/routes.rs apps/dioxus/src/app.rs apps/dioxus/src/screens/mod.rs apps/dioxus/src/screens/home.rs apps/dioxus/src/screens/new_game.rs apps/dioxus/src/screens/history.rs apps/dioxus/src/screens/players.rs apps/dioxus/src/screens/rules.rs apps/dioxus/src/screens/rule_editor.rs apps/dioxus/src/screens/themes.rs apps/dioxus/src/screens/settings.rs shared/theme/base.css
git commit -m "feat(dioxus): routes and navigation for every section"
```

### Task 5: History

Spec §8.6: every game, most recently played first, with its date, rules, ranked teams (🏆 for winners of finished games) and status. View / Resume opens the scoreboard (a finished game's rounds stay editable there). Delete asks first; a game another window already deleted counts as deleted.

**Files:**
- Modify: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/history.rs`
- Modify: `apps/dioxus/src/screens/history.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Change `apps/dioxus/src/model/mod.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/model/mod.rs b/apps/dioxus/src/model/mod.rs
index 099dcb9..aba1a7e 100644
--- a/apps/dioxus/src/model/mod.rs
+++ b/apps/dioxus/src/model/mod.rs
@@ -2,6 +2,7 @@
 
 pub mod counter;
 pub mod format;
+pub mod history;
 pub mod players;
 pub mod round_draft;
 pub mod session;
```

- [ ] **Step 2: Create `apps/dioxus/src/model/history.rs` with exactly this**

```rust
//! History rows (spec §8.6): one line per saved game, most recently played first.

use chrono::Local;
use hkf_core::game::Game;
use hkf_core::ids::GameId;
use hkf_core::roster::Roster;

use crate::model::format;
use crate::model::session::{round_progress, team_label};

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub id: GameId,
    /// The day the game started, in local time, e.g. "Dec 3, 2026".
    pub date: String,
    pub rules: String,
    pub finished: bool,
    /// "Finished" or the round in progress, e.g. "Round 2 of 4".
    pub status: String,
    /// Ranked, best first.
    pub teams: Vec<HistoryTeam>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryTeam {
    pub name: String,
    pub total: String,
    /// Only finished games have winners.
    pub winner: bool,
}

pub fn history_rows(games: &[Game], roster: &Roster) -> Vec<HistoryRow> {
    let mut games: Vec<&Game> = games.iter().collect();
    games.sort_by_key(|g| std::cmp::Reverse(g.updated_at));
    games
        .into_iter()
        .map(|game| {
            let finished = game.is_finished();
            let winners = if finished { game.winners() } else { Vec::new() };
            let teams = game
                .standings()
                .iter()
                .filter_map(|s| {
                    let team = game.teams.iter().find(|t| t.id == s.team)?;
                    Some(HistoryTeam {
                        name: team_label(team, roster),
                        total: format::points(s.total),
                        winner: winners.contains(&s.team),
                    })
                })
                .collect();
            HistoryRow {
                id: game.id,
                date: game
                    .created_at
                    .with_timezone(&Local)
                    .format("%b %-d, %Y")
                    .to_string(),
                rules: game.rules.name.clone(),
                finished,
                status: if finished {
                    "Finished".to_string()
                } else {
                    round_progress(game)
                },
                teams,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::game::Team;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    use super::*;

    fn game(roster: &mut Roster, names: [&str; 2]) -> Game {
        let teams = names
            .iter()
            .map(|n| Team::new("", vec![roster.add(n, Utc::now()).unwrap()]))
            .collect();
        Game::new(hand_and_foot(), teams, Utc::now()).unwrap()
    }

    #[test]
    fn newest_first_with_status_ranking_and_winners() {
        let mut roster = Roster::default();
        let mut old = game(&mut roster, ["Ann", "Bo"]);
        let mut new = game(&mut roster, ["Cy", "Di"]);
        old.updated_at = Utc::now() - Duration::days(2);

        let teams = new.team_ids();
        let mut entries: Vec<RoundEntry> = teams.iter().map(|t| RoundEntry::empty(*t)).collect();
        entries[1].books.push(BookEntry::clean(Rank::King));
        new.record_round(entries, Utc::now()).unwrap();
        new.finish(Utc::now()).unwrap();

        let rows = history_rows(&[old.clone(), new.clone()], &roster);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, new.id);
        assert!(rows[0].finished);
        assert_eq!(rows[0].status, "Finished");
        // Di's team made a book, so it is ranked first and won.
        assert_eq!(rows[0].teams[0].name, "Di");
        assert!(rows[0].teams[0].winner);
        assert!(!rows[0].teams[1].winner);

        assert_eq!(rows[1].status, "Round 1 of 4");
        assert!(rows[1].teams.iter().all(|t| !t.winner));
        assert_eq!(rows[1].rules, "Hand & Foot");
        let year = old
            .created_at
            .with_timezone(&Local)
            .format("%Y")
            .to_string();
        assert!(rows[1].date.ends_with(&year), "{}", rows[1].date);
    }
}
```

- [ ] **Step 3: Change `apps/dioxus/src/screens/history.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/history.rs b/apps/dioxus/src/screens/history.rs
index 68ef6df..c63d5b9 100644
--- a/apps/dioxus/src/screens/history.rs
+++ b/apps/dioxus/src/screens/history.rs
@@ -1,10 +1,127 @@
-//! Placeholder until Task 5.
+//! History: every saved game, newest first; open or delete (spec §8.6).
 
 use dioxus::prelude::*;
+use hkf_core::error::StoreError;
+use hkf_core::ids::GameId;
+
+use crate::app::Route;
+use crate::model::history::{HistoryRow, history_rows};
+use crate::screens::list_games;
+use crate::state::use_app;
 
 #[component]
 pub fn History() -> Element {
+    let mut app = use_app();
+    let mut games = use_signal(move || list_games(&mut app));
+    // The game whose Delete was clicked, waiting for "Delete" / "Keep".
+    let mut confirming = use_signal(|| None::<GameId>);
+
+    let mut delete = move |id: GameId| {
+        match app.store().delete_game(id) {
+            // Already gone (another window deleted it): the same outcome.
+            Ok(()) | Err(StoreError::NotFound(_)) => {
+                games.write().retain(|g| g.id != id);
+                app.info("Game deleted.");
+            }
+            Err(e) => app.error(format!("Couldn't delete the game: {e}")),
+        }
+        confirming.set(None);
+    };
+
+    let roster = app.roster.read().roster.clone();
+    let rows = history_rows(&games.read(), &roster);
+
+    rsx! {
+        main { class: "page",
+            div { class: "page-header",
+                h1 { "History" }
+                Link { class: "button primary", to: Route::NewGame {}, "New game" }
+            }
+            if rows.is_empty() {
+                div { class: "card",
+                    h2 { "No games yet" }
+                    p { class: "muted", "Finished and in-progress games show up here." }
+                }
+            }
+            for row in rows {
+                HistoryCard {
+                    key: "{row.id}",
+                    confirming: confirming() == Some(row.id),
+                    on_delete: move |id| {
+                        if confirming() == Some(id) { delete(id) } else { confirming.set(Some(id)) }
+                    },
+                    on_keep: move |_| confirming.set(None),
+                    row,
+                }
+            }
+        }
+    }
+}
+
+#[component]
+fn HistoryCard(
+    row: HistoryRow,
+    confirming: bool,
+    on_delete: EventHandler<GameId>,
+    on_keep: EventHandler<()>,
+) -> Element {
+    let id = row.id;
     rsx! {
-        main { class: "page", h1 { "History" } }
+        div { class: "card history-row",
+            div { class: "card-title",
+                div {
+                    h3 { "{row.rules}" }
+                    span { class: "muted", "{row.date}" }
+                }
+                span { class: if row.finished { "tag success" } else { "tag" }, "{row.status}" }
+            }
+            div { class: "history-teams",
+                for team in row.teams {
+                    span { class: if team.winner { "winner-name" } else { "" },
+                        if team.winner { "🏆 " }
+                        "{team.name} "
+                        strong { class: "num", "{team.total}" }
+                    }
+                }
+            }
+            div { class: "row",
+                Link { class: "button primary", to: Route::Scoreboard { id },
+                    if row.finished { "View" } else { "Resume" }
+                }
+                if confirming {
+                    span { class: "error", "Delete this game for good?" }
+                    button { class: "danger", onclick: move |_| on_delete.call(id), "Delete" }
+                    button { class: "ghost", onclick: move |_| on_keep.call(()), "Keep" }
+                } else {
+                    button { class: "ghost", onclick: move |_| on_delete.call(id), "Delete…" }
+                }
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use hkf_core::presets::hand_and_foot;
+
+    use crate::testing::{render_route, saved_game, temp_store};
+
+    #[test]
+    fn history_lists_saved_games() {
+        let (_dir, store) = temp_store();
+        let game = saved_game(&store, hand_and_foot());
+        let html = render_route(&store, "/history");
+        assert!(html.contains("Hand & Foot"), "{html}");
+        assert!(html.contains("Round 1 of 4"), "{html}");
+        assert!(html.contains("Ann & Bo"), "{html}");
+        assert!(html.contains(&format!("/game/{}", game.id)), "{html}");
+        assert!(html.contains("Delete…"), "{html}");
+    }
+
+    #[test]
+    fn history_without_games_says_so() {
+        let (_dir, store) = temp_store();
+        let html = render_route(&store, "/history");
+        assert!(html.contains("No games yet"), "{html}");
     }
 }
```

- [ ] **Step 4: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index 204b544..3f9283f 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -302,6 +302,11 @@ pre.ascii { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; co
 .suit-black { color: var(--suit-black); }
 .nav-tiles .button { flex-direction: column; padding: var(--space-5); border-radius: var(--radius); background: var(--bg-elevated); border-color: var(--border); }
 
+/* ---------- History, Players & Stats ---------- */
+
+.history-teams { display: flex; flex-wrap: wrap; gap: var(--space-2) var(--space-5); }
+.winner-name { color: var(--accent); }
+
 /* ---------- Toasts and dialogs ---------- */
 
 .toasts { position: fixed; right: var(--space-5); bottom: var(--space-5); display: flex; flex-direction: column; gap: var(--space-2); z-index: 50; max-width: 420px; }
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p hkf-dioxus history`
Expected: all pass, 3 in total across the test binaries it runs.

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 7: Commit**

```bash
git add apps/dioxus/src/model/mod.rs apps/dioxus/src/model/history.rs apps/dioxus/src/screens/history.rs shared/theme/base.css
git commit -m "feat(dioxus): history screen"
```

### Task 6: Players & Stats

Spec §6. `RosterSession::change` generalizes the reload-and-retry that `find_or_add` had (roster edits merge cleanly) and skips the save when nothing changed. `AppState::change_roster` runs every roster edit through the shared session, so open screens show new names at once. Stats come from the core's `compute_stats` (finished games only), best first, filterable by the rules played.

**Files:**
- Modify: `apps/dioxus/src/model/players.rs`
- Modify: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/stats.rs`
- Modify: `apps/dioxus/src/state.rs`
- Modify: `apps/dioxus/src/screens/players.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Change `apps/dioxus/src/model/players.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/model/players.rs b/apps/dioxus/src/model/players.rs
index 2ffc3c5..b58adad 100644
--- a/apps/dioxus/src/model/players.rs
+++ b/apps/dioxus/src/model/players.rs
@@ -1,7 +1,7 @@
 //! The roster with its revision. Players can be added from anywhere (spec §6).
 
 use chrono::Utc;
-use hkf_core::error::StoreError;
+use hkf_core::error::{RosterError, StoreError};
 use hkf_core::ids::PlayerId;
 use hkf_core::roster::Roster;
 use hkf_core::store::{Revision, Store};
@@ -26,22 +26,35 @@ impl RosterSession {
     }
 
     /// Seat-ready id for `name`: an active player with that name, or a new
-    /// player saved at once. Adding merges cleanly, so if the roster changed
-    /// elsewhere we reload and add again instead of asking.
+    /// player saved at once.
     pub fn find_or_add(&mut self, store: &Store, name: &str) -> Result<PlayerId, String> {
+        self.change(store, |roster| match roster.find_active_by_name(name) {
+            Some(player) => Ok(player.id),
+            None => roster.add(name, Utc::now()),
+        })
+    }
+
+    /// Apply `edit` and save. Roster edits (add, rename, archive) merge
+    /// cleanly, so if the roster changed elsewhere we reload and apply the
+    /// edit again instead of asking. Nothing is written if nothing changed.
+    pub fn change<T>(
+        &mut self,
+        store: &Store,
+        mut edit: impl FnMut(&mut Roster) -> Result<T, RosterError>,
+    ) -> Result<T, String> {
         for _ in 0..3 {
-            if let Some(player) = self.roster.find_active_by_name(name) {
-                return Ok(player.id);
-            }
             let mut next = self.roster.clone();
-            let id = next.add(name, Utc::now()).map_err(|e| e.to_string())?;
+            let value = edit(&mut next).map_err(|e| e.to_string())?;
+            if next == self.roster {
+                return Ok(value);
+            }
             match store.save_roster(&next, &self.revision) {
                 Ok(revision) => {
                     *self = Self {
                         roster: next,
                         revision,
                     };
-                    return Ok(id);
+                    return Ok(value);
                 }
                 Err(StoreError::Conflict { .. } | StoreError::Deleted { .. }) => {
                     let (fresh, _) = Self::load(store).map_err(|e| e.to_string())?;
@@ -95,6 +108,34 @@ mod tests {
         assert_eq!(on_disk, mine);
     }
 
+    #[test]
+    fn renames_and_archives_merge_with_changes_made_elsewhere() {
+        let (_dir, store) = store();
+        let (mut mine, _) = RosterSession::load(&store).unwrap();
+        let ann = mine.find_or_add(&store, "Ann").unwrap();
+        let (mut theirs, _) = RosterSession::load(&store).unwrap();
+        let bo = theirs.find_or_add(&store, "Bo").unwrap();
+
+        mine.change(&store, |r| r.rename(ann, "Annie")).unwrap();
+        mine.change(&store, |r| r.set_archived(bo, true)).unwrap();
+        let (on_disk, _) = RosterSession::load(&store).unwrap();
+        assert_eq!(on_disk, mine);
+        assert_eq!(on_disk.roster.get(ann).unwrap().name, "Annie");
+        assert!(on_disk.roster.get(bo).unwrap().archived);
+    }
+
+    #[test]
+    fn a_refused_change_saves_nothing() {
+        let (_dir, store) = store();
+        let (mut session, _) = RosterSession::load(&store).unwrap();
+        session.find_or_add(&store, "Ann").unwrap();
+        let bo = session.find_or_add(&store, "Bo").unwrap();
+        let before = session.clone();
+        let err = session.change(&store, |r| r.rename(bo, "ann")).unwrap_err();
+        assert!(err.contains("already a player named"), "{err}");
+        assert_eq!(session, before);
+    }
+
     #[test]
     fn blank_names_are_refused() {
         let (_dir, store) = store();
```

- [ ] **Step 2: Change `apps/dioxus/src/model/mod.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/model/mod.rs b/apps/dioxus/src/model/mod.rs
index aba1a7e..dd495bf 100644
--- a/apps/dioxus/src/model/mod.rs
+++ b/apps/dioxus/src/model/mod.rs
@@ -7,3 +7,4 @@ pub mod players;
 pub mod round_draft;
 pub mod session;
 pub mod setup;
+pub mod stats;
```

- [ ] **Step 3: Create `apps/dioxus/src/model/stats.rs` with exactly this**

```rust
//! The stats table (spec §6): finished games only, credited to every player
//! on a team.

use std::collections::BTreeSet;

use hkf_core::game::Game;
use hkf_core::ids::PlayerId;
use hkf_core::roster::Roster;
use hkf_core::stats::compute_stats;

use crate::model::format;

#[derive(Debug, Clone, PartialEq)]
pub struct StatsRow {
    pub player: PlayerId,
    pub name: String,
    pub archived: bool,
    pub games: u32,
    pub wins: u32,
    /// e.g. "67%".
    pub win_rate: String,
    /// Points per round, rounded, e.g. "1,240".
    pub avg_round: String,
    /// One decimal, e.g. "3.5".
    pub books_per_game: String,
    pub went_out: u32,
    pub went_down_first: u32,
}

/// Best first: most wins, then best win rate, then name.
pub fn stats_rows(games: &[Game], roster: &Roster, rules: Option<&str>) -> Vec<StatsRow> {
    let mut rows: Vec<(f64, StatsRow)> = compute_stats(games, rules)
        .into_iter()
        .map(|s| {
            let player = roster.get(s.player);
            let row = StatsRow {
                player: s.player,
                name: player.map_or_else(|| "Unknown player".to_string(), |p| p.name.clone()),
                archived: player.is_some_and(|p| p.archived),
                games: s.games_played,
                wins: s.wins,
                win_rate: format!("{:.0}%", s.win_rate * 100.0),
                avg_round: format::points(s.avg_round_score.round() as i64),
                books_per_game: format!("{:.1}", s.books_per_game),
                went_out: s.went_out,
                went_down_first: s.went_down_first,
            };
            (s.win_rate, row)
        })
        .collect();
    rows.sort_by(|(rate_a, a), (rate_b, b)| {
        b.wins
            .cmp(&a.wins)
            .then(rate_b.total_cmp(rate_a))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The rule-set names of finished games, for the stats filter.
pub fn rules_played(games: &[Game]) -> Vec<String> {
    games
        .iter()
        .filter(|g| g.is_finished())
        .map(|g| g.rules.name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::game::Team;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
    use hkf_core::rules::RuleSet;
    use hkf_core::scoring::RoundEntry;

    use super::*;

    /// A one-round finished game in which the first team makes a clean book.
    fn finished(rules: RuleSet, teams: [PlayerId; 2]) -> Game {
        let teams = teams.iter().map(|p| Team::new("", vec![*p])).collect();
        let mut game = Game::new(rules, teams, Utc::now()).unwrap();
        let ids = game.team_ids();
        let mut entries: Vec<RoundEntry> = ids.iter().map(|t| RoundEntry::empty(*t)).collect();
        entries[0].books.push(BookEntry::clean(Rank::King));
        entries[0].went_out = true;
        game.record_round(entries, Utc::now()).unwrap();
        game.finish(Utc::now()).unwrap();
        game
    }

    #[test]
    fn rows_rank_winners_first_and_filter_by_rules() {
        let mut roster = Roster::default();
        let ann = roster.add("Ann", Utc::now()).unwrap();
        let bo = roster.add("Bo", Utc::now()).unwrap();
        roster.set_archived(bo, true).unwrap();
        let games = vec![
            finished(hand_and_foot(), [ann, bo]),
            finished(hand_and_foot(), [bo, ann]),
            finished(hand_and_foot(), [ann, bo]),
        ];

        let rows = stats_rows(&games, &roster, None);
        assert_eq!(rows[0].name, "Ann");
        assert_eq!((rows[0].games, rows[0].wins), (3, 2));
        assert_eq!(rows[0].win_rate, "67%");
        assert_eq!(rows[0].books_per_game, "0.7");
        assert_eq!(rows[0].went_out, 2);
        assert!(rows[1].archived);

        assert!(stats_rows(&games, &roster, Some("Hand, Knee & Foot")).is_empty());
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

- [ ] **Step 4: Change `apps/dioxus/src/state.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/state.rs b/apps/dioxus/src/state.rs
index 842ec7a..5f13d3e 100644
--- a/apps/dioxus/src/state.rs
+++ b/apps/dioxus/src/state.rs
@@ -3,6 +3,8 @@
 use std::sync::Arc;
 
 use dioxus::prelude::*;
+use hkf_core::error::RosterError;
+use hkf_core::roster::Roster;
 use hkf_core::store::Store;
 
 use crate::model::players::RosterSession;
@@ -88,6 +90,26 @@ impl AppState {
         self.store.peek().clone()
     }
 
+    /// Change the roster through the shared session, so every open screen
+    /// sees the new names; a failure is an error toast and `None`.
+    pub fn change_roster<T>(
+        &mut self,
+        edit: impl FnMut(&mut Roster) -> Result<T, RosterError>,
+    ) -> Option<T> {
+        let store = self.store();
+        let mut session = self.roster.peek().clone();
+        let result = session.change(&store, edit);
+        // Even a failed change may have reloaded a newer roster: keep it.
+        self.roster.set(session);
+        match result {
+            Ok(value) => Some(value),
+            Err(message) => {
+                self.error(message);
+                None
+            }
+        }
+    }
+
     pub fn info(&mut self, message: impl Into<String>) {
         self.push(message.into(), false);
     }
```

- [ ] **Step 5: Change `apps/dioxus/src/screens/players.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/players.rs b/apps/dioxus/src/screens/players.rs
index bfdc036..29defc4 100644
--- a/apps/dioxus/src/screens/players.rs
+++ b/apps/dioxus/src/screens/players.rs
@@ -1,10 +1,234 @@
-//! Placeholder until Task 6.
+//! Players & Stats: the roster and the stats table (spec §6, §8.7).
 
+use chrono::Utc;
 use dioxus::prelude::*;
+use hkf_core::ids::PlayerId;
+use hkf_core::roster::Player;
+
+use crate::model::stats::{rules_played, stats_rows};
+use crate::screens::list_games;
+use crate::state::use_app;
 
 #[component]
 pub fn Players() -> Element {
+    let mut app = use_app();
+    let games = use_hook(move || list_games(&mut app));
+    let mut new_name = use_signal(String::new);
+    // The player being renamed, and the name typed so far.
+    let mut renaming = use_signal(|| None::<(PlayerId, String)>);
+    let mut rules_filter = use_signal(String::new);
+
+    let mut add = move || {
+        let name = new_name.peek().trim().to_string();
+        if name.is_empty() {
+            return;
+        }
+        if app
+            .change_roster(|roster| roster.add(&name, Utc::now()))
+            .is_some()
+        {
+            new_name.set(String::new());
+        }
+    };
+    let mut save_rename = move || {
+        let Some((id, name)) = renaming.peek().clone() else {
+            return;
+        };
+        if app
+            .change_roster(|roster| roster.rename(id, &name))
+            .is_some()
+        {
+            renaming.set(None);
+        }
+    };
+
+    let roster = app.roster.read().roster.clone();
+    let mut active: Vec<Player> = roster.active().cloned().collect();
+    active.sort_by_key(|p| p.name.to_lowercase());
+    let mut archived: Vec<Player> = roster
+        .players
+        .iter()
+        .filter(|p| p.archived)
+        .cloned()
+        .collect();
+    archived.sort_by_key(|p| p.name.to_lowercase());
+    let filter = rules_filter();
+    let rows = stats_rows(
+        &games,
+        &roster,
+        (!filter.is_empty()).then_some(filter.as_str()),
+    );
+    let rules_names = rules_played(&games);
+
     rsx! {
-        main { class: "page", h1 { "Players & Stats" } }
+        main { class: "page",
+            div { class: "page-header", h1 { "Players & Stats" } }
+
+            section { class: "card",
+                h2 { "Players" }
+                form {
+                    class: "row",
+                    onsubmit: move |e| {
+                        e.prevent_default();
+                        add();
+                    },
+                    input {
+                        "aria-label": "New player's name",
+                        placeholder: "New player's name",
+                        value: "{new_name}",
+                        oninput: move |e| new_name.set(e.value()),
+                    }
+                    button { class: "primary", r#type: "submit", disabled: new_name().trim().is_empty(), "Add player" }
+                }
+                if active.is_empty() {
+                    p { class: "muted", "No players yet. Add them here or while starting a game." }
+                }
+                div { class: "stack",
+                    for player in active {
+                        div { key: "{player.id}", class: "stepper-row player-row",
+                            if let Some((_, name)) = renaming().filter(|(id, _)| *id == player.id) {
+                                form {
+                                    class: "row",
+                                    onsubmit: move |e| {
+                                        e.prevent_default();
+                                        save_rename();
+                                    },
+                                    input {
+                                        "aria-label": "New name for {player.name}",
+                                        value: "{name}",
+                                        oninput: move |e| renaming.set(Some((player.id, e.value()))),
+                                    }
+                                    button { class: "primary", r#type: "submit", "Save" }
+                                    button { class: "ghost", r#type: "button", onclick: move |_| renaming.set(None), "Cancel" }
+                                }
+                            } else {
+                                span { "{player.name}" }
+                                div { class: "row",
+                                    button {
+                                        class: "ghost",
+                                        onclick: move |_| renaming.set(Some((player.id, player.name.clone()))),
+                                        "Rename"
+                                    }
+                                    button {
+                                        class: "ghost",
+                                        title: "Hide from new games; stats and history keep them",
+                                        onclick: move |_| { app.change_roster(|r| r.set_archived(player.id, true)); },
+                                        "Archive"
+                                    }
+                                }
+                            }
+                        }
+                    }
+                }
+                if !archived.is_empty() {
+                    details {
+                        summary { class: "muted", "Archived players ({archived.len()})" }
+                        div { class: "stack",
+                            for player in archived {
+                                div { key: "{player.id}", class: "stepper-row player-row",
+                                    span { class: "muted", "{player.name}" }
+                                    button {
+                                        class: "ghost",
+                                        onclick: move |_| { app.change_roster(|r| r.set_archived(player.id, false)); },
+                                        "Restore"
+                                    }
+                                }
+                            }
+                        }
+                    }
+                }
+            }
+
+            section { class: "card",
+                div { class: "card-title",
+                    h2 { "Stats" }
+                    select {
+                        "aria-label": "Rules",
+                        value: "{filter}",
+                        onchange: move |e| rules_filter.set(e.value()),
+                        option { value: "", "All rules" }
+                        for name in rules_names {
+                            option { value: "{name}", "{name}" }
+                        }
+                    }
+                }
+                if rows.is_empty() {
+                    p { class: "muted", "Stats appear once a game is finished." }
+                } else {
+                    div { class: "table-scroll",
+                        table { class: "stats",
+                            thead {
+                                tr {
+                                    th { "Player" }
+                                    th { "Games" }
+                                    th { "Wins" }
+                                    th { "Win rate" }
+                                    th { title: "Average points per round", "Avg round" }
+                                    th { "Books / game" }
+                                    th { "Went out" }
+                                    th { "Down first" }
+                                }
+                            }
+                            tbody {
+                                for row in rows {
+                                    tr { key: "{row.player}",
+                                        td {
+                                            "{row.name}"
+                                            if row.archived { span { class: "faint", " (archived)" } }
+                                        }
+                                        td { "{row.games}" }
+                                        td { "{row.wins}" }
+                                        td { "{row.win_rate}" }
+                                        td { "{row.avg_round}" }
+                                        td { "{row.books_per_game}" }
+                                        td { "{row.went_out}" }
+                                        td { "{row.went_down_first}" }
+                                    }
+                                }
+                            }
+                        }
+                    }
+                }
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use chrono::Utc;
+    use hkf_core::presets::hand_and_foot;
+    use hkf_core::scoring::RoundEntry;
+
+    use crate::model::session::GameSession;
+    use crate::testing::{play_round, render_route, saved_game, temp_store};
+
+    #[test]
+    fn players_lists_the_roster_and_finished_game_stats() {
+        let (_dir, store) = temp_store();
+        let html = render_route(&store, "/players");
+        assert!(html.contains("No players yet"), "{html}");
+        assert!(
+            html.contains("Stats appear once a game is finished"),
+            "{html}"
+        );
+
+        let game = saved_game(&store, hand_and_foot());
+        let teams = game.team_ids();
+        play_round(&store, game.id, |i| RoundEntry::empty(teams[i]));
+        let mut session = GameSession::load(&store, game.id).unwrap();
+        session.update(&store, |g| g.finish(Utc::now())).unwrap();
+
+        let html = render_route(&store, "/players");
+        for name in ["Ann", "Bo", "Cy", "Di"] {
+            assert!(html.contains(&format!(">{name}<")), "{name}: {html}");
+        }
+        assert!(html.contains("Win rate"), "{html}");
+        assert!(
+            html.contains(">Hand & Foot<"),
+            "the filter offers it: {html}"
+        );
+        // A tie: everyone shares the win.
+        assert!(html.contains(">100%<"), "{html}");
     }
 }
```

- [ ] **Step 6: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index 3f9283f..4ec1715 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -205,6 +205,7 @@ input, select {
 }
 input:focus, select:focus { border-color: var(--accent); }
 input[type="number"] { width: 7em; font-variant-numeric: tabular-nums; }
+details > summary { cursor: pointer; }
 label.field { display: flex; flex-direction: column; gap: var(--space-1); font-size: var(--text-sm); color: var(--text-muted); }
 label.check { display: inline-flex; align-items: center; gap: var(--space-2); cursor: pointer; }
 input[type="checkbox"] { accent-color: var(--accent); width: 1.1em; height: 1.1em; }
@@ -236,10 +237,12 @@ input[type="checkbox"] { accent-color: var(--accent); width: 1.1em; height: 1.1e
 .meta-strip { display: flex; gap: var(--space-5); flex-wrap: wrap; color: var(--text-muted); }
 .meta-strip strong { color: var(--text); font-variant-numeric: tabular-nums; }
 
-table.rounds { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums; }
-table.rounds th, table.rounds td { padding: var(--space-2) var(--space-3); text-align: right; border-bottom: 1px solid var(--border); }
-table.rounds th:first-child, table.rounds td:first-child { text-align: left; }
-table.rounds th { color: var(--text-muted); font-weight: 600; font-size: var(--text-sm); }
+table.rounds, table.stats { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums; }
+table.rounds th, table.rounds td, table.stats th, table.stats td { padding: var(--space-2) var(--space-3); text-align: right; border-bottom: 1px solid var(--border); }
+table.rounds th:first-child, table.rounds td:first-child, table.stats th:first-child, table.stats td:first-child { text-align: left; }
+table.rounds th, table.stats th { color: var(--text-muted); font-weight: 600; font-size: var(--text-sm); }
+table.stats th, table.stats td { white-space: nowrap; }
+.table-scroll { overflow-x: auto; }
 table.rounds tbody tr { cursor: pointer; }
 table.rounds tbody tr:hover { background: var(--accent-soft); }
 table.rounds tfoot td { font-weight: 700; border-bottom: none; }
@@ -306,6 +309,7 @@ pre.ascii { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; co
 
 .history-teams { display: flex; flex-wrap: wrap; gap: var(--space-2) var(--space-5); }
 .winner-name { color: var(--accent); }
+.player-row { padding-bottom: var(--space-2); border-bottom: 1px solid var(--border); }
 
 /* ---------- Toasts and dialogs ---------- */
 
```

- [ ] **Step 7: Run the tests**

Run: `cargo test -p hkf-dioxus -- players stats`
Expected: all pass, 12 in total across the test binaries it runs.

- [ ] **Step 8: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 9: Commit**

```bash
git add apps/dioxus/src/model/players.rs apps/dioxus/src/model/mod.rs apps/dioxus/src/model/stats.rs apps/dioxus/src/state.rs apps/dioxus/src/screens/players.rs shared/theme/base.css
git commit -m "feat(dioxus): players and stats screen"
```

### Task 7: Rules list, and the rule editor's model

Spec §8.8: every rule set with a one-line summary. Built-ins can only be duplicated; a duplicate is saved at once and opens in the editor (Task 8). Custom sets can be edited or deleted (games keep their own copy). `model::rules_form` also holds the editor's edits, tested here: new rounds stay after optional ones, piles keep Hand/Knee/Foot order, removing a book type removes what used it. New book types need fresh ids, so the app depends on `uuid` (already in the tree through the core).

**Files:**
- Modify: `apps/dioxus/Cargo.toml`
- Modify: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/rules_form.rs`
- Modify: `apps/dioxus/src/screens/rules.rs`
- Modify: `shared/theme/base.css`
- Modify: `Cargo.lock` (cargo updates it; just commit it)

- [ ] **Step 1: Change `apps/dioxus/Cargo.toml`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/Cargo.toml b/apps/dioxus/Cargo.toml
index b03784c..405025d 100644
--- a/apps/dioxus/Cargo.toml
+++ b/apps/dioxus/Cargo.toml
@@ -16,6 +16,8 @@ base64 = "0.22"
 chrono = "0.4"
 # Already in the tree through dioxus-desktop; used for toast timers.
 tokio = { version = "1", features = ["time"] }
+# Ids for book types added in the rule editor (the core uses the same crate).
+uuid = { version = "1", features = ["v4"] }
 
 [dev-dependencies]
 dioxus-ssr = "=0.7.10"
```

- [ ] **Step 2: Change `apps/dioxus/src/model/mod.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/model/mod.rs b/apps/dioxus/src/model/mod.rs
index dd495bf..4e2a3be 100644
--- a/apps/dioxus/src/model/mod.rs
+++ b/apps/dioxus/src/model/mod.rs
@@ -5,6 +5,7 @@ pub mod format;
 pub mod history;
 pub mod players;
 pub mod round_draft;
+pub mod rules_form;
 pub mod session;
 pub mod setup;
 pub mod stats;
```

- [ ] **Step 3: Create `apps/dioxus/src/model/rules_form.rs` with exactly this**

```rust
//! The Rules screens (spec §8.8): a one-line summary per rule set, and the
//! edits the rule editor makes. Validation itself is the core's
//! (`RuleSet::validate_all`); this only says where each message goes.

use hkf_core::error::{RulesError, RulesField};
use hkf_core::ids::BookTypeId;
use hkf_core::rules::{BookKind, BookType, Pile, RequiredBook, RoundRule, RuleSet, SpecialRank};
use uuid::Uuid;

use crate::model::counter::pile_label;

pub const PILES: [Pile; 3] = [Pile::Hand, Pile::Knee, Pile::Foot];
pub const KINDS: [BookKind; 4] = [
    BookKind::Clean,
    BookKind::Dirty,
    BookKind::Wild,
    BookKind::Special,
];

pub fn kind_label(kind: BookKind) -> &'static str {
    match kind {
        BookKind::Clean => "Clean",
        BookKind::Dirty => "Dirty",
        BookKind::Wild => "Wild card",
        BookKind::Special => "Special rank",
    }
}

/// e.g. "4 rounds + 1 optional · Hand, Knee, Foot · making book".
pub fn summary(rules: &RuleSet) -> String {
    let required = rules.required_round_count();
    let optional = rules.rounds.len() - required;
    let mut parts = vec![if optional == 0 {
        format!("{required} rounds")
    } else {
        format!("{required} rounds + {optional} optional")
    }];
    parts.push(
        rules
            .piles
            .iter()
            .map(|p| pile_label(*p))
            .collect::<Vec<_>>()
            .join(", "),
    );
    if !rules.required_books.is_empty() {
        parts.push("making book".to_string());
    }
    parts.join(" · ")
}

/// The messages that belong next to `field`.
pub fn messages(errors: &[RulesError], field: RulesField) -> Vec<String> {
    errors
        .iter()
        .filter(|e| e.field() == field)
        .map(ToString::to_string)
        .collect()
}

/// A new last round: 30 more than the last meld minimum, and optional if the
/// last one is (so optional rounds stay at the end).
pub fn add_round(rules: &mut RuleSet) {
    let round = rules.rounds.last().map_or(
        RoundRule {
            meld_minimum: 50,
            optional: false,
        },
        |last| RoundRule {
            meld_minimum: last.meld_minimum + 30,
            optional: last.optional,
        },
    );
    rules.rounds.push(round);
}

/// Piles stay in Hand, Knee, Foot order whatever order they're ticked in.
pub fn set_pile(rules: &mut RuleSet, pile: Pile, on: bool) {
    let piles = PILES
        .into_iter()
        .filter(|p| {
            if *p == pile {
                on
            } else {
                rules.piles.contains(p)
            }
        })
        .collect();
    rules.piles = piles;
}

/// A new special-rank book type with a fresh id (ids are never shown).
pub fn add_book_type(rules: &mut RuleSet) {
    rules.book_types.push(BookType {
        id: BookTypeId::new(Uuid::new_v4().to_string()),
        label: "New book".to_string(),
        color: "gold".to_string(),
        points: 1000,
        kind: BookKind::Special,
        allow_wilds: false,
    });
}

/// Removes the type and every rank mapping and requirement that used it.
pub fn remove_book_type(rules: &mut RuleSet, index: usize) {
    if index >= rules.book_types.len() {
        return;
    }
    let id = rules.book_types.remove(index).id;
    rules.special_ranks.retain(|s| s.book_type != id);
    rules.required_books.retain(|r| r.book_type != id);
}

/// Maps the first unmapped rank to the first special type. `false` if there
/// is no special type or no rank left.
pub fn add_special_rank(rules: &mut RuleSet) -> bool {
    let Some(book_type) = rules
        .book_type_of_kind(BookKind::Special)
        .map(|b| b.id.clone())
    else {
        return false;
    };
    let Some(rank) = hkf_core::cards::Rank::ALL
        .into_iter()
        .find(|r| !rules.special_ranks.iter().any(|s| s.rank == *r))
    else {
        return false;
    };
    rules.special_ranks.push(SpecialRank { rank, book_type });
    true
}

/// Requires one of the first book type that isn't required yet. `false` if
/// every type is already required.
pub fn add_required_book(rules: &mut RuleSet) -> bool {
    let Some(book_type) = rules
        .book_types
        .iter()
        .find(|b| !rules.required_books.iter().any(|r| r.book_type == b.id))
        .map(|b| b.id.clone())
    else {
        return false;
    };
    rules.required_books.push(RequiredBook {
        book_type,
        count: 1,
    });
    true
}

#[cfg(test)]
mod tests {
    use hkf_core::cards::Rank;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};

    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(summary(&hand_and_foot()), "4 rounds · Hand, Foot");
        assert_eq!(
            summary(&hand_knee_and_foot()),
            "4 rounds + 1 optional · Hand, Knee, Foot · making book"
        );
    }

    #[test]
    fn messages_go_to_their_field() {
        let mut rules = hand_and_foot();
        rules.name.clear();
        rules.rounds.clear();
        let errors = rules.validate_all();
        assert_eq!(
            messages(&errors, RulesField::Name),
            ["the rule set needs a name"]
        );
        assert_eq!(messages(&errors, RulesField::Rounds).len(), 1);
        assert!(messages(&errors, RulesField::Piles).is_empty());
    }

    #[test]
    fn added_rounds_keep_optional_rounds_last() {
        let mut rules = hand_knee_and_foot();
        add_round(&mut rules);
        assert_eq!(
            rules.rounds.last(),
            Some(&RoundRule {
                meld_minimum: 210,
                optional: true
            })
        );
        assert!(rules.validate_all().is_empty());
        rules.rounds.clear();
        add_round(&mut rules);
        assert_eq!(rules.rounds[0].meld_minimum, 50);
    }

    #[test]
    fn piles_keep_their_order() {
        let mut rules = hand_and_foot();
        set_pile(&mut rules, Pile::Knee, true);
        assert_eq!(rules.piles, [Pile::Hand, Pile::Knee, Pile::Foot]);
        set_pile(&mut rules, Pile::Hand, false);
        assert_eq!(rules.piles, [Pile::Knee, Pile::Foot]);
    }

    #[test]
    fn a_new_special_book_needs_a_rank_until_one_is_mapped() {
        let mut rules = hand_and_foot();
        assert!(!add_special_rank(&mut rules), "no special type yet");
        add_book_type(&mut rules);
        assert!(matches!(
            rules.validate_all()[..],
            [RulesError::UnmappedSpecialType(_)]
        ));
        assert!(add_special_rank(&mut rules));
        assert_eq!(rules.special_ranks[0].rank, Rank::Four);
        assert!(rules.validate_all().is_empty());
    }

    #[test]
    fn removing_a_book_type_removes_what_used_it() {
        let mut rules = hand_knee_and_foot();
        let fives = rules
            .book_types
            .iter()
            .position(|b| b.id.as_str() == "fives")
            .unwrap();
        remove_book_type(&mut rules, fives);
        assert!(rules.special_ranks.iter().all(|s| s.rank != Rank::Five));
        assert!(
            rules
                .required_books
                .iter()
                .all(|r| r.book_type.as_str() != "fives")
        );
        assert!(rules.validate_all().is_empty());
    }

    #[test]
    fn required_books_are_added_once_per_type() {
        let mut rules = hand_and_foot();
        assert!(add_required_book(&mut rules));
        assert!(add_required_book(&mut rules));
        assert!(!add_required_book(&mut rules), "both types are required");
        assert!(rules.validate_all().is_empty());
    }
}
```

- [ ] **Step 4: Change `apps/dioxus/src/screens/rules.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/rules.rs b/apps/dioxus/src/screens/rules.rs
index 422c1cf..3c30a4a 100644
--- a/apps/dioxus/src/screens/rules.rs
+++ b/apps/dioxus/src/screens/rules.rs
@@ -1,10 +1,130 @@
-//! Placeholder until Task 7.
+//! Rules: every rule set; duplicate any, edit or delete custom ones (spec §8.8).
 
 use dioxus::prelude::*;
+use hkf_core::error::StoreError;
+use hkf_core::ids::PresetId;
+use hkf_core::rules::RuleSet;
+
+use crate::app::Route;
+use crate::model::rules_form::summary;
+use crate::screens::list_presets;
+use crate::state::use_app;
 
 #[component]
 pub fn Rules() -> Element {
+    let mut app = use_app();
+    let nav = use_navigator();
+    let mut presets = use_signal(move || list_presets(&mut app));
+    let mut confirming = use_signal(|| None::<PresetId>);
+
+    // A copy is saved at once and opened in the editor.
+    let mut duplicate = move |rules: RuleSet| {
+        let copy = rules.duplicate(format!("{} (copy)", rules.name));
+        match app.store().save_preset(&copy) {
+            Ok(()) => {
+                nav.push(Route::RuleEditor { id: copy.id });
+            }
+            Err(e) => app.error(format!("Couldn't copy the rules: {e}")),
+        }
+    };
+    let mut delete = move |id: PresetId| {
+        match app.store().delete_preset(&id) {
+            Ok(()) | Err(StoreError::NotFound(_)) => {
+                presets.write().retain(|p| p.id != id);
+                app.info("Rules deleted. Games played with them keep their own copy.");
+            }
+            Err(e) => app.error(format!("Couldn't delete the rules: {e}")),
+        }
+        confirming.set(None);
+    };
+
     rsx! {
-        main { class: "page", h1 { "Rules" } }
+        main { class: "page",
+            div { class: "page-header",
+                h1 { "Rules" }
+                p { class: "muted", "Built-in rules can't be changed: duplicate them to make your own." }
+            }
+            div { class: "columns",
+                for rules in presets() {
+                    div { key: "{rules.id}", class: "card",
+                        div { class: "card-title",
+                            h2 { "{rules.name}" }
+                            if rules.builtin { span { class: "tag", "Built in" } }
+                        }
+                        p { class: "muted", "{summary(&rules)}" }
+                        if !rules.notes.is_empty() {
+                            p { class: "faint", "{rules.notes}" }
+                        }
+                        div { class: "row",
+                            if !rules.builtin {
+                                Link { class: "button primary", to: Route::RuleEditor { id: rules.id.clone() }, "Edit" }
+                            }
+                            button {
+                                onclick: {
+                                    let rules = rules.clone();
+                                    move |_| duplicate(rules.clone())
+                                },
+                                "Duplicate"
+                            }
+                            if !rules.builtin {
+                                if confirming() == Some(rules.id.clone()) {
+                                    span { class: "error", "Delete these rules?" }
+                                    button {
+                                        class: "danger",
+                                        onclick: {
+                                            let id = rules.id.clone();
+                                            move |_| delete(id.clone())
+                                        },
+                                        "Delete"
+                                    }
+                                    button { class: "ghost", onclick: move |_| confirming.set(None), "Keep" }
+                                } else {
+                                    button {
+                                        class: "ghost",
+                                        onclick: {
+                                            let id = rules.id.clone();
+                                            move |_| confirming.set(Some(id.clone()))
+                                        },
+                                        "Delete…"
+                                    }
+                                }
+                            }
+                        }
+                    }
+                }
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use hkf_core::presets::hand_and_foot;
+
+    use crate::testing::{render_route, temp_store};
+
+    #[test]
+    fn rules_lists_built_ins_read_only_and_custom_ones_editable() {
+        let (_dir, store) = temp_store();
+        let mine = hand_and_foot().duplicate("House rules");
+        store.save_preset(&mine).unwrap();
+        let html = render_route(&store, "/rules");
+        assert!(html.contains(">Hand & Foot<"), "{html}");
+        assert!(
+            html.contains("4 rounds + 1 optional · Hand, Knee, Foot · making book"),
+            "{html}"
+        );
+        assert!(html.contains("Built in"), "{html}");
+        assert!(html.contains(">House rules<"), "{html}");
+        assert!(
+            html.contains(&format!(r#"href="/rules/{}""#, mine.id)),
+            "{html}"
+        );
+        assert_eq!(
+            html.matches(">Edit<").count(),
+            1,
+            "only the custom set: {html}"
+        );
+        assert_eq!(html.matches(">Duplicate<").count(), 3, "{html}");
     }
 }
```

- [ ] **Step 5: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index 4ec1715..e93526e 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -168,6 +168,7 @@ a { color: var(--accent); }
   padding: 2px var(--space-2); border-radius: var(--radius-pill);
   font-size: var(--text-xs); font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase;
   background: var(--accent-soft); color: var(--accent);
+  white-space: nowrap; flex-shrink: 0;
 }
 .tag.success { background: var(--success-soft); color: var(--success); }
 .tag.danger { background: var(--danger-soft); color: var(--danger); }
```

- [ ] **Step 6: Run the tests**

Run: `cargo test -p hkf-dioxus rules`
Expected: all pass, 10 in total across the test binaries it runs.

- [ ] **Step 7: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 8: Commit**

```bash
git add apps/dioxus/Cargo.toml apps/dioxus/src/model/mod.rs apps/dioxus/src/model/rules_form.rs apps/dioxus/src/screens/rules.rs shared/theme/base.css Cargo.lock
git commit -m "feat(dioxus): rules list and rule-editor model"
```

### Task 8: Rule editor

Spec §3.1, §8.8: every RuleSet field, with the core's `validate_all` messages under the section each belongs to; Save stays disabled until there are none (and until something changed); Cancel asks before discarding. Bonuses can be negative, so `SignedInput` keeps what was typed while it still means the same number ("-" on the way to "-100").

**Files:**
- Modify: `apps/dioxus/src/components/inputs.rs`
- Modify: `apps/dioxus/src/screens/rule_editor.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Change `apps/dioxus/src/components/inputs.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/components/inputs.rs b/apps/dioxus/src/components/inputs.rs
index 5ff405e..d52b89a 100644
--- a/apps/dioxus/src/components/inputs.rs
+++ b/apps/dioxus/src/components/inputs.rs
@@ -53,6 +53,47 @@ pub fn PointsInput(value: u32, label: String, on_change: EventHandler<u32>) -> E
     }
 }
 
+/// A whole number that may be negative (bonuses, red 3s caught). Blank or
+/// junk reads as 0; out-of-range values stop at the `i32` limits.
+pub fn parse_signed(text: &str) -> i32 {
+    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
+    let magnitude = digits
+        .parse::<i64>()
+        .unwrap_or(if digits.is_empty() { 0 } else { i64::MAX });
+    let value = if text.trim_start().starts_with('-') {
+        -magnitude
+    } else {
+        magnitude
+    };
+    value.clamp(i32::MIN.into(), i32::MAX.into()) as i32
+}
+
+/// A text box for a signed number. It keeps what was typed while it still
+/// means the same number, so "-" on the way to "-100" isn't replaced by "0".
+#[component]
+pub fn SignedInput(value: i32, label: String, on_change: EventHandler<i32>) -> Element {
+    let mut text = use_signal(|| value.to_string());
+    let shown = if parse_signed(&text.read()) == value {
+        text()
+    } else {
+        value.to_string()
+    };
+    rsx! {
+        input {
+            class: "number",
+            r#type: "text",
+            inputmode: "numeric",
+            "aria-label": "{label}",
+            value: "{shown}",
+            oninput: move |e| {
+                let typed = e.value();
+                on_change.call(parse_signed(&typed));
+                text.set(typed);
+            },
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
@@ -66,6 +107,16 @@ mod tests {
         assert_eq!(parse_points("99999999999"), u32::MAX);
     }
 
+    #[test]
+    fn parses_signed_numbers_forgivingly() {
+        assert_eq!(parse_signed(""), 0);
+        assert_eq!(parse_signed("-"), 0);
+        assert_eq!(parse_signed(" -100"), -100);
+        assert_eq!(parse_signed("1,500"), 1500);
+        assert_eq!(parse_signed("-99999999999"), i32::MIN);
+        assert_eq!(parse_signed("99999999999999999999999"), i32::MAX);
+    }
+
     #[test]
     fn stepper_disables_at_its_bounds() {
         fn root() -> Element {
```

- [ ] **Step 2: Change `apps/dioxus/src/screens/rule_editor.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/rule_editor.rs b/apps/dioxus/src/screens/rule_editor.rs
index 7b10dbc..2363e27 100644
--- a/apps/dioxus/src/screens/rule_editor.rs
+++ b/apps/dioxus/src/screens/rule_editor.rs
@@ -1,11 +1,472 @@
-//! Placeholder until Task 8.
+//! Rule editor: every `RuleSet` field, with the core's problems shown next
+//! to the section they belong to (spec §3.1, §8.8). Custom rule sets only.
 
 use dioxus::prelude::*;
-use hkf_core::ids::PresetId;
+use hkf_core::cards::Rank;
+use hkf_core::error::RulesField;
+use hkf_core::ids::{BookTypeId, PresetId};
+use hkf_core::presets::hand_and_foot;
+use hkf_core::rules::{BookKind, RuleSet};
+
+use crate::app::Route;
+use crate::components::inputs::{PointsInput, SignedInput, Stepper};
+use crate::model::counter::pile_label;
+use crate::model::rules_form::{
+    KINDS, PILES, add_book_type, add_required_book, add_round, add_special_rank, kind_label,
+    messages, remove_book_type, set_pile,
+};
+use crate::screens::list_presets;
+use crate::state::use_app;
 
 #[component]
 pub fn RuleEditor(id: PresetId) -> Element {
+    let mut app = use_app();
+    let nav = use_navigator();
+    // The rules as saved, or why they can't be edited here.
+    let saved: Result<RuleSet, &'static str> =
+        use_hook(
+            move || match list_presets(&mut app).into_iter().find(|p| p.id == id) {
+                Some(rules) if rules.builtin => {
+                    Err("Built-in rules can't be changed. Duplicate them to make your own.")
+                }
+                Some(rules) => Ok(rules),
+                None => Err("These rules don't exist any more."),
+            },
+        );
+    // A stand-in when there is nothing to edit; never shown.
+    let mut draft = use_signal({
+        let saved = saved.clone();
+        move || saved.unwrap_or_else(|_| hand_and_foot())
+    });
+    let mut confirm_cancel = use_signal(|| false);
+
+    let saved = match saved {
+        Ok(saved) => saved,
+        Err(message) => {
+            return rsx! {
+                main { class: "page",
+                    div { class: "card",
+                        h2 { "Can't edit these rules" }
+                        p { class: "muted", "{message}" }
+                        Link { class: "button primary", to: Route::Rules {}, "All rules" }
+                    }
+                }
+            };
+        }
+    };
+
+    let rules = draft();
+    let errors = rules.validate_all();
+    let dirty = rules != saved;
+    let problems = errors.len();
+    let special_types: Vec<(BookTypeId, String)> = rules
+        .book_types
+        .iter()
+        .filter(|b| b.kind == BookKind::Special)
+        .map(|b| (b.id.clone(), b.label.clone()))
+        .collect();
+    let all_types: Vec<(BookTypeId, String)> = rules
+        .book_types
+        .iter()
+        .map(|b| (b.id.clone(), b.label.clone()))
+        .collect();
+    let book_size = u32::from(rules.book_size);
+
+    let save = move |_| {
+        let rules = draft.peek().clone();
+        match app.store().save_preset(&rules) {
+            Ok(()) => {
+                app.info(format!("Saved “{}”.", rules.name));
+                nav.push(Route::Rules {});
+            }
+            Err(e) => app.error(format!("Couldn't save the rules: {e}")),
+        }
+    };
+
+    rsx! {
+        main { class: "page rule-editor",
+            div { class: "page-header sticky",
+                div {
+                    h1 { "Edit rules" }
+                    span { class: "muted", "Games already started keep the rules they began with." }
+                }
+                div { class: "row",
+                    if confirm_cancel() {
+                        span { class: "error", "Discard your changes?" }
+                        Link { class: "button danger", to: Route::Rules {}, "Discard" }
+                        button { class: "ghost", onclick: move |_| confirm_cancel.set(false), "Keep editing" }
+                    } else {
+                        if dirty {
+                            button { class: "ghost", onclick: move |_| confirm_cancel.set(true), "Cancel" }
+                        } else {
+                            Link { class: "button ghost", to: Route::Rules {}, "Cancel" }
+                        }
+                        if problems > 0 {
+                            span { class: "error",
+                                if problems == 1 { "1 problem to fix" } else { "{problems} problems to fix" }
+                            }
+                        }
+                        button { class: "primary big", disabled: problems > 0 || !dirty, onclick: save, "Save rules" }
+                    }
+                }
+            }
+
+            section { class: "card",
+                h2 { "Name and notes" }
+                label { class: "field",
+                    "Name"
+                    input { value: "{rules.name}", oninput: move |e| draft.write().name = e.value() }
+                }
+                Problems { messages: messages(&errors, RulesField::Name) }
+                label { class: "field",
+                    "Notes (shown while scoring; not enforced)"
+                    textarea { value: "{rules.notes}", oninput: move |e| draft.write().notes = e.value() }
+                }
+            }
+
+            section { class: "card",
+                h2 { "Rounds" }
+                p { class: "muted", "Optional rounds come last; players decide at the table whether to play them." }
+                div { class: "stack",
+                    for (i , round) in rules.rounds.iter().copied().enumerate() {
+                        div { key: "{i}", class: "row",
+                            strong { class: "round-label", "Round {i + 1}" }
+                            label { class: "row muted",
+                                "Meld minimum"
+                                PointsInput {
+                                    value: round.meld_minimum,
+                                    label: "Meld minimum for round {i + 1}",
+                                    on_change: move |n| draft.write().rounds[i].meld_minimum = n,
+                                }
+                            }
+                            label { class: "check",
+                                input {
+                                    r#type: "checkbox",
+                                    checked: round.optional,
+                                    onchange: move |e| draft.write().rounds[i].optional = e.checked(),
+                                }
+                                "Optional"
+                            }
+                            button {
+                                class: "ghost",
+                                "aria-label": "Remove round {i + 1}",
+                                onclick: move |_| { draft.write().rounds.remove(i); },
+                                "✕"
+                            }
+                        }
+                    }
+                }
+                div { class: "row",
+                    button { onclick: move |_| add_round(&mut draft.write()), "＋ Add a round" }
+                }
+                Problems { messages: messages(&errors, RulesField::Rounds) }
+            }
+
+            section { class: "card",
+                h2 { "Piles" }
+                p { class: "muted", "Each player's piles of cards, played in this order." }
+                div { class: "row",
+                    for pile in PILES {
+                        label { class: "check",
+                            input {
+                                r#type: "checkbox",
+                                checked: rules.piles.contains(&pile),
+                                onchange: move |e| set_pile(&mut draft.write(), pile, e.checked()),
+                            }
+                            "{pile_label(pile)}"
+                        }
+                    }
+                }
+                Problems { messages: messages(&errors, RulesField::Piles) }
+            }
+
+            section { class: "card",
+                h2 { "Books" }
+                div { class: "stepper-row",
+                    span { "Cards in a book" }
+                    Stepper {
+                        value: book_size,
+                        min: 3,
+                        max: 13,
+                        label: "cards in a book",
+                        on_change: move |n: u32| draft.write().book_size = u8::try_from(n).unwrap_or(u8::MAX),
+                    }
+                }
+                Problems { messages: messages(&errors, RulesField::BookSize) }
+                div { class: "stepper-row",
+                    span { "Most wild cards in a dirty book" }
+                    Stepper {
+                        value: u32::from(rules.max_wilds_in_dirty),
+                        max: 12,
+                        label: "wild cards allowed in a dirty book",
+                        on_change: move |n: u32| draft.write().max_wilds_in_dirty = u8::try_from(n).unwrap_or(u8::MAX),
+                    }
+                }
+                Problems { messages: messages(&errors, RulesField::MaxWildsInDirty) }
+            }
+
+            section { class: "card",
+                h2 { "Book types" }
+                p { class: "muted",
+                    "A book's bonus is added to the value of its cards. Every rule set has one Clean and one Dirty type; "
+                    "a Wild card type and special-rank types (like 7s) are optional."
+                }
+                div { class: "stack",
+                    for (i , book) in rules.book_types.iter().cloned().enumerate() {
+                        div { key: "{book.id}", class: "row book-type",
+                            input {
+                                "aria-label": "Book type name",
+                                value: "{book.label}",
+                                oninput: move |e| draft.write().book_types[i].label = e.value(),
+                            }
+                            select {
+                                "aria-label": "Kind of book",
+                                onchange: move |e| {
+                                    if let Some(kind) = e.value().parse::<usize>().ok().and_then(|k| KINDS.get(k)) {
+                                        draft.write().book_types[i].kind = *kind;
+                                    }
+                                },
+                                for (k , kind) in KINDS.into_iter().enumerate() {
+                                    option { value: "{k}", selected: kind == book.kind, "{kind_label(kind)}" }
+                                }
+                            }
+                            label { class: "row muted",
+                                "Bonus"
+                                SignedInput {
+                                    value: book.points,
+                                    label: "Bonus for a {book.label} book",
+                                    on_change: move |n| draft.write().book_types[i].points = n,
+                                }
+                            }
+                            label { class: "row muted",
+                                "Color"
+                                input {
+                                    class: "short",
+                                    "aria-label": "Color hint for {book.label}",
+                                    value: "{book.color}",
+                                    oninput: move |e| draft.write().book_types[i].color = e.value(),
+                                }
+                            }
+                            if book.kind == BookKind::Special {
+                                label { class: "check",
+                                    input {
+                                        r#type: "checkbox",
+                                        checked: book.allow_wilds,
+                                        onchange: move |e| draft.write().book_types[i].allow_wilds = e.checked(),
+                                    }
+                                    "Wild cards allowed"
+                                }
+                            }
+                            button {
+                                class: "ghost",
+                                "aria-label": "Remove {book.label}",
+                                onclick: move |_| remove_book_type(&mut draft.write(), i),
+                                "✕"
+                            }
+                        }
+                    }
+                }
+                div { class: "row",
+                    button { onclick: move |_| add_book_type(&mut draft.write()), "＋ Add a book type" }
+                }
+                Problems { messages: messages(&errors, RulesField::BookTypes) }
+            }
+
+            section { class: "card",
+                h2 { "Special ranks" }
+                p { class: "muted", "A book of one of these ranks counts as its special type instead of clean or dirty." }
+                div { class: "stack",
+                    for (i , special) in rules.special_ranks.iter().cloned().enumerate() {
+                        div { key: "{i}", class: "row",
+                            select {
+                                "aria-label": "Rank",
+                                onchange: move |e| {
+                                    if let Some(rank) = e.value().parse::<usize>().ok().and_then(|r| Rank::ALL.get(r)) {
+                                        draft.write().special_ranks[i].rank = *rank;
+                                    }
+                                },
+                                for (r , rank) in Rank::ALL.into_iter().enumerate() {
+                                    option { value: "{r}", selected: rank == special.rank, "{rank.label()}s" }
+                                }
+                            }
+                            span { class: "muted", "make a" }
+                            BookTypeSelect {
+                                choices: special_types.clone(),
+                                selected: special.book_type.clone(),
+                                missing: all_types
+                                    .iter()
+                                    .find(|(id, _)| *id == special.book_type)
+                                    .map_or("(missing)".to_string(), |(_, name)| format!("{name} (not special)")),
+                                label: "Book type for this rank",
+                                on_change: move |id| draft.write().special_ranks[i].book_type = id,
+                            }
+                            span { class: "muted", "book" }
+                            button {
+                                class: "ghost",
+                                "aria-label": "Remove this rank",
+                                onclick: move |_| { draft.write().special_ranks.remove(i); },
+                                "✕"
+                            }
+                        }
+                    }
+                }
+                div { class: "row",
+                    button {
+                        disabled: special_types.is_empty(),
+                        title: if special_types.is_empty() { "Add a special-rank book type first" } else { "" },
+                        onclick: move |_| { add_special_rank(&mut draft.write()); },
+                        "＋ Add a special rank"
+                    }
+                }
+                Problems { messages: messages(&errors, RulesField::SpecialRanks) }
+            }
+
+            section { class: "card",
+                h2 { "Making book" }
+                p { class: "muted", "Books a team must have before it may go out. Leave empty for no requirement." }
+                div { class: "stack",
+                    for (i , required) in rules.required_books.iter().cloned().enumerate() {
+                        div { key: "{i}", class: "row",
+                            Stepper {
+                                value: u32::from(required.count),
+                                min: 1,
+                                max: 9,
+                                label: "books needed",
+                                on_change: move |n: u32| draft.write().required_books[i].count = u8::try_from(n).unwrap_or(u8::MAX),
+                            }
+                            span { class: "muted", "×" }
+                            BookTypeSelect {
+                                choices: all_types.clone(),
+                                selected: required.book_type.clone(),
+                                missing: "(missing)",
+                                label: "Required book type",
+                                on_change: move |id| draft.write().required_books[i].book_type = id,
+                            }
+                            button {
+                                class: "ghost",
+                                "aria-label": "Remove this requirement",
+                                onclick: move |_| { draft.write().required_books.remove(i); },
+                                "✕"
+                            }
+                        }
+                    }
+                }
+                div { class: "row",
+                    button {
+                        disabled: rules.required_books.len() >= rules.book_types.len(),
+                        onclick: move |_| { add_required_book(&mut draft.write()); },
+                        "＋ Require a book"
+                    }
+                }
+                Problems { messages: messages(&errors, RulesField::RequiredBooks) }
+            }
+
+            section { class: "card",
+                h2 { "Scoring" }
+                div { class: "score-grid",
+                    ValueField { label: "Joker", value: rules.card_values.joker, on_change: move |n| draft.write().card_values.joker = n }
+                    ValueField { label: "2 (wild)", value: rules.card_values.two, on_change: move |n| draft.write().card_values.two = n }
+                    ValueField { label: "Ace", value: rules.card_values.ace, on_change: move |n| draft.write().card_values.ace = n }
+                    ValueField { label: "8 to King", value: rules.card_values.eight_to_king, on_change: move |n| draft.write().card_values.eight_to_king = n }
+                    ValueField { label: "4 to 7", value: rules.card_values.four_to_seven, on_change: move |n| draft.write().card_values.four_to_seven = n }
+                    ValueField { label: "Black 3", value: rules.card_values.black_three, on_change: move |n| draft.write().card_values.black_three = n }
+                    ValueField { label: "Red 3 laid down", value: rules.red_three.laid_down, on_change: move |n| draft.write().red_three.laid_down = n }
+                    ValueField { label: "Red 3 caught in hand", value: rules.red_three.caught, on_change: move |n| draft.write().red_three.caught = n }
+                    ValueField { label: "Going out bonus", value: rules.going_out_bonus, on_change: move |n| draft.write().going_out_bonus = n }
+                    ValueField { label: "Going down first bonus", value: rules.going_down_first_bonus, on_change: move |n| draft.write().going_down_first_bonus = n }
+                }
+            }
+        }
+    }
+}
+
+/// The core's messages for one section, if any.
+#[component]
+fn Problems(messages: Vec<String>) -> Element {
     rsx! {
-        main { class: "page", h1 { "Edit rules" } }
+        if !messages.is_empty() {
+            ul { class: "issues",
+                for message in messages {
+                    li { "{message}" }
+                }
+            }
+        }
+    }
+}
+
+#[component]
+fn ValueField(label: String, value: i32, on_change: EventHandler<i32>) -> Element {
+    rsx! {
+        label { class: "stepper-row",
+            span { "{label}" }
+            SignedInput { value, label: label.clone(), on_change }
+        }
+    }
+}
+
+#[component]
+fn BookTypeSelect(
+    choices: Vec<(BookTypeId, String)>,
+    selected: BookTypeId,
+    label: String,
+    /// What to show when `selected` isn't one of `choices`.
+    missing: String,
+    on_change: EventHandler<BookTypeId>,
+) -> Element {
+    // A choice that isn't allowed here still shows, so the problem message
+    // next to it makes sense.
+    let known = choices.iter().any(|(id, _)| *id == selected);
+    rsx! {
+        select {
+            "aria-label": "{label}",
+            onchange: move |e| on_change.call(BookTypeId::new(e.value())),
+            if !known {
+                option { value: "{selected}", selected: true, "{missing}" }
+            }
+            for (id , name) in choices {
+                option { value: "{id}", selected: id == selected, "{name}" }
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use hkf_core::presets::hand_knee_and_foot;
+
+    use crate::testing::{render_route, temp_store};
+
+    #[test]
+    fn the_editor_shows_every_section_for_custom_rules() {
+        let (_dir, store) = temp_store();
+        let mine = hand_knee_and_foot().duplicate("House rules");
+        store.save_preset(&mine).unwrap();
+        let html = render_route(&store, &format!("/rules/{}", mine.id));
+        for text in [
+            "Edit rules",
+            r#"value="House rules""#,
+            "Round 5",
+            ">Knee<",
+            "Cards in a book",
+            r#"value="Wild""#,
+            "Wild cards allowed",
+            ">7s<",
+            "Making book",
+            "Going down first bonus",
+        ] {
+            assert!(html.contains(text), "{text}: {html}");
+        }
+        // Nothing changed yet, so there is nothing to save.
+        assert!(html.contains(r#"class="primary big" disabled"#), "{html}");
+        assert!(!html.contains("problem"), "{html}");
+    }
+
+    #[test]
+    fn built_in_rules_cannot_be_edited() {
+        let (_dir, store) = temp_store();
+        let html = render_route(&store, "/rules/builtin-hkf");
+        assert!(html.contains("Duplicate them"), "{html}");
+        let html = render_route(&store, "/rules/no-such-rules");
+        assert!(html.contains("don't exist"), "{html}");
     }
 }
```

- [ ] **Step 3: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index e93526e..ca7e9d6 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -205,7 +205,9 @@ input, select {
   min-width: 0;
 }
 input:focus, select:focus { border-color: var(--accent); }
-input[type="number"] { width: 7em; font-variant-numeric: tabular-nums; }
+input[type="number"], input.number { width: 7em; font-variant-numeric: tabular-nums; }
+textarea { font: inherit; color: var(--text); background: var(--bg-sunken); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: var(--space-2) var(--space-3); min-height: 5em; resize: vertical; }
+textarea:focus { border-color: var(--accent); }
 details > summary { cursor: pointer; }
 label.field { display: flex; flex-direction: column; gap: var(--space-1); font-size: var(--text-sm); color: var(--text-muted); }
 label.check { display: inline-flex; align-items: center; gap: var(--space-2); cursor: pointer; }
@@ -312,6 +314,13 @@ pre.ascii { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; co
 .winner-name { color: var(--accent); }
 .player-row { padding-bottom: var(--space-2); border-bottom: 1px solid var(--border); }
 
+/* ---------- Rules, Themes, Settings ---------- */
+
+.round-label { min-width: 5.5em; }
+input.short { width: 7em; }
+.book-type { padding-bottom: var(--space-2); border-bottom: 1px solid var(--border); }
+.score-grid { display: grid; gap: var(--space-3) var(--space-6); grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); }
+
 /* ---------- Toasts and dialogs ---------- */
 
 .toasts { position: fixed; right: var(--space-5); bottom: var(--space-5); display: flex; flex-direction: column; gap: var(--space-2); z-index: 50; max-width: 420px; }
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p hkf-dioxus -- rule_editor inputs`
Expected: all pass, 5 in total across the test binaries it runs.

- [ ] **Step 5: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 6: Commit**

```bash
git add apps/dioxus/src/components/inputs.rs apps/dioxus/src/screens/rule_editor.rs shared/theme/base.css
git commit -m "feat(dioxus): rule editor"
```

### Task 9: Themes: previews, switching, upload, delete

Spec §7. Each preview is an `<iframe srcdoc>` holding the shared sample scoreboard (`shared/theme/preview.html`), the fonts and base.css. The theme's CSS rides in the iframe's `data-css` attribute, and a script in the preview copies it into a `<style>` with `textContent`: theme CSS is never parsed as HTML. Use switches at once and is remembered (`AppState::switch_theme`, which now also tracks the active slug). Upload uses Dioxus desktop's `<input type="file">` (it opens the system picker through `rfd`); the core validates the CSS. `live_check` now also proves, in the real window and under the real CSP, that previews get their CSS and that Use restyles the app.

**Files:**
- Create: `shared/theme/preview.html`
- Modify: `apps/dioxus/src/theme.rs`
- Modify: `apps/dioxus/src/state.rs`
- Modify: `apps/dioxus/src/screens/themes.rs`
- Modify: `apps/dioxus/examples/live_check.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Create `shared/theme/preview.html` with exactly this**

```html
<!-- A sample mini-scoreboard for theme previews (spec §7). Shared by both
     apps; they wrap it in a document with the fonts, base.css and the theme.
     Uses the same classes as the real screens, so a theme looks here as it
     will in the app. -->
<div class="app">
  <header class="topbar">
    <span class="brand"><span class="suits"><span class="suit-black">♠</span><span class="suit-red">♥</span><span class="suit-black">♣</span><span class="suit-red">♦</span></span>Hand, Knee &amp; Foot</span>
  </header>
  <main class="page">
    <div class="page-header">
      <h1>Round 3</h1>
      <button class="primary">Score round 3</button>
    </div>
    <div class="meta-strip"><span>Meld minimum <strong>120</strong></span><span class="tag">Round 3 of 4</span></div>
    <div class="standings">
      <div class="standing leader"><span class="rank">1</span><div><div class="team-name">Jason &amp; Kim</div><div class="players">2 books ahead</div></div><span class="total num">4,820</span></div>
      <div class="standing"><span class="rank">2</span><div><div class="team-name">Ann &amp; Bo</div></div><span class="total num">3,915</span></div>
    </div>
    <div class="book clean"><div class="face">K</div><div class="stack"><div class="kind">Clean</div><span class="muted">Red 3 caught <span class="neg">−100</span></span></div><span class="value num">570</span></div>
    <div class="row"><button>Scoreboard</button><button class="ghost">Cancel</button><span class="tag success">Went out</span></div>
  </main>
</div>
```

- [ ] **Step 2: Change `apps/dioxus/src/theme.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/theme.rs b/apps/dioxus/src/theme.rs
index 0c951a3..bc857e9 100644
--- a/apps/dioxus/src/theme.rs
+++ b/apps/dioxus/src/theme.rs
@@ -41,6 +41,37 @@ pub static FONT_FACES: LazyLock<String> = LazyLock::new(|| {
     face("Inter", INTER) + &face("Playfair Display", PLAYFAIR)
 });
 
+const PREVIEW_HTML: &str = include_str!("../../../shared/theme/preview.html");
+
+/// The document inside every theme preview `<iframe srcdoc>` (spec §7): the
+/// fonts, the base and a sample scoreboard. It holds no theme CSS: the
+/// iframe's `data-css` attribute carries it, and a script copies it into a
+/// `<style>` as text (never parsed as HTML), again whenever it changes.
+pub static PREVIEW_DOC: LazyLock<String> = LazyLock::new(|| {
+    format!(
+        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
+         <style>{fonts}</style><style>{BASE_CSS}</style>\
+         <style>html {{ zoom: 0.6; overflow: hidden; }} body {{ pointer-events: none; }}</style>\
+         <style id=\"theme\"></style>\
+         <script>\
+         const apply = () => {{ document.getElementById(\"theme\").textContent = frameElement.getAttribute(\"data-css\") || \"\"; }};\
+         apply();\
+         new MutationObserver(apply).observe(frameElement, {{ attributes: true, attributeFilter: [\"data-css\"] }});\
+         </script></head><body>{PREVIEW_HTML}</body></html>",
+        fonts = FONT_FACES.as_str(),
+    )
+});
+
+/// Switch to `slug` and remember it (spec §7): its CSS, for the active
+/// `<style>`. Nothing is saved if the theme can't be read.
+pub fn apply_theme(store: &Store, slug: &str) -> Result<String, StoreError> {
+    let css = store.theme_css(slug)?;
+    let (mut settings, _) = store.load_settings()?;
+    settings.active_theme = slug.to_string();
+    store.save_settings(&settings)?;
+    Ok(css)
+}
+
 /// The active theme's CSS, layered over the base. Midnight felt (the base
 /// itself) has none. A theme that is missing or unreadable falls back to
 /// Midnight felt; the second value says so, for a toast.
@@ -110,6 +141,32 @@ mod tests {
         hkf_core::theme::validate_css(&FONT_FACES).unwrap();
     }
 
+    #[test]
+    fn previews_get_their_theme_as_text_never_as_markup() {
+        assert!(PREVIEW_DOC.contains(r#"<style id="theme"></style>"#));
+        assert!(PREVIEW_DOC.contains("textContent = frameElement.getAttribute(\"data-css\")"));
+        assert!(PREVIEW_DOC.contains("Jason &amp; Kim"));
+        assert!(PREVIEW_DOC.contains("--accent: #d4af37"));
+    }
+
+    #[test]
+    fn applying_a_theme_remembers_it_and_a_missing_one_changes_nothing() {
+        let dir = tempfile::tempdir().unwrap();
+        let store = Store::open(dir.path()).unwrap();
+        let ocean = store
+            .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
+            .unwrap();
+        assert!(
+            apply_theme(&store, &ocean.slug)
+                .unwrap()
+                .contains("#3fa7d6")
+        );
+        assert_eq!(store.load_settings().unwrap().0.active_theme, ocean.slug);
+        assert!(apply_theme(&store, "gone").is_err());
+        assert_eq!(store.load_settings().unwrap().0.active_theme, ocean.slug);
+        assert_eq!(apply_theme(&store, BUILTIN_THEME_SLUG).unwrap(), "");
+    }
+
     #[test]
     fn missing_theme_falls_back_with_a_message() {
         let dir = tempfile::tempdir().unwrap();
```

- [ ] **Step 3: Change `apps/dioxus/src/state.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/state.rs b/apps/dioxus/src/state.rs
index 5f13d3e..5e07c81 100644
--- a/apps/dioxus/src/state.rs
+++ b/apps/dioxus/src/state.rs
@@ -6,6 +6,7 @@ use dioxus::prelude::*;
 use hkf_core::error::RosterError;
 use hkf_core::roster::Roster;
 use hkf_core::store::Store;
+use hkf_core::theme::BUILTIN_THEME_SLUG;
 
 use crate::model::players::RosterSession;
 use crate::theme;
@@ -25,7 +26,8 @@ pub struct AppState {
     /// Set at launch (`LaunchBuilder::with_context`); tests give a temp store.
     pub store: Signal<Arc<Store>>,
     pub roster: Signal<RosterSession>,
-    /// The active theme's CSS (empty for Midnight felt).
+    /// The active theme's slug, and its CSS (empty for Midnight felt).
+    pub active_theme: Signal<String>,
     pub theme_css: Signal<String>,
     pub toasts: Signal<Vec<Toast>>,
     next_toast: Signal<u64>,
@@ -70,11 +72,18 @@ impl AppState {
             }
         };
         let (css, theme_message) = theme::active_theme_css(&store, &active);
+        // A theme that couldn't be loaded means Midnight felt is showing.
+        let active = if theme_message.is_some() || active.is_empty() {
+            BUILTIN_THEME_SLUG.to_string()
+        } else {
+            active
+        };
         messages.extend(theme_message);
 
         let mut state = Self {
             store: Signal::new(store),
             roster: Signal::new(roster),
+            active_theme: Signal::new(active),
             theme_css: Signal::new(css),
             toasts: Signal::new(Vec::new()),
             next_toast: Signal::new(0),
@@ -110,6 +119,22 @@ impl AppState {
         }
     }
 
+    /// Switch theme now and remember it (spec §7); a failure is a toast and
+    /// leaves the current theme on.
+    pub fn switch_theme(&mut self, slug: &str) -> bool {
+        match theme::apply_theme(&self.store(), slug) {
+            Ok(css) => {
+                self.theme_css.set(css);
+                self.active_theme.set(slug.to_string());
+                true
+            }
+            Err(e) => {
+                self.error(format!("Couldn't switch theme: {e}"));
+                false
+            }
+        }
+    }
+
     pub fn info(&mut self, message: impl Into<String>) {
         self.push(message.into(), false);
     }
```

- [ ] **Step 4: Change `apps/dioxus/src/screens/themes.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/themes.rs b/apps/dioxus/src/screens/themes.rs
index ce07941..b898351 100644
--- a/apps/dioxus/src/screens/themes.rs
+++ b/apps/dioxus/src/screens/themes.rs
@@ -1,10 +1,248 @@
-//! Placeholder until Task 9.
+//! Themes: a live preview of each, switch, upload and delete (spec §7, §8.9).
 
 use dioxus::prelude::*;
+use hkf_core::error::{StoreError, ThemeError};
+use hkf_core::theme::{BUILTIN_THEME_SLUG, ThemeMeta};
+
+use crate::state::{AppState, use_app};
+use crate::theme::PREVIEW_DOC;
+
+#[derive(Debug, Clone, PartialEq)]
+struct ThemeCard {
+    meta: ThemeMeta,
+    /// Empty for Midnight felt.
+    css: String,
+}
+
+/// Every theme with its CSS. A theme deleted mid-scan is skipped; a listing
+/// error is a toast, and Midnight felt is always there.
+fn load_themes(app: &mut AppState) -> Vec<ThemeCard> {
+    let store = app.store();
+    let metas = match store.list_themes() {
+        Ok(metas) => metas,
+        Err(e) => {
+            app.error(format!("Couldn't list themes: {e}"));
+            vec![hkf_core::theme::builtin_theme()]
+        }
+    };
+    metas
+        .into_iter()
+        .filter_map(|meta| {
+            let css = store.theme_css(&meta.slug).ok()?;
+            Some(ThemeCard { meta, css })
+        })
+        .collect()
+}
 
 #[component]
 pub fn Themes() -> Element {
+    let mut app = use_app();
+    let mut themes = use_signal(move || load_themes(&mut app));
+    let mut confirming = use_signal(|| None::<String>);
+
+    let upload = move |e: FormEvent| async move {
+        for file in e.files() {
+            let name = file.name();
+            let added = match file.read_string().await {
+                Ok(css) => app
+                    .store()
+                    .import_theme(&name, &css)
+                    .map_err(|e| e.to_string()),
+                Err(e) => Err(e.to_string()),
+            };
+            match added {
+                Ok(meta) => {
+                    themes.set(load_themes(&mut app));
+                    app.info(format!(
+                        "Added “{}”. Choose Use to switch to it.",
+                        meta.name
+                    ));
+                }
+                Err(message) => app.error(format!("Couldn't add {name}: {message}")),
+            }
+        }
+    };
+    let mut delete = move |slug: String| {
+        match app.store().delete_theme(&slug) {
+            // Gone already (another window): the same outcome.
+            Ok(()) | Err(StoreError::Theme(ThemeError::NotFound(_))) => {
+                // The core has switched settings back to Midnight felt.
+                if *app.active_theme.peek() == slug {
+                    app.theme_css.set(String::new());
+                    app.active_theme.set(BUILTIN_THEME_SLUG.to_string());
+                }
+                themes.write().retain(|t| t.meta.slug != slug);
+                app.info("Theme deleted.");
+            }
+            Err(e) => app.error(format!("Couldn't delete the theme: {e}")),
+        }
+        confirming.set(None);
+    };
+
+    let active = app.active_theme.read().clone();
+
     rsx! {
-        main { class: "page", h1 { "Themes" } }
+        main { class: "page",
+            div { class: "page-header",
+                h1 { "Themes" }
+                div { class: "row",
+                    button {
+                        class: "ghost",
+                        disabled: active == BUILTIN_THEME_SLUG,
+                        onclick: move |_| { app.switch_theme(BUILTIN_THEME_SLUG); },
+                        "Reset to Midnight felt"
+                    }
+                    // The label is the button; the file input inside it opens
+                    // the system's file picker.
+                    label { class: "button primary",
+                        "Upload a theme…"
+                        input {
+                            class: "visually-hidden",
+                            r#type: "file",
+                            accept: ".css,text/css",
+                            onchange: upload,
+                        }
+                    }
+                }
+            }
+            div { class: "grid themes",
+                for card in themes() {
+                    ThemeTile {
+                        key: "{card.meta.slug}",
+                        active: card.meta.slug == active,
+                        confirming: confirming().as_deref() == Some(card.meta.slug.as_str()),
+                        on_use: move |slug: String| { app.switch_theme(&slug); },
+                        on_delete: move |slug: String| {
+                            if confirming().as_deref() == Some(slug.as_str()) {
+                                delete(slug)
+                            } else {
+                                confirming.set(Some(slug))
+                            }
+                        },
+                        on_keep: move |_| confirming.set(None),
+                        card,
+                    }
+                }
+            }
+            details { class: "card",
+                summary { "Make your own theme" }
+                p { class: "muted",
+                    "A theme is a CSS file that changes Midnight felt's design tokens. "
+                    "Anything it leaves out keeps its Midnight felt value. Themes can't load anything "
+                    "from the internet: use data: URLs for images and fonts."
+                }
+                pre { class: "code",
+                    "/* @name Ocean  @author You */\n:root {{\n  --bg: #0d1b2a;\n  --bg-elevated: #14283b;\n  --accent: #3fa7d6;\n  --accent-contrast: #04121c;\n}}"
+                }
+            }
+        }
+    }
+}
+
+#[component]
+fn ThemeTile(
+    card: ThemeCard,
+    active: bool,
+    confirming: bool,
+    on_use: EventHandler<String>,
+    on_delete: EventHandler<String>,
+    on_keep: EventHandler<()>,
+) -> Element {
+    let ThemeCard { meta, css } = card;
+    let slug = meta.slug.clone();
+    rsx! {
+        div { class: if active { "card theme-card active" } else { "card theme-card" },
+            iframe {
+                class: "theme-preview",
+                title: "Preview of {meta.name}",
+                tabindex: "-1",
+                srcdoc: PREVIEW_DOC.as_str(),
+                "data-css": "{css}",
+            }
+            div { class: "card-title",
+                div {
+                    h3 { "{meta.name}" }
+                    if let Some(author) = &meta.author {
+                        span { class: "muted", "by {author}" }
+                    }
+                }
+                if active {
+                    span { class: "tag success", "In use" }
+                }
+            }
+            div { class: "row",
+                if !active {
+                    button {
+                        class: "primary",
+                        onclick: {
+                            let slug = slug.clone();
+                            move |_| on_use.call(slug.clone())
+                        },
+                        "Use"
+                    }
+                }
+                if !meta.builtin {
+                    if confirming {
+                        span { class: "error", "Delete this theme?" }
+                        button {
+                            class: "danger",
+                            onclick: {
+                                let slug = slug.clone();
+                                move |_| on_delete.call(slug.clone())
+                            },
+                            "Delete"
+                        }
+                        button { class: "ghost", onclick: move |_| on_keep.call(()), "Keep" }
+                    } else {
+                        button {
+                            class: "ghost",
+                            onclick: move |_| on_delete.call(slug.clone()),
+                            "Delete…"
+                        }
+                    }
+                }
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use crate::testing::{render_route, temp_store};
+
+    /// The page without the (large) preview documents, for readable failures.
+    fn without_previews(html: &str) -> String {
+        let mut out = String::new();
+        let mut rest = html;
+        while let Some(start) = rest.find(r#"srcdoc=""#) {
+            out.push_str(&rest[..start]);
+            let after = &rest[start + 8..];
+            rest = after.find('"').map_or("", |end| &after[end + 1..]);
+        }
+        out + rest
+    }
+
+    #[test]
+    fn themes_preview_each_theme_and_mark_the_one_in_use() {
+        let (_dir, store) = temp_store();
+        store
+            .import_theme(
+                "ocean.css",
+                "/* @name Ocean @author Kim */ :root { --accent: #3fa7d6; }",
+            )
+            .unwrap();
+        let full = render_route(&store, "/themes");
+        assert_eq!(full.matches("srcdoc=").count(), 2);
+        let html = without_previews(&full);
+        assert!(html.contains("Midnight felt"), "{html}");
+        assert!(html.contains("Ocean"), "{html}");
+        assert!(html.contains("by Kim"), "{html}");
+        assert!(
+            html.contains("--accent: #3fa7d6"),
+            "the CSS rides in data-css: {html}"
+        );
+        assert_eq!(html.matches("In use").count(), 1, "{html}");
+        assert!(html.contains(r#"type="file""#), "{html}");
+        assert!(html.contains("Reset to Midnight felt"), "{html}");
     }
 }
```

- [ ] **Step 5: Change `apps/dioxus/examples/live_check.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/examples/live_check.rs b/apps/dioxus/examples/live_check.rs
index 4ef5e66..9acffc2 100644
--- a/apps/dioxus/examples/live_check.rs
+++ b/apps/dioxus/examples/live_check.rs
@@ -1,6 +1,7 @@
 //! Opens the real app in a real window, under the app's real
-//! Content-Security-Policy, clicks from Home to New Game, and checks what the
-//! webview shows. Server-side rendering tests can't catch a blank window
+//! Content-Security-Policy, clicks from Home to New Game and then to Themes,
+//! and checks what the webview shows: fonts, theme previews (each iframe
+//! must have its theme's CSS) and switching to a theme. Server-side rendering tests can't catch a blank window
 //! (e.g. a CSP that blocks the Dioxus bridge); this can.
 //!
 //! `cargo run -p hkf-dioxus --example live_check`
@@ -32,6 +33,13 @@ try {
     out.after_click = document.querySelector('h1')?.textContent;
     await document.fonts.ready;
     out.fonts = document.fonts.check('16px "Playfair Display"') && document.fonts.check('16px Inter');
+    [...document.querySelectorAll('nav a')].find(a => a.textContent.trim() === 'Themes')?.click();
+    await new Promise(r => setTimeout(r, 1500));
+    out.previews = [...document.querySelectorAll('iframe.theme-preview')]
+        .map(f => f.contentDocument?.getElementById('theme')?.textContent ?? null);
+    [...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Use')?.click();
+    await new Promise(r => setTimeout(r, 500));
+    out.accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
 } catch (e) {
     out.error = String(e);
 }
@@ -49,6 +57,8 @@ fn Check() -> Element {
             let ok = result.contains(r#""home":"Hand, Knee & Foot""#)
                 && result.contains(r#""after_click":"New game""#)
                 && result.contains(r#""fonts":true"#)
+                && result.contains(r#""previews":["",":root { --accent: #3fa7d6; }"]"#)
+                && result.contains(r##""accent":"#3fa7d6""##)
                 && result.contains(r#""violations":[]"#);
             println!("LIVE_CHECK {} {result}", if ok { "ok" } else { "FAILED" });
             let _ = std::fs::remove_dir_all(data_dir());
@@ -70,6 +80,9 @@ fn main() {
         std::process::exit(2);
     });
     let store = Store::open(data_dir()).expect("open a temp data folder");
+    store
+        .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
+        .expect("add a theme to preview");
     let csp = CSP.replace(
         "script-src 'self' 'unsafe-inline'",
         "script-src 'self' 'unsafe-inline' 'unsafe-eval'",
```

- [ ] **Step 6: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index ca7e9d6..0902aef 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -320,6 +320,14 @@ pre.ascii { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; co
 input.short { width: 7em; }
 .book-type { padding-bottom: var(--space-2); border-bottom: 1px solid var(--border); }
 .score-grid { display: grid; gap: var(--space-3) var(--space-6); grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); }
+.grid.themes { grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); }
+.theme-card { padding: var(--space-3); gap: var(--space-3); }
+.theme-card.active { border-color: var(--accent); box-shadow: var(--leader-glow); }
+.theme-preview { display: block; width: 100%; height: 200px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); }
+pre.code { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; font-size: var(--text-sm); background: var(--bg-sunken); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: var(--space-3); margin: 0; overflow-x: auto; }
+/* A file input inside a label styled as a button: the label is what shows. */
+.visually-hidden { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
+label.button:focus-within { box-shadow: var(--focus-ring); }
 
 /* ---------- Toasts and dialogs ---------- */
 
```

- [ ] **Step 7: Run the tests**

Run: `cargo test -p hkf-dioxus theme`
Expected: all pass, 8 in total across the test binaries it runs.

- [ ] **Step 8: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 9: Commit**

```bash
git add shared/theme/preview.html apps/dioxus/src/theme.rs apps/dioxus/src/state.rs apps/dioxus/src/screens/themes.rs apps/dioxus/examples/live_check.rs shared/theme/base.css
git commit -m "feat(dioxus): themes screen with live previews, switching and upload"
```

### Task 10: Settings

Spec §8.10: the theme (same switch as Themes) with Reset, the data folder with "Open data folder" (`open` / `explorer` / `xdg-open`), and the version.

**Files:**
- Create: `apps/dioxus/src/os.rs`
- Modify: `apps/dioxus/src/lib.rs`
- Modify: `apps/dioxus/src/screens/settings.rs`
- Modify: `shared/theme/base.css`

- [ ] **Step 1: Create `apps/dioxus/src/os.rs` with exactly this**

```rust
//! The one thing the app asks of the operating system directly.

use std::path::Path;

/// Show `path` in the system's file browser.
pub fn open_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    let mut child = std::process::Command::new(program).arg(path).spawn()?;
    // Reap it when it exits, so it doesn't linger as a zombie process.
    std::thread::spawn(move || child.wait());
    Ok(())
}
```

- [ ] **Step 2: Change `apps/dioxus/src/lib.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/lib.rs b/apps/dioxus/src/lib.rs
index a85447c..85153e8 100644
--- a/apps/dioxus/src/lib.rs
+++ b/apps/dioxus/src/lib.rs
@@ -5,6 +5,7 @@
 pub mod app;
 pub mod components;
 pub mod model;
+pub mod os;
 pub mod routes;
 pub mod screens;
 #[cfg(test)]
```

- [ ] **Step 3: Change `apps/dioxus/src/screens/settings.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/screens/settings.rs b/apps/dioxus/src/screens/settings.rs
index 1c47ac5..a2e935d 100644
--- a/apps/dioxus/src/screens/settings.rs
+++ b/apps/dioxus/src/screens/settings.rs
@@ -1,10 +1,101 @@
-//! Placeholder until Task 10.
+//! Settings: the theme and the data folder (spec §8.10).
 
 use dioxus::prelude::*;
+use hkf_core::theme::BUILTIN_THEME_SLUG;
+
+use crate::app::Route;
+use crate::os::open_folder;
+use crate::state::use_app;
+
+const VERSION: &str = env!("CARGO_PKG_VERSION");
 
 #[component]
 pub fn Settings() -> Element {
+    let mut app = use_app();
+    let themes = use_hook(move || match app.store().list_themes() {
+        Ok(themes) => themes,
+        Err(e) => {
+            app.error(format!("Couldn't list themes: {e}"));
+            vec![hkf_core::theme::builtin_theme()]
+        }
+    });
+    let folder = app.store().root().to_path_buf();
+    let active = app.active_theme.read().clone();
+
     rsx! {
-        main { class: "page", h1 { "Settings" } }
+        main { class: "page",
+            div { class: "page-header", h1 { "Settings" } }
+
+            section { class: "card",
+                h2 { "Theme" }
+                div { class: "row",
+                    select {
+                        "aria-label": "Theme",
+                        // Bound to the theme in use, so a failed switch
+                        // shows the theme that is still on.
+                        value: "{active}",
+                        onchange: move |e| { app.switch_theme(&e.value()); },
+                        for theme in themes {
+                            option { value: "{theme.slug}", selected: theme.slug == active, "{theme.name}" }
+                        }
+                    }
+                    button {
+                        class: "ghost",
+                        disabled: active == BUILTIN_THEME_SLUG,
+                        onclick: move |_| { app.switch_theme(BUILTIN_THEME_SLUG); },
+                        "Reset to Midnight felt"
+                    }
+                    Link { class: "button ghost", to: Route::Themes {}, "Manage themes" }
+                }
+                p { class: "faint",
+                    "If a theme ever makes the app unreadable, start it with "
+                    code { "--reset-theme" }
+                    "."
+                }
+            }
+
+            section { class: "card",
+                h2 { "Your data" }
+                p { class: "muted",
+                    "Games, players, rules and themes are plain files in this folder. "
+                    "Back it up or sync it like any other folder."
+                }
+                code { class: "path", "{folder.display()}" }
+                div { class: "row",
+                    button {
+                        onclick: move |_| {
+                            if let Err(e) = open_folder(&folder) {
+                                app.error(format!("Couldn't open the folder: {e}"));
+                            }
+                        },
+                        "Open data folder"
+                    }
+                }
+            }
+
+            section { class: "card",
+                h2 { "About" }
+                p { class: "muted", "Hand, Knee & Foot scorer, version {VERSION}." }
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+mod tests {
+    use crate::testing::{render_route, temp_store};
+
+    #[test]
+    fn settings_show_the_theme_and_the_data_folder() {
+        let (dir, store) = temp_store();
+        store
+            .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
+            .unwrap();
+        let html = render_route(&store, "/settings");
+        assert!(html.contains(r#"value="midnight-felt" selected"#), "{html}");
+        assert!(html.contains(">ocean<"), "{html}");
+        assert!(html.contains(&dir.path().display().to_string()), "{html}");
+        assert!(html.contains("Open data folder"), "{html}");
+        assert!(html.contains("--reset-theme"), "{html}");
     }
 }
```

- [ ] **Step 4: Change `shared/theme/base.css`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/shared/theme/base.css b/shared/theme/base.css
index 0902aef..4ce2899 100644
--- a/shared/theme/base.css
+++ b/shared/theme/base.css
@@ -324,7 +324,8 @@ input.short { width: 7em; }
 .theme-card { padding: var(--space-3); gap: var(--space-3); }
 .theme-card.active { border-color: var(--accent); box-shadow: var(--leader-glow); }
 .theme-preview { display: block; width: 100%; height: 200px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg); }
-pre.code { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; font-size: var(--text-sm); background: var(--bg-sunken); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: var(--space-3); margin: 0; overflow-x: auto; }
+pre.code, code.path { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; font-size: var(--text-sm); background: var(--bg-sunken); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: var(--space-3); margin: 0; overflow-x: auto; }
+code.path { display: block; overflow-wrap: anywhere; }
 /* A file input inside a label styled as a button: the label is what shows. */
 .visually-hidden { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
 label.button:focus-within { box-shadow: var(--focus-ring); }
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p hkf-dioxus settings`
Expected: all pass, 1 in total across the test binaries it runs.

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 7: Commit**

```bash
git add apps/dioxus/src/os.rs apps/dioxus/src/lib.rs apps/dioxus/src/screens/settings.rs shared/theme/base.css
git commit -m "feat(dioxus): settings screen"
```

### Task 11: Snapshots, README, smoke test, spec

The snapshot writer covers the new screens (with a finished game, custom rules and a theme). The README explains themes; the smoke test covers every new screen; the spec's follow-up list records what phase 2b settled and what is still open.

**Files:**
- Modify: `apps/dioxus/src/snapshots.rs`
- Modify: `README.md`
- Modify: `docs/smoke-test.md`
- Modify: `docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md`

- [ ] **Step 1: Change `apps/dioxus/src/snapshots.rs`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/apps/dioxus/src/snapshots.rs b/apps/dioxus/src/snapshots.rs
index d2b03cd..31f4c34 100644
--- a/apps/dioxus/src/snapshots.rs
+++ b/apps/dioxus/src/snapshots.rs
@@ -2,11 +2,13 @@
 //! progress, as a standalone HTML file to open in any browser. Run with
 //! `HKF_SNAPSHOT_DIR=/some/dir cargo test -p hkf-dioxus write_snapshots -- --ignored`.
 
+use chrono::Utc;
 use hkf_core::book::BookEntry;
 use hkf_core::cards::Rank;
-use hkf_core::presets::hand_knee_and_foot;
+use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
 use hkf_core::scoring::RoundEntry;
 
+use crate::model::session::GameSession;
 use crate::testing::{play_round, render_route_full, saved_game, temp_store};
 
 #[test]
@@ -47,12 +49,43 @@ fn write_snapshots() {
         ..RoundEntry::empty(teams[i])
     });
 
+    // A finished game (for History and Stats), custom rules and a theme.
+    let done = saved_game(&store, hand_and_foot());
+    let done_teams = done.team_ids();
+    play_round(&store, done.id, |i| RoundEntry {
+        books: vec![BookEntry::clean(Rank::Jack); 2 - i],
+        went_out: i == 0,
+        ..RoundEntry::empty(done_teams[i])
+    });
+    GameSession::load(&store, done.id)
+        .unwrap()
+        .update(&store, |g| g.finish(Utc::now()))
+        .unwrap();
+    let house = hand_knee_and_foot().duplicate("House rules");
+    store.save_preset(&house).unwrap();
+    store
+        .import_theme(
+            "ocean.css",
+            "/* @name Ocean @author Kim */ :root { --bg: #0d1b2a; --bg-elevated: #14283b; \
+             --bg-felt: radial-gradient(ellipse at 50% 0%, #1d3b57 0%, #0d1b2a 70%); \
+             --accent: #3fa7d6; --accent-hover: #63bde4; --accent-contrast: #04121c; \
+             --border: rgba(63, 167, 214, 0.2); --border-strong: rgba(63, 167, 214, 0.5); \
+             --accent-soft: rgba(63, 167, 214, 0.14); }",
+        )
+        .unwrap();
+
     let pages = [
         ("home", "/".to_string()),
         ("new-game", "/new".to_string()),
         ("scoreboard", format!("/game/{}", game.id)),
         ("score-round", format!("/game/{}/round/0", game.id)),
         ("summary", format!("/game/{}/summary/1", game.id)),
+        ("history", "/history".to_string()),
+        ("players", "/players".to_string()),
+        ("rules", "/rules".to_string()),
+        ("rule-editor", format!("/rules/{}", house.id)),
+        ("themes", "/themes".to_string()),
+        ("settings", "/settings".to_string()),
     ];
     for (name, path) in pages {
         let body = render_route_full(&store, &path);
```

- [ ] **Step 2: Change `README.md`**

Apply this patch (`git apply`), or make the same edits by hand:

````diff
diff --git a/README.md b/README.md
index e145092..7cb22d5 100644
--- a/README.md
+++ b/README.md
@@ -5,7 +5,8 @@ for macOS, Linux and Windows.
 
 - `crates/hkf-core`: all rules, scoring, validation and saving (no UI).
 - `apps/dioxus`: the Dioxus desktop app.
-- `shared/theme`: the Midnight felt stylesheet and bundled fonts, shared by the apps.
+- `shared/theme`: the Midnight felt stylesheet, the theme preview page and the bundled
+  fonts, shared by the apps.
 
 ## Run it
 
@@ -33,15 +34,16 @@ cargo test --workspace
 cargo clippy --workspace --all-targets -- -D warnings
 ```
 
-To check the real window (it renders, navigates, loads the fonts, and the
-Content-Security-Policy blocks nothing it needs), run:
+To check the real window (it renders, navigates, loads the fonts, previews and switches
+themes, and the Content-Security-Policy blocks nothing it needs), run:
 
 ```sh
 cargo run -p hkf-dioxus --example live_check
 ```
 
-It prints `LIVE_CHECK ok …` and exits 0. If it hangs, the webview never answered: check the
-CSP in `apps/dioxus/src/theme.rs` first.
+It prints `LIVE_CHECK ok …` and exits 0 within about 30 seconds. If it prints
+`LIVE_CHECK FAILED timeout`, the webview never answered: check the CSP in
+`apps/dioxus/src/theme.rs` first.
 
 To look at every screen without clicking through the app, write them as HTML files and
 open them in a browser:
@@ -52,8 +54,21 @@ HKF_SNAPSHOT_DIR=/tmp/hkf-snapshots cargo test -p hkf-dioxus write_snapshots --
 
 Before a release, run through [the smoke test](docs/smoke-test.md) on each platform.
 
-**Part 1 limits:** History, Players & Stats, the Rules editor, the Themes manager and Settings
-come in part 2. Until then, Home only offers the most recent unfinished game; older and
-finished games are saved but can't be opened from the app yet.
+## Themes
+
+A theme is one CSS file that overrides Midnight felt's design tokens (the variables at the
+top of `shared/theme/base.css`); anything it leaves out keeps the Midnight felt value.
+Upload one from **Themes**. An optional first comment names it:
+
+```css
+/* @name Ocean  @author You */
+:root {
+  --bg: #0d1b2a;
+  --accent: #3fa7d6;
+}
+```
+
+Themes can't load anything from the internet (no `@import`, only `data:` URLs and relative
+paths), and the app's Content-Security-Policy blocks remote content anyway.
 
 Fonts: Inter and Playfair Display, under the SIL Open Font License (`shared/theme/fonts`).
````

- [ ] **Step 3: Change `docs/smoke-test.md`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/docs/smoke-test.md b/docs/smoke-test.md
index fe11c38..7991aea 100644
--- a/docs/smoke-test.md
+++ b/docs/smoke-test.md
@@ -6,8 +6,8 @@ Run on macOS, Linux and Windows before a release, with a throwaway data folder:
 
 ## Dioxus app
 
-0. `cargo run -p hkf-dioxus --example live_check` prints `LIVE_CHECK ok`. If it hangs or the
-   app window is blank, open the webview's devtools (right-click → Inspect, in debug builds)
+0. `cargo run -p hkf-dioxus --example live_check` prints `LIVE_CHECK ok`. If it prints
+   `LIVE_CHECK FAILED timeout` or the app window is blank, open the webview's devtools (right-click → Inspect, in debug builds)
    and look for Content-Security-Policy errors in the console.
 1. The window opens on Home in Midnight felt: green felt, gold accents, serif headings.
    No Resume card yet.
@@ -41,4 +41,28 @@ Run on macOS, Linux and Windows before a release, with a throwaway data folder:
     in one, then save in the other: a dialog offers "Reload theirs" or "Overwrite with mine".
     Try both. If you were editing a round, "Reload theirs" keeps what you typed.
 12. Resize the window to its minimum width: score columns stack instead of overflowing.
-13. Quit, then run with `--reset-theme`: the app still starts in Midnight felt.
+13. **Navigation:** every page's top bar links to History, Players & Stats, Rules, Themes and
+    Settings; the current page's link is highlighted. Home also shows them as tiles. While
+    scoring a round or editing rules the links are hidden, so only Cancel (which asks) leaves.
+14. **History:** the finished game shows "Finished" and the winner with 🏆; the game in
+    progress shows its round. "View" / "Resume" open the scoreboard. "Delete…" asks first;
+    "Keep" cancels, "Delete" removes it (and Home's Resume card goes too, if it was that game).
+15. **Players & Stats:** add a player; adding the same name again (any case) is refused with a
+    message. Rename a player: the new name shows on the Scoreboard and History. Archive one:
+    they leave the list and New Game's suggestions, and appear under "Archived players" with
+    Restore. Stats list finished games only; the rules filter narrows them.
+16. **Rules:** built-ins have only Duplicate. Duplicate Hand, Knee & Foot: the copy opens in
+    the editor. Clear the name: "the rule set needs a name" appears under Name and Save is
+    disabled. Make round 2 optional: a message appears under Rounds. Remove the 5s book type:
+    its special rank and requirement go with it. Change a bonus to a negative number by
+    typing "-" first. Cancel asks before discarding. Save, then start a New Game: the copy
+    is offered. Delete it from Rules ("Delete…" asks first); games played with it still open.
+17. **Themes:** save this as `ocean.css` and upload it with "Upload a theme…":
+    `/* @name Ocean */ :root { --bg: #0d1b2a; --bg-elevated: #14283b; --accent: #3fa7d6; }`.
+    Its preview shows blue; Midnight felt's shows gold. "Use" switches the whole app at once
+    and survives a restart. Upload a file containing `@import url("https://example.com/x.css");`:
+    it is refused with a message. "Reset to Midnight felt" switches back. Delete Ocean while
+    it is in use: the app returns to Midnight felt.
+18. **Settings:** the theme menu switches themes too. "Open data folder" opens the folder in
+    the system's file browser, and it holds `games/`, `presets/`, `themes/` and `roster.json`.
+19. Quit, then run with `--reset-theme`: the app still starts in Midnight felt.
```

- [ ] **Step 4: Change `docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md`**

Apply this patch (`git apply`), or make the same edits by hand:

```diff
diff --git a/docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md b/docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md
index 777818d..60e48b4 100644
--- a/docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md
+++ b/docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md
@@ -292,7 +292,8 @@ struct Player { id: PlayerId, name: String, archived: bool, created_at }
   always offer "Reset to Midnight felt", and the app can be started with `--reset-theme`.
 - Optional metadata header: `/* @name Ocean  @author Jason */`. Without it, the name comes from the
   filename.
-- **Upload:** a file picker (`rfd` in Dioxus, the dialog plugin in Tauri) chooses a file, and the
+- **Upload:** a file picker (Dioxus desktop's `<input type="file">`, which uses `rfd`; the dialog
+  plugin in Tauri) chooses a file, and the
   core validates it with `lightningcss`. It rejects files that fail to parse, use `@import`,
   contain `</style`, or reference anything other than `data:` URLs and relative paths (themes must
   work offline and not fetch remote content). Valid files are copied to `themes/<slug>.css`.
@@ -375,7 +376,10 @@ soft gold glow on the leader).
 
 - `ValidationIssue` — one field-addressable round-entry problem. `validate_round` returns
   `Vec<ValidationIssue>`; a rejected save returns `ValidationError(Vec<ValidationIssue>)`.
-- `RulesError` — invalid RuleSet (first problem found).
+- `RulesError` — invalid RuleSet. `validate` returns the first problem, `validate_all` every
+  one; `field()` names the part of the RuleSet it belongs to (`RulesField`).
+- `BookError` — why a book is invalid (no natural card, too many wilds, …); `field()` says
+  whether the face or the wild-card counts need fixing (`BookField`).
 - `GameError` — invalid teams, finished game, no such round, `Rules(..)`, `Validation(..)`.
 - `RosterError` — `EmptyName`, `DuplicateName`, `NotFound`.
 - `StoreError` — `Io`, `Parse`, `Conflict`, `Deleted`, `UnsupportedSchema`, `NotFound`,
@@ -389,18 +393,16 @@ conflict dialog. Tauri commands map errors to a serializable `{ kind, message, d
 
 ### Known follow-ups for the UI phases
 
-- **Rules editor feedback:** add `RuleSet::validate_all() -> Vec<RulesError>` and a field mapping
-  for each error (like `Field` for rounds), so neither UI maps errors to form fields itself.
-- `evaluate_book` returns a `String` error; a structured `BookError` would let the UI highlight
-  the right control.
+Done in phase 2b: `RuleSet::validate_all()` with `RulesError::field()` → `RulesField`; the
+structured `BookError` with `field()` → `BookField` (`Face` or `Wilds`); stable team keys in
+New Game; roster and theme changes go through `AppState` (`change_roster`, `switch_theme`).
+
+Still open:
+
 - `Game::new` could apply `default_team_name` to blank team names so both apps agree.
-- **Dioxus part 2:** game screens load their game once per mount (`use_game`); any navigation
-  between two routes of the same screen (e.g. History → another game's Scoreboard while one is
-  open, or next/previous round) must key the screen by `id`/`index` or reload on change.
-  Players & Stats and theme switching must write through `AppState` (`roster`, `theme_css`) and
-  reuse `RosterSession`'s reload-and-retry, so open screens never show stale names.
-  New Game's team drafts need stable ids (not indexes) as keys before teams can be removed
-  mid-typing without moving half-typed search text.
+- **Dioxus:** game screens load their game once per mount (`use_game`). No route in phase 2
+  goes from one game or round to another on the same screen; anything that does (e.g.
+  next/previous round) must key the screen by `id`/`index` or reload on change.
 
 ## 11. Delivery phases
 
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --workspace`
Expected: all pass, 184 in total across the test binaries it runs.

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (Everything above is already rustfmt-clean; if `--check` complains, something was mistyped.)

- [ ] **Step 7: Commit**

```bash
git add apps/dioxus/src/snapshots.rs README.md docs/smoke-test.md docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md
git commit -m "docs: part-2 snapshots, README, smoke test and spec follow-ups"
```

### Task 12: Look at it

- [ ] **Step 1: Check the real window**

Run: `cargo run -p hkf-dioxus --example live_check`
Expected, within about 30 s, and exit 0:
`LIVE_CHECK ok {"violations":[],"home":"Hand, Knee & Foot","after_click":"New game","fonts":true,"previews":["",":root { --accent: #3fa7d6; }"],"accent":"#3fa7d6"}`
If `previews` holds `null`s, the preview script didn't run: look for Content-Security-Policy errors (run the app, right-click → Inspect) and compare `PREVIEW_DOC` in `theme.rs` with Task 9.

- [ ] **Step 2: Run the app on a throwaway data folder**

Run: `HKF_DATA_DIR=$(mktemp -d) cargo run -p hkf-dioxus`
Expected: follow `docs/smoke-test.md` (steps 13–18 are new; 19 is part 1's last step) and note anything that looks or behaves wrong. Theme upload opens the system file picker, which no automated check covers.

- [ ] **Step 3: Snapshot every screen**

Run: `HKF_SNAPSHOT_DIR=/tmp/hkf-snapshots cargo test -p hkf-dioxus write_snapshots -- --ignored`
Expected: part 1's five pages plus `history.html`, `players.html`, `rules.html`, `rule-editor.html`, `themes.html` and `settings.html`, each looking like the app when opened in a browser (theme previews included).

No commit: this task only checks the result.
