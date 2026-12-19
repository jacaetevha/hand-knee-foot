//! Score Round: one column per team (spec §8.4). The core scores and
//! validates every keystroke; Save stays disabled until the round is valid.

use std::cmp::Ordering;

use chrono::Utc;
use dioxus::prelude::*;
use meldfelt_core::book::{BookEntry, BookFace, BookField};
use meldfelt_core::cards::Rank;
use meldfelt_core::error::{Field, GameError, ValidationIssue};
use meldfelt_core::ids::GameId;
use meldfelt_core::rules::{BookKind, RuleSet};
use meldfelt_core::scoring::{BookLine, RoundEntry, RoundScore};

use crate::app::Route;
use crate::components::card_counter::CountedPoints;
use crate::components::inputs::Stepper;
use crate::components::playing_card::{PlayingCard, face_name};
use crate::model::counter::pile_label;
use crate::model::format;
use crate::model::round_draft::{
    RoundDraft, black_three_choices, black_three_issues, book_issue, issues_for,
    went_down_first_label,
};
use crate::model::session::team_label;
use crate::screens::{ConflictResolver, LoadFailed, use_game};
use crate::state::use_app;

#[component]
pub fn ScoreRound(id: GameId, index: usize) -> Element {
    let app = use_app();
    let nav = use_navigator();
    let handle = use_game(id);
    // Hooks first, before any early return (hook order must not change).
    let draft = use_signal(move || match &*handle.session.peek() {
        Ok(session) => {
            let teams = session.game.team_ids();
            match session.game.rounds.get(index) {
                Some(round) => RoundDraft::from_entries(&teams, &round.entries),
                None => RoundDraft::new(&teams),
            }
        }
        Err(_) => RoundDraft::new(&[]),
    });
    // What the form started as (to warn before Cancel throws changes away),
    // and whether we opened it to record a new round (vs. edit an old one).
    let initial = use_hook(move || draft.peek().clone());
    let opened_new = use_hook(move || match &*handle.session.peek() {
        Ok(session) => index >= session.game.rounds.len(),
        Err(_) => false,
    });
    let mut confirm_cancel = use_signal(|| false);

    let game = match &*handle.session.read() {
        Ok(session) => session.game.clone(),
        Err(message) => return rsx! { LoadFailed { message: message.clone() } },
    };
    let editing = index < game.rounds.len();
    let teams = game.team_ids();

    if !editing && (index > game.rounds.len() || game.is_finished()) {
        return rsx! {
            main { class: "page",
                div { class: "card",
                    h2 { "Round {index + 1} can't be scored" }
                    p { class: "muted", "It isn't the next round of this game." }
                    Link { class: "button primary", to: Route::Scoreboard { id }, "Back to the scoreboard" }
                }
            }
        };
    }

    let rules = game.rules.clone();
    let round_rule = rules.rounds.get(index).copied();
    let scores = draft.read().scores(&rules);
    let decks = game.decks();
    let issues = draft.read().issues(&rules, &teams, decks);
    let general: Vec<ValidationIssue> = issues
        .iter()
        .filter(|i| i.team.is_none())
        .cloned()
        .collect();
    let can_save = issues.is_empty();
    let dirty = *draft.read() != initial;
    let roster = app.roster.read().roster.clone();

    let after_save = move || {
        if opened_new {
            nav.push(Route::RoundSummary { id, index });
        } else {
            nav.push(Route::Scoreboard { id });
        }
    };
    let save = move |_| {
        let entries = draft.read().entries.clone();
        // Decide record vs. edit from the game as it is now, not as it was
        // when the screen rendered: a second click (or a reload after a
        // conflict) then edits round `index` instead of adding another round.
        let saved = handle.apply(app, move |g| match index.cmp(&g.rounds.len()) {
            Ordering::Less => g.edit_round(index, entries, Utc::now()),
            Ordering::Equal => g.record_round(entries, Utc::now()),
            Ordering::Greater => Err(GameError::RoundNotFound(index)),
        });
        if saved {
            after_save();
        }
    };
    // "Reload theirs" keeps what was typed here, unless the round we were
    // recording now exists (someone else recorded it): then saving would
    // overwrite their round, so go back to the scoreboard instead.
    let mut toasts = app;
    let mut reloaded = move || {
        let taken = match &*handle.session.peek() {
            Ok(session) => opened_new && index < session.game.rounds.len(),
            Err(_) => true,
        };
        if taken {
            toasts.error(format!(
                "Round {} was recorded somewhere else, so your entries weren't saved.",
                index + 1
            ));
            nav.push(Route::Scoreboard { id });
        } else if opened_new {
            toasts.info("Your entries are still here. Save again to keep them.");
        } else {
            toasts.error(format!(
                "Round {} may have been changed elsewhere too. Your entries are still here; \
                 saving replaces their version.",
                index + 1
            ));
        }
    };

    rsx! {
        main { class: "page",
            div { class: "page-header sticky",
                div { class: "stack",
                    h1 { if editing { "Edit round {index + 1}" } else { "Score round {index + 1}" } }
                    div { class: "meta-strip",
                        span { "{rules.name}" }
                        span { strong { "{decks}" } " decks" }
                        if let Some(rule) = round_rule {
                            span { "Meld minimum " strong { "{format::points(rule.meld_minimum.into())}" } }
                            if rule.optional { span { class: "tag", "Optional round" } }
                        }
                    }
                }
                div { class: "stack header-actions",
                    if !can_save {
                        span { class: "error",
                            if issues.len() == 1 { "Fix 1 problem to save" } else { "Fix {issues.len()} problems to save" }
                        }
                    }
                    div { class: "row spread",
                        if confirm_cancel() {
                            span { class: "muted", "Discard this round's entries?" }
                            button { class: "danger", onclick: move |_| { nav.push(Route::Scoreboard { id }); }, "Discard" }
                            button { onclick: move |_| confirm_cancel.set(false), "Keep editing" }
                        } else {
                            button {
                                class: "ghost",
                                onclick: move |_| {
                                    if dirty {
                                        confirm_cancel.set(true);
                                    } else {
                                        nav.push(Route::Scoreboard { id });
                                    }
                                },
                                "Cancel"
                            }
                        }
                        button { class: "primary big", disabled: !can_save, onclick: save, "Save round" }
                    }
                }
            }
            if !rules.notes.is_empty() {
                p { class: "muted", "{rules.notes}" }
            }
            div { class: "columns",
                for ((team, entry), score) in game.teams.iter().zip(draft.read().entries.iter().cloned()).zip(scores) {
                    TeamColumn {
                        key: "{team.id}",
                        name: team_label(team, &roster),
                        entry,
                        score,
                        issues: issues_for(&issues, team.id),
                        rules: rules.clone(),
                        draft,
                    }
                }
            }
            if !general.is_empty() {
                ul { class: "issues",
                    for issue in general {
                        li { "{issue.message}" }
                    }
                }
            }
            ConflictResolver {
                handle,
                on_resolved: move |mine: bool| if mine { after_save() } else { reloaded() },
            }
        }
    }
}

#[component]
fn TeamColumn(
    name: String,
    entry: RoundEntry,
    score: RoundScore,
    issues: Vec<ValidationIssue>,
    rules: RuleSet,
    draft: Signal<RoundDraft>,
) -> Element {
    let team = entry.team;
    let mut draft = draft;
    let has_wild_books = rules.book_type_of_kind(BookKind::Wild).is_some();
    let piles: Vec<String> = rules
        .piles
        .iter()
        .map(|p| pile_label(*p).to_string())
        .collect();
    // Book and black-3 problems show next to their own controls.
    let field_issues: Vec<String> = issues
        .iter()
        .filter(|i| !matches!(i.field, Field::Book { .. } | Field::BlackThrees))
        .map(|i| i.message.clone())
        .collect();
    let black_issues = black_three_issues(&issues);
    let black_choices = black_three_choices(&rules.black_three_meld);
    let mut edit = move |change: Box<dyn FnOnce(&mut RoundEntry)>| draft.write().edit(team, change);

    rsx! {
        section { class: "card team-column",
            h3 {
                span { "{name}" }
                span { class: "subtotal", "{format::signed(score.total)}" }
            }

            div { class: "stack",
                strong { "Books" }
                div { class: "card-picker", role: "group", "aria-label": "Add a book",
                    for rank in Rank::ALL {
                        button {
                            class: "card-pick",
                            title: "Add a book of {face_name(BookFace::Rank(rank))}",
                            "aria-label": "Add a book of {face_name(BookFace::Rank(rank))}",
                            onclick: {
                                let rules = rules.clone();
                                move |_| draft.write().add_book(&rules, team, BookFace::Rank(rank))
                            },
                            PlayingCard { face: BookFace::Rank(rank) }
                        }
                    }
                    if has_wild_books {
                        button {
                            class: "card-pick",
                            title: "Add a book of wild cards",
                            "aria-label": "Add a book of wild cards",
                            onclick: {
                                let rules = rules.clone();
                                move |_| draft.write().add_book(&rules, team, BookFace::Wild)
                            },
                            PlayingCard { face: BookFace::Wild }
                        }
                    }
                }
                div { class: "books",
                    for (book_index, (book, line)) in entry.books.iter().cloned().zip(score.books.iter().cloned()).enumerate() {
                        BookRow {
                            key: "{book_index}",
                            kind: line.value().and_then(|v| rules.book_type(&v.book_type)).map(|t| t.kind),
                            book,
                            line,
                            problem: book_issue(&issues, book_index).map(str::to_string),
                            book_size: rules.book_size,
                            can_add: rules.add_to_full_books,
                            on_change: move |next: BookEntry| edit(Box::new(move |e| e.books[book_index] = next)),
                            on_remove: move |_| draft.write().remove_book(team, book_index),
                        }
                    }
                }
                if !entry.books.is_empty() {
                    div { class: "stepper-row",
                        span { class: "muted", "Books" }
                        strong { class: "num", "{format::points(score.books_total)}" }
                    }
                }
            }

            div { class: "stack",
                strong { "Red 3s" }
                div { class: "stepper-row",
                    span { "Laid down" }
                    Stepper {
                        value: u32::from(entry.red_threes_laid),
                        max: u32::from(u8::MAX),
                        label: "red 3s laid down",
                        on_change: move |n: u32| edit(Box::new(move |e| e.red_threes_laid = u8::try_from(n).unwrap_or(u8::MAX))),
                    }
                }
                div { class: "stepper-row",
                    span { "Caught in hand" }
                    Stepper {
                        value: u32::from(entry.red_threes_caught),
                        max: u32::from(u8::MAX),
                        label: "red 3s caught",
                        on_change: move |n: u32| edit(Box::new(move |e| e.red_threes_caught = u8::try_from(n).unwrap_or(u8::MAX))),
                    }
                }
            }

            div { class: "stack",
                CountedPoints {
                    label: "Other cards on the table",
                    value: entry.other_table_points,
                    values: rules.card_values,
                    piles: vec!["Table".to_string()],
                    on_change: move |n| edit(Box::new(move |e| e.other_table_points = n)),
                }
                CountedPoints {
                    label: "Cards left in hand",
                    value: entry.held_points,
                    values: rules.card_values,
                    piles,
                    on_change: move |n| edit(Box::new(move |e| e.held_points = n)),
                }
            }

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
                    input {
                        r#type: "checkbox",
                        checked: entry.went_out,
                        onchange: move |e| draft.write().set_went_out(team, e.checked()),
                    }
                    "Went out ({format::signed(rules.going_out_bonus.into())})"
                }
            }

            // Shown when already set too, so a count these rules don't allow
            // (e.g. from a hand-edited file) can be seen and cleared.
            if !rules.black_three_meld.is_off() || entry.black_threes_melded != 0 {
                div { class: "stack",
                    strong { "Black 3s melded going out" }
                    div { class: "chips", role: "group", "aria-label": "Black 3s melded going out",
                        for (count, text) in black_choices {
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
                ul { class: "issues",
                    for message in field_issues {
                        li { "{message}" }
                    }
                }
            }
        }
    }
}

#[component]
fn BookRow(
    kind: Option<BookKind>,
    book: BookEntry,
    line: BookLine,
    problem: Option<String>,
    book_size: u8,
    /// The rules allow adding cards to a full book.
    can_add: bool,
    on_change: EventHandler<BookEntry>,
    on_remove: EventHandler<()>,
) -> Element {
    let face = book.face;
    let (class, label, value) = match &line {
        BookLine::Valid(v) => {
            let class = match kind {
                Some(BookKind::Clean) => "book clean",
                Some(BookKind::Wild) => "book wild",
                Some(BookKind::Special) => "book special",
                _ => "book",
            };
            (class, v.label.clone(), format::points(v.total))
        }
        BookLine::Invalid { .. } => (
            "book invalid",
            "Not a valid book".to_string(),
            "—".to_string(),
        ),
    };
    // Outline the control to fix: the face, the 2s / Jokers steppers, or
    // the added cards.
    let field = match &line {
        BookLine::Invalid { error } => Some(error.field()),
        BookLine::Valid(_) => None,
    };
    let class_for = |base: &'static str, of: BookField| {
        if field == Some(of) {
            format!("{base} needs-fix")
        } else {
            base.to_string()
        }
    };
    let face_class = class_for("face", BookField::Face);
    let wilds_class = class_for("wilds", BookField::Wilds);
    let added_class = class_for("wilds", BookField::Added);
    // Every card in the book, added ones included: the most 2s or Jokers.
    let cards = book.cards(book_size);
    // Shown when already set too, so added cards these rules don't allow
    // (e.g. after the rules changed) can be seen and cleared.
    let show_added = can_add || book.added > 0;
    let message = problem.or(match line {
        BookLine::Invalid { error } => Some(error.to_string()),
        BookLine::Valid(_) => None,
    });

    rsx! {
        div { class: "{class}",
            div { class: "{face_class}", title: "A book of {face_name(face)}",
                PlayingCard { face }
            }
            div { class: "stack",
                div { class: "kind", "{label}" }
                if book.face == BookFace::Wild {
                    // A wild book is all wild cards: pick the jokers and the
                    // rest are 2s, so the book always stays full.
                    div { class: "{wilds_class}",
                        span { "Jokers " Stepper {
                            value: u32::from(book.jokers),
                            max: cards,
                            label: "jokers in this wild book",
                            on_change: {
                                let book = book.clone();
                                move |n: u32| on_change.call(wild_book(&book, cards, n))
                            },
                        } }
                        span { class: "faint", "2s: {book.twos}" }
                    }
                } else {
                    div { class: "{wilds_class}",
                        span { "2s " Stepper {
                            value: u32::from(book.twos),
                            max: cards,
                            label: "2s in this book",
                            on_change: {
                                let book = book.clone();
                                move |n: u32| on_change.call(BookEntry { twos: u8::try_from(n).unwrap_or(u8::MAX), ..book.clone() })
                            },
                        } }
                        span { "Jokers " Stepper {
                            value: u32::from(book.jokers),
                            max: cards,
                            label: "jokers in this book",
                            on_change: {
                                let book = book.clone();
                                move |n: u32| on_change.call(BookEntry { jokers: u8::try_from(n).unwrap_or(u8::MAX), ..book.clone() })
                            },
                        } }
                    }
                }
                if show_added {
                    div { class: "{added_class}",
                        span { title: "Cards added after the book was full, wild cards included",
                            "Added " Stepper {
                                value: u32::from(book.added),
                                max: u32::from(u8::MAX - book_size),
                                label: "cards added to this full book",
                                on_change: {
                                    let book = book.clone();
                                    move |n: u32| on_change.call(with_added(&book, book_size, n))
                                },
                            }
                        }
                    }
                }
                if let Some(message) = message {
                    span { class: "error", role: "alert", "{message}" }
                }
            }
            div { class: "stack",
                span { class: "value num", "{value}" }
                button { class: "ghost", "aria-label": "Remove this book", onclick: move |_| on_remove.call(()), "✕" }
            }
        }
    }
}

/// A wild-card book of `cards` cards with `jokers` Jokers; the rest are 2s.
fn wild_book(book: &BookEntry, cards: u32, jokers: u32) -> BookEntry {
    let jokers = jokers.min(cards);
    BookEntry {
        jokers: u8::try_from(jokers).unwrap_or(u8::MAX),
        twos: u8::try_from(cards - jokers).unwrap_or(u8::MAX),
        ..book.clone()
    }
}

/// `book` with `added` cards beyond a full book. A wild-card book stays all
/// wild cards: its Jokers are kept (as many as fit) and the rest are 2s.
fn with_added(book: &BookEntry, book_size: u8, added: u32) -> BookEntry {
    let added = u8::try_from(added).unwrap_or(u8::MAX);
    let next = book.clone().with_added(added);
    match next.face {
        BookFace::Wild => {
            let cards = next.cards(book_size);
            wild_book(&next, cards, u32::from(next.jokers))
        }
        BookFace::Rank(_) => next,
    }
}

#[cfg(test)]
mod tests {
    use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};

    use crate::testing::{render_route, saved_game, temp_store};

    #[test]
    fn score_round_has_a_column_per_team_and_save_starts_valid() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_knee_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(html.contains("Score round 1"), "{html}");
        assert!(html.contains("Ann & Bo"), "{html}");
        assert!(html.contains(">Wild<"), "HKF offers wild books: {html}");
        assert!(html.contains("Went down first"), "{html}");
        // An empty round is valid, so Save starts enabled.
        assert!(html.contains("Save round"), "{html}");
        assert!(!html.contains(r#"class="primary big" disabled"#), "{html}");
    }

    #[test]
    fn an_invalid_round_says_why_save_is_disabled_above_the_buttons() {
        use meldfelt_core::book::BookEntry;
        use meldfelt_core::game::RoundRecord;
        use meldfelt_core::scoring::RoundEntry;

        let (_dir, store) = temp_store();
        let mut game = saved_game(&store, hand_knee_and_foot());
        // Two all-Joker wild books need 14 Jokers; 4 players' decks have fewer.
        let mut entries: Vec<RoundEntry> =
            game.team_ids().into_iter().map(RoundEntry::empty).collect();
        entries[0].books = vec![BookEntry::wild(0, 7), BookEntry::wild(0, 7)];
        game.rounds.push(RoundRecord { entries });
        store.save_game_overwrite(&game).unwrap();

        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(html.contains(r#"class="primary big" disabled"#), "{html}");
        assert!(html.contains("Fix 2 problems to save"), "{html}");
    }

    #[test]
    fn books_can_take_added_cards_only_when_the_rules_allow() {
        use meldfelt_core::book::BookEntry;
        use meldfelt_core::cards::Rank;
        use meldfelt_core::game::RoundRecord;
        use meldfelt_core::scoring::RoundEntry;

        let html_with_a_book = |rules| {
            let (_dir, store) = temp_store();
            let mut game = saved_game(&store, rules);
            let mut entries: Vec<RoundEntry> =
                game.team_ids().into_iter().map(RoundEntry::empty).collect();
            entries[0].books = vec![BookEntry::clean(Rank::Eight)];
            game.rounds.push(RoundRecord { entries });
            store.save_game_overwrite(&game).unwrap();
            render_route(&store, &format!("/game/{}/round/0", game.id))
        };
        let hf = html_with_a_book(hand_and_foot());
        assert!(hf.contains("cards added to this full book"), "{hf}");
        let hkf = html_with_a_book(hand_knee_and_foot());
        assert!(!hkf.contains("cards added to this full book"), "{hkf}");
    }

    #[test]
    fn adding_to_a_wild_book_keeps_it_all_wild_cards() {
        use meldfelt_core::book::BookEntry;
        use meldfelt_core::cards::Rank;

        let book = super::with_added(&BookEntry::wild(4, 3), 7, 2);
        assert_eq!(book, BookEntry::wild(6, 3).with_added(2));
        // Fewer cards: Jokers that no longer fit are dropped.
        let book = super::with_added(&BookEntry::wild(0, 7).with_added(2), 7, 0);
        assert_eq!(book, BookEntry::wild(0, 7));
        let book = super::with_added(&BookEntry::dirty(Rank::King, 1, 0), 7, 1);
        assert_eq!(book, BookEntry::dirty(Rank::King, 1, 0).with_added(1));
    }

    #[test]
    fn score_round_for_a_round_that_isnt_next_says_so() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/3", game.id));
        assert!(html.contains("can't be scored"), "{html}");
    }

    #[test]
    fn an_invalid_book_outlines_the_control_to_fix() {
        use dioxus::prelude::*;
        use meldfelt_core::book::{BookEntry, evaluate_book};
        use meldfelt_core::cards::Rank;
        use meldfelt_core::scoring::BookLine;

        fn root() -> Element {
            let book = BookEntry::dirty(Rank::King, 3, 1);
            let error = evaluate_book(&hand_and_foot(), &book).unwrap_err();
            rsx! {
                super::BookRow {
                    kind: None,
                    book,
                    line: BookLine::Invalid { error },
                    problem: None,
                    book_size: 7,
                    can_add: false,
                    on_change: |_| {},
                    on_remove: |_| {},
                }
            }
        }
        let html = crate::testing::render(root);
        assert!(html.contains(r#"class="wilds needs-fix""#), "{html}");
        assert!(html.contains(r#"class="face""#), "{html}");
        assert!(html.contains("at most 3 wild cards"), "{html}");
    }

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
        use meldfelt_core::rules::BlackThreeMeld;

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
        use meldfelt_core::game::RoundRecord;
        use meldfelt_core::scoring::RoundEntry;

        let (_dir, store) = temp_store();
        let mut game = saved_game(&store, hand_and_foot());
        let mut entries: Vec<RoundEntry> =
            game.team_ids().into_iter().map(RoundEntry::empty).collect();
        entries[0].black_threes_melded = 3; // without going out
        game.rounds.push(RoundRecord { entries });
        store.save_game_overwrite(&game).unwrap();

        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert_eq!(
            html.matches("only the team that goes out can meld black 3s")
                .count(),
            1,
            "{html}"
        );
        assert!(html.contains("Fix 1 problem to save"), "{html}");
        assert!(html.contains(">Black 3s<"), "the +115 line: {html}");
    }

    #[test]
    fn black_threes_the_rules_dont_allow_can_still_be_cleared() {
        use meldfelt_core::game::RoundRecord;
        use meldfelt_core::rules::BlackThreeMeld;
        use meldfelt_core::scoring::RoundEntry;

        let (_dir, store) = temp_store();
        let mut rules = hand_and_foot();
        rules.black_three_meld = BlackThreeMeld::default();
        let mut game = saved_game(&store, rules);
        let mut entries: Vec<RoundEntry> =
            game.team_ids().into_iter().map(RoundEntry::empty).collect();
        entries[0].black_threes_melded = 3;
        game.rounds.push(RoundRecord { entries });
        store.save_game_overwrite(&game).unwrap();

        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(
            html.contains("these rules don't allow melding 3 black 3s"),
            "{html}"
        );
        assert!(html.contains(">None<"), "{html}");
    }
}
