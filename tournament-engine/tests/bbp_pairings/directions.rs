//! The two directions of the comparison with bbpPairings: its tournaments paired by a format of
//! ours ([`compare`]), and tournaments of ours for it to check ([`play`]).

use std::num::NonZeroU32;

use rand::{RngExt, SeedableRng, rngs::StdRng};
use tournament_engine::{
    AddEntrant, AddPhase, CompetitionStateMachine, Decision, Entrant, EntrantId, EntryMeta, Match,
    MatchResult, ReportMatchResult, Seed, SetCompetitionSeed, StartCompetition,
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
    let rating = |id: EntrantId| {
        entrants
            .iter()
            .find(|(entrant, _)| *entrant == id)
            .expect("an entrant")
            .1
    };
    loop {
        let data = division(machine.current()).data();
        let open: Vec<(tournament_engine::MatchId, f64)> = data
            .matches()
            .values()
            .filter(|m| !m.is_finished())
            .map(|m: &Match| {
                let rating_of =
                    |team: &vec1::Vec1<_>| rating(data.rankings()[&team[0]].entrants()[0]);
                let difference =
                    f64::from(rating_of(m.team_b())) - f64::from(rating_of(m.team_a()));
                (m.id(), 1.0 / (1.0 + 10_f64.powf(difference / 400.0)))
            })
            .collect();
        if open.is_empty() {
            return machine;
        }
        for (id, expected) in open {
            let result = if rng.random_bool(draws) {
                MatchResult::Draw
            } else if rng.random_bool(expected) {
                MatchResult::AWins
            } else {
                MatchResult::BWins
            };
            let report = ReportMatchResult::new(phase(), id, Decision::new(result));
            apply(&mut machine, report.into());
        }
    }
}
