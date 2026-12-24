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
            points_by_round::PointsByRoundCalculator,
            wins_draws_losses::WinsDrawsLossesCalculator,
        },
        phase_format::{ByScore, Length, PhaseFormat, PhaseSuggestions, Schedule},
    },
    transitions::AddedMatch,
};

mod pairing;

/// A Monster DYP ("draw your partner"): every round, the rankings are drawn into teams of two, and
/// every team plays another drawn team.
///
/// Every ranking keeps its own place in the ranking and gets the result of every match its team
/// played. If the number of rankings is not a multiple of four, the ones left over sit the round
/// out, each with a bye. Those are always drawn from the rankings that sat out the fewest rounds so
/// far, so the numbers of matches the rankings play differ by at most one; of these, the ones that
/// sat out the round before only where there are too few others. With fewer than four rankings
/// nothing is scheduled.
///
/// The draw is random, but avoids teaming up two rankings more often than its rounds with the same
/// partner, and letting two rankings play against each other more often than its rounds against
/// the same opponent, as far as it finds a way to.
///
/// All rounds are scheduled at once, when the phase starts, unless it is played in the Swiss
/// system: then every round is drawn when asked to (see [`PairRound`](crate::PairRound)), once
/// the one before it is finished, and the teams drawn play
/// teams whose rankings have as many [`Points`] together, as far as avoiding opponents allows; of
/// the rankings that may sit out equally well, those of the fewest points do; in a round with fewer
/// than four rankings present, those present sit out. A Monster DYP in the Swiss system requires
/// the points, and takes entrants joining late, from the next round it draws on (see
/// [`AddLateEntrant`](crate::AddLateEntrant)).
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(
    id = "tournament_engine::monster_dyp",
    version = 3,
    label = "Monster DYP",
    description = "“draw your partner”, as in foosball: every round, entrants are drawn into \
                   teams of two that play each other, and each entrant is ranked on its own",
    declare_static = Self::declare_static,
    declare = Self::declare
)]
pub struct MonsterDyp {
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
        description = "as in the Swiss system: every round is drawn on its own, when asked for \
                       once the one before it is finished, and teams play teams of as many points",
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

impl MonsterDyp {
    /// A Monster DYP of `rounds` rounds, all drawn at the start, avoiding teaming up two rankings
    /// twice and letting two rankings play against each other three times.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn new(rounds: u32) -> Self {
        Self {
            rounds,
            swiss: false,
            max_same_partner: 1,
            max_same_opponent: 2,
        }
    }

    /// Returns this Monster DYP played in the Swiss system.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn swiss(mut self) -> Self {
        self.swiss = true;
        self
    }

    /// Returns this Monster DYP teaming up two rankings at most `max` times, as far as the draw
    /// finds a way to.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn with_max_same_partner(mut self, max: u32) -> Self {
        self.max_same_partner = max;
        self
    }

    /// Returns this Monster DYP letting two rankings play against each other at most `max` times,
    /// as far as the draw finds a way to.
    ///
    /// Requires the `test-util` feature.
    #[cfg(feature = "test-util")]
    pub const fn with_max_same_opponent(mut self, max: u32) -> Self {
        self.max_same_opponent = max;
        self
    }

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
            .sorted_by_key(|&i| {
                (
                    history.byes[i],
                    history.just_sat_out[i],
                    points.map(|points| points[i]),
                )
            })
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

    /// The round after the last one drawn in the Swiss system, unless that was the last of the
    /// phase.
    fn round_after_last(&self, data: &DivisionData) -> Option<NonZeroU32> {
        // the matches and byes are kept in scheduling order; a round without a match (too few
        // present) has a bye
        let last = data
            .matches()
            .values()
            .next_back()
            .map(Match::round)
            .max(data.byes().values().next_back().map(Bye::round));
        match last {
            None => Some(NonZeroU32::MIN),
            Some(last) if last.get() >= self.rounds => None,
            Some(last) => Some(last.saturating_add(1)),
        }
    }

    /// The next round in the Swiss system, asked for once the last one is finished.
    fn next_round_drawn(&self, data: &DivisionData) -> Schedule {
        let Some(round) = self.round_after_last(data) else {
            return Schedule::default();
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
        let history = History::before(round, data);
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

/// How often [`MonsterDyp::draw_round`] draws a round at most.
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
    /// Whether each ranking had a bye in the round just before.
    just_sat_out: Vec<bool>,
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
            just_sat_out: vec![false; len],
        }
    }

    /// What the rankings of `data` played and sat out before `round`, the next one to draw.
    fn before(round: NonZeroU32, data: &DivisionData) -> Self {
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
            let i = index[&bye.ranking()];
            history.byes[i] += 1;
            history.just_sat_out[i] |= bye.round().saturating_add(1) == round;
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

    /// Counts what `round`, the one after those counted so far, plays.
    fn record(&mut self, round: &Round) {
        self.just_sat_out.fill(false);
        for &i in &round.sitting_out {
            self.byes[i] += 1;
            self.just_sat_out[i] = true;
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
impl PhaseFormat for MonsterDyp {
    /// Every round is drawn by lot, whatever order the entrants start in.
    fn reads_seeding(&self) -> bool {
        false
    }

    /// Ranked by points, then the score, if any, and showing the wins, draws and losses as well; in
    /// the Swiss system with the points by round too, for a consumer to say the points the teams
    /// were paired by.
    fn suggestions(&self, match_format: &dyn MatchFormat) -> PhaseSuggestions {
        let by_score = ByScore::of(match_format);
        let mut metrics = vec![
            PluginConfig::of::<WinsDrawsLossesCalculator>(),
            PluginConfig::of::<PointsCalculator>(),
        ];
        if self.swiss {
            metrics.push(PluginConfig::of::<PointsByRoundCalculator>());
        }
        metrics.extend(by_score.metrics);
        // sitting a round out scores like a win, so the matches played need no tie break
        PhaseSuggestions {
            ranking: [
                vec![PluginConfig::of::<MorePoints>()],
                by_score.criteria.clone(),
            ]
            .concat(),
            metrics,
            across: [PhaseSuggestions::across_by_points(), by_score.criteria].concat(),
            ..PhaseSuggestions::default()
        }
    }

    fn min_entrants(&self) -> usize {
        4
    }

    fn length(&self, teams: usize) -> Option<Length> {
        let rounds = self.rounds as usize;
        Some(Length::exactly(rounds, rounds * (teams / 4)))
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
            self.next_round_drawn(data)
        } else if data.has_schedule() {
            Schedule::default()
        } else {
            self.all_rounds(data)
        }
    }

    /// In the Swiss system, so that who is absent from a round or joins late can be said before
    /// it is drawn.
    fn pairs_when_asked(&self) -> bool {
        self.swiss
    }

    /// The round after the last one drawn, unless that was the last of the phase or there are
    /// fewer than four rankings.
    fn next_round(&self, data: &DivisionData) -> Option<NonZeroU32> {
        if data.rankings().len() < 4 {
            return None;
        }
        self.round_after_last(data)
    }

    /// In the Swiss system, a match for every four present in each round left; without it, every
    /// round is scheduled at the start.
    fn matches_to_come(&self, data: &DivisionData) -> usize {
        if !self.swiss {
            return 0;
        }
        self.next_round(data)
            .map_or(0, |next| data.matches_in_rounds(next, self.rounds, 4))
    }

    /// Matches of two against two: every round is drawn on the rounds before it, or all at the
    /// start.
    fn accepts_changed_matches(&self, _: &DivisionData, added: &[AddedMatch]) -> bool {
        added.iter().all(|added| added.has_sides_of(2))
    }

    fn accepts_double_forfeits(&self) -> bool {
        true
    }

    fn accepts_late_entrants(&self) -> bool {
        // in the Swiss system, every round is drawn among the rankings there are by then
        self.swiss
    }
}

#[cfg(test)]
mod tests;
