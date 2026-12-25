//! The floor: what can be played now in a part of the competition, the most urgent first, see
//! [`Session::floor`].

use std::{
    cmp::{Ordering, Reverse},
    collections::{HashMap, HashSet},
    num::NonZeroU32,
};

use tournament_engine::{CompetitionTransition, Division, EntrantId, Match, PhaseId};

use super::{
    Session,
    places::Occupied,
    views::{self, listed},
};
use crate::view::{
    Due, Entered, EntrantRow, Floor, MatchRow, MatchesLeft, PlayingMatch, ReadyMatch, Scope,
    TypedEntry, WaitingMatch,
};

impl Session {
    /// The matches without a result of the started phases in `scope`, and what those phases need
    /// of the operator, or else the matches a result typed in `entry` fits, see
    /// [`Self::read_entered`]: nothing typed, or only spaces, shows the floor.
    ///
    /// A match started ([`Self::start_match`]) is played until it has a result. Any other is ready
    /// if it is the next of each of its entrants in its division, as [`Self::playable`] has it, and
    /// none of them is playing, else waiting; the order is a suggestion, waiting
    /// matches can be reported too. The ready matches are in the order of urgency:
    ///
    /// 1. the most matches a side of it has left to play in its division (a side plays one match
    ///    at a time, so that its division cannot finish before its busiest side has played them
    ///    all);
    /// 2. then those whose sides rested longest, counted by the results reported since an entrant
    ///    of it played (the side that played last counts; never is longest);
    /// 3. then by round and by number, the order its division plays them in.
    pub fn floor(&self, scope: Scope, entry: &str) -> Floor {
        let divisions = self.divisions_in(scope);
        let playing = self.matches_playing(&divisions);
        let (ready, waiting) = self.open_by_urgency(&divisions);
        // any of them can be reported, also those waiting
        let rows = playing
            .iter()
            .chain(ready.iter().map(|(row, _)| row))
            .chain(waiting.iter().map(|waiting| &waiting.row));
        let draws = rows.clone().any(|row| row.draws);
        let scores = rows.clone().any(|row| row.details);
        // the matches left lead only where some have more than others
        let fewest = ready.iter().map(|(_, left)| left.matches).min();
        let listed_ready = listed(ready.iter().map(|(row, _)| row.clone()).collect());
        let ready = listed_ready
            .into_iter()
            .zip(ready)
            .map(|(listed, (_, left))| ReadyMatch {
                listed,
                left: (Some(left.matches) > fewest).then_some(left),
            })
            .collect();
        let started_at = self.started_at();
        let playing = listed(playing)
            .into_iter()
            .map(|listed| PlayingMatch {
                since: started_at
                    .get(&(listed.row.phase, listed.row.id))
                    .copied()
                    .flatten(),
                listed,
            })
            .collect();
        let entry = entry.trim();
        let (entry, found) = if entry.is_empty() {
            (None, Vec::new())
        } else {
            let Entered {
                found,
                report,
                warnings,
            } = self.read_entered(scope, entry);
            let entry = TypedEntry {
                text: entry.to_owned(),
                report,
                warnings,
            };
            (Some(entry), listed(found))
        };
        let running: HashSet<PhaseId> = self
            .competition()
            .phases()
            .values()
            .filter(|phase| phase.is_started() && !phase.is_finished())
            .map(|phase| phase.id())
            .collect();
        Floor {
            due: self.due(scope),
            playing,
            free: self.free_places(),
            ready,
            waiting,
            entry,
            found,
            draws,
            scores,
            several_phases: scope == Scope::Competition && running.len() > 1,
        }
    }

    /// The matches without a result of `divisions` not started: those ready, in the order of
    /// urgency, with the most matches a side of each has left, and those waiting, by number, see
    /// [`Self::floor`].
    pub(super) fn open_by_urgency(
        &self,
        divisions: &[(PhaseId, usize, &Division)],
    ) -> (Vec<(MatchRow, MatchesLeft)>, Vec<WaitingMatch>) {
        let occupied = self.occupied();
        let mut ready = Vec::new();
        let mut waiting = Vec::new();
        for &(phase, index, division) in divisions {
            let (division_ready, division_waiting) =
                self.open_in(phase, index, division, &occupied);
            ready.extend(division_ready);
            waiting.extend(division_waiting);
        }
        let rested = self.rested();
        let rest_of = |row: &MatchRow| {
            row.a
                .iter()
                .chain(&row.b)
                .map(|entrant| rested.get(&entrant.id).copied().unwrap_or(usize::MAX))
                .min()
                .unwrap_or(usize::MAX)
        };
        ready.sort_by_cached_key(|(row, left)| {
            (
                Reverse(left.matches),
                Reverse(rest_of(row)),
                row.round,
                row.number,
            )
        });
        waiting.sort_by_key(|waiting: &WaitingMatch| waiting.row.number);
        (ready, waiting)
    }

    /// How many matches of the competition are ready, see [`Self::floor`].
    pub fn ready_count(&self) -> usize {
        let playing = self.occupied().entrants;
        self.divisions_in(Scope::Competition)
            .into_iter()
            .map(|(_, _, division)| {
                let next = next_matches(division);
                division
                    .data()
                    .matches()
                    .values()
                    .filter(|r#match| {
                        is_next(division, &next, r#match)
                            && !entrants(division, r#match).any(|id| playing.contains_key(&id))
                    })
                    .count()
            })
            .sum()
    }

    /// What the phases in `scope` need of the operator before their matches go on: the rounds to
    /// pair, and the phases that can start where `scope` is the competition or a phase, in the
    /// order of the phases.
    pub fn due(&self, scope: Scope) -> Vec<Due> {
        let competition = self.competition();
        competition
            .phases()
            .values()
            .filter(|phase| scope.has_phase(phase.id()))
            .flat_map(|phase| {
                let start = (competition.is_started()
                    && matches!(scope, Scope::Competition | Scope::Phase(_))
                    && self.can_start(phase))
                .then(|| Due::Start(phase.id()));
                let pair = self
                    .rounds_to_pair(phase.id())
                    .into_iter()
                    .filter(|to_pair| scope.has_division(to_pair.division))
                    .map(Due::Pair);
                start.into_iter().chain(pair)
            })
            .collect()
    }

    /// The matches without a result of `division`, the division `index` of the phase `phase`, but
    /// for those played now, which `occupied` says: those ready, with the most matches a side of
    /// each has left, and those waiting, see [`Self::floor`].
    fn open_in(
        &self,
        phase: PhaseId,
        index: usize,
        division: &Division,
        occupied: &Occupied,
    ) -> (Vec<(MatchRow, MatchesLeft)>, Vec<WaitingMatch>) {
        let data = division.data();
        let open: Vec<&Match> = data
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished())
            .collect();
        let next = next_matches(division);
        let mut left: HashMap<EntrantId, usize> = HashMap::new();
        for r#match in &open {
            for entrant in entrants(division, r#match) {
                *left.entry(entrant).or_default() += 1;
            }
        }
        let mut ready = Vec::new();
        let mut waiting = Vec::new();
        for r#match in open {
            let number = views::number(r#match);
            if occupied.matches.contains(&number) {
                continue;
            }
            let row = self.match_row(phase, index, division, r#match);
            let mut after: Vec<usize> = entrants(division, r#match)
                .flat_map(|entrant| {
                    let next = next.get(&entrant).map(|(_, number)| *number);
                    let playing = occupied.entrants.get(&entrant).copied();
                    next.into_iter().chain(playing)
                })
                .filter(|other| *other != number)
                .collect();
            if after.is_empty() {
                let left_of = |team: &[EntrantRow]| {
                    team.iter()
                        .map(|entrant| left.get(&entrant.id).copied().unwrap_or(0))
                        .max()
                        .unwrap_or(0)
                };
                let (a, b) = (left_of(&row.a), left_of(&row.b));
                let most = MatchesLeft {
                    team: match a.cmp(&b) {
                        Ordering::Equal => None,
                        Ordering::Greater => Some(row.a.clone()),
                        Ordering::Less => Some(row.b.clone()),
                    },
                    matches: a.max(b),
                };
                ready.push((row, most));
            } else {
                after.sort_unstable();
                after.dedup();
                waiting.push(WaitingMatch { row, after });
            }
        }
        (ready, waiting)
    }

    /// For each entrant who played a match whose result is in effect, how many results were
    /// reported after their latest: 0 for those of the latest.
    fn rested(&self) -> HashMap<EntrantId, usize> {
        let mut rested = HashMap::new();
        let reported = self
            .machine
            .rev_in_effect_applied()
            .filter_map(|(_, transition)| match transition {
                CompetitionTransition::ReportMatchResult(report) => {
                    Some((report.phase_id(), report.match_id()))
                }
                _ => None,
            });
        for (since, (phase, id)) in reported.enumerate() {
            let Some((_, division, r#match)) = self.match_of(phase, id) else {
                continue;
            };
            for entrant in entrants(division, r#match) {
                rested.entry(entrant).or_insert(since);
            }
        }
        rested
    }
}

/// The entrants of `r#match`, a match of `division`.
pub(super) fn entrants<'a>(
    division: &'a Division,
    r#match: &'a Match,
) -> impl Iterator<Item = EntrantId> + 'a {
    let rankings = division.data().rankings();
    r#match
        .team_a()
        .iter()
        .chain(r#match.team_b())
        .flat_map(move |ranking| rankings[ranking].entrants().iter().copied())
}

/// Whether `r#match`, a match of `division`, has no result and is the next match of each of its
/// entrants, as `next` (see [`next_matches`]) has them: it can be played now.
pub(super) fn is_next(division: &Division, next: &Next, r#match: &Match) -> bool {
    !r#match.is_finished()
        && entrants(division, r#match).all(|entrant| {
            next.get(&entrant).map(|(_, number)| *number) == Some(views::number(r#match))
        })
}

/// The round and number of the match each entrant plays next, see [`next_matches`].
pub(super) type Next = HashMap<EntrantId, (NonZeroU32, usize)>;

/// The match each entrant of `division` with a match without a result plays next: of the earliest
/// round they still have to play in, the first scheduled, so that a catch-up waits for the match
/// of its round.
pub(super) fn next_matches(division: &Division) -> Next {
    let mut next = HashMap::new();
    for r#match in division
        .data()
        .matches()
        .values()
        .filter(|r#match| !r#match.is_finished())
    {
        let mine = (r#match.round(), views::number(r#match));
        for entrant in entrants(division, r#match) {
            next.entry(entrant)
                .and_modify(|next: &mut (NonZeroU32, usize)| {
                    if mine.0 < next.0 {
                        *next = mine;
                    }
                })
                .or_insert(mine);
        }
    }
    next
}
