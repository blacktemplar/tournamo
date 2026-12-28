//! Benchmarks large Monster DYPs: drawing all rounds at the start, playing one through in the
//! Swiss system, where every round is drawn once the one before it is finished, and reporting every
//! result of one ranked by Buchholz and Sonneborn-Berger too.
//!
//! The number of entrants defaults to 2000 and can be configured through the `BENCH_ENTRANTS`
//! environment variable, which takes a comma separated list of entrant counts that are all
//! benchmarked separately, e.g. `BENCH_ENTRANTS=100,1000,2002 cargo bench --bench monster_dyp`.

use std::{env, time::Duration};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use itertools::Itertools;
use tournament_engine::{
    AddEntrant, AddPhase, CompetitionStateMachine, Entrant, EntrantId, EntryMeta, MatchResult,
    PairRound, PhaseId, PhasePluginsBuilder, ReportMatchResult, Score, Seed, SetCompetitionSeed,
    StartCompetition,
    plugins::{
        metrics_calculator::{
            BuchholzCalculator, MoreBuchholz, MorePoints, MoreSonnebornBerger, PointsCalculator,
            SonnebornBergerCalculator, WinsDrawsLossesCalculator,
        },
        phase_format::MonsterDyp,
    },
    uuid::Uuid,
};

/// The number of entrants used if nothing else is configured.
const DEFAULT_ENTRANTS: usize = 2000;

/// The number of rounds of the phase.
const ROUNDS: u32 = 10;

const SEED: Seed = Seed::new(*b"bench-seed!!");

fn phase_id() -> PhaseId {
    PhaseId::new(Uuid::from_u128(1))
}

/// The entrant counts configured through the `BENCH_ENTRANTS` environment variable.
fn entrant_counts() -> Vec<usize> {
    let Ok(counts) = env::var("BENCH_ENTRANTS") else {
        return vec![DEFAULT_ENTRANTS];
    };
    counts
        .split(',')
        .map(|count| {
            count
                .trim()
                .parse()
                .expect("BENCH_ENTRANTS must be a comma separated list of entrant counts")
        })
        .collect()
}

/// The plugins of a phase of `format`, ranked by points.
fn plugins(format: MonsterDyp) -> PhasePluginsBuilder {
    PhasePluginsBuilder::new()
        .format(format)
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(
            PointsCalculator::new(Score::ONE, Score::new(0.5)).with_points_for_bye(Score::ONE),
        )
}

/// A competition of `entrants` entrants and a single phase of `plugins`, not started yet.
fn competition(entrants: usize, plugins: PhasePluginsBuilder) -> CompetitionStateMachine {
    let mut sm = CompetitionStateMachine::default();
    sm.apply_new(SetCompetitionSeed::new(SEED).into(), EntryMeta::default())
        .unwrap();
    for index in 0..entrants {
        let id = EntrantId::new(Uuid::from_u128(index as u128 + 2));
        sm.apply_new(
            AddEntrant::new(Entrant::new(id)).into(),
            EntryMeta::default(),
        )
        .unwrap();
    }
    sm.apply_new(
        AddPhase::new(phase_id(), plugins.build().unwrap()).into(),
        EntryMeta::default(),
    )
    .unwrap();
    sm
}

fn start(sm: &mut CompetitionStateMachine) {
    sm.apply_new(StartCompetition::default().into(), EntryMeta::default())
        .unwrap();
}

/// Reports every open match, the team listed first winning, until nothing is left open: in the
/// Swiss system, round after round, each paired once the one before is finished.
fn play_out(sm: &mut CompetitionStateMachine) {
    loop {
        let division = &sm.current().phases()[&phase_id()].divisions()[0];
        if let Some(round) = division.round_to_pair() {
            sm.apply_new(
                PairRound::new(phase_id(), 0, round).into(),
                EntryMeta::default(),
            )
            .unwrap();
        }
        let open = sm.current().phases()[&phase_id()].divisions()[0]
            .data()
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished())
            .map(|r#match| r#match.id())
            .collect_vec();
        if open.is_empty() {
            return;
        }
        for match_id in open {
            sm.apply_new(
                ReportMatchResult::new(phase_id(), match_id, MatchResult::AWins).into(),
                EntryMeta::default(),
            )
            .unwrap();
        }
    }
}

/// Starting the competition, which draws all rounds.
fn draw_all_rounds(c: &mut Criterion) {
    let mut group = c.benchmark_group("monster_dyp_draw_all_rounds");
    group.sample_size(10);
    for entrants in entrant_counts() {
        group.bench_with_input(
            BenchmarkId::from_parameter(entrants),
            &entrants,
            |b, &entrants| {
                b.iter_batched(
                    || competition(entrants, plugins(MonsterDyp::new(ROUNDS))),
                    |mut sm| {
                        start(&mut sm);
                        sm
                    },
                    criterion::BatchSize::LargeInput,
                );
            },
        );
    }
    group.finish();
}

/// Starting the competition and reporting every result, which draws each round of the Swiss
/// system once the one before is finished.
fn play_swiss(c: &mut Criterion) {
    let mut group = c.benchmark_group("monster_dyp_play_swiss");
    group.sample_size(10);
    group.measurement_time(Duration::from_secs(30));
    for entrants in entrant_counts() {
        group.bench_with_input(
            BenchmarkId::from_parameter(entrants),
            &entrants,
            |b, &entrants| {
                b.iter_batched(
                    || competition(entrants, plugins(MonsterDyp::new(ROUNDS).swiss())),
                    |mut sm| {
                        start(&mut sm);
                        play_out(&mut sm);
                        sm
                    },
                    criterion::BatchSize::LargeInput,
                );
            },
        );
    }
    group.finish();
}

/// Reporting every result of a phase whose rounds are all drawn, calculating the Buchholz and the
/// Sonneborn-Berger.
fn report_with_buchholz(c: &mut Criterion) {
    let mut group = c.benchmark_group("monster_dyp_report_with_buchholz");
    group.sample_size(10);
    for entrants in entrant_counts() {
        group.bench_with_input(
            BenchmarkId::from_parameter(entrants),
            &entrants,
            |b, &entrants| {
                b.iter_batched(
                    || {
                        let plugins = plugins(MonsterDyp::new(ROUNDS))
                            .add_ranking(MoreBuchholz::default())
                            .add_ranking(MoreSonnebornBerger::default())
                            .add_metric(BuchholzCalculator::new())
                            .add_metric(SonnebornBergerCalculator::new(
                                Score::ONE,
                                Score::new(0.5),
                            ));
                        let mut sm = competition(entrants, plugins);
                        start(&mut sm);
                        sm
                    },
                    |mut sm| {
                        play_out(&mut sm);
                        sm
                    },
                    criterion::BatchSize::LargeInput,
                );
            },
        );
    }
    group.finish();
}

criterion_group!(benches, draw_all_rounds, play_swiss, report_with_buchholz);
criterion_main!(benches);
