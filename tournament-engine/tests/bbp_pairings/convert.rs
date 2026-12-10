//! A tournament of a TRF file as a competition, and back: TRF → Competition through the
//! transitions an operator's actions append, Competition → TRF from what the phase played.

use std::num::NonZeroU32;

use tournament_engine::{
    AbsenceKind, AddEntrant, AddPhase, ByeKind, Competition, CompetitionStateMachine, Division,
    Entrant, EntrantId, EntryMeta, MarkAbsent, PhaseId, PhasePlugins, PhasePluginsBuilder,
    RankingId, ReportMatchResult, Sides, StartCompetition,
    plugin_factory::downcast_ref,
    plugins::{
        metrics_calculator::{
            MorePoints, PointsByRoundCalculator, PointsCalculator, WinsDrawsLossesCalculator,
        },
        phase_format::{Dutch, GivenRounds, Pairings, PhaseFormat},
    },
    trf::{Absence, Colour, Game, History, Player, Round, Scoring, Unpaired},
    uuid::Uuid,
};
use vec1::vec1;

use crate::chess::Chess;

/// The phase of a converted competition, its only one.
pub fn phase() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0xbb9))
}

/// The competition of the tournament `history`: an entrant per player, by their ids, a phase of
/// [`GivenRounds`] of its rounds around `inner`, scored by its scoring, the start ordering the
/// entrants by starting number, and round by round the result of each game reported, forfeits
/// too. Each player not paired in a round other than for the pairing-allocated bye is marked
/// absent from it with the bye they asked for, before the round is paired, so that `inner` pairs
/// it without them: before the last result that leads to it, that of the last round before it
/// with a result (a round without one leads to the next as soon as it is paired).
///
/// A round paired at the start, the first and each after rounds without a result only, is paired
/// before anyone can be marked absent: `inner` pairs it with everyone, and those absent from it
/// are marked so once it is.
///
/// # Panics
/// If `inner` needs metrics besides the points, the points by round and the wins, draws and
/// losses, or if a round paired at the start pairs nobody.
pub fn competition_of(history: &History, inner: Box<dyn PhaseFormat>) -> CompetitionStateMachine {
    competition_with(history, inner, |plugins| plugins)
}

/// The competition of `history` (see [`competition_of`]) before the round after it, the players
/// of `absent` marked absent from that round with the bye they asked for, so that `inner` pairs it
/// without them: what a request for that round holds (see [`Request`](crate::request::Request)).
pub fn competition_for(
    history: &History,
    absent: &[Unpaired],
    inner: Box<dyn PhaseFormat>,
) -> CompetitionStateMachine {
    play(history, absent, inner, |plugins| plugins)
}

/// The competition of the tournament `history`, as [`competition_of`] makes it, its phase with the
/// plugins `more` adds to those of [`plugins`].
pub fn competition_with(
    history: &History,
    inner: Box<dyn PhaseFormat>,
    more: impl FnOnce(PhasePluginsBuilder) -> PhasePluginsBuilder,
) -> CompetitionStateMachine {
    play(history, &[], inner, more)
}

/// The competition of `history` as [`competition_with`] makes it, `next` absent from the round
/// after it.
fn play(
    history: &History,
    next: &[Unpaired],
    inner: Box<dyn PhaseFormat>,
    more: impl FnOnce(PhasePluginsBuilder) -> PhasePluginsBuilder,
) -> CompetitionStateMachine {
    let format = GivenRounds::new(inner, history.rounds.iter().map(pairings_of).collect());
    let mut machine = CompetitionStateMachine::default();
    let apply = |machine: &mut CompetitionStateMachine, transition| {
        machine
            .apply_new(transition, EntryMeta::default())
            .expect("the transition applies");
    };
    for player in &history.players {
        apply(
            &mut machine,
            AddEntrant::new(Entrant::new(player.id)).into(),
        );
    }
    apply(
        &mut machine,
        AddPhase::new(
            phase(),
            more(builder(format, &history.scoring))
                .build()
                .expect("the plugins are ordered"),
        )
        .into(),
    );
    let order = history.players.iter().map(|player| vec1![player.id]);
    apply(&mut machine, StartCompetition::new(order.collect()).into());
    let ranking_of: Vec<(EntrantId, RankingId)> = division(machine.current())
        .data()
        .rankings()
        .values()
        .map(|ranking| (ranking.entrants()[0], ranking.id()))
        .collect();
    // who is absent from the round at `index`, that after the history's of `next`
    let absences = |index: usize| -> Vec<MarkAbsent> {
        let unpaired = history
            .rounds
            .get(index)
            .map_or(next, |round| &round.unpaired[..]);
        let number = u32::try_from(index + 1)
            .ok()
            .and_then(NonZeroU32::new)
            .expect("fewer than 2^32 rounds");
        unpaired
            .iter()
            .filter_map(|unpaired| {
                let kind = kind_of(unpaired.absence)?;
                let (_, ranking) = ranking_of
                    .iter()
                    .find(|(player, _)| *player == unpaired.player)
                    .expect("a ranking of every player");
                let absence = tournament_engine::Absence::new(*ranking, number, Some(number), kind);
                Some(MarkAbsent::new(phase(), absence))
            })
            .collect()
    };
    // the index of the first round from `index` on with a result, else that of the round after
    // the history: the last round paired once the round before `index` is finished
    let paired_up_to = |index: usize| {
        (index..history.rounds.len())
            .find(|&index| {
                history.rounds[index]
                    .games
                    .iter()
                    .any(|game| game.outcome.is_some())
            })
            .unwrap_or(history.rounds.len())
    };
    let mut marked = paired_up_to(0) + 1;
    for absence in (0..marked).flat_map(absences) {
        apply(&mut machine, absence.into());
    }
    for (index, round) in history.rounds.iter().enumerate() {
        let division = division(machine.current());
        let round_number = u32::try_from(index + 1)
            .ok()
            .and_then(NonZeroU32::new)
            .expect("fewer than 2^32 rounds");
        let entrant = |ranking: &RankingId| division.data().rankings()[ranking].entrants()[0];
        let mut reports = Vec::new();
        for game in &round.games {
            let Some(decision) = &game.outcome else {
                continue;
            };
            let r#match = division
                .data()
                .matches()
                .values()
                .find(|m| {
                    m.round() == round_number
                        && entrant(&m.team_a()[0]) == game.sides.a
                        && entrant(&m.team_b()[0]) == game.sides.b
                })
                .expect("the given round is scheduled");
            reports.push(ReportMatchResult::new(
                phase(),
                r#match.id(),
                decision.clone(),
            ));
        }
        if !reports.is_empty() {
            // the rounds after are paired with the last result of this one
            let up_to = paired_up_to(index + 1);
            for absence in (marked..=up_to).flat_map(absences) {
                apply(&mut machine, absence.into());
            }
            marked = marked.max(up_to + 1);
        }
        for report in reports {
            apply(&mut machine, report.into());
        }
    }
    machine
}

/// The kind of absence of a player not paired for `absence`; `None` for the pairing-allocated
/// bye, which the format gives.
fn kind_of(absence: Absence) -> Option<AbsenceKind> {
    match absence {
        Absence::PairingAllocatedBye => None,
        Absence::FullPointBye => Some(AbsenceKind::FullPointBye),
        Absence::HalfPointBye => Some(AbsenceKind::HalfPointBye),
        Absence::ZeroPointBye => Some(AbsenceKind::ZeroPointBye),
        Absence::NotPaired => Some(AbsenceKind::Absent),
    }
}

/// What a bye of `kind` is in a tournament of games.
pub fn absence_of(kind: ByeKind) -> Absence {
    match kind {
        ByeKind::Allocated => Absence::PairingAllocatedBye,
        ByeKind::Absence(AbsenceKind::FullPointBye) => Absence::FullPointBye,
        ByeKind::Absence(AbsenceKind::HalfPointBye) => Absence::HalfPointBye,
        ByeKind::Absence(AbsenceKind::ZeroPointBye) => Absence::ZeroPointBye,
        ByeKind::Absence(AbsenceKind::Absent) => Absence::NotPaired,
    }
}

/// The plugins of a phase of `format` scored by `scoring`, ranked by points, its games played as
/// [`Chess`], side A white: a full-point bye is
/// worth a win, a half-point bye a draw, and a round absent from a zero-point bye, as in TRF.
pub fn plugins(format: impl PhaseFormat, scoring: &Scoring) -> PhasePlugins {
    builder(format, scoring)
        .build()
        .expect("the plugins are ordered")
}

/// The builder of [`plugins`].
fn builder(format: impl PhaseFormat, scoring: &Scoring) -> PhasePluginsBuilder {
    let Scoring {
        win,
        draw,
        loss,
        forfeit_loss,
        zero_point_bye,
        pairing_allocated_bye,
    } = *scoring;
    let points = PointsCalculator::new(win, draw)
        .with_points_for_bye(pairing_allocated_bye)
        .with_points_for_losses(loss, forfeit_loss)
        .with_points_for_absence(AbsenceKind::FullPointBye, win)
        .with_points_for_absence(AbsenceKind::HalfPointBye, draw)
        .with_points_for_absence(AbsenceKind::ZeroPointBye, zero_point_bye)
        .with_points_for_absence(AbsenceKind::Absent, zero_point_bye);
    PhasePluginsBuilder::new()
        .format(format)
        .match_format(Chess)
        .sides_have_roles(true)
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(points)
        .add_metric(PointsByRoundCalculator)
}

/// The pairings of `round`: its games, white as side A (a game without colours as listed, its sides
/// without roles), and its pairing-allocated bye; not who asked for a bye or was absent.
pub fn pairings_of(round: &Round) -> Pairings {
    Pairings {
        matches: round
            .games
            .iter()
            .map(|game| Sides::new(vec1![game.sides.a], vec1![game.sides.b]))
            .collect(),
        byes: round
            .unpaired
            .iter()
            .filter(|unpaired| unpaired.absence == Absence::PairingAllocatedBye)
            .map(|unpaired| unpaired.player)
            .collect(),
        without_roles: (0..round.games.len())
            .filter(|&index| !round.games[index].coloured)
            .collect(),
    }
}

/// The only division of the phase [`phase`] of `competition`.
pub fn division(competition: &Competition) -> &Division {
    let [division] = competition.phases()[&phase()].divisions() else {
        panic!("the phase is played in one division");
    };
    division
}

/// What the phase [`phase`] of `competition` played, as a tournament of games: the players by
/// their initial unique ranks, numbered from 1, the matches of each round with side A white where
/// their sides have roles and their results, the byes by their kind, a player with neither absent,
/// and the points of the phase's [`PointsCalculator`]; the number of rounds and the colour of the
/// top player in round 1 of its [`Dutch`] system, played on its own or inside [`GivenRounds`], if
/// it is played in one.
///
/// # Panics
/// If a side of a match is not a single entrant.
pub fn history_of(competition: &Competition) -> History {
    let division = division(competition);
    let data = division.data();
    let dutch = dutch_in(division);
    let players: Vec<Player> = data
        .rankings()
        .values()
        .map(|ranking| Player {
            id: ranking.entrants()[0],
            number: u16::try_from(ranking.initial_unique_rank().get()).expect("few players"),
        })
        .collect();
    let number = |id: EntrantId| {
        players
            .iter()
            .find(|player| player.id == id)
            .expect("a player")
            .number
    };
    let entrant = |ranking: &RankingId| {
        let entrants = data.rankings()[ranking].entrants();
        assert_eq!(entrants.len(), 1, "a ranking of a single player");
        entrants[0]
    };
    let rounds = data
        .matches()
        .values()
        .map(|m| m.round())
        .chain(data.byes().values().map(|bye| bye.round()))
        .max()
        .map_or(0, NonZeroU32::get);
    let rounds = (1..=rounds)
        .map(|round| {
            let mut games: Vec<Game> = data
                .matches()
                .values()
                .filter(|m| m.round().get() == round)
                .map(|m| {
                    let side = |team: &vec1::Vec1<_>| {
                        assert_eq!(team.len(), 1, "a side of a single player");
                        entrant(&team[0])
                    };
                    Game {
                        sides: Sides::new(side(m.team_a()), side(m.team_b())),
                        coloured: division.sides_have_roles(m),
                        outcome: m.decision().cloned(),
                    }
                })
                .collect();
            // as a file lists them, by the lower starting number of their players
            games.sort_by_key(|game| number(game.sides.a).min(number(game.sides.b)));
            let byes = data
                .byes()
                .values()
                .filter(|bye| bye.round().get() == round);
            let mut unpaired: Vec<Unpaired> = byes
                .map(|bye| Unpaired {
                    player: entrant(&bye.ranking()),
                    absence: absence_of(bye.kind()),
                })
                .collect();
            let paired = |id: EntrantId| {
                games
                    .iter()
                    .any(|game| game.sides.a == id || game.sides.b == id)
                    || unpaired.iter().any(|unpaired| unpaired.player == id)
            };
            let absent: Vec<Unpaired> = players
                .iter()
                .filter(|player| !paired(player.id))
                .map(|player| Unpaired {
                    player: player.id,
                    absence: Absence::NotPaired,
                })
                .collect();
            unpaired.extend(absent);
            unpaired.sort_by_key(|unpaired| number(unpaired.player));
            Round { games, unpaired }
        })
        .collect();
    History {
        players,
        rounds,
        scoring: scoring_of(division),
        total_rounds: dutch.map(Dutch::rounds),
        first_colour: dutch.map(|dutch| {
            if dutch.top_white_in(data) {
                Colour::White
            } else {
                Colour::Black
            }
        }),
    }
}

/// The Dutch system `division` is played in, on its own or inside [`GivenRounds`].
fn dutch_in(division: &Division) -> Option<&Dutch> {
    let format = division.format();
    downcast_ref::<Dutch, _>(format).or_else(|| {
        downcast_ref::<GivenRounds, _>(format)
            .and_then(|given| downcast_ref::<Dutch, _>(given.inner()))
    })
}

fn scoring_of(division: &Division) -> Scoring {
    let points = division
        .plugins()
        .metrics()
        .iter()
        .find_map(|calculator| downcast_ref::<PointsCalculator, _>(&**calculator))
        .expect("the phase calculates points");
    Scoring {
        win: points.points_for_win(),
        draw: points.points_for_draw(),
        loss: points.points_for_loss(),
        forfeit_loss: points.points_for_forfeit_loss(),
        zero_point_bye: points.points_for(ByeKind::Absence(AbsenceKind::ZeroPointBye)),
        pairing_allocated_bye: points.points_for_bye(),
    }
}

/// `pairings` in starting numbers, `white-black` and `bye <number>`, sorted.
pub fn describe(pairings: &Pairings, history: &History) -> String {
    let number = |id: &EntrantId| {
        history
            .players
            .iter()
            .find(|player| player.id == *id)
            .map_or(0, |player| player.number)
    };
    let mut games: Vec<(u16, u16)> = pairings
        .matches
        .iter()
        .map(|sides| (number(&sides.a[0]), number(&sides.b[0])))
        .collect();
    games.sort_unstable();
    let mut byes: Vec<u16> = pairings.byes.iter().map(number).collect();
    byes.sort_unstable();
    games
        .iter()
        .map(|(white, black)| format!("{white}-{black}"))
        .chain(byes.iter().map(|bye| format!("bye {bye}")))
        .collect::<Vec<_>>()
        .join(" ")
}
