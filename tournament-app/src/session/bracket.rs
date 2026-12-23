//! The bracket of a phase whose format plays one, e.g. a knockout.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU32,
};

use tournament_engine::{
    Division, MatchId, MatchResult, RankingId, Sides, Team, TypeMap,
    plugins::phase_format::{
        Advance, BracketPairing as Pairing, BracketSide, DoubleEliminationRound, KnockoutRound,
        PairingId, Seat,
    },
};

use super::{Session, views::stage};
use crate::view::{
    Bracket, BracketColumn, BracketEntry, BracketLine, BracketMove, BracketPairing, BracketPart,
    BracketSection, BracketSource, DivisionRef, MovedTo, Unplayed,
};

/// What a pairing is laid out with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Part(BracketPart),
    /// The stage below the last column of the section before, apart from it.
    Below,
}

/// Where a team goes on to in a bracket.
enum Onward<'a> {
    /// To a pairing it plays, or waits in for its opponent.
    Plays(&'a Pairing<'a>),
    /// To a last pairing, which it wins without playing.
    Wins(&'a Pairing<'a>),
}

/// Where a pairing is drawn: its section, its column in it, and its place in the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    section: usize,
    column: usize,
    index: usize,
}

impl Session {
    /// The bracket of the division `of`, if its format plays one, e.g. a single or a double
    /// elimination; `None` before the start of its phase. Its numbers are those of the matches,
    /// unique in the competition.
    pub fn bracket(&self, of: DivisionRef) -> Option<Bracket> {
        let division = self.division(of)?;
        let bracket = division.format().bracket()?;
        let pairings = bracket.pairings();
        let by_id: HashMap<PairingId, &Pairing> = pairings
            .iter()
            .map(|pairing| (pairing.id, pairing))
            .collect();

        // the sections in the order their first pairings were added, each with its columns by
        // stage, in the same order
        let mut layout: Vec<(Section, Vec<(_, Vec<PairingId>)>)> = Vec::new();
        let mut places = HashMap::new();
        for pairing in &pairings {
            let part = section(pairing.annotations);
            let section = layout
                .iter()
                .position(|(other, _)| *other == part)
                .unwrap_or_else(|| {
                    layout.push((part, Vec::new()));
                    layout.len() - 1
                });
            let columns = &mut layout[section].1;
            let stage = stage(division, pairing.annotations);
            let column = columns
                .iter()
                .position(|(other, _)| *other == stage)
                .unwrap_or_else(|| {
                    columns.push((stage, Vec::new()));
                    columns.len() - 1
                });
            let ids = &mut columns[column].1;
            places.insert(
                pairing.id,
                Place {
                    section,
                    column,
                    index: ids.len(),
                },
            );
            ids.push(pairing.id);
        }

        let data = division.data();
        // the sides only a bye can take
        let byes: HashMap<PairingId, Sides<bool>> = pairings
            .iter()
            .map(|pairing| (pairing.id, pairing.sides.map(|side| side.bye)))
            .collect();
        let only_byes = |id: &PairingId| byes[id].into_iter().all(|bye| bye);
        let a_bye = |id: &PairingId| byes[id].into_iter().any(|bye| bye);
        let unplayed: HashMap<PairingId, Unplayed> = pairings
            .iter()
            .filter_map(|pairing| {
                // waiting for a pairing whose result moved nobody on
                let decided_without_it =
                    pairing.sides.into_iter().any(|side| {
                        let Some(Advance::WinnerOf(from) | Advance::LoserOf(from)) = side.from
                        else {
                            return false;
                        };
                        let from = by_id[&from];
                        from.advances_only_if_won_by.is_some()
                            && from
                                .r#match
                                .is_some_and(|id| data.matches()[&id].result().is_some())
                    }) && pairing.sides.into_iter().all(|side| side.seat.is_none());
                decided_without_it.then_some((pairing.id, Unplayed::NotNeeded))
            })
            .collect();

        // the place each pairing's winner is drawn at next, if that is in the next column; none
        // from or to a pairing never played. A pairing of byes leads on as any other, so that the
        // bracket is drawn as the whole tree.
        let mut next: HashMap<PairingId, Place> = HashMap::new();
        for pairing in &pairings {
            if unplayed.contains_key(&pairing.id) {
                continue;
            }
            let place = places[&pairing.id];
            for side in pairing.sides {
                if let Some(Advance::WinnerOf(from)) = side.from
                    && !unplayed.contains_key(&from)
                    && places[&from].section == place.section
                    && places[&from].column + 1 == place.column
                {
                    next.insert(from, place);
                }
            }
        }

        // a bracket numbers its pairings relative to its division
        let base =
            usize::try_from(division.number_base()).expect("a number of a match fits a usize");
        let number = |pairing: &Pairing| {
            pairing.number.map(|number| {
                base + usize::try_from(number.get()).expect("a number of a match fits a usize")
            })
        };
        let source = |id: PairingId| {
            let pairing = by_id[&id];
            let place = places[&id];
            let count = layout[place.section].1[place.column].1.len();
            BracketSource {
                number: number(pairing),
                stage: stage(division, pairing.annotations),
                position: (count > 1).then_some(place.index + 1),
            }
        };
        // who takes `side`, where the winner of a pairing against a bye is whoever plays the bye
        let entry = |mut side: BracketSide| loop {
            return match (side.seat, side.from) {
                (Some(Seat::Ranking(ranking)), _) => {
                    BracketEntry::Team(self.team(data, &[ranking]))
                }
                // a side lost before by a double forfeit, who goes on without playing here, which
                // the other side moves on from as from a bye
                (Some(Seat::Bye | Seat::Forfeited(_)), _) => BracketEntry::Bye,
                (None, Some(Advance::WinnerOf(from) | Advance::LoserOf(from)))
                    if only_byes(&from) =>
                {
                    BracketEntry::Bye
                }
                (None, Some(Advance::LoserOf(from))) if a_bye(&from) => BracketEntry::Bye,
                (None, Some(Advance::WinnerOf(from))) if a_bye(&from) => {
                    let playing = if byes[&from].a { Team::B } else { Team::A };
                    side = *by_id[&from].sides.of(playing);
                    continue;
                }
                (None, Some(Advance::WinnerOf(from))) => BracketEntry::WinnerOf(source(from)),
                (None, Some(Advance::LoserOf(from))) => BracketEntry::LoserOf(source(from)),
                (None, None) => unreachable!("a side the bracket was built with is taken"),
            };
        };
        let row = |pairing: &Pairing| {
            let place = places[&pairing.id];
            let line_out = next.get(&pairing.id).map(|to| {
                // the places of the pairings whose winners meet in `to`, this one's included
                let joining: Vec<_> = next
                    .iter()
                    .filter(|(_, other)| *other == to)
                    .map(|(from, _)| places[from].index)
                    .collect();
                if joining.len() == 1 {
                    BracketLine::Straight
                } else if joining.iter().all(|other| place.index <= *other) {
                    BracketLine::Down
                } else {
                    BracketLine::Up
                }
            });
            let from = || pairing.sides.into_iter().filter_map(|side| side.from);
            let unplayed = unplayed.get(&pairing.id).copied();
            BracketPairing {
                number: number(pairing),
                r#match: pairing.r#match.map(|id| {
                    let r#match = data
                        .matches()
                        .get(&id)
                        .expect("the bracket only holds matches of its division");
                    self.match_row(of.phase, of.division, division, r#match)
                }),
                sides: pairing.sides.map(entry).into(),
                line_out,
                line_in: next.values().any(|to| *to == place),
                // until it is scheduled or known not to be played
                only_if_needed: pairing.r#match.is_none()
                    && unplayed.is_none()
                    && from().any(|advance| {
                        let (Advance::WinnerOf(from) | Advance::LoserOf(from)) = advance;
                        by_id[&from].advances_only_if_won_by.is_some()
                    }),
                unplayed,
            }
        };
        let mut sections: Vec<BracketSection> = Vec::new();
        for (section, columns) in &layout {
            let mut columns = columns.iter().map(|(stage, ids)| BracketColumn {
                stage: stage.clone(),
                pairings: ids.iter().map(|id| row(by_id[id])).collect(),
                below: None,
            });
            match section {
                Section::Part(part) => sections.push(BracketSection {
                    part: *part,
                    columns: columns.collect(),
                }),
                Section::Below => {
                    let last = sections
                        .last_mut()
                        .and_then(|section| section.columns.last_mut())
                        .expect("a stage below another follows it");
                    last.below = columns.next().map(Box::new);
                }
            }
        }
        Some(Bracket { sections })
    }
}

impl Session {
    /// Where the teams of the match `id` of the division `of` go in its bracket now that it has a
    /// result, the winner first: on to the pairing they play next, past any pairing against a bye,
    /// as its side is taken now. Where none is, the place decided for the team, by the match or by
    /// a last pairing it wins without playing, if the standings give it that place alone; else the
    /// loser is out and the winner has no move.
    /// Nothing if its format plays no bracket, the match has no result or it was lost by both
    /// sides.
    pub(super) fn moves(&self, of: DivisionRef, id: MatchId) -> Vec<BracketMove> {
        let Some(division) = self.division(of) else {
            return Vec::new();
        };
        let Some(bracket) = division.format().bracket() else {
            return Vec::new();
        };
        let data = division.data();
        let Some(winner) = data.matches()[&id].result().and_then(MatchResult::winner) else {
            return Vec::new();
        };
        let pairings = bracket.pairings();
        let Some(played) = pairings.iter().find(|pairing| pairing.r#match == Some(id)) else {
            return Vec::new();
        };
        // the pairing whose side `advance` takes, with that side, if `ranking` took it
        let taken_by = |advance: Advance, ranking: RankingId| {
            pairings.iter().find_map(|pairing| {
                let team = [Team::A, Team::B].into_iter().find(|team| {
                    let side = pairing.sides.of(*team);
                    let seated = match side.seat {
                        Some(Seat::Ranking(seated) | Seat::Forfeited(seated)) => Some(seated),
                        _ => None,
                    };
                    side.from == Some(advance) && seated == Some(ranking)
                })?;
                Some((pairing, team))
            })
        };
        // where `ranking` goes on to after taking the side `advance` leads to, past pairings
        // against a bye, which it wins without playing
        let next = |mut advance: Advance, ranking: RankingId| loop {
            let (pairing, team) = taken_by(advance, ranking)?;
            let other = pairing.sides.of(team.opponent());
            if other.bye || matches!(other.seat, Some(Seat::Bye | Seat::Forfeited(_))) {
                advance = Advance::WinnerOf(pairing.id);
                if taken_by(advance, ranking).is_some() {
                    continue;
                }
                return Some(Onward::Wins(pairing));
            }
            return Some(Onward::Plays(pairing));
        };
        let seated = |team: Team| match played.sides.of(team).seat {
            Some(Seat::Ranking(ranking)) => Some(ranking),
            _ => None,
        };
        let (Some(won), Some(lost)) = (seated(winner), seated(winner.opponent())) else {
            return Vec::new();
        };
        let part = |pairing: &Pairing| section(pairing.annotations);
        // an operator may rank a knockout by anything, so its table has the last word
        let finishes = |place: Option<NonZeroU32>, ranking: RankingId| {
            let place = place?;
            let standings = division.standings();
            let mut placed = standings.iter().filter(|row| row.rank() == place);
            let alone = placed.next()?.ranking().id() == ranking && placed.next().is_none();
            alone.then_some(MovedTo::Finishes(place))
        };
        let (winners_place, losers_place) = places_decided(played.annotations);
        let to_winner = match next(Advance::WinnerOf(played.id), won) {
            Some(Onward::Plays(pairing)) => {
                Some(MovedTo::Reaches(stage(division, pairing.annotations)))
            }
            Some(Onward::Wins(pairing)) => finishes(places_decided(pairing.annotations).0, won),
            None => finishes(winners_place, won),
        };
        let to_loser = match next(Advance::LoserOf(played.id), lost) {
            Some(Onward::Plays(pairing))
                if part(pairing) == Section::Part(BracketPart::Losers)
                    && part(played) != Section::Part(BracketPart::Losers) =>
            {
                MovedTo::DropsToLosers
            }
            Some(Onward::Plays(pairing)) => {
                MovedTo::PlaysNext(stage(division, pairing.annotations))
            }
            Some(Onward::Wins(pairing)) => {
                finishes(places_decided(pairing.annotations).0, lost).unwrap_or(MovedTo::Out)
            }
            None => finishes(losers_place, lost).unwrap_or(MovedTo::Out),
        };
        let mut moves = Vec::new();
        if let Some(to) = to_winner {
            moves.push(BracketMove {
                team: self.team(data, &[won]),
                to,
            });
        }
        moves.push(BracketMove {
            team: self.team(data, &[lost]),
            to: to_loser,
        });
        moves
    }
}

/// Whether the format of `division` plays a bracket, see [`Session::bracket`].
pub(super) fn plays_bracket(division: &Division) -> bool {
    division.format().bracket().is_some()
}

/// The rankings of `division` that play on in its bracket, if its format plays one: those in a
/// pairing not decided yet.
pub(super) fn still_in(division: &Division) -> Option<HashSet<RankingId>> {
    let matches = division.data().matches();
    let pairings = division.format().bracket()?.pairings();
    let undecided = pairings.iter().filter(|pairing| match pairing.r#match {
        Some(id) => !matches[&id].is_finished(),
        // with both sides taken and no match, one side moved on without playing
        None => pairing.sides.into_iter().any(|side| side.seat.is_none()),
    });
    Some(
        undecided
            .flat_map(|pairing| pairing.sides)
            .filter_map(|side| match side.seat {
                // one that forfeited still moves on from here, as its loser
                Some(Seat::Ranking(ranking) | Seat::Forfeited(ranking)) => Some(ranking),
                Some(Seat::Bye) | None => None,
            })
            .collect(),
    )
}

/// The places a pairing annotated with `annotations` decides for its winner and its loser, where
/// they play no more, by the stages of the knockouts of the engine. The first place is left out:
/// who won is said of the phase.
fn places_decided(annotations: &TypeMap) -> (Option<NonZeroU32>, Option<NonZeroU32>) {
    let place = NonZeroU32::new;
    if let Some(round) = annotations.get::<DoubleEliminationRound>() {
        return match round {
            DoubleEliminationRound::GrandFinal | DoubleEliminationRound::GrandFinalReset => {
                (None, place(2))
            }
            DoubleEliminationRound::Losers { round, rounds } if round == rounds => (None, place(3)),
            DoubleEliminationRound::Losers { .. } | DoubleEliminationRound::Winners { .. } => {
                (None, None)
            }
        };
    }
    match annotations.get::<KnockoutRound>() {
        Some(KnockoutRound::RoundOf(2)) => (None, place(2)),
        Some(KnockoutRound::ThirdPlace) => (place(3), place(4)),
        Some(KnockoutRound::RoundOf(_)) | None => (None, None),
    }
}

/// The section a pairing annotated with `annotations` is drawn in, by the stages of the knockouts
/// of the engine: the match for third place below the final, a double elimination by the bracket
/// of its stage. Any other is a knockout.
fn section(annotations: &TypeMap) -> Section {
    if let Some(round) = annotations.get::<DoubleEliminationRound>() {
        return Section::Part(match round {
            DoubleEliminationRound::Winners { .. } => BracketPart::Winners,
            DoubleEliminationRound::Losers { .. } => BracketPart::Losers,
            DoubleEliminationRound::GrandFinal | DoubleEliminationRound::GrandFinalReset => {
                BracketPart::GrandFinal
            }
        });
    }
    match annotations.get::<KnockoutRound>() {
        Some(KnockoutRound::ThirdPlace) => Section::Below,
        Some(KnockoutRound::RoundOf(_)) | None => Section::Part(BracketPart::Knockout),
    }
}
