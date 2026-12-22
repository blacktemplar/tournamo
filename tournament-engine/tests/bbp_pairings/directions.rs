//! The two directions of the comparison with bbpPairings: its tournaments paired by a format of
//! ours ([`compare`]), and tournaments of ours for it to check ([`play`]).

use std::{collections::HashMap, num::NonZeroU32};

use rand::{RngExt, SeedableRng, rngs::StdRng};
use tournament_engine::{
    AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, CompetitionStateMachine, Decision, Entrant,
    EntrantId, EntryMeta, MarkAbsent, Match, MatchResult, PairRound, ReportMatchResult,
    ResultReason, Seed, SetCompetitionSeed, StartCompetition, WithdrawEntrant,
    plugin_factory::downcast_ref,
    plugins::phase_format::{GivenRounds, PhaseFormat},
    trf::{History, Scoring},
    uuid::Uuid,
};
use vec1::vec1;

use crate::{
    convert::{competition_of, describe, division, pairings_of, phase, plugins},
    request::Request,
};

/// Compares what `inner` pairs each round of `history` with, given the rounds before it, with the
/// round the tournament played, in one replay of a [`GivenRounds`] (see [`competition_of`]): the
/// same matches, the same colours (side A white) and the same byes; a round `inner` schedules
/// nothing for is paired otherwise. Returns how many rounds it compared, every round.
///
/// # Panics
/// If `inner` pairs a round otherwise, after saving the request of each such round cut from the
/// competition (the file for `bbpPairings.exe --dutch <file> -p`) as `<name>-round-<round>.trf` in
/// `target/cargo/tmp/bbp-mismatches` (not in wasm), or if the history cannot be a competition.
pub fn compare(name: &str, history: &History, inner: Box<dyn PhaseFormat>) -> usize {
    let machine = competition_of(history, inner);
    let division = division(machine.current());
    let given = downcast_ref::<GivenRounds, _>(division.format()).expect("the format given");
    let answers = given.answers();
    assert_eq!(
        answers.len(),
        history.rounds.len() + 1,
        "{name}: asked each round"
    );
    let mut compared = 0;
    let mut found = Vec::new();
    for (round, (played, answer)) in (1..).zip(history.rounds.iter().zip(answers)) {
        let paired = answer.round(NonZeroU32::new(round).expect("from 1"));
        let expected = pairings_of(played);
        if paired.same_as(&expected) {
            compared += 1;
            continue;
        }
        let file = format!("{name}-round-{round}.trf");
        let saved = save(&file, &Request::cut(machine.current(), round as usize));
        found.push(format!(
            "{name}, round {round} ({saved}):\n  bbpPairings {}\n  ours        {}",
            describe(&expected, history),
            describe(&paired, history),
        ));
    }
    assert!(
        found.is_empty(),
        "{} rounds paired otherwise than by bbpPairings:\n{}",
        found.len(),
        found.join("\n")
    );
    compared
}

/// Saves `request` as `file` among the [`mismatches`], and says where.
#[cfg(not(target_arch = "wasm32"))]
fn save(file: &str, request: &Request) -> String {
    let dir = mismatches();
    std::fs::create_dir_all(&dir).expect("the directory of mismatches is created");
    let text = request.to_trf().write().expect("the request is written");
    std::fs::write(dir.join(file), text).expect("the mismatch is saved");
    format!("saved as {}", dir.join(file).display())
}

/// `request` as the file `file` would hold, since the browser has no files.
#[cfg(target_arch = "wasm32")]
fn save(file: &str, request: &Request) -> String {
    let text = request.to_trf().write().expect("the request is written");
    format!("{file}:\n{}", text.replace('\r', "\n"))
}

/// Where a comparison saves the rounds paired otherwise than by bbpPairings.
#[cfg(not(target_arch = "wasm32"))]
pub fn mismatches() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bbp-mismatches")
}

/// A competition of `players` entrants with random ratings, started in their order, of a phase of
/// `format` scored by `scoring`, played to the end: each result drawn by `seed`, the higher-rated
/// side winning more often (as the Elo rating predicts, of what is not drawn) and a share
/// `draws` of the games drawn.
///
/// Unless `seed` is a multiple of 4, games are forfeited, by one side or both, before each round
/// is paired ([`PairRound`]), players are marked absent from it (with a bye they asked for or
/// without) and join late, and before the last result of each round players withdraw, each the
/// more often the higher `seed % 4`.
pub fn play(
    format: impl PhaseFormat,
    players: u32,
    scoring: &Scoring,
    draws: f64,
    seed: u64,
) -> CompetitionStateMachine {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut machine = CompetitionStateMachine::default();
    let apply = |machine: &mut CompetitionStateMachine, transition| {
        machine
            .apply_new(transition, EntryMeta::default())
            .expect("the transition applies");
    };
    let mut seed_bytes = [0; 12];
    seed_bytes[..8].copy_from_slice(&seed.to_le_bytes());
    apply(
        &mut machine,
        SetCompetitionSeed::new(Seed::new(seed_bytes)).into(),
    );
    let mut entrants: Vec<(EntrantId, u32)> = (1..=players)
        .map(|n| {
            let id = EntrantId::new(Uuid::from_u128(u128::from(n)));
            (id, rng.random_range(1000..2800))
        })
        .collect();
    for &(id, _) in &entrants {
        apply(&mut machine, AddEntrant::new(Entrant::new(id)).into());
    }
    apply(
        &mut machine,
        AddPhase::new(phase(), plugins(format, scoring)).into(),
    );
    entrants.sort_by_key(|&(_, rating)| std::cmp::Reverse(rating));
    let order = entrants.iter().map(|&(id, _)| vec1![id]).collect();
    apply(&mut machine, StartCompetition::new(order).into());
    let mut ratings: HashMap<EntrantId, u32> = entrants.into_iter().collect();
    let unplayed = (seed % 4) as f64 / 20.0;
    loop {
        let Some(round) = division(machine.current()).round_to_pair() else {
            return machine;
        };
        prepare_round(&mut machine, &mut rng, unplayed, round, &mut ratings);
        apply(&mut machine, PairRound::new(phase(), 0, round).into());
        let data = division(machine.current()).data();
        let open: Vec<(tournament_engine::MatchId, f64)> = data
            .matches()
            .values()
            .filter(|m| !m.is_finished())
            .map(|m: &Match| {
                let rating_of =
                    |team: &vec1::Vec1<_>| ratings[&data.rankings()[&team[0]].entrants()[0]];
                let difference =
                    f64::from(rating_of(m.team_b())) - f64::from(rating_of(m.team_a()));
                (m.id(), 1.0 / (1.0 + 10_f64.powf(difference / 400.0)))
            })
            .collect();
        let last = open.len().saturating_sub(1);
        for (index, (id, expected)) in open.into_iter().enumerate() {
            if index == last {
                withdraw_some(&mut machine, &mut rng, unplayed, round);
            }
            // a match a withdrawal lost by forfeit already
            if division(machine.current()).data().matches()[&id].is_finished() {
                continue;
            }
            let decision = if rng.random_bool(unplayed) {
                match rng.random_range(0..5) {
                    0 => Decision::new(MatchResult::DoubleForfeit),
                    1 | 2 => Decision::new(MatchResult::AWins).with_reason(ResultReason::FORFEIT),
                    _ => Decision::new(MatchResult::BWins).with_reason(ResultReason::FORFEIT),
                }
            } else if rng.random_bool(draws) {
                Decision::new(MatchResult::Draw)
            } else if rng.random_bool(expected) {
                Decision::new(MatchResult::AWins)
            } else {
                Decision::new(MatchResult::BWins)
            };
            let report = ReportMatchResult::new(phase(), id, decision);
            apply(&mut machine, report.into());
        }
    }
}

/// Before round `round` of `machine` is paired, with a chance of `rate` each: every player present
/// marked absent from it, with a bye they asked for or without one; and an entrant joining late,
/// placed at a random place of the registration or after everyone, with a random rating added to
/// `ratings`.
fn prepare_round(
    machine: &mut CompetitionStateMachine,
    rng: &mut StdRng,
    rate: f64,
    round: NonZeroU32,
    ratings: &mut HashMap<EntrantId, u32>,
) {
    let apply = |machine: &mut CompetitionStateMachine, transition| {
        machine
            .apply_new(transition, EntryMeta::default())
            .expect("the transition applies");
    };
    let data = division(machine.current()).data();
    let kinds = [
        AbsenceKind::FullPointBye,
        AbsenceKind::HalfPointBye,
        AbsenceKind::ZeroPointBye,
        AbsenceKind::Absent,
    ];
    let mut absences = Vec::new();
    for ranking in data.rankings().values() {
        if data.absence_of(ranking.id(), round).is_none() && rng.random_bool(rate) {
            let kind = kinds[rng.random_range(0..kinds.len())];
            absences.push(tournament_engine::Absence::new(
                ranking.id(),
                round,
                Some(round),
                kind,
            ));
        }
    }
    let players = u32::try_from(data.rankings().len()).expect("few players");
    for absence in absences {
        apply(machine, MarkAbsent::new(phase(), absence).into());
    }
    if rng.random_bool(rate * 2.0) {
        let id = EntrantId::new(Uuid::from_u128(0x1a7e_0000 + ratings.len() as u128));
        ratings.insert(id, rng.random_range(1000..2800));
        let place = rng
            .random_bool(0.7)
            .then(|| NonZeroU32::new(rng.random_range(1..=players)))
            .flatten();
        let kind = kinds[rng.random_range(0..kinds.len())];
        let joining = AddLateEntrant::new(Entrant::new(id), phase(), place, kind);
        apply(machine, joining.into());
    }
}

/// Before the last result of round `round` of `machine`, with a chance of `rate / 4` each, every
/// player not absent from the round after it withdrawing while the round is under way.
fn withdraw_some(
    machine: &mut CompetitionStateMachine,
    rng: &mut StdRng,
    rate: f64,
    round: NonZeroU32,
) {
    let data = division(machine.current()).data();
    let next = round.saturating_add(1);
    let withdrawals: Vec<_> = data
        .rankings()
        .values()
        .filter(|ranking| data.absence_of(ranking.id(), next).is_none())
        .filter(|_| rng.random_bool(rate / 4.0))
        .map(|ranking| ranking.entrants()[0])
        .collect();
    // a withdrawal loses the open match of the round by forfeit, which may finish it
    for entrant in withdrawals {
        let under_way = division(machine.current())
            .data()
            .matches()
            .values()
            .any(|m| m.round() == round && !m.is_finished());
        if !under_way {
            break;
        }
        machine
            .apply_new(WithdrawEntrant::new(entrant).into(), EntryMeta::default())
            .expect("the transition applies");
    }
}
