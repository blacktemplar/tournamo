use rand::{RngExt, SeedableRng, rngs::StdRng};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;

/// A graph of `len` vertices and the weight of each edge, [`None`] where there is none.
struct Graph<W> {
    len: usize,
    weights: Vec<Option<W>>,
}

impl<W: Weight> Graph<W> {
    fn new(len: usize) -> Self {
        Self {
            len,
            weights: vec![None; len * len],
        }
    }

    fn with(self, u: usize, v: usize, weight: W) -> Self {
        self.set(u, v, Some(weight))
    }

    fn set(mut self, u: usize, v: usize, weight: Option<W>) -> Self {
        self.weights[u * self.len + v] = weight;
        self.weights[v * self.len + u] = weight;
        self
    }

    fn weight(&self, u: usize, v: usize) -> Option<W> {
        self.weights[u * self.len + v]
    }

    /// Matches the graph, checking that the algorithm's duals prove the matching optimal.
    fn matching(&self) -> Vec<Option<usize>> {
        let mut matcher = Matcher::new(self.len, |u, v| self.weight(u, v));
        matcher.solve();
        matcher.check_optimum();
        matcher.mate
    }

    /// The number of pairs of `mate` and their weight, checking that it is a matching of the graph.
    fn value(&self, mate: &[Option<usize>]) -> (usize, W) {
        assert_eq!(mate.len(), self.len);
        let mut value = (0, W::ZERO);
        for (u, &v) in mate.iter().enumerate() {
            let Some(v) = v else { continue };
            assert_eq!(mate[v], Some(u), "a matching is symmetric");
            let weight = self.weight(u, v).expect("only edges are matched");
            if u < v {
                value = (value.0 + 1, value.1 + weight);
            }
        }
        value
    }

    /// The number of pairs and the weight of the best matching, by trying all of them.
    fn brute_force(&self) -> (usize, W) {
        fn best<W: Weight>(graph: &Graph<W>, free: &mut [bool]) -> (usize, W) {
            let Some(u) = free.iter().position(|&free| free) else {
                return (0, W::ZERO);
            };
            free[u] = false;
            let mut best_value = best(graph, free);
            for v in u + 1..graph.len {
                if let (true, Some(weight)) = (free[v], graph.weight(u, v)) {
                    free[v] = false;
                    let (pairs, sum) = best(graph, free);
                    best_value = best_value.max((pairs + 1, sum + weight));
                    free[v] = true;
                }
            }
            free[u] = true;
            best_value
        }
        best(self, &mut vec![true; self.len])
    }
}

/// A random graph of `len` vertices, each pair an edge with probability `density`, of a weight
/// up to `max`.
fn random_graph(rng: &mut StdRng, len: usize, density: f64, max: u64) -> Graph<u64> {
    let mut graph = Graph::new(len);
    for u in 0..len {
        for v in u + 1..len {
            if rng.random_bool(density) {
                graph = graph.with(u, v, rng.random_range(0..=max));
            }
        }
    }
    graph
}

impl<W: Weight> Matcher<W> {
    /// Checks that the duals prove the matching optimal (complementary slackness).
    fn check_optimum(&self) {
        let n = self.n;
        // the blossoms holding a vertex, from the top-level one down
        let blossoms_of = |v: usize| {
            let mut blossoms = Vec::new();
            let mut b = self.parent[v];
            while let Some(parent) = b {
                blossoms.push(parent);
                b = self.parent[parent];
            }
            blossoms.reverse();
            blossoms
        };
        for u in 0..n {
            for v in u + 1..n {
                let weight = self.weight(u, v);
                if weight == W::ZERO {
                    assert_ne!(self.mate[u], Some(v), "only edges are matched");
                    continue;
                }
                // the dual sum of the edge's constraint
                let mut sum = self.dual[u] + self.dual[v];
                for (bu, bv) in blossoms_of(u).into_iter().zip(blossoms_of(v)) {
                    if bu != bv {
                        break;
                    }
                    sum = sum + self.dual[bu] + self.dual[bu];
                }
                assert!(
                    sum >= weight + weight,
                    "the edge {u}-{v} has negative slack"
                );
                if self.mate[u] == Some(v) {
                    assert_eq!(
                        sum,
                        weight + weight,
                        "the matched edge {u}-{v} is not tight"
                    );
                }
            }
        }
        for v in 0..n {
            match self.mate[v] {
                Some(mate) => assert_eq!(self.mate[mate], Some(v)),
                None => assert_eq!(self.dual[v], W::ZERO, "the free vertex {v} has a dual"),
            }
        }
        // a blossom of positive dual has as many matched edges as it can
        for b in n..2 * n {
            if self.base[b].is_some() && self.dual[b] > W::ZERO {
                assert_eq!(self.ends[b].len() % 2, 1);
                for end in self.ends[b].iter().skip(1).step_by(2) {
                    assert_eq!(self.mate[end.at], Some(end.from));
                }
            }
        }
    }
}

#[test]
fn matches_as_well_as_trying_every_matching_on_small_graphs() {
    let mut rng = StdRng::seed_from_u64(123);
    for _ in 0..5000 {
        let len = rng.random_range(0..=10);
        let density = [0.2, 0.5, 0.8, 1.0][rng.random_range(0..4)];
        // small weights for many ties, large ones for few
        let max = [0, 1, 3, 10, 1_000_000][rng.random_range(0..5)];
        let graph = random_graph(&mut rng, len, density, max);

        let matching = graph.matching();

        assert_eq!(
            graph.value(&matching),
            graph.brute_force(),
            "weights {:?}",
            graph.weights
        );
    }
}

#[test]
fn proves_its_matchings_optimal_on_larger_graphs() {
    let mut rng = StdRng::seed_from_u64(124);
    for _ in 0..100 {
        let len = rng.random_range(10..=60);
        let density = [0.1, 0.5, 1.0][rng.random_range(0..3)];
        let max = [1, 10, 1_000_000][rng.random_range(0..3)];
        let graph = random_graph(&mut rng, len, density, max);

        let matching = graph.matching();

        graph.value(&matching);
    }
}

/// Weights wider than a `u128`, shifted far beyond it, match as well as the narrow ones do.
#[test]
fn matches_wide_weights_as_narrow_ones() {
    let mut rng = StdRng::seed_from_u64(125);
    for _ in 0..200 {
        let len = rng.random_range(0..=30);
        let density = [0.2, 0.5, 1.0][rng.random_range(0..3)];
        let max = [1, 10, 1_000_000][rng.random_range(0..3)];
        let graph = random_graph(&mut rng, len, density, max);
        let mut wide = Graph::<Wide<4>>::new(len);
        for u in 0..len {
            for v in u + 1..len {
                if let Some(weight) = graph.weight(u, v) {
                    wide = wide.with(u, v, Wide::from(weight) << 150);
                }
            }
        }

        let (pairs, weight) = graph.value(&graph.matching());
        assert_eq!(
            wide.value(&wide.matching()),
            (pairs, Wide::from(weight) << 150)
        );
    }
}

/// After changing the weights at a few vertices, the matching repaired is as good as one found
/// anew, and its duals prove it optimal.
#[test]
fn repairs_its_matching_after_weights_change() {
    let mut rng = StdRng::seed_from_u64(126);
    for _ in 0..300 {
        let len = rng.random_range(0..=10);
        let max = [1, 3, 10, 1_000_000][rng.random_range(0..4)];
        let density = [0.2, 0.5, 0.8, 1.0][rng.random_range(0..4)];
        let mut graph = random_graph(&mut rng, len, density, max);
        let mut matcher = Matcher::empty(len, max);
        for u in 0..len {
            for v in u + 1..len {
                matcher.set_weight(u, v, graph.weight(u, v));
            }
        }
        for _ in 0..8 {
            matcher.solve();
            matcher.check_optimum();
            assert_eq!(graph.value(&matcher.mate), graph.brute_force());
            if len < 2 {
                break;
            }
            // change the edges of a few vertices
            for _ in 0..rng.random_range(1..=3) {
                let u = rng.random_range(0..len);
                for v in (0..len).filter(|&v| v != u) {
                    if rng.random_bool(0.5) {
                        let weight = rng.random_bool(density).then(|| rng.random_range(0..=max));
                        graph = graph.set(u, v, weight);
                        matcher.set_weight(u, v, weight);
                    }
                }
            }
        }
    }
}

/// Edges changed anywhere, some at vertices released already, some changing at half the
/// vertices or more, which start anew: the matching is as good as one found anew, and its duals
/// prove it optimal.
#[test]
fn repairs_its_matching_after_edges_change_anywhere() {
    let mut rng = StdRng::seed_from_u64(128);
    for _ in 0..300 {
        let len = rng.random_range(2..=10);
        let max = [0, 1, 3, 10, 1_000_000][rng.random_range(0..5)];
        let density = [0.2, 0.5, 0.8, 1.0][rng.random_range(0..4)];
        let mut graph = random_graph(&mut rng, len, density, max);
        let mut matcher = Matcher::empty(len, max);
        for u in 0..len {
            for v in u + 1..len {
                matcher.set_weight(u, v, graph.weight(u, v));
            }
        }
        for _ in 0..8 {
            matcher.solve();
            matcher.check_optimum();
            assert_eq!(graph.value(&matcher.mate), graph.brute_force());
            for _ in 0..rng.random_range(1..=len) {
                let (u, v) = (rng.random_range(0..len), rng.random_range(0..len));
                if u != v {
                    let weight = rng.random_bool(density).then(|| rng.random_range(0..=max));
                    graph = graph.set(u, v, weight);
                    matcher.set_weight(u, v, weight);
                }
            }
        }
    }
}

/// Repairing scales: on larger graphs too, every repaired matching is proven optimal.
#[test]
fn repairs_its_matching_on_larger_graphs() {
    let mut rng = StdRng::seed_from_u64(127);
    for _ in 0..20 {
        let len = rng.random_range(10..=60);
        let max = [1, 10, 1_000_000][rng.random_range(0..3)];
        let graph = random_graph(&mut rng, len, 0.7, max);
        let mut matcher = Matcher::empty(len, max);
        for u in 0..len {
            for v in u + 1..len {
                matcher.set_weight(u, v, graph.weight(u, v));
            }
        }
        matcher.solve();
        for _ in 0..30 {
            let u = rng.random_range(0..len);
            for v in (0..len).filter(|&v| v != u) {
                let weight = rng.random_bool(0.7).then(|| rng.random_range(0..=max));
                matcher.set_weight(u, v, weight);
            }
            matcher.solve();
            matcher.check_optimum();
        }
    }
}

#[test]
fn pairs_as_many_as_possible_before_pairing_heavily() {
    // a path 0 - 1 - 2 - 3 whose middle edge outweighs both others
    let graph = Graph::new(4).with(0, 1, 1u32).with(1, 2, 100).with(2, 3, 1);

    let matching = graph.matching();

    assert_eq!(matching, [Some(1), Some(0), Some(3), Some(2)]);
}

#[test]
fn pairs_by_weight_where_the_number_of_pairs_is_the_same() {
    let graph = Graph::new(4)
        .with(0, 1, 5u32)
        .with(2, 3, 5)
        .with(0, 2, 6)
        .with(1, 3, 6);

    let matching = graph.matching();

    assert_eq!(matching, [Some(2), Some(3), Some(0), Some(1)]);
}

#[test]
fn pairs_no_vertices_without_edges() {
    assert_eq!(Graph::<u8>::new(3).matching(), [None; 3]);
    assert_eq!(Graph::<u8>::new(0).matching(), []);
}

#[test]
fn takes_weights_up_to_the_limit_of_their_type() {
    let mut rng = StdRng::seed_from_u64(125);
    let len = 9;
    // 4 · (⌊9 / 2⌋ + 1) · max + 4 ≤ u128::MAX
    let max = (u128::MAX - 4) / 20;
    for _ in 0..100 {
        let mut graph = Graph::new(len);
        for u in 0..len {
            for v in u + 1..len {
                if rng.random_bool(0.7) {
                    graph = graph.with(u, v, max - rng.random_range(0..4));
                }
            }
        }

        let matching = graph.matching();

        assert_eq!(graph.value(&matching), graph.brute_force());
    }
}

#[test]
#[should_panic(expected = "the weights are too large for their type")]
fn panics_on_weights_too_large_for_their_type() {
    // 4 · (⌊2 / 2⌋ + 1) · 31 + 4 = 252 fits, 32 does not
    assert_eq!(
        Graph::new(2).with(0, 1, 31u8).matching(),
        [Some(1), Some(0)]
    );
    Graph::new(2).with(0, 1, 32u8).matching();
}
