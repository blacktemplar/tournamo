//! The floor: what is played now in a part of the competition, and what to play next, see
//! [`Session::floor`].

use std::collections::HashSet;

use tournament_engine::PhaseId;

use super::{Session, upcoming::Open, views::next_after};
use crate::view::{Due, Entered, Floor, PlayingMatch, Scope, Turn, TypedEntry, UpcomingMatch};

impl Session {
    /// The matches without a result of the started phases in `scope`, and what those phases need
    /// of the operator, or else the matches a result typed in `entry` fits, see
    /// [`Self::read_entered`]: nothing typed, or only spaces, shows the floor. Of those upcoming
    /// only the first `shown`, since a large round robin has thousands.
    ///
    /// A match started ([`Self::start_match`]) is played until it has a result; any other without
    /// one is open, and upcoming. What comes first of those goes by their players, not their teams,
    /// as partners may change, each within the division:
    ///
    /// - The next round of a player is, of those they have an open match in, the one with the
    ///   fewest open matches in the division, of several the lowest; their next match is the first
    ///   scheduled in it.
    /// - The matches left of a player are their open ones, and a match for each round the division
    ///   has not scheduled yet, as far as it can tell (its
    ///   [`last_round`](tournament_engine::Division::last_round)).
    /// - A match is blocked if a player of it plays now.
    /// - It is out of turn for each player of it whose next match is another one.
    /// - It is ready if it is neither.
    ///
    /// The order is a suggestion: any match can be reported, and any not blocked started. Matches
    /// come by
    ///
    /// 1. urgency, the highest first: the most matches left of a player whose next match it is,
    ///    since a player plays one at a time, so that a division cannot finish before its busiest
    ///    player has played them all; 0 if it is the next of none;
    /// 2. those not blocked before those blocked;
    /// 3. for how many players it is out of turn, the fewest first;
    /// 4. the lowest round;
    /// 5. the longest rest, counted by the results reported since a player of it played (the one
    ///    who played last counts; never is longest);
    /// 6. the most matches left of any player of it;
    /// 7. the lowest number.
    ///
    /// Where a round is played at once ([`Self::set_round_at_once`]) they come by round, then by
    /// board, instead. The matches of a bracket whose sides are not known yet come after all of
    /// them: they are no matches yet, with nothing to start or report.
    pub fn floor(&self, scope: Scope, entry: &str, shown: usize) -> Floor {
        let divisions = self.divisions_in(scope);
        let playing = self.matches_playing(&divisions);
        let open = self.upcoming(&divisions);
        // any of them can be reported, also those not shown: the matches of a division are alike
        let mut seen = HashSet::new();
        let alike = open.iter().filter(|open| seen.insert(open.division_key()));
        let rows: Vec<_> = alike.map(|open| open.row(self)).collect();
        let mut rows = playing.iter().chain(&rows);
        let draws = rows.clone().any(|row| row.draws);
        let scores = rows.any(|row| row.details);
        let started_at = self.started_at();
        let playing = self
            .listed(playing)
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
            (Some(entry), self.listed(found))
        };
        let running: HashSet<PhaseId> = self
            .competition()
            .phases()
            .values()
            .filter(|phase| phase.is_started() && !phase.is_finished())
            .map(|phase| phase.id())
            .collect();
        let mut to_come: Vec<_> = divisions
            .iter()
            .flat_map(|&(phase, index, division)| self.matches_to_come(phase, index, division))
            .collect();
        let to_come_count = to_come.len();
        to_come.sort_by_key(|to_come| to_come.number);
        to_come.truncate(shown.saturating_sub(open.len()));
        Floor {
            due: self.due(scope),
            playing,
            free: self.free_places(),
            upcoming: self.upcoming_rows(&open, shown),
            open_count: open.len(),
            ready_count: open.iter().filter(|open| open.is_ready()).count(),
            to_come,
            to_come_count,
            entry,
            found,
            draws,
            scores,
            several_phases: scope == Scope::Competition && running.len() > 1,
        }
    }

    /// The first `shown` of the open matches `open` as rows.
    fn upcoming_rows(&self, open: &[Open], shown: usize) -> Vec<UpcomingMatch> {
        // the matches left lead only where some have more than others, and not at all by board
        let by_board = self.plays_round_at_once();
        let fewest = open
            .iter()
            .filter(|open| open.is_ready())
            .map(Open::most_left)
            .min();
        let shown = &open[..open.len().min(shown)];
        let ready: Vec<_> = shown
            .iter()
            .filter(|open| open.is_ready())
            .map(Open::id)
            .collect();
        let rows: Vec<_> = shown.iter().map(|open| open.row(self)).collect();
        let mut boards = self.boards(&rows);
        shown
            .iter()
            .zip(rows)
            .map(|(open, row)| {
                let turn = if !open.blocked_by.is_empty() {
                    let by = open.blocked_by.iter();
                    Turn::Blocked(
                        by.map(|(player, number)| (self.entrant_row(player), *number))
                            .collect(),
                    )
                } else if open.out_of_turn.is_empty() {
                    Turn::Ready {
                        left: (!by_board && Some(open.most_left()) > fewest)
                            .then(|| open.matches_left(&row)),
                        next_ready: next_after(&ready, row.id),
                    }
                } else {
                    let mut after: Vec<_> =
                        open.out_of_turn.iter().map(|&(_, number)| number).collect();
                    after.sort_unstable();
                    after.dedup();
                    Turn::OutOfTurn { after }
                };
                UpcomingMatch {
                    board: boards.remove(&row.number),
                    row,
                    turn,
                }
            })
            .collect()
    }

    /// How many matches of the competition are ready, see [`Self::floor`].
    pub fn ready_count(&self) -> usize {
        self.open_matches(&self.divisions_in(Scope::Competition))
            .iter()
            .filter(|open| open.is_ready())
            .count()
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
}
