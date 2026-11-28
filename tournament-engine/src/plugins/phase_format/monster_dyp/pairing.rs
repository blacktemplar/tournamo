//! Pairing up items so that their pairs cost little, see [`pair_up`].

use std::cmp::Reverse;

/// How often [`improve`] goes over all pairs at most, which bounds its time where every swap it
/// finds makes room for another.
const SWEEPS: usize = 4;

/// Pairs up the items `0..len`, of which there must be an even number, so that the costs of the
/// pairs `cost` gives (symmetric: `cost(a, b) == cost(b, a)`) are low, the worst first: fewer pairs
/// of the worst cost are better than more of a lower one.
///
/// A heuristic, which may miss the best pairing: the item with the costliest best partner left
/// (then the one with the fewest such partners) is paired first, with its cheapest partner, and
/// then two pairs swap partners while that lowers the worse of their costs (or, keeping it, the
/// better). Ties go to the earlier item, so the pairing of items that all cost the same is
/// `(0, 1), (2, 3), ..`: a caller wanting a random pairing among equally good ones shuffles the
/// items first.
///
/// Takes about `len²` evaluations of `cost`, more where many items have costly partners only.
pub(super) fn pair_up<C: Ord + Copy>(
    len: usize,
    cost: impl Fn(usize, usize) -> C,
) -> Vec<(usize, usize)> {
    debug_assert!(
        len.is_multiple_of(2),
        "an odd number of items to pair up: {len}"
    );
    let mut pairs = greedy(len, &cost);
    improve(&mut pairs, &cost);
    pairs
}

/// The cheapest partner cost an item has left, and how many partners left cost that.
#[derive(Clone, Copy)]
struct Best<C> {
    cost: C,
    count: usize,
}

/// The best partners `item` has among `free` (which may contain it), [`None`] if it has none.
fn best_among<C: Ord + Copy>(
    item: usize,
    free: &[usize],
    cost: &impl Fn(usize, usize) -> C,
) -> Option<Best<C>> {
    let mut best: Option<Best<C>> = None;
    for &other in free.iter().filter(|&&other| other != item) {
        let cost = cost(item, other);
        match &mut best {
            Some(best) if best.cost < cost => {}
            Some(best) if best.cost == cost => best.count += 1,
            _ => best = Some(Best { cost, count: 1 }),
        }
    }
    best
}

/// Pairs up the items most constrained first, see [`pair_up`].
fn greedy<C: Ord + Copy>(len: usize, cost: &impl Fn(usize, usize) -> C) -> Vec<(usize, usize)> {
    // kept in order, so that ties go to the earlier item
    let mut free: Vec<usize> = (0..len).collect();
    // an item's best partners only change when one of them is paired, so rather than looking for
    // them anew after every pair, each item counts how many it has left, and looks only when none
    // is left; for an item with no partner left the entry is stale, and never read again
    let mut best: Vec<Option<Best<C>>> =
        (0..len).map(|item| best_among(item, &free, cost)).collect();
    let mut pairs = Vec::with_capacity(len / 2);
    while let Some(&item) = free.iter().max_by_key(|&&item| {
        let best = best[item].expect("an item left has a partner left");
        // `max_by_key` takes the last of equal keys, so the earlier item is the larger key
        (best.cost, Reverse(best.count), Reverse(item))
    }) {
        let lowest = best[item].expect("an item left has a partner left").cost;
        // the first of its best partners: none costs less
        let partner = free
            .iter()
            .copied()
            .find(|&other| other != item && cost(item, other) == lowest)
            .expect("an item counts the best partners it has left");
        pairs.push((item, partner));
        free.retain(|&other| other != item && other != partner);
        for &other in &free {
            let Some(other_best) = &mut best[other] else {
                continue;
            };
            for paired in [item, partner] {
                // the paired item first, which this loop does not vary: a cost read from a table by
                // its first item reads one row of it
                if cost(paired, other) == other_best.cost {
                    other_best.count -= 1;
                }
            }
            if other_best.count == 0 {
                best[other] = best_among(other, &free, cost);
            }
        }
    }
    pairs
}

/// The two costs `a` and `b`, the worse first, as two pairs are compared by.
fn worse_first<C: Ord>(a: C, b: C) -> (C, C) {
    if a < b { (b, a) } else { (a, b) }
}

/// Swaps partners between two of `pairs` while that makes them cheaper, see [`pair_up`]: lowering
/// the worse cost of the two, or else the better one, lowers the costs of all pairs, the worst
/// first, whatever the other pairs cost.
fn improve<C: Ord + Copy>(pairs: &mut [(usize, usize)], cost: &impl Fn(usize, usize) -> C) {
    let cost_of = |&(a, b): &(usize, usize)| cost(a, b);
    for _ in 0..SWEEPS {
        // only a pair costing more than the lowest is tried as the first of two: two pairs of the
        // lowest cost seldom swap into cheaper ones, and in most pairings every pair costs the
        // lowest, so nothing is tried at all
        let Some(lowest) = pairs.iter().map(cost_of).min() else {
            return;
        };
        let mut improved = false;
        for first in 0..pairs.len() {
            for second in 0..pairs.len() {
                if cost_of(&pairs[first]) == lowest {
                    break;
                }
                if second == first {
                    continue;
                }
                let ((a, b), (c, d)) = (pairs[first], pairs[second]);
                let now = worse_first(cost(a, b), cost(c, d));
                let better = [((a, c), (b, d)), ((a, d), (b, c))]
                    .into_iter()
                    .map(|(p, q)| (worse_first(cost_of(&p), cost_of(&q)), (p, q)))
                    .filter(|(swapped, _)| *swapped < now)
                    .min_by_key(|(swapped, _)| *swapped);
                if let Some((_, (first_pair, second_pair))) = better {
                    pairs[first] = first_pair;
                    pairs[second] = second_pair;
                    improved = true;
                }
            }
        }
        if !improved {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use itertools::Itertools;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    /// The cost of a pair in `costly` (in either order), 0 for any other.
    fn costs(costly: &[((usize, usize), u32)]) -> impl Fn(usize, usize) -> u32 + '_ {
        |a, b| {
            costly
                .iter()
                .find(|&&(pair, _)| pair == (a, b) || pair == (b, a))
                .map_or(0, |&(_, cost)| cost)
        }
    }

    /// The pairs, each smaller item first, sorted.
    fn normalized(pairs: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
        pairs
            .into_iter()
            .map(|(a, b)| (a.min(b), a.max(b)))
            .sorted()
            .collect()
    }

    #[test]
    fn every_item_is_paired_once() {
        let pairs = pair_up(10, |a, b| (a * b) % 3);

        let items = pairs
            .iter()
            .flat_map(|&(a, b)| [a, b])
            .sorted()
            .collect_vec();
        assert_eq!(items, (0..10).collect_vec());
    }

    #[test]
    fn items_that_all_cost_the_same_are_paired_in_order() {
        assert_eq!(pair_up(6, |_, _| 0), [(0, 1), (2, 3), (4, 5)]);
    }

    #[test]
    fn nothing_is_paired_of_no_items() {
        assert_eq!(pair_up(0, |_, _| 0), []);
    }

    #[test]
    fn a_costly_pair_is_avoided() {
        let pairs = pair_up(4, costs(&[((0, 1), 1)]));

        assert_eq!(normalized(pairs), [(0, 2), (1, 3)]);
    }

    #[test]
    fn the_item_with_the_fewest_cheap_partners_is_paired_first() {
        // 2 and 3 have one cheap partner each, and 0 would take 1, leaving them to each other, if
        // it came first
        let pairs = greedy(4, &costs(&[((1, 3), 1), ((2, 3), 1), ((0, 2), 1)]));

        assert_eq!(normalized(pairs), [(0, 3), (1, 2)]);
    }

    #[test]
    fn two_pairs_of_a_lower_cost_beat_one_of_a_higher() {
        let pairs = pair_up(
            4,
            costs(&[
                ((0, 1), 2),
                ((0, 3), 2),
                ((1, 2), 2),
                ((0, 2), 1),
                ((1, 3), 1),
            ]),
        );

        assert_eq!(normalized(pairs), [(0, 2), (1, 3)]);
    }

    #[test]
    fn swapping_partners_mends_what_pairing_greedily_leaves() {
        let cost = costs(&[((0, 1), 1)]);
        let mut pairs = [(0, 1), (2, 3)];

        improve(&mut pairs, &cost);

        assert!(pairs.iter().all(|&(a, b)| cost(a, b) == 0), "{pairs:?}");
    }

    #[test]
    fn partners_are_not_swapped_where_that_is_no_better() {
        // 0 costs as much with anyone
        let costly = (1..6).map(|other| ((0, other), 1)).collect_vec();
        let mut pairs = [(0, 1), (2, 3), (4, 5)];

        improve(&mut pairs, &costs(&costly));

        assert_eq!(pairs, [(0, 1), (2, 3), (4, 5)]);
    }
}
