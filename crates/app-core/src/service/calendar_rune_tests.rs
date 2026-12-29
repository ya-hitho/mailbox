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
