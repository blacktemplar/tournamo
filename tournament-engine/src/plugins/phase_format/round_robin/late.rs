//! Fitting a ranking that joins a round robin late into its rounds, see
//! [`RoundRobin`](super::RoundRobin).
//!
//! The rounds up to the last one with a result (not a forfeit of an absence), or up to the first
//! one with an open match (not a catch-up) if that is later, are under way, the later ones
//! planned. The ranking joining (the newcomer) plays everyone once, and every ranking keeps one
//! match or bye in a round, but for catch-ups: a match in a round under way next to the one the
//! opponent has there. Catch-ups are what the operator finds hard to fit in, so they are kept few,
//! at the price of more byes later; then the rounds are as many as the new number of rankings
//! needs, as few as can be.
//!
//! Joining an odd number of rankings (each round has a bye), the newcomer plays the ranking with
//! the bye in each round where it can, and catch-ups for the rest: one matching of rounds to
//! opponents, the byes filled first, which leaves the byes of the rounds under way that the
//! matching need not fill for later newcomers. Joining an even number, two rounds are added (the
//! new number is odd), and in each planned round the newcomer can play only a ranking with a bye
//! there or one whose match there moves to a new round (a split: X-Y becomes newcomer-X, Y has a
//! bye, X-Y is played in a new round). So:
//!
//! 1. the byes are filled by a matching of rounds to the rankings with byes, the rounds under way
//!    first, so that fewer catch-ups are needed;
//! 2. every planned round left is split, the matches moved fitting into the new rounds (each
//!    ranking in at most one of them per new round, an edge colouring), the rankings left with a
//!    bye by a split all different where that can be, so that later newcomers find byes to fill;
//! 3. the newcomer plays in the new rounds whom the new rounds leave free;
//! 4. catch-ups in the rounds under way for everyone else: each in a round where the newcomer has
//!    nothing else and the opponent at most one match and no other catch-up.
//!
//! Where a step finds nothing, there is one more round and everything starts over; once there are
//! more rounds than needed, the newcomer may sit out a planned round instead of splitting it, and
//! with enough rounds a plan always exists. The searches count their steps, not time, so that the
//! plan is the same on every replay.

use std::{cmp::Reverse, num::NonZeroU32};

use vec1::vec1;

use crate::{
    Absence, Bye, DivisionData, MatchId, NewMatch, RankingId,
    map::Map,
    plugins::phase_format::{Replan, Schedule, round_robin::sides::Sides},
};

/// How many steps one search for splits takes before it gives up.
pub(super) const SEARCH_STEPS: usize = 20_000;

/// The changes fitting the ranking `late`, which has just joined the division of `data`, into its
/// rounds, as the module explains.
pub(super) fn take(data: &DivisionData, late: RankingId) -> Replan {
    let board = Board::new(data, late);
    let plan = board.plan();
    board.replan(data, &plan, Counted::EveryRound)
}

/// The matches kept that count when a match added gets its sides, next to those added before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Counted {
    /// Those of every round, which balances the sides best.
    EveryRound,
    /// Those up to the round of the match, so that later rounds do not change its sides.
    RoundsSoFar,
}

/// A match of a plan: its sides by index of their rankings, whether it is a catch-up, and the
/// match it is, if it is scheduled already, with whether that is open.
#[derive(Debug, Clone, Copy)]
pub(super) struct Planned {
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) catch_up: bool,
    pub(super) scheduled: Option<(MatchId, bool)>,
}

impl Planned {
    /// A match to schedule of `a` against `b`.
    pub(super) fn new(a: usize, b: usize, catch_up: bool) -> Self {
        Self {
            a,
            b,
            catch_up,
            scheduled: None,
        }
    }

    /// Whether `ranking` plays it.
    fn has(&self, ranking: usize) -> bool {
        self.a == ranking || self.b == ranking
    }

    /// Whether it may move to another round: neither finished nor a catch-up.
    fn movable(&self) -> bool {
        !self.catch_up && self.scheduled.is_none_or(|(_, open)| open)
    }
}

/// The rounds of a plan, each its matches.
pub(super) type Rounds = Vec<Vec<Planned>>;

/// The division as the plan sees it: the rankings by index, the newcomer last, and the rounds.
pub(super) struct Board {
    rankings: Vec<RankingId>,
    /// How many rankings there were before the newcomer, which is the newcomer's index.
    pub(super) n: usize,
    pub(super) rounds: Rounds,
    /// For each round and ranking, how many matches it has there.
    pub(super) busy: Vec<Vec<u8>>,
    /// For each round and ranking, whether it has a catch-up there.
    caught: Vec<Vec<bool>>,
    /// For each round and ranking, whether it joined late and missed the round, whose bye is not
    /// filled; that of an absence is, with a match lost by forfeit, rather than adding a round.
    pub(super) blocked: Vec<Vec<bool>>,
    /// How many rounds are under way: up to the last one with a result, or the first one with an
    /// open match if that is later.
    pub(super) fixed: usize,
}

/// What the newcomer does in a planned round left after the byes are filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// Plays the first, whose match against the second moves to a new round.
    Split(usize, usize),
    /// Has a bye.
    Out,
}

/// The plan of a newcomer in the rounds of the division and the new ones.
pub(super) struct Plan {
    /// The rounds, those added after the ones there were.
    pub(super) rounds: Rounds,
    /// The rounds in which the newcomer has nothing, not even a bye: it misses them.
    pub(super) missed: Vec<usize>,
}

impl Plan {
    /// The plan of `rounds`, the newcomer in every one of them.
    fn of(rounds: Rounds) -> Self {
        Self {
            rounds,
            missed: Vec::new(),
        }
    }
}

impl Board {
    pub(super) fn new(data: &DivisionData, late: RankingId) -> Self {
        let rankings: Vec<RankingId> = data
            .rankings()
            .keys()
            .copied()
            .filter(|ranking| *ranking != late)
            .chain([late])
            .collect();
        let index: Map<RankingId, usize> = rankings.iter().copied().zip(0..).collect();
        let count = data
            .matches()
            .values()
            .map(|r#match| r#match.round().get())
            .chain(data.byes().values().map(|bye| bye.round().get()))
            .max()
            .unwrap_or(0) as usize;
        let mut rounds = vec![Vec::new(); count];
        for r#match in data.matches().values() {
            rounds[r#match.round().get() as usize - 1].push(Planned {
                a: index[r#match.team_a().first()],
                b: index[r#match.team_b().first()],
                catch_up: r#match.is_catch_up(),
                scheduled: Some((r#match.id(), !r#match.is_finished())),
            });
        }
        let mut blocked = vec![vec![false; rankings.len()]; count];
        for bye in data.byes().values() {
            let missed = |absence: &Absence| {
                absence.ranking() == bye.ranking() && absence.covers(bye.round())
            };
            if data.missed().iter().any(missed) {
                blocked[bye.round().get() as usize - 1][index[&bye.ranking()]] = true;
            }
        }
        // a catch-up left open keeps no round under way, a forfeit of an absence no round played
        let first_open = data
            .matches()
            .values()
            .filter(|r#match| !r#match.is_finished() && !r#match.is_catch_up())
            .map(|r#match| r#match.round().get() as usize)
            .min()
            .unwrap_or(count);
        let last_played = data
            .matches()
            .values()
            .filter(|r#match| r#match.is_finished() && !data.is_decided_by_absence(r#match))
            .map(|r#match| r#match.round().get() as usize)
            .max()
            .unwrap_or(0);
        let fixed = first_open.max(last_played);
        let mut board = Self {
            n: rankings.len() - 1,
            rankings,
            rounds,
            busy: Vec::new(),
            caught: Vec::new(),
            blocked,
            fixed,
        };
        board.count();
        board
    }

    /// Counts the matches and catch-ups of every ranking in every round.
    fn count(&mut self) {
        let size = self.rankings.len();
        self.busy = vec![vec![0; size]; self.rounds.len()];
        self.caught = vec![vec![false; size]; self.rounds.len()];
        for (round, matches) in self.rounds.iter().enumerate() {
            for planned in matches {
                for ranking in [planned.a, planned.b] {
                    self.busy[round][ranking] += 1;
                    self.caught[round][ranking] |= planned.catch_up;
                }
            }
        }
    }

    /// The rankings, but the newcomer, with a bye in `round` that may be filled: without a match
    /// there, and not missed by a late entrant.
    pub(super) fn bye_holders(&self, round: usize) -> Vec<usize> {
        (0..self.n)
            .filter(|ranking| self.busy[round][*ranking] == 0 && !self.blocked[round][*ranking])
            .collect()
    }

    /// Whether the newcomer may play `ranking` in `round` as a catch-up (or, where it has a bye
    /// there, instead of it): a round under way, in which it has at most one match and no
    /// catch-up.
    fn catchable(&self, round: usize, ranking: usize) -> bool {
        round < self.fixed
            && self.busy[round][ranking] <= 1
            && !self.caught[round][ranking]
            && !self.blocked[round][ranking]
    }

    /// The plan with the fewest rounds the module's procedure finds.
    fn plan(&self) -> Plan {
        let total = self.n + 1;
        let needed = if total % 2 == 1 { total } else { total - 1 };
        let missing = needed.saturating_sub(self.rounds.len());
        for extra in 0..=self.n {
            let new = missing + extra;
            let plan = if new == 0 {
                self.assign()
            } else {
                self.split(new, extra > 0)
            };
            if let Some(plan) = plan {
                return plan;
            }
        }
        self.last_resort()
    }

    /// The plan without new rounds: every opponent playing the newcomer in a round where it has a
    /// bye or, in a round under way, in a catch-up, at most one per round. The byes are filled
    /// first, by a matching of the rounds in order to the rankings with a bye there, then the
    /// rounds left take catch-ups, the matching growing by augmenting paths.
    fn assign(&self) -> Option<Plan> {
        let rounds = self.rounds.len();
        if self.n > rounds {
            return None;
        }
        let order: Vec<usize> = (0..rounds).collect();
        let byes = |round: usize| self.bye_holders(round);
        let mut matched = vec![None; self.n];
        grow(&order, byes, &mut matched);
        let either = |round: usize| {
            let mut candidates = self.bye_holders(round);
            candidates.extend((0..self.n).filter(|ranking| {
                self.busy[round][*ranking] > 0 && self.catchable(round, *ranking)
            }));
            candidates
        };
        let left: Vec<usize> = order
            .into_iter()
            .filter(|round| !matched.contains(&Some(*round)))
            .collect();
        grow(&left, either, &mut matched);
        let mut planned = self.rounds.clone();
        for (ranking, round) in matched.into_iter().enumerate() {
            let round = round?;
            let catch_up = self.busy[round][ranking] > 0;
            planned[round].push(Planned::new(ranking, self.n, catch_up));
        }
        Some(Plan::of(planned))
    }

    /// The plan with `new` rounds added, the newcomer sitting out planned rounds if `sit_out`.
    fn split(&self, new: usize, sit_out: bool) -> Option<Plan> {
        let rounds = self.rounds.len();
        let under_way = self.fixed.min(rounds);
        let byes: Vec<Vec<usize>> = (0..rounds).map(|round| self.bye_holders(round)).collect();
        // (1) the byes filled, the rounds under way first
        let order: Vec<usize> = (0..rounds)
            .filter(|round| !byes[*round].is_empty())
            .collect();
        let filled = matching(&order, |round| byes[round].clone(), self.n);
        let mut used = vec![false; self.n];
        let mut filled_round = vec![None; rounds];
        for &(round, ranking) in &filled {
            used[ranking] = true;
            filled_round[round] = Some(ranking);
        }
        // (2) the planned rounds left are split
        let left: Vec<usize> = (under_way..rounds)
            .filter(|round| filled_round[*round].is_none())
            .collect();
        let mut future_byes = vec![0_u32; self.n];
        for round in under_way..rounds {
            if let Some(filler) = filled_round[round] {
                for &ranking in &byes[round] {
                    if ranking != filler {
                        future_byes[ranking] += 1;
                    }
                }
            }
        }
        let catch_rounds: Vec<usize> = (0..under_way)
            .filter(|round| filled_round[*round].is_none())
            .collect();
        let mut search = Splits {
            board: self,
            movable: left
                .iter()
                .map(|round| {
                    self.rounds[*round]
                        .iter()
                        .filter(|planned| planned.movable())
                        .map(|planned| (planned.a, planned.b))
                        .collect()
                })
                .collect(),
            k: new,
            sit_out,
            future_byes,
            catch_rounds: &catch_rounds,
            steps: 0,
            strict: true,
            choice: Vec::new(),
            xs: Vec::new(),
            ys: Vec::new(),
            degree: Vec::new(),
            used: used.clone(),
        };
        let found = search.solve()?;
        // (4) catch-ups for everyone else
        let mut opponents = used;
        for choice in &found.choice {
            if let Choice::Split(x, _) = choice {
                opponents[*x] = true;
            }
        }
        for opponent in found.chosen.iter().flatten() {
            opponents[*opponent] = true;
        }
        let caught = self.catch_ups(&catch_rounds, &opponents)?;
        // the plan
        let mut planned = self.rounds.clone();
        for &(round, ranking) in &filled {
            planned[round].push(Planned::new(ranking, self.n, false));
        }
        for (round, choice) in left.iter().zip(&found.choice) {
            if let Choice::Split(x, y) = *choice {
                planned[*round].retain(|planned| !(planned.has(x) && planned.has(y)));
                planned[*round].push(Planned::new(x, self.n, false));
            }
        }
        for (moved, opponent) in found.placed.into_iter().zip(&found.chosen) {
            let mut round: Vec<_> = moved
                .into_iter()
                .map(|(a, b)| Planned::new(a, b, false))
                .collect();
            round.extend(opponent.map(|opponent| Planned::new(opponent, self.n, false)));
            planned.push(round);
        }
        for (round, ranking) in caught {
            let catch_up = self.busy[round][ranking] > 0;
            planned[round].push(Planned::new(ranking, self.n, catch_up));
        }
        Some(Plan::of(planned))
    }

    /// The catch-ups of everyone not marked in `opponents`, each in one of `rounds` (under way,
    /// the newcomer having nothing there), at most one per round; `None` where they do not fit.
    fn catch_ups(&self, rounds: &[usize], opponents: &[bool]) -> Option<Vec<(usize, usize)>> {
        let rest = opponents.iter().filter(|opponent| !**opponent).count();
        if rest > rounds.len() {
            return None;
        }
        let caught = matching(
            rounds,
            |round| {
                (0..self.n)
                    .filter(|ranking| !opponents[*ranking] && self.catchable(round, *ranking))
                    .collect()
            },
            self.n,
        );
        (caught.len() == rest).then_some(caught)
    }

    /// A plan there always is: the byes filled, the newcomer sitting out every planned round
    /// left, and playing everyone else in a new round each.
    fn last_resort(&self) -> Plan {
        let rounds = self.rounds.len();
        let order: Vec<usize> = (0..rounds).collect();
        let filled = matching(&order, |round| self.bye_holders(round), self.n);
        let mut planned = self.rounds.clone();
        let mut used = vec![false; self.n];
        for (round, ranking) in filled {
            used[ranking] = true;
            planned[round].push(Planned::new(ranking, self.n, false));
        }
        for ranking in (0..self.n).filter(|ranking| !used[*ranking]) {
            planned.push(vec![Planned::new(ranking, self.n, false)]);
        }
        Plan::of(planned)
    }

    /// What changes from the division of `data` to `plan`: the open matches no longer planned
    /// dropped, the new ones added, and the allocated byes changed so that every ranking without
    /// a match in a round has one there, but the newcomer in the rounds it misses; rounds without
    /// a match left out. The matches added balance the sides with those `counted`.
    pub(super) fn replan(&self, data: &DivisionData, plan: &Plan, counted: Counted) -> Replan {
        let rounds: Vec<&Vec<Planned>> = plan
            .rounds
            .iter()
            .enumerate()
            .filter(|(index, round)| *index < self.rounds.len() || !round.is_empty())
            .map(|(_, round)| round)
            .collect();
        let kept: Vec<MatchId> = rounds
            .iter()
            .flat_map(|round| round.iter())
            .filter_map(|planned| planned.scheduled.map(|(id, _)| id))
            .collect();
        let dropped_matches = data
            .matches()
            .values()
            .map(|r#match| r#match.id())
            .filter(|id| !kept.contains(id))
            .collect();
        let mut matches = Vec::new();
        let mut byes = Vec::new();
        let mut dropped_byes = Vec::new();
        let mut sides = Sides::default();
        let record = |sides: &mut Sides, round: &[Planned]| {
            for kept in round.iter().filter(|planned| planned.scheduled.is_some()) {
                sides.record(self.rankings[kept.a], self.rankings[kept.b]);
            }
        };
        if counted == Counted::EveryRound {
            rounds.iter().for_each(|round| record(&mut sides, round));
        }
        for (round, planned) in (NonZeroU32::MIN..).zip(rounds) {
            if counted == Counted::RoundsSoFar {
                record(&mut sides, planned);
            }
            for new in planned.iter().filter(|planned| planned.scheduled.is_none()) {
                let (a, b) = sides.next(self.rankings[new.a], self.rankings[new.b]);
                let r#match = NewMatch::new(vec1![a], vec1![b], round);
                matches.push(if new.catch_up {
                    r#match.as_catch_up()
                } else {
                    r#match
                });
            }
            let missed = plan.missed.contains(&(round.get() as usize - 1));
            for (index, ranking) in self.rankings.iter().enumerate() {
                let plays = planned.iter().any(|planned| planned.has(index));
                if !plays && missed && index == self.n {
                    continue;
                }
                let bye = data
                    .byes()
                    .values()
                    .find(|bye| bye.round() == round && bye.ranking() == *ranking);
                match (plays, bye) {
                    (true, Some(bye)) => dropped_byes.push(bye.id()),
                    (false, None) => byes.push(match data.absence_of(*ranking, round) {
                        Some(absence) => Bye::of_absence(*ranking, round, absence.kind()),
                        None => Bye::new(*ranking, round),
                    }),
                    _ => {}
                }
            }
        }
        Replan {
            dropped_matches,
            dropped_byes,
            schedule: Schedule { matches, byes },
        }
    }
}

/// The search for the splits of the planned rounds left after the byes are filled, the moved
/// matches coloured into the new rounds, and the newcomer's opponents there.
struct Splits<'a> {
    board: &'a Board,
    /// For each planned round left, its matches that may move.
    movable: Vec<Vec<(usize, usize)>>,
    /// How many rounds are added.
    k: usize,
    /// Whether the newcomer may sit out a planned round.
    sit_out: bool,
    /// For each ranking, how many byes it keeps in planned rounds whose bye is filled.
    future_byes: Vec<u32>,
    /// The rounds under way the newcomer has nothing in, for catch-ups.
    catch_rounds: &'a [usize],
    steps: usize,
    /// Whether the rankings left with a bye by a split, or alone with one in a new round, are all
    /// different and have no other bye in a planned round.
    strict: bool,
    /// What the newcomer does in each planned round left, while searching.
    choice: Vec<Option<Choice>>,
    /// The newcomer's opponents so far.
    xs: Vec<bool>,
    /// For each ranking, its byes in planned rounds so far.
    ys: Vec<u32>,
    /// For each ranking, how many of its matches move.
    degree: Vec<usize>,
    /// The rankings whose byes the newcomer fills.
    used: Vec<bool>,
}

/// What [`Splits`] finds.
struct Found {
    /// What the newcomer does in each planned round left.
    choice: Vec<Choice>,
    /// The matches moved to each new round.
    placed: Vec<Vec<(usize, usize)>>,
    /// The newcomer's opponent in each new round, if any.
    chosen: Vec<Option<usize>>,
}

impl Splits<'_> {
    fn solve(&mut self) -> Option<Found> {
        for strict in [true, false] {
            self.strict = strict;
            self.choice = vec![None; self.movable.len()];
            self.xs = self.used.clone();
            self.ys = self.future_byes.clone();
            self.degree = vec![0; self.board.n];
            self.steps = 0;
            if let Some(found) = self.search() {
                return Some(found);
            }
        }
        None
    }

    /// The choices open in the planned round left at `index`.
    fn options(&self, index: usize) -> Vec<Choice> {
        let mut options: Vec<Choice> = self.movable[index]
            .iter()
            .flat_map(|&(a, b)| [(a, b), (b, a)])
            .filter(|&(x, y)| {
                !self.xs[x]
                    && self.degree[x] < self.k
                    && self.degree[y] < self.k
                    && !(self.strict && self.ys[y] > 0)
            })
            .map(|(x, y)| Choice::Split(x, y))
            .collect();
        if self.sit_out {
            options.push(Choice::Out);
        }
        options
    }

    /// Chooses for the round left with the fewest choices, depth first.
    fn search(&mut self) -> Option<Found> {
        self.steps += 1;
        if self.steps > SEARCH_STEPS {
            return None;
        }
        let Some((index, options)) = (0..self.choice.len())
            .filter(|index| self.choice[*index].is_none())
            .map(|index| (index, self.options(index)))
            .min_by_key(|(_, options)| options.len())
        else {
            return self.colour();
        };
        for option in options {
            self.choice[index] = Some(option);
            if let Choice::Split(x, y) = option {
                self.xs[x] = true;
                self.ys[y] += 1;
                self.degree[x] += 1;
                self.degree[y] += 1;
            }
            let found = self.search();
            if found.is_some() {
                return found;
            }
            self.choice[index] = None;
            if let Choice::Split(x, y) = option {
                self.xs[x] = false;
                self.ys[y] -= 1;
                self.degree[x] -= 1;
                self.degree[y] -= 1;
            }
            if self.steps > SEARCH_STEPS {
                return None;
            }
        }
        None
    }

    /// The moved matches coloured into the new rounds by backtracking, the busiest first, then
    /// the newcomer's opponents there.
    fn colour(&mut self) -> Option<Found> {
        let mut edges: Vec<(usize, usize)> = self
            .choice
            .iter()
            .filter_map(|choice| match choice {
                Some(Choice::Split(x, y)) => Some((*x, *y)),
                _ => None,
            })
            .collect();
        edges.sort_by_key(|(x, y)| Reverse(self.degree[*x] + self.degree[*y]));
        let mut present = vec![vec![false; self.board.n]; self.k];
        let mut placed = vec![Vec::new(); self.k];
        self.place(&edges, &mut present, &mut placed)
    }

    fn place(
        &mut self,
        edges: &[(usize, usize)],
        present: &mut [Vec<bool>],
        placed: &mut [Vec<(usize, usize)>],
    ) -> Option<Found> {
        self.steps += 1;
        if self.steps > SEARCH_STEPS {
            return None;
        }
        let Some(&(x, y)) = edges.first() else {
            return self.opponents(present, placed);
        };
        for colour in 0..self.k {
            if present[colour][x] || present[colour][y] {
                continue;
            }
            present[colour][x] = true;
            present[colour][y] = true;
            placed[colour].push((x, y));
            let found = self.place(&edges[1..], present, placed);
            if found.is_some() {
                return found;
            }
            present[colour][x] = false;
            present[colour][y] = false;
            placed[colour].pop();
        }
        None
    }

    /// The newcomer's opponents in the first new rounds, as many as the new rounds and those not
    /// yet opponents allow, so that the catch-ups of the rest fit.
    fn opponents(
        &mut self,
        present: &[Vec<bool>],
        placed: &[Vec<(usize, usize)>],
    ) -> Option<Found> {
        let splits = self
            .choice
            .iter()
            .filter(|choice| matches!(choice, Some(Choice::Split(..))))
            .count();
        let used = self.used.iter().filter(|used| **used).count();
        let need = self.k.min(self.board.n - used - splits);
        let mut picks = Vec::with_capacity(need);
        let mut taken = self.xs.clone();
        if !self.pick(need, present, &mut picks, &mut taken) {
            return None;
        }
        Some(Found {
            choice: self.choice.iter().map(|choice| choice.unwrap()).collect(),
            placed: placed.to_vec(),
            chosen: (0..self.k).map(|round| picks.get(round).copied()).collect(),
        })
    }

    /// Picks the newcomer's opponent in each of the first `need` new rounds, depth first: distinct,
    /// free there and not yet an opponent (`taken`); at the end the byes the new rounds leave
    /// checked (if strict) and the catch-ups of the rest.
    fn pick(
        &mut self,
        need: usize,
        present: &[Vec<bool>],
        picks: &mut Vec<usize>,
        taken: &mut Vec<bool>,
    ) -> bool {
        self.steps += 1;
        if self.steps > SEARCH_STEPS {
            return false;
        }
        let round = picks.len();
        if round == need {
            return self.byes_apart(present, picks)
                && self.board.catch_ups(self.catch_rounds, taken).is_some();
        }
        for ranking in 0..self.board.n {
            if taken[ranking] || present[round][ranking] {
                continue;
            }
            taken[ranking] = true;
            picks.push(ranking);
            if self.pick(need, present, picks, taken) {
                return true;
            }
            picks.pop();
            taken[ranking] = false;
            if self.steps > SEARCH_STEPS {
                return false;
            }
        }
        false
    }

    /// Whether, if strict, the rankings alone with a bye in a new round are all different and have
    /// no bye in a planned round.
    fn byes_apart(&self, present: &[Vec<bool>], picks: &[usize]) -> bool {
        if !self.strict {
            return true;
        }
        let mut alone = vec![false; self.board.n];
        for (round, present) in present.iter().enumerate() {
            let mut out = (0..self.board.n)
                .filter(|ranking| !present[*ranking] && picks.get(round) != Some(ranking));
            if let (Some(single), None) = (out.next(), out.next()) {
                if alone[single] || self.ys[single] > 0 {
                    return false;
                }
                alone[single] = true;
            }
        }
        true
    }
}

/// A matching of `left` (in this order, each tried first) to rankings below `right` among
/// `candidates` of each, as large as can be, by augmenting paths: pairs of a vertex of `left` and
/// its ranking, by vertex.
pub(super) fn matching(
    left: &[usize],
    candidates: impl Fn(usize) -> Vec<usize>,
    right: usize,
) -> Vec<(usize, usize)> {
    let mut matched = vec![None; right];
    grow(left, candidates, &mut matched);
    let mut pairs: Vec<(usize, usize)> = matched
        .into_iter()
        .enumerate()
        .filter_map(|(ranking, vertex)| vertex.map(|vertex| (vertex, ranking)))
        .collect();
    pairs.sort_unstable();
    pairs
}

/// Grows the matching `matched` (for each ranking, the vertex of `left` matched to it) by an
/// augmenting path from each vertex of `left` not matched yet, in this order, through its
/// `candidates`, rankings below `matched.len()`; a vertex matched stays matched.
fn grow(left: &[usize], candidates: impl Fn(usize) -> Vec<usize>, matched: &mut [Option<usize>]) {
    fn augment(
        vertex: usize,
        candidates: &dyn Fn(usize) -> Vec<usize>,
        matched: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        for ranking in candidates(vertex) {
            if seen[ranking] {
                continue;
            }
            seen[ranking] = true;
            if matched[ranking].is_none_or(|other| augment(other, candidates, matched, seen)) {
                matched[ranking] = Some(vertex);
                return true;
            }
        }
        false
    }
    for &vertex in left {
        if !matched.contains(&Some(vertex)) {
            augment(
                vertex,
                &candidates,
                matched,
                &mut vec![false; matched.len()],
            );
        }
    }
}

#[cfg(test)]
mod tests;
