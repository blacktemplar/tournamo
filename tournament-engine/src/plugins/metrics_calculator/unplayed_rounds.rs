//! Rounds a ranking did not play, as FIDE's tie-break regulations count them in the tie-breaks
//! based on the opponents' scores (C.07 in force since 1 March 2026, Article 16): Buchholz and
//! Sonneborn-Berger.

use plugin_factory::{downcast_ref, schema::DependencyOrderedSet};
use serde::{Deserialize, Serialize};

use crate::{
    entities::{AbsenceKind, Bye, ByeKind, DivisionData, Match, RankingId, ResultOfTeam},
    map::Map,
    plugins::metrics_calculator::{
        MetricsCalculator, OldMetrics,
        points::{Points, PointsCalculator},
    },
    score::Score,
    type_map::TypeMapValue,
};

/// How a tie-break based on the opponents' scores counts the rounds a ranking did not play: its
/// byes and its matches decided by a forfeit; and, where a team has several rankings, its matches.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum UnplayedRounds {
    /// As FIDE's tie-break regulations count them (C.07 of 2026, Article 16), see [`Rounds`]; a
    /// match counts once, its opponents less the partners.
    #[default]
    FideLessPartners,
    /// As FIDE's regulations count them, but each opponent of a match counts and no partner, for
    /// the phases of competitions saved then.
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
    #[cfg(feature = "test-util")]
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

    /// The metric `M`, of the rounds of a ranking each adding what `value` makes of it, of every
    /// ranking of `data` whose metric `counted`, a result or a bye just counted, changed.
    ///
    /// Its rankings are calculated anew from all their rounds, and, if it is in a new last round,
    /// every ranking with a bye, whose dummy that caps. Every other ranking that played one of its
    /// rankings only counts that ranking's adjusted score otherwise, so only that round of it is
    /// replaced, unless it was a forfeit, whose dummy that caps, or is less the partners, where
    /// everyone of the match is calculated anew.
    pub(crate) fn changes<M: OfTally>(
        &mut self,
        data: &DivisionData,
        old_metrics: &OldMetrics,
        counted: Counted<'_>,
        counting: UnplayedRounds,
        value: impl Fn(Opponent) -> Score,
    ) -> Vec<(RankingId, M)> {
        let changed: Vec<RankingId> = match counted {
            Counted::Match(r#match) => r#match.rankings().copied().collect(),
            Counted::Bye(bye) => vec![bye.ranking()],
        };
        let round = counted.round();
        let new_last = round > self.rounds;
        self.rounds = self.rounds.max(round);
        let rounds = Rounds::new(data, self.points, self.rounds, counting);
        let mut anew = changed.clone();
        if new_last {
            let with_byes: Vec<_> = rounds
                .with_byes()
                .filter(|ranking| !anew.contains(ranking))
                .collect();
            anew.extend(with_byes);
        }
        let added = |opponent: Opponent| opponent.added(value(opponent));
        // the rounds against the rankings counted, replaced in the tallies of their opponents
        let mut replaced: Map<RankingId, Tally> = Map::default();
        for ranking in &changed {
            let points = old_metrics
                .of::<Points>()
                .find(|(of, _)| of == ranking)
                .map(|(_, points)| points.total());
            let before = rounds.adjusted_before(*ranking, points, counted);
            let after = rounds.adjusted(*ranking);
            if before == after {
                continue;
            }
            for match_id in data.rankings()[ranking].played_matches() {
                let r#match = &data.matches()[match_id];
                let (Some(team), Some(result)) = (r#match.team_of(ranking), r#match.result())
                else {
                    continue;
                };
                if counted.is(r#match) {
                    continue;
                }
                if rounds.is_less_partners(r#match) {
                    for other in r#match.rankings() {
                        if !anew.contains(other) {
                            anew.push(*other);
                        }
                    }
                    continue;
                }
                for opponent in r#match.rankings_of(team.opponent()) {
                    if anew.contains(opponent) {
                        continue;
                    }
                    if !r#match.was_played() {
                        anew.push(*opponent);
                        continue;
                    }
                    let result = result.for_team(team.opponent());
                    let tally = replaced.entry(*opponent).or_insert_with(|| {
                        data.rankings()[opponent]
                            .metric::<M>()
                            .expect("the phase calculates the metric")
                            .tally()
                            .clone()
                    });
                    let was = Opponent::Played {
                        score: before,
                        result,
                    };
                    let is = Opponent::Played {
                        score: after,
                        result,
                    };
                    if !tally.replace(added(was), added(is)) {
                        debug_assert!(false, "a round against a ranking counted is in the tally");
                        anew.push(*opponent);
                    }
                }
            }
        }
        // a round replaced changes what it added, so only those calculated anew may not change
        let mut changes: Vec<(RankingId, M)> = anew
            .iter()
            .filter_map(|ranking| {
                let tally = Tally::of(rounds.of(*ranking).into_iter().map(added).collect());
                let metric = M::from(tally);
                (data.rankings()[ranking].metric::<M>() != Some(&metric))
                    .then_some((*ranking, metric))
            })
            .collect();
        changes.extend(
            replaced
                .into_iter()
                .filter(|(ranking, _)| !anew.contains(ranking))
                .map(|(ranking, tally)| (ranking, M::from(tally))),
        );
        changes
    }
}

/// A result or a bye a calculator counts.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Counted<'a> {
    Match(&'a Match),
    Bye(&'a Bye),
}

impl Counted<'_> {
    fn round(self) -> u32 {
        match self {
            Counted::Match(r#match) => r#match.round().get(),
            Counted::Bye(bye) => bye.round().get(),
        }
    }

    fn is(self, r#match: &Match) -> bool {
        matches!(self, Counted::Match(counted) if counted.id() == r#match.id())
    }
}

/// A metric of the rounds of a ranking against its opponents, held as a [`Tally`].
pub(crate) trait OfTally: TypeMapValue + Clone + PartialEq + From<Tally> {
    fn tally(&self) -> &Tally;
}

/// What each round of a ranking added to a tie-break based on the opponents' scores, in an order
/// that does not depend on the order the rounds were counted in, and their sum.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tally {
    total: Score,
    /// None where a phase saved before FIDE's rules were followed counts.
    #[serde(default)]
    added: Vec<Added>,
}

impl Tally {
    /// The tally of the rounds that added `added`.
    pub(crate) fn of(mut added: Vec<Added>) -> Self {
        added.sort_unstable();
        Self {
            total: added.iter().map(|added| added.value).sum(),
            added,
        }
    }

    /// A tally of the sum `total` alone, as a phase saved before FIDE's rules were followed counts.
    pub(crate) fn of_total(total: Score) -> Self {
        Self {
            total,
            added: Vec::new(),
        }
    }

    pub(crate) fn total(&self) -> Score {
        self.total
    }

    pub(crate) fn total_ref(&self) -> &Score {
        &self.total
    }

    /// The sum leaving out rounds, see [`cut`].
    pub(crate) fn cut(&self, lowest: u32, highest: u32) -> Score {
        if lowest == 0 && highest == 0 {
            self.total
        } else {
            cut(&self.added, lowest, highest)
        }
    }

    /// Replaces a round that added `old` by one that added `new`, summing anew as [`Self::of`]
    /// does, or returns `false` if no round added `old`.
    fn replace(&mut self, old: Added, new: Added) -> bool {
        let Ok(at) = self.added.binary_search(&old) else {
            return false;
        };
        self.added.remove(at);
        let to = self.added.binary_search(&new).unwrap_or_else(|to| to);
        self.added.insert(to, new);
        self.total = self.added.iter().map(|added| added.value).sum();
        true
    }
}

/// What a round of a ranking counts as in a tie-break based on the opponents' scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opponent {
    /// A match played against an opponent of the [adjusted score](Rounds::adjusted) `score`, of
    /// the result `result` for the ranking; of several rankings a side, the scores of all opponents
    /// less those of the partners.
    Played { score: Score, result: ResultOfTeam },
    /// A round not played, as if played against a dummy of the score `score` with the result
    /// `result`, the one the points the ranking got for it correspond to (Article 16.4): a match
    /// decided by a forfeit, or a bye; `voluntary` if the ranking was not available to play
    /// (Article 16.1.2): a bye it asked for or a forfeit it lost.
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

/// The sum of the values of `added`, leaving out the `lowest` least significant first, then the
/// `highest` most significant: those against the opponent of the fewest (most) points, of several
/// the lowest (highest) value. Where the ranking has rounds it was not available to play, each cut
/// of the least significant leaves out the round of them that added the least instead, unless it
/// added less (Article 16.5).
fn cut(added: &[Added], lowest: u32, highest: u32) -> Score {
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
    /// The points of a draw times the number of rounds, which a dummy's score of a bye does not
    /// exceed (Article 16.4.2), if the points are known.
    most_for_a_bye: Option<Score>,
    points: Option<PointsCalculator>,
    counting: UnplayedRounds,
}

impl<'a> Rounds<'a> {
    /// The rounds of the rankings of `data`, `rounds` of them so far, counted so far: its reported
    /// matches and reached byes. `points` scores the byes, if it is known; without it, a dummy of a
    /// bye has the ranking's own score and draws, and a bye asked for counts as it is.
    pub(crate) fn new(
        data: &'a DivisionData,
        points: Option<PointsCalculator>,
        rounds: u32,
        counting: UnplayedRounds,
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
            most_for_a_bye: points
                .map(|points| points.points_for_draw() * Score::new(f64::from(rounds))),
            points,
            counting,
        }
    }

    /// Whether `match` counts once for each of its rankings, less the partners there are.
    fn is_less_partners(&self, r#match: &Match) -> bool {
        self.counting == UnplayedRounds::FideLessPartners && r#match.rankings().count() > 2
    }

    /// The rankings that have a bye.
    pub(crate) fn with_byes(&self) -> impl Iterator<Item = RankingId> + '_ {
        self.byes.keys().copied()
    }

    /// The points of `ranking`.
    fn score(&self, ranking: RankingId) -> Score {
        self.data.rankings()[&ranking]
            .metric::<Points>()
            .expect("the phase calculates the points")
            .total()
    }

    /// The rounds `ranking` played or did not play, in order, but `without`.
    fn rounds_of(&self, ranking: RankingId, without: Option<Counted<'_>>) -> Vec<Round> {
        let data = self.data;
        let mut rounds: Vec<Round> = data.rankings()[&ranking]
            .played_matches()
            .iter()
            .filter_map(|match_id| {
                let r#match = &data.matches()[match_id];
                if without.is_some_and(|counted| counted.is(r#match)) {
                    return None;
                }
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
                    .filter(|&&(round, _)| {
                        !matches!(without, Some(Counted::Bye(bye))
                            if bye.ranking() == ranking && bye.round().get() == round)
                    })
                    .map(|&(round, kind)| Round::Bye { round, kind }),
            )
            .collect();
        rounds.sort_by_key(Round::round);
        rounds
    }

    /// The score of `ranking` as it counts for the tie-breaks of its opponents (Article 16.3): its
    /// points, but a bye it asked for that only rounds it was not available to play follow, or that
    /// is in the last round, as a draw.
    pub(crate) fn adjusted(&self, ranking: RankingId) -> Score {
        self.adjust(ranking, self.score(ranking), None)
    }

    /// The [adjusted score](Self::adjusted) `ranking` had before `counted` was counted: of its
    /// points then, `points` if they changed, and its rounds without it.
    fn adjusted_before(
        &self,
        ranking: RankingId,
        points: Option<Score>,
        counted: Counted<'_>,
    ) -> Score {
        let points = points.unwrap_or_else(|| self.score(ranking));
        self.adjust(ranking, points, Some(counted))
    }

    /// The adjusted score of `ranking` of the points `score` and its rounds but `without`.
    fn adjust(&self, ranking: RankingId, score: Score, without: Option<Counted<'_>>) -> Score {
        let mut adjusted = score;
        let asked_for_a_bye = self
            .byes
            .get(&ranking)
            .is_some_and(|byes| byes.iter().any(|(_, kind)| is_requested(*kind)));
        if let Some(points) = self.points
            && asked_for_a_bye
        {
            // whether a later round was one the ranking was available to play in
            let mut followed_by_play = false;
            for round in self.rounds_of(ranking, without).iter().rev() {
                if let Round::Bye { kind, .. } = *round
                    && is_requested(kind)
                    && !followed_by_play
                {
                    adjusted += points.points_for_draw() - points.points_for(kind);
                }
                followed_by_play |= !round.is_voluntarily_unplayed();
            }
        }
        adjusted
    }

    /// What every round `ranking` played or did not play counts as in its own tie-break.
    pub(crate) fn of(&self, ranking: RankingId) -> Vec<Opponent> {
        let data = self.data;
        let own = self.score(ranking);
        let mut counted = Vec::new();
        for match_id in data.rankings()[&ranking].played_matches() {
            let r#match = &data.matches()[match_id];
            let (Some(team), Some(result)) = (r#match.team_of(&ranking), r#match.result()) else {
                continue;
            };
            let result = result.for_team(team);
            let opponents = r#match
                .rankings_of(team.opponent())
                .iter()
                .map(|opponent| self.adjusted(*opponent));
            let mut count = |score: Score| {
                counted.push(if r#match.was_played() {
                    Opponent::Played { score, result }
                } else {
                    // a forfeit: a dummy of the ranking's own score, but not above that of the
                    // match as scheduled (Article 16.4.1)
                    Opponent::Dummy {
                        score: own.min(score),
                        result,
                        voluntary: result != ResultOfTeam::Win,
                    }
                });
            };
            if self.is_less_partners(r#match) {
                let partners: Score = r#match
                    .rankings_of(team)
                    .iter()
                    .filter(|&partner| *partner != ranking)
                    .map(|partner| self.adjusted(*partner))
                    .sum();
                count(opponents.sum::<Score>() - partners);
            } else {
                opponents.for_each(count);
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
