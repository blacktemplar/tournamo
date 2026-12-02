//! The two directions of the comparison with bbpPairings: its tournaments paired by a format of
//! ours ([`compare`]), and tournaments of ours for it to check ([`play`]).

use std::{collections::HashMap, num::NonZeroU32};

use rand::{RngExt, SeedableRng, rngs::StdRng};
use tournament_engine::{
    AbsenceKind, AddEntrant, AddLateEntrant, AddPhase, CompetitionStateMachine, Decision, Entrant,
    EntrantId, EntryMeta, MarkAbsent, Match, MatchResult, ReportMatchResult, ResultReason, Seed,
    SetCompetitionSeed, StartCompetition, WithdrawEntrant,
    plugin_factory::downcast_ref,
    plugins::phase_format::{GivenRounds, PhaseFormat},
    trf::{Absence, History, Round, Scoring},
    uuid::Uuid,
};
use vec1::vec1;

use crate::{
    convert::{competition_of, describe, division, pairings_of, phase, plugins},
    request::Request,
};

/// What a [`compare`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// Rounds `inner` paired as the tournament did.
    pub compared: usize,
    /// Rounds 1 with a player absent, which a competition pairs at the start, before anyone can be
    /// marked absent.
    pub skipped: usize,
}

/// Compares what `inner` pairs each round of `history` with, given the rounds before it, with the
/// round the tournament played, in one replay of a [`GivenRounds`] (see [`competition_of`]): the
/// same matches, the same colours (side A white) and the same byes; a round `inner` schedules
/// nothing for is paired otherwise. Round 1 is skipped if a player is absent from it: a
/// competition pairs it at the start, before anyone can be marked absent.
///
/// # Panics
/// If `inner` pairs a round otherwise, after saving the request of each such round cut from the
/// competition (the file for `bbpPairings.exe --dutch <file> -p`) as `<name>-round-<round>.trf` in
/// `target/tmp/bbp-mismatches` (not in wasm), or if the history cannot be a competition.
pub fn compare(name: &str, history: &History, inner: Box<dyn PhaseFormat>) -> Comparison {
    let machine = competition_of(history, inner);
    let division = division(machine.current());
    let given = downcast_ref::<GivenRounds, _>(division.format()).expect("the format given");
    let answers = given.answers();
    assert_eq!(
        answers.len(),
        history.rounds.len() + 1,
        "{name}: asked each round"
    );
    let mut comparison = Comparison::default();
    let mut found = Vec::new();
    let absent = |played: &Round| {
        played
            .unpaired
            .iter()
            .any(|unpaired| unpaired.absence != Absence::PairingAllocatedBye)
    };
    for (round, (played, answer)) in (1..).zip(history.rounds.iter().zip(answers)) {
        if round == 1 && absent(played) {
            comparison.skipped += 1;
            continue;
        }
        let paired = answer.round(NonZeroU32::new(round).expect("from 1"));
        let expected = pairings_of(played);
        if paired.same_as(&expected) {
            comparison.compared += 1;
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
    comparison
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
/// Unless `seed` is a multiple of 4, games are forfeited, by one side or both, and before the last
/// result of each round, so before the next round is paired, players are marked absent from it
/// (with a bye they asked for or without), withdraw, and join late, each the more often the higher
/// `seed % 4`. Nobody is absent from round 1, which is paired at the start, before anyone can be
/// marked absent.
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
        if open.is_empty() {
            return machine;
        }
        let last = open.len() - 1;
        for (index, (id, expected)) in open.into_iter().enumerate() {
            if index == last {
                prepare_next_round(&mut machine, &mut rng, unplayed, &mut ratings);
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

/// Before the last result of a round of `machine`, i.e. before the next round is paired, with a
/// chance of `rate` each: every player present marked absent from the next round, with a bye
/// they asked for or without one, or withdrawing while the round is under way; and an entrant
/// joining late, placed at a random place of the registration or after everyone, with a random
/// rating added to `ratings`.
fn prepare_next_round(
    machine: &mut CompetitionStateMachine,
    rng: &mut StdRng,
    rate: f64,
    ratings: &mut HashMap<EntrantId, u32>,
) {
    let apply = |machine: &mut CompetitionStateMachine, transition| {
        machine
            .apply_new(transition, EntryMeta::default())
            .expect("the transition applies");
    };
    let data = division(machine.current()).data();
    let round = data
        .matches()
        .values()
        .map(Match::round)
        .max()
        .expect("a round is under way");
    let next = round.saturating_add(1);
    let kinds = [
        AbsenceKind::FullPointBye,
        AbsenceKind::HalfPointBye,
        AbsenceKind::ZeroPointBye,
        AbsenceKind::Absent,
    ];
    let mut absences = Vec::new();
    let mut withdrawals = Vec::new();
    for ranking in data.rankings().values() {
        if data.absence_of(ranking.id(), next).is_some() {
            continue;
        }
        if rng.random_bool(rate) {
            let kind = kinds[rng.random_range(0..kinds.len())];
            absences.push(tournament_engine::Absence::new(
                ranking.id(),
                next,
                Some(next),
                kind,
            ));
        } else if rng.random_bool(rate / 4.0) {
            withdrawals.push(ranking.entrants()[0]);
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
    // last, since a withdrawal loses the open match of the round by forfeit, which may finish it,
    // and with it the phase
    for entrant in withdrawals {
        let under_way = division(machine.current())
            .data()
            .matches()
            .values()
            .any(|m| m.round() == round && !m.is_finished());
        if !under_way {
            break;
        }
        apply(machine, WithdrawEntrant::new(entrant).into());
    }
}
