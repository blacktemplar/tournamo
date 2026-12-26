//! The pairing of a round by the criteria of the Dutch system (C.04.3, C), see [`pair`].

mod criteria;

use std::{cmp::Reverse, num::NonZeroU32};

use criteria::{Criteria, Player, Wide};

use super::{
    PlayerState,
    matching::{Matching, Wide as Limbs},
};
use crate::{RankingId, Score};

/// The round to pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Round {
    pub number: NonZeroU32,
    /// In the last round, the score above which a player is a topscorer, who may meet a player of
    /// the same absolute colour preference; [`None`] before the last round.
    pub topscorers_above: Option<Score>,
    /// Whether colours count: if not, the players are paired as if none had a colour preference
    /// or had played a colour, and the criteria of colours are left out.
    pub colours: bool,
}

/// The pairing of a round: who plays whom, and who gets the pairing-allocated bye, each player by
/// their index among those paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    /// The pairs, each in the order of the players paired, from the top board down, as FIDE orders
    /// them: by the higher score of the two, then by the sum of both, then by the pairing number
    /// of the higher player (the one of the higher score, or else of the lower number).
    pub pairs: Vec<(usize, usize)>,
    /// The player with the bye, [`None`] with an even number of players.
    pub bye: Option<usize>,
}

/// Pairs `players`, those to pair in `round`, in the order of their pairing numbers, by the
/// absolute criteria and, of the pairings they allow, by the quality criteria, as bbpPairings
/// (v6.0.0) pairs them: nobody meets an opponent again, two players of the same absolute colour
/// preference only if one of them is a topscorer, and with an odd number of players the bye goes
/// to a player eligible for it. [`None`] if no such pairing exists.
///
/// The brackets are paired one after the other, from the highest score down, each by a series of
/// maximum-weight matchings of all players, whose weights are the criteria, which fix the pairs of
/// the bracket one by one, as the rules order the pairings of a bracket.
///
/// # Panics
/// If the weights need more than 16384 bits, which takes thousands of different scores.
pub fn pair(players: &[(RankingId, &PlayerState)], round: Round) -> Option<Pairing> {
    let mut sorted: Vec<Player<'_>> = players
        .iter()
        .enumerate()
        .map(|(index, &(ranking, state))| {
            Player::new(ranking, state, index, round.number, round.colours)
        })
        .collect();
    // by score, the highest first, then by pairing number
    sorted.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    if sorted.is_empty() {
        return Some(Pairing {
            pairs: Vec::new(),
            bye: None,
        });
    }
    let criteria = Criteria::new(
        &sorted,
        round.number.get() - 1,
        round.topscorers_above,
        round.colours,
    );
    // the weights the matching takes, which add up `4 · (n / 2 + 1)` times the largest weight,
    // `2^(bits + 1)`
    let needed = criteria.bits() + 1 + criteria::bits(sorted.len() / 2 + 1) + 3;
    let partners = match needed.div_ceil(64) {
        0..=4 => Bracketing::<Limbs<4>>::new(&sorted, criteria).pair(),
        5..=8 => Bracketing::<Limbs<8>>::new(&sorted, criteria).pair(),
        9..=16 => Bracketing::<Limbs<16>>::new(&sorted, criteria).pair(),
        17..=32 => Bracketing::<Limbs<32>>::new(&sorted, criteria).pair(),
        33..=64 => Bracketing::<Limbs<64>>::new(&sorted, criteria).pair(),
        limbs => {
            assert!(limbs <= 256, "too many scores to pair: {needed} bits");
            Bracketing::<Limbs<256>>::new(&sorted, criteria).pair()
        }
    }?;
    let mut pairs = Vec::new();
    let mut bye = None;
    for (vertex, partner) in partners.into_iter().enumerate() {
        let index = sorted[vertex].index;
        match partner {
            Some(partner) => {
                let other = sorted[partner].index;
                if index < other {
                    pairs.push((index, other));
                }
            }
            None if bye.is_none() => bye = Some(index),
            None => return None,
        }
    }
    pairs.sort_by_cached_key(|&(first, second)| {
        let [a, b] = [first, second].map(|index| players[index].1.score());
        let higher = if b > a { second } else { first };
        (Reverse((a.max(b), a + b)), higher)
    });
    Some(Pairing { pairs, bye })
}

/// The weights of the edges between all players and their matching, repaired where they changed;
/// zero where there is no edge.
struct Graph<W> {
    len: usize,
    matching: Matching<W>,
}

impl<W: Wide> Graph<W> {
    /// Players without edges, whose edges weigh at most `max`.
    fn new(len: usize, max: W) -> Self {
        Self {
            len,
            matching: Matching::new(len, max),
        }
    }

    /// Gives the edge between `u` and `v` the weight `weight`: the next matching is repaired at
    /// `u`.
    fn set(&mut self, u: usize, v: usize, weight: W) {
        self.matching
            .set_weight(u, v, (weight != W::ZERO).then_some(weight));
    }

    /// The partner of each vertex in a maximum-weight matching of the most pairs, the vertex
    /// itself for one left unpaired.
    fn matching(&mut self) -> Vec<usize> {
        self.matching
            .solve()
            .iter()
            .enumerate()
            .map(|(vertex, partner)| partner.unwrap_or(vertex))
            .collect()
    }

    /// Fixes the pair of `u` and `v`: the heaviest edge, the only one of either.
    fn finalize(&mut self, u: usize, v: usize, max: W) {
        for other in 0..self.len {
            if other != u {
                self.set(u, other, if other == v { max } else { W::ZERO });
            }
            if other != v {
                self.set(v, other, if other == u { max } else { W::ZERO });
            }
        }
    }
}

/// The pairing of a round bracket by bracket, as bbpPairings does it (`dutch.cpp`,
/// `computeMatching`), its steps in its order: each matching it asks for is optimal for the
/// criteria, and each step fixes what the criteria leave open a little further by changing the
/// weights of a few edges, until each pair of the bracket is fixed.
///
/// The players are the vertices, ordered by score and pairing number (`sorted`).
// The steps rely on what the matching tells being the same for every matching of the greatest
// weight, so that the matcher may break ties otherwise than bbpPairings' does.
struct Bracketing<'a, 'p, W> {
    sorted: &'a [Player<'p>],
    criteria: Criteria,
    graph: Graph<W>,
    /// The weight of a pair fixed, above every other.
    max: W,
}

impl<'a, 'p, W: Wide> Bracketing<'a, 'p, W> {
    fn new(sorted: &'a [Player<'p>], criteria: Criteria) -> Self {
        let max = (W::ONE << (criteria.bits() + 1)) - W::from(3);
        Self {
            graph: Graph::new(sorted.len(), max),
            sorted,
            criteria,
            max,
        }
    }

    fn score(&self, vertex: usize) -> Score {
        self.sorted[vertex].score
    }

    /// The weight of the edge between the vertices `higher` and `lower`, see [`Criteria::weight`].
    fn weight(&self, higher: usize, lower: usize, in_current: bool, in_next: bool) -> W {
        self.criteria.weight(
            &self.sorted[higher],
            &self.sorted[lower],
            in_current,
            in_next,
        )
    }

    /// Whether `partner`, a matching of all players, pairs every player but at most one, who may
    /// get the bye.
    fn is_complete(&self, partner: &[usize]) -> bool {
        let mut unpaired = (0..partner.len()).filter(|&vertex| partner[vertex] == vertex);
        match (unpaired.next(), unpaired.next()) {
            (None, _) => true,
            (Some(vertex), None) => self.sorted[vertex].is_eligible_for_bye(),
            _ => false,
        }
    }

    /// Whether a complete pairing exists and, with an odd number of players, the score of the
    /// bye and whether C9 applies in the top bracket: the weights of every edge before the first
    /// bracket.
    fn prepare(&mut self) -> bool {
        let n = self.sorted.len();
        let odd = n % 2 == 1;
        let top = self.score(0);
        for player in 0..n {
            for opponent in 0..player {
                let weight = if !odd {
                    self.weight(opponent, player, false, false)
                } else if self.sorted[player]
                    .may_meet(&self.sorted[opponent], self.criteria.topscorers_above())
                {
                    // the bye to the lowest score of a player eligible, then pairs in the top group
                    let ineligible = |vertex: usize| !self.sorted[vertex].is_eligible_for_bye();
                    let weight = W::from(
                        1 + u64::from(ineligible(player)) + u64::from(ineligible(opponent)),
                    );
                    let shifts = self.criteria.shift(self.score(player))
                        + self.criteria.shift(self.score(opponent));
                    let weight =
                        (weight << self.criteria.scores_bits()) + W::from(u64::from(shifts));
                    (weight << self.criteria.group_bits())
                        + W::from(u64::from(self.score(player) >= top))
                } else {
                    W::ZERO
                };
                self.graph.set(player, opponent, weight);
            }
        }
        let partner = self.graph.matching();
        if !self.is_complete(&partner) {
            return false;
        }
        if odd {
            let bye = (0..n)
                .find(|&vertex| partner[vertex] == vertex)
                .expect("an odd number leaves one unpaired");
            let bye_score = self.score(bye);
            self.criteria.bye_score = bye_score;
            self.criteria.single_downfloater_bye = bye_score >= top
                && (0..n)
                    .take_while(|&vertex| self.score(vertex) >= top)
                    .all(|vertex| self.score(partner[vertex]) >= top);
            let mut played: Vec<usize> = self
                .sorted
                .iter()
                .filter(|player| player.score == bye_score)
                .map(|player| player.played)
                .collect();
            played.sort_unstable_by(|a, b| b.cmp(a));
            // of equal numbers of games, the last rank counts, as in bbpPairings
            for (rank, played) in (0..).zip(played) {
                self.criteria.unplayed_ranks.insert(played, rank);
            }
            for player in 0..n {
                for opponent in 0..player {
                    let weight = self.weight(opponent, player, false, false);
                    self.graph.set(player, opponent, weight);
                }
            }
        }
        true
    }

    /// Each player's partner by vertex, [`None`] for the bye; [`None`] if there is no pairing.
    fn pair(mut self) -> Option<Vec<Option<usize>>> {
        if !self.prepare() {
            return None;
        }
        let n = self.sorted.len();
        let top = self.score(0);
        // the players of the bracket (those moved down first) and of the next score group, by
        // vertex
        let mut members: Vec<usize> = (0..n)
            .take_while(|&vertex| self.score(vertex) >= top)
            .collect();
        let mut next_group = members.len();
        // the number of players moved down into the bracket
        let mut moved_down = 0;
        // the first vertex of the bracket's score group
        let mut group_vertex = 0;
        let mut matched = vec![false; n];
        let mut partners: Vec<Option<usize>> = vec![None; n];

        while members.len() > 1 || next_group < n {
            let bracket_end = members.len();
            let next_vertex = group_vertex + (bracket_end - moved_down);
            let group_start = next_group;
            while next_group < n && self.score(next_group) >= self.score(group_start) {
                members.push(next_group);
                next_group += 1;
            }
            let len = members.len();
            let residents = moved_down..bracket_end;
            let is_resident = |vertex: usize| (group_vertex..next_vertex).contains(&vertex);
            // pairs downwards within the bracket
            let is_higher = |partner: &[usize], vertex: usize| {
                partner[vertex] > vertex && partner[vertex] < next_vertex
            };

            // the weights of the edges of the bracket and the next score group, by member index,
            // the higher index first
            let mut base = vec![W::ZERO; len * len];
            for larger in moved_down..len {
                for smaller in 0..larger {
                    let weight = self.weight(
                        members[smaller],
                        members[larger],
                        larger < bracket_end,
                        larger >= bracket_end,
                    );
                    base[larger * len + smaller] = weight;
                    self.graph.set(members[larger], members[smaller], weight);
                }
            }
            let group_bits = self.criteria.group_bits();
            // a base weight with the exchanges of the remainder: the fewest, then the smallest
            // differences of the numbers exchanged
            let exchanged =
                |base: &[W], smaller: usize, larger: usize, position: usize, pairs: usize| {
                    let weight = base[larger * len + smaller];
                    if weight == W::ZERO {
                        return weight;
                    }
                    let flag = W::from(u64::from(position < pairs));
                    weight + (flag << (2 * group_bits + 1)) - W::from(position as u64 * 2)
                };

            let mut partner = self.graph.matching();

            // which of the players moved down are paired in the bracket: of each score, those
            // the matching pairs, the highest first where not all of them are
            let mut moved_score = Score::ZERO;
            let mut remaining = 0;
            let mut remaining_matched = 0;
            for player in 0..moved_down {
                let vertex = members[player];
                if player == 0 || self.score(vertex) < moved_score {
                    moved_score = self.score(vertex);
                    remaining = 0;
                    remaining_matched = 0;
                    for &other in members[player..]
                        .iter()
                        .take_while(|&&other| self.score(other) >= moved_score)
                    {
                        remaining += 1;
                        remaining_matched += usize::from(is_resident(partner[other]));
                    }
                }
                if remaining_matched == 0 {
                    continue;
                }
                if remaining <= remaining_matched {
                    matched[vertex] = true;
                    continue;
                }
                remaining -= 1;
                if !is_resident(partner[vertex]) {
                    for opponent in residents.clone() {
                        let weight = base[opponent * len + player];
                        if weight != W::ZERO {
                            self.graph.set(vertex, members[opponent], weight + W::ONE);
                        }
                    }
                    partner = self.graph.matching();
                }
                if is_resident(partner[vertex]) {
                    matched[vertex] = true;
                    remaining_matched -= 1;
                    let raise = W::from(residents.len() as u64 + 1);
                    for opponent in residents.clone() {
                        let weight = base[opponent * len + player];
                        if weight != W::ZERO {
                            self.graph.set(vertex, members[opponent], weight + raise);
                        }
                    }
                }
            }

            // the opponents of the players moved down, each the highest the criteria allow
            for player in 0..moved_down {
                let vertex = members[player];
                if !matched[vertex] {
                    continue;
                }
                let mut raise = len as u64;
                for opponent in residents.clone().rev() {
                    let other = members[opponent];
                    if matched[other] {
                        continue;
                    }
                    let weight = base[opponent * len + player];
                    if weight != W::ZERO {
                        self.graph.set(vertex, other, weight + W::from(raise));
                        raise += 1;
                    }
                }
                partner = self.graph.matching();
                let other = partner[vertex];
                matched[other] = true;
                self.graph.finalize(vertex, other, self.max);
            }

            // the remainder: the residents not paired with a player moved down, its first
            // `pairs` the higher half (S1)
            let mut remainder = Vec::new();
            let mut pairs = 0;
            for resident in residents.clone() {
                let vertex = members[resident];
                if partner[vertex] < group_vertex {
                    continue;
                }
                remainder.push(resident);
                pairs += usize::from(partner[vertex] < vertex);
            }
            for (at, &opponent) in remainder.iter().enumerate() {
                for (position, &player) in remainder[..at].iter().enumerate() {
                    let weight = exchanged(&base, player, opponent, position, pairs);
                    self.graph.set(members[player], members[opponent], weight);
                }
            }
            partner = self.graph.matching();
            let exchanges = remainder[..pairs]
                .iter()
                .filter(|&&player| !is_higher(&partner, members[player]))
                .count();

            // the players of S1 exchanged: the lowest where possible
            let mut left = exchanges;
            let mut position = pairs;
            while position > 0 && left > 0 {
                let after = position;
                position -= 1;
                let player = remainder[position];
                let vertex = members[player];
                if is_higher(&partner, vertex) {
                    for &opponent in &remainder[after..] {
                        let weight = exchanged(&base, player, opponent, position, pairs);
                        if weight != W::ZERO {
                            self.graph.set(vertex, members[opponent], weight - W::ONE);
                        }
                    }
                    partner = self.graph.matching();
                }
                let exchange = !is_higher(&partner, vertex);
                left -= usize::from(exchange);
                for &opponent in &remainder[position + 1..] {
                    if exchange {
                        base[opponent * len + player] = W::ZERO;
                    }
                    let weight = exchanged(&base, player, opponent, position, pairs);
                    self.graph.set(vertex, members[opponent], weight);
                }
            }

            // the players of S2 exchanged: the highest where possible
            let mut left = exchanges;
            for position in pairs..remainder.len() {
                if left <= 1 {
                    break;
                }
                let player = remainder[position];
                let vertex = members[player];
                let already = is_higher(&partner, vertex);
                if !already {
                    for &opponent in &remainder[position + 1..] {
                        let weight = exchanged(&base, player, opponent, position, pairs);
                        if weight != W::ZERO {
                            self.graph.set(vertex, members[opponent], weight + W::ONE);
                        }
                    }
                    partner = self.graph.matching();
                }
                if is_higher(&partner, vertex) {
                    left -= 1;
                    for &opponent in &remainder[..position] {
                        base[player * len + opponent] = W::ZERO;
                        self.graph.set(vertex, members[opponent], W::ZERO);
                    }
                    for opponent in bracket_end..len {
                        base[opponent * len + player] = W::ZERO;
                        self.graph.set(vertex, members[opponent], W::ZERO);
                    }
                }
                if !already {
                    for &opponent in &remainder[position + 1..] {
                        let weight = exchanged(&base, player, opponent, position, pairs);
                        self.graph.set(vertex, members[opponent], weight);
                    }
                }
            }

            // the exchanges fixed: S1 pairs only downwards, with S2
            for (position, &player) in remainder.iter().enumerate() {
                let vertex = members[player];
                for &opponent in &remainder[position + 1..] {
                    let other = members[opponent];
                    if !is_higher(&partner, vertex) || is_higher(&partner, other) {
                        base[opponent * len + player] = W::ZERO;
                    }
                    self.graph.set(vertex, other, base[opponent * len + player]);
                }
            }

            // the opponent of each player of S1, the highest the criteria allow
            for &player in &remainder {
                let vertex = members[player];
                if !is_higher(&partner, vertex) {
                    continue;
                }
                let mut raise = 0;
                for &opponent in remainder.iter().rev() {
                    let other = members[opponent];
                    if opponent <= player || matched[other] {
                        continue;
                    }
                    let weight = base[opponent * len + player];
                    if weight != W::ZERO {
                        self.graph.set(vertex, other, weight + W::from(raise));
                    }
                    raise += 1;
                }
                partner = self.graph.matching();
                let other = partner[vertex];
                matched[vertex] = true;
                matched[other] = true;
                self.graph.finalize(vertex, other, self.max);
            }

            // the next bracket: those not paired, then the next score group
            let mut next = Vec::new();
            let mut next_moved_down = 0;
            let next_score = (group_start < n).then(|| self.score(group_start));
            let mut single =
                n % 2 == 1 && next_score.is_some_and(|score| self.criteria.bye_score >= score);
            for (member, &vertex) in members.iter().enumerate() {
                if member < bracket_end && matched[vertex] {
                    partners[vertex] = Some(partner[vertex]);
                    partners[partner[vertex]] = Some(vertex);
                } else {
                    next.push(vertex);
                    next_moved_down += usize::from(member < bracket_end);
                    if single && next_score.is_some_and(|score| self.score(partner[vertex]) < score)
                    {
                        single = false;
                    }
                }
            }
            if group_start == n && next.len() == members.len() {
                // nothing paired, and nothing left to add: no pairing
                return None;
            }
            self.criteria.single_downfloater_bye = single;
            members = next;
            moved_down = next_moved_down;
            group_vertex = next_vertex;
        }
        Some(partners)
    }
}

#[cfg(test)]
mod tests;
