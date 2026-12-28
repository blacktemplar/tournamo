//! The transitions that drive a [`Competition`] forward, and the enum a transition log holds them
//! as.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use undoable_state_machine::{
    LogEntry, LogEntryKind, SessionHistory, StateMachine, StateMachineError, Transition,
    TransitionError, TransitionId,
};

use crate::{
    SourceOf,
    entities::{
        Absence, Competition, Division, DivisionData, EntrantId, MatchId, Phase, PhaseId, RankingId,
    },
};

pub mod add_entrant;
pub mod add_late_entrant;
pub mod add_phase;
pub mod change_matches;
pub mod correct_match_result;
pub mod entry_meta;
pub mod mark_absent;
mod over_absence;
pub mod pair_round;
pub mod remove_entrant;
pub mod report_match_result;
pub mod set_competition_seed;
pub mod set_places;
pub mod start_competition;
pub mod start_match;
pub mod start_phase;
pub mod withdraw_entrant;

pub use add_entrant::{AddEntrant, AddEntrantError};
pub use add_late_entrant::{AddLateEntrant, AddLateEntrantError};
pub use add_phase::{AddPhase, AddPhaseError};
pub use change_matches::{AddedBye, AddedMatch, ChangeMatches, ChangeMatchesError};
pub use correct_match_result::{CorrectMatchResult, CorrectMatchResultError};
pub use entry_meta::{EntryMeta, Timestamp};
pub use mark_absent::{MarkAbsent, MarkAbsentError};
pub use over_absence::OverAbsenceError;
pub use pair_round::{PairRound, PairRoundError};
pub use remove_entrant::{RemoveEntrant, RemoveEntrantError};
pub use report_match_result::{ReportMatchResult, ReportMatchResultError};
pub use set_competition_seed::SetCompetitionSeed;
pub use set_places::SetPlaces;
pub use start_competition::{StartCompetition, StartCompetitionError};
pub use start_match::{StartMatch, StartMatchError};
pub use start_phase::{StartPhase, StartPhaseError};
pub use withdraw_entrant::{WithdrawEntrant, WithdrawEntrantError};

/// A transition of a [`Competition`], as a transition log holds it: one of the transitions of this
/// module.
///
/// Serialized as `{<variant>: <transition>}`. The name of a variant is a persistence contract:
/// renaming one needs a converter of the files saved before.
///
/// # Examples
/// ```
/// use tournament_engine::{CompetitionTransition, StartCompetition};
///
/// let transition = CompetitionTransition::from(StartCompetition::default());
/// let json = serde_json::to_string(&transition).unwrap();
///
/// assert_eq!(json, r#"{"StartCompetition":{"order":[]}}"#);
/// assert!(serde_json::from_str::<CompetitionTransition>(&json).is_ok());
/// ```
#[derive(Debug, Serialize, Deserialize)]
pub enum CompetitionTransition {
    SetCompetitionSeed(SetCompetitionSeed),
    AddEntrant(AddEntrant),
    RemoveEntrant(RemoveEntrant),
    AddPhase(AddPhase),
    StartCompetition(StartCompetition),
    ReportMatchResult(ReportMatchResult),
    StartPhase(StartPhase),
    CorrectMatchResult(CorrectMatchResult),
    MarkAbsent(MarkAbsent),
    WithdrawEntrant(WithdrawEntrant),
    AddLateEntrant(AddLateEntrant),
    PairRound(PairRound),
    ChangeMatches(ChangeMatches),
    SetPlaces(SetPlaces),
    StartMatch(StartMatch),
}

/// `$body` with `$transition` bound to the transition `$self`, a `CompetitionTransition`, holds,
/// whatever its variant.
macro_rules! with_transition {
    ($self:expr, $transition:ident => $body:expr) => {
        match $self {
            Self::SetCompetitionSeed($transition) => $body,
            Self::AddEntrant($transition) => $body,
            Self::RemoveEntrant($transition) => $body,
            Self::AddPhase($transition) => $body,
            Self::StartCompetition($transition) => $body,
            Self::ReportMatchResult($transition) => $body,
            Self::StartPhase($transition) => $body,
            Self::CorrectMatchResult($transition) => $body,
            Self::MarkAbsent($transition) => $body,
            Self::WithdrawEntrant($transition) => $body,
            Self::AddLateEntrant($transition) => $body,
            Self::PairRound($transition) => $body,
            Self::ChangeMatches($transition) => $body,
            Self::SetPlaces($transition) => $body,
            Self::StartMatch($transition) => $body,
        }
    };
}

impl Transition<Competition> for CompetitionTransition {
    fn check_applicable(&self, competition: &Competition) -> Result<(), TransitionError> {
        with_transition!(self, transition => transition.check_applicable(competition))
    }

    fn apply(&self, competition: &mut Competition) {
        with_transition!(self, transition => transition.apply(competition));
    }
}

macro_rules! from_transitions {
    ($($transition:ident),*) => {$(
        impl From<$transition> for CompetitionTransition {
            fn from(transition: $transition) -> Self {
                Self::$transition(transition)
            }
        }
    )*};
}

from_transitions!(
    SetCompetitionSeed,
    AddEntrant,
    RemoveEntrant,
    AddPhase,
    StartCompetition,
    ReportMatchResult,
    StartPhase,
    CorrectMatchResult,
    MarkAbsent,
    WithdrawEntrant,
    AddLateEntrant,
    PairRound,
    ChangeMatches,
    SetPlaces,
    StartMatch
);

/// The state machine of a competition, driven by transitions that can be persisted, each entry of
/// its log recording when it was appended ([`EntryMeta`]).
///
/// Serializes as its append-only log, undo entries included. Deserializing replays that log and
/// recomputes [`StateMachine::current`] from it rather than reading a stored copy, so a log that
/// does not replay cleanly fails to deserialize.
///
/// This is the persistence path that keeps the history and therefore undo and redo. The other one
/// is a snapshot of [`StateMachine::current`] alone, which is smaller and cheaper to load.
pub type CompetitionStateMachine = StateMachine<Competition, CompetitionTransition, EntryMeta>;

/// A transition that only applies before the competition starts was applied after it started.
#[derive(Debug, Error)]
#[error("competition already started")]
pub struct CompetitionAlreadyStarted;

/// Fails with [`CompetitionAlreadyStarted`] if `competition` has started.
pub(crate) fn ensure_not_started(
    competition: &Competition,
) -> Result<(), CompetitionAlreadyStarted> {
    if competition.is_started() {
        Err(CompetitionAlreadyStarted)
    } else {
        Ok(())
    }
}

/// Why the result reported for a match could not be undone.
#[derive(Debug, Error)]
pub enum UndoMatchResultError {
    #[error("no result that is in effect was reported for this match")]
    NotReported,
    /// The undo was rejected by the state machine, which for an undo means that a later change in
    /// the log depends on the undone one — e.g. the reported result of a match that is only
    /// scheduled because of it. The error names the change that would no longer apply.
    #[error(transparent)]
    Rejected(#[from] StateMachineError),
}

/// Why the pairing of a round could not be undone.
#[derive(Debug, Error)]
pub enum UnpairRoundError {
    #[error("no pairing of a round of this division is in effect")]
    NotPaired,
    /// The undo was rejected by the state machine, which for an undo means that a later change in
    /// the log depends on the pairing, e.g. a result of a match of the round.
    #[error(transparent)]
    Rejected(#[from] StateMachineError),
}

/// Why the result reported for a match could not be replaced.
#[derive(Debug, Error)]
pub enum ReplaceMatchResultError {
    #[error("no result that is in effect was reported for this match")]
    NotReported,
    /// The new report does not apply in place of the one in effect, e.g. a draw in a match format
    /// without draws.
    #[error(transparent)]
    Refused(TransitionError),
    /// The replacement was rejected by the state machine, because a later change in the log does
    /// not apply after it, e.g. the result of a match that is only scheduled because of who won
    /// the replaced one. The error names the change that would no longer apply.
    #[error(transparent)]
    Rejected(StateMachineError),
    /// The result was corrected in place since it was reported, so it can only be corrected
    /// again, see [`CompetitionStateMachineExt::correct_match_result`].
    #[error("the result was corrected in place")]
    Corrected,
}

/// Why the result reported for a match could not be corrected in place.
#[derive(Debug, Error)]
pub enum CorrectionError {
    #[error("no result that is in effect was reported for this match")]
    NotReported,
    /// The correction does not apply, see [`CorrectMatchResultError`], e.g. a draw in a match
    /// format without draws, or another winner of a knockout's match.
    #[error(transparent)]
    Refused(TransitionError),
}

/// Why a phase could not be reconfigured.
#[derive(Debug, Error)]
pub enum ReconfigurePhaseError {
    #[error("no phase with this id was added")]
    NotAdded,
    /// The reconfiguration was rejected by the state machine, because the phase cannot be built
    /// from the config, or a later change in the log does not apply to the reconfigured phase, e.g.
    /// the result reported for a match its new format does not schedule. The error names the
    /// change that would no longer apply.
    #[error(transparent)]
    Rejected(#[from] StateMachineError),
}

/// Why a phase could not be removed.
#[derive(Debug, Error)]
pub enum RemovePhaseError {
    #[error("no phase with this id was added")]
    NotAdded,
    #[error("the phase has started")]
    Started,
    /// These phases take entrants from it.
    #[error("other phases take entrants from the phase")]
    InUse(Vec<PhaseId>),
    /// The undo was rejected by the state machine, because a later change in the log depends on
    /// the phase.
    #[error(transparent)]
    Rejected(#[from] StateMachineError),
}

/// Why the start of a phase could not be undone.
#[derive(Debug, Error)]
pub enum UnstartPhaseError {
    /// No phase with this id has started.
    #[error("the phase has not started")]
    NotStarted,
    /// Results are reported in these phases, which undoing the start would unstart.
    #[error("results are reported in the phase")]
    Played(Vec<PhaseId>),
    /// These matches are started ([`StartMatch`]) in the phases undoing the start would unstart, at
    /// least one, and none of the phases has a result.
    #[error("matches of the phase are started")]
    MatchesStarted(Vec<(PhaseId, MatchId)>),
    /// These phases have started, taking entrants from a phase undoing the start would unstart.
    #[error("phases taking entrants from the phase have started")]
    InUse(Vec<PhaseId>),
    /// These phases, started since, would start with other teams without the start: after a
    /// correction, a withdrawal or an absence they took whom the phase had left, see
    /// [`Competition::field_of`].
    #[error("phases started since would start otherwise")]
    StartsOtherwise(Vec<PhaseId>),
    /// The undo was rejected by the state machine, because a later change in the log depends on
    /// the start otherwise.
    #[error(transparent)]
    Rejected(#[from] StateMachineError),
}

/// Why an absence could not be taken back or changed.
#[derive(Debug, Error)]
pub enum ChangeAbsenceError {
    /// No [`MarkAbsent`] in effect marked this absence.
    #[error("the absence is not marked")]
    NotMarked,
    /// The absence changed to does not apply in place of the one marked, e.g. since a round it
    /// covers is played.
    #[error(transparent)]
    Refused(TransitionError),
    /// The change was rejected by the state machine, because a later change in the log depends
    /// on the absence, e.g. the result of a match scheduled after a match it lost by forfeit. The
    /// error names the change that would no longer apply.
    #[error(transparent)]
    Rejected(StateMachineError),
}

/// Why a withdrawal could not be taken back.
#[derive(Debug, Error)]
pub enum ReinstateError {
    /// No [`WithdrawEntrant`] in effect withdrew the entrant.
    #[error("the entrant has not withdrawn")]
    NotWithdrawn,
    /// The undo was rejected by the state machine, because a later change in the log depends on
    /// the withdrawal, e.g. the result of a match scheduled after a match it lost by forfeit, or
    /// the start of a phase it changed the field of. The error names the change that would no
    /// longer apply.
    #[error(transparent)]
    Rejected(#[from] StateMachineError),
}

/// A change to the log that is not made, for [`CompetitionStateMachineExt::effects_of`].
#[derive(Debug, Clone, Copy)]
pub enum Change<'a> {
    /// Undoing the [`LogEntryKind::Apply`] with this id; for a [`ReportMatchResult`], with every
    /// [`CorrectMatchResult`] of its match, as [`CompetitionStateMachineExt::undo_match_result`]
    /// does.
    Undo(TransitionId),
    /// Replacing the transition of the [`LogEntryKind::Apply`] `target` by `with`.
    Replace {
        target: TransitionId,
        with: &'a CompetitionTransition,
    },
}

impl Change<'_> {
    /// The id of the entry changed.
    fn target(&self) -> TransitionId {
        let (Self::Undo(target) | Self::Replace { target, .. }) = self;
        *target
    }
}

/// What a [`Change`] would do to what came after the entry it changes, see
/// [`CompetitionStateMachineExt::effects_of`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Effects {
    /// What is in the way of the change: every result, start of a match, pairing of a round and
    /// change of matches that would no longer apply, in the order of the log. Empty if the change
    /// would be accepted.
    pub conflicts: Vec<Conflict>,
    /// What would no longer exist, by phase, in the order of the phases; none of a phase that keeps
    /// everything.
    pub gone: Vec<Gone>,
}

/// What of a started phase would no longer exist after a [`Change`], since other teams or matches
/// would be there instead. What is only in another order is not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub phase_id: PhaseId,
    /// Its teams that would not be in their division.
    pub teams: Vec<RankingId>,
    /// Its matches, finished or not, whether paired when asked ([`PairRound`]) or scheduled by the
    /// format on its own, e.g. the next one of a knockout whose winner changes.
    pub matches: Vec<MatchId>,
}

/// A reported result, the start of a match, a pairing of a round or a change of matches that would
/// no longer apply after a [`Change`]: the one the log entry `entry` made in the phase `phase_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conflict {
    pub entry: TransitionId,
    pub phase_id: PhaseId,
    pub what: Conflicting,
}

/// What a [`Conflict`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflicting {
    /// The result reported for this match.
    Result(MatchId),
    /// The start of this match, see [`StartMatch`].
    Start(MatchId),
    /// The pairing of a round of a division (by index), see [`PairRound`].
    Pairing { division: usize, round: NonZeroU32 },
    /// A change of the matches of a division (by index), see [`ChangeMatches`].
    Change { division: usize },
}

/// Why the effects of a [`Change`] cannot be told.
#[derive(Debug, Error)]
pub enum EffectsError {
    /// The change targets no [`LogEntryKind::Apply`] in effect.
    #[error("the entry to change is not in effect")]
    NotInEffect,
    /// The transition the [`LogEntryKind::Apply`] with this id runs, or the one a
    /// [`Change::Replace`] runs in its place, would not apply, and reports no result, starts no
    /// match, pairs no round and changes no matches.
    #[error(
        "a change that reports no result, starts no match, pairs no round and changes no matches \
         would no longer apply"
    )]
    Other(TransitionId, #[source] TransitionError),
}

/// Undoing a change by what it did, and replacing a result by its match and reconfiguring a phase
/// by its id rather than by the [`TransitionId`] of the log entry that reported or added it, which
/// is all [`CompetitionStateMachine`] itself takes; finding those entries, and what a change of
/// them would conflict with.
///
/// Each of them appending an entry to the log takes the [`EntryMeta`] of that entry.
///
/// A transition is applied by [`StateMachine::apply_new`], or, as an action of a session, by
/// [`SessionHistory::apply_new`], so that [`SessionHistory::undo_last`] and
/// [`SessionHistory::redo_last`] undo and redo it. A [`SetCompetitionSeed`] is better applied
/// outside any session, since everything random that follows depends on it.
pub trait CompetitionStateMachineExt {
    /// Undoes the result reported for the match `match_id` of the phase `phase_id` by undoing the
    /// latest log entry that is still in effect and reported it, as an action of the session of
    /// `history`, and returns the id of the undo entry appended for that. Every
    /// [`CorrectMatchResult`] of the match in effect is undone before it, in the same action.
    /// Undoing that action, see [`SessionHistory::undo_last`], brings the result back.
    ///
    /// This reaches back arbitrarily far: changes made after the report stay in effect, as long as
    /// none of them depends on it.
    ///
    /// # Errors
    /// Returns [`UndoMatchResultError::NotReported`] if no report for that match is in effect, and
    /// [`UndoMatchResultError::Rejected`] if undoing it would leave a later change in the log
    /// inapplicable. In either case neither the log nor `history` changes.
    ///
    /// # Examples
    /// ```
    /// # use tournament_engine::{
    /// #     EntryMeta, Timestamp,
    /// #     AddEntrant, AddPhase, CompetitionStateMachine, CompetitionStateMachineExt, Entrant,
    /// #     EntrantId, MatchResult, PhaseId, PhasePluginsBuilder, ReportMatchResult, Seed,
    /// #     SetCompetitionSeed, StartCompetition,
    /// #     undoable_state_machine::SessionHistory, uuid::Uuid,
    /// # };
    /// # let phase_id = PhaseId::new(Uuid::from_u128(1));
    /// # let mut machine = CompetitionStateMachine::default();
    /// # let meta = EntryMeta::recorded_at(Timestamp::from_unix_millis(1_764_000_000_000));
    /// # machine.apply_new(SetCompetitionSeed::new(Seed::new(*b"doc-test!!!!")).into(), meta)?;
    /// # for entrant in 0..4 {
    /// #     let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
    /// #     machine.apply_new(AddEntrant::new(entrant).into(), meta)?;
    /// # }
    /// # let plugins = PhasePluginsBuilder::new().build()?;
    /// # machine.apply_new(AddPhase::new(phase_id, plugins).into(), meta)?;
    /// # machine.apply_new(StartCompetition::default().into(), meta)?;
    /// // a round robin between four entrants, with the first and the last match reported
    /// let matches: Vec<_> = machine.current().phases()[&phase_id].divisions()[0]
    ///     .data()
    ///     .matches()
    ///     .keys()
    ///     .copied()
    ///     .collect();
    /// for index in [0, 5] {
    ///     machine.apply_new(
    ///         ReportMatchResult::new(phase_id, matches[index], MatchResult::AWins).into(),
    ///         meta,
    ///     )?;
    /// }
    ///
    /// let mut history = SessionHistory::new();
    /// machine.undo_match_result(&mut history, phase_id, matches[0], meta)?;
    ///
    /// let phase = machine.current().phases()[&phase_id].divisions()[0].data();
    /// assert_eq!(phase.matches()[&matches[0]].result(), None);
    /// assert_eq!(
    ///     phase.matches()[&matches[5]].result(),
    ///     Some(MatchResult::AWins)
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn undo_match_result(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        match_id: MatchId,
        meta: EntryMeta,
    ) -> Result<TransitionId, UndoMatchResultError>;

    /// Replaces the result reported for the match of `report` by `report`, as an action of the
    /// session of `history`, and returns the id of the entry appended for that: a
    /// [`LogEntryKind::Replace`] of the [`ReportMatchResult`] in effect for the match (see
    /// [`Self::reported_by`]). Every change made after it applies as before, so it is accepted as
    /// long as the later results still apply, e.g. where the winner stays. Undoing that action,
    /// see [`SessionHistory::undo_last`], brings the earlier result back.
    ///
    /// Returns `None`, leaving the log unchanged, if `report` enters the match as it was reported
    /// already (see [`Part::is_entered_as`](crate::Part::is_entered_as)).
    ///
    /// # Errors
    /// Returns [`ReplaceMatchResultError::NotReported`] if no report for that match is in effect,
    /// [`ReplaceMatchResultError::Corrected`] if a [`CorrectMatchResult`] of it is in effect,
    /// [`ReplaceMatchResultError::Refused`] if `report` does not apply in its place, and
    /// [`ReplaceMatchResultError::Rejected`] if a later change in the log does not apply after it
    /// ([`Self::effects_of`] names the results among those). In either case neither the log nor
    /// `history` changes.
    ///
    /// # Examples
    /// ```
    /// # use tournament_engine::{
    /// #     EntryMeta, Timestamp,
    /// #     AddEntrant, AddPhase, CompetitionStateMachine, CompetitionStateMachineExt, Entrant,
    /// #     EntrantId, MatchResult, PhaseId, PhasePluginsBuilder, ReportMatchResult, Seed,
    /// #     SetCompetitionSeed, StartCompetition,
    /// #     undoable_state_machine::SessionHistory, uuid::Uuid,
    /// # };
    /// # let phase_id = PhaseId::new(Uuid::from_u128(1));
    /// # let mut machine = CompetitionStateMachine::default();
    /// # let meta = EntryMeta::recorded_at(Timestamp::from_unix_millis(1_764_000_000_000));
    /// # machine.apply_new(SetCompetitionSeed::new(Seed::new(*b"doc-test!!!!")).into(), meta)?;
    /// # for entrant in 0..4 {
    /// #     let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
    /// #     machine.apply_new(AddEntrant::new(entrant).into(), meta)?;
    /// # }
    /// # let plugins = PhasePluginsBuilder::new().build()?;
    /// # machine.apply_new(AddPhase::new(phase_id, plugins).into(), meta)?;
    /// # machine.apply_new(StartCompetition::default().into(), meta)?;
    /// // a round robin between four entrants, its first match won by A
    /// let first = *machine.current().phases()[&phase_id].divisions()[0]
    ///     .data()
    ///     .matches()
    ///     .keys()
    ///     .next()
    ///     .expect("a round robin has matches");
    /// machine.apply_new(
    ///     ReportMatchResult::new(phase_id, first, MatchResult::AWins).into(),
    ///     meta,
    /// )?;
    ///
    /// let mut history = SessionHistory::new();
    /// let won_by_b = ReportMatchResult::new(phase_id, first, MatchResult::BWins);
    /// machine.replace_match_result(&mut history, won_by_b, meta)?;
    ///
    /// let result = |machine: &CompetitionStateMachine| {
    ///     machine.current().phases()[&phase_id].divisions()[0]
    ///         .data()
    ///         .matches()[&first]
    ///         .result()
    /// };
    /// assert_eq!(result(&machine), Some(MatchResult::BWins));
    /// history.undo_last(&mut machine, meta)?;
    /// assert_eq!(result(&machine), Some(MatchResult::AWins));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn replace_match_result(
        &mut self,
        history: &mut SessionHistory,
        report: ReportMatchResult,
        meta: EntryMeta,
    ) -> Result<Option<TransitionId>, ReplaceMatchResultError>;

    /// Corrects the result of the finished match of `report` in place to `report`, as an action
    /// of the session of `history`, and returns the id of the entry appended for that: a
    /// [`CorrectMatchResult`]. Unlike [`Self::replace_match_result`], nothing is replayed: what was
    /// scheduled and reported after the match stays as it is, even where it would not have been
    /// with the corrected result. Undoing that action, see [`SessionHistory::undo_last`], brings
    /// the result before back.
    ///
    /// Returns `None`, leaving the log unchanged, if `report` enters the match as it is (see
    /// [`Part::is_entered_as`](crate::Part::is_entered_as)).
    ///
    /// # Errors
    /// Returns [`CorrectionError::NotReported`] if no report for that match is in effect, and
    /// [`CorrectionError::Refused`] if the correction does not apply, see
    /// [`CorrectMatchResult`]. In either case neither the log nor `history` changes.
    ///
    /// # Examples
    /// ```
    /// # use tournament_engine::{
    /// #     EntryMeta, Timestamp,
    /// #     AddEntrant, AddPhase, CompetitionStateMachine, CompetitionStateMachineExt, Entrant,
    /// #     EntrantId, MatchResult, PhaseId, PhasePluginsBuilder, ReportMatchResult, Seed,
    /// #     SetCompetitionSeed, StartCompetition, Team,
    /// #     plugins::metrics_calculator::{WinsDrawsLosses, WinsDrawsLossesCalculator},
    /// #     undoable_state_machine::SessionHistory, uuid::Uuid,
    /// # };
    /// # let phase_id = PhaseId::new(Uuid::from_u128(1));
    /// # let mut machine = CompetitionStateMachine::default();
    /// # let meta = EntryMeta::recorded_at(Timestamp::from_unix_millis(1_764_000_000_000));
    /// # machine.apply_new(SetCompetitionSeed::new(Seed::new(*b"doc-test!!!!")).into(), meta)?;
    /// # for entrant in 0..4 {
    /// #     let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
    /// #     machine.apply_new(AddEntrant::new(entrant).into(), meta)?;
    /// # }
    /// # let plugins = PhasePluginsBuilder::new()
    /// #     .add_metric(WinsDrawsLossesCalculator)
    /// #     .build()?;
    /// # machine.apply_new(AddPhase::new(phase_id, plugins).into(), meta)?;
    /// # machine.apply_new(StartCompetition::default().into(), meta)?;
    /// // a round robin between four entrants, its first match won by A
    /// let first = &machine.current().phases()[&phase_id].divisions()[0]
    ///     .data()
    ///     .matches()[0];
    /// let (first, b) = (first.id(), first.rankings_of(Team::B)[0]);
    /// machine.apply_new(
    ///     ReportMatchResult::new(phase_id, first, MatchResult::AWins).into(),
    ///     meta,
    /// )?;
    ///
    /// let mut history = SessionHistory::new();
    /// let won_by_b = ReportMatchResult::new(phase_id, first, MatchResult::BWins);
    /// machine.correct_match_result(&mut history, won_by_b, meta)?;
    ///
    /// // the standings count the corrected result
    /// let division = machine.current().phases()[&phase_id].divisions()[0].data();
    /// let winner = &division.rankings()[&b];
    /// assert_eq!(winner.metric::<WinsDrawsLosses>().unwrap().wins, 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn correct_match_result(
        &mut self,
        history: &mut SessionHistory,
        report: ReportMatchResult,
        meta: EntryMeta,
    ) -> Result<Option<TransitionId>, CorrectionError>;

    /// Reconfigures the phase `phase.id()` as if it had been added by `phase`, as an action of
    /// the session of `history`, and returns the id of the entry appended for that: a
    /// [`LogEntryKind::Replace`] of the [`AddPhase`] in effect that added it by `phase`. Every
    /// change made after it applies to the reconfigured phase, so the results reported so far stay
    /// as long as the reconfigured phase schedules their matches as well, and every phase started
    /// after it starts with the field it has then.
    ///
    /// The plugins are built from a draft holding the config of the phase, see
    /// [`Phase::config`](crate::Phase::config), changed as needed. Returns `None`, leaving the log
    /// unchanged, if the phase has its name, sources, config and columns already. The phase keeps
    /// the [`TemplateOrigin`](crate::plugins::template::TemplateOrigin) it was added with, whatever
    /// `phase` says.
    ///
    /// # Errors
    /// Returns [`ReconfigurePhaseError::NotAdded`] if no [`AddPhase`] in effect added a phase with
    /// this id, and [`ReconfigurePhaseError::Rejected`] if `phase` does not apply in its place (see
    /// [`AddPhase`]) or a change made after the phase was added does not apply to the
    /// reconfigured phase. In either case neither the log nor `history` changes.
    ///
    /// # Examples
    /// ```
    /// # use tournament_engine::{
    /// #     EntryMeta, Timestamp,
    /// #     AddEntrant, AddPhase, CompetitionStateMachine, CompetitionStateMachineExt, Entrant,
    /// #     EntrantId, PhaseId, PhasePluginsBuilder, Seed, SetCompetitionSeed, StartCompetition,
    /// #     plugin_factory::config::PluginConfig, plugins::phase_format::RandomRounds,
    /// #     undoable_state_machine::SessionHistory, uuid::Uuid,
    /// # };
    /// # let phase_id = PhaseId::new(Uuid::from_u128(1));
    /// # let mut machine = CompetitionStateMachine::default();
    /// # let meta = EntryMeta::recorded_at(Timestamp::from_unix_millis(1_764_000_000_000));
    /// # machine.apply_new(SetCompetitionSeed::new(Seed::new(*b"doc-test!!!!")).into(), meta)?;
    /// # for entrant in 0..4 {
    /// #     let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
    /// #     machine.apply_new(AddEntrant::new(entrant).into(), meta)?;
    /// # }
    /// # let plugins = PhasePluginsBuilder::new().build()?;
    /// # machine.apply_new(AddPhase::new(phase_id, plugins).into(), meta)?;
    /// # machine.apply_new(StartCompetition::default().into(), meta)?;
    /// // a started round robin, changed into two random rounds of it
    /// let competition = machine.current();
    /// let phase = &competition.phases()[&phase_id];
    /// let plugins = competition
    ///     .phase_draft(phase.sources())
    ///     .with_answers(&phase.config())?
    ///     .with(
    ///         "format",
    ///         PluginConfig::of::<RandomRounds>().with("rounds", 2),
    ///     )?
    ///     .build()
    ///     .expect("the plugins fit together");
    ///
    /// let mut history = SessionHistory::new();
    /// machine.reconfigure_phase(&mut history, AddPhase::new(phase_id, plugins), meta)?;
    ///
    /// // the phase was started in its new format: two rounds of two matches
    /// let phase = &machine.current().phases()[&phase_id];
    /// assert_eq!(
    ///     format!("{:?}", phase.plugins().format()),
    ///     "RandomRounds { rounds: 2 }"
    /// );
    /// assert_eq!(phase.divisions()[0].data().matches().len(), 4);
    ///
    /// // undoing the reconfiguration plays the phase as a round robin again
    /// history.undo_last(&mut machine, meta)?;
    /// let phase = &machine.current().phases()[&phase_id];
    /// assert_eq!(format!("{:?}", phase.plugins().format()), "RoundRobin");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn reconfigure_phase(
        &mut self,
        history: &mut SessionHistory,
        phase: AddPhase,
        meta: EntryMeta,
    ) -> Result<Option<TransitionId>, ReconfigurePhaseError>;

    /// Removes the phase `phase_id` by undoing the [`AddPhase`] in effect that added it, as an
    /// action of the session of `history`, and returns the id of the undo entry appended for that.
    /// Undoing that action, see [`SessionHistory::undo_last`], brings the phase back.
    ///
    /// # Errors
    /// Returns [`RemovePhaseError::NotAdded`] if no [`AddPhase`] in effect added a phase with this
    /// id, [`RemovePhaseError::Started`] if it has started, [`RemovePhaseError::InUse`] if other
    /// phases take entrants from it, and [`RemovePhaseError::Rejected`] if a later change in the
    /// log depends on it otherwise. In either case neither the log nor `history` changes.
    fn remove_phase(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        meta: EntryMeta,
    ) -> Result<TransitionId, RemovePhaseError>;

    /// Undoes the start of the phase `phase_id` by undoing the transition in effect that started
    /// it, as an action of the session of `history`, and returns the id of the undo entry appended
    /// for that. Undoing that action, see [`SessionHistory::undo_last`], starts the phase again.
    ///
    /// A phase that takes entrants from phases was started by a [`StartPhase`]; one fed by the
    /// registration alone started with the competition, by the [`StartCompetition`], so undoing
    /// its start unstarts the competition and every phase that started with it. Starting it again
    /// draws the same lots, which come from the competition's seed.
    ///
    /// # Errors
    /// Returns [`UnstartPhaseError::NotStarted`] if no phase with this id has started,
    /// [`UnstartPhaseError::InUse`] if a phase taking entrants from a phase it would unstart has
    /// started, [`UnstartPhaseError::Played`] if a result is reported in one of those,
    /// [`UnstartPhaseError::StartsOtherwise`] if a phase started since would start otherwise, and
    /// [`UnstartPhaseError::Rejected`] if a later change in the log depends on the start
    /// otherwise. In either case neither the log nor `history` changes.
    fn unstart_phase(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        meta: EntryMeta,
    ) -> Result<TransitionId, UnstartPhaseError>;

    /// The id of the log entry in effect that started the phase `phase_id`, which
    /// [`Self::unstart_phase`] undoes: its [`StartPhase`], or the [`StartCompetition`] for a phase
    /// fed by the registration alone.
    ///
    /// # Errors
    /// Returns why [`Self::unstart_phase`] would refuse to undo it, except for
    /// [`UnstartPhaseError::Rejected`], which only undoing it finds out.
    fn started_by(&self, phase_id: PhaseId) -> Result<TransitionId, UnstartPhaseError>;

    /// Takes the start of the match `match_id` of the phase `phase_id` back, by undoing its
    /// [`StartMatch`] in effect, or every one if it was moved, the latest first, as one action of
    /// `history`. Returns the id of the last entry this appends; `None` if the match was not
    /// started, and then nothing changed.
    fn take_back_start(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        match_id: MatchId,
        meta: EntryMeta,
    ) -> Option<TransitionId>;

    /// Takes back `absence` of the phase `phase_id` by undoing the [`MarkAbsent`] in effect that
    /// marked it, as an action of the session of `history`, and returns the id of the undo entry
    /// appended for that: the matches it lost by forfeit are open again, and the byes it gave
    /// are gone.
    ///
    /// # Errors
    /// Returns [`ChangeAbsenceError::NotMarked`] if no [`MarkAbsent`] in effect marked it, and
    /// [`ChangeAbsenceError::Rejected`] if a later change in the log depends on it. In either case
    /// neither the log nor `history` changes.
    fn take_back_absence(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        absence: &Absence,
        meta: EntryMeta,
    ) -> Result<TransitionId, ChangeAbsenceError>;

    /// Marks `absence` in the phase `phase_id` by a [`MarkAbsent`], as an action of the session of
    /// `history`. Where the format keeps who won, as a knockout does with who moved on, and the
    /// ranking won a match of a round of it by the absence of the other side, the first such match
    /// is reported as lost by both instead, see [`Self::report_over_absence`], with `absence`
    /// marked for the rounds before and after it alone.
    ///
    /// # Errors
    /// Returns [`OverAbsenceError::Refused`] if the absence does not apply, with the
    /// [`MarkAbsentError`], and where a match is reported instead, any error of
    /// [`Self::report_over_absence`]. In either case neither the log nor `history` changes.
    fn mark_absent(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        absence: Absence,
        meta: EntryMeta,
    ) -> Result<(), OverAbsenceError>;

    /// Reports `report` for a match the absence of a side, or of both, decided (see
    /// [`DivisionData::is_decided_by_absence`](crate::DivisionData::is_decided_by_absence)), as one
    /// action of the session of `history`: each absence that decided it is ended before the round
    /// of the match, or undone where it starts with it, and marked again from the round after on
    /// where it went on, and the match is reported. From then on, its result is one reported, which
    /// changes no more with an absence. The log does not change if the match has the result
    /// already.
    ///
    /// # Errors
    /// Returns [`OverAbsenceError::NotDecidedByAbsence`] if no absence decided the match,
    /// [`OverAbsenceError::Withdrawn`] if an entrant of it has withdrawn,
    /// [`OverAbsenceError::Conflicts`] if changes made since would not apply with the match open,
    /// even where they would with the result reported, and [`OverAbsenceError::Refused`] if the
    /// report does not apply. In either case neither the log nor `history` changes.
    fn report_over_absence(
        &mut self,
        history: &mut SessionHistory,
        report: ReportMatchResult,
        meta: EntryMeta,
    ) -> Result<(), OverAbsenceError>;

    /// Changes `absence` of the phase `phase_id` to `with` by replacing the [`MarkAbsent`] in
    /// effect that marked it, as an action of the session of `history`, and returns the id of the
    /// entry appended for that, e.g. to end it before a later round: what the rounds both cover
    /// got stays as it is.
    ///
    /// # Errors
    /// Returns [`ChangeAbsenceError::NotMarked`] if no [`MarkAbsent`] in effect marked it,
    /// [`ChangeAbsenceError::Refused`] if `with` would not apply in its place, and
    /// [`ChangeAbsenceError::Rejected`] if a later change in the log does not apply after it. In
    /// either case neither the log nor `history` changes.
    fn change_absence(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        absence: &Absence,
        with: Absence,
        meta: EntryMeta,
    ) -> Result<TransitionId, ChangeAbsenceError>;

    /// Takes back the withdrawal of the entrant `entrant_id` by undoing the [`WithdrawEntrant`] in
    /// effect that withdrew them, as an action of the session of `history`, and returns the id of
    /// the undo entry appended for that.
    ///
    /// # Errors
    /// Returns [`ReinstateError::NotWithdrawn`] if no [`WithdrawEntrant`] in effect withdrew them,
    /// and [`ReinstateError::Rejected`] if a later change in the log depends on it. In either case
    /// neither the log nor `history` changes.
    fn reinstate(
        &mut self,
        history: &mut SessionHistory,
        entrant_id: EntrantId,
        meta: EntryMeta,
    ) -> Result<TransitionId, ReinstateError>;

    /// The id of the [`WithdrawEntrant`] entry in effect that withdrew the entrant `entrant_id`;
    /// `None` if there is none.
    fn withdrawn_by(&self, entrant_id: EntrantId) -> Option<TransitionId>;

    /// The id of the [`MarkAbsent`] entry in effect that marked `absence` in the phase `phase_id`;
    /// `None` if there is none.
    fn marked_by(&self, phase_id: PhaseId, absence: &Absence) -> Option<TransitionId>;

    /// The id of the log entry in effect that reported the result of the match `match_id` of the
    /// phase `phase_id`: the latest [`ReportMatchResult`] in effect for it, which
    /// [`Self::undo_match_result`] undoes. `None` if there is none.
    fn reported_by(&self, phase_id: PhaseId, match_id: MatchId) -> Option<TransitionId>;

    /// Undoes the pairing of the latest round the division `division` (by index) of the phase
    /// `phase_id` paired when asked, its [`PairRound`] in effect (see [`Self::paired_by`]), as an
    /// action of the session of `history`, and returns the id of the undo entry appended for that
    /// with the round. The matches and byes of the round go, and the round is the one to pair
    /// again; every change of the division's matches since ([`ChangeMatches`]), which applies only
    /// to the round as paired, is undone with it, in the same action. Undoing that action pairs it
    /// again, changed as it was.
    ///
    /// # Errors
    /// Returns [`UnpairRoundError::NotPaired`] if no pairing of the division is in effect, and
    /// [`UnpairRoundError::Rejected`] if a later change in the log depends on it, e.g. a result of
    /// the round ([`Self::effects_of`] names them). In either case neither the log nor `history`
    /// changes.
    fn unpair_round(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        division: usize,
        meta: EntryMeta,
    ) -> Result<(TransitionId, NonZeroU32), UnpairRoundError>;

    /// The id of the latest [`PairRound`] entry in effect for the division `division` (by index)
    /// of the phase `phase_id`, with the round it paired, which [`Self::unpair_round`] undoes.
    /// `None` if there is none.
    fn paired_by(&self, phase_id: PhaseId, division: usize) -> Option<(TransitionId, NonZeroU32)>;

    /// The ids of the [`CorrectMatchResult`] entries in effect for the match `match_id` of the
    /// phase `phase_id`, in log order: empty if its result was not corrected in place.
    fn corrected_by(&self, phase_id: PhaseId, match_id: MatchId) -> Vec<TransitionId>;

    /// The id of the [`AddPhase`] entry in effect that added the phase `phase_id`, which
    /// [`Self::reconfigure_phase`] replaces. `None` if there is none.
    fn added_by(&self, phase_id: PhaseId) -> Option<TransitionId>;

    /// What `change` would do to what came after the entry it changes, from a single replay of the
    /// log: what is in its way, and what would no longer exist. In the way is each result whose
    /// match the changed competition does not schedule, has finished already or does not accept the
    /// result for, each pairing of a round that is not the round to pair then (see [`PairRound`])
    /// and each change of matches ([`ChangeMatches`]) that does not fit them then. These are
    /// skipped, so that every one depending on another is listed too, and what they did counts as
    /// gone. The log and the competition are not changed.
    ///
    /// It replays the log as making the change does, so it is meant for asking before a change what
    /// it would redraw, and for naming what is in the way of one refused.
    ///
    /// # Errors
    /// Returns [`EffectsError::NotInEffect`] if `change` targets no [`LogEntryKind::Apply`] in
    /// effect, and [`EffectsError::Other`] if a transition reporting no result, pairing no round
    /// and changing no matches would not apply, such as the one `change` replaces with.
    ///
    /// # Examples
    /// ```
    /// # use tournament_engine::{
    /// #     EntryMeta, Timestamp,
    /// #     AddEntrant, AddPhase, CompetitionStateMachine, CompetitionStateMachineExt, Entrant,
    /// #     EntrantId, MatchId, MatchResult, PhaseId, PhasePluginsBuilder, ReportMatchResult,
    /// #     Seed, SetCompetitionSeed, StartCompetition,
    /// #     plugins::phase_format::SingleElimination,
    /// #     transitions::{Change, Conflict, Conflicting},
    /// #     uuid::Uuid,
    /// # };
    /// # let phase_id = PhaseId::new(Uuid::from_u128(1));
    /// # let mut machine = CompetitionStateMachine::default();
    /// # let meta = EntryMeta::recorded_at(Timestamp::from_unix_millis(1_764_000_000_000));
    /// # machine.apply_new(SetCompetitionSeed::new(Seed::new(*b"doc-test!!!!")).into(), meta)?;
    /// # for entrant in 0..4 {
    /// #     let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
    /// #     machine.apply_new(AddEntrant::new(entrant).into(), meta)?;
    /// # }
    /// # let plugins = PhasePluginsBuilder::new()
    /// #     .format(SingleElimination::new())
    /// #     .build()?;
    /// # machine.apply_new(AddPhase::new(phase_id, plugins).into(), meta)?;
    /// # machine.apply_new(StartCompetition::default().into(), meta)?;
    /// # let matches = |machine: &CompetitionStateMachine| -> Vec<MatchId> {
    /// #     let phase = &machine.current().phases()[&phase_id];
    /// #     phase.divisions()[0].data().matches().keys().copied().collect()
    /// # };
    /// // a knockout between four entrants: both semifinals reported, then the final
    /// let semifinals = matches(&machine);
    /// let report = |match_id, result| ReportMatchResult::new(phase_id, match_id, result).into();
    /// let first = machine.apply_new(report(semifinals[0], MatchResult::AWins), meta)?;
    /// machine.apply_new(report(semifinals[1], MatchResult::AWins), meta)?;
    /// let r#final = matches(&machine)[2];
    /// let final_reported = machine.apply_new(report(r#final, MatchResult::BWins), meta)?;
    ///
    /// // without the first semifinal, the final is not played
    /// assert_eq!(
    ///     machine.effects_of(Change::Undo(first))?.conflicts,
    ///     [Conflict {
    ///         entry: final_reported,
    ///         phase_id,
    ///         what: Conflicting::Result(r#final)
    ///     }]
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn effects_of(&self, change: Change<'_>) -> Result<Effects, EffectsError>;
}

impl CompetitionStateMachineExt for CompetitionStateMachine {
    fn undo_match_result(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        match_id: MatchId,
        meta: EntryMeta,
    ) -> Result<TransitionId, UndoMatchResultError> {
        let target = self
            .reported_by(phase_id, match_id)
            .ok_or(UndoMatchResultError::NotReported)?;
        let corrections = self.corrected_by(phase_id, match_id);
        let undos: Vec<_> = corrections
            .into_iter()
            .rev()
            .chain([target])
            .map(|target| LogEntry::new(TransitionId::new(), LogEntryKind::Undo(target), meta))
            .collect();
        let id = undos.last().expect("the report is undone").id();
        history.apply_all(self, undos)?;
        Ok(id)
    }

    fn replace_match_result(
        &mut self,
        history: &mut SessionHistory,
        report: ReportMatchResult,
        meta: EntryMeta,
    ) -> Result<Option<TransitionId>, ReplaceMatchResultError> {
        let target = self
            .reported_by(report.phase_id(), report.match_id())
            .ok_or(ReplaceMatchResultError::NotReported)?;
        if !self
            .corrected_by(report.phase_id(), report.match_id())
            .is_empty()
        {
            return Err(ReplaceMatchResultError::Corrected);
        }
        if let Some(CompetitionTransition::ReportMatchResult(reported)) =
            self.effective_transition(target)
            && reported.contest().is_entered_as(report.contest())
        {
            return Ok(None);
        }
        let id = TransitionId::new();
        let with = report.into();
        history
            .apply(
                self,
                LogEntry::new(id, LogEntryKind::Replace { target, with }, meta),
            )
            .map_err(|error| match error {
                // the state machine names a replacement that does not apply by the replacing entry
                StateMachineError::Transition(failed, error) if failed == id => {
                    ReplaceMatchResultError::Refused(error)
                }
                error => ReplaceMatchResultError::Rejected(error),
            })?;
        Ok(Some(id))
    }

    fn correct_match_result(
        &mut self,
        history: &mut SessionHistory,
        report: ReportMatchResult,
        meta: EntryMeta,
    ) -> Result<Option<TransitionId>, CorrectionError> {
        let (phase_id, match_id) = (report.phase_id(), report.match_id());
        if self.reported_by(phase_id, match_id).is_none() {
            return Err(CorrectionError::NotReported);
        }
        let current = self
            .current()
            .phase(&phase_id)
            .and_then(|phase| phase.division_of(&match_id))
            .map(|(_, division)| division.data().matches()[&match_id].contest());
        if current.is_some_and(|contest| contest.is_entered_as(report.contest())) {
            return Ok(None);
        }
        let id = TransitionId::new();
        let correction = CorrectMatchResult::new(report).into();
        history
            .apply(
                self,
                LogEntry::new(id, LogEntryKind::Apply(correction), meta),
            )
            .map_err(|error| match error {
                StateMachineError::Transition(_, error) => CorrectionError::Refused(error),
                error => {
                    unreachable!("a new entry appended is refused only by its transition: {error}")
                }
            })?;
        Ok(Some(id))
    }

    fn reconfigure_phase(
        &mut self,
        history: &mut SessionHistory,
        phase: AddPhase,
        meta: EntryMeta,
    ) -> Result<Option<TransitionId>, ReconfigurePhaseError> {
        let target = self
            .added_by(phase.id())
            .ok_or(ReconfigurePhaseError::NotAdded)?;
        if self.current().phase(&phase.id()).is_some_and(|added| {
            added.name() == phase.name()
                && added.sources() == phase.sources()
                && added.config() == phase.plugins().config()
                && added.columns() == phase.columns()
        }) {
            return Ok(None);
        }
        // where the phase came from stays with it
        let template = self
            .current()
            .phase(&phase.id())
            .and_then(|added| added.template().cloned());
        let id = TransitionId::new();
        let with = phase.with_template(template).into();
        history.apply(
            self,
            LogEntry::new(id, LogEntryKind::Replace { target, with }, meta),
        )?;
        Ok(Some(id))
    }

    fn remove_phase(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        meta: EntryMeta,
    ) -> Result<TransitionId, RemovePhaseError> {
        let target = self.added_by(phase_id).ok_or(RemovePhaseError::NotAdded)?;
        let competition = self.current();
        if competition
            .phase(&phase_id)
            .is_some_and(|phase| phase.is_started())
        {
            return Err(RemovePhaseError::Started);
        }
        let users: Vec<_> = competition
            .phases()
            .values()
            .filter(|phase| {
                phase
                    .sources()
                    .iter()
                    .any(|source| source.of() == SourceOf::Phase(phase_id))
            })
            .map(|phase| phase.id())
            .collect();
        if !users.is_empty() {
            return Err(RemovePhaseError::InUse(users));
        }
        let id = TransitionId::new();
        history.apply(self, LogEntry::new(id, LogEntryKind::Undo(target), meta))?;
        Ok(id)
    }

    fn unstart_phase(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        meta: EntryMeta,
    ) -> Result<TransitionId, UnstartPhaseError> {
        let target = self.started_by(phase_id)?;
        let id = TransitionId::new();
        history.apply(self, LogEntry::new(id, LogEntryKind::Undo(target), meta))?;
        Ok(id)
    }

    fn started_by(&self, phase_id: PhaseId) -> Result<TransitionId, UnstartPhaseError> {
        let competition = self.current();
        let with_competition = competition
            .phase(&phase_id)
            .filter(|phase| phase.is_started())
            .ok_or(UnstartPhaseError::NotStarted)?
            .is_fed_by_registration_alone();
        let unstarted: Vec<_> = competition
            .phases()
            .values()
            .filter(|phase| {
                phase.is_started()
                    && if with_competition {
                        phase.is_fed_by_registration_alone()
                    } else {
                        phase.id() == phase_id
                    }
            })
            .collect();
        let users: Vec<_> = competition
            .phases()
            .values()
            .filter(|phase| {
                phase.is_started()
                    && phase.sources().iter().any(|source| {
                        unstarted
                            .iter()
                            .any(|from| source.of() == SourceOf::Phase(from.id()))
                    })
            })
            .map(|phase| phase.id())
            .collect();
        if !users.is_empty() {
            return Err(UnstartPhaseError::InUse(users));
        }
        let played: Vec<_> = unstarted
            .iter()
            .filter(|phase| {
                phase.divisions().iter().any(|division| {
                    division
                        .data()
                        .matches()
                        .values()
                        .any(|r#match| r#match.is_finished())
                })
            })
            .map(|phase| phase.id())
            .collect();
        if !played.is_empty() {
            return Err(UnstartPhaseError::Played(played));
        }
        let playing: Vec<_> = competition
            .playing()
            .filter(|(id, ..)| unstarted.iter().any(|phase| phase.id() == *id))
            .map(|(id, r#match, _)| (id, r#match.id()))
            .collect();
        if !playing.is_empty() {
            return Err(UnstartPhaseError::MatchesStarted(playing));
        }
        let target = self
            .rev_in_effect_applied()
            .find_map(|(id, transition)| match transition {
                CompetitionTransition::StartPhase(start) if start.phase_id() == phase_id => {
                    Some(id)
                }
                CompetitionTransition::StartCompetition(_) if with_competition => Some(id),
                _ => None,
            })
            .ok_or(UnstartPhaseError::NotStarted)?;
        // whom another phase takes depends on this start only where the places changed since, by a
        // correction, a withdrawal or an absence from the round of a bye that counted, so that
        // nothing is replayed otherwise
        let places_changed = !with_competition
            && self
                .rev_in_effect_applied()
                .take_while(|&(id, _)| id != target)
                .any(|(_, transition)| {
                    matches!(
                        transition,
                        CompetitionTransition::CorrectMatchResult(_)
                            | CompetitionTransition::WithdrawEntrant(_)
                            | CompetitionTransition::MarkAbsent(_)
                    )
                });
        if places_changed && let Ok((replayed, _)) = replayed_with(self, &[Change::Undo(target)]) {
            // compared as a whole: one that would only gain an entrant loses no team or match
            let field = |phase: &Phase| -> Vec<Vec<RankingId>> {
                let divisions = phase.divisions().iter();
                divisions
                    .map(|division| division.data().rankings().keys().copied().collect())
                    .collect()
            };
            let others: Vec<_> = competition
                .phases()
                .values()
                .filter(|phase| phase.id() != phase_id)
                .filter(|phase| replayed.phase(&phase.id()).map(field) != Some(field(phase)))
                .map(Phase::id)
                .collect();
            if !others.is_empty() {
                return Err(UnstartPhaseError::StartsOtherwise(others));
            }
        }
        Ok(target)
    }

    fn take_back_start(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        match_id: MatchId,
        meta: EntryMeta,
    ) -> Option<TransitionId> {
        let undos: Vec<_> = self
            .rev_in_effect_applied()
            .filter(|(_, transition)| {
                matches!(
                    transition,
                    CompetitionTransition::StartMatch(start)
                        if (start.phase_id(), start.match_id()) == (phase_id, match_id)
                )
            })
            .map(|(target, _)| LogEntry::new(TransitionId::new(), LogEntryKind::Undo(target), meta))
            .collect();
        let id = undos.last()?.id();
        history
            .apply_all(self, undos)
            .expect("nothing depends on the start of a match");
        Some(id)
    }

    fn take_back_absence(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        absence: &Absence,
        meta: EntryMeta,
    ) -> Result<TransitionId, ChangeAbsenceError> {
        let target = self
            .marked_by(phase_id, absence)
            .ok_or(ChangeAbsenceError::NotMarked)?;
        let id = TransitionId::new();
        history
            .apply(self, LogEntry::new(id, LogEntryKind::Undo(target), meta))
            .map_err(ChangeAbsenceError::Rejected)?;
        Ok(id)
    }

    fn mark_absent(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        absence: Absence,
        meta: EntryMeta,
    ) -> Result<(), OverAbsenceError> {
        over_absence::mark_absent(self, history, phase_id, absence, meta)
    }

    fn report_over_absence(
        &mut self,
        history: &mut SessionHistory,
        report: ReportMatchResult,
        meta: EntryMeta,
    ) -> Result<(), OverAbsenceError> {
        over_absence::report(self, history, report, [], meta)
    }

    fn change_absence(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        absence: &Absence,
        with: Absence,
        meta: EntryMeta,
    ) -> Result<TransitionId, ChangeAbsenceError> {
        let target = self
            .marked_by(phase_id, absence)
            .ok_or(ChangeAbsenceError::NotMarked)?;
        let with = CompetitionTransition::from(MarkAbsent::new(phase_id, with));
        let id = TransitionId::new();
        history
            .apply(
                self,
                LogEntry::new(id, LogEntryKind::Replace { target, with }, meta),
            )
            .map_err(|error| match error {
                // the state machine names a replacement that does not apply by the replacing entry
                StateMachineError::Transition(failed, error) if failed == id => {
                    ChangeAbsenceError::Refused(error)
                }
                error => ChangeAbsenceError::Rejected(error),
            })?;
        Ok(id)
    }

    fn reinstate(
        &mut self,
        history: &mut SessionHistory,
        entrant_id: EntrantId,
        meta: EntryMeta,
    ) -> Result<TransitionId, ReinstateError> {
        let target = self
            .withdrawn_by(entrant_id)
            .ok_or(ReinstateError::NotWithdrawn)?;
        let id = TransitionId::new();
        history.apply(self, LogEntry::new(id, LogEntryKind::Undo(target), meta))?;
        Ok(id)
    }

    fn withdrawn_by(&self, entrant_id: EntrantId) -> Option<TransitionId> {
        self.rev_in_effect_applied().find_map(|(id, transition)| {
            matches!(
                transition,
                CompetitionTransition::WithdrawEntrant(withdrawn)
                    if withdrawn.entrant_id() == entrant_id
            )
            .then_some(id)
        })
    }

    fn marked_by(&self, phase_id: PhaseId, absence: &Absence) -> Option<TransitionId> {
        self.rev_in_effect_applied().find_map(|(id, transition)| {
            matches!(
                transition,
                CompetitionTransition::MarkAbsent(marked)
                    if marked.phase_id() == phase_id && marked.absence() == absence
            )
            .then_some(id)
        })
    }

    fn reported_by(&self, phase_id: PhaseId, match_id: MatchId) -> Option<TransitionId> {
        self.rev_in_effect_applied().find_map(|(id, transition)| {
            matches!(
                transition,
                CompetitionTransition::ReportMatchResult(report)
                    if (report.phase_id(), report.match_id()) == (phase_id, match_id)
            )
            .then_some(id)
        })
    }

    fn unpair_round(
        &mut self,
        history: &mut SessionHistory,
        phase_id: PhaseId,
        division: usize,
        meta: EntryMeta,
    ) -> Result<(TransitionId, NonZeroU32), UnpairRoundError> {
        let (target, round) = self
            .paired_by(phase_id, division)
            .ok_or(UnpairRoundError::NotPaired)?;
        // the changes of the division's matches since, latest first, which apply only to the round
        // as paired
        let changes: Vec<_> = self
            .rev_in_effect_applied()
            .take_while(|(id, _)| *id != target)
            .filter_map(|(id, transition)| {
                matches!(
                    transition,
                    CompetitionTransition::ChangeMatches(change)
                        if (change.phase_id(), change.division()) == (phase_id, division)
                )
                .then_some(id)
            })
            .collect();
        let id = TransitionId::new();
        let undos = changes
            .into_iter()
            .map(|change| LogEntry::new(TransitionId::new(), LogEntryKind::Undo(change), meta))
            .chain([LogEntry::new(id, LogEntryKind::Undo(target), meta)]);
        history.apply_all(self, undos)?;
        Ok((id, round))
    }

    fn paired_by(&self, phase_id: PhaseId, division: usize) -> Option<(TransitionId, NonZeroU32)> {
        self.rev_in_effect_applied()
            .find_map(|(id, transition)| match transition {
                CompetitionTransition::PairRound(paired)
                    if (paired.phase_id(), paired.division()) == (phase_id, division) =>
                {
                    Some((id, paired.round()))
                }
                _ => None,
            })
    }

    fn corrected_by(&self, phase_id: PhaseId, match_id: MatchId) -> Vec<TransitionId> {
        let mut corrections: Vec<_> = self
            .rev_in_effect_applied()
            .filter_map(|(id, transition)| {
                matches!(
                    transition,
                    CompetitionTransition::CorrectMatchResult(correction)
                        if (correction.report().phase_id(), correction.report().match_id())
                            == (phase_id, match_id)
                )
                .then_some(id)
            })
            .collect();
        corrections.reverse();
        corrections
    }

    fn added_by(&self, phase_id: PhaseId) -> Option<TransitionId> {
        // a replacement of an `AddPhase` made by `reconfigure_phase` adds the same phase, so the
        // transition that runs in place of the entry adds it, whether replaced or not
        self.rev_in_effect_applied().find_map(|(id, transition)| {
            matches!(
                transition,
                CompetitionTransition::AddPhase(added) if added.id() == phase_id
            )
            .then_some(id)
        })
    }

    fn effects_of(&self, change: Change<'_>) -> Result<Effects, EffectsError> {
        let (competition, conflicts) = replayed_with(self, &[change])?;
        Ok(Effects {
            conflicts,
            gone: gone(self.current(), &competition),
        })
    }
}

/// The competition the log of `machine` replays into with `changes` made, each of another entry,
/// but without the changes that would not apply then, which are returned too, see
/// [`CompetitionStateMachineExt::effects_of`].
fn replayed_with(
    machine: &CompetitionStateMachine,
    changes: &[Change<'_>],
) -> Result<(Competition, Vec<Conflict>), EffectsError> {
    // undoing a report undoes the corrections of its match with it
    let mut reopened = Vec::new();
    for change in changes {
        let changed = machine
            .effective_transition(change.target())
            .ok_or(EffectsError::NotInEffect)?;
        if let (Change::Undo(_), CompetitionTransition::ReportMatchResult(report)) =
            (change, changed)
        {
            reopened.push((report.phase_id(), report.match_id()));
        }
    }
    // as `StateMachine` replays its log, but with `changes` made, and skipping each report,
    // start of a match, pairing of a round or change of matches that does not apply rather than
    // stopping there: the matches it would have scheduled are missing then, so the reports,
    // starts, pairings and changes depending on it are skipped as well
    let mut competition = Competition::default();
    let mut conflicts = Vec::new();
    for entry in machine.log() {
        // `None` for any entry but an `Apply` in effect; that of its replacement if replaced
        let Some(transition) = machine.effective_transition(entry.id()) else {
            continue;
        };
        let change = changes.iter().find(|change| change.target() == entry.id());
        let transition = match change {
            Some(Change::Undo(_)) => continue,
            Some(Change::Replace { with, .. }) => with,
            None => transition,
        };
        if let CompetitionTransition::CorrectMatchResult(correction) = transition
            && reopened.contains(&(
                correction.report().phase_id(),
                correction.report().match_id(),
            ))
        {
            continue;
        }
        if let Err(error) = transition.check_applicable(&competition) {
            if change.is_some() {
                return Err(EffectsError::Other(entry.id(), error));
            }
            let (phase_id, what) = match transition {
                CompetitionTransition::ReportMatchResult(report)
                | CompetitionTransition::CorrectMatchResult(CorrectMatchResult(report)) => {
                    (report.phase_id(), Conflicting::Result(report.match_id()))
                }
                CompetitionTransition::StartMatch(start) => {
                    (start.phase_id(), Conflicting::Start(start.match_id()))
                }
                CompetitionTransition::PairRound(paired) => (
                    paired.phase_id(),
                    Conflicting::Pairing {
                        division: paired.division(),
                        round: paired.round(),
                    },
                ),
                CompetitionTransition::ChangeMatches(change) => (
                    change.phase_id(),
                    Conflicting::Change {
                        division: change.division(),
                    },
                ),
                _ => return Err(EffectsError::Other(entry.id(), error)),
            };
            conflicts.push(Conflict {
                entry: entry.id(),
                phase_id,
                what,
            });
            continue;
        }
        transition.apply(&mut competition);
    }
    Ok((competition, conflicts))
}

/// What of `played` is not in `replayed`, the same competition with a change made.
fn gone(played: &Competition, replayed: &Competition) -> Vec<Gone> {
    let gone_of = |(phase_id, phase): (&PhaseId, &Phase)| {
        let mut gone = Gone {
            phase_id: *phase_id,
            teams: Vec::new(),
            matches: Vec::new(),
        };
        for (index, division) in phase.divisions().iter().enumerate() {
            let before = division.data();
            let after = replayed
                .phase(phase_id)
                .and_then(|phase| phase.divisions().get(index))
                .map(Division::data);
            let kept = |has: &dyn Fn(&DivisionData) -> bool| after.is_some_and(has);
            gone.teams.extend(
                (before.rankings().keys())
                    .filter(|id| !kept(&|after| after.rankings().contains_key(*id))),
            );
            gone.matches.extend(
                (before.matches().keys())
                    .filter(|id| !kept(&|after| after.matches().contains_key(*id))),
            );
        }
        (!gone.teams.is_empty() || !gone.matches.is_empty()).then_some(gone)
    };
    played.phases().iter().filter_map(gone_of).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use plugin_factory::config::Config;
    use uuid::Uuid;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::{
        EnteredValue, Entrant, EntrantId, Match, MatchResult, PhasePluginsBuilder, Seed, Sides,
        Source,
        plugins::{
            match_format::{SCORE, Scored},
            metrics_calculator::{WinsDrawsLosses, WinsDrawsLossesCalculator},
            phase_format::{MonsterDyp, SingleElimination},
        },
    };

    fn phase_id() -> PhaseId {
        PhaseId::new(Uuid::from_u128(0xfa5e))
    }

    #[track_caller]
    fn undo(machine: &mut CompetitionStateMachine, target: TransitionId) -> TransitionId {
        let id = TransitionId::new();
        machine
            .apply(LogEntry::new(
                id,
                LogEntryKind::Undo(target),
                EntryMeta::default(),
            ))
            .expect("the undo must be accepted");
        id
    }

    /// A started knockout between four entrants, which schedules two semifinals and, once both of
    /// them are reported, the final.
    fn knockout() -> CompetitionStateMachine {
        knockout_of(4)
    }

    /// A started knockout between `entrants` entrants, which schedules a match once the matches
    /// deciding who plays it are reported.
    fn knockout_of(entrants: u128) -> CompetitionStateMachine {
        started(
            entrants,
            PhasePluginsBuilder::new().format(SingleElimination::new()),
        )
    }

    /// A started knockout between four entrants decided by a score.
    fn scored_knockout() -> CompetitionStateMachine {
        started(
            4,
            PhasePluginsBuilder::new()
                .format(SingleElimination::new())
                .match_format(Scored::new(None)),
        )
    }

    /// A started competition of `entrants` entrants and the phase `plugins` builds.
    fn started(entrants: u128, plugins: PhasePluginsBuilder) -> CompetitionStateMachine {
        let mut machine = CompetitionStateMachine::default();
        machine
            .apply_new(
                SetCompetitionSeed::new(Seed::new(*b"undo-test!!!")).into(),
                EntryMeta::default(),
            )
            .unwrap();
        for entrant in 0..entrants {
            let entrant = Entrant::new(EntrantId::new(Uuid::from_u128(entrant)));
            machine
                .apply_new(AddEntrant::new(entrant).into(), EntryMeta::default())
                .unwrap();
        }
        let plugins = plugins.build().unwrap();
        machine
            .apply_new(
                AddPhase::new(phase_id(), plugins).into(),
                EntryMeta::default(),
            )
            .unwrap();
        machine
            .apply_new(StartCompetition::default().into(), EntryMeta::default())
            .unwrap();
        machine
    }

    /// The config of the phase as it is played.
    fn config(machine: &CompetitionStateMachine) -> Config {
        machine.current().phases()[&phase_id()].config()
    }

    /// The matches of the phase, in the order they were scheduled in.
    fn matches(machine: &CompetitionStateMachine) -> Vec<MatchId> {
        machine.current().phases()[&phase_id()].divisions()[0]
            .data()
            .matches()
            .keys()
            .copied()
            .collect()
    }

    fn result_of(machine: &CompetitionStateMachine, match_id: MatchId) -> Option<MatchResult> {
        machine.current().phases()[&phase_id()].divisions()[0]
            .data()
            .matches()[&match_id]
            .result()
    }

    #[track_caller]
    fn report(machine: &mut CompetitionStateMachine, match_id: MatchId) -> TransitionId {
        machine
            .apply_new(
                ReportMatchResult::new(phase_id(), match_id, MatchResult::AWins).into(),
                EntryMeta::default(),
            )
            .expect("the match must be reportable")
    }

    /// Reports every match until none is open, returning the entry reporting each.
    fn play_out(machine: &mut CompetitionStateMachine) -> HashMap<MatchId, TransitionId> {
        let mut reports = HashMap::new();
        while let Some(open) = matches(machine)
            .into_iter()
            .find(|&r#match| result_of(machine, r#match).is_none())
        {
            reports.insert(open, report(machine, open));
        }
        reports
    }

    /// The conflict of the result `entry` reported for the match `match_id` of the phase.
    fn conflict(entry: TransitionId, match_id: MatchId) -> Conflict {
        Conflict {
            entry,
            phase_id: phase_id(),
            what: Conflicting::Result(match_id),
        }
    }

    #[test]
    fn a_competition_takes_a_single_phase() {
        let mut machine = CompetitionStateMachine::default();
        let plugins = PhasePluginsBuilder::new().build().unwrap();
        machine
            .apply_new(
                AddPhase::new(phase_id(), plugins.clone()).into(),
                EntryMeta::default(),
            )
            .unwrap();

        let second = AddPhase::new(PhaseId::new(Uuid::from_u128(2)), plugins);

        assert!(
            machine
                .apply_new(second.into(), EntryMeta::default())
                .is_err()
        );
        assert_eq!(machine.current().phases().len(), 1);
    }

    /// Undoing the result of a match is an action of the session, so undoing that action brings
    /// the result back.
    #[test]
    fn undoing_the_undo_of_a_match_result_brings_it_back() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        report(&mut machine, first);
        let mut history = SessionHistory::new();
        machine
            .undo_match_result(&mut history, phase_id(), first, EntryMeta::default())
            .unwrap();

        history
            .undo_last(&mut machine, EntryMeta::default())
            .expect("the undo of the result is an action of the session");

        assert_eq!(result_of(&machine, first), Some(MatchResult::AWins));
    }

    /// Undoing the earlier of two reports leaves the later one in effect, which is the whole point
    /// of undoing by match rather than by walking the log back from its end.
    #[test]
    fn a_report_is_undone_without_touching_the_reports_made_after_it() {
        let mut machine = knockout();
        let [first, second] = matches(&machine)[..] else {
            panic!("a knockout between four entrants starts with two semifinals");
        };
        report(&mut machine, first);
        report(&mut machine, second);

        machine
            .undo_match_result(
                &mut SessionHistory::new(),
                phase_id(),
                first,
                EntryMeta::default(),
            )
            .expect("the report of the first semifinal must be undoable");

        assert_eq!(result_of(&machine, first), None);
        assert_eq!(result_of(&machine, second), Some(MatchResult::AWins));
        assert_eq!(
            matches(&machine).len(),
            2,
            "the final is only scheduled once both semifinals are reported"
        );
    }

    #[test]
    fn a_match_that_was_never_reported_has_nothing_to_undo() {
        let mut machine = knockout();
        let open = matches(&machine)[0];

        let error = machine
            .undo_match_result(
                &mut SessionHistory::new(),
                phase_id(),
                open,
                EntryMeta::default(),
            )
            .expect_err("an open match must not be undoable");

        assert!(matches!(error, UndoMatchResultError::NotReported));
    }

    #[test]
    fn a_report_that_is_already_undone_is_not_undone_twice() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        report(&mut machine, first);
        let mut history = SessionHistory::new();
        machine
            .undo_match_result(&mut history, phase_id(), first, EntryMeta::default())
            .unwrap();
        let log_len = machine.log().len();

        let error = machine
            .undo_match_result(&mut history, phase_id(), first, EntryMeta::default())
            .expect_err("an undone report must not be undoable again");

        assert!(matches!(error, UndoMatchResultError::NotReported));
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
    }

    /// Only the report that is in effect is undone, which after an undo and a redo of the same
    /// match is an earlier log entry than the one that reported it last.
    #[test]
    fn the_report_that_was_put_back_in_effect_is_the_one_undone() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        let reported = report(&mut machine, first);
        let undone = undo(&mut machine, reported);
        // reporting the match again and undoing that report leaves the first report the only one
        // that any further undo could still cancel
        let reported_again = report(&mut machine, first);
        undo(&mut machine, reported_again);
        undo(&mut machine, undone);
        assert_eq!(result_of(&machine, first), Some(MatchResult::AWins));

        let id = machine
            .undo_match_result(
                &mut SessionHistory::new(),
                phase_id(),
                first,
                EntryMeta::default(),
            )
            .unwrap();

        assert_eq!(result_of(&machine, first), None);
        assert!(matches!(
            machine.log().last().expect("the undo entry").kind(),
            LogEntryKind::Undo(target) if *target == reported,
        ));
        assert_ne!(id, reported);
    }

    /// A knockout schedules its final from the reported semifinals, so undoing a semifinal would
    /// leave the report of the final without a match to report, which the state machine rejects
    /// rather than dropping that report.
    #[test]
    fn a_report_a_later_report_depends_on_is_not_undone() {
        let mut machine = knockout();
        let semifinals = matches(&machine);
        report(&mut machine, semifinals[0]);
        report(&mut machine, semifinals[1]);
        let r#final = matches(&machine)[2];
        report(&mut machine, r#final);
        let log_len = machine.log().len();

        let error = machine
            .undo_match_result(
                &mut SessionHistory::new(),
                phase_id(),
                semifinals[0],
                EntryMeta::default(),
            )
            .expect_err("the final depends on the semifinal, so undoing it must be rejected");

        assert!(matches!(error, UndoMatchResultError::Rejected(_)));
        assert_eq!(result_of(&machine, semifinals[0]), Some(MatchResult::AWins));
        assert_eq!(result_of(&machine, r#final), Some(MatchResult::AWins));
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
    }

    /// The report of the match `match_id` of the phase with the score `a`–`b`.
    fn scored(match_id: MatchId, a: u16, b: u16) -> ReportMatchResult {
        let score = |count| Some(EnteredValue::Count(count));
        let result = if a > b {
            MatchResult::AWins
        } else {
            MatchResult::BWins
        };
        ReportMatchResult::new(phase_id(), match_id, result)
            .with_value(SCORE, Sides::new(score(a), score(b)))
    }

    /// The score reported for the match `match_id` of the phase.
    fn score_of(machine: &CompetitionStateMachine, match_id: MatchId) -> Option<Sides<u16>> {
        let r#match = &machine.current().phases()[&phase_id()].divisions()[0]
            .data()
            .matches()[&match_id];
        match *r#match.contest().value(&SCORE)? {
            Sides {
                a: Some(EnteredValue::Count(a)),
                b: Some(EnteredValue::Count(b)),
            } => Some(Sides::new(a, b)),
            _ => None,
        }
    }

    /// A scored knockout with both semifinals won 3–1 by side A and the final reported, returning
    /// the semifinals and the final.
    fn final_played() -> (CompetitionStateMachine, [MatchId; 2], MatchId) {
        let mut machine = scored_knockout();
        let [first, second] = matches(&machine)[..] else {
            panic!("a knockout between four entrants starts with two semifinals");
        };
        for semifinal in [first, second] {
            machine
                .apply_new(scored(semifinal, 3, 1).into(), EntryMeta::default())
                .unwrap();
        }
        let r#final = matches(&machine)[2];
        machine
            .apply_new(scored(r#final, 3, 0).into(), EntryMeta::default())
            .unwrap();
        (machine, [first, second], r#final)
    }

    /// A semifinal corrected to another score of the same winner leaves the final as it was
    /// played, which reopening the semifinal would not.
    #[test]
    fn a_result_is_replaced_keeping_the_results_that_still_apply() {
        let (mut machine, [first, _], r#final) = final_played();
        let mut history = SessionHistory::new();

        machine
            .replace_match_result(&mut history, scored(first, 3, 2), EntryMeta::default())
            .expect("the same winner keeps the final as it was played");

        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 2)));
        assert_eq!(score_of(&machine, r#final), Some(Sides::new(3, 0)));
        history
            .undo_last(&mut machine, EntryMeta::default())
            .expect("the replacement is an action of the session");
        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 1)));
        history
            .redo_last(&mut machine, EntryMeta::default())
            .unwrap();
        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 2)));
    }

    /// Undoing a second correction brings back the first, not the result reported.
    #[test]
    fn undoing_a_second_replacement_brings_back_the_first() {
        let (mut machine, [first, _], _) = final_played();
        let mut history = SessionHistory::new();
        machine
            .replace_match_result(&mut history, scored(first, 3, 2), EntryMeta::default())
            .unwrap();
        machine
            .replace_match_result(&mut history, scored(first, 3, 0), EntryMeta::default())
            .unwrap();
        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 0)));

        history
            .undo_last(&mut machine, EntryMeta::default())
            .unwrap();

        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 2)));
    }

    /// Another winner of a semifinal leaves the final reported between other entrants.
    #[test]
    fn a_replacement_a_later_result_does_not_fit_is_refused() {
        let (mut machine, [first, _], r#final) = final_played();
        let final_reported = machine.reported_by(phase_id(), r#final).unwrap();
        let log_len = machine.log().len();

        let error = machine
            .replace_match_result(
                &mut SessionHistory::new(),
                scored(first, 1, 3),
                EntryMeta::default(),
            )
            .expect_err("the final was played by the winner reported");

        assert!(matches!(error, ReplaceMatchResultError::Rejected(_)));
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 1)));
        let target = machine.reported_by(phase_id(), first).unwrap();
        let with = scored(first, 1, 3).into();
        assert_eq!(
            machine
                .effects_of(Change::Replace {
                    target,
                    with: &with
                })
                .unwrap()
                .conflicts,
            [conflict(final_reported, r#final)]
        );
    }

    #[test]
    fn a_replacement_that_does_not_apply_itself_is_refused() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        report(&mut machine, first);

        let error = machine
            .replace_match_result(
                &mut SessionHistory::new(),
                ReportMatchResult::new(phase_id(), first, MatchResult::Draw),
                EntryMeta::default(),
            )
            .expect_err("a knockout takes no draw");

        let ReplaceMatchResultError::Refused(error) = error else {
            panic!("the replacement itself does not apply, not a later change: {error:?}");
        };
        assert!(matches!(
            error.downcast_ref(),
            Some(ReportMatchResultError::DrawNotAllowed)
        ));
    }

    #[test]
    fn a_result_entered_as_reported_is_not_replaced() {
        let (mut machine, [first, _], _) = final_played();
        let log_len = machine.log().len();

        let replaced = machine
            .replace_match_result(
                &mut SessionHistory::new(),
                scored(first, 3, 1),
                EntryMeta::default(),
            )
            .unwrap();

        assert_eq!(replaced, None);
        assert_eq!(machine.log().len(), log_len);
    }

    #[test]
    fn an_open_match_has_no_result_to_replace() {
        let mut machine = knockout();
        let open = matches(&machine)[0];

        let error = machine
            .replace_match_result(
                &mut SessionHistory::new(),
                ReportMatchResult::new(phase_id(), open, MatchResult::AWins),
                EntryMeta::default(),
            )
            .expect_err("an open match has no result to replace");

        assert!(matches!(error, ReplaceMatchResultError::NotReported));
    }

    /// The metrics of every ranking of the phase, as saved.
    fn metrics_of(machine: &CompetitionStateMachine) -> Vec<serde_json::Value> {
        machine.current().phases()[&phase_id()].divisions()[0]
            .data()
            .rankings()
            .values()
            .map(|ranking| serde_json::to_value(ranking.metrics()).unwrap())
            .collect()
    }

    /// A round robin between four entrants counting wins, draws and losses, every match won by
    /// side A but the first one, reported `first`.
    fn round_robin_played(first: MatchResult) -> CompetitionStateMachine {
        let mut machine = started(
            4,
            PhasePluginsBuilder::new().add_metric(WinsDrawsLossesCalculator),
        );
        let opener = matches(&machine)[0];
        machine
            .apply_new(
                ReportMatchResult::new(phase_id(), opener, first).into(),
                EntryMeta::default(),
            )
            .unwrap();
        play_out(&mut machine);
        machine
    }

    /// A result corrected in place counts as if it had been reported so.
    #[test]
    fn a_corrected_result_counts_as_if_it_had_been_reported_so() {
        let mut machine = round_robin_played(MatchResult::AWins);
        let opener = matches(&machine)[0];
        let log_len = machine.log().len();

        machine
            .correct_match_result(
                &mut SessionHistory::new(),
                ReportMatchResult::new(phase_id(), opener, MatchResult::Draw),
                EntryMeta::default(),
            )
            .expect("a round robin takes any correction");

        assert_eq!(machine.log().len(), log_len + 1);
        assert_eq!(result_of(&machine, opener), Some(MatchResult::Draw));
        assert_eq!(
            metrics_of(&machine),
            metrics_of(&round_robin_played(MatchResult::Draw))
        );
    }

    /// Undoing a correction brings back the result before, and its metrics.
    #[test]
    fn a_correction_is_undone_like_any_action() {
        let mut machine = round_robin_played(MatchResult::AWins);
        let opener = matches(&machine)[0];
        let before = metrics_of(&machine);
        let mut history = SessionHistory::new();
        machine
            .correct_match_result(
                &mut history,
                ReportMatchResult::new(phase_id(), opener, MatchResult::BWins),
                EntryMeta::default(),
            )
            .unwrap();

        history
            .undo_last(&mut machine, EntryMeta::default())
            .unwrap();

        assert_eq!(result_of(&machine, opener), Some(MatchResult::AWins));
        assert_eq!(metrics_of(&machine), before);
    }

    /// Another winner of a semifinal would leave the bracket saying the other one moved on.
    #[test]
    fn a_knockout_takes_a_correction_keeping_the_winner_only() {
        let (mut machine, [first, _], r#final) = final_played();
        let mut history = SessionHistory::new();

        let error = machine
            .correct_match_result(&mut history, scored(first, 1, 3), EntryMeta::default())
            .expect_err("the winner of the semifinal moved on");
        let CorrectionError::Refused(error) = error else {
            panic!("the correction itself does not apply: {error:?}");
        };
        assert!(matches!(
            error.downcast_ref(),
            Some(CorrectMatchResultError::NotAccepted)
        ));
        machine
            .correct_match_result(&mut history, scored(first, 3, 2), EntryMeta::default())
            .expect("the winner stays");

        assert_eq!(score_of(&machine, first), Some(Sides::new(3, 2)));
        assert_eq!(score_of(&machine, r#final), Some(Sides::new(3, 0)));
    }

    #[test]
    fn an_open_match_has_no_result_to_correct() {
        let mut machine = knockout();
        let open = matches(&machine)[0];

        let error = machine
            .correct_match_result(
                &mut SessionHistory::new(),
                ReportMatchResult::new(phase_id(), open, MatchResult::AWins),
                EntryMeta::default(),
            )
            .expect_err("an open match has no result to correct");

        assert!(matches!(error, CorrectionError::NotReported));
    }

    #[test]
    fn a_result_corrected_to_what_it_is_is_not_corrected() {
        let (mut machine, [first, _], _) = final_played();
        let log_len = machine.log().len();

        let corrected = machine
            .correct_match_result(
                &mut SessionHistory::new(),
                scored(first, 3, 1),
                EntryMeta::default(),
            )
            .unwrap();

        assert_eq!(corrected, None);
        assert_eq!(machine.log().len(), log_len);
    }

    /// Reopening a corrected match undoes its report and its corrections as one action, which
    /// conflicts with nothing on their account.
    #[test]
    fn reopening_a_corrected_match_undoes_its_corrections_with_it() {
        let mut machine = round_robin_played(MatchResult::AWins);
        let opener = matches(&machine)[0];
        let mut history = SessionHistory::new();
        machine
            .correct_match_result(
                &mut history,
                ReportMatchResult::new(phase_id(), opener, MatchResult::BWins),
                EntryMeta::default(),
            )
            .unwrap();
        let report = machine.reported_by(phase_id(), opener).unwrap();
        assert_eq!(
            machine.effects_of(Change::Undo(report)).unwrap().conflicts,
            []
        );

        machine
            .undo_match_result(&mut history, phase_id(), opener, EntryMeta::default())
            .expect("the corrections are undone first");

        assert_eq!(result_of(&machine, opener), None);
        assert_eq!(machine.corrected_by(phase_id(), opener), []);
        history
            .undo_last(&mut machine, EntryMeta::default())
            .unwrap();
        assert_eq!(result_of(&machine, opener), Some(MatchResult::BWins));
    }

    /// Replacing the report of a corrected match would replay the correction after it.
    #[test]
    fn a_corrected_result_is_not_replaced() {
        let (mut machine, [first, _], _) = final_played();
        let mut history = SessionHistory::new();
        machine
            .correct_match_result(&mut history, scored(first, 3, 2), EntryMeta::default())
            .unwrap();

        let error = machine
            .replace_match_result(&mut history, scored(first, 3, 0), EntryMeta::default())
            .expect_err("the match was corrected");

        assert!(matches!(error, ReplaceMatchResultError::Corrected));
    }

    /// A reconfigured phase is played as if it had been added that way, so the results of the
    /// matches it schedules as well stay reported.
    #[test]
    fn a_reconfigured_phase_keeps_the_results_of_its_matches() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        report(&mut machine, first);
        let with_record = PhasePluginsBuilder::new()
            .format(SingleElimination::new())
            .add_metric(WinsDrawsLossesCalculator)
            .build()
            .unwrap();

        machine
            .reconfigure_phase(
                &mut SessionHistory::new(),
                AddPhase::new(phase_id(), with_record.clone()),
                EntryMeta::default(),
            )
            .unwrap()
            .expect("the plugins changed");

        assert_eq!(config(&machine), with_record.config());
        let phase = &machine.current().phases()[&phase_id()];
        assert_eq!(phase.plugins().metrics().len(), 1);
        assert_eq!(result_of(&machine, first), Some(MatchResult::AWins));
        let data = phase.divisions()[0].data();
        let winner = data.matches()[&first].team_a()[0];
        let record = data.rankings()[&winner].metric::<WinsDrawsLosses>();
        assert_eq!(record.map(|record| record.wins), Some(1));
    }

    /// The config of a started phase leaves out the runtime state of its plugins, such as the
    /// bracket of a knockout, so the plugins a draft builds from it are the ones the phase was
    /// added with.
    #[test]
    fn reconfiguring_a_phase_with_its_own_config_changes_nothing() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        report(&mut machine, first);
        let unchanged = machine
            .current()
            .phase_draft(&[Source::registration()])
            .with_answers(&config(&machine))
            .unwrap()
            .build()
            .unwrap();
        let log_len = machine.log().len();

        assert!(matches!(
            machine.reconfigure_phase(
                &mut SessionHistory::new(),
                AddPhase::new(phase_id(), unchanged),
                EntryMeta::default()
            ),
            Ok(None)
        ));
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
    }

    #[test]
    fn a_phase_that_was_not_added_cannot_be_reconfigured() {
        let mut machine = knockout();
        let unknown = PhaseId::new(Uuid::from_u128(2));

        assert!(matches!(
            machine.reconfigure_phase(
                &mut SessionHistory::new(),
                AddPhase::new(unknown, PhasePluginsBuilder::new().build().unwrap()),
                EntryMeta::default()
            ),
            Err(ReconfigurePhaseError::NotAdded)
        ));
    }

    /// The teams of a Monster DYP are pairs, so it never schedules the match a knockout of single
    /// entrants reported a result for.
    #[test]
    fn a_reconfiguration_a_reported_result_does_not_fit_is_rejected() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        report(&mut machine, first);
        let log_len = machine.log().len();

        let monster_dyp = PhasePluginsBuilder::new()
            .format(MonsterDyp::new(1))
            .build()
            .unwrap();

        let result = machine.reconfigure_phase(
            &mut SessionHistory::new(),
            AddPhase::new(phase_id(), monster_dyp),
            EntryMeta::default(),
        );

        assert!(matches!(result, Err(ReconfigurePhaseError::Rejected(_))));
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
    }

    #[test]
    fn a_reconfiguration_is_undone_and_redone_like_any_action() {
        let mut machine = knockout();
        let knockout = config(&machine);
        let monster_dyp = PhasePluginsBuilder::new()
            .format(MonsterDyp::new(1))
            .build()
            .unwrap();
        let mut history = SessionHistory::new();
        machine
            .reconfigure_phase(
                &mut history,
                AddPhase::new(phase_id(), monster_dyp.clone()),
                EntryMeta::default(),
            )
            .unwrap();

        history
            .undo_last(&mut machine, EntryMeta::default())
            .expect("the reconfiguration is in effect");
        assert_eq!(config(&machine), knockout);
        history
            .redo_last(&mut machine, EntryMeta::default())
            .expect("the reconfiguration was undone last");

        assert_eq!(config(&machine), monster_dyp.config());
    }

    /// Undoing a reconfiguration changes the phase every change after it applies to, so it is
    /// rejected if a change another session made since does not apply to the phase as it was
    /// configured before.
    #[test]
    fn undoing_a_reconfiguration_a_result_of_another_session_depends_on_is_rejected() {
        let mut machine = knockout();
        let mut history = SessionHistory::new();
        let monster_dyp = PhasePluginsBuilder::new()
            .format(MonsterDyp::new(1))
            .build()
            .unwrap();
        machine
            .reconfigure_phase(
                &mut history,
                AddPhase::new(phase_id(), monster_dyp),
                EntryMeta::default(),
            )
            .unwrap();
        // the teams of a Monster DYP are pairs, so the knockout never schedules this match
        let first = matches(&machine)[0];
        report(&mut machine, first);
        let log_len = machine.log().len();

        let result = history.undo_last(&mut machine, EntryMeta::default());

        assert!(matches!(
            result,
            Err(undoable_state_machine::UndoLastError::Rejected(_))
        ));
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
    }

    /// The final is scheduled once both semifinals are reported, but undoing one of them takes
    /// back no result of the final, which is not reported yet.
    #[test]
    fn undoing_a_result_no_reported_result_depends_on_conflicts_with_nothing() {
        let mut machine = knockout();
        let semifinals = matches(&machine);
        let first = report(&mut machine, semifinals[0]);
        report(&mut machine, semifinals[1]);

        assert_eq!(
            machine.effects_of(Change::Undo(first)).unwrap().conflicts,
            []
        );
        machine
            .undo_match_result(
                &mut SessionHistory::new(),
                phase_id(),
                semifinals[0],
                EntryMeta::default(),
            )
            .expect("no reported result depends on the semifinal");
    }

    #[test]
    fn undoing_a_semifinal_conflicts_with_the_final_reported() {
        let mut machine = knockout();
        let semifinals = matches(&machine);
        let first = report(&mut machine, semifinals[0]);
        report(&mut machine, semifinals[1]);
        let r#final = matches(&machine)[2];
        let final_reported = report(&mut machine, r#final);
        let log_len = machine.log().len();

        let conflicts = machine.effects_of(Change::Undo(first)).unwrap().conflicts;

        assert_eq!(conflicts, [conflict(final_reported, r#final)]);
        assert_eq!(machine.log().len(), log_len, "the log must stay unchanged");
        assert_eq!(result_of(&machine, semifinals[0]), Some(MatchResult::AWins));
        assert!(matches!(
            machine.undo_match_result(
                &mut SessionHistory::new(),
                phase_id(),
                semifinals[0],
                EntryMeta::default()
            ),
            Err(UndoMatchResultError::Rejected(_))
        ));
    }

    /// Without a quarterfinal, the semifinal its winner plays is not scheduled, and so neither is
    /// the final, which the winner of that semifinal plays; the other semifinal is played anyway.
    #[test]
    fn the_conflicts_of_an_undo_are_every_result_depending_on_it_in_turn() {
        let mut machine = knockout_of(8);
        let reports = play_out(&mut machine);
        let quarterfinal = matches(&machine)[0];
        let data = machine.current().phases()[&phase_id()].divisions()[0].data();
        let winner = data.matches()[&quarterfinal].team_a()[0];
        let later = |round: u32| {
            data.matches()
                .values()
                .filter(move |r#match| r#match.round().get() == round)
        };
        let [semifinal] = later(2)
            .filter(|r#match| {
                r#match.team_a().contains(&winner) || r#match.team_b().contains(&winner)
            })
            .map(Match::id)
            .collect::<Vec<_>>()[..]
        else {
            panic!("the winner of the quarterfinal plays one semifinal");
        };
        let [r#final] = later(3).map(Match::id).collect::<Vec<_>>()[..] else {
            panic!("a knockout without a match for third place has one final");
        };

        let conflicts = machine
            .effects_of(Change::Undo(reports[&quarterfinal]))
            .unwrap()
            .conflicts;

        assert_eq!(
            conflicts,
            [
                conflict(reports[&semifinal], semifinal),
                conflict(reports[&r#final], r#final)
            ]
        );
    }

    /// Only the report in effect for a match is listed, not one undone before the match was
    /// reported again.
    #[test]
    fn a_result_reported_again_conflicts_by_the_report_in_effect() {
        let mut machine = knockout();
        let semifinals = matches(&machine);
        let first = report(&mut machine, semifinals[0]);
        report(&mut machine, semifinals[1]);
        let r#final = matches(&machine)[2];
        let reported = report(&mut machine, r#final);
        undo(&mut machine, reported);
        let reported_again = report(&mut machine, r#final);

        let conflicts = machine.effects_of(Change::Undo(first)).unwrap().conflicts;

        assert_eq!(conflicts, [conflict(reported_again, r#final)]);
    }

    /// The teams of a Monster DYP are pairs, so it schedules none of the matches of the knockout
    /// whose results were reported.
    #[test]
    fn a_replaced_phase_conflicts_with_the_results_of_matches_it_does_not_schedule() {
        let mut machine = knockout();
        let reports = play_out(&mut machine);
        let monster_dyp = AddPhase::new(
            phase_id(),
            PhasePluginsBuilder::new()
                .format(MonsterDyp::new(1))
                .build()
                .unwrap(),
        );
        let target = machine.added_by(phase_id()).unwrap();

        let conflicts = machine
            .effects_of(Change::Replace {
                target,
                with: &monster_dyp.into(),
            })
            .unwrap()
            .conflicts;

        let reported: Vec<_> = matches(&machine)
            .into_iter()
            .map(|r#match| conflict(reports[&r#match], r#match))
            .collect();
        assert_eq!(conflicts, reported);
    }

    #[test]
    fn only_a_change_of_an_entry_in_effect_has_effects() {
        let mut machine = knockout();
        let first = matches(&machine)[0];
        let reported = report(&mut machine, first);
        let undone = undo(&mut machine, reported);
        let unchanged = AddPhase::new(phase_id(), PhasePluginsBuilder::new().build().unwrap());

        for change in [
            Change::Undo(reported),
            Change::Undo(undone),
            Change::Undo(TransitionId::new()),
            Change::Replace {
                target: reported,
                with: &unchanged.into(),
            },
        ] {
            assert!(
                matches!(machine.effects_of(change), Err(EffectsError::NotInEffect)),
                "{change:?}"
            );
        }
    }
}
