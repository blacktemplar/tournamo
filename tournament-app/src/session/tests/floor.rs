use itertools::Itertools as _;
use tournament_engine::plugins::phase_format::Dutch;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{
    form::End,
    view::{Due, Floor, MatchesLeft, Scope, Turn},
};

/// The floor of the whole competition, with every match upcoming.
fn floor(session: &Session) -> Floor {
    session.floor(Scope::Competition, "", usize::MAX)
}

/// The numbers of the matches upcoming, in the order listed.
fn upcoming(floor: &Floor) -> Vec<usize> {
    floor.upcoming.iter().map(|next| next.row.number).collect()
}

/// The matches ready, in the order listed.
fn ready_rows(floor: &Floor) -> Vec<&MatchRow> {
    floor
        .upcoming
        .iter()
        .filter(|next| matches!(next.turn, Turn::Ready { .. }))
        .map(|next| &next.row)
        .collect()
}

/// Their numbers.
fn ready(floor: &Floor) -> Vec<usize> {
    ready_rows(floor).iter().map(|row| row.number).collect()
}

/// The matches out of turn, each by its number with those played before it.
fn out_of_turn(floor: &Floor) -> Vec<(usize, Vec<usize>)> {
    floor
        .upcoming
        .iter()
        .filter_map(|next| match &next.turn {
            Turn::OutOfTurn { after } => Some((next.row.number, after.clone())),
            _ => None,
        })
        .collect()
}

/// The matches left said of each match ready.
fn left(floor: &Floor) -> Vec<Option<usize>> {
    floor
        .upcoming
        .iter()
        .filter_map(|next| match &next.turn {
            Turn::Ready { left, .. } => Some(left.as_ref().map(|left| left.matches)),
            _ => None,
        })
        .collect()
}

/// Reports the result of the ready match numbered `number`, won by side A.
fn win(session: &mut Session, number: usize) {
    assert!(ready(&floor(session)).contains(&number), "it is ready");
    let id = numbered(session, number);
    session
        .report(session.first(), id, MatchResult::AWins)
        .unwrap();
}

#[test]
fn the_floor_has_the_matches_each_entrant_plays_next_before_the_others() {
    let session = Given::new().started();

    let floor = floor(&session);

    assert_eq!(upcoming(&floor), [1, 2, 3, 4, 5, 6]);
    assert_eq!(ready(&floor), [1, 2]);
    assert_eq!(
        out_of_turn(&floor),
        [3, 4, 5, 6].map(|number| (number, vec![1, 2]))
    );
    assert_eq!((floor.open_count, floor.ready_count), (6, 2));
    assert_eq!(session.ready_count(), 2);
    assert!(floor.due.is_empty());
    assert!(!floor.several_phases);
    assert_eq!(
        floor.upcoming[0].turn,
        Turn::Ready {
            left: None,
            next_ready: Some(numbered(&session, 2))
        },
        "every entrant has 3 matches left, which puts no match first"
    );
}

/// Only as many matches as asked for are listed, but all of them counted.
#[test]
fn the_floor_lists_the_first_matches_upcoming() {
    let session = Given::new().started();

    let floor = session.floor(Scope::Competition, "", 3);

    assert_eq!(upcoming(&floor), [1, 2, 3]);
    assert_eq!((floor.open_count, floor.ready_count), (6, 2));
}

/// A group of four, whose entrants have three matches each to play, holds up the end of the phase
/// longer than a group of three, whose entrants have two: its matches come first.
#[test]
fn the_matches_of_the_entrants_with_the_most_left_come_first() {
    let session = Given::new()
        .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace"])
        .divisions(2)
        .started();
    let floor = floor(&session);
    let left: Vec<_> = ready_rows(&floor)
        .iter()
        .map(|row| row.division)
        .zip(left(&floor))
        .collect();

    let groups = session.phases()[0].divisions.clone();
    let four = groups.iter().position(|group| group.matches == 6).unwrap();
    let three = 1 - four;
    assert_eq!(
        left,
        [(four, Some(3)), (four, Some(3)), (three, None)],
        "the matches left are said where they put a match first"
    );
    assert!(matches!(
        &floor.upcoming[0].turn,
        Turn::Ready { left: Some(left), .. }
            if *left == MatchesLeft { team: None, matches: 3, at_most: false }
    ));
}

/// Of matches whose entrants have as many left, those whose entrants played longest ago come
/// first: here the second group, whose round was reported first, before the first group, whose
/// matches are numbered before.
#[test]
fn of_equals_the_matches_of_those_who_rested_longest_come_first() {
    let mut session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .divisions(2)
        .started();
    let numbers_of = |session: &Session, division: usize| -> Vec<usize> {
        let phase = session.first();
        let division = DivisionRef { phase, division };
        ready(&session.floor(Scope::Division(division), "", usize::MAX))
    };
    let first = numbers_of(&session, 0);
    let second = numbers_of(&session, 1);
    for number in second.iter().chain(&first) {
        win(&mut session, *number);
    }

    let floor = floor(&session);

    let (first, second) = (numbers_of(&session, 0), numbers_of(&session, 1));
    assert!(first[0] < second[0], "the first group's are numbered first");
    assert_eq!(ready(&floor), [second, first].concat());
}

#[test]
fn a_division_shows_only_its_own_matches() {
    let session = Given::new()
        .entrants(&[
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ])
        .divisions(2)
        .started();
    let second = DivisionRef {
        phase: session.first(),
        division: 1,
    };

    let floor = session.floor(Scope::Division(second), "", usize::MAX);

    assert_eq!(floor.ready_count, 2);
    assert_eq!(floor.open_count, 6);
    assert!(floor.upcoming.iter().all(|next| next.row.division == 1));
    assert_eq!(session.ready_count(), 4);
}

#[test]
fn a_round_to_pair_is_due() {
    let mut session = Given::new().format(Dutch::ID).started();

    let floor = floor(&session);

    assert!(floor.upcoming.is_empty());
    assert!(matches!(
        &floor.due[..],
        [Due::Pair(to_pair)] if to_pair.round == round(1)
    ));
    session.pair_round(session.only()).unwrap();
    let floor = self::floor(&session);
    assert!(floor.due.is_empty());
    assert_eq!(ready(&floor), [1, 2]);
    assert_eq!(left(&floor), [None, None], "all have as many matches left");
}

#[test]
fn a_phase_that_can_start_is_due() {
    let mut session = Given::new().added();
    let mut knockout = session.phase_form().unwrap();
    knockout.enter_place(0, End::To, "2");
    session.add_phase(&knockout).unwrap();
    session.start().unwrap();
    let last = session.phases()[1].id;
    while let Some(number) = ready(&floor(&session)).first().copied() {
        win(&mut session, number);
    }

    let floor = floor(&session);

    assert_eq!(floor.due, [Due::Start(last)]);
    assert!(
        session
            .floor(Scope::Phase(session.first()), "", 1)
            .due
            .is_empty(),
        "of another phase"
    );
    session.start_phase(last).unwrap();
    let floor = self::floor(&session);
    assert!(floor.due.is_empty());
    assert_eq!(ready(&floor).len(), 1);
}

#[test]
fn the_floor_shows_the_matches_a_typed_result_fits() {
    let session = Given::new().started();

    let floor = session.floor(Scope::Competition, " 3 1 ", 1);

    let entry = floor.entry.as_ref().unwrap();
    assert_eq!(entry.text, "3 1");
    assert_eq!(entry.report.as_ref().unwrap().number, 3);
    let found: Vec<_> = floor.found.iter().map(|listed| listed.row.number).collect();
    assert_eq!(found, [3]);
    assert!(session.floor(Scope::Competition, "  ", 1).entry.is_none());
}

/// Six players of a round robin named by their pairings: 1 A-B, 2 C-D, 3 E-F; 4 A-C, 5 B-E, 6 D-F;
/// 7 A-D, 8 B-F, 9 C-E; 10 A-E, 11 B-D, 12 C-F; 13 A-F, 14 B-C, 15 D-E. Its rounds are those of
/// every round robin of six once the players are named so.
struct Six {
    session: Session,
    /// The players A to F.
    players: Vec<EntrantId>,
}

impl Six {
    const ROUNDS: [[&str; 3]; 5] = [
        ["AB", "CD", "EF"],
        ["AC", "BE", "DF"],
        ["AD", "BF", "CE"],
        ["AE", "BD", "CF"],
        ["AF", "BC", "DE"],
    ];

    fn new() -> Self {
        let session = Given::new()
            .entrants(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"])
            .started();
        let rounds: HashMap<[EntrantId; 2], usize> = matches(&session)
            .iter()
            .flat_map(|row| {
                let (a, b) = (row.a[0].id, row.b[0].id);
                let round = usize::try_from(row.round.get()).unwrap() - 1;
                [([a, b], round), ([b, a], round)]
            })
            .collect();
        let ids: Vec<_> = session
            .entrants()
            .iter()
            .map(|entrant| entrant.id)
            .collect();
        let players = ids
            .into_iter()
            .permutations(6)
            .find(|players| {
                Self::ROUNDS.iter().enumerate().all(|(round, pairs)| {
                    pairs
                        .iter()
                        .all(|pair| rounds[&Self::players_of(players, pair)] == round)
                })
            })
            .expect("every round robin of six is the same but for the names");
        Self { session, players }
    }

    fn players_of(players: &[EntrantId], pair: &str) -> [EntrantId; 2] {
        let mut players = pair
            .bytes()
            .map(|letter| players[usize::from(letter - b'A')]);
        std::array::from_fn(|_| players.next().unwrap())
    }

    fn id(&self, pair: &str) -> MatchId {
        let players = Self::players_of(&self.players, pair);
        matches(&self.session)
            .into_iter()
            .find(|row| {
                [row.a[0].id, row.b[0].id]
                    .iter()
                    .all(|id| players.contains(id))
            })
            .unwrap()
            .id
    }

    fn finish(&mut self, pair: &str) {
        let (phase, id) = (self.session.first(), self.id(pair));
        self.session.report(phase, id, MatchResult::AWins).unwrap();
    }

    fn start(&mut self, pair: &str) {
        let (phase, id) = (self.session.first(), self.id(pair));
        self.session.start_match(phase, id, None).unwrap();
    }

    /// The first `count` matches upcoming.
    fn upcoming(&self, count: usize) -> Vec<(String, Turn)> {
        let letter = |row: &EntrantRow| {
            let index = self.players.iter().position(|id| *id == row.id).unwrap();
            char::from(b'A' + u8::try_from(index).unwrap())
        };
        self.session
            .floor(Scope::Competition, "", count)
            .upcoming
            .into_iter()
            .map(|next| {
                let mut pair = [letter(&next.row.a[0]), letter(&next.row.b[0])];
                pair.sort_unstable();
                (pair.iter().collect(), next.turn)
            })
            .collect()
    }

    /// Their pairs alone.
    fn pairs(&self, count: usize) -> Vec<String> {
        self.upcoming(count)
            .into_iter()
            .map(|(pair, _)| pair)
            .collect()
    }
}

/// E and F have five matches left, the others four: B plays next ahead of its turn for E, A waits
/// for C, who plays, as D does, whose match is out of turn for F besides.
#[test]
fn urgent_matches_come_first_and_of_equals_those_not_blocked() {
    let mut six = Six::new();
    six.finish("AB");
    six.start("CD");

    let upcoming = six.upcoming(4);

    assert_eq!(six.pairs(4), ["EF", "BE", "AC", "DF"]);
    assert!(matches!(upcoming[0].1, Turn::Ready { .. }));
    assert!(matches!(&upcoming[1].1, Turn::OutOfTurn { after } if after.len() == 1));
    for (pair, player) in [(2, 2), (3, 3)] {
        let Turn::Blocked(by) = &upcoming[pair].1 else {
            panic!("a player of it plays")
        };
        let by: Vec<_> = by.iter().map(|(row, _)| row.id).collect();
        assert_eq!(by, [six.players[player]]);
    }
}

/// B and D have four matches left, and wait for E and F: their matches are to be seen, at the top.
#[test]
fn a_blocked_match_is_at_the_top_if_it_is_the_most_urgent() {
    let mut six = Six::new();
    for finished in ["AB", "CD", "AC"] {
        six.finish(finished);
    }
    six.start("EF");

    assert_eq!(six.pairs(4), ["BE", "DF", "AD", "CE"]);
}

/// The last round was begun, so it is finished before the first.
#[test]
fn a_round_begun_is_finished_first() {
    let mut six = Six::new();
    six.finish("AF");

    let mut next = six.pairs(2);

    // in the order of their numbers, which the drawn pairings give
    next.sort();
    assert_eq!(next, ["BC", "DE"]);
}

/// A Swiss schedules a round at a time, but in its first of seven its players have as many matches
/// left as those of a round robin of eight beside it.
#[test]
fn a_swiss_is_as_urgent_as_a_round_robin_of_as_many_rounds() {
    const NAMES: [&str; 16] = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
    ];
    let mut session = Session::new("cup");
    for name in NAMES {
        session.add_entrant(name).unwrap();
    }
    let mut swiss = form(
        session
            .phase_draft(Dutch::ID)
            .unwrap()
            .with(
                PhasePlugins::FORMAT,
                PluginConfig::of::<Dutch>().with("rounds", 7_u32),
            )
            .and_then(|draft| draft.with_defaults())
            .unwrap(),
    );
    swiss.set_sources(vec![places(SourceOf::Registration, 1, 8)]);
    session.add_phase(&swiss).unwrap();
    let mut round_robin = form(session.phase_draft(RoundRobin::ID).unwrap());
    round_robin.set_sources(vec![places(SourceOf::Registration, 9, 16)]);
    session.add_phase(&round_robin).unwrap();
    session.start().unwrap();
    pair(&mut session);

    let floor = floor(&session);

    assert_eq!(left(&floor), [None; 8], "none is more urgent");
    let phases: Vec<_> = ready_rows(&floor).iter().map(|row| row.phase).collect();
    assert_eq!(phases.iter().unique().count(), 2);
    // until a round of the round robin is played, which leaves the Swiss with the most
    for row in ready_rows(&floor) {
        if row.phase != session.first() {
            session
                .report(row.phase, row.id, MatchResult::AWins)
                .unwrap();
        }
    }
    let floor = self::floor(&session);
    assert!(matches!(
        &floor.upcoming[0].turn,
        Turn::Ready { left: Some(left), .. }
            if *left == MatchesLeft { team: None, matches: 7, at_most: true }
    ));
}
