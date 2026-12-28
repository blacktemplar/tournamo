//! The phases of a competition before its start, set up together in a [`PhasesForm`] and saved as
//! one action.

use tournament_engine::{
    AddPhase, CompetitionStateMachineExt as _,
    undoable_state_machine::{LogEntry, LogEntryKind, TransitionId},
};

use super::{Session, phase::completed, rejection};
use crate::{
    error::{PhaseDraftError, SavePhasesError},
    form::{PhaseSetUp, PhasesForm},
};

impl Session {
    /// The phases of the competition as forms, to be changed, added and removed together before
    /// [`Self::save_phases`] saves them; none for a competition without phases. A form
    /// [changed since](PhasesForm::changed_since) this one has something to save.
    pub fn phases_form(&self) -> PhasesForm {
        let phases = self
            .competition()
            .phases()
            .values()
            .map(|phase| {
                let form = self
                    .phase_form_to_edit(phase.id())
                    .expect("the phase is of the competition");
                PhaseSetUp::new(phase.id(), phase.template().cloned(), form)
            })
            .collect();
        PhasesForm::new(phases, self.language)
    }

    /// One new phase, answered as offered, to be changed and followed by others before
    /// [`Self::save_phases`] saves them, in place of any phases the competition has.
    ///
    /// # Errors
    /// Returns an error if a plugin offers an answer it does not take.
    pub fn own_phases_form(&self) -> Result<PhasesForm, PhaseDraftError> {
        let mut form = PhasesForm::new(Vec::new(), self.language);
        form.add()?;
        Ok(form)
    }

    /// Makes the phases of the competition those of `form`, as their forms stand, adding, changing
    /// and removing phases as one action, which one [`Self::undo`] takes back, and returns whether
    /// that changed anything. A phase keeps its id, and so what it draws, and where it came from.
    ///
    /// # Errors
    /// Returns an error if the competition has started, a phase cannot be played as its form
    /// stands, or the engine refuses one; then no phase changes.
    pub fn save_phases(&mut self, form: &PhasesForm) -> Result<bool, SavePhasesError> {
        let competition = self.competition();
        if competition.is_started() {
            return Err(SavePhasesError::Started);
        }
        let phases = form
            .phases()
            .iter()
            .enumerate()
            .map(|(index, phase)| {
                added(phase).ok_or_else(|| SavePhasesError::Invalid(form.name(index)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        // From the first phase that differs on, all are taken back and added anew: changing them
        // one by one would be refused on the way, e.g. where two exchange the places they take.
        let kept = phases
            .iter()
            .zip(competition.phases().values())
            .take_while(|(new, old)| {
                new.id() == old.id()
                    && new.name() == old.name()
                    && new.sources() == old.sources()
                    && new.columns() == old.columns()
                    && new.plugins().config() == old.config()
            })
            .count();
        let removed = competition.phases().keys().skip(kept).rev().map(|id| {
            let target = self.machine.added_by(*id);
            LogEntryKind::Undo(target.expect("a phase is added by an `AddPhase` in effect"))
        });
        let added = phases.into_iter().skip(kept);
        let meta = self.meta();
        let entries: Vec<_> = removed
            .chain(added.map(|phase| LogEntryKind::Apply(phase.into())))
            .map(|kind| LogEntry::new(TransitionId::new(), kind, meta))
            .collect();
        if entries.is_empty() {
            return Ok(false);
        }
        self.history
            .apply_all(&mut self.machine, entries)
            .map_err(|error| SavePhasesError::Rejected(rejection(error)))?;
        Ok(true)
    }
}

/// The transition adding `phase` as its form stands; `None` if the form is not complete, which
/// shows why.
fn added(phase: &PhaseSetUp) -> Option<AddPhase> {
    let form = &phase.form;
    let (name, sources) = form.entry().ok()?;
    if !form.all_taken() {
        return None;
    }
    let plugins = completed(form.draft()).ok()?;
    Some(
        AddPhase::new(phase.id, plugins)
            .with_name(name)
            .with_sources(sources)
            .with_columns(form.columns().clone())
            .with_template(phase.origin.clone()),
    )
}
