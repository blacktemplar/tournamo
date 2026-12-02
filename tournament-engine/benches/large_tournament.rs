//! Benchmarks a whole tournament with a large `RandomRounds` phase that calculates every metric
//! this crate offers, reading the standings of the finished phase, and a round trip of the
//! finished competition through both serialization formats; and a Swiss tournament of the Dutch
//! system, played and loaded from its log.
//!
//! The number of entrants defaults to 1000 and can be configured through the `BENCH_ENTRANTS`
//! environment variable, which takes a comma separated list of entrant counts that are all
//! benchmarked separately, e.g. `BENCH_ENTRANTS=100,1000,2000 cargo bench`. The Swiss tournament
//! has 200 players, or as many as `BENCH_SWISS_PLAYERS` lists likewise.
//!
//! The tournament itself is built by the shared [`tournament`] module, which the
//! `profile_tournament` example uses to run the exact same workload outside of criterion.

use std::{env, time::Duration};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use tournament_engine::{Competition, CompetitionStateMachine};

use crate::tournament::DEFAULT_ENTRANTS;

#[path = "common/tournament.rs"]
mod tournament;

/// The entrant counts configured through the `BENCH_ENTRANTS` environment variable, which takes a
/// comma separated list of entrant counts, e.g. `BENCH_ENTRANTS=100,1000,2000`.
pub fn entrant_counts() -> Vec<usize> {
    counts_of("BENCH_ENTRANTS", DEFAULT_ENTRANTS)
}

/// The counts the environment variable `name` lists, else `default`.
fn counts_of(name: &str, default: usize) -> Vec<usize> {
    let Ok(counts) = env::var(name) else {
        return vec![default];
    };
    counts
        .split(',')
        .map(|count| {
            count
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("{name} must be a comma separated list of counts"))
        })
        .collect()
}

fn full_tournament(c: &mut Criterion) {
    let mut group = c.benchmark_group("full_tournament");
    // a single iteration reports thousands of match results, so a full sample size would take very
    // long
    group.sample_size(10);
    group.measurement_time(Duration::from_secs(30));
    for entrants in entrant_counts() {
        group.bench_with_input(
            BenchmarkId::from_parameter(entrants),
            &entrants,
            // the finished competition is huge, so it is dropped outside of the measurement
            |b, &entrants| b.iter_with_large_drop(|| tournament::run_tournament(entrants)),
        );
    }
    group.finish();
}

/// Benchmarks reading the standings of the phase a whole tournament leaves behind, i.e. ranking
/// all of its rankings by its four criteria.
///
/// Playing the tournament happens once per entrant count, outside of the measurement.
fn standings(c: &mut Criterion) {
    let mut group = c.benchmark_group("standings");
    for entrants in entrant_counts() {
        let sm = tournament::run_tournament(entrants);
        let phase = &sm.current().phases()[&tournament::phase_id()].divisions()[0];

        group.bench_with_input(BenchmarkId::from_parameter(entrants), phase, |b, phase| {
            b.iter(|| phase.standings());
        });
    }
    group.finish();
}

/// Benchmarks serializing the competition a whole tournament leaves behind and deserializing it
/// again, once through [`postcard`] as a compact binary format and once through [`serde_json`] as a
/// text one.
///
/// Playing the tournament happens once per entrant count, outside of the measurement, so that only
/// the round trip itself is measured.
fn serialization_round_trip(c: &mut Criterion) {
    let mut group = c.benchmark_group("serialization_round_trip");
    for entrants in entrant_counts() {
        let sm = tournament::run_tournament(entrants);
        let competition = sm.current();

        group.bench_with_input(
            BenchmarkId::new("postcard", entrants),
            competition,
            // the deserialized competition is huge, so it is dropped outside of the measurement
            |b, competition| {
                b.iter_with_large_drop(|| {
                    let bytes = postcard::to_stdvec(competition)
                        .expect("serializing a competition must not fail");
                    postcard::from_bytes::<Competition>(&bytes)
                        .expect("a serialized competition must deserialize again")
                });
            },
        );
        group.bench_with_input(
            BenchmarkId::new("json", entrants),
            competition,
            |b, competition| {
                b.iter_with_large_drop(|| {
                    let json = serde_json::to_vec(competition)
                        .expect("serializing a competition must not fail");
                    serde_json::from_slice::<Competition>(&json)
                        .expect("a serialized competition must deserialize again")
                });
            },
        );
    }
    group.finish();
}

/// Benchmarks a whole Swiss tournament of the Dutch system: playing it, each round paired once the
/// one before is finished, and loading it from its log, which pairs every round again.
fn swiss(c: &mut Criterion) {
    let mut group = c.benchmark_group("swiss");
    group.sample_size(10);
    for players in counts_of("BENCH_SWISS_PLAYERS", 200) {
        group.bench_with_input(
            BenchmarkId::new("play", players),
            &players,
            |b, &players| {
                b.iter_with_large_drop(|| tournament::run_swiss(players));
            },
        );
        let log = serde_json::to_vec(&tournament::run_swiss(players)).unwrap();
        group.bench_with_input(BenchmarkId::new("load", players), &log, |b, log| {
            b.iter_with_large_drop(|| {
                serde_json::from_slice::<CompetitionStateMachine>(log).expect("a saved log replays")
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    full_tournament,
    standings,
    serialization_round_trip,
    swiss
);
criterion_main!(benches);
