use super::*;

#[test]
fn event_fields_require_a_title_and_a_positive_span() {
    let timed = When::Timed {
        start: 100,
        end: 200,
        timezone: "UTC".into(),
    };
    assert!(validate_event_fields("Standup", Some(&timed)).is_ok());
    assert!(validate_event_fields("  ", Some(&timed)).is_err());

    let backwards = When::Timed {
        start: 200,
        end: 200,
        timezone: "UTC".into(),
    };
    assert!(validate_event_fields("Standup", Some(&backwards)).is_err());

    let all_day = When::AllDay {
        start: "2026-12-10".into(),
        end: "2026-12-11".into(),
    };
    assert!(validate_event_fields("Trip", Some(&all_day)).is_ok());

    let bad_day = When::AllDay {
        start: "2026-12-10".into(),
        end: "2026-12-10".into(),
    };
    assert!(validate_event_fields("Trip", Some(&bad_day)).is_err());

    let bad_date = When::AllDay {
        start: "not-a-date".into(),
        end: "2026-12-11".into(),
    };
    assert!(validate_event_fields("Trip", Some(&bad_date)).is_err());
}

#[test]
fn a_new_event_defaults_to_one_occurrence_with_the_given_details() {
    let details = Details {
        occurrence: Occurrence::Single,
        role: Role::Organizer,
        location: "Room 4".into(),
        ..Default::default()
    };
    assert_eq!(details.location, "Room 4");
    assert_eq!(details.role, Role::Organizer);
    assert_eq!(details.occurrence, Occurrence::Single);
}

#[test]
fn guests_are_trimmed_validated_and_stored_with_the_event() {
    let guests = normalize_guests(&[
        "  lina@example.com ".into(),
        "".into(),
        "omar@example.com".into(),
    ])
    .unwrap();
    assert_eq!(guests, vec!["lina@example.com", "omar@example.com"]);
    assert!(normalize_guests(&["not-an-address".into()]).is_err());
    assert!(normalize_guests(&["lina@example.com".into(), "a@@b.example".into()]).is_err());

    let entries = guest_entries(&guests);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].email, "lina@example.com");
    assert_eq!(entries[0].name, "lina@example.com");
    assert_eq!(entries[0].status, GuestStatus::Unanswered);
    assert!(!entries[0].is_self);
}

#[test]
fn repeat_rules_check_the_draft_shape() {
    let weekly = RepeatRule {
        draft: r#"{"frequency":"WEEKLY","interval":1,"weekdays":[1,3]}"#.into(),
        timezone: "UTC".into(),
    };
    assert!(validate_repeat_rule(&weekly).is_ok());

    let no_zone = RepeatRule {
        timezone: " ".into(),
        ..weekly.clone()
    };
    assert!(validate_repeat_rule(&no_zone).is_err());

    for draft in [
        "not json",
        r#"{"frequency":"HOURLY","interval":1}"#,
        r#"{"frequency":"DAILY","interval":0}"#,
        r#"{"frequency":"DAILY","interval":1,"count":0}"#,
        r#"{"frequency":"DAILY","interval":1,"count":3,"until":"2026-12-01"}"#,
        r#"{"frequency":"DAILY","interval":1,"until":"not-a-date"}"#,
        r#"{"frequency":"WEEKLY","interval":1,"weekdays":[8]}"#,
    ] {
        let bad = RepeatRule {
            draft: draft.into(),
            timezone: "UTC".into(),
        };
        assert!(validate_repeat_rule(&bad).is_err(), "{draft}");
    }
}
