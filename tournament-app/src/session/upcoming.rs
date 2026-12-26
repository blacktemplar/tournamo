//! What to play next: the open matches in the order of play, see [`Session::floor`].

use std::{
    cmp::{Ordering, Reverse},
    collections::{HashMap, hash_map::Entry},
    num::NonZeroU32,
};

use tournament_engine::{
    CompetitionTransition, Division, EntrantId, Match, MatchId, PhaseId, RankingId, Sides,
};

use super::{Session, places::Occupied, views::number};
use crate::view::{MatchRow, MatchesLeft};

/// An open match, one without a result that is not started, with what the order of play goes by.
/// Players rather than teams count, since partners may change, each within the division.
pub(super) struct Open<'a> {
    phase: PhaseId,
    index: usize,
    division: &'a Division,
    r#match: &'a Match,
    /// Each player of it whose next match is another one, with the number of that.
    pub out_of_turn: Vec<(EntrantId, usize)>,
    /// Each player of it who plays now, with the number of the match they play.
    pub blocked_by: Vec<(EntrantId, usize)>,
    /// The most matches left of its players whose next match it is.
    urgency: usize,
    /// The most matches left of the players of each side.
    left: Sides<usize>,
    /// Whether rounds not scheduled yet are among those left, which not everyone may play.
    at_most: bool,
}

impl Open<'_> {
    /// Whether it is the next match of each of its players, and none of them plays now.
    pub fn is_ready(&self) -> bool {
        self.out_of_turn.is_empty() && self.blocked_by.is_empty()
    }

    pub fn id(&self) -> MatchId {
        self.r#match.id()
    }

    /// The phase it is of and the index of its division.
    pub fn division_key(&self) -> (PhaseId, usize) {
        (self.phase, self.index)
    }

    pub fn number(&self) -> usize {
        number(self.r#match)
    }

    pub fn row(&self, session: &Session) -> MatchRow {
        session.match_row(self.phase, self.index, self.division, self.r#match)
    }

    /// The most matches any of its players has left.
    pub fn most_left(&self) -> usize {
        self.left.a.max(self.left.b)
    }

    /// The matches left of its side with the most; `row` is its row.
    pub fn matches_left(&self, row: &MatchRow) -> MatchesLeft {
        MatchesLeft {
            team: match self.left.a.cmp(&self.left.b) {
                Ordering::Equal => None,
                Ordering::Greater => Some(row.a.clone()),
                Ordering::Less => Some(row.b.clone()),
            },
            matches: self.most_left(),
            at_most: self.at_most,
        }
    }
}

impl Session {
    /// The open matches of `divisions` in the order of play, see [`Self::floor`].
    pub(super) fn upcoming<'a>(
        &self,
        divisions: &[(PhaseId, usize, &'a Division)],
    ) -> Vec<Open<'a>> {
        let mut open = self.open_matches(divisions);
        if self.plays_round_at_once() {
            let boards = self.board_indices(divisions.iter().map(|&(phase, ..)| phase));
            open.sort_by_cached_key(|open| (open.r#match.round(), boards[&open.number()]));
            return open;
        }
        let rested = self.rested();
        let rest_of = |open: &Open| {
            entrants(open.division, open.r#match)
                .map(|player| rested.get(&player).copied().unwrap_or(usize::MAX))
                .min()
        };
        // urgent before blocked on purpose: an important match that cannot start yet is to be seen,
        // to prepare it and to call its players
        open.sort_by_cached_key(|open| {
            (
                Reverse(open.urgency),
                !open.blocked_by.is_empty(),
                open.out_of_turn.len(),
                open.r#match.round(),
                Reverse(rest_of(open)),
                Reverse(open.most_left()),
                open.number(),
            )
        });
        open
    }

    /// The open matches of `divisions`, in the order they were scheduled.
    pub(super) fn open_matches<'a>(
        &self,
        divisions: &[(PhaseId, usize, &'a Division)],
    ) -> Vec<Open<'a>> {
        let occupied = self.occupied();
        divisions
            .iter()
            .flat_map(|&(phase, index, division)| open_in(phase, index, division, &occupied))
            .collect()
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

/// The open matches of `division`, the division `index` of the phase `phase`, while those of
/// `occupied` play.
fn open_in<'a>(
    phase: PhaseId,
    index: usize,
    division: &'a Division,
    occupied: &Occupied,
) -> Vec<Open<'a>> {
    let matches = division.data().matches();
    let open: Vec<&Match> = matches
        .values()
        .filter(|r#match| !r#match.is_finished() && !occupied.matches.contains(&number(r#match)))
        .collect();
    let next = next_matches(division, &open);
    // a Swiss or a knockout schedules only what comes next: beside a round robin, whose matches are
    // all there, its own would always come last, though its next round waits for them
    let scheduled = matches.values().map(Match::round).max();
    let to_schedule = division
        .last_round()
        .zip(scheduled)
        .map_or(0, |(last, scheduled)| {
            last.get().saturating_sub(scheduled.get())
        });
    let to_schedule = usize::try_from(to_schedule).expect("a number of rounds fits a usize");
    let mut left: HashMap<EntrantId, usize> = HashMap::new();
    for r#match in &open {
        for player in entrants(division, r#match) {
            *left.entry(player).or_insert(to_schedule) += 1;
        }
    }
    let rankings = division.data().rankings();
    let left_of = |team: &[RankingId]| {
        team.iter()
            .flat_map(|ranking| rankings[ranking].entrants())
            .map(|player| left[player])
            .max()
            .unwrap_or(0)
    };
    open.into_iter()
        .map(|r#match| {
            let mine = number(r#match);
            let players = || entrants(division, r#match);
            Open {
                phase,
                index,
                division,
                r#match,
                out_of_turn: players()
                    .map(|player| (player, next[&player]))
                    .filter(|(_, next)| *next != mine)
                    .collect(),
                blocked_by: players()
                    .filter_map(|player| Some((player, *occupied.entrants.get(&player)?)))
                    .collect(),
                urgency: players()
                    .filter(|player| next[player] == mine)
                    .map(|player| left[&player])
                    .max()
                    .unwrap_or(0),
                left: Sides::new(left_of(r#match.team_a()), left_of(r#match.team_b())),
                at_most: to_schedule > 0,
            }
        })
        .collect()
}

/// The players of `r#match`, a match of `division`.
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

/// The number of the match each player of the open matches `open` of `division` plays next: of the
/// rounds they have one in, the first scheduled of the one with the fewest open matches, so that a
/// round begun is finished before another, of several the lowest, so that a catch-up waits for the
/// match of its round.
fn next_matches(division: &Division, open: &[&Match]) -> HashMap<EntrantId, usize> {
    let mut open_in_round: HashMap<NonZeroU32, usize> = HashMap::new();
    for r#match in open {
        *open_in_round.entry(r#match.round()).or_default() += 1;
    }
    let mut next: HashMap<EntrantId, ((usize, NonZeroU32), usize)> = HashMap::new();
    for r#match in open {
        let round = r#match.round();
        let mine = ((open_in_round[&round], round), number(r#match));
        for player in entrants(division, r#match) {
            match next.entry(player) {
                Entry::Vacant(entry) => _ = entry.insert(mine),
                Entry::Occupied(mut entry) if mine.0 < entry.get().0 => _ = entry.insert(mine),
                Entry::Occupied(_) => {}
            }
        }
    }
    next.into_iter()
        .map(|(player, (_, number))| (player, number))
        .collect()
}
