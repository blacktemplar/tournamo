//! Rounds a ranking did not play, as FIDE's tie-break regulations count them in the tie-breaks
//! based on the opponents' scores (C.07 in force since 1 March 2026, Article 16): Buchholz and
//! Sonneborn-Berger.

use plugin_factory::{downcast_ref, schema::DependencyOrderedSet};
use serde::{Deserialize, Serialize};

use crate::{
    entities::{AbsenceKind, ByeKind, DivisionData, RankingId, ResultOfTeam},
    map::Map,
    plugins::metrics_calculator::{
        MetricsCalculator,
        points::{Points, PointsCalculator},
    },
    score::Score,
    type_map::TypeMapValue,
};

/// How a tie-break based on the opponents' scores counts the rounds a ranking did not play: its
/// byes and its matches decided by a forfeit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum UnplayedRounds {
    /// As FIDE's tie-break regulations count them (C.07 of 2026, Article 16), see [`Rounds`].
    #[default]
    Fide,
    /// As before those rules were followed, for the phases of competitions saved then: a forfeit
    /// counts as a match played, a bye counts no opponent.
    AsBefore,
}

/// What a calculator counting the rounds not played as FIDE does keeps of its division: how the
/// byes are scored and how many rounds were counted so far.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct FideRounds {
    /// The points calculator of the division, which scores its byes.
    points: Option<PointsCalculator>,
    /// The last round counted so far, the number of rounds of the tournament for a bye.
    rounds: u32,
}

impl FideRounds {
    /// Nothing counted yet, nothing prepared.
    pub(crate) const fn new() -> Self {
        Self {
            points: None,
            rounds: 0,
        }
    }

    /// Takes the points calculator among `calculators`, if any, before anything is counted.
    pub(crate) fn prepare(&mut self, calculators: &DependencyOrderedSet<dyn MetricsCalculator>) {
        self.points = calculators
            .iter()
            .find_map(|calculator| downcast_ref::<PointsCalculator, _>(&**calculator))
            .copied();
        self.rounds = 0;
    }

    /// The metric `M` that `value` makes of what the rounds of a ranking count as, of every ranking
    /// of `data` whose metric the round `round` of `changed` just counted changed: theirs, their
    /// opponents', and, if it is a new last round, every ranking's with a bye.
    pub(crate) fn changes<M: TypeMapValue + PartialEq>(
        &mut self,
        data: &DivisionData,
        round: u32,
        changed: &[RankingId],
        value: impl Fn(&[Opponent]) -> M,
    ) -> Vec<(RankingId, M)> {
        let new_last = round > self.rounds;
        self.rounds = self.rounds.max(round);
        let mut rounds = Rounds::new(data, self.points, self.rounds);
        let mut affected = rounds.depending_on(changed);
        if new_last {
            let with_byes: Vec<_> = rounds
                .with_byes()
                .filter(|ranking| !affected.contains(ranking))
                .collect();
            affected.extend(with_byes);
        }
        affected
            .into_iter()
            .map(|ranking_id| &data.rankings()[&ranking_id])
            .filter_map(|ranking| {
                let metric = value(&rounds.of(ranking.id()));
                (ranking.metric::<M>() != Some(&metric)).then_some((ranking.id(), metric))
            })
            .collect()
    }
}

/// What a round of a ranking counts as in a tie-break based on the opponents' scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opponent {
    /// A match played against an opponent of the [adjusted score](Rounds::adjusted) `score`, of
    /// the result `result` for the ranking; a match of several rankings a side counts each.
    Played { score: Score, result: ResultOfTeam },
    /// A round not played, as if played against a dummy of the score `score` with the result
    /// `result`, the one the points the ranking got for it correspond to (Article 16.4): a match
    /// decided by a forfeit, against a dummy for each scheduled opponent, or a bye, against one;
    /// `voluntary` if the ranking was not available to play (Article 16.1.2): a bye it asked for
    /// or a forfeit it lost.
    Dummy {
        score: Score,
        result: ResultOfTeam,
        voluntary: bool,
    },
}

impl Opponent {
    /// The score it counts with.
    pub(crate) fn score(self) -> Score {
        match self {
            Opponent::Played { score, .. } | Opponent::Dummy { score, .. } => score,
        }
    }

    /// The result of the ranking against it.
    pub(crate) fn result(self) -> ResultOfTeam {
        match self {
            Opponent::Played { result, .. } | Opponent::Dummy { result, .. } => result,
        }
    }

    /// What it added to a tie-break, `value`, for a criterion leaving some out.
    pub(crate) fn added(self, value: Score) -> Added {
        Added {
            value,
            opponent: self.score(),
            voluntary: matches!(
                self,
                Opponent::Dummy {
                    voluntary: true,
                    ..
                }
            ),
        }
    }
}

/// What a round added to a tie-break based on the opponents' scores, for a criterion leaving some
/// rounds out, as FIDE's modifiers do (C.07, Articles 14 and 16.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct Added {
    value: Score,
    /// The score of the opponent, by which the least and the most significant are found.
    opponent: Score,
    /// Whether the ranking was not available to play in the round.
    voluntary: bool,
}

impl Added {
    /// What the round added.
    pub(crate) fn value(&self) -> Score {
        self.value
    }
}

/// `added` in an order that does not depend on the order the rounds were counted in, so that a
/// metric holding it does not either.
pub(crate) fn in_order(mut added: Vec<Added>) -> Vec<Added> {
    added.sort_unstable();
    added
}

/// The sum of the values of `added`, leaving out the `lowest` least significant first, then the
/// `highest` most significant: those against the opponent of the fewest (most) points, of several
/// the lowest (highest) value. Where the ranking has rounds it was not available to play, each cut
/// of the least significant leaves out the round of them that added the least instead, unless it
/// added less (Article 16.5).
pub(crate) fn cut(added: &[Added], lowest: u32, highest: u32) -> Score {
    let mut left = added.to_vec();
    let by_significance = |added: &Added| (added.opponent, added.value);
    for _ in 0..lowest {
        let Some(least) = (0..left.len()).min_by_key(|&index| by_significance(&left[index])) else {
            break;
        };
        let voluntary = (0..left.len())
            .filter(|&index| left[index].voluntary)
            .min_by_key(|&index| left[index].value);
        let index = match voluntary {
            Some(voluntary) if left[voluntary].value >= left[least].value => voluntary,
            _ => least,
        };
        left.swap_remove(index);
    }
    for _ in 0..highest {
        let Some(most) = (0..left.len()).max_by_key(|&index| by_significance(&left[index])) else {
            break;
        };
        left.swap_remove(most);
    }
    left.iter().map(|added| added.value).sum()
}

/// A round a ranking played or did not play, as counted: a reported match or a reached bye.
#[derive(Debug, Clone)]
enum Round {
    Match {
        round: u32,
        played: bool,
        result: ResultOfTeam,
    },
    Bye {
        round: u32,
        kind: ByeKind,
    },
}

impl Round {
    fn round(&self) -> u32 {
        match *self {
            Round::Match { round, .. } | Round::Bye { round, .. } => round,
        }
    }

    /// Whether the ranking was not available to play in it (a "VUR", Article 16.1.2): a bye it
    /// asked for or a forfeit it lost.
    fn is_voluntarily_unplayed(&self) -> bool {
        match *self {
            Round::Match { played, result, .. } => !played && result != ResultOfTeam::Win,
            Round::Bye { kind, .. } => is_requested(kind),
        }
    }
}

/// Whether a bye of `kind` is one a ranking asked for (Article 16.1.1): a half-point or a
/// zero-point bye, or absent without one, which FIDE counts as a zero-point bye; not one the format
/// left it with, nor a full-point bye.
fn is_requested(kind: ByeKind) -> bool {
    matches!(
        kind,
        ByeKind::Absence(
            AbsenceKind::HalfPointBye | AbsenceKind::ZeroPointBye | AbsenceKind::Absent
        )
    )
}

/// The rounds of the rankings of a division as the tie-breaks based on the opponents' scores count
/// them under FIDE's rules (Article 16), for one update.
///
/// The number of rounds of the tournament is the last round counted so far, so a bye asked for in
/// it counts as one in the last round; once the last round is played, that is the number of rounds
/// of the tournament.
pub(crate) struct Rounds<'a> {
    data: &'a DivisionData,
    /// The reached byes of each ranking that has any, by round and kind.
    byes: Map<RankingId, Vec<(u32, ByeKind)>>,
    /// The adjusted scores worked out so far, see [`Self::adjusted`].
    adjusted: Map<RankingId, Score>,
    /// The points of a draw times the number of rounds, which a dummy's score of a bye does not
    /// exceed (Article 16.4.2), if the points are known.
    most_for_a_bye: Option<Score>,
    points: Option<PointsCalculator>,
}

impl<'a> Rounds<'a> {
    /// The rounds of the rankings of `data`, `rounds` of them so far, counted so far: its reported
    /// matches and reached byes. `points` scores the byes, if it is known; without it, a dummy of a
    /// bye has the ranking's own score and draws, and a bye asked for counts as it is.
    pub(crate) fn new(
        data: &'a DivisionData,
        points: Option<PointsCalculator>,
        rounds: u32,
    ) -> Self {
        let mut byes: Map<RankingId, Vec<(u32, ByeKind)>> = Map::default();
        for bye in data.byes().values().filter(|bye| bye.is_reached()) {
            byes.entry(bye.ranking())
                .or_default()
                .push((bye.round().get(), bye.kind()));
        }
        Self {
            data,
            byes,
            adjusted: Map::default(),
            most_for_a_bye: points
                .map(|points| points.points_for_draw() * Score::new(f64::from(rounds))),
            points,
        }
    }

    /// The rankings that have a bye.
    pub(crate) fn with_byes(&self) -> impl Iterator<Item = RankingId> + '_ {
        self.byes.keys().copied()
    }

    /// The rankings whose tie-break a change of the score or of the rounds of one of `changed`
    /// changes: these and everyone they played or were scheduled against, once each, in the order
    /// met.
    pub(crate) fn depending_on(&self, changed: &[RankingId]) -> Vec<RankingId> {
        let mut depending = changed.to_vec();
        for ranking in changed {
            for match_id in self.data.rankings()[ranking].played_matches() {
                for other in self.data.matches()[match_id].rankings() {
                    if !depending.contains(other) {
                        depending.push(*other);
                    }
                }
            }
        }
        depending
    }

    /// The points of `ranking`.
    fn score(&self, ranking: RankingId) -> Score {
        self.data.rankings()[&ranking]
            .metric::<Points>()
            .expect("the phase calculates the points")
            .total()
    }

    /// The rounds `ranking` played or did not play, in order.
    fn rounds_of(&self, ranking: RankingId) -> Vec<Round> {
        let data = self.data;
        let mut rounds: Vec<Round> = data.rankings()[&ranking]
            .played_matches()
            .iter()
            .filter_map(|match_id| {
                let r#match = &data.matches()[match_id];
                let team = r#match.team_of(&ranking)?;
                Some(Round::Match {
                    round: r#match.round().get(),
                    played: r#match.was_played(),
                    result: r#match.result()?.for_team(team),
                })
            })
            .chain(
                self.byes
                    .get(&ranking)
                    .into_iter()
                    .flatten()
                    .map(|&(round, kind)| Round::Bye { round, kind }),
            )
            .collect();
        rounds.sort_by_key(Round::round);
        rounds
    }

    /// The score of `ranking` as it counts for the tie-breaks of its opponents (Article 16.3): its
    /// points, but a bye it asked for that only rounds it was not available to play follow, or that
    /// is in the last round, as a draw.
    pub(crate) fn adjusted(&mut self, ranking: RankingId) -> Score {
        if let Some(adjusted) = self.adjusted.get(&ranking) {
            return *adjusted;
        }
        let mut adjusted = self.score(ranking);
        let asked_for_a_bye = self
            .byes
            .get(&ranking)
            .is_some_and(|byes| byes.iter().any(|(_, kind)| is_requested(*kind)));
        if let Some(points) = self.points
            && asked_for_a_bye
        {
            // whether a later round was one the ranking was available to play in
            let mut followed_by_play = false;
            for round in self.rounds_of(ranking).iter().rev() {
                if let Round::Bye { kind, .. } = *round
                    && is_requested(kind)
                    && !followed_by_play
                {
                    adjusted += points.points_for_draw() - points.points_for(kind);
                }
                followed_by_play |= !round.is_voluntarily_unplayed();
            }
        }
        self.adjusted.insert(ranking, adjusted);
        adjusted
    }

    /// What every round `ranking` played or did not play counts as in its own tie-break.
    pub(crate) fn of(&mut self, ranking: RankingId) -> Vec<Opponent> {
        let data = self.data;
        let own = self.score(ranking);
        let mut counted = Vec::new();
        for match_id in data.rankings()[&ranking].played_matches() {
            let r#match = &data.matches()[match_id];
            let (Some(team), Some(result)) = (r#match.team_of(&ranking), r#match.result()) else {
                continue;
            };
            let result = result.for_team(team);
            for opponent in r#match.rankings_of(team.opponent()) {
                let score = self.adjusted(*opponent);
                counted.push(if r#match.was_played() {
                    Opponent::Played { score, result }
                } else {
                    // a forfeit: a dummy of the ranking's own score, but not above the scheduled
                    // opponent's adjusted score (Article 16.4.1)
                    Opponent::Dummy {
                        score: own.min(score),
                        result,
                        voluntary: result != ResultOfTeam::Win,
                    }
                });
            }
        }
        for &(_, kind) in self.byes.get(&ranking).into_iter().flatten() {
            counted.push(Opponent::Dummy {
                score: self.most_for_a_bye.map_or(own, |most| own.min(most)),
                result: self.result_of_bye(kind),
                voluntary: is_requested(kind),
            });
        }
        counted
    }

    /// The result the points of a bye of `kind` correspond to: a win for at least the points of a
    /// win, a draw for at least those of a draw, else a loss.
    fn result_of_bye(&self, kind: ByeKind) -> ResultOfTeam {
        let Some(points) = self.points else {
            return ResultOfTeam::Draw;
        };
        let got = points.points_for(kind);
        if got >= points.points_for_win() {
            ResultOfTeam::Win
        } else if got >= points.points_for_draw() {
            ResultOfTeam::Draw
        } else {
            ResultOfTeam::Loss
        }
    }
}
