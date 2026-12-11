//! Builds and plays through a whole tournament with a large [`RandomRounds`] phase that calculates
//! every metric this crate offers, and a Swiss tournament of the [`Dutch`] system.
//!
//! This module is shared between the `large_tournament` benchmark and the `run_tournament`
//! example, which both include it through `#[path = "..."] mod tournament;`.

use std::sync::LazyLock;

use itertools::Itertools;
use rand::{RngExt, SeedableRng, rngs::StdRng};
use tournament_engine::{
    AddEntrant, AddPhase, CompetitionStateMachine, Entrant, EntrantId, EntryMeta, MatchId,
    MatchResult, PairRound, PhaseId, PhasePluginsBuilder, ReportMatchResult, Score, Seed,
    SetCompetitionSeed, StartCompetition,
    plugins::{
        metrics_calculator::*,
        phase_format::{Dutch, RandomRounds},
    },
    uuid::Uuid,
};

/// The number of entrants used if nothing else is configured.
pub const DEFAULT_ENTRANTS: usize = 1000;

/// The number of rounds the phase schedules.
const ROUNDS: u32 = 10;

/// The number of rounds of the Swiss tournament.
const SWISS_ROUNDS: u32 = 9;

/// The competition seed, the pairings and the reported results are seeded, so that a run only
/// differs from another one in its randomly generated ids.
const SEED: Seed = Seed::new(*b"bench-seed!!");

/// The scoring system of most association football leagues.
const THREE_ONE: PointsCalculator = PointsCalculator::new(Score::new(3.0), Score::ONE);

/// The classical Sonneborn-Berger weights: the points of a beaten opponent count fully, those of
/// an opponent that was played to a draw count half.
const SONNEBORN_BERGER: SonnebornBergerCalculator =
    SonnebornBergerCalculator::new(Score::ONE, Score::new(0.5));

/// The id of the single phase every tournament of this module consists of.
///
/// It is generated once per process, so that all tournaments a single run plays share it.
pub fn phase_id() -> PhaseId {
    static PHASE_ID: LazyLock<PhaseId> = LazyLock::new(|| PhaseId::new(Uuid::new_v4()));
    *PHASE_ID
}

/// The matches of the phase paired with the result they are reported with, ordered round by round.
///
/// Matches are ordered within a round by the initial rank of the first ranking of their team A,
/// which is unique and unaffected by any reported result, so that the schedule does not depend on
/// the iteration order of the match map.
fn reporting_schedule(sm: &CompetitionStateMachine) -> Vec<(MatchId, MatchResult)> {
    let phase = sm.current().phases()[&phase_id()].divisions()[0].data();
    let mut rng = StdRng::seed_from_u64(0x7e57_5eed);
    phase
        .matches()
        .values()
        .sorted_by_key(|r#match| {
            let first_ranking = &phase.rankings()[&r#match.team_a()[0]];
            (r#match.round(), first_ranking.initial_unique_rank())
        })
        .map(|r#match| (r#match.id(), random_result(&mut rng)))
        .collect()
}

/// A result at random: 40% of all matches are won by team A, 40% by team B and the remaining 20%
/// end in a draw.
fn random_result(rng: &mut StdRng) -> MatchResult {
    match rng.random_range(0..10u32) {
        0..4 => MatchResult::AWins,
        4..8 => MatchResult::BWins,
        _ => MatchResult::Draw,
    }
}

/// Runs a whole tournament: adds `entrants` entrants and a single [`RandomRounds`] phase that
/// calculates every metric this crate offers and ranks by points, Buchholz, Sonneborn-Berger and
/// Buchholz of Buchholz, starts the competition and finally reports the result of every match.
pub fn run_tournament(entrants: usize) -> CompetitionStateMachine {
    let mut sm = with_entrants(entrants);
    let plugins = PhasePluginsBuilder::new()
        .format(RandomRounds::new(ROUNDS))
        .add_ranking(MorePoints)
        .add_ranking(MoreBuchholz::default())
        .add_ranking(MoreSonnebornBerger::default())
        .add_ranking(MoreBuchholzOfBuchholz)
        .add_metric(RoundOfFirstLossCalculator)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(THREE_ONE)
        .add_metric(BuchholzCalculator::new())
        .add_metric(SONNEBORN_BERGER)
        .add_metric(BuchholzOfBuchholzCalculator)
        .build()
        .unwrap();
    sm.apply_new(
        AddPhase::new(phase_id(), plugins).into(),
        EntryMeta::default(),
    )
    .unwrap();
    // this creates the rankings, initializes all metrics and schedules the matches of all rounds
    sm.apply_new(StartCompetition::default().into(), EntryMeta::default())
        .unwrap();
    // every single result updates all metrics
    for (match_id, result) in reporting_schedule(&sm) {
        sm.apply_new(
            ReportMatchResult::new(phase_id(), match_id, result).into(),
            EntryMeta::default(),
        )
        .unwrap();
    }
    sm
}

/// A competition of `entrants` entrants and the seed, without a phase.
fn with_entrants(entrants: usize) -> CompetitionStateMachine {
    let mut sm = CompetitionStateMachine::default();
    sm.apply_new(SetCompetitionSeed::new(SEED).into(), EntryMeta::default())
        .unwrap();
    for _ in 0..entrants {
        let id = EntrantId::new(Uuid::new_v4());
        sm.apply_new(
            AddEntrant::new(Entrant::new(id)).into(),
            EntryMeta::default(),
        )
        .unwrap();
    }
    sm
}

/// Runs a whole Swiss tournament: adds `entrants` entrants and a single phase of the [`Dutch`]
/// system by colours, ranked by points, Buchholz and Sonneborn-Berger, starts the competition and
/// reports the result of every match, round by round, each round paired once the one before is
/// finished ([`PairRound`]).
#[allow(dead_code)] // the example plays only the other tournament
pub fn run_swiss(entrants: usize) -> CompetitionStateMachine {
    let mut sm = with_entrants(entrants);
    let plugins = PhasePluginsBuilder::new()
        .format(Dutch::new(SWISS_ROUNDS, Some(true)))
        .sides_have_roles(true)
        .add_ranking(MorePoints)
        .add_ranking(MoreBuchholz::default())
        .add_ranking(MoreSonnebornBerger::default())
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(Score::ONE, Score::new(0.5)))
        .add_metric(PointsByRoundCalculator)
        .add_metric(BuchholzCalculator::new())
        .add_metric(SONNEBORN_BERGER)
        .build()
        .unwrap();
    sm.apply_new(
        AddPhase::new(phase_id(), plugins).into(),
        EntryMeta::default(),
    )
    .unwrap();
    sm.apply_new(StartCompetition::default().into(), EntryMeta::default())
        .unwrap();
    let mut rng = StdRng::seed_from_u64(0x5715_5eed);
    loop {
        let division = &sm.current().phases()[&phase_id()].divisions()[0];
        let Some(round) = division.round_to_pair() else {
            return sm;
        };
        sm.apply_new(
            PairRound::new(phase_id(), 0, round).into(),
            EntryMeta::default(),
        )
        .unwrap();
        let open: Vec<MatchId> = sm.current().phases()[&phase_id()].divisions()[0]
            .data()
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished())
            .map(|r#match| r#match.id())
            .collect();
        for match_id in open {
            sm.apply_new(
                ReportMatchResult::new(phase_id(), match_id, random_result(&mut rng)).into(),
                EntryMeta::default(),
            )
            .unwrap();
        }
    }
}
