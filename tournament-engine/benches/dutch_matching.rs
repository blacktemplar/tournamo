//! Benchmarks the maximum-weight matching that pairs the Dutch system, on graphs shaped like a
//! round of a Swiss tournament: players of scores after some rounds, each having played some of
//! the others, the weight of a pair the higher the closer their scores, ties broken at random.
//!
//! The number of players defaults to 100, 500 and 2000 and can be configured through the
//! `BENCH_PLAYERS` environment variable, a comma separated list of player counts, e.g.
//! `BENCH_PLAYERS=300 cargo bench --bench dutch_matching`.

use std::env;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use tournament_engine::plugins::phase_format::dutch::matching::max_weight_matching;

/// The player counts used if nothing else is configured.
const DEFAULT_PLAYERS: [usize; 3] = [100, 500, 2000];

/// The rounds played before the one paired.
const ROUNDS: u32 = 5;

/// The player counts configured through the `BENCH_PLAYERS` environment variable.
fn player_counts() -> Vec<usize> {
    let Ok(counts) = env::var("BENCH_PLAYERS") else {
        return DEFAULT_PLAYERS.to_vec();
    };
    counts
        .split(',')
        .map(|count| {
            count
                .trim()
                .parse()
                .expect("BENCH_PLAYERS must be a comma separated list of player counts")
        })
        .collect()
}

/// The weights of a round of `players` players, row by row, [`None`] for pairs that played.
fn round(players: usize) -> Vec<Option<u128>> {
    let mut rng = StdRng::seed_from_u64(players as u64);
    // in half points
    let scores: Vec<u32> = (0..players)
        .map(|_| rng.random_range(0..=2 * ROUNDS))
        .collect();
    let mut weights = vec![None; players * players];
    for u in 0..players {
        for v in u + 1..players {
            let closeness = u128::from(2 * ROUNDS - scores[u].abs_diff(scores[v]));
            let weight = Some(closeness << 64 | u128::from(rng.random::<u64>()));
            weights[u * players + v] = weight;
        }
    }
    for u in 0..players {
        for _ in 0..ROUNDS {
            let v = rng.random_range(0..players);
            weights[u.min(v) * players + u.max(v)] = None;
        }
    }
    weights
}

fn pair_round(c: &mut Criterion) {
    let mut group = c.benchmark_group("dutch_matching");
    group.sample_size(10);
    for players in player_counts() {
        let weights = round(players);
        group.bench_with_input(
            BenchmarkId::from_parameter(players),
            &weights,
            |b, weights| b.iter(|| max_weight_matching(players, |u, v| weights[u * players + v])),
        );
    }
    group.finish();
}

criterion_group!(benches, pair_round);
criterion_main!(benches);
