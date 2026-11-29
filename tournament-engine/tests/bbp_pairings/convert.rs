//! A tournament of a TRF file as a competition, and back: TRF → Competition through the
//! transitions an operator's actions append, Competition → TRF from what the phase played.

use std::num::NonZeroU32;

use tournament_engine::{
    AddEntrant, AddPhase, Competition, CompetitionStateMachine, Division, Entrant, EntrantId,
    EntryMeta, MatchResult, PhaseId, PhasePlugins, PhasePluginsBuilder, RankingId,
    ReportMatchResult, Sides, StartCompetition,
    plugin_factory::downcast_ref,
    plugins::{
        metrics_calculator::{MorePoints, PointsCalculator, WinsDrawsLossesCalculator},
        phase_format::{GivenRounds, Pairings, PhaseFormat},
    },
    trf::{Absence, Game, History, Player, Round, Scoring, Unpaired},
    uuid::Uuid,
};
use vec1::vec1;

/// The phase of a converted competition, its only one.
pub fn phase() -> PhaseId {
    PhaseId::new(Uuid::from_u128(0xbb9))
}

/// The competition of the tournament `history`: an entrant per player, by their ids, a phase of
/// [`GivenRounds`] of its rounds around `inner`, scored by its scoring, the start ordering the
/// entrants by starting number, and the result of each game reported, round by round.
///
/// # Panics
/// If the history holds what a competition cannot yet: a game not played (a forfeit), one not
/// rated, a player not paired other than for the pairing-allocated bye, points for a loss, a
/// forfeit loss or a zero-point bye, or a game without colours. Or if `inner` needs metrics
/// besides the points and the wins, draws and losses.
pub fn competition_of(history: &History, inner: Box<dyn PhaseFormat>) -> CompetitionStateMachine {
    for (number, round) in (1..).zip(&history.rounds) {
        let absent = round
            .unpaired
            .iter()
            .find(|unpaired| unpaired.absence != Absence::PairingAllocatedBye);
        assert_eq!(absent, None, "round {number}: a player not paired (#65)");
    }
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
        AddPhase::new(phase(), plugins(format, &history.scoring)).into(),
    );
    let order = history.players.iter().map(|player| vec1![player.id]);
    apply(&mut machine, StartCompetition::new(order.collect()).into());
    for (number, round) in (1..).zip(&history.rounds) {
        let division = division(machine.current());
        let round_number = NonZeroU32::new(number).expect("from 1");
        let entrant = |ranking: &RankingId| division.data().rankings()[ranking].entrants()[0];
        let mut reports = Vec::new();
        for game in &round.games {
            let Some(decision) = &game.outcome else {
                continue;
            };
            assert_ne!(
                decision.result(),
                MatchResult::DoubleForfeit,
                "round {number}: a double forfeit (#65)"
            );
            assert_eq!(
                decision.reason(),
                None,
                "round {number}: {decision:?} (#65)"
            );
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
        for report in reports {
            apply(&mut machine, report.into());
        }
    }
    machine
}

/// The plugins of a phase of `format` scored by `scoring`, ranked by points.
pub fn plugins(format: impl PhaseFormat, scoring: &Scoring) -> PhasePlugins {
    let Scoring {
        win,
        draw,
        pairing_allocated_bye,
        ..
    } = *scoring;
    assert_eq!(
        Scoring {
            win,
            draw,
            pairing_allocated_bye,
            ..Scoring::default()
        },
        *scoring,
        "points a competition cannot give yet (#65)"
    );
    PhasePluginsBuilder::new()
        .format(format)
        .add_ranking(MorePoints)
        .add_metric(WinsDrawsLossesCalculator)
        .add_metric(PointsCalculator::new(win, draw).with_points_for_bye(pairing_allocated_bye))
        .build()
        .expect("the plugins are ordered")
}

/// The pairings of `round`: its games, white as side A, and its pairing-allocated bye; not who
/// asked for a bye or was absent.
///
/// # Panics
/// If a game has no colours.
pub fn pairings_of(round: &Round) -> Pairings {
    Pairings {
        matches: round
            .games
            .iter()
            .map(|game| {
                assert!(game.coloured, "a game without colours");
                Sides::new(vec1![game.sides.a], vec1![game.sides.b])
            })
            .collect(),
        byes: round
            .unpaired
            .iter()
            .filter(|unpaired| unpaired.absence == Absence::PairingAllocatedBye)
            .map(|unpaired| unpaired.player)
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
/// their initial unique ranks, numbered from 1, the matches of each round with side A white and
/// their results, the byes as pairing-allocated byes, and the points of the phase's
/// [`PointsCalculator`]. The number of rounds and the initial colour are not known.
///
/// # Panics
/// If a side of a match is not a single entrant.
pub fn history_of(competition: &Competition) -> History {
    let division = division(competition);
    let data = division.data();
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
                        coloured: true,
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
                    absence: Absence::PairingAllocatedBye,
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
        total_rounds: None,
        first_colour: None,
    }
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
        pairing_allocated_bye: points.points_for_bye(),
        ..Scoring::default()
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
