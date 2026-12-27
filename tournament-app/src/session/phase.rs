//! Configuring, adding and editing a phase.

use std::iter;

use plugin_factory::{
    catalog::AnyAxis,
    config::{PluginConfig, Value},
    draft::Draft,
};
use tournament_engine::{
    AddPhase, Columns, CompetitionStateMachineExt as _, PhaseId, PhasePlugins, Source, SourceOf,
    plugins::{
        draw::DivisionOrder, match_format::MatchFormat, metrics_calculator::MetricsCalculator,
        phase_format::PhaseFormat, ranker::SliceRanker,
    },
    transitions::{Change, Effects, EffectsError, ReconfigurePhaseError},
    undoable_state_machine::StateMachineError,
    uuid::Uuid,
};

use super::{
    Session, UndonePhase, obstacle::Obstacle, phases::side_by_side, refused, rejection,
    teams_plugin,
};
use crate::{
    error::{
        AddPhaseError, DoesNotFit, EditPhaseError, MatchesOfPhase, NoPhase, PhaseDraftError,
        Refusal, SourcesError, SourcesRefusal,
    },
    form::{Context, Groups, PhaseForm},
    i18n::Text,
    view::{Glossary, PhaseName, Plugin},
};

impl Session {
    /// Every format a phase can be played in.
    pub fn formats() -> Vec<Plugin> {
        plugins(AnyAxis::of::<dyn PhaseFormat>())
    }

    /// Every format, criterion of the standings and metric a phase can be played with.
    pub fn glossary() -> Glossary {
        Glossary {
            formats: Self::formats(),
            criteria: plugins(AnyAxis::of::<dyn SliceRanker>()),
            metrics: plugins(AnyAxis::of::<dyn MetricsCalculator>()),
        }
    }

    /// A draft of a phase of this competition taking the whole registration, played in the format
    /// `format`, a [`Plugin::id`] (of any version of a format, though only the latest are offered,
    /// see [`Self::formats`]), with schema defaults and format suggestions, see
    /// [`PhasePlugins::with_suggestions`]. It can be changed before it is handed to
    /// [`Self::add_phase`].
    ///
    /// # Errors
    /// Returns an error if there is no such format, or it offers an answer it does not take.
    pub fn phase_draft(&self, format: &str) -> Result<Draft<PhasePlugins>, PhaseDraftError> {
        let entry = AnyAxis::of::<dyn PhaseFormat>()
            .entry(format)
            .ok_or_else(|| PhaseDraftError::UnknownFormat(format.to_owned()))?;
        Ok(PhasePlugins::with_suggestions(
            self.competition()
                .phase_draft(&[Source::registration()])
                .with(PhasePlugins::FORMAT, PluginConfig::new(entry.id()))?,
        )?)
    }

    /// Whether this session undid adding a phase by hand, which [`Self::phase_form`] brings back,
    /// and the competition still has the phases the undo left.
    pub fn has_undone_phase(&self) -> bool {
        self.undone_phase().is_some()
    }

    /// The phase the form of a new phase starts out at: the one whose adding this session undid
    /// last, while the phases are those the undo left, so not once it is redone or added again.
    fn undone_phase(&self) -> Option<&UndonePhase> {
        self.undone_phase
            .as_ref()
            .filter(|undone| self.competition().phases().keys().eq(&undone.left))
    }

    /// A form of a new phase of this competition, answered as the phase was played whose adding
    /// this session undid last, so that adding it again adds the same phase; if it undid none, or
    /// the phases changed since ([`Self::has_undone_phase`]), with every field answered as offered:
    /// in the format a phase offers, with what that recommends, following suggestions until
    /// customized, taking every entrant registered if it is the first phase, else every place of
    /// the phase before, whose match format it takes over with its settings where that leaves the
    /// form without an issue. An undone phase's settings are kept. Once filled, it is handed to
    /// [`Self::add_phase`].
    ///
    /// # Errors
    /// Returns an error if a plugin offers an answer it does not take.
    pub fn phase_form(&self) -> Result<PhaseForm, PhaseDraftError> {
        let context = self.form_context(None);
        Ok(match self.undone_phase() {
            Some(undone) => {
                let draft = self.competition().phase_draft(&undone.sources);
                PhaseForm::new(draft.with_answers(&undone.config)?)
                    .in_language(self.language)
                    .of_phase(
                        context,
                        undone.name.as_deref(),
                        undone.sources.to_vec(),
                        undone.columns.clone(),
                    )
            }
            None => {
                let draft = self.competition().phase_draft(&self.sources_of_new_phase());
                let carried = self
                    .carried_match_format()
                    .and_then(|answer| draft.clone().with(PhasePlugins::MATCH_FORMAT, answer).ok())
                    .and_then(|draft| self.new_phase_form(draft).ok())
                    .filter(|form| form.draft().issues().is_empty());
                match carried {
                    Some(form) => form,
                    None => self.new_phase_form(draft)?,
                }
            }
        })
    }

    /// A form of a new phase answered by `draft`, following suggestions.
    fn new_phase_form(&self, draft: Draft<PhasePlugins>) -> Result<PhaseForm, PhaseDraftError> {
        let mut form = self
            .phase_form_with(draft, None)
            .expect("no phase is named");
        form.apply_suggestions()?;
        Ok(form)
    }

    /// The match format, with its settings, of the phase a new phase takes its places from at
    /// first, the last one, unless it is an earlier version of a match format.
    fn carried_match_format(&self) -> Option<Value> {
        let before = self.competition().phases().values().last()?;
        let answer = before.config().get(PhasePlugins::MATCH_FORMAT)?.clone();
        let id = PluginConfig::from_answer(&answer)?;
        AnyAxis::of::<dyn MatchFormat>()
            .successor(id.plugin())
            .is_none()
            .then_some(answer)
    }

    /// The sources a new phase starts out at: every entrant registered for the first phase, else
    /// every place of the phase before.
    fn sources_of_new_phase(&self) -> Vec<Source> {
        vec![match self.competition().phases().values().last() {
            Some(before) => Source::everyone(SourceOf::Phase(before.id())),
            None => Source::registration(),
        }]
    }

    /// A form answered by `draft`, a draft of this competition's phase: of the phase `id` with its
    /// name, sources and columns, or of a new phase if `None`, without a name, taking what
    /// [`Self::phase_form`] offers. Once filled, it is handed to [`Self::add_phase`] or
    /// [`Self::edit_phase`].
    ///
    /// # Errors
    /// Returns [`NoPhase`] if the competition has no phase `id`.
    pub fn phase_form_with(
        &self,
        draft: Draft<PhasePlugins>,
        id: Option<PhaseId>,
    ) -> Result<PhaseForm, NoPhase> {
        let context = self.form_context(id);
        let form = PhaseForm::new(draft).in_language(self.language);
        Ok(match id {
            Some(id) => {
                let phase = self.phase(id).ok_or(NoPhase)?;
                let form = match Self::template_answers(phase) {
                    Some(answers) => form.compared_with(answers),
                    None => form,
                };
                let form = match self.template_entry(phase) {
                    Some((name, sources)) => form.expecting_entry(name, sources),
                    None => form,
                };
                form.of_phase(
                    context,
                    phase.name(),
                    phase.sources().to_vec(),
                    phase.columns().clone(),
                )
            }
            None => form.of_phase(context, None, self.sources_of_new_phase(), Columns::new()),
        })
    }

    /// A form of the phase `id` as it is, see [`Self::phase_draft_to_edit`]. Once changed, it is
    /// handed to [`Self::edit_phase`].
    ///
    /// # Errors
    /// Returns [`NoPhase`] if the competition has no such phase.
    pub fn phase_form_to_edit(&self, id: PhaseId) -> Result<PhaseForm, NoPhase> {
        self.phase_form_with(self.phase_draft_to_edit(id)?, Some(id))
    }

    /// Where the lot, not the ratings, decides who of the registration a source of `sources` takes,
    /// as the competition stands before its start: a warning for each cut through the
    /// registration after a place whose entrant and the next have equal ratings or none, in the
    /// order of the places. Nothing once the competition has started, whose registration is set.
    pub fn lot_cuts(&self, sources: &[Source]) -> Vec<Text> {
        let competition = self.competition();
        if competition.is_started() {
            return Vec::new();
        }
        let mut ratings: Vec<_> = competition
            .entrants()
            .keys()
            .map(|id| self.people.rating(id))
            .collect();
        ratings.sort_unstable_by(|a, b| b.cmp(a));
        let mut cuts: Vec<usize> = sources
            .iter()
            .filter(|source| source.of() == SourceOf::Registration && !source.is_empty())
            .flat_map(|source| {
                let before = source.from().get() as usize - 1;
                let to = source.to().map(|to| to.get() as usize);
                [Some(before).filter(|&place| place > 0), to]
            })
            .flatten()
            .filter(|&place| place < ratings.len() && ratings[place - 1] == ratings[place])
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        cuts.into_iter()
            .map(|place| Text::new("warning-lot-decides-cut").with("place", place))
            .collect()
    }

    /// What a form of the phase `id`, or of a new phase if `None`, knows of the competition.
    fn form_context(&self, id: Option<PhaseId>) -> Context {
        let competition = self.competition();
        let phases = competition.phases();
        let index = id
            .and_then(|id| phases.get_index_of(&id))
            .unwrap_or(phases.len());
        Context {
            number: index + 1,
            earlier: phases
                .values()
                .take(index)
                .map(|phase| (phase.id(), self.phase_name(phase)))
                .collect(),
            entrants_per_ranking: phases
                .values()
                .take(index)
                .filter_map(|phase| {
                    let size = competition.entrants_per_ranking(&phase.id())?;
                    Some((phase.id(), size))
                })
                .collect(),
            taken: phases
                .values()
                .filter(|phase| Some(phase.id()) != id)
                .flat_map(|phase| {
                    let name = self.phase_name(phase);
                    phase
                        .sources()
                        .iter()
                        .map(move |source| (*source, name.clone()))
                })
                .collect(),
            registration_closed: competition.is_started()
                && id
                    .and_then(|id| self.phase(id))
                    .is_none_or(|phase| !phase.is_fed_by_registration_alone()),
            groups: phases
                .values()
                .take(index)
                .filter_map(|phase| {
                    let groups = if phase.is_started() {
                        side_by_side(phase).then(|| Groups {
                            count: phase.divisions().len(),
                            sizes: Some(
                                phase
                                    .divisions()
                                    .iter()
                                    .map(|division| division.data().rankings().len())
                                    .collect(),
                            ),
                        })?
                    } else {
                        let count = phase.plugins().divisions().get() as usize;
                        (count > 1 && phase.plugins().draw().order() == DivisionOrder::Parallel)
                            .then_some(Groups { count, sizes: None })?
                    };
                    Some((phase.id(), groups))
                })
                .collect(),
        }
    }

    /// Adds the phase `form` configures and returns its id. Its draft is a draft of this
    /// competition's phase, e.g. from [`Self::phase_form`].
    ///
    /// A calculator that has nothing to be configured is added for a metric the phase needs and
    /// nothing calculates, see [`Draft::add_implied`]; the form itself is left as it is.
    ///
    /// # Errors
    /// Returns an error if the plugins `form` configures do not fit together, it holds a number not
    /// taken, or its sources are refused, see [`SourcesError`].
    pub fn add_phase(&mut self, form: &PhaseForm) -> Result<PhaseId, AddPhaseError> {
        let (name, sources) = form.entry()?;
        if !form.all_taken() {
            return Err(AddPhaseError::NotTaken);
        }
        let plugins = completed(form.draft()).map_err(AddPhaseError::Invalid)?;
        let id = PhaseId::new(Uuid::new_v4());
        let added = AddPhase::new(id, plugins)
            .with_name(name)
            .with_sources(sources)
            .with_columns(form.columns().clone());
        let meta = self.meta();
        self.history
            .apply_new(&mut self.machine, added.into(), meta)
            .map_err(|error| {
                refused(error, AddPhaseError::Rejected, |refusal| match refusal {
                    Refusal::Sources(refusal) => Some(self.sources_error(refusal).into()),
                    _ => None,
                })
            })?;
        Ok(id)
    }

    /// What the app says of the sources the engine refused as `refusal`.
    pub(super) fn sources_error(&self, refusal: SourcesRefusal) -> SourcesError {
        match refusal {
            SourcesRefusal::Empty => SourcesError::EmptyRange,
            SourcesRefusal::Overlap(phase) => {
                SourcesError::Overlap(phase.and_then(|phase| self.name_of_phase(phase)))
            }
            SourcesRefusal::RegistrationClosed => SourcesError::RegistrationClosed,
            SourcesRefusal::MixedTeamSizes => SourcesError::MixedTeamSizes,
        }
    }

    /// A draft holding the configuration the phase `id` is played with, see [`Phase::config`], to
    /// be changed and handed to [`Self::edit_phase`] in a form.
    ///
    /// # Errors
    /// Returns [`NoPhase`] if the competition has no such phase.
    ///
    /// # Panics
    /// Panics if the draft does not take the configuration of the phase, which it was built from.
    ///
    /// [`Phase::config`]: tournament_engine::Phase::config
    pub fn phase_draft_to_edit(&self, id: PhaseId) -> Result<Draft<PhasePlugins>, NoPhase> {
        let phase = self.phase(id).ok_or(NoPhase)?;
        Ok(self
            .competition()
            .phase_draft(phase.sources())
            .with_answers(&phase.config())
            .expect("a phase's draft takes the configuration the phase was built from"))
    }

    /// Plays the phase `id` as `form` configures it, its name and sources included, as if it had
    /// been added that way, and returns whether that changed anything. Its draft is completed as
    /// by [`Self::add_phase`].
    ///
    /// # Errors
    /// Returns an error if the competition has no such phase, the plugins `form` configures do not
    /// fit together, it holds a number not taken, its sources are refused, or a change made after
    /// the phase was added, e.g. a reported result ([`EditPhaseError::ResultDoesNotFit`], naming
    /// every one), the start of the phase itself, whose entrants its teams cannot be formed of
    /// ([`EditPhaseError::FieldDoesNotFit`]) or which came before a phase it now takes entrants
    /// from was finished ([`EditPhaseError::SourceNotFinished`]), or the start of a phase taking
    /// entrants from it ([`EditPhaseError::PhaseStarted`]), does not fit the edited phase; or, with
    /// nothing changed, if later phases, started, would start with other teams or matches
    /// ([`EditPhaseError::Redraws`]). What the edit redraws in the phase itself is not asked about.
    pub fn edit_phase(&mut self, id: PhaseId, form: &PhaseForm) -> Result<bool, EditPhaseError> {
        self.edit_phase_redrawing(id, form, &[])
    }

    /// Edits as [`Self::edit_phase`] does, but starts the later phases `agreed` anew, as the
    /// question before named them ([`EditPhaseError::Redraws`]). Which would start anew is worked
    /// out again, since the competition may have changed since the question: if it is others by
    /// now, it is asked again.
    ///
    /// # Errors
    /// Returns an error as [`Self::edit_phase`] does.
    pub fn edit_phase_redrawing(
        &mut self,
        id: PhaseId,
        form: &PhaseForm,
        agreed: &[PhaseName],
    ) -> Result<bool, EditPhaseError> {
        self.phase(id).ok_or(NoPhase)?;
        let (name, sources) = form.entry()?;
        if !form.all_taken() {
            return Err(EditPhaseError::NotTaken);
        }
        let plugins = completed(form.draft()).map_err(EditPhaseError::Invalid)?;
        let edited = AddPhase::new(id, plugins)
            .with_name(name)
            .with_sources(sources)
            .with_columns(form.columns().clone());
        let target = self.machine.added_by(id).ok_or(NoPhase)?;
        let effects = self.machine.effects_of(Change::Replace {
            target,
            with: &edited.clone().into(),
        });
        if let Ok(effects) = &effects
            && effects.conflicts.is_empty()
        {
            let phases = self.phases_redrawn(&effects.gone, id);
            if !phases.is_empty() && phases != agreed {
                return Err(EditPhaseError::Redraws(phases));
            }
        }
        let meta = self.meta();
        let changed = self
            .machine
            .reconfigure_phase(&mut self.history, edited.clone(), meta)
            .map_err(|error| match error {
                ReconfigurePhaseError::Rejected(error) => {
                    self.edit_refusal(&edited, error, effects)
                }
                ReconfigurePhaseError::NotAdded => {
                    unreachable!("the phase of a session is added by an `AddPhase` in effect")
                }
            })?;
        Ok(changed.is_some())
    }

    /// Why the edit of a phase to `edited` was rejected as `rejected`: that it could not have
    /// started so, since its teams cannot be formed of the entrants it started with or a phase it
    /// takes entrants from was not finished, or else the reported results that do not fit the
    /// edited phase, if any do, by the `effects` of the edit.
    fn edit_refusal(
        &self,
        edited: &AddPhase,
        rejected: StateMachineError,
        effects: Result<Effects, EffectsError>,
    ) -> EditPhaseError {
        let id = edited.id();
        let rejected = rejection(rejected);
        // before asking what is in the way, which would name the start of this very phase
        match Refusal::of(&rejected) {
            Some(Refusal::FieldDoesNotFit { phase, qualifiers }) if phase == id => {
                if let Some(phase) = self.name_of_phase(id) {
                    return EditPhaseError::FieldDoesNotFit(Box::new(DoesNotFit {
                        phase,
                        entrants: qualifiers,
                        teams: teams_plugin(edited.plugins().teams()),
                    }));
                }
            }
            Some(Refusal::SourceNotFinished { phase, unfinished }) if phase == id => {
                if let (Some(phase), Some(unfinished)) =
                    (self.name_of_phase(id), self.name_of_phase(unfinished))
                {
                    return EditPhaseError::SourceNotFinished {
                        phase,
                        unfinished: Box::new(unfinished),
                    };
                }
            }
            _ => {}
        }
        let error = match self.obstacle_among(effects) {
            Obstacle::Results(results) => {
                return EditPhaseError::ResultDoesNotFit(self.by_phase(&results, id));
            }
            Obstacle::Started(numbers) => return EditPhaseError::MatchesStarted(numbers),
            Obstacle::Paired(rounds) => return EditPhaseError::PairedAfter(rounds),
            Obstacle::PhaseStarted(phase) => return EditPhaseError::PhaseStarted(phase),
            Obstacle::ChangedByHand { rounds, unpair } => {
                return EditPhaseError::ChangedByHand { rounds, unpair };
            }
            Obstacle::Other(error) => error.unwrap_or(rejected),
        };
        match Refusal::of(&error) {
            Some(Refusal::Sources(refusal)) => self.sources_error(refusal).into(),
            _ => EditPhaseError::DoesNotFit(error),
        }
    }

    /// The matches of `results` (see [`Obstacle::Results`]) by phase: those of the phase `edited`
    /// first, then those of each other phase, in the order of the phases; none of a phase without
    /// such a match.
    fn by_phase(&self, results: &[(PhaseId, usize)], edited: PhaseId) -> Vec<MatchesOfPhase> {
        let phases = self.competition().phases().keys().copied();
        iter::once(edited)
            .chain(phases.filter(|phase| *phase != edited))
            .filter_map(|phase| {
                let numbers: Vec<_> = results
                    .iter()
                    .filter(|(of, _)| *of == phase)
                    .map(|(_, number)| *number)
                    .collect();
                (!numbers.is_empty()).then(|| MatchesOfPhase {
                    phase: self.name_of_phase(phase).filter(|_| phase != edited),
                    numbers,
                })
            })
            .collect()
    }
}

/// The plugins `draft`, a phase draft, configures, with the plugins its answers imply added, see
/// [`Draft::add_implied`].
pub(crate) fn completed(
    draft: &Draft<PhasePlugins>,
) -> Result<PhasePlugins, Vec<plugin_factory::draft::Issue>> {
    let mut draft = draft.clone();
    draft.add_implied();
    draft.build()
}

/// Every plugin of `axis`, in the order of their ids.
pub(super) fn plugins(axis: AnyAxis) -> Vec<Plugin> {
    axis.entries()
        .map(|entry| Plugin {
            id: entry.id(),
            label: entry.label(),
            description: entry.description(),
        })
        .collect()
}
