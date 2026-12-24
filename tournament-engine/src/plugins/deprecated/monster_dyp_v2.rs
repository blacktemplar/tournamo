//! The second version of the Monster DYP, see [`MonsterDypV2`]. A frozen copy: never changed, so
//! that what was saved with it keeps replaying as it was played.

use std::num::NonZeroU32;

use itertools::{Itertools, iproduct};
use plugin_factory::{Phrase, Plugin, compatibility::Declaration, config::PluginConfig, register};
use rand::{Rng, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use vec1::vec1;

use crate::{
    Score,
    entities::{Bye, DivisionData, DivisionView, Match, NewMatch, RankingId, details::Part},
    map::Map,
    plugins::{
        facts::{CalculatesMetric, EntrantsPerRanking, NoAbsenceByes},
        match_format::MatchFormat,
        metrics_calculator::{
            points::{MorePoints, Points, PointsCalculator},
            wins_draws_losses::WinsDrawsLossesCalculator,
        },
        phase_format::{PhaseFormat, PhaseSuggestions, Schedule},
    },
};

/// Pairing up items so that their pairs cost little, see [`pair_up`].
mod pairing {
    use std::cmp::Reverse;

    /// How often [`improve`] goes over all pairs at most, which bounds its time where every swap it
    /// finds makes room for another.
    const SWEEPS: usize = 4;

    /// Pairs up the items `0..len`, of which there must be an even number, so that the costs of the
    /// pairs `cost` gives (symmetric: `cost(a, b) == cost(b, a)`) are low, the worst first: fewer
    /// pairs of the worst cost are better than more of a lower one.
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
        // an item's best partners only change when one of them is paired, so rather than looking
        // for them anew after every pair, each item counts how many it has left, and looks only
        // when none is left; for an item with no partner left the entry is stale, and never read
        // again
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
                    // the paired item first, which this loop does not vary: a cost read from a
                    // table by its first item reads one row of it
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

    /// Swaps partners between two of `pairs` while that makes them cheaper, see [`pair_up`]:
    /// lowering the worse cost of the two, or else the better one, lowers the costs of all pairs,
    /// the worst first, whatever the other pairs cost.
    fn improve<C: Ord + Copy>(pairs: &mut [(usize, usize)], cost: &impl Fn(usize, usize) -> C) {
        let cost_of = |&(a, b): &(usize, usize)| cost(a, b);
        for _ in 0..SWEEPS {
            // only a pair costing more than the lowest is tried as the first of two: two pairs of
            // the lowest cost seldom swap into cheaper ones, and in most pairings every pair costs
            // the lowest, so nothing is tried at all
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
}

/// The second version of [`MonsterDyp`], which competitions saved with it keep playing. In the
/// Swiss system it draws each round on its own, once the one before is finished, rather than
/// when asked to.
///
/// A Monster DYP ("draw your partner"): every round, the rankings are drawn into teams of two, and
/// every team plays another drawn team.
///
/// Every ranking keeps its own place in the ranking and gets the result of every match its team
/// played. If the number of rankings is not a multiple of four, the ones left over sit the round
/// out, each with a bye. Those are always drawn from the rankings that sat out the fewest rounds so
/// far, so the numbers of matches the rankings play differ by at most one. With fewer than four
/// rankings nothing is scheduled.
///
/// The draw is random, but avoids teaming up two rankings more often than its rounds with the same
/// partner, and letting two rankings play against each other more often than its rounds against
/// the same opponent, as far as it finds a way to.
///
/// All rounds are scheduled at once, when the phase starts, unless it is played in the Swiss
/// system: then every round is drawn once the one before it is finished, and the teams drawn play
/// teams whose rankings have as many [`Points`] together, as far as avoiding opponents allows; of
/// the rankings of equally many byes, those of the fewest points sit out; in a round with fewer
/// than four rankings present, those present sit out. A Monster DYP in the Swiss system requires
/// the points, and takes entrants joining late, from the next round it draws on (see
/// [`AddLateEntrant`](crate::AddLateEntrant)).
///
/// [`MonsterDyp`]: crate::plugins::phase_format::MonsterDyp
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::monster_dyp",
    version = 2,
    label = "Monster DYP",
    description = "“draw your partner”, as in foosball: every round, entrants are drawn into \
                   teams of two that play each other, and each entrant is ranked on its own",
    declare_static = Self::declare_static,
    declare = Self::declare
)]
pub struct MonsterDypV2 {
    // all rounds are scheduled at once, so far more than a day's play would hold the page up
    #[plugin(
        label = "rounds",
        level = basic,
        description = "all of them are drawn at the start, unless the opponents go by points",
        min = 1,
        max = 100,
        default = 5
    )]
    rounds: u32,
    #[plugin(
        label = "opponents by points",
        level = basic,
        description = "as in the Swiss system: every round is drawn once the one before it is \
                       finished, and teams play teams of as many points",
        default = false
    )]
    swiss: bool,
    #[plugin(
        label = "rounds with the same partner",
        description = "how often two entrants may be teamed up before the draw avoids it",
        min = 1,
        max = 100,
        default = 1
    )]
    max_same_partner: u32,
    #[plugin(
        label = "rounds against the same opponent",
        description = "how often two entrants may play against each other before the draw \
                       avoids it",
        min = 1,
        max = 100,
        default = 2
    )]
    max_same_opponent: u32,
}

impl MonsterDypV2 {
    fn declare_static(declaration: &mut Declaration) {
        // the teams are drawn per match, so a ranking that already stands for a team of two
        // cannot be drawn into one
        declaration.require_that::<EntrantsPerRanking>(
            Phrase::new("entrants-per-ranking", "the entrants ranked"),
            Phrase::new("single-players", "single players"),
            |entrants| *entrants == EntrantsPerRanking::SINGLE,
        );
    }

    fn declare(&self, declaration: &mut Declaration) {
        if self.swiss {
            declaration.require::<CalculatesMetric<Points>>(Phrase::new("points", "the points"));
        } else {
            // every round is drawn when the phase starts
            declaration.provide(NoAbsenceByes);
        }
    }

    /// A round drawn between the rankings `present` of `history` (by index, in order), given what
    /// they played before, and, in the Swiss system, their points (by index): of a few draws, the
    /// first teaming up and letting meet none too often, or else the one doing so least.
    fn draw_round(
        &self,
        rng: &mut impl Rng,
        history: &History,
        present: &[usize],
        points: Option<&[Score]>,
    ) -> Round {
        // the teams are drawn before who plays whom, so a draw can leave nothing but opponents
        // met too often where another one would not: drawing again finds one most of the time
        // the first did not, and costs nothing where it did
        let mut best: Option<(TooOften, Round)> = None;
        for _ in 0..ATTEMPTS {
            let round = self.draw_once(rng, history, present, points);
            let too_often = self.too_often(history, &round);
            if too_often == TooOften::default() {
                return round;
            }
            if best.as_ref().is_none_or(|(best, _)| too_often < *best) {
                best = Some((too_often, round));
            }
        }
        best.expect("a round is drawn at least once").1
    }

    /// How far `round` teams up and lets meet rankings too often, given `history`.
    fn too_often(&self, history: &History, round: &Round) -> TooOften {
        let most_and_sum = |excesses: &mut dyn Iterator<Item = u32>| {
            excesses.fold((0, 0), |(most, sum), excess| {
                (most.max(excess), sum + excess)
            })
        };
        let teams = round.matches.iter().flatten();
        let matches = round.matches.iter();
        TooOften {
            partners: most_and_sum(
                &mut teams.map(|&[a, b]| excess(history.partners(a, b), self.max_same_partner)),
            ),
            opponents: most_and_sum(&mut matches.flat_map(|[a, b]| {
                iproduct!(a, b)
                    .map(|(&x, &y)| excess(history.opponents(x, y), self.max_same_opponent))
            })),
        }
    }

    /// A round drawn as [`Self::draw_round`] draws each of its draws.
    fn draw_once(
        &self,
        rng: &mut impl Rng,
        history: &History,
        present: &[usize],
        points: Option<&[Score]>,
    ) -> Round {
        let len = present.len();
        // everything below picks the first in this order of what is equally good
        let mut order = present.to_vec();
        order.shuffle(rng);
        let sitting_out = order
            .iter()
            .copied()
            .sorted_by_key(|&i| (history.byes[i], points.map(|points| points[i])))
            .take(len % 4)
            .collect_vec();
        // the playing rankings are taken in shuffled order rather than in the sorted one above,
        // which would team up rankings that sat out equally often
        let playing = order
            .into_iter()
            .filter(|i| !sitting_out.contains(i))
            .collect_vec();
        let teams = pairing::pair_up(playing.len(), |a, b| {
            excess(
                history.partners(playing[a], playing[b]),
                self.max_same_partner,
            )
        })
        .into_iter()
        .map(|(a, b)| [playing[a], playing[b]])
        .collect_vec();
        // how often the rankings of two teams met too often: the most of the four pairs of
        // opponents, then the sum; spelt out, since `iproduct!` takes four times as long here,
        // where every pairing of 2000 rankings asks it a million times
        let opponents = |a: usize, b: usize| {
            let ([a1, a2], [b1, b2]) = (teams[a], teams[b]);
            let [e1, e2, e3, e4] = [(a1, b1), (a1, b2), (a2, b1), (a2, b2)]
                .map(|(x, y)| excess(history.opponents(x, y), self.max_same_opponent));
            (e1.max(e2).max(e3).max(e4), e1 + e2 + e3 + e4)
        };
        let pairs = match points {
            Some(points) => {
                let of_team = |team: [usize; 2]| points[team[0]] + points[team[1]];
                pairing::pair_up(teams.len(), |a, b| {
                    let (a_points, b_points) = (of_team(teams[a]), of_team(teams[b]));
                    let apart = a_points.max(b_points) - a_points.min(b_points);
                    (opponents(a, b), apart)
                })
            }
            None => pairing::pair_up(teams.len(), opponents),
        };
        Round {
            sitting_out,
            matches: pairs
                .into_iter()
                .map(|(a, b)| [teams[a], teams[b]])
                .collect(),
        }
    }

    /// All rounds at once, without the Swiss system.
    fn all_rounds(&self, data: &DivisionData) -> Schedule {
        let ranking_ids = data.rankings().keys().copied().collect_vec();
        let mut history = History::new(ranking_ids.len());
        let everyone = (0..ranking_ids.len()).collect_vec();
        let mut schedule = Schedule::default();
        for round in 1..=self.rounds {
            let round = NonZeroU32::new(round).expect("rounds are counted from 1");
            let drawn = self.draw_round(&mut data.rng_of_round(round), &history, &everyone, None);
            history.record(&drawn);
            drawn.schedule(round, &ranking_ids, &mut schedule);
        }
        schedule
    }

    /// The next round in the Swiss system, if the last one is finished.
    fn next_round(&self, data: &DivisionData) -> Schedule {
        // the matches and byes are kept in scheduling order, so only the last round's are looked
        // at, not every match after every result; a round without a match (too few present) has
        // a bye
        let last = data
            .matches()
            .values()
            .next_back()
            .map(Match::round)
            .max(data.byes().values().next_back().map(Bye::round));
        let round = match last {
            None => NonZeroU32::MIN,
            Some(last) if last.get() >= self.rounds => return Schedule::default(),
            Some(last) => {
                let open = data
                    .matches()
                    .values()
                    .rev()
                    .take_while(|r#match| r#match.round() == last)
                    .any(|r#match| !r#match.is_finished());
                if open {
                    return Schedule::default();
                }
                last.saturating_add(1)
            }
        };
        let ranking_ids = data.rankings().keys().copied().collect_vec();
        let present = ranking_ids
            .iter()
            .positions(|ranking| data.absence_of(*ranking, round).is_none())
            .collect_vec();
        if present.len() < 4 {
            // nobody plays: those present sit the round out, and a round nobody is present in is
            // that of the absences
            let byes = if present.is_empty() {
                data.absence_byes(round)
            } else {
                present
                    .into_iter()
                    .map(|i| Bye::new(ranking_ids[i], round))
                    .collect()
            };
            return Schedule {
                matches: Vec::new(),
                byes,
            };
        }
        let history = History::of(data);
        let points = data
            .rankings()
            .values()
            .map(|ranking| {
                ranking
                    .metric::<Points>()
                    .map_or(Score::ZERO, Points::total)
            })
            .collect_vec();
        let drawn = self.draw_round(
            &mut data.rng_of_round(round),
            &history,
            &present,
            Some(&points),
        );
        let mut schedule = Schedule::default();
        drawn.schedule(round, &ranking_ids, &mut schedule);
        schedule
    }
}

/// How often [`MonsterDypV2::draw_round`] draws a round at most.
const ATTEMPTS: usize = 8;

/// How far a round teams up rankings too often, then how far it lets them meet too often: each
/// the most a pair is beyond its most, then the sum of all, see [`excess`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct TooOften {
    partners: (u32, u32),
    opponents: (u32, u32),
}

/// How far `count` times is beyond the most of `max` times: 0 up to `max - 1`, so that a pairing
/// within the most is as good as any other.
fn excess(count: u32, max: u32) -> u32 {
    count.saturating_sub(max.saturating_sub(1))
}

/// What the rankings of a division played before a round, each by its index among the rankings.
struct History {
    len: usize,
    /// How often two rankings were teamed up, by `a * len + b` and `b * len + a`.
    partners: Vec<u8>,
    /// How often two rankings played against each other, as `partners`.
    opponents: Vec<u8>,
    /// How many byes each ranking had.
    byes: Vec<u32>,
}

impl History {
    /// The history of `len` rankings that played nothing yet.
    fn new(len: usize) -> Self {
        Self {
            len,
            // at most 100 rounds, so a byte counts them, a quarter of the memory a `u32` would
            // take with 2000 rankings
            partners: vec![0; len * len],
            opponents: vec![0; len * len],
            byes: vec![0; len],
        }
    }

    /// What the rankings of `data` played and sat out.
    fn of(data: &DivisionData) -> Self {
        let index: Map<_, _> = data
            .rankings()
            .keys()
            .enumerate()
            .map(|(index, id)| (*id, index))
            .collect();
        let mut history = Self::new(index.len());
        let indices = |team: &[_]| team.iter().map(|id| index[id]).collect_vec();
        for r#match in data.matches().values() {
            let (a, b) = (indices(r#match.team_a()), indices(r#match.team_b()));
            for team in [&a, &b] {
                for [x, y] in team.iter().array_combinations() {
                    history.count_partners(*x, *y);
                }
            }
            for (x, y) in iproduct!(&a, &b) {
                history.count_opponents(*x, *y);
            }
        }
        for bye in data.byes().values() {
            history.byes[index[&bye.ranking()]] += 1;
        }
        history
    }

    fn partners(&self, a: usize, b: usize) -> u32 {
        self.partners[a * self.len + b].into()
    }

    fn opponents(&self, a: usize, b: usize) -> u32 {
        self.opponents[a * self.len + b].into()
    }

    fn count_partners(&mut self, a: usize, b: usize) {
        for at in [a * self.len + b, b * self.len + a] {
            self.partners[at] = self.partners[at].saturating_add(1);
        }
    }

    fn count_opponents(&mut self, a: usize, b: usize) {
        for at in [a * self.len + b, b * self.len + a] {
            self.opponents[at] = self.opponents[at].saturating_add(1);
        }
    }

    /// Counts what `round` plays.
    fn record(&mut self, round: &Round) {
        for &i in &round.sitting_out {
            self.byes[i] += 1;
        }
        for [a, b] in &round.matches {
            for [x, y] in [a, b] {
                self.count_partners(*x, *y);
            }
            for (x, y) in iproduct!(a, b) {
                self.count_opponents(*x, *y);
            }
        }
    }
}

/// A round drawn, each ranking by its index among the rankings.
struct Round {
    sitting_out: Vec<usize>,
    /// The two teams of each match.
    matches: Vec<[[usize; 2]; 2]>,
}

impl Round {
    /// Adds this round to `schedule` as the round `round` of the rankings `ranking_ids`.
    fn schedule(self, round: NonZeroU32, ranking_ids: &[RankingId], schedule: &mut Schedule) {
        schedule.byes.extend(
            self.sitting_out
                .into_iter()
                .map(|i| Bye::new(ranking_ids[i], round)),
        );
        schedule
            .matches
            .extend(self.matches.into_iter().map(|[[a1, a2], [b1, b2]]| {
                NewMatch::new(
                    vec1![ranking_ids[a1], ranking_ids[a2]],
                    vec1![ranking_ids[b1], ranking_ids[b2]],
                    round,
                )
            }));
    }
}

#[register]
impl PhaseFormat for MonsterDypV2 {
    /// Every round is drawn by lot, whatever order the entrants start in.
    fn reads_seeding(&self) -> bool {
        false
    }

    /// Ranked by points, and showing the wins, draws and losses as well.
    fn suggestions(&self, _: &dyn MatchFormat) -> PhaseSuggestions {
        // sitting a round out scores like a win, so the matches played need no tie break
        PhaseSuggestions {
            ranking: vec![PluginConfig::of::<MorePoints>()],
            metrics: vec![
                PluginConfig::of::<WinsDrawsLossesCalculator>(),
                PluginConfig::of::<PointsCalculator>(),
            ],
            across: PhaseSuggestions::across_by_points(),
            ..PhaseSuggestions::default()
        }
    }

    fn min_entrants(&self) -> usize {
        4
    }

    /// Any: the format keeps nothing of the results, and rounds drawn are kept as they are.
    fn accepts_correction(&self, _: &DivisionData, _: &Match, _: &Part) -> bool {
        true
    }

    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        if data.rankings().len() < 4 {
            Schedule::default()
        } else if self.swiss {
            self.next_round(data)
        } else if data.has_schedule() {
            Schedule::default()
        } else {
            self.all_rounds(data)
        }
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }

    fn accepts_late_entrants(&self) -> bool {
        // in the Swiss system, every round is drawn among the rankings there are by then
        self.swiss
    }
}
