//! What the screens show of the competition.

use std::{
    collections::{BTreeMap, HashSet},
    num::NonZeroU32,
};

use tournament_engine::{
    Annotated as _, Bye, ByeKind, Decision, Division, DivisionData, EntrantId, Match, PhaseId,
    Ranking, RankingId, Score, Sides, Standing, Table, TypeMap,
    entities::columns::{Rule, ShownColumn},
    plugins::{
        match_format::Parts,
        metrics_calculator::{Cell, PointsByRound},
        phase_format::{PhaseFormat, Stage},
    },
};

use super::{
    Session,
    floor::{is_next, next_matches},
    phases::{medals_by_place, side_by_side},
};
use crate::{
    storage::Progress,
    view::{
        self, ByeRow, Column, CriterionTexts, Cut, DivisionRef, DivisionRounds, Entered,
        EntrantRow, ListedMatch, LostBy, MatchRow, MatchesOf, RecordedRound, Round, RoundSummary,
        RoundsView, StageName, StandingCell, StandingRow, Standings, TypedEntry,
    },
};

impl Session {
    /// How far the competition is, as its [`Listing`] keeps it: playing while a started phase has
    /// a match without a result, the first such phase, or a round to pair (with no match to play);
    /// won once the ranking is final.
    ///
    /// [`Listing`]: crate::storage::Listing
    pub fn progress(&self) -> Progress {
        if !self.competition().is_started() {
            return Progress::Setup {
                entrants: self.competition().entrants().len(),
            };
        }
        let open = self
            .competition()
            .phases()
            .keys()
            .find_map(|phase| self.current_round(*phase));
        if let Some(summary) = open {
            return Progress::Playing {
                round: summary.round,
                open: summary.open,
            };
        }
        let to_pair = self.competition().phases().keys().find_map(|phase| {
            self.rounds_to_pair(*phase)
                .first()
                .map(|to_pair| to_pair.round)
        });
        if let Some(round) = to_pair {
            return Progress::Playing { round, open: 0 };
        }
        let Some(winners) = self.competition_winners() else {
            return Progress::Finished;
        };
        Progress::Won {
            winners: winners
                .into_iter()
                .map(|team| team.into_iter().map(|entrant| entrant.name).collect())
                .collect(),
        }
    }

    /// The teams ranked first in the division `division` once it is finished (see
    /// [`Division::is_finished`]), more than one if they are tied, by the names of their entrants,
    /// each team by its entrants; `None` before.
    pub fn winners(&self, division: DivisionRef) -> Option<Vec<Vec<EntrantRow>>> {
        let division = self
            .division(division)
            .filter(|division| division.is_finished())?;
        let data = division.data();
        let standings = division.standings();
        Some(by_names(
            standings
                .iter()
                .filter(|standing| standing.rank() == NonZeroU32::MIN)
                .map(|standing| self.team(data, &[standing.ranking().id()]))
                .collect(),
        ))
    }

    /// The teams placed first in the competition once its ranking is final (see
    /// [`Self::ranking`]), more than one if they are tied, by the names of their entrants;
    /// `None` before.
    pub fn competition_winners(&self) -> Option<Vec<Vec<EntrantRow>>> {
        self.is_final().then(|| {
            by_names(
                self.ranking()
                    .rows
                    .into_iter()
                    .filter(|row| row.place == NonZeroU32::MIN)
                    .map(|row| row.entrants)
                    .collect(),
            )
        })
    }

    /// The rounds the divisions of `of` have scheduled matches or byes in, in order, the same
    /// round of every division as one; none before the start of the phase.
    pub fn rounds(&self, of: MatchesOf) -> Vec<RoundSummary> {
        let divisions = self.divisions_of(of);
        let empty = |round| RoundSummary {
            round,
            matches: 0,
            open: 0,
            stage: None,
            stages: Vec::new(),
        };
        let mut rounds = BTreeMap::new();
        // the format and stage of every match and bye of each round
        let mut stages: BTreeMap<NonZeroU32, Vec<FormatStage>> = BTreeMap::new();
        for (_, division) in divisions {
            let data = division.data();
            for r#match in data.matches().values() {
                let round = r#match.round();
                let summary = rounds.entry(round).or_insert_with(|| empty(round));
                summary.matches += 1;
                if !r#match.is_finished() {
                    summary.open += 1;
                }
                stages.entry(round).or_default().push((
                    division.format(),
                    division.format().stage(r#match.annotations()),
                ));
            }
            for bye in data.byes().values() {
                let round = bye.round();
                rounds.entry(round).or_insert_with(|| empty(round));
                stages.entry(round).or_default().push((
                    division.format(),
                    division.format().stage(bye.annotations()),
                ));
            }
        }
        rounds
            .into_values()
            .map(|summary| {
                let (stage, stages) =
                    round_stage(&stages.remove(&summary.round).unwrap_or_default());
                RoundSummary {
                    stage,
                    stages,
                    ..summary
                }
            })
            .collect()
    }

    /// The matches and byes of `round` of the divisions of `of`, or `None` if they have neither,
    /// e.g. before the start of the phase.
    pub fn round(&self, of: MatchesOf, round: NonZeroU32) -> Option<Round> {
        let divisions = self.divisions_of(of);
        let mut matches: Vec<_> = divisions
            .iter()
            .flat_map(|&(index, division)| {
                division
                    .data()
                    .matches()
                    .values()
                    .filter(|r#match| r#match.round() == round)
                    .map(move |r#match| self.match_row(of.phase, index, division, r#match))
            })
            .collect();
        // a bracket numbers its matches before it schedules them, in another order
        matches.sort_by_key(|row| row.number);
        let byes_of_round: Vec<_> = divisions
            .iter()
            .flat_map(|&(_, division)| {
                division
                    .data()
                    .byes()
                    .values()
                    .filter(|bye| bye.round() == round)
                    .map(move |bye| {
                        (
                            self.team(division.data(), &[bye.ranking()]),
                            stage(division, bye.annotations()),
                            match bye.kind() {
                                ByeKind::Allocated => None,
                                ByeKind::Absence(kind) => Some(kind),
                            },
                            withdrawn_from(division.data(), bye.ranking(), round),
                        )
                    })
            })
            .collect();
        let stages: HashSet<_> = matches
            .iter()
            .map(|row| &row.stage)
            .chain(byes_of_round.iter().map(|(_, stage, ..)| stage))
            .collect();
        let several_stages = stages.len() > 1;
        let byes: Vec<_> = byes_of_round
            .into_iter()
            .map(|(entrants, stage, absence, withdrawn)| ByeRow {
                entrants,
                absence,
                withdrawn,
                stage: stage.filter(|_| several_stages),
            })
            .collect();
        (!matches.is_empty() || !byes.is_empty()).then_some(Round {
            round,
            matches,
            byes,
            draws: divisions
                .iter()
                .any(|(_, division)| division.format().allows_draws()),
        })
    }

    /// The record of `division` round by round, as its card shows it where its phase has several
    /// divisions: the rounds up to the current one, and any later with a result, in full, the
    /// others folded. `None` before the start of the phase, or for a division it does not have.
    pub fn division_rounds(&self, division: DivisionRef) -> Option<DivisionRounds> {
        let of = MatchesOf::from(division);
        let summaries = self.rounds(of);
        let to_pair = self
            .rounds_to_pair(division.phase)
            .into_iter()
            .find(|to_pair| to_pair.division == division);
        let current = match summaries
            .iter()
            .find(|summary| summary.open > 0)
            .or(summaries.last())
        {
            Some(summary) => summary.round,
            None => to_pair.as_ref()?.round,
        };
        let rounds: Vec<_> = summaries
            .into_iter()
            .map(|summary| {
                let round = self.round(of, summary.round);
                let (matches, byes) = round
                    .map(|round| (round.matches, round.byes))
                    .unwrap_or_default();
                let folded = summary.round > current && summary.open == summary.matches;
                (summary, folded, matches, byes)
            })
            .collect();
        let with_stage = rounds
            .iter()
            .flat_map(|(_, _, matches, _)| matches)
            .any(|row| row.stage.is_some());
        // listed together, so that the focus goes on from the last open match of a round to the
        // first of the next
        let counts: Vec<_> = rounds
            .iter()
            .map(|(_, _, matches, _)| matches.len())
            .collect();
        let mut listed = listed(
            rounds
                .iter()
                .flat_map(|(_, _, matches, _)| matches.iter().cloned())
                .collect(),
        )
        .into_iter();
        let rounds = rounds
            .into_iter()
            .zip(counts)
            .map(|((summary, folded, _, byes), count)| RecordedRound {
                summary,
                folded,
                matches: listed.by_ref().take(count).collect(),
                byes,
            })
            .collect();
        let to_unpair = self
            .rounds_to_unpair(division.phase)
            .into_iter()
            .find(|to_unpair| to_unpair.division == division);
        let to_change = self
            .rounds_to_change(of, current)
            .into_iter()
            .find(|to_change| to_change.division == division);
        Some(DivisionRounds {
            rounds,
            current,
            to_pair,
            to_unpair,
            to_change,
            with_stage,
        })
    }

    /// The list of rounds of the matches of `of` showing the round the operator `chose`, or the
    /// current round, or else the matches a result typed in `entry` fits, see
    /// [`Self::read_entered`]: nothing typed, or only spaces, shows the round. `None` before the
    /// start of the phase.
    pub fn rounds_view(
        &self,
        of: MatchesOf,
        chosen: Option<NonZeroU32>,
        entry: &str,
    ) -> Option<RoundsView> {
        let rounds = self.rounds(of);
        let to_pair: Vec<_> = self
            .rounds_to_pair(of.phase)
            .into_iter()
            .filter(|to_pair| {
                of.division
                    .is_none_or(|division| to_pair.division.division == division)
            })
            .collect();
        let current = match rounds
            .iter()
            .find(|summary| summary.open > 0)
            .or(rounds.last())
        {
            Some(summary) => summary.round,
            // nothing paired yet
            None => to_pair.first()?.round,
        };
        let position = |round| rounds.iter().position(|summary| summary.round == round);
        // a round that no longer exists, e.g. after an undo, falls back to the current one
        let shown = chosen
            .filter(|round| position(*round).is_some())
            .unwrap_or(current);
        let at = |offset| {
            position(shown)
                .and_then(|position| position.checked_add_signed(offset))
                .and_then(|position| rounds.get(position))
                .map(|summary| summary.round)
        };
        let (previous, next) = (at(-1), at(1));
        let finished = rounds.iter().all(|summary| summary.open == 0);
        let entry = entry.trim();
        let entered = (!finished && !entry.is_empty()).then(|| self.read_entered(of, entry));
        let current_round = self.round(of, current);
        let draws = current_round.as_ref().is_some_and(|round| round.draws);
        let scores = current_round
            .as_ref()
            .is_some_and(|round| round.matches.iter().any(|row| row.details));
        let (rows, byes, entry) = match entered {
            Some(Entered {
                found,
                report,
                warnings,
            }) => (
                found,
                Vec::new(),
                Some(TypedEntry {
                    text: entry.to_owned(),
                    report,
                    warnings,
                }),
            ),
            None => {
                let round = if shown == current {
                    current_round
                } else {
                    self.round(of, shown)
                };
                let (matches, byes) = round
                    .map(|round| (round.matches, round.byes))
                    .unwrap_or_default();
                (matches, byes, None)
            }
        };
        let with_round = entry.is_some();
        let with_stage = rows.iter().any(|row| row.stage.is_some());
        let matches = listed(rows);
        let to_unpair = self
            .rounds_to_unpair(of.phase)
            .into_iter()
            .filter(|to_unpair| {
                of.division
                    .is_none_or(|division| to_unpair.division.division == division)
            })
            // a round no pairing was found for is none of `rounds`, so it goes with the last
            .filter(|to_unpair| {
                to_unpair.round == shown || (next.is_none() && position(to_unpair.round).is_none())
            })
            .collect();
        let to_change = self.rounds_to_change(of, shown);
        Some(RoundsView {
            rounds,
            to_pair,
            to_unpair,
            to_change,
            current,
            shown,
            previous,
            next,
            draws,
            scores,
            finished,
            entry,
            matches,
            byes,
            with_round,
            with_stage,
        })
    }

    /// The matches of `of` that can be played now, in the order they were scheduled: those without
    /// a result that are the next match of each of their entrants, the first scheduled of the
    /// earliest round they still have to play in, so that one with a catch-up besides its match of
    /// a round plays one after the other. None before the start of the phase.
    pub fn playable(&self, of: MatchesOf) -> Vec<MatchRow> {
        self.divisions_of(of)
            .into_iter()
            .flat_map(|(index, division)| self.playable_in(of.phase, index, division))
            .collect()
    }

    /// The matches of `division`, the division `index` of the phase `phase`, that can be played
    /// now, see [`Self::playable`].
    pub(super) fn playable_in(
        &self,
        phase: PhaseId,
        index: usize,
        division: &Division,
    ) -> Vec<MatchRow> {
        let next = next_matches(division);
        division
            .data()
            .matches()
            .values()
            .filter(|r#match| is_next(division, &next, r#match))
            .map(|r#match| self.match_row(phase, index, division, r#match))
            .collect()
    }

    /// The overall standings of the phase `phase`, of all its divisions, each row with its overall
    /// rank and its division, see [`Phase::standings`](tournament_engine::Phase::standings); those
    /// of its division if it has one. `None` before the start of the phase.
    pub fn overall_standings(&self, phase: PhaseId) -> Option<Standings> {
        let of = self.phase(phase)?;
        let standings = of.standings();
        let rows = standings
            .iter()
            .map(|row| (row.division(), row.in_division(), row.rank()))
            .collect();
        self.standings_of(phase, rows, Table::Division, true)
    }

    /// The standings of the division `of`, with the columns the standings of a division show, see
    /// [`Phase::shown`](tournament_engine::Phase::shown); `None` before the start of its phase.
    pub fn standings(&self, of: DivisionRef) -> Option<Standings> {
        let division = self.division(of)?;
        let standings = division.standings();
        let rows = standings
            .iter()
            .map(|&standing| (of.division, standing, standing.rank()))
            .collect();
        let medals = self
            .phase(of.phase)
            .is_some_and(|phase| !side_by_side(phase));
        self.standings_of(of.phase, rows, Table::Division, medals)
    }

    /// For each place (unique rank) in the parallel divisions of the phase `phase` that a cut of
    /// a source of another phase goes through, the rows of that place in their divisions, by
    /// their overall standings, with the columns of the metrics the phase compares across
    /// divisions by: e.g. "the third places compared", where the best two of three go on. Empty
    /// for a phase of one division or of levels, and before its start.
    pub fn compared(&self, phase: PhaseId) -> Vec<view::Compared> {
        let Some(of) = self.phase(phase) else {
            return Vec::new();
        };
        if !side_by_side(of) {
            return Vec::new();
        }
        let compared = self.compared_places(phase);
        let standings = of.standings();
        let mut by_rank: BTreeMap<NonZeroU32, Vec<_>> = BTreeMap::new();
        for row in standings.iter() {
            by_rank
                .entry(row.in_division().unique_rank())
                .or_default()
                .push((row.division(), row.in_division(), row.rank()));
        }
        by_rank
            .into_iter()
            .filter(|(rank, _)| compared.contains(rank))
            .filter_map(|(rank, rows)| {
                let standings = self.standings_of(phase, rows, Table::Across, false)?;
                Some(view::Compared {
                    rank,
                    columns: standings.columns,
                    rows: standings.rows,
                })
            })
            .collect()
    }

    /// The standings of `rows` of the phase `phase`, each its division, its row in the division's
    /// standings and the rank shown, with the columns `table` shows, see [`Phase::shown`], and
    /// the medals if `medals`; `None` before the start of the phase.
    ///
    /// [`Phase::shown`]: tournament_engine::Phase::shown
    fn standings_of(
        &self,
        phase: PhaseId,
        rows: Vec<(usize, Standing, NonZeroU32)>,
        table: Table,
        medals: bool,
    ) -> Option<Standings> {
        let of = self.phase(phase)?;
        of.divisions().first()?;
        let advancing = self.advancing(phase);
        // a medal is one of the competition, by the place there
        let medal_of = medals_by_place(&self.competition().ranking());
        let ranked_by: Vec<&str> = of
            .rule(table)
            .into_iter()
            .filter(|(_, why)| matches!(why, Rule::RankedBy(_)))
            .map(|(metric, _)| metric)
            .collect();
        let columns = of.shown(table);
        let finished = of.is_finished();
        let places: Vec<NonZeroU32> = rows
            .iter()
            .map(|(_, standing, _)| standing.unique_rank())
            .collect();
        let mut standings = Standings {
            columns: columns
                .iter()
                .map(|column| {
                    let metric = column.metric();
                    Column {
                        metric: metric.id(),
                        calculator: of
                            .plugins()
                            .metrics()
                            .iter()
                            .find(|calculator| calculator.metric() == metric)
                            .map_or(metric.id(), |calculator| {
                                plugin_factory::id_of(&**calculator)
                            }),
                        header: metric
                            .column()
                            .map_or(metric.label(), |column| column.header()),
                        label: metric.label(),
                        description: metric.description(),
                        ranks: matches!(column, ShownColumn::Criterion(..))
                            || ranked_by.contains(&metric.id()),
                        criterion: match column {
                            ShownColumn::Criterion(id, column) => Some(CriterionTexts {
                                id,
                                header: column.header().clone(),
                                label: column.label().clone(),
                            }),
                            ShownColumn::Metric(_) => None,
                        },
                    }
                })
                .collect(),
            rows: rows
                .into_iter()
                .map(|(index, standing, rank)| {
                    let division = &of.divisions()[index];
                    let ranking = standing.ranking();
                    let advances = advancing(ranking.id());
                    StandingRow {
                        rank,
                        division: index,
                        entrants: self.team(division.data(), &[ranking.id()]),
                        played: ranking.played_matches().len(),
                        cells: columns
                            .iter()
                            .map(|column| {
                                Some(standing_cell(
                                    division,
                                    ranking,
                                    column.cell(ranking, division.data())?,
                                ))
                            })
                            .collect(),
                        medal: (medals && finished && advances.is_none())
                            .then(|| medal_of.get(&(phase, ranking.id())).copied())
                            .flatten(),
                        advances,
                        withdrawn: division.data().is_withdrawn(ranking.id()),
                        cut: None,
                    }
                })
                .collect(),
        };
        cut(&mut standings.rows, &places);
        Some(standings)
    }

    pub(super) fn entrant_row(&self, id: &EntrantId) -> EntrantRow {
        EntrantRow {
            id: *id,
            name: self.people.name(id).map(str::to_owned),
            rating: self.people.rating(id),
        }
    }

    pub(super) fn team(&self, division: &DivisionData, rankings: &[RankingId]) -> Vec<EntrantRow> {
        rankings
            .iter()
            .flat_map(|id| division.rankings()[id].entrants())
            .map(|id| self.entrant_row(id))
            .collect()
    }

    /// The row of `r#match`, a match of `division`, the division `index` of the phase `phase`.
    pub(super) fn match_row(
        &self,
        phase: PhaseId,
        index: usize,
        division: &Division,
        r#match: &Match,
    ) -> MatchRow {
        let data = division.data();
        let root = division.match_format().template(data, r#match).root;
        MatchRow {
            phase,
            division: index,
            id: r#match.id(),
            number: number(r#match),
            round: r#match.round(),
            stage: stage(division, r#match.annotations()),
            a: self.team(data, r#match.team_a()),
            b: self.team(data, r#match.team_b()),
            sides_have_roles: division.sides_have_roles(r#match),
            points_before: points_before(division, r#match),
            result: r#match.result(),
            draws: division.format().allows_draws(),
            forfeit: r#match.decision().is_some_and(Decision::is_forfeit),
            lost_by: lost_by(data, r#match),
            scores: view::scores(&root, r#match),
            parts_won: view::parts_won(&root, r#match),
            details: !root.fields.is_empty() || !matches!(root.parts, Parts::None),
            catch_up: r#match.is_catch_up(),
            playing: self.competition().is_playing(phase, r#match.id()),
            place: self
                .competition()
                .place_of(phase, r#match.id())
                .map(str::to_owned),
        }
    }
}

/// The points of each side of `match` of `division` before its round, see
/// [`MatchRow::points_before`].
fn points_before(division: &Division, r#match: &Match) -> Option<Sides<Score>> {
    let round = r#match.round();
    if round == NonZeroU32::MIN || !division.format().pairs_when_asked() {
        return None;
    }
    let of = |rankings: &[RankingId]| -> Option<Score> {
        rankings
            .iter()
            .map(|id| {
                let points = division.data().rankings()[id].metric::<PointsByRound>()?;
                Some(points.before(round))
            })
            .sum()
    };
    Some(Sides::new(of(r#match.team_a())?, of(r#match.team_b())?))
}

/// Why each side of `match` of `data` lost it by not being there, see [`MatchRow::lost_by`].
pub(super) fn lost_by(data: &DivisionData, r#match: &Match) -> Sides<Option<LostBy>> {
    if !data.is_decided_by_absence(r#match) {
        return Sides::default();
    }
    let round = r#match.round();
    Sides::from_fn(|team| {
        r#match
            .rankings_of(team)
            .iter()
            .filter(|ranking| data.absence_of(**ranking, round).is_some())
            .map(|ranking| {
                if withdrawn_from(data, *ranking, round) {
                    LostBy::Withdrawal
                } else {
                    LostBy::Absence
                }
            })
            .min()
    })
}

/// Whether `ranking` of `data` is withdrawn from `round`: its withdrawal covers the round.
pub(super) fn withdrawn_from(data: &DivisionData, ranking: RankingId, round: NonZeroU32) -> bool {
    data.withdrawals()
        .iter()
        .any(|withdrawal| withdrawal.ranking() == ranking && withdrawal.covers(round))
}

/// `teams` in the order of the names of their entrants, which tied teams are in no order of their
/// own.
pub(super) fn by_names(mut teams: Vec<Vec<EntrantRow>>) -> Vec<Vec<EntrantRow>> {
    teams.sort_by_cached_key(|team| {
        team.iter()
            .map(|entrant| entrant.name.as_deref().map(str::to_lowercase))
            .collect::<Vec<_>>()
    });
    teams
}

/// `rows` as a list of matches, in their order: each without a result with the next one without
/// after it, or else before it.
pub(super) fn listed(rows: Vec<MatchRow>) -> Vec<ListedMatch> {
    let open: Vec<_> = rows
        .iter()
        .filter(|row| row.result.is_none())
        .map(|row| row.id)
        .collect();
    let next_open = |row: &MatchRow| {
        let position = open.iter().position(|open| *open == row.id)?;
        open[position + 1..]
            .iter()
            .chain(&open[..position])
            .next()
            .copied()
    };
    rows.into_iter()
        .map(|row| ListedMatch {
            next_open: next_open(&row),
            row,
        })
        .collect()
}

/// The number of `r#match`, as [`MatchRow::number`] shows it.
pub(super) fn number(r#match: &Match) -> usize {
    usize::try_from(r#match.number().get()).expect("a number of a match fits a usize")
}

/// `cell` of `ranking` as the standings show it: a [`Cell::Round`] by the stage of the ranking's
/// match or bye in it, where the format names one.
fn standing_cell(division: &Division, ranking: &Ranking, cell: Cell) -> StandingCell {
    let Cell::Round(round) = cell else {
        return StandingCell::Metric(cell);
    };
    let data = division.data();
    let matches = ranking
        .played_matches()
        .iter()
        .filter_map(|id| data.matches().get(id))
        .filter(|r#match| r#match.round() == round)
        .map(Match::annotations);
    let byes = data
        .byes()
        .values()
        .filter(|bye| bye.ranking() == ranking.id() && bye.round() == round)
        .map(Bye::annotations);
    match matches
        .chain(byes)
        .next()
        .and_then(|annotations| stage(division, annotations))
    {
        Some(stage) => StandingCell::Stage(stage),
        None => StandingCell::Metric(cell),
    }
}

/// The stage the format of `division` names a match or a bye with `annotations` by.
pub(super) fn stage(division: &Division, annotations: &TypeMap) -> Option<StageName> {
    let format = division.format();
    Some(StageName {
        format: plugin_factory::id_of(format),
        stage: format.stage(annotations)?,
    })
}

/// The format of a match or a bye and the stage it names it by.
type FormatStage<'a> = (&'a dyn PhaseFormat, Option<Stage>);

/// The stage naming a round whose matches and byes are of `stages`, each with its format: the one
/// stage they all are, or what the format says if they all are of one and the same format, and
/// else the distinct stages they are (see [`RoundSummary::stages`]); neither if one has no stage
/// or they are of different formats.
fn round_stage(stages: &[FormatStage]) -> (Option<StageName>, Vec<StageName>) {
    let Some((format, _)) = stages.first() else {
        return (None, Vec::new());
    };
    let id = plugin_factory::id_of(*format);
    let mut distinct: Vec<Stage> = Vec::new();
    for (other, stage) in stages {
        let Some(stage) = stage.clone() else {
            return (None, Vec::new());
        };
        if plugin_factory::id_of(*other) != id {
            return (None, Vec::new());
        }
        if !distinct.contains(&stage) {
            distinct.push(stage);
        }
    }
    let named = |stage| StageName { format: id, stage };
    match format.round_stage(&distinct) {
        Some(stage) => (Some(named(stage)), Vec::new()),
        None => (None, distinct.into_iter().map(named).collect()),
    }
}

/// Draws the [`Cut`]s below `rows`, whose places in their divisions are `places`: below the last
/// of each run of rows going on alike.
fn cut(rows: &mut [StandingRow], places: &[NonZeroU32]) {
    let mut from = 0;
    for index in 0..rows.len() {
        let advances = rows[index].advances;
        if index > 0 && advances != rows[index - 1].advances {
            from = index;
        }
        let Some(advance) = advances else {
            continue;
        };
        if rows
            .get(index + 1)
            .is_none_or(|next| next.advances != advances)
        {
            let last = &rows[index];
            let below_by_lot = if last.played == 0 {
                Vec::new()
            } else {
                rows[index + 1..]
                    .iter()
                    .take_while(|row| row.division == last.division && row.rank == last.rank)
                    .map(|row| row.entrants.clone())
                    .collect()
            };
            rows[index].cut = Some(Cut {
                to: advance.to,
                how: advance.how,
                from: places[from],
                through: places[index],
                below_by_lot,
            });
        }
    }
}
