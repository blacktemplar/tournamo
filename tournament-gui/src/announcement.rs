//! What the operator is told was done: an entrant added, removed or renamed, the phase added or
//! changed, the start, a result reported or reopened, and what undo and redo walked through. It is
//! shown in a live region, so that a screen reader says it too.

use tournament_app::{
    i18n::{Translator, capitalized},
    view::{
        AbsenceRow, Action, BracketMove, Edited, EntrantRow, Finished, MovedTo, PairedRound,
        PhaseName, Reopened, Reported, RoundOf, Started,
    },
};

use crate::{
    absences::{absence_text, rounds_text},
    i18n::t,
    result_text, result_with_scores, team_name, winners_text,
};

/// Something done that the operator is told about, kept as data so that it is said again in
/// another language when that is chosen.
#[derive(Debug, Clone, PartialEq)]
pub enum Announcement {
    AddedEntrant(EntrantRow),
    /// Entrants added at once, e.g. from a list pasted, by their number.
    AddedEntrants(usize),
    RemovedEntrant(EntrantRow),
    /// An entrant renamed, as it was and as it is.
    RenamedEntrant(EntrantRow, EntrantRow),
    AddedPhase,
    /// The phases set up together saved, as many as there are now.
    SavedPhases(usize),
    /// The phase changed, with the number of matches that have a result after the change.
    EditedPhase(usize),
    /// The start, with what it scheduled.
    Started(Started),
    /// A phase removed.
    RemovedPhase,
    /// A phase started on its own, as it is called, with what it scheduled.
    StartedPhase(Option<PhaseName>, Started),
    /// The start of the competition undone, see
    /// [`Session::unstart_phase`](tournament_app::session::Session::unstart_phase).
    Unstarted,
    /// The start of a later phase undone, as it is called.
    UnstartedPhase(PhaseName),
    /// A result reported, with the heading of the division of its match where its phase has
    /// several, and the name of its phase.
    Reported(Reported, Option<String>, Option<PhaseName>),
    Reopened(Reopened),
    /// A result edited.
    Edited(Edited),
    /// A team marked absent, see
    /// [`Session::mark_absent`](tournament_app::session::Session::mark_absent).
    MarkedAbsent(AbsenceRow),
    /// An absence taken back, as it was.
    TookBackAbsence(AbsenceRow),
    /// An absence changed, as it is now.
    ChangedAbsence(AbsenceRow),
    /// An entrant withdrawn, see
    /// [`Session::withdraw`](tournament_app::session::Session::withdraw).
    Withdrew(EntrantRow),
    /// The withdrawal of an entrant taken back.
    Reinstated(EntrantRow),
    /// An entrant arriving late added to a phase, see
    /// [`Session::add_late_entrant`](tournament_app::session::Session::add_late_entrant), with the
    /// heading of the division they joined where the phase has several.
    JoinedLate(EntrantRow, Option<String>),
    /// A round paired, see [`Session::pair_round`](tournament_app::session::Session::pair_round),
    /// with the heading of its division where the phase has several.
    PairedRound(PairedRound, Option<String>),
    /// The pairing of a round undone, see
    /// [`Session::unpair_round`](tournament_app::session::Session::unpair_round), with the heading
    /// of its division where the phase has several.
    UnpairedRound(RoundOf, Option<String>),
    /// The matches of a round changed by hand, see
    /// [`Session::change_round`](tournament_app::session::Session::change_round), with the heading
    /// of its division where the phase has several.
    ChangedRound(RoundOf, Option<String>),
    /// Courts or tables listed, at least one, by their names.
    AddedPlaces(Vec<String>),
    /// A court or table removed from the list.
    RemovedPlace(String),
    /// Whether a round is played at once from now on, or one match after another.
    PlaysRoundAtOnce(bool),
    /// The match of this number started or moved, to the court or table of this name if it is at
    /// one.
    StartedMatch(usize, Option<String>),
    /// The start of the match of this number taken back.
    TookBackStart(usize),
    Undone(Action),
    Redone(Action),
    /// A table copied as text.
    Copied,
    /// A competition created, under its name.
    Created(String),
    /// A competition imported, under the name it was given.
    Imported(String),
    /// What followed a change of a form, as it says it, see
    /// [`FormView::followed`](tournament_app::form::FormView::followed).
    Followed(String),
}

impl Announcement {
    /// What it says in the language of `tr`.
    pub fn text(&self, tr: &Translator) -> String {
        let entrant = |entrant: &EntrantRow| team_name(tr, std::slice::from_ref(entrant));
        match self {
            Self::AddedEntrant(added) => {
                t!(tr, "announce-added-entrant", name = entrant(added))
            }
            Self::AddedEntrants(count) => t!(tr, "announce-added-entrants", count = *count),
            Self::RemovedEntrant(removed) => {
                t!(tr, "announce-removed-entrant", name = entrant(removed))
            }
            Self::RenamedEntrant(was, is) => t!(
                tr,
                "announce-renamed-entrant",
                name = entrant(was),
                new_name = entrant(is),
            ),
            Self::AddedPhase => tr.get("announce-added-phase"),
            Self::SavedPhases(count) => t!(tr, "announce-saved-phases", count = *count),
            Self::EditedPhase(results) => {
                let mut sentences = vec![tr.get("announce-edited-phase")];
                if *results > 0 {
                    sentences.push(t!(tr, "announce-results-stay", count = *results));
                }
                sentences.join(" ")
            }
            Self::Started(started) => with_pairing(
                tr,
                t!(tr, "announce-started", count = started.matches),
                started,
            ),
            Self::RemovedPhase => tr.get("announce-removed-phase"),
            Self::StartedPhase(phase, started) => with_pairing(
                tr,
                t!(
                    tr,
                    "announce-started-phase",
                    phase = phase
                        .as_ref()
                        .map(|phase| tr.phase_name(phase))
                        .unwrap_or_default(),
                    count = started.matches,
                ),
                started,
            ),
            Self::Unstarted => tr.get("announce-unstarted"),
            Self::UnstartedPhase(phase) => {
                t!(tr, "announce-unstarted-phase", phase = tr.phase_name(phase))
            }
            Self::Reported(reported, division, phase) => {
                let row = &reported.row;
                let mut sentences = vec![t!(
                    tr,
                    "announce-reported",
                    number = row.number,
                    result = result_with_scores(tr, row).unwrap_or_default(),
                )];
                // what a place is of, where that is not the whole competition
                let place_in = division.clone().or_else(|| {
                    let phase = phase.as_ref().filter(|_| reported.several_phases)?;
                    Some(tr.phase_name(phase))
                });
                sentences.extend(
                    reported
                        .moves
                        .iter()
                        .map(|moved| move_text(tr, moved, place_in.as_deref())),
                );
                if reported.new_matches > 0 {
                    sentences.push(t!(tr, "announce-new-matches", count = reported.new_matches));
                }
                match (reported.finished, reported.to_pair, division) {
                    (Some(Finished::Round(round)), Some(next), None) => sentences.push(t!(
                        tr,
                        "announce-round-finished-to-pair",
                        round = round.get(),
                        next = next.get(),
                    )),
                    (Some(Finished::Round(round)), Some(next), Some(division)) => {
                        sentences.push(t!(
                            tr,
                            "announce-round-finished-to-pair-in",
                            round = round.get(),
                            next = next.get(),
                            division = division.as_str(),
                        ));
                    }
                    (Some(Finished::Round(round)), None, None) => {
                        sentences.push(t!(tr, "announce-round-finished", round = round.get()));
                    }
                    (Some(Finished::Round(round)), None, Some(division)) => sentences.push(t!(
                        tr,
                        "announce-round-finished-in",
                        round = round.get(),
                        division = division.as_str(),
                    )),
                    (Some(Finished::Division), _, Some(division)) => sentences.push(t!(
                        tr,
                        "announce-division-finished",
                        division = division.as_str(),
                    )),
                    (_, Some(round), _) => {
                        sentences.push(t!(tr, "announce-round-to-pair", round = round.get()));
                    }
                    _ => {}
                }
                // the competition's winners say who won its last phase
                if reported.finished_phase && reported.winners.is_none() {
                    match (&reported.phase_winners, phase) {
                        (Some(winners), Some(phase)) => {
                            let teams: Vec<_> =
                                winners.iter().map(|team| team_name(tr, team)).collect();
                            sentences.push(t!(
                                tr,
                                "announce-phase-won",
                                count = teams.len(),
                                winners = teams.join(&tr.get("list-separator")),
                                phase = tr.phase_name(phase),
                            ));
                        }
                        _ => sentences.push(tr.get("announce-phase-finished")),
                    }
                }
                if let Some(winners) = &reported.winners {
                    sentences.push(tr.get("announce-all-finished"));
                    let names: Vec<Vec<Option<String>>> = winners
                        .iter()
                        .map(|team| team.iter().map(|entrant| entrant.name.clone()).collect())
                        .collect();
                    sentences.push(t!(
                        tr,
                        "announce-winners",
                        winners = capitalized(&winners_text(tr, &names)),
                    ));
                }
                sentences.join(" ")
            }
            Self::Reopened(reopened) => {
                let mut sentences = vec![t!(tr, "announce-reopened", number = reopened.row.number)];
                if reopened.unscheduled > 0 {
                    sentences.push(t!(tr, "announce-unscheduled", count = reopened.unscheduled));
                }
                sentences.join(" ")
            }
            Self::Edited(edited) => t!(
                tr,
                "announce-edited",
                number = edited.row.number,
                result = result_with_scores(tr, &edited.row).unwrap_or_default(),
            ),
            Self::MarkedAbsent(row) => {
                t!(
                    tr,
                    "announce-marked-absent",
                    absence = absence_text(tr, row)
                )
            }
            Self::TookBackAbsence(row) => t!(
                tr,
                "announce-took-back-absence",
                name = team_name(tr, &row.entrants)
            ),
            Self::ChangedAbsence(row) => {
                t!(
                    tr,
                    "announce-changed-absence",
                    absence = absence_text(tr, row)
                )
            }
            Self::Withdrew(withdrawn) => {
                t!(tr, "announce-withdrew", name = entrant(withdrawn))
            }
            Self::Reinstated(reinstated) => {
                t!(tr, "announce-reinstated", name = entrant(reinstated))
            }
            Self::JoinedLate(joined, None) => {
                t!(tr, "announce-joined-late", name = entrant(joined))
            }
            Self::JoinedLate(joined, Some(division)) => t!(
                tr,
                "announce-joined-late-in",
                name = entrant(joined),
                division = division.as_str()
            ),
            Self::PairedRound(paired, heading) => {
                let round = paired.round.get();
                match (paired.matches, heading) {
                    (0, _) => t!(tr, "no-pairing", round = round),
                    (count, None) => t!(tr, "announce-paired", round = round, count = count),
                    (count, Some(division)) => t!(
                        tr,
                        "announce-paired-in",
                        round = round,
                        division = division.as_str(),
                        count = count
                    ),
                }
            }
            Self::UnpairedRound(unpaired, None) => {
                t!(tr, "announce-unpaired", round = unpaired.round.get())
            }
            Self::UnpairedRound(unpaired, Some(division)) => t!(
                tr,
                "announce-unpaired-in",
                round = unpaired.round.get(),
                division = division.as_str()
            ),
            Self::ChangedRound(changed, None) => {
                t!(tr, "announce-changed-round", round = changed.round.get())
            }
            Self::ChangedRound(changed, Some(division)) => t!(
                tr,
                "announce-changed-round-in",
                round = changed.round.get(),
                division = division.as_str()
            ),
            Self::AddedPlaces(places) => match places.as_slice() {
                [first, .., last] => t!(
                    tr,
                    "announce-added-courts",
                    first = first.as_str(),
                    last = last.as_str()
                ),
                places => t!(tr, "announce-added-court", place = places.concat()),
            },
            Self::RemovedPlace(place) => {
                t!(tr, "announce-removed-court", place = place.as_str())
            }
            Self::PlaysRoundAtOnce(true) => tr.get("announce-round-at-once"),
            Self::PlaysRoundAtOnce(false) => tr.get("announce-one-after-another"),
            Self::StartedMatch(number, Some(place)) => t!(
                tr,
                "announce-sent-match",
                number = *number,
                place = place.as_str()
            ),
            Self::StartedMatch(number, None) => {
                t!(tr, "announce-started-match", number = *number)
            }
            Self::TookBackStart(number) => {
                t!(tr, "announce-took-back-start", number = *number)
            }
            Self::Undone(action) => t!(tr, "announce-undone", action = action_text(tr, action)),
            Self::Redone(action) => t!(tr, "announce-redone", action = action_text(tr, action)),
            Self::Copied => tr.get("announce-copied"),
            Self::Created(name) => t!(tr, "announce-created", name = name.as_str()),
            Self::Imported(name) => t!(tr, "announce-imported", name = name.as_str()),
            Self::Followed(said) => said.clone(),
        }
    }
}

/// `text`, that something started, then that its first round is to be paired where `started` says
/// so.
fn with_pairing(tr: &Translator, text: String, started: &Started) -> String {
    if started.to_pair {
        format!("{text} {}", tr.get("announce-pair-first-round"))
    } else {
        text
    }
}

/// What `action` was, as the object of a sentence, e.g. "adding Alice".
fn action_text(tr: &Translator, action: &Action) -> String {
    match action {
        Action::AddEntrant(entrant) => t!(
            tr,
            "action-add-entrant",
            name = team_name(tr, std::slice::from_ref(entrant)),
        ),
        Action::AddEntrants(entrants) => t!(tr, "action-add-entrants", count = entrants.len()),
        Action::RemoveEntrant(entrant) => t!(
            tr,
            "action-remove-entrant",
            name = team_name(tr, std::slice::from_ref(entrant)),
        ),
        Action::AddPhase(phase) => t!(tr, "action-add-phase", phase = tr.phase_name(phase)),
        Action::AddPhases(phases) => t!(tr, "action-add-phases", count = phases.len()),
        Action::EditPhase(phase) => t!(tr, "action-edit-phase", phase = tr.phase_name(phase)),
        Action::EditPhases(phases) => t!(tr, "action-edit-phases", count = phases.len()),
        Action::ChangePhases => tr.get("action-change-phases"),
        Action::RemovePhase(phase) => {
            t!(tr, "action-remove-phase", phase = tr.phase_name(phase))
        }
        Action::Start => tr.get("action-start"),
        Action::StartPhase(phase) => t!(tr, "action-start-phase", phase = tr.phase_name(phase)),
        Action::Unstart => tr.get("action-unstart"),
        Action::UnstartPhase(Some(phase)) => {
            t!(tr, "action-unstart-phase", phase = tr.phase_name(phase))
        }
        Action::UnstartPhase(None) => tr.get("action-unstart-removed-phase"),
        Action::Report(row) => t!(
            tr,
            "action-report",
            number = row.number,
            result = result_text(tr, row).unwrap_or_default(),
        ),
        // 0 stands for a match no longer there
        Action::Reopen(number) => t!(tr, "action-reopen", number = number.unwrap_or_default()),
        Action::EditResult(row) => t!(
            tr,
            "action-edit-result",
            number = row.as_ref().map_or(0, |row| row.number),
            result = row
                .as_ref()
                .and_then(|row| result_with_scores(tr, row))
                .unwrap_or_default(),
        ),
        Action::MarkAbsent(row) => t!(
            tr,
            "action-mark-absent",
            name = team_name(tr, &row.entrants),
            rounds = rounds_text(tr, row),
        ),
        Action::TakeBackAbsence(row) => t!(
            tr,
            "action-take-back-absence",
            name = team_name(tr, &row.entrants),
        ),
        Action::Withdraw(withdrawn) => t!(
            tr,
            "action-withdraw",
            name = team_name(tr, std::slice::from_ref(withdrawn)),
        ),
        Action::Reinstate(reinstated) => t!(
            tr,
            "action-reinstate",
            name = team_name(tr, std::slice::from_ref(reinstated)),
        ),
        Action::ChangeAbsence(row) => t!(
            tr,
            "action-change-absence",
            name = team_name(tr, &row.entrants),
            rounds = rounds_text(tr, row),
        ),
        Action::PairRound(_, round) => t!(tr, "action-pair-round", round = round.get()),
        Action::UnpairRound(_, round) => t!(tr, "action-unpair-round", round = round.get()),
        Action::ChangeRound(_, round) => t!(tr, "action-change-round", round = round.get()),
        Action::SetPlaces => tr.get("action-set-places"),
        Action::StartMatch { number, place } => {
            // 0 stands for a match no longer there
            let number = number.unwrap_or_default();
            match place {
                Some(place) => {
                    t!(
                        tr,
                        "action-send-match",
                        number = number,
                        place = place.as_str()
                    )
                }
                None => t!(tr, "action-start-match", number = number),
            }
        }
        Action::TakeBackStart(number) => t!(
            tr,
            "action-take-back-start",
            number = number.unwrap_or_default()
        ),
        Action::AddLateEntrant(joined) => t!(
            tr,
            "action-add-late-entrant",
            name = team_name(tr, std::slice::from_ref(joined)),
        ),
    }
}

/// What `moved` says of where a team of a bracket goes after the result of its match, a place as
/// one in `place_in`, if any.
fn move_text(tr: &Translator, moved: &BracketMove, place_in: Option<&str>) -> String {
    let team = team_name(tr, &moved.team);
    let stage = |stage: &Option<_>| stage.as_ref().map(|stage| tr.stage(stage));
    match &moved.to {
        MovedTo::Reaches(to) | MovedTo::PlaysNext(to) => match (stage(to), &moved.to) {
            (Some(stage), MovedTo::Reaches(_)) => {
                t!(tr, "announce-reaches", team = team, stage = stage)
            }
            (Some(stage), _) => t!(tr, "announce-plays-next", team = team, stage = stage),
            (None, _) => t!(tr, "announce-moves-on", team = team),
        },
        MovedTo::DropsToLosers => t!(tr, "announce-drops", team = team),
        MovedTo::Finishes(place) => match place_in {
            Some(whole) => t!(
                tr,
                "announce-finishes-in",
                team = team,
                place = place.get(),
                whole = whole,
            ),
            None => t!(tr, "announce-finishes", team = team, place = place.get()),
        },
        MovedTo::Out => t!(tr, "announce-out", team = team),
    }
}
