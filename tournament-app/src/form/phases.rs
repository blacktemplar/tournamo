//! The phases of a competition before its start as forms, set up together before they are saved.

use plugin_factory::{
    config::{Path, PluginConfig, Value},
    schema::Level,
};
use tournament_engine::{
    PhaseId, PhasePlugins, SourceOf,
    plugins::{
        draw::{DivisionOrder, Draw},
        teams::{Keep, RandomPairs},
        template::TemplateOrigin,
    },
    uuid::Uuid,
};

use super::{Context, FormView, Groups, PhaseForm};
use crate::{
    error::{PhaseDraftError, RemovePhaseError, SettingDoesNotFit},
    i18n::Language,
    session::completed,
    view::{PhaseName, Plugin},
};

/// The phases of a competition before its start, each a form, set up together and saved as one
/// action by [`Session::save_phases`](crate::session::Session::save_phases): those of a template
/// ([`Session::template_form`](crate::session::Session::template_form)), or those the competition
/// has, if any ([`Session::phases_form`](crate::session::Session::phases_form)); phases are
/// [added](Self::add) and [removed](Self::remove). Each knows the phases before it from the forms
/// before it, as the form of a new phase knows those added, so a source takes places of a phase
/// not added yet.
#[derive(Clone)]
pub struct PhasesForm {
    phases: Vec<PhaseSetUp>,
    language: Language,
}

/// The match format of the phases of a [`PhasesForm`], see [`PhasesForm::match_formats`].
#[derive(Clone)]
pub enum MatchFormats {
    /// They have the same match format with the same settings: a form of the first of them,
    /// whose match format a screen shows, see [`PhaseForm::match_format_field`], and hands to
    /// [`PhasesForm::set_match_format`] once changed.
    Same(Box<PhaseForm>),
    /// They differ.
    Mixed,
}

/// Whether the phases taking the registration are played by drawn pairs, see [`PhasesForm::dyp`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dyp {
    /// Each forms drawn pairs.
    On,
    /// Each lets everyone play on their own.
    Off,
    /// They form other teams, or not all the same.
    Other,
}

/// A phase of a [`PhasesForm`].
#[derive(Clone)]
pub(crate) struct PhaseSetUp {
    /// The id it has, or is added with, which the sources of the others name.
    pub(crate) id: PhaseId,
    /// The phase of a template it is.
    pub(crate) origin: Option<TemplateOrigin>,
    pub(crate) form: PhaseForm,
    /// How often its form changed, see [`PhasesForm::revision`].
    revision: u64,
}

impl PhaseSetUp {
    pub(crate) fn new(id: PhaseId, origin: Option<TemplateOrigin>, form: PhaseForm) -> Self {
        Self {
            id,
            origin,
            form,
            revision: 0,
        }
    }
}

impl PhasesForm {
    /// The forms `phases`.
    pub(crate) fn new(phases: Vec<PhaseSetUp>, language: Language) -> Self {
        let mut form = Self { phases, language };
        form.settle();
        form
    }

    /// The phases, in order.
    pub(crate) fn phases(&self) -> &[PhaseSetUp] {
        &self.phases
    }

    /// The ids the phases have, or are added with, in order, which their sources name.
    pub fn ids(&self) -> Vec<PhaseId> {
        self.phases.iter().map(|phase| phase.id).collect()
    }

    /// The forms of the phases, in order.
    pub fn forms(&self) -> impl Iterator<Item = &PhaseForm> {
        self.phases.iter().map(|phase| &phase.form)
    }

    /// The form of the phase at `index`.
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn form(&self, index: usize) -> &PhaseForm {
        &self.phases[index].form
    }

    /// The form of the phase `id`, if it is one of these.
    pub(crate) fn form_of(&self, id: PhaseId) -> Option<&PhaseForm> {
        let phase = self.phases.iter().find(|phase| phase.id == id)?;
        Some(&phase.form)
    }

    /// Whether the forms say anything other than `earlier`, earlier ones of the same competition,
    /// said: other phases, or one changed as [`PhaseForm::changed_since`] says.
    pub fn changed_since(&self, earlier: &Self) -> bool {
        self.phases.len() != earlier.phases.len()
            || self
                .phases
                .iter()
                .zip(&earlier.phases)
                .any(|(phase, earlier)| {
                    phase.id != earlier.id || phase.form.changed_since(&earlier.form)
                })
    }

    /// Adds a phase after the others, its form as that of a new phase added to them starts out,
    /// see [`Session::phase_form`](crate::session::Session::phase_form).
    ///
    /// # Errors
    /// Returns an error if a plugin offers an answer it does not take; then no phase is added.
    pub fn add(&mut self) -> Result<(), PhaseDraftError> {
        let match_format = self.phases.last().and_then(|before| {
            before
                .form
                .draft()
                .answers()
                .get(PhasePlugins::MATCH_FORMAT)
        });
        let form =
            PhaseForm::of_new_phase(self.context(self.phases.len()), match_format, self.language)?;
        self.phases
            .push(PhaseSetUp::new(PhaseId::new(Uuid::new_v4()), None, form));
        self.settle();
        Ok(())
    }

    /// Why [`Self::remove`] would refuse to remove the phase at `index`: the others that take
    /// entrants from it, in order; `None` if it would remove it.
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn remove_refusal(&self, index: usize) -> Option<RemovePhaseError> {
        let id = self.phases[index].id;
        let users: Vec<_> = self
            .forms()
            .enumerate()
            .filter(|(_, form)| {
                let mut sources = form.sources().iter();
                sources.any(|source| source.of() == SourceOf::Phase(id))
            })
            .map(|(user, _)| self.name(user))
            .collect();
        (!users.is_empty()).then_some(RemovePhaseError::InUse(users))
    }

    /// Removes the phase at `index`.
    ///
    /// # Errors
    /// Returns [`RemovePhaseError::InUse`] if others take entrants from it; then it stays.
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn remove(&mut self, index: usize) -> Result<(), RemovePhaseError> {
        if let Some(refusal) = self.remove_refusal(index) {
            return Err(refusal);
        }
        self.phases.remove(index);
        self.settle();
        Ok(())
    }

    /// How often the form at `index` was changed other than by [`Self::replace`]: by a change of
    /// another form it knows of, e.g. the name of a phase it takes places of, or by a setting of
    /// all forms. A screen editing a copy of it, which it hands to [`Self::replace`], takes it
    /// anew once this changes.
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn revision(&self, index: usize) -> u64 {
        self.phases[index].revision
    }

    /// Whether every phase can be added as its form stands.
    pub fn complete(&self) -> bool {
        self.forms().all(|form| form.view().complete)
    }

    /// The lowest level showing everything that is wrong with settings of the phases that `level`
    /// hides, if anything is, see [`FormView::hidden_issues`](super::FormView::hidden_issues); at
    /// the basic level those the basic view hides.
    pub fn hidden_issues(&self, level: Level) -> Option<Level> {
        let dyp = self.dyp();
        // the basic view shows the match format of all phases from the first form
        let same = matches!(self.match_formats(), Some(MatchFormats::Same(_)));
        self.forms()
            .enumerate()
            .filter_map(|(index, form)| match level {
                Level::Basic => {
                    form.view_basic_among(form.basic_fields(), dyp, same && index == 0)
                        .hidden_issues
                }
                _ => form.view_at(level).hidden_issues,
            })
            .max()
    }

    /// What an operator of `level` is told of the phase at `index` in a summary of all phases, see
    /// [`PhaseForm::view_told`]: at the basic level without what such a summary says once for all
    /// of them, as the form does, their match format ([`Self::match_formats`]) and that they play
    /// in teams ([`Self::dyp`]).
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn view_told(&self, index: usize, level: Level) -> FormView {
        let mut elsewhere = Vec::new();
        if level == Level::Basic {
            elsewhere.push(Path::ROOT.field(PhasePlugins::MATCH_FORMAT));
            if matches!(self.dyp(), Some(Dyp::On | Dyp::Other))
                && self.of_registration().contains(&index)
            {
                elsewhere.push(Path::ROOT.field(PhasePlugins::TEAMS));
            }
        }
        self.form(index).view_told_without(level, &elsewhere)
    }

    /// Replaces the form at `index` with `form`, a changed copy of it, and lets the other forms
    /// know.
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn replace(&mut self, index: usize, form: PhaseForm) {
        self.phases[index].form = form;
        self.settle();
    }

    /// What the phase at `index` is called, see [`PhaseName`].
    ///
    /// # Panics
    /// Panics if there is no form at `index`.
    pub fn name(&self, index: usize) -> PhaseName {
        let form = self.form(index);
        let name = form.name().trim();
        PhaseName {
            number: index + 1,
            name: (!name.is_empty()).then(|| name.to_owned()),
            format: form.chosen_format().unwrap_or(Plugin {
                id: "",
                label: "",
                description: None,
            }),
        }
    }

    /// Gives each form what it knows of the phases before it and of the places the others take,
    /// in order, so that each takes the teams the forms before it send as they stand.
    fn settle(&mut self) {
        for index in 0..self.phases.len() {
            let context = self.context(index);
            if self.phases[index].form.set_context(context) {
                self.phases[index].revision += 1;
            }
        }
    }

    /// What the form at `index` knows of the competition: the forms before it, as phases.
    fn context(&self, index: usize) -> Context {
        let before = 0..index;
        Context {
            number: index + 1,
            earlier: before
                .clone()
                .map(|earlier| (self.phases[earlier].id, self.name(earlier)))
                .collect(),
            entrants_per_ranking: before
                .clone()
                .filter_map(|earlier| {
                    let size = self.form(earlier).teams_of_one_size()?;
                    Some((self.phases[earlier].id, size))
                })
                .collect(),
            taken: (0..self.phases.len())
                .filter(|other| *other != index)
                .flat_map(|other| {
                    let name = self.name(other);
                    self.form(other)
                        .sources()
                        .iter()
                        .map(move |source| (*source, name.clone()))
                })
                .collect(),
            registration_closed: false,
            groups: before
                .filter_map(|earlier| Some((self.phases[earlier].id, groups(self.form(earlier))?)))
                .collect(),
        }
    }

    /// The match format of the phases: [`MatchFormats::Same`] with the first form if all have
    /// the same with the same settings; `None` if there is no phase.
    pub fn match_formats(&self) -> Option<MatchFormats> {
        let answer = |form: &PhaseForm| {
            form.draft()
                .answers()
                .get(PhasePlugins::MATCH_FORMAT)
                .cloned()
        };
        let first = self.forms().next()?;
        Some(if self.forms().any(|form| answer(form) != answer(first)) {
            MatchFormats::Mixed
        } else {
            MatchFormats::Same(Box::new(first.clone()))
        })
    }

    /// Plays every phase in the match format `form` answers, and returns whether that changed any.
    /// What was typed into it and not taken is kept at the first phase, which shows it, so that
    /// the phases are not [complete](Self::complete) before it is corrected.
    ///
    /// # Errors
    /// Returns an error naming the first phase the match format does not fit, e.g. one allowing
    /// draws for a knockout; then no form changes.
    pub fn set_match_format(&mut self, form: &PhaseForm) -> Result<bool, SettingDoesNotFit> {
        let Some(answer) = form
            .draft()
            .answers()
            .get(PhasePlugins::MATCH_FORMAT)
            .cloned()
        else {
            return Ok(false);
        };
        let all: Vec<_> = (0..self.phases.len()).collect();
        let changed = self.answer_all(&all, PhasePlugins::MATCH_FORMAT, &answer)?;
        if let Some(first) = self.phases.first_mut() {
            first.form.reject_match_format_as(form);
            first.revision += 1;
        }
        Ok(changed)
    }

    /// The forms of phases taking places of the registration, by their positions.
    fn of_registration(&self) -> Vec<usize> {
        (0..self.phases.len())
            .filter(|index| {
                self.form(*index)
                    .sources()
                    .iter()
                    .any(|source| source.of() == SourceOf::Registration)
            })
            .collect()
    }

    /// Whether the teams of a phase [`Self::dyp`] is about differ from what is expected of them,
    /// see [`PhaseForm::differs`].
    pub fn dyp_differs(&self) -> bool {
        self.of_registration()
            .into_iter()
            .any(|index| self.form(index).differs(PhasePlugins::TEAMS))
    }

    /// Whether the phases taking places of the registration are played by drawn pairs; `None`
    /// where that is not offered: there is no such phase, or they are not all played so and one of
    /// them cannot be, e.g. a Monster DYP, which draws pairs of its own. Drawn pairs that do not
    /// fit are still [`Dyp::On`], so that they can be taken back.
    pub fn dyp(&self) -> Option<Dyp> {
        let phases = self.of_registration();
        if phases.is_empty() {
            return None;
        }
        let teams: Vec<_> = phases
            .iter()
            .map(|index| {
                self.form(*index)
                    .draft()
                    .answers()
                    .get(PhasePlugins::TEAMS)
                    .and_then(PluginConfig::from_answer)
                    .map(|config| config.plugin().to_owned())
            })
            .collect();
        let all = |id: &str| teams.iter().all(|team| team.as_deref() == Some(id));
        if all(<RandomPairs as plugin_factory::PluginType>::ID) {
            return Some(Dyp::On);
        }
        let pairs = Value::from(PluginConfig::of::<RandomPairs>());
        let fits = phases.iter().all(|index| {
            let mut draft = self.form(*index).draft().clone();
            draft
                .set(&Path::ROOT.field(PhasePlugins::TEAMS), pairs.clone())
                .ok()
                .and_then(|()| draft.with_defaults().ok())
                .is_some_and(|draft| completed(&draft).is_ok())
        });
        if !fits {
            return None;
        }
        Some(if all(<Keep as plugin_factory::PluginType>::ID) {
            Dyp::Off
        } else {
            Dyp::Other
        })
    }

    /// Plays the phases taking places of the registration by drawn pairs if `on`, else everyone
    /// on their own, and returns whether that changed anything. The phases after them keep the
    /// teams they are sent.
    ///
    /// # Errors
    /// Returns an error naming the first phase that cannot be played so; then no form changes.
    pub fn set_dyp(&mut self, on: bool) -> Result<bool, SettingDoesNotFit> {
        let teams = if on {
            PluginConfig::of::<RandomPairs>()
        } else {
            PluginConfig::of::<Keep>()
        };
        let phases = self.of_registration();
        self.answer_all(&phases, PhasePlugins::TEAMS, &teams.into())
    }

    /// Answers the field `field` of the forms at `indices` with `answer`, and returns whether
    /// that changed any. A form that could be added before must still be addable after.
    fn answer_all(
        &mut self,
        indices: &[usize],
        field: &str,
        answer: &Value,
    ) -> Result<bool, SettingDoesNotFit> {
        let mut changed = Vec::new();
        for &index in indices {
            let form = self.form(index);
            if form.draft().answers().get(field) == Some(answer) {
                continue;
            }
            let fitted = completed(form.draft()).is_ok();
            let edited = form
                .with_answer(field, answer)
                .filter(|edited| !fitted || completed(edited.draft()).is_ok())
                .ok_or_else(|| SettingDoesNotFit(self.name(index)))?;
            changed.push((index, edited));
        }
        let any = !changed.is_empty();
        for (index, edited) in changed {
            self.phases[index].form = edited;
            self.phases[index].revision += 1;
        }
        self.settle();
        Ok(any)
    }
}

/// The groups side by side the phase `form` configures is played in, if it is played in several.
fn groups(form: &PhaseForm) -> Option<Groups> {
    let answers = form.draft().answers();
    let count = answers.get(PhasePlugins::DIVISIONS)?.as_u64()? as usize;
    let parallel = answers
        .get(PhasePlugins::DRAW)
        .and_then(PluginConfig::from_answer)
        .and_then(|config| config.build::<dyn Draw>().ok())
        .is_none_or(|draw| draw.order() == DivisionOrder::Parallel);
    (count > 1 && parallel).then_some(Groups { count, sizes: None })
}
