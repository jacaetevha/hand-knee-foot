use hkf_core::book::{BookEntry, BookField};
use hkf_core::cards::{CardCounts, CardValues, Rank};
use hkf_core::error::{Field, ValidationIssue};
use hkf_core::ids::TeamId;
use hkf_core::presets::hand_and_foot;
use hkf_core::rules::BookKind;
use hkf_core::scoring::RoundEntry;
use hkf_tauri::api;

#[test]
fn previews_score_and_validate_like_the_core() {
    let teams = vec![TeamId::new(), TeamId::new()];
    let mut first = RoundEntry::empty(teams[0]);
    first.books.push(BookEntry::clean(Rank::Eight));
    first.held_points = 30;
    let entries = vec![first, RoundEntry::empty(teams[1])];
    let preview = api::preview_round(hand_and_foot(), teams, entries).unwrap();
    assert_eq!(preview.teams[0].score.total, 540);
    assert!(preview.issues.is_empty(), "{:?}", preview.issues);
    assert_eq!(preview.teams[0].books[0].kind, Some(BookKind::Clean));
}

#[test]
fn previews_say_what_is_wrong_with_a_book() {
    let teams = vec![TeamId::new(), TeamId::new()];
    let mut first = RoundEntry::empty(teams[0]);
    first.books.push(BookEntry::dirty(Rank::King, 3, 1));
    first.books.push(BookEntry::wild(5, 2));
    let entries = vec![first, RoundEntry::empty(teams[1])];
    let preview = api::preview_round(hand_and_foot(), teams.clone(), entries).unwrap();

    let dirty = &preview.teams[0].books[0];
    assert_eq!(dirty.fix, Some(BookField::Wilds));
    assert_eq!(
        dirty.error.as_deref(),
        Some("a book may contain at most 3 wild cards")
    );
    assert_eq!(dirty.kind, None);

    let wild = &preview.teams[0].books[1];
    assert_eq!(wild.fix, Some(BookField::Face));
    assert_eq!(
        wild.error.as_deref(),
        Some("these rules have no wild-card book")
    );
    assert_eq!(wild.kind, None);

    for index in [0, 1] {
        assert!(
            preview
                .issues
                .iter()
                .any(|i| i.team == Some(teams[0]) && i.field == Field::Book { index }),
            "no issue for book {index}: {:?}",
            preview.issues
        );
    }
}

#[test]
fn previews_want_one_entry_per_team() {
    let teams = vec![TeamId::new(), TeamId::new()];
    let entries = vec![RoundEntry::empty(teams[0])];
    let preview = api::preview_round(hand_and_foot(), teams.clone(), entries).unwrap();
    assert_eq!(preview.teams.len(), 1);
    assert!(preview.issues.contains(&ValidationIssue {
        team: Some(teams[1]),
        field: Field::Entries,
        message: "this team has no entry".into(),
    }));
}

#[test]
fn counting_adds_piles_and_never_goes_negative() {
    let hand = CardCounts {
        jokers: 1,
        aces: 2,
        ..CardCounts::default()
    };
    let foot = CardCounts {
        four_to_seven: 3,
        black_threes: 1,
        ..CardCounts::default()
    };
    assert_eq!(
        api::count_points(CardValues::default(), vec![hand, foot]).unwrap(),
        110
    );
    assert_eq!(api::count_points(CardValues::default(), vec![]).unwrap(), 0);

    let values = CardValues {
        joker: -50,
        ..CardValues::default()
    };
    let jokers = CardCounts {
        jokers: 2,
        ..CardCounts::default()
    };
    assert_eq!(api::count_points(values, vec![jokers]).unwrap(), 0);
}
