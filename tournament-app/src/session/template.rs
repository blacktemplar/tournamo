//! Setting up the phases of a competition by a template.

use plugin_factory::{catalog::AnyAxis, config::Config, schema::Level};
use tournament_engine::{
    AddPhase, Columns, Phase, PhaseId, Source, SourceOf,
    plugins::template::{
        Template, TemplateError, TemplateOrigin, TemplatePhase, TemplateProblem, TemplateSourceOf,
    },
    undoable_state_machine::{LogEntry, LogEntryKind, TransitionId},
    uuid::Uuid,
};

use super::{
    Session,
    phase::{completed, plugins},
    refused,
};
use crate::{
    error::{AddTemplateError, Refusal},
    form::{Context, PhaseForm, TemplateForm},
    i18n::Translator,
    view::{PhaseName, Plugin},
};

/// The template the phases of a competition were added by, and how they differ from it, see
/// [`Session::based_on`].
#[derive(Debug, Clone, PartialEq)]
pub struct BasedOn {
    /// The template, as [`Session::templates`] lists it.
    pub template: Plugin,
    /// The phases added besides those of the template, in order.
    pub added: Vec<PhaseName>,
    /// The phases of the template that were removed, in the order of the template.
    pub removed: Vec<RemovedPhase>,
}

/// A phase of a template that was removed, see [`BasedOn::removed`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedPhase {
    /// Its position among the phases of the template, the first being 1.
    pub number: usize,
    /// Its name, in the language asked for; `None` for a phase the template leaves unnamed.
    pub name: Option<String>,
}

/// The sources of the phase `phase` of a template, taking places of the phases `id_of` gives for
/// their positions among those of the template.
pub(crate) fn sources_of(phase: &TemplatePhase, id_of: impl Fn(usize) -> PhaseId) -> Vec<Source> {
    phase
        .sources
        .iter()
        .map(|source| {
            let of = match source.of {
                TemplateSourceOf::Registration => SourceOf::Registration,
                TemplateSourceOf::Phase(index) => SourceOf::Phase(id_of(index)),
            };
            Source::new(of, source.from, source.to)
        })
        .collect()
}

/// The template `id`.
fn template(id: &str) -> Result<Box<dyn Template>, AddTemplateError> {
    <dyn Template>::of(id).ok_or_else(|| AddTemplateError::UnknownTemplate(id.to_owned()))
}

impl Session {
    /// The template the phases of the competition were added by, with the phases added besides
    /// and those of it removed, the names of those in the language of `tr`; `None` if no phase was
    /// added by a template this version knows.
    ///
    /// The template is compared as it is now, not as it was when it added the phases.
    pub fn based_on(&self, tr: &Translator) -> Option<BasedOn> {
        let phases = self.competition().phases();
        let id = phases
            .values()
            .find_map(|phase| phase.template())
            .map(|origin| origin.template.clone())?;
        let template = Self::templates()
            .into_iter()
            .find(|template| template.id == id)?;
        let of_template = <dyn Template>::of(&id)?.phases(self.teams_registered());
        let position = |phase: &Phase| {
            phase
                .template()
                .filter(|origin| origin.template == id && origin.phase < of_template.len())
                .map(|origin| origin.phase)
        };
        let added = phases
            .values()
            .filter(|phase| position(phase).is_none())
            .map(|phase| self.phase_name(phase))
            .collect();
        let removed = of_template
            .iter()
            .enumerate()
            .filter(|(index, _)| !phases.values().any(|phase| position(phase) == Some(*index)))
            .map(|(index, phase)| RemovedPhase {
                number: index + 1,
                name: phase.name.as_ref().map(|name| tr.template_phase(&id, name)),
            })
            .collect();
        Some(BasedOn {
            template,
            added,
            removed,
        })
    }

    /// The level of the settings a screen opens the competition at: basic while it has no phase
    /// or was set up by a template, else advanced, the level its own phases were set up at.
    pub fn opening_level(&self) -> Level {
        let phases = self.competition().phases();
        if phases.is_empty() || phases.values().any(|phase| phase.template().is_some()) {
            Level::Basic
        } else {
            Level::Advanced
        }
    }

    /// How many teams the first phase taking places of the registration forms of all entrants, as
    /// many as there are now; as many as entrants while there is no such phase.
    fn teams_registered(&self) -> usize {
        let competition = self.competition();
        let per_team = competition
            .phases()
            .values()
            .find(|phase| {
                let mut sources = phase.sources().iter();
                sources.any(|source| source.of() == SourceOf::Registration)
            })
            .and_then(|phase| competition.entrants_per_ranking(&phase.id()))
            .map_or(1, |size| size.get() as usize);
        competition.entrants().len() / per_team
    }

    /// The answers of the phase of a template the phase `phase` was added as, as the template
    /// gives them now for the entrants there are now; `None` if it was not added by a template, or
    /// by none this version knows.
    pub(super) fn template_answers(&self, phase: &Phase) -> Option<Config> {
        let origin = phase.template()?;
        <dyn Template>::of(&origin.template)?
            .phases(self.teams_registered())
            .into_iter()
            .nth(origin.phase)
            .map(|phase| phase.answers)
    }

    /// The name, empty for none, and the sources of the phase of a template the phase `phase` was
    /// added as, as the template gives them now for the entrants there are now, named in the
    /// language of the session, its sources taking places of the phases added as those of the
    /// template it takes places of; `None` if it was not added by a template, or by none this
    /// version knows.
    pub(super) fn template_entry(&self, phase: &Phase) -> Option<(String, Vec<Source>)> {
        let origin = phase.template()?;
        let of_template = <dyn Template>::of(&origin.template)?.phases(self.teams_registered());
        let of = of_template.get(origin.phase)?;
        let tr = Translator::new(self.language, &[]);
        let name = of
            .name
            .as_ref()
            .map(|name| tr.template_phase(&origin.template, name))
            .unwrap_or_default();
        // a phase of the template not added, or removed, is none of the competition
        let added_as = |index: usize| {
            self.competition()
                .phases()
                .values()
                .find(|phase| {
                    phase.template().is_some_and(|added| {
                        added.template == origin.template && added.phase == index
                    })
                })
                .map_or(PhaseId::new(Uuid::nil()), Phase::id)
        };
        Some((name, sources_of(of, added_as)))
    }

    /// Every template a competition can be set up by, in the order of their ids.
    pub fn templates() -> Vec<Plugin> {
        plugins(AnyAxis::of::<dyn Template>())
    }

    /// The phases of the template `id`, a [`Plugin::id`], for the entrants there are now (see
    /// [`TemplateForm::set_entrants`] for others later), as forms to be refined before
    /// [`Self::add_template_form`] adds them, named in the language of `tr`, each compared with
    /// the template (see [`PhaseForm::compared_with`]).
    ///
    /// # Errors
    /// Returns an error if the competition has a phase, there is no such template, or it does not
    /// expand.
    pub fn template_form(
        &self,
        id: &str,
        tr: &Translator,
    ) -> Result<TemplateForm, AddTemplateError> {
        if !self.competition().phases().is_empty() {
            return Err(AddTemplateError::HasPhases);
        }
        let entrants = self.competition().entrants().len();
        let of_template = template(id)?.phases(entrants);
        let phases = self
            .competition()
            .expand(
                id,
                &of_template,
                || PhaseId::new(Uuid::new_v4()),
                |phrase| tr.template_phase(id, phrase),
            )
            .map_err(AddTemplateError::DoesNotExpand)?;
        let ids = phases.iter().map(AddPhase::id).collect();
        let forms = phases
            .iter()
            .zip(&of_template)
            .enumerate()
            .map(|(index, (added, phase))| {
                let draft = self
                    .competition()
                    .phase_draft(added.sources())
                    .with_answers(&added.plugins().config())
                    .map_err(|error| {
                        AddTemplateError::DoesNotExpand(TemplateError {
                            phase: index,
                            problem: TemplateProblem::Answers(error),
                        })
                    })?;
                Ok(PhaseForm::new(draft)
                    .in_language(self.language)
                    .compared_with(phase.answers.clone())
                    .expecting_entry(
                        added.name().unwrap_or_default().to_owned(),
                        added.sources().to_vec(),
                    )
                    .of_phase(
                        Context::default(),
                        added.name(),
                        added.sources().to_vec(),
                        Columns::new(),
                    ))
            })
            .collect::<Result<_, AddTemplateError>>()?;
        Ok(TemplateForm::new(id, ids, forms, entrants))
    }

    /// Adds the phases of `form`, as their forms stand, as one action, which one [`Self::undo`]
    /// takes back, and returns their ids in order. They are ordinary phases, each edited and
    /// removed as any phase, remembering the template.
    ///
    /// # Errors
    /// Returns an error if the competition has a phase, a phase cannot be played as its form
    /// stands, or a phase is refused, as [`Self::add_phase`] would refuse it; then none is added.
    pub fn add_template_form(
        &mut self,
        form: &TemplateForm,
    ) -> Result<Vec<PhaseId>, AddTemplateError> {
        if !self.competition().phases().is_empty() {
            return Err(AddTemplateError::HasPhases);
        }
        let meta = self.meta();
        let mut entries = Vec::new();
        for (index, (id, phase)) in form.ids().iter().zip(form.forms()).enumerate() {
            let (name, sources) = phase.entry()?;
            let invalid = || AddTemplateError::Invalid(form.name(index));
            if !phase.all_taken() {
                return Err(invalid());
            }
            let plugins = completed(phase.draft()).map_err(|_| invalid())?;
            let added = AddPhase::new(*id, plugins)
                .with_name(name)
                .with_sources(sources)
                .with_columns(phase.columns().clone())
                .with_template(Some(TemplateOrigin {
                    template: form.template().to_owned(),
                    phase: index,
                }));
            entries.push(LogEntry::new(
                TransitionId::new(),
                LogEntryKind::Apply(added.into()),
                meta,
            ));
        }
        self.history
            .apply_all(&mut self.machine, entries)
            .map_err(|error| {
                refused(error, AddTemplateError::Rejected, |refusal| match refusal {
                    Refusal::Sources(refusal) => Some(self.sources_error(refusal).into()),
                    _ => None,
                })
            })?;
        Ok(form.ids().to_vec())
    }

    /// Adds the phases of the template `id`, a [`Plugin::id`], as it sets them up, named in the
    /// language of `tr`: [`Self::template_form`] added by [`Self::add_template_form`].
    ///
    /// # Errors
    /// Returns an error as either does; then none is added.
    pub fn add_template(
        &mut self,
        id: &str,
        tr: &Translator,
    ) -> Result<Vec<PhaseId>, AddTemplateError> {
        let form = self.template_form(id, tr)?;
        self.add_template_form(&form)
    }
}
