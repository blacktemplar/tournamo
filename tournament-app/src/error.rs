//! Why a [`Session`](crate::session::Session) refused to do something. An action that fails leaves
//! the session unchanged.
//!
//! Each variant is something the operator is told, as a [`Message`] in the operator's language;
//! its `Display` says that message in English.

use std::{fmt::Display, num::NonZeroU32};

use plugin_factory::{config::ConfigError, draft::Issue};
use thiserror::Error;
use tournament_engine::{
    PhaseId, RankingId,
    plugins::{draw::DivisionOrder, template::TemplateError},
    transitions::{self as engine, CompetitionAlreadyStarted},
    undoable_state_machine::{StateMachineError, TransitionError},
};

use crate::{
    file::Format,
    i18n::{Arg, Message, Text, english},
    result_form::ScoresRefused,
    view::{EntrantRow, Left, Open, PhaseName, Plugin, Redraw, RoundsInTheWay, division_letter},
};

/// Why an entrant was not added.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum AddEntrantError {
    EmptyName,
    DuplicateName(String),
    /// The name is longer than [`MAX_NAME`](crate::session::MAX_NAME) characters.
    NameTooLong,
    /// A line pasted gives this after its name as its rating, which is no number, see
    /// [`Session::add_entrants`](crate::session::Session::add_entrants).
    NoRating(String),
    Started,
    /// The engine refused the entrant for a reason this crate does not know.
    Rejected(TransitionError),
}

/// A line of a list of entrants that was not added, see
/// [`Session::add_entrants`](crate::session::Session::add_entrants).
#[derive(Debug)]
pub struct RefusedLine {
    /// Its number, from 1, blank lines included.
    pub number: usize,
    /// The line, without the spaces around it.
    pub line: String,
    pub why: AddEntrantError,
}

impl Message for RefusedLine {
    fn text(&self) -> Text {
        Text::new("error-line-refused")
            .with("number", self.number)
            .with("line", self.line.as_str())
            .with("why", self.why.text())
    }
}

/// Why an entrant was not removed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum RemoveEntrantError {
    UnknownEntrant,
    Started,
    /// The engine refused the removal for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why an entrant was not renamed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum RenameEntrantError {
    UnknownEntrant,
    EmptyName,
    DuplicateName(String),
    /// The name is longer than [`MAX_NAME`](crate::session::MAX_NAME) characters.
    NameTooLong,
}

/// Why the rating of an entrant was not changed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum RateEntrantError {
    UnknownEntrant,
    /// What was typed as the rating is no number, see
    /// [`Session::enter_rating`](crate::session::Session::enter_rating).
    NoRating(String),
    /// The competition has started, which ordered the registration by the ratings.
    RegistrationClosed,
}

/// Why there is no draft of a phase played in a format.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum PhaseDraftError {
    /// No registered phase format has this id.
    UnknownFormat(String),
    /// The format offers an answer its own schema does not take.
    #[error(transparent)]
    Configuration(#[from] ConfigError),
}

/// Why the phases set up together were not saved, see
/// [`Session::save_phases`](crate::session::Session::save_phases); then no phase changed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum SavePhasesError {
    /// The competition has started, whose phases are changed one by one.
    Started,
    /// This phase cannot be played as its form stands; the form shows what to change.
    Invalid(PhaseName),
    /// The engine refused a phase for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why the phases of a template were not added, or not previewed; then none was added.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum AddTemplateError {
    /// The competition has a phase: a template sets up a competition without one.
    HasPhases,
    /// No registered template has this id.
    UnknownTemplate(String),
    /// The template does not expand into phases: a bug of the template.
    DoesNotExpand(TemplateError),
    #[error(transparent)]
    Save(#[from] SavePhasesError),
}

/// Why a phase was not added.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum AddPhaseError {
    /// No phase can be built from the draft: its plugins do not fit together, or miss something no
    /// implied plugin provides. What is wrong is what the [`FormView`](crate::form::FormView) of
    /// the draft shows at its fields, in the operator's language.
    Invalid(Vec<Issue>),
    /// A number typed into the [`PhaseForm`](crate::form::PhaseForm) was not taken.
    NotTaken,
    #[error(transparent)]
    Sources(#[from] SourcesError),
    /// The engine refused the phase for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why where a phase takes its entrants from was refused, as the
/// [`FormView`](crate::form::FormView) shows it too.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{}", english(self))]
pub enum SourcesError {
    /// The phase takes entrants from nowhere.
    NoSources,
    /// A place typed is not a place, see [`PhaseForm::enter_place`].
    ///
    /// [`PhaseForm::enter_place`]: crate::form::PhaseForm::enter_place
    NotTaken,
    /// A source ends before it starts.
    EmptyRange,
    /// A source takes a place another source takes: one of the same phase if `None`, else one of
    /// the phase named.
    Overlap(Option<PhaseName>),
    /// The competition has started, so a phase taking entrants from the registration alone would
    /// never start.
    RegistrationClosed,
    /// The sources send teams of different sizes, e.g. single entrants of the registration and
    /// pairs of a phase.
    MixedTeamSizes,
}

/// The competition has no phase yet.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub struct NoPhase;

/// Why the phase was not changed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum EditPhaseError {
    #[error(transparent)]
    NoPhase(#[from] NoPhase),
    /// No phase can be built from the draft, see [`AddPhaseError::Invalid`].
    Invalid(Vec<Issue>),
    /// A number typed into the [`PhaseForm`](crate::form::PhaseForm) was not taken.
    NotTaken,
    /// The edited phase does not fit the results of these matches, at least one, as they were
    /// reported: those of its own, e.g. since its format does not schedule them, first, then
    /// those of each later phase, e.g. since other entrants go on to it, in the order of the
    /// phases; reopening them allows the edit.
    ResultDoesNotFit(Vec<MatchesOfPhase>),
    #[error(transparent)]
    Sources(#[from] SourcesError),
    /// A phase that takes entrants from this one has started; undoing its start allows the edit.
    PhaseStarted(PhaseName),
    /// The entrants the edited phase started with cannot be formed into its teams.
    FieldDoesNotFit(Box<DoesNotFit>),
    /// The edited phase takes entrants from `unfinished`, which was not finished when it started;
    /// undoing its start allows the edit.
    SourceNotFinished {
        phase: PhaseName,
        unfinished: Box<PhaseName>,
    },
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and would not be there in the edited phase; their
    /// starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// The edited phase does not fit these rounds paired, e.g. one more than it plays; unpairing
    /// them allows the edit.
    PairedAfter(RoundsInTheWay),
    /// The matches of these rounds were changed by hand since, which does not fit
    /// the edited phase; if `unpair`, unpairing them allows it.
    ChangedByHand {
        rounds: RoundsInTheWay,
        unpair: bool,
    },
    /// Nothing is in the way, but these later phases, started, at least one, would start with other
    /// teams or matches, which was not agreed to: a question rather than a refusal, see
    /// [`Session::edit_phase_redrawing`](crate::session::Session::edit_phase_redrawing).
    Redraws(Vec<PhaseName>),
    /// The edited phase does not fit another change made after the phase was added.
    DoesNotFit(TransitionError),
}

/// The phase a setting of the whole competition does not fit, e.g. a match format allowing draws a
/// knockout, see [`PhasesForm::set_match_format`](crate::form::PhasesForm::set_match_format); then
/// no phase changed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub struct SettingDoesNotFit(pub PhaseName);

/// Matches of one phase, see [`EditPhaseError::ResultDoesNotFit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchesOfPhase {
    /// The phase, `None` for the phase edited.
    pub phase: Option<PhaseName>,
    /// The numbers of the matches (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending.
    pub numbers: Vec<usize>,
}

impl Message for MatchesOfPhase {
    fn text(&self) -> Text {
        let text = match &self.phase {
            None => Text::new("matches-of-edited-phase"),
            Some(phase) => Text::new("matches-of-later-phase").with("phase", phase.clone()),
        };
        text.with("count", self.numbers.len())
            .with("numbers", listed(&self.numbers))
    }
}

/// Why a phase did not start, or a warning about starting it, see
/// [`Session::start_phase_refusal`](crate::session::Session::start_phase_refusal).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum StartPhaseError {
    NoSuchPhase,
    Started,
    /// The phase takes entrants from the registration alone, so it starts with the competition.
    WithTheCompetition,
    CompetitionNotStarted,
    /// Phases the phase takes entrants from are not finished: each with what it has left to play.
    Waiting(Vec<(PhaseName, Open)>),
    /// The format of the phase needs at least this many entrants, more than its sources take.
    TooFewForFormat(usize),
    /// The groups (divisions) the phase is configured with need at least `needed` entrants, the
    /// entrants its format needs in each, more than its sources take.
    TooFewForDivisions {
        divisions: usize,
        needed: usize,
    },
    /// The entrants its sources take cannot be formed into its teams.
    FieldDoesNotFit(Box<DoesNotFit>),
    /// Not a refusal but a warning: the phase starts all the same. A cut of its sources goes
    /// through rows sharing a rank, so the lot decides who of them is taken.
    CutThroughTie(Vec<Tie>),
    /// The engine refused the start for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Rows of the standings of a phase sharing a rank that a cut between places goes through, see
/// [`StartPhaseError::CutThroughTie`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tie {
    /// The phase whose standings the rows are of.
    pub phase: PhaseName,
    /// The division of parallel divisions whose rows share `rank` in it, or `None` for rows
    /// sharing their overall rank.
    pub division: Option<usize>,
    pub rank: NonZeroU32,
    /// The teams of the rank before the cut, which the lot puts ahead.
    pub favoured: Vec<Vec<EntrantRow>>,
    /// The teams of the rank after the cut.
    pub others: Vec<Vec<EntrantRow>>,
}

/// Why a phase was not removed.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum RemovePhaseError {
    NoSuchPhase,
    Started,
    /// These phases take entrants from it.
    InUse(Vec<PhaseName>),
    /// The engine refused the removal for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why the start of a phase was not undone, see
/// [`Session::unstart_phase`](crate::session::Session::unstart_phase).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum UnstartPhaseError {
    NoSuchPhase,
    NotStarted,
    /// These phases, which undoing the start would unstart, have results.
    Played(Vec<PhaseName>),
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and of a phase it would unstart; their
    /// starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// These phases have started, taking entrants from a phase undoing the start would unstart.
    InUse(Vec<PhaseName>),
    /// These phases, started since, took whom the phase left after a correction, a
    /// withdrawal or an absence, and would start with others without its start.
    StartsOtherwise(Vec<PhaseName>),
    /// The engine refused the undo for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why the competition did not start.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum StartError {
    Started,
    #[error(transparent)]
    NoPhase(#[from] NoPhase),
    TooFewEntrants,
    /// The format of the phase needs at least this many entrants, as its `min_entrants` says.
    TooFewForFormat(usize),
    /// The groups (divisions) a phase is configured with need at least `needed` entrants, the
    /// entrants its format needs in each.
    TooFewForDivisions {
        divisions: usize,
        needed: usize,
    },
    /// The entrants of a phase starting with the competition cannot be formed into its teams.
    FieldDoesNotFit(Box<DoesNotFit>),
    /// The engine refused the start for a reason this crate does not know.
    Rejected(TransitionError),
}

/// The entrants a phase takes from its sources cannot be formed into its teams, e.g. an odd number
/// into pairs, see [`StartError::FieldDoesNotFit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoesNotFit {
    pub phase: PhaseName,
    /// How many come in: entrants, or teams of an earlier phase.
    pub entrants: usize,
    /// How the phase forms its teams.
    pub teams: Plugin,
}

impl Message for DoesNotFit {
    fn text(&self) -> Text {
        Text::new("error-field-does-not-fit")
            .with("phase", self.phase.clone())
            .with("count", self.entrants)
            .with("teams", self.teams)
    }
}

/// Why a result was not reported.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum ReportError {
    NotStarted,
    UnknownMatch,
    AlreadyFinished,
    DrawNotAllowed,
    /// A result entered that neither says nor suggests who won.
    Undecided,
    /// Something typed into the [`ResultForm`](crate::result_form::ResultForm) was not taken.
    NotTaken,
    /// The engine refused the result for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why a result entered as text was not reported, see
/// [`Session::report_entered`](crate::session::Session::report_entered).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum ReportEnteredError {
    /// Nothing was entered; an open match takes a draw if `draws`.
    Unreadable {
        draws: bool,
    },
    /// The number of a match was entered alone; the match takes a draw if `draws`.
    MissingResult {
        number: usize,
        draws: bool,
    },
    NoMatch(usize),
    AlreadyFinished(usize),
    /// No open match has an entrant whose name contains what was entered, which it holds as
    /// entered, without the spaces around it.
    NoNameFound(String),
    /// Open matches have an entrant whose name contains `name`, but not the match `number`.
    NotInMatch {
        name: String,
        number: usize,
    },
    /// The name entered fits the match `number` only as part of a longer name, while an entrant of
    /// that very name plays in the open match `elsewhere`, e.g. `max 1` for Maxi of match 1 while
    /// Max plays in match 2.
    NamedElsewhere {
        name: String,
        number: usize,
        elsewhere: usize,
    },
    /// The name entered is found in `matches` open matches, e.g. in the match numbered `number`,
    /// the first of them as [`Entered::found`](crate::view::Entered::found) lists them.
    SeveralMatches {
        name: String,
        matches: usize,
        number: usize,
    },
    /// The name entered is found on both sides of the match `number`, so it names no winner.
    BothSides {
        name: String,
        number: usize,
    },
    /// The match `number` does not take the scores entered, see
    /// [`ResultForm::enter_scores`](crate::result_form::ResultForm::enter_scores); the match
    /// takes a draw if `draws`.
    ScoresNotTaken {
        number: usize,
        why: ScoresRefused,
        draws: bool,
    },
    /// The match `number` of a bracket is not scheduled yet: it waits for the matches `waiting`
    /// to be decided.
    NotPlayableYet {
        number: usize,
        waiting: Vec<usize>,
    },
    /// A number of a score entered for the match `number`, `value`, is above the largest score of
    /// whole numbers.
    ScoreTooLarge {
        number: usize,
        value: String,
    },
    /// What was entered after the number of the match `number`, `word`, looks like a score but
    /// is none.
    NotAScore {
        number: usize,
        word: String,
    },
    /// What was entered after the number of the match `number`, `word`, is neither a result nor
    /// a score; the match takes a draw if `draws`.
    NotAResult {
        number: usize,
        word: String,
        draws: bool,
    },
    /// The scores entered for the match `number` say no result, and none was entered; the match
    /// takes a draw if `draws`.
    Undecided {
        number: usize,
        draws: bool,
    },
    /// The result entered for the match of this number is not the one its scores entered say.
    AgainstScores(usize),
    #[error(transparent)]
    Report(#[from] ReportError),
}

/// Why a result was not undone.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum UndoReportError {
    NotStarted,
    UnknownMatch,
    NotReported,
    /// A later result depends on this one, e.g. that of the final the undone semifinal decided the
    /// participants of; it has to be undone first.
    DependedOn,
    /// The results of the matches of these numbers (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)), ascending and at least one, depend on
    /// this one, e.g. that of the final the undone semifinal decided the participants of; they
    /// have to be undone first.
    DependedOnBy(Vec<usize>),
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and depend on this result; their
    /// starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// A phase taking entrants from the phase of the match has started; undoing its start allows
    /// the undo.
    PhaseStarted(PhaseName),
    /// The round after the match is paired; unpairing it allows the undo.
    PairedAfter(RoundsInTheWay),
}

/// Why a result was not edited, see
/// [`Session::edit_report`](crate::session::Session::edit_report).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum EditReportError {
    NotStarted,
    UnknownMatch,
    NotReported,
    DrawNotAllowed,
    /// A result entered that neither says nor suggests who won.
    Undecided,
    /// Something typed into the [`ResultForm`](crate::result_form::ResultForm) was not taken.
    NotTaken,
    /// A later result no longer applies with the result entered, e.g. that of the final the
    /// winner of the edited semifinal played; it has to be undone first.
    DependedOn,
    /// The results of the matches of these numbers (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)), ascending and at least one, no longer
    /// apply with the result entered, e.g. that of the final the winner of the edited semifinal
    /// played; they have to be undone first.
    DoesNotFit(Vec<usize>),
    /// The result entered would draw rounds or phases anew, which was not agreed to. With no
    /// result `in_the_way`, a question rather than a refusal, see
    /// [`Session::edit_report_redrawing`](crate::session::Session::edit_report_redrawing).
    Redraws {
        redraw: Box<Redraw>,
        /// The numbers of the matches whose results no longer apply then, ascending; they have to
        /// be undone first.
        in_the_way: Vec<usize>,
    },
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and would not be there with the result entered;
    /// their starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// A phase taking entrants from the phase of the match has started, and could not start with
    /// the result entered, e.g. as results in the phase of the match no longer apply; undoing its
    /// start comes first.
    PhaseStarted(PhaseName),
    /// The matches of these rounds were changed by hand since, which does not fit
    /// the result entered; if `unpair`, unpairing them allows it.
    ChangedByHand {
        rounds: RoundsInTheWay,
        unpair: bool,
    },
    /// An absence decided the match, and the round after it is paired; unpairing it allows the
    /// edit.
    PairedAfter(RoundsInTheWay),
    /// An absence decided the match of this number (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)), and an entrant of it has withdrawn;
    /// the withdrawal has to be taken back first.
    Withdrawn(usize),
    /// The format of the match keeps who won it, e.g. who moved on in a knockout, so it cannot be
    /// corrected in place to another winner.
    NotAccepted,
    /// The engine refused the result for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why a team was not marked absent, or its absence not taken back or changed, see
/// [`Session::mark_absent`](crate::session::Session::mark_absent).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum AbsenceError {
    /// The phase has not started, or there is no such phase.
    NotStarted,
    /// The entrant plays in no team of the phase.
    UnknownEntrant,
    /// The last round comes before the first.
    NoRounds,
    /// The team is absent from this round already.
    AlreadyAbsent(NonZeroU32),
    /// The team has a result in this round.
    Played(NonZeroU32),
    /// The team won a match by the absence of its opponent, which both would lose now, and the
    /// matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, have a result that came after it; they have to be undone first.
    PlayedSince(Vec<usize>),
    /// The team won the match of this number (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)) by forfeit, and an entrant of it has
    /// withdrawn; the withdrawal has to be taken back before both can lose it.
    Withdrawn(usize),
    /// A bye was asked for a round paired for the team already.
    Paired(NonZeroU32),
    /// The format may still pair the team in this round, possibly with another absent team, and
    /// takes no match lost by both.
    NotPaired(NonZeroU32),
    /// The format gives no bye asked for, e.g. since it pairs every round at the start.
    ByesNotTaken,
    /// Both sides of a match would be absent, which the format does not take.
    DoubleForfeitNotAllowed,
    /// No such absence is marked.
    NotMarked,
    /// The results of the matches of these numbers (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)), ascending and at least one, depend on
    /// the absence as it is; they have to be undone first.
    DependedOnBy(Vec<usize>),
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and depend on the absence as it is; their
    /// starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// A later result depends on the absence as it is.
    DependedOn,
    /// These rounds were paired with the absence as it is, and would no longer apply without it,
    /// e.g. since a match of the round before was forfeited for it; unpairing them comes first.
    PairedAfter(RoundsInTheWay),
    /// The matches of these rounds were changed by hand with the absence as it is, which would no
    /// longer apply without it; if `unpair`, unpairing them allows the change.
    ChangedByHand {
        rounds: RoundsInTheWay,
        unpair: bool,
    },
    /// A phase taking entrants from the phase has started; undoing its start allows the change.
    PhaseStarted(PhaseName),
    /// The engine refused for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why an entrant arriving late was not added, see
/// [`Session::add_late_entrant`](crate::session::Session::add_late_entrant).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum LateEntrantError {
    /// The name or the rating, refused as for an entrant of the registration.
    Entrant(AddEntrantError),
    /// The phase takes no entrant arriving late, see
    /// [`Session::late_entry`](crate::session::Session::late_entry).
    NotTaken,
    /// The engine refused for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why an entrant was not withdrawn, or their withdrawal not taken back, see
/// [`Session::withdraw`](crate::session::Session::withdraw).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum WithdrawError {
    /// Before the start, an entrant is removed instead.
    NotStarted,
    UnknownEntrant,
    AlreadyWithdrawn,
    NotWithdrawn,
    /// The results of the matches of these numbers (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)), ascending and at least one, depend on
    /// the withdrawal; they have to be undone first.
    DependedOnBy(Vec<usize>),
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and depend on the withdrawal; their
    /// starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// A later change depends on the withdrawal.
    DependedOn,
    /// These rounds were paired after the withdrawal, and would no longer apply without it;
    /// unpairing them comes first.
    PairedAfter(RoundsInTheWay),
    /// The matches of these rounds were changed by hand since, which does not fit
    /// the entrant playing on; if `unpair`, unpairing them allows it.
    ChangedByHand {
        rounds: RoundsInTheWay,
        unpair: bool,
    },
    /// A phase that started with a field the withdrawal changed; undoing its start allows it.
    PhaseStarted(PhaseName),
    /// The engine refused for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why the places were not changed, see
/// [`Session::set_places`](crate::session::Session::set_places).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum PlacesError {
    EmptyName,
    /// A name is longer than [`MAX_NAME`](crate::session::MAX_NAME) characters.
    NameTooLong,
    /// Two places have this name.
    Twice(String),
    /// The number of places to open is none from 1 to
    /// [`MAX_PLACES_ADDED`](crate::session::MAX_PLACES_ADDED).
    Count,
}

/// Why a match was not started, see [`Session::start_match`](crate::session::Session::start_match).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum StartMatchError {
    /// The match is not scheduled, e.g. since its round was unpaired.
    NoMatch,
    /// The match has a result.
    Finished,
    /// No place of this name is open.
    NoPlace(String),
    /// The match of this number is played at the place.
    Taken { place: String, number: usize },
    /// An entrant of the match plays the match of this number.
    Playing(usize),
}

/// The numbers of matches as a message lists them: `5, 7, 9`.
fn listed(numbers: &[usize]) -> String {
    numbers
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why a round was not paired, see [`Session::pair_round`](crate::session::Session::pair_round).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum PairError {
    /// The division has no round to pair now: a match of it is left to play, it paired its last
    /// round, or its format pairs on its own.
    NothingToPair,
    /// The engine refused for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why a round was not unpaired, see
/// [`Session::unpair_round`](crate::session::Session::unpair_round).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum UnpairError {
    /// The division paired no round when asked, e.g. since its format pairs on its own.
    NothingToUnpair,
    /// The results of the matches of these numbers (see
    /// [`MatchRow::number`](crate::view::MatchRow::number)), ascending and at least one, depend on
    /// the pairing, those of the round first of all; they have to be undone first.
    DependedOnBy(Vec<usize>),
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and are of the round or depend on it; their
    /// starts have to be taken back first.
    MatchesStarted(Vec<usize>),
    /// A later change depends on the pairing.
    DependedOn,
}

/// Why the matches of a round were not changed, see
/// [`Session::change_round`](crate::session::Session::change_round).
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum ChangeRoundError {
    /// The phase has not started, or has no such division.
    NotStarted,
    /// An entrant named plays in no team of the division.
    UnknownEntrant,
    /// The format of the phase takes no change of its matches, e.g. a knockout keeping its
    /// bracket, or none of matches of these sides, e.g. a Monster DYP of one against one.
    NotChangeable,
    /// The round has no match or bye yet.
    NotPaired(NonZeroU32),
    /// The matches of these numbers (see [`MatchRow::number`](crate::view::MatchRow::number)),
    /// ascending and at least one, are started and would change; their starts have to be taken
    /// back first.
    MatchesStarted(Vec<usize>),
    /// The matches and byes given are those of the round already.
    Unchanged,
    /// This team would have two matches or byes in the round, e.g. since it has a result or an
    /// absence there, or two catch-ups.
    Twice(Vec<EntrantRow>),
    /// This team would have no match, catch-up or bye in the round.
    LeftOut(Vec<EntrantRow>),
    /// A catch-up would be added that takes the place of no catch-up of one of its teams, which
    /// would let a team play twice in the round that did not join late.
    NewCatchUp,
    /// A match would be added that the round has already, e.g. a catch-up next to the same match.
    MatchTwice,
    /// The engine refused for a reason this crate does not know.
    Rejected(TransitionError),
}

/// Why [`Session::undo`](crate::session::Session::undo) undid nothing.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum UndoError {
    /// The session has done nothing it has not undone.
    NothingToUndo,
    /// A change of another session undid the action, or does not apply without it, so nothing more
    /// can be undone.
    ChangedElsewhere,
}

/// Why [`Session::redo`](crate::session::Session::redo) redid nothing.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum RedoError {
    /// The session has undone nothing since its latest action.
    NothingToRedo,
    /// A change of another session redid the action, or does not apply with it, so nothing more can
    /// be redone.
    ChangedElsewhere,
}

/// Why a stored competition was not loaded, with its source saying why that is. `E` is the error
/// of the storage.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum LoadError<E: Display> {
    NotFound,
    Storage(#[source] E),
    /// It was saved in this format, newer than [`Format::CURRENT`](crate::file::Format::CURRENT).
    Newer(Format),
    /// What is stored does not read, e.g. an entry of the log of a plugin this version does not
    /// have; the source says where.
    Damaged(#[source] serde_json::Error),
    /// The log does not replay into a competition.
    Replay(#[source] StateMachineError),
}

impl<E: Display> From<ImportError> for LoadError<E> {
    /// What stops a file from being imported stops the record holding it from being loaded.
    fn from(error: ImportError) -> Self {
        match error {
            ImportError::NoCompetition(error) | ImportError::Damaged(error) => Self::Damaged(error),
            ImportError::Newer(format) => Self::Newer(format),
        }
    }
}

/// Why a file was not imported.
#[derive(Debug, Error)]
#[error("{}", english(self))]
pub enum ImportError {
    /// The file is no JSON object holding a log and people; the source says where reading it
    /// stopped.
    NoCompetition(#[source] serde_json::Error),
    /// The file is of this format, newer than [`Format::CURRENT`](crate::file::Format::CURRENT).
    Newer(Format),
    /// The file holds a log and people that do not load, e.g. a log of a plugin this version does
    /// not have; the source says where.
    Damaged(#[source] serde_json::Error),
}

/// Why the engine refused the sources of a phase, see [`Refusal::Sources`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourcesRefusal {
    Empty,
    Overlap(Option<tournament_engine::PhaseId>),
    RegistrationClosed,
    MixedTeamSizes,
}

/// Why the engine refused an action, where the app says it in words of its own: the engine errors
/// the app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    Started,
    UnknownEntrant,
    /// A source the app checks before, see [`SourcesError`]; carries what the engine says.
    Sources(SourcesRefusal),
    NoPhase,
    TooFewEntrants,
    /// The field `phase` starts with, `qualifiers` of them, cannot be formed into its teams, as
    /// [`DoesNotFit`] says.
    FieldDoesNotFit {
        phase: PhaseId,
        qualifiers: usize,
    },
    /// `phase` starts with entrants of `unfinished`, which is not finished.
    SourceNotFinished {
        phase: PhaseId,
        unfinished: PhaseId,
    },
    MatchFinished,
    DrawNotAllowed,
    /// An absence that does not apply, as [`AbsenceError`] says.
    Absence(AbsenceRefusal),
    /// A withdrawal of an entrant withdrawn already.
    AlreadyWithdrawn,
    /// A change of matches that does not apply, as [`ChangeRoundError`] says.
    Change(ChangeRefusal),
}

/// Why the engine refused a change of matches, see [`Refusal::Change`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeRefusal {
    NotAccepted,
    NotPaired(NonZeroU32),
    Unchanged,
    Twice(RankingId),
    LeftOut(RankingId),
    NewCatchUp,
    MatchTwice,
}

/// Why the engine refused an absence, see [`Refusal::Absence`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbsenceRefusal {
    UnknownEntrant,
    NoRounds,
    AlreadyAbsent(NonZeroU32),
    Played(NonZeroU32),
    Paired(NonZeroU32),
    NotPaired(NonZeroU32),
    ByesNotTaken,
    DoubleForfeitNotAllowed,
}

impl From<AbsenceRefusal> for AbsenceError {
    fn from(refusal: AbsenceRefusal) -> Self {
        match refusal {
            AbsenceRefusal::UnknownEntrant => Self::UnknownEntrant,
            AbsenceRefusal::NoRounds => Self::NoRounds,
            AbsenceRefusal::AlreadyAbsent(round) => Self::AlreadyAbsent(round),
            AbsenceRefusal::Played(round) => Self::Played(round),
            AbsenceRefusal::Paired(round) => Self::Paired(round),
            AbsenceRefusal::NotPaired(round) => Self::NotPaired(round),
            AbsenceRefusal::ByesNotTaken => Self::ByesNotTaken,
            AbsenceRefusal::DoubleForfeitNotAllowed => Self::DoubleForfeitNotAllowed,
        }
    }
}

impl Refusal {
    /// The refusal `error` says, if the app knows it.
    pub(crate) fn of(error: &TransitionError) -> Option<Self> {
        if error.is::<CompetitionAlreadyStarted>() {
            return Some(Self::Started);
        }
        if error.is::<engine::RemoveEntrantError>() {
            return Some(Self::UnknownEntrant);
        }
        if let Some(error) = error.downcast_ref::<engine::AddPhaseError>() {
            return match error {
                engine::AddPhaseError::EmptyRange(_) => Some(Self::Sources(SourcesRefusal::Empty)),
                engine::AddPhaseError::Overlap { phase, .. } => {
                    Some(Self::Sources(SourcesRefusal::Overlap(*phase)))
                }
                engine::AddPhaseError::RegistrationClosed => {
                    Some(Self::Sources(SourcesRefusal::RegistrationClosed))
                }
                engine::AddPhaseError::MixedTeamSizes => {
                    Some(Self::Sources(SourcesRefusal::MixedTeamSizes))
                }
                engine::AddPhaseError::PhaseExists | engine::AddPhaseError::UnknownPhase(_) => None,
            };
        }
        if let Some(error) = error.downcast_ref() {
            return match error {
                engine::StartCompetitionError::NoPhases => Some(Self::NoPhase),
                engine::StartCompetitionError::TooFewEntrants => Some(Self::TooFewEntrants),
                // the session orders only its own entrants, each once
                engine::StartCompetitionError::UnknownEntrant(_)
                | engine::StartCompetitionError::EntrantTwice(_) => None,
                &engine::StartCompetitionError::FieldDoesNotFit { phase, qualifiers } => {
                    Some(Self::FieldDoesNotFit { phase, qualifiers })
                }
            };
        }
        if let Some(error) = error.downcast_ref() {
            return match error {
                &engine::StartPhaseError::FieldDoesNotFit { phase, qualifiers } => {
                    Some(Self::FieldDoesNotFit { phase, qualifiers })
                }
                &engine::StartPhaseError::SourceNotFinished { phase, unfinished } => {
                    Some(Self::SourceNotFinished { phase, unfinished })
                }
                engine::StartPhaseError::CompetitionNotStarted
                | engine::StartPhaseError::NoSuchPhase
                | engine::StartPhaseError::AlreadyStarted
                | engine::StartPhaseError::NoPhaseSource => None,
            };
        }
        if let Some(error) = error.downcast_ref() {
            return match error {
                engine::WithdrawEntrantError::NotStarted => Some(Self::Started),
                engine::WithdrawEntrantError::UnknownEntrant => Some(Self::UnknownEntrant),
                engine::WithdrawEntrantError::AlreadyWithdrawn => Some(Self::AlreadyWithdrawn),
                engine::WithdrawEntrantError::Forfeit(_) => None,
            };
        }
        if let Some(error) = error.downcast_ref() {
            return match error {
                engine::MarkAbsentError::PhaseDoesNotExist => None,
                engine::MarkAbsentError::RankingDoesNotExist => {
                    Some(Self::Absence(AbsenceRefusal::UnknownEntrant))
                }
                engine::MarkAbsentError::NoRounds => Some(Self::Absence(AbsenceRefusal::NoRounds)),
                engine::MarkAbsentError::ByesNotTaken => {
                    Some(Self::Absence(AbsenceRefusal::ByesNotTaken))
                }
                engine::MarkAbsentError::AlreadyAbsent(round) => {
                    Some(Self::Absence(AbsenceRefusal::AlreadyAbsent(*round)))
                }
                engine::MarkAbsentError::Played(round) => {
                    Some(Self::Absence(AbsenceRefusal::Played(*round)))
                }
                engine::MarkAbsentError::Paired(round) => {
                    Some(Self::Absence(AbsenceRefusal::Paired(*round)))
                }
                engine::MarkAbsentError::NotPaired(round) => {
                    Some(Self::Absence(AbsenceRefusal::NotPaired(*round)))
                }
                engine::MarkAbsentError::Forfeit(
                    engine::ReportMatchResultError::DoubleForfeitNotAllowed,
                ) => Some(Self::Absence(AbsenceRefusal::DoubleForfeitNotAllowed)),
                engine::MarkAbsentError::Forfeit(_) => None,
            };
        }
        if let Some(error) = error.downcast_ref() {
            return match error {
                engine::ChangeMatchesError::NotAccepted => {
                    Some(Self::Change(ChangeRefusal::NotAccepted))
                }
                engine::ChangeMatchesError::RoundNotPaired(round) => {
                    Some(Self::Change(ChangeRefusal::NotPaired(*round)))
                }
                engine::ChangeMatchesError::Unchanged => {
                    Some(Self::Change(ChangeRefusal::Unchanged))
                }
                engine::ChangeMatchesError::Twice(ranking, _) => {
                    Some(Self::Change(ChangeRefusal::Twice(*ranking)))
                }
                engine::ChangeMatchesError::LeftOut(ranking, _) => {
                    Some(Self::Change(ChangeRefusal::LeftOut(*ranking)))
                }
                engine::ChangeMatchesError::NewCatchUp(_) => {
                    Some(Self::Change(ChangeRefusal::NewCatchUp))
                }
                engine::ChangeMatchesError::MatchTwice(_) => {
                    Some(Self::Change(ChangeRefusal::MatchTwice))
                }
                // the session drops only open matches not started and byes the format left, and
                // adds only rankings of the division
                engine::ChangeMatchesError::PhaseDoesNotExist
                | engine::ChangeMatchesError::DivisionDoesNotExist
                | engine::ChangeMatchesError::MatchDoesNotExist(_)
                | engine::ChangeMatchesError::MatchFinished(_)
                | engine::ChangeMatchesError::MatchStarted(_)
                | engine::ChangeMatchesError::ByeDoesNotExist(_)
                | engine::ChangeMatchesError::ByeOfAbsence(_)
                | engine::ChangeMatchesError::RankingDoesNotExist(_) => None,
            };
        }
        match error.downcast_ref() {
            Some(engine::ReportMatchResultError::MatchAlreadyFinished) => Some(Self::MatchFinished),
            Some(engine::ReportMatchResultError::DrawNotAllowed) => Some(Self::DrawNotAllowed),
            _ => None,
        }
    }
}

impl Message for AddEntrantError {
    fn text(&self) -> Text {
        match self {
            Self::EmptyName => Text::new("error-empty-name"),
            Self::DuplicateName(name) => {
                Text::new("error-duplicate-name").with("name", name.as_str())
            }
            Self::NameTooLong => name_too_long(),
            Self::NoRating(rating) => Text::new("error-no-rating").with("rating", rating.as_str()),
            Self::Started => Text::new("error-entrant-added-after-start"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for RateEntrantError {
    fn text(&self) -> Text {
        match self {
            Self::UnknownEntrant => Text::new("error-unknown-entrant"),
            Self::NoRating(rating) => Text::new("error-no-rating").with("rating", rating.as_str()),
            Self::RegistrationClosed => Text::new("error-rating-after-start"),
        }
    }
}

impl Message for RemoveEntrantError {
    fn text(&self) -> Text {
        match self {
            Self::UnknownEntrant => Text::new("error-unknown-entrant"),
            Self::Started => Text::new("error-entrant-removed-after-start"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for RenameEntrantError {
    fn text(&self) -> Text {
        match self {
            Self::UnknownEntrant => Text::new("error-unknown-entrant"),
            Self::EmptyName => Text::new("error-empty-name"),
            Self::DuplicateName(name) => {
                Text::new("error-duplicate-name").with("name", name.as_str())
            }
            Self::NameTooLong => name_too_long(),
        }
    }
}

/// That a name is longer than [`MAX_NAME`](crate::session::MAX_NAME) characters.
fn name_too_long() -> Text {
    Text::new("error-name-too-long").with("max", crate::session::MAX_NAME)
}

impl Message for PhaseDraftError {
    fn text(&self) -> Text {
        match self {
            Self::UnknownFormat(format) => {
                Text::new("error-unknown-format").with("format", format.as_str())
            }
            Self::Configuration(error) => {
                Text::new("error-format-misconfigured").with("reason", error.to_string())
            }
        }
    }
}

impl Message for SavePhasesError {
    fn text(&self) -> Text {
        match self {
            Self::Started => Text::new("error-phases-saved-after-start"),
            Self::Invalid(phase) => {
                Text::new("error-invalid-phase-named").with("phase", phase.clone())
            }
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for AddTemplateError {
    fn text(&self) -> Text {
        match self {
            Self::HasPhases => Text::new("error-has-phases"),
            Self::UnknownTemplate(template) => {
                Text::new("error-unknown-template").with("template", template.as_str())
            }
            Self::DoesNotExpand(error) => {
                Text::new("error-template-does-not-expand").with("reason", error.to_string())
            }
            Self::Save(error) => error.text(),
        }
    }
}

impl Message for AddPhaseError {
    fn text(&self) -> Text {
        match self {
            Self::Invalid(_) => Text::new("error-invalid-phase"),
            Self::NotTaken => Text::new("error-value-not-taken"),
            Self::Sources(error) => error.text(),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for SourcesError {
    fn text(&self) -> Text {
        match self {
            Self::NoSources => Text::new("error-no-sources"),
            Self::NotTaken => Text::new("error-value-not-taken"),
            Self::EmptyRange => Text::new("error-source-empty"),
            Self::Overlap(None) => Text::new("error-sources-overlap"),
            Self::Overlap(Some(phase)) => {
                Text::new("error-source-taken").with("phase", phase.clone())
            }
            Self::RegistrationClosed => Text::new("error-registration-closed"),
            Self::MixedTeamSizes => Text::new("error-mixed-team-sizes"),
        }
    }
}

impl Message for StartPhaseError {
    fn text(&self) -> Text {
        match self {
            Self::NoSuchPhase => Text::new("error-no-such-phase"),
            Self::Started => Text::new("error-phase-started-already"),
            Self::WithTheCompetition => Text::new("error-phase-starts-with-competition"),
            Self::CompetitionNotStarted => Text::new("error-not-started"),
            Self::Waiting(waiting) => Text::new("error-phase-waiting").with(
                "phases",
                Arg::Parts(
                    waiting
                        .iter()
                        .map(|(phase, open)| waiting_for(phase, open))
                        .collect(),
                ),
            ),
            Self::TooFewForFormat(needed) => {
                Text::new("error-too-few-for-format").with("count", *needed)
            }
            Self::TooFewForDivisions { divisions, needed } => {
                Text::new("error-too-few-for-divisions")
                    .with("divisions", *divisions)
                    .with("count", *needed)
            }
            Self::FieldDoesNotFit(does_not_fit) => does_not_fit.text(),
            Self::CutThroughTie(ties) => {
                let tie = ties.first().expect("a tie at a cut is one at least");
                let text = match tie.division {
                    Some(division) => Text::new("warning-cut-through-tie-in-group")
                        .with("group", division_letter(division)),
                    None => Text::new("warning-cut-through-tie"),
                };
                text.with("phase", tie.phase.clone())
                    .with("rank", tie.rank)
                    .with("favoured", names(&tie.favoured))
                    .with("others", names(&tie.others))
            }
            Self::Rejected(error) => rejected(error),
        }
    }
}

/// The most matches of a phase in one division that [`waiting_for`] names one by one; it counts
/// more.
const MATCHES_NAMED: usize = 3;

/// What `phase`, which a phase waits for, has left to play: the divisions with matches left, else
/// those matches by number, or their count where there are many.
fn waiting_for(phase: &PhaseName, open: &Open) -> Text {
    let open: Arg = match open {
        Open::NotStarted => return Text::new("waiting-not-started").with("phase", phase.clone()),
        Open::Divisions { order, open } => Arg::List(
            open.iter()
                .map(|&(division, left)| {
                    let text = match (order, left) {
                        (DivisionOrder::Parallel, Left::Matches(count)) => {
                            Text::new("waiting-in-group").with("count", count)
                        }
                        (DivisionOrder::Levels, Left::Matches(count)) => {
                            Text::new("waiting-in-level").with("count", count)
                        }
                        (DivisionOrder::Parallel, Left::Round(round)) => {
                            Text::new("waiting-round-in-group").with("round", round)
                        }
                        (DivisionOrder::Levels, Left::Round(round)) => {
                            Text::new("waiting-round-in-level").with("round", round)
                        }
                    };
                    let text = match order {
                        DivisionOrder::Parallel => text,
                        DivisionOrder::Levels => text.with("format", phase.format),
                    };
                    text.with("division", division_letter(division))
                })
                .collect(),
        ),
        Open::Round(round) => Text::new("waiting-round").with("round", *round).into(),
        Open::Matches(matches) if matches.len() > MATCHES_NAMED => Text::new("waiting-matches")
            .with("count", matches.len())
            .into(),
        Open::Matches(matches) => Arg::List(
            matches
                .iter()
                .map(|r#match| {
                    match &r#match.stage {
                        Some(stage) => {
                            Text::new("waiting-match-of-stage").with("stage", stage.clone())
                        }
                        None => Text::new("waiting-match"),
                    }
                    .with("number", r#match.number)
                })
                .collect(),
        ),
    };
    Text::new("waiting-phase")
        .with("phase", phase.clone())
        .with("open", open)
}

impl Message for RemovePhaseError {
    fn text(&self) -> Text {
        match self {
            Self::NoSuchPhase => Text::new("error-no-such-phase"),
            Self::Started => Text::new("error-phase-removed-after-start"),
            Self::InUse(phases) => Text::new("error-phase-in-use")
                .with("count", phases.len())
                .with("phases", Arg::Phases(phases.clone())),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for UnstartPhaseError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NoSuchPhase => Text::new("error-no-such-phase"),
            Self::NotStarted => Text::new("error-phase-not-started"),
            Self::Played(phases) => Text::new("error-unstart-played")
                .with("count", phases.len())
                .with("phases", Arg::Phases(phases.clone())),
            Self::InUse(phases) => Text::new("error-unstart-in-use")
                .with("count", phases.len())
                .with("phases", Arg::Phases(phases.clone())),
            Self::StartsOtherwise(phases) => Text::new("error-unstart-starts-otherwise")
                .with("count", phases.len())
                .with("phases", Arg::Phases(phases.clone())),
            Self::Rejected(error) => rejected(error),
        }
    }
}

/// The names of `teams`, each by the names of its entrants: `Alice & Bob, Carol`.
fn names(teams: &[Vec<EntrantRow>]) -> String {
    teams
        .iter()
        .map(|team| {
            team.iter()
                .map(|entrant| entrant.name.as_deref().unwrap_or("?"))
                .collect::<Vec<_>>()
                .join(" & ")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl Message for NoPhase {
    fn text(&self) -> Text {
        Text::new("error-no-phase")
    }
}

impl Message for EditPhaseError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NoPhase(no_phase) => no_phase.text(),
            Self::Invalid(_) => Text::new("error-invalid-phase"),
            Self::NotTaken => Text::new("error-value-not-taken"),
            Self::ResultDoesNotFit(matches) => Text::new("error-result-does-not-fit")
                .with(
                    "count",
                    matches.iter().map(|of| of.numbers.len()).sum::<usize>(),
                )
                .with(
                    "matches",
                    Arg::List(matches.iter().map(Message::text).collect()),
                ),
            Self::Sources(error) => error.text(),
            Self::ChangedByHand { rounds, unpair } => changed_by_hand(rounds, *unpair),
            Self::PhaseStarted(phase) => {
                Text::new("error-later-phase-started").with("phase", phase.clone())
            }
            Self::FieldDoesNotFit(does_not_fit) => does_not_fit.text(),
            Self::SourceNotFinished { phase, unfinished } => {
                Text::new("error-started-before-source-finished")
                    .with("phase", phase.clone())
                    .with("source", PhaseName::clone(unfinished))
            }
            Self::PairedAfter(paired) => paired_after(paired),
            Self::Redraws(phases) => phases_redrawn(phases),
            Self::DoesNotFit(error) => {
                Text::new("error-phase-change-does-not-fit").with("reason", error.to_string())
            }
        }
    }
}

impl Message for SettingDoesNotFit {
    fn text(&self) -> Text {
        Text::new("error-setting-does-not-fit").with("phase", self.0.clone())
    }
}

impl Message for StartError {
    fn text(&self) -> Text {
        match self {
            Self::Started => Text::new("error-started-already"),
            Self::NoPhase(no_phase) => no_phase.text(),
            Self::TooFewEntrants => Text::new("error-too-few-entrants"),
            Self::TooFewForFormat(needed) => {
                Text::new("error-too-few-for-format").with("count", *needed)
            }
            Self::TooFewForDivisions { divisions, needed } => {
                Text::new("error-too-few-for-divisions")
                    .with("divisions", *divisions)
                    .with("count", *needed)
            }
            Self::FieldDoesNotFit(does_not_fit) => does_not_fit.text(),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for ReportError {
    fn text(&self) -> Text {
        match self {
            Self::NotStarted => Text::new("error-not-started"),
            Self::UnknownMatch => Text::new("error-unknown-match"),
            Self::AlreadyFinished => Text::new("error-match-finished-already"),
            Self::DrawNotAllowed => Text::new("error-draw-not-allowed"),
            Self::Undecided => Text::new("error-undecided"),
            Self::NotTaken => Text::new("error-value-not-taken"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for ReportEnteredError {
    fn text(&self) -> Text {
        match self {
            Self::Unreadable { draws } => {
                Text::new("error-result-unreadable").with("draws", *draws)
            }
            Self::NoMatch(number) => Text::new("error-no-match-numbered").with("number", *number),
            Self::AlreadyFinished(number) => {
                Text::new("error-match-numbered-finished-already").with("number", *number)
            }
            Self::MissingResult { number, draws } => Text::new("error-result-missing")
                .with("number", *number)
                .with("draws", *draws),
            Self::NoNameFound(entered) => {
                Text::new("error-no-name-found").with("entered", entered.as_str())
            }
            Self::NotInMatch { name, number } => Text::new("error-name-not-in-match")
                .with("name", name.as_str())
                .with("number", *number),
            Self::NamedElsewhere {
                name,
                number,
                elsewhere,
            } => Text::new("error-name-elsewhere")
                .with("name", name.as_str())
                .with("number", *number)
                .with("elsewhere", *elsewhere),
            Self::SeveralMatches {
                name,
                matches,
                number,
            } => Text::new("error-name-in-several-matches")
                .with("name", name.as_str())
                .with("matches", *matches)
                .with("number", *number),
            Self::BothSides { name, number } => Text::new("error-name-on-both-sides")
                .with("name", name.as_str())
                .with("number", *number),
            Self::ScoresNotTaken {
                number,
                why: ScoresRefused::TooMany(parts),
                draws,
            } => Text::new("error-scores-too-many")
                .with("number", *number)
                .with("parts", *parts)
                .with("draws", *draws),
            Self::ScoresNotTaken {
                number,
                why: ScoresRefused::NotWhole,
                ..
            } => Text::new("error-scores-not-whole").with("number", *number),
            Self::NotPlayableYet { number, waiting } => Text::new("error-match-not-playable-yet")
                .with("number", *number)
                .with("count", waiting.len())
                .with("waiting", listed(waiting)),
            Self::ScoreTooLarge { number, value } => Text::new("error-score-too-large")
                .with("number", *number)
                .with("value", value.as_str())
                .with("max", f64::from(u16::MAX)),
            Self::NotAScore { number, word } => Text::new("error-not-a-score")
                .with("number", *number)
                .with("word", word.as_str()),
            Self::NotAResult {
                number,
                word,
                draws,
            } => Text::new("error-not-a-result")
                .with("number", *number)
                .with("draws", *draws)
                .with("word", word.as_str()),
            Self::Undecided { number, draws } => Text::new("error-scores-undecided")
                .with("number", *number)
                .with("draws", *draws),
            Self::AgainstScores(number) => {
                Text::new("error-result-against-scores").with("number", *number)
            }
            Self::Report(error) => error.text(),
        }
    }
}

impl Message for UndoReportError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NotStarted => Text::new("error-not-started"),
            Self::UnknownMatch => Text::new("error-unknown-match"),
            Self::NotReported => Text::new("error-match-not-reported"),
            Self::DependedOn => Text::new("error-result-depended-on"),
            Self::DependedOnBy(numbers) => Text::new("error-result-depended-on-by")
                .with("count", numbers.len())
                .with("numbers", listed(numbers)),
            Self::PhaseStarted(phase) => {
                Text::new("error-later-phase-started").with("phase", phase.clone())
            }
            Self::PairedAfter(paired) => paired_after(paired),
        }
    }
}

impl Message for EditReportError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NotStarted => Text::new("error-not-started"),
            Self::UnknownMatch => Text::new("error-unknown-match"),
            Self::NotReported => Text::new("error-match-not-reported-to-edit"),
            Self::DrawNotAllowed => Text::new("error-draw-not-allowed"),
            Self::Undecided => Text::new("error-undecided"),
            Self::NotTaken => Text::new("error-value-not-taken"),
            Self::DependedOn => Text::new("error-edit-depended-on"),
            Self::DoesNotFit(numbers) => Text::new("error-edit-does-not-fit")
                .with("count", numbers.len())
                .with("numbers", listed(numbers)),
            Self::Redraws { redraw, in_the_way } if in_the_way.is_empty() => redraw.text(),
            Self::Redraws { redraw, in_the_way } => Text::new("error-redraws-played")
                .with("redraw", Arg::Text(Box::new(redraw.text())))
                .with("count", in_the_way.len())
                .with("numbers", listed(in_the_way)),
            Self::ChangedByHand { rounds, unpair } => changed_by_hand(rounds, *unpair),
            Self::PhaseStarted(phase) => {
                Text::new("error-later-phase-started").with("phase", phase.clone())
            }
            Self::PairedAfter(paired) => paired_after(paired),
            Self::Withdrawn(number) => {
                Text::new("error-match-of-withdrawn").with("number", *number)
            }
            Self::NotAccepted => Text::new("error-correction-not-accepted"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for AbsenceError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NotStarted => Text::new("error-phase-not-started"),
            Self::UnknownEntrant => Text::new("error-absent-unknown-entrant"),
            Self::NoRounds => Text::new("error-absent-no-rounds"),
            Self::AlreadyAbsent(round) => {
                Text::new("error-absent-already").with("round", round.get())
            }
            Self::Played(round) => Text::new("error-absent-played").with("round", round.get()),
            Self::PlayedSince(numbers) => Text::new("error-absent-played-since")
                .with("count", numbers.len())
                .with("numbers", listed(numbers)),
            Self::Withdrawn(number) => {
                Text::new("error-match-of-withdrawn").with("number", *number)
            }
            Self::Paired(round) => Text::new("error-absent-paired").with("round", round.get()),
            Self::NotPaired(round) => {
                Text::new("error-absent-not-paired").with("round", round.get())
            }
            Self::ByesNotTaken => Text::new("error-absent-no-byes"),
            Self::DoubleForfeitNotAllowed => Text::new("error-absent-double-forfeit"),
            Self::NotMarked => Text::new("error-absence-not-marked"),
            Self::DependedOnBy(numbers) => Text::new("error-absence-depended-on-by")
                .with("count", numbers.len())
                .with("numbers", listed(numbers)),
            Self::DependedOn => Text::new("error-absence-depended-on"),
            Self::PairedAfter(paired) => paired_after(paired),
            Self::ChangedByHand { rounds, unpair } => changed_by_hand(rounds, *unpair),
            Self::PhaseStarted(phase) => {
                Text::new("error-later-phase-started").with("phase", phase.clone())
            }
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for LateEntrantError {
    fn text(&self) -> Text {
        match self {
            Self::Entrant(error) => error.text(),
            Self::NotTaken => Text::new("error-late-entrant-not-taken"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for WithdrawError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NotStarted => Text::new("error-withdraw-not-started"),
            Self::UnknownEntrant => Text::new("error-unknown-entrant"),
            Self::AlreadyWithdrawn => Text::new("error-already-withdrawn"),
            Self::NotWithdrawn => Text::new("error-not-withdrawn"),
            Self::DependedOnBy(numbers) => Text::new("error-withdrawal-depended-on-by")
                .with("count", numbers.len())
                .with("numbers", listed(numbers)),
            Self::DependedOn => Text::new("error-withdrawal-depended-on"),
            Self::PairedAfter(paired) => paired_after(paired),
            Self::ChangedByHand { rounds, unpair } => changed_by_hand(rounds, *unpair),
            Self::PhaseStarted(phase) => {
                Text::new("error-later-phase-started").with("phase", phase.clone())
            }
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for PlacesError {
    fn text(&self) -> Text {
        match self {
            Self::EmptyName => Text::new("error-place-without-name"),
            Self::NameTooLong => name_too_long(),
            Self::Twice(name) => Text::new("error-place-twice").with("place", name.as_str()),
            Self::Count => {
                Text::new("error-place-count").with("most", crate::session::MAX_PLACES_ADDED)
            }
        }
    }
}

impl Message for StartMatchError {
    fn text(&self) -> Text {
        match self {
            Self::NoMatch => Text::new("error-started-match-gone"),
            Self::Finished => Text::new("error-match-finished-already"),
            Self::NoPlace(place) => Text::new("error-no-such-place").with("place", place.as_str()),
            Self::Taken { place, number } => Text::new("error-place-taken")
                .with("place", place.as_str())
                .with("number", *number),
            Self::Playing(number) => Text::new("error-entrant-playing").with("number", *number),
        }
    }
}

impl Message for UnpairError {
    fn text(&self) -> Text {
        match self {
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::NothingToUnpair => Text::new("error-nothing-to-unpair"),
            Self::DependedOnBy(numbers) => Text::new("error-pairing-depended-on-by")
                .with("count", numbers.len())
                .with("numbers", listed(numbers)),
            Self::DependedOn => Text::new("error-pairing-depended-on"),
        }
    }
}

impl Message for Redraw {
    fn text(&self) -> Text {
        let Some(rounds) = &self.rounds else {
            return phases_redrawn(&self.phases);
        };
        let key = if self.phases.is_empty() {
            "error-redraws-rounds"
        } else {
            "error-redraws-rounds-and-phases"
        };
        Text::new(key)
            .with("count", rounds.rounds.len())
            .with("rounds", listed_rounds(rounds))
            .with("phases", Arg::Phases(self.phases.clone()))
    }
}

/// What a change drawing the started phases `phases` anew says.
fn phases_redrawn(phases: &[PhaseName]) -> Text {
    Text::new("error-redraws-phases")
        .with("count", phases.len())
        .with("phases", Arg::Phases(phases.to_vec()))
}

/// What a refusal for the started matches of these numbers says: to take their starts back first.
fn matches_started(numbers: &[usize]) -> Text {
    Text::new("error-matches-started")
        .with("count", numbers.len())
        .with("numbers", listed(numbers))
}

/// What a refusal for `paired` says: which rounds are paired, to be unpaired first.
fn paired_after(paired: &RoundsInTheWay) -> Text {
    Text::new("error-round-paired-after")
        .with("count", paired.rounds.len())
        .with("rounds", listed_rounds(paired))
}

/// What a refusal for `changed` says: which rounds were changed by hand, to be unpaired first if
/// `unpair`.
fn changed_by_hand(changed: &RoundsInTheWay, unpair: bool) -> Text {
    let key = if unpair {
        "error-round-changed-by-hand-unpair"
    } else {
        "error-round-changed-by-hand"
    };
    Text::new(key)
        .with("count", changed.rounds.len())
        .with("phase", changed.phase.clone())
        .with("rounds", listed_rounds(changed))
}

/// The rounds of `of` as a message lists them.
fn listed_rounds(of: &RoundsInTheWay) -> Arg {
    let rounds: Vec<Text> = of
        .rounds
        .iter()
        .map(|&(division, round)| {
            if !of.several {
                return Text::new("waiting-round").with("round", round);
            }
            match of.order {
                DivisionOrder::Parallel => Text::new("waiting-round-in-group"),
                DivisionOrder::Levels => {
                    Text::new("waiting-round-in-level").with("format", of.phase.format)
                }
            }
            .with("round", round)
            .with("division", division_letter(division))
        })
        .collect();
    Arg::List(rounds)
}

impl Message for PairError {
    fn text(&self) -> Text {
        match self {
            Self::NothingToPair => Text::new("error-nothing-to-pair"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for ChangeRoundError {
    fn text(&self) -> Text {
        match self {
            Self::NotStarted => Text::new("error-phase-not-started"),
            Self::UnknownEntrant => Text::new("error-round-unknown-entrant"),
            Self::NotChangeable => Text::new("error-round-not-changeable"),
            Self::NotPaired(round) => {
                Text::new("error-round-not-paired").with("round", round.get())
            }
            Self::MatchesStarted(numbers) => matches_started(numbers),
            Self::Unchanged => Text::new("error-round-unchanged"),
            Self::Twice(team) => {
                Text::new("error-round-twice").with("name", names(std::slice::from_ref(team)))
            }
            Self::LeftOut(team) => {
                Text::new("error-round-left-out").with("name", names(std::slice::from_ref(team)))
            }
            Self::NewCatchUp => Text::new("error-round-new-catch-up"),
            Self::MatchTwice => Text::new("error-round-match-twice"),
            Self::Rejected(error) => rejected(error),
        }
    }
}

impl Message for UndoError {
    fn text(&self) -> Text {
        match self {
            Self::NothingToUndo => Text::new("error-nothing-to-undo"),
            Self::ChangedElsewhere => Text::new("error-undo-changed-elsewhere"),
        }
    }
}

impl Message for RedoError {
    fn text(&self) -> Text {
        match self {
            Self::NothingToRedo => Text::new("error-nothing-to-redo"),
            Self::ChangedElsewhere => Text::new("error-redo-changed-elsewhere"),
        }
    }
}

impl<E: Display> Message for LoadError<E> {
    fn text(&self) -> Text {
        match self {
            Self::NotFound => Text::new("error-competition-not-found"),
            Self::Storage(error) => {
                Text::new("error-competition-unreadable").with_detail(error.to_string())
            }
            Self::Newer(_) => Text::new("error-competition-newer"),
            Self::Damaged(error) => {
                Text::new("error-competition-damaged").with_detail(error.to_string())
            }
            Self::Replay(error) => {
                Text::new("error-log-does-not-replay").with_detail(error.to_string())
            }
        }
    }
}

impl Message for ImportError {
    fn text(&self) -> Text {
        match self {
            Self::NoCompetition(error) => {
                Text::new("error-file-no-competition").with_detail(error.to_string())
            }
            Self::Newer(_) => Text::new("error-file-newer"),
            Self::Damaged(error) => Text::new("error-file-damaged").with_detail(error.to_string()),
        }
    }
}

// The engine's own errors are passed on in English, since what they say is open-ended.

/// The engine refused an action for a reason this crate does not know.
fn rejected(error: &TransitionError) -> Text {
    Text::new("error-rejected").with("reason", error.to_string())
}
