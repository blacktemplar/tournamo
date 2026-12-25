use tournament_engine::plugins::phase_format::{Dutch, Extent, Length};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::form::Editable as _;

/// The names of `count` entrants.
fn numbered_names(count: usize) -> Vec<&'static str> {
    (1..=count)
        .map(|number| &*format!("Entrant {number}").leak())
        .collect()
}

/// The length of a phase of `format` among `entrants` entrants in `divisions` divisions, set to
/// play `rounds` rounds.
fn length(format: &'static str, entrants: usize, divisions: u32, rounds: &str) -> Option<Length> {
    let session = Given::new()
        .entrants(&numbered_names(entrants))
        .format(format)
        .divisions(divisions)
        .added();
    let mut form = session.phase_form_to_edit(session.first()).unwrap();
    let path = ConfigPath::ROOT.field("format").field("rounds");
    form.enter(&path, rounds).unwrap();
    session.scale(&form, None).map(|scale| scale.length)
}

/// How long a phase takes shows before the start, and nothing of a phase that does not start with
/// the entrants entered.
#[test]
fn the_scale_of_a_phase_is_known_before_the_start() {
    let scale = |session: &Session| {
        session.scale(&form(session.phase_draft(RoundRobin::ID).unwrap()), None)
    };

    assert_eq!(scale(&Session::new("cup")), None, "nobody entered");
    assert_eq!(
        scale(&Given::new().entrants(&numbered_names(24)).added()),
        Some(Scale {
            entrants: 24,
            teams: 24,
            length: Length::exactly(23, 276),
        })
    );
}

/// The divisions play their rounds side by side: the longest sets the rounds, and all their
/// matches count.
#[test]
fn the_scale_of_a_phase_combines_its_divisions() {
    // groups of 7, 7 and 6
    assert_eq!(
        length(RandomRounds::ID, 20, 3, "6"),
        Some(Length::exactly(6, 6 * 3 + 6 * 3 + 5 * 3))
    );
    // groups of 7 and 6
    assert_eq!(
        length(Dutch::ID, 13, 2, "6"),
        Some(Length {
            rounds: Extent { min: 5, max: 6 },
            matches: Extent {
                min: 5 * 3 + 3 * 3,
                max: 6 * 3 + 5 * 3
            },
            may_end_early: true,
        })
    );
    assert_eq!(length(Dutch::ID, 5, 3, "6"), None, "too few for the groups");
}

/// A Swiss may end early only where more rounds are set than its format relies on, whatever its
/// size; it is asked about at the start.
#[test]
fn a_swiss_of_too_many_rounds_may_end_early() {
    let asked = |entrants, rounds| {
        let mut session = Given::new()
            .entrants(&numbered_names(entrants))
            .format(Dutch::ID)
            .added();
        let mut form = session.phase_form_to_edit(session.first()).unwrap();
        let path = ConfigPath::ROOT.field("format").field("rounds");
        form.enter(&path, rounds).unwrap();
        session.edit_phase(session.first(), &form).unwrap();
        session.early_ends_at_start().len()
    };

    assert_eq!(asked(10, "7"), 0);
    assert_eq!(asked(10, "8"), 1);
    assert_eq!(asked(300, "7"), 0);
}

/// Sets the first phase, a Swiss, to play `rounds` rounds.
fn set_rounds(session: &mut Session, rounds: &str) {
    let phase = session.first();
    let mut form = session.phase_form_to_edit(phase).unwrap();
    form.enter(&ConfigPath::ROOT.field("format").field("rounds"), rounds)
        .unwrap();
    session.edit_phase(phase, &form).unwrap();
}

/// Pairs the next round of the first phase and wins every match of it by side A.
fn play_next_round(session: &mut Session) {
    let phase = session.first();
    session.pair_round(DivisionRef::first(phase)).unwrap();
    play_out(session, phase);
}

/// Once started, a phase may end early as long as its rounds are too many and one is left to pair.
#[test]
fn a_running_swiss_may_end_early_until_fewer_rounds_are_set_or_left() {
    let mut session = Given::new()
        .entrants(&numbered_names(8))
        .format(Dutch::ID)
        .added();
    let phase = session.first();
    session.start().unwrap();
    assert!(session.early_ends_at_start().is_empty(), "started");
    assert!(session.may_end_early(phase));

    play_next_round(&mut session);
    assert!(session.may_end_early(phase));
    set_rounds(&mut session, "5");
    assert!(!session.may_end_early(phase));

    set_rounds(&mut session, "6");
    for _ in 2..=5 {
        play_next_round(&mut session);
    }
    assert!(session.may_end_early(phase), "round 6 is left");
}

/// Whoever withdraws is nobody left to pair, so fewer rounds are sure then.
#[test]
fn a_running_swiss_may_end_early_once_too_many_withdrew() {
    let mut session = Given::new()
        .entrants(&numbered_names(10))
        .format(Dutch::ID)
        .added();
    let phase = session.first();
    session.start().unwrap();
    assert!(!session.may_end_early(phase));

    for name in ["Entrant 1", "Entrant 2"] {
        session.withdraw(id_of(&session, name)).unwrap();
    }
    assert!(session.may_end_early(phase));

    for number in 3..=10 {
        let entrant = id_of(&session, &format!("Entrant {number}"));
        session.withdraw(entrant).unwrap();
    }
    assert!(!session.may_end_early(phase), "nobody is left to pair");
}

/// A phase that may take more rounds than a competition usually plays is warned of.
#[test]
fn a_phase_of_too_many_rounds_is_warned_of() {
    let warning = |min, max| {
        Scale {
            entrants: 60,
            teams: 60,
            length: Length {
                rounds: Extent { min, max },
                ..Length::exactly(0, 0)
            },
        }
        .warning()
    };

    assert_eq!(warning(50, 50), None);
    assert_eq!(
        warning(40, 51),
        Some(crate::i18n::Text::new("warning-many-rounds").with("count", 51_usize))
    );
}

/// More groups than the entrants fill are said while the phase is configured, with how many they
/// fill.
#[test]
fn a_phase_says_while_configured_that_it_has_too_many_groups() {
    let names = numbered_names(11);
    let unfit = |divisions| {
        let session = Given::new().entrants(&names).divisions(divisions).added();
        session.unfit(&session.phase_form_to_edit(session.first()).unwrap(), None)
    };

    assert_eq!(unfit(5), None);
    // what the field did not take is not counted with what it held before
    let session = Given::new().entrants(&names).divisions(20).added();
    let mut form = session.phase_form_to_edit(session.first()).unwrap();
    form.enter(&ConfigPath::ROOT.field("divisions"), "abc")
        .unwrap();
    assert_eq!(session.unfit(&form, None), None);
    assert_eq!(session.scale(&form, None), None);
    assert_eq!(
        unfit(20),
        Some(
            crate::i18n::Text::new("warning-too-many-groups")
                .with("divisions", 20_usize)
                .with("count", 40_usize)
                .with("teams", 11_usize)
                .with("most", 5_usize)
        )
    );
}
