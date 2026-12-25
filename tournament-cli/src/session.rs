//! A competition being run at the prompt, from the first command typed to the last.
//!
//! A [`Session`] executes every [`Command`] through the app's session. It is saved as the
//! competition's transition log rather than as a snapshot, next to the
//! [`People`](tournament_app::people::People) the entrants are, which the log knows by id only.
//! What can be undone and redone is what the session did itself, which is not saved: a loaded
//! competition starts with nothing to undo.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    io,
    num::{NonZeroU32, NonZeroUsize},
};

use plugin_factory::{
    catalog::{AnyAxis, PluginEntry},
    config::{Config, ConfigError, Path as ConfigPath, PluginConfig, Value},
    draft::{Draft, Issue},
    schema::{Configurable as _, Field, FieldKind},
};
use thiserror::Error;
use tournament_app::{
    error::{self as app_error, ImportError, RedoError, UndoError},
    file::{File, Format},
    i18n::{Language, Translator},
    people::Rating,
    session::Session as AppSession,
    view::{self, DivisionRef, division_letter},
};
use tournament_engine::{
    Annotated as _, Competition, Division, DivisionData, Entrant, EntrantId, Match, MatchId,
    MatchResult, Phase, PhaseId, PhasePlugins, RankingId, Sides, Source, SourceOf, Standing, Table,
    TypeMap,
    entities::columns::ShownColumn,
    plugins::{phase_format::PhaseFormat, ranker::SliceRanker, template::Template},
};

use crate::{
    command::{Command, Reported, ReportedResult, SourceArg},
    questionnaire::{self, AcceptDefaults, IssueList},
    storage::Storage,
};

/// What a phase configured at the prompt is for, see [`Session::apply_phase`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Configuring {
    /// A phase added, named `name` and taking entrants `from`, see `add-phase`.
    Added {
        name: Option<String>,
        from: Vec<SourceArg>,
    },
    /// The phase of the number `phase` edited, by default the only running one.
    Edited { phase: Option<NonZeroUsize> },
}

impl Configuring {
    /// What the prompt says when the configuration is cancelled.
    pub fn cancelled(&self) -> &'static str {
        match self {
            Self::Added { .. } => "cancelled, no phase added",
            Self::Edited { .. } => "cancelled, the phase is unchanged",
        }
    }
}

/// What the prompt does after a command was executed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Show the text, which may be empty, and wait for the next command.
    Continue(String),
    /// End the session.
    Exit,
}

/// Why a command was not executed. A command that fails leaves the session unchanged.
#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    AddEntrant(#[from] app_error::AddEntrantError),
    #[error(transparent)]
    RemoveEntrant(#[from] app_error::RemoveEntrantError),
    #[error(transparent)]
    Rate(#[from] app_error::RateEntrantError),
    #[error(transparent)]
    AddPhase(app_error::AddPhaseError),
    #[error(transparent)]
    EditPhase(app_error::EditPhaseError),
    #[error(transparent)]
    UndoReport(app_error::UndoReportError),
    #[error(transparent)]
    Pair(#[from] app_error::PairError),
    #[error(
        "there is no round to pair now: a match of the round before is still to play, or the last \
         round is paired"
    )]
    NothingToPair,
    #[error(transparent)]
    Unpair(#[from] app_error::UnpairError),
    #[error(transparent)]
    ChangeRound(#[from] app_error::ChangeRoundError),
    #[error("{0:?} plays in no team of the phase")]
    NotInPhase(String),
    #[error("{0:?} and {1:?} have an open match or a bye together in no round")]
    NothingToSwap(String, String),
    #[error("{0:?} and {1:?} do not both have an open match or a bye in round {2}")]
    NothingToSwapIn(String, String, NonZeroU32),
    #[error(transparent)]
    Start(#[from] app_error::StartError),
    #[error(transparent)]
    StartPhase(#[from] app_error::StartPhaseError),
    #[error("there is no phase number {0}")]
    UnknownPhase(NonZeroUsize),
    #[error("several phases are running; name one with --phase")]
    SeveralRunning,
    #[error("the phase has not started yet")]
    PhaseNotStarted,
    #[error(transparent)]
    Report(#[from] app_error::ReportError),
    #[error("there is no entrant named {0:?}")]
    UnknownEntrant(String),
    /// A session never reads from the terminal, so a phase that is not given by its format has to
    /// be configured before it reaches one, see [`questionnaire::fill_phase`].
    #[error("configuring a phase needs a terminal to ask at; name a format, see `help add-phase`")]
    NotConfigured,
    /// A session never reads from the terminal, so the phase has to be edited before it reaches
    /// one, see [`Session::apply_phase`].
    #[error("editing the phase needs a terminal to ask at")]
    NotEdited,
    #[error("the competition has no phase yet")]
    NoPhase,
    /// No registered phase format goes by this name.
    #[error(
        "there is no format {0:?}; the formats are: {formats}",
        formats = format_names().join(", ")
    )]
    UnknownFormat(String),
    /// No registered template goes by this name.
    #[error(
        "there is no template {0:?}; the templates are: {templates}",
        templates = AnyAxis::of::<dyn Template>()
            .entries()
            .map(format_name)
            .collect::<Vec<_>>()
            .join(", ")
    )]
    UnknownTemplate(String),
    #[error(transparent)]
    AddTemplate(app_error::AddTemplateError),
    /// An answer to a field of a format is not written as `FIELD=VALUE`.
    #[error("{0:?} is no answer; write it as FIELD=VALUE")]
    NotAnAnswer(String),
    /// The format has no field of this name.
    #[error("{format} has no field {field:?}")]
    UnknownField { format: &'static str, field: String },
    /// The value given for a field is not one it takes.
    #[error("{value:?} does not answer {field:?}")]
    InvalidAnswer { field: String, value: String },
    #[error("the competition has not started yet")]
    NotStarted,
    #[error("there is no match number {0}")]
    UnknownMatch(NonZeroUsize),
    #[error("the phase has no division {0}")]
    UnknownDivision(String),
    #[error("enter the scores first, then the result if it is not the one they give")]
    ResultBeforeScores,
    #[error("#{0} does not take the scores entered")]
    ScoresNotTaken(NonZeroUsize),
    #[error("#{0} has no result that could be undone")]
    NotReported(NonZeroUsize),
    /// The match whose result depends on the undone one is scheduled because of it, e.g. the final
    /// a semifinal decides the participants of.
    #[error("#{0} cannot be undone, because a later result depends on it; undo that one first")]
    ReportDependedOn(NonZeroUsize),
    #[error("there is nothing to undo")]
    NothingToUndo,
    #[error("there is nothing to redo")]
    NothingToRedo,
    #[error(
        "a change made elsewhere since keeps this from being undone, so nothing more can be undone"
    )]
    UndoChangedElsewhere,
    #[error(
        "a change made elsewhere since keeps this from being redone, so nothing more can be redone"
    )]
    RedoChangedElsewhere,
    #[error("the competition has not been saved yet, so a name to save it under is needed")]
    NoName,
    #[error("there are unsaved changes; save them, or exit with --force to discard them")]
    UnsavedChanges,
    /// A phase given by its format leaves something unanswered that offers no answer, see
    /// [`AcceptDefaults`].
    #[error("the phase cannot be added: {0}")]
    Unanswered(#[from] questionnaire::Error),
    /// No phase can be built from its draft: its plugins do not fit together, or miss something no
    /// implied plugin provides.
    #[error("the phase cannot be played this way:{}", IssueList(.0))]
    InvalidPhase(Vec<Issue>),
    /// A plugin added to a phase does not fit its configuration.
    #[error(transparent)]
    Configuration(#[from] ConfigError),
    #[error("cannot read {name}: {source}")]
    Read { name: String, source: io::Error },
    #[error("{name} is not a competition saved by this CLI: {}", not_loaded(.source))]
    Load { name: String, source: ImportError },
    #[error("cannot serialize the competition: {0}")]
    Serialize(serde_json::Error),
    #[error("cannot save {name}: {source}")]
    Write { name: String, source: io::Error },
}

/// A competition being run at the prompt, together with the storage it is saved to and the name it
/// is saved under.
///
/// The app session owns competition operations, people, and undo history. This wrapper owns
/// command output and the explicit whole-file save policy.
pub struct Session {
    session: AppSession,
    storage: Box<dyn Storage>,
    name: Option<String>,
    /// [`AppSession::changes`] when the competition was last saved or loaded.
    saved_changes: usize,
}

impl Session {
    /// Creates a session for a new competition with a random seed, saved to `storage`. It has no
    /// name yet, see [`Session::named`].
    pub fn new(storage: impl Storage + 'static) -> Self {
        let session = AppSession::new("");
        Self {
            saved_changes: session.changes(),
            session,
            storage: Box::new(storage),
            name: None,
        }
    }

    /// This session, saving its competition under `name` once it is saved without one.
    pub fn named(self, name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..self
        }
    }

    /// Loads the competition saved in `storage` under `name`, which also becomes the name it is
    /// saved under. The session has done nothing yet, so there is nothing to undo.
    ///
    /// # Errors
    /// Returns an error if nothing can be read under `name`, or what is read is no log that
    /// replays into a competition.
    pub fn load(storage: impl Storage + 'static, name: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        let text = storage.read(&name).and_then(|bytes| {
            String::from_utf8(bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
        });
        let text = match text {
            Ok(text) => text,
            Err(source) => return Err(Error::Read { name, source }),
        };
        let file = File::read(&text).map_err(|source| Error::Load {
            name: name.clone(),
            source,
        })?;
        let session = AppSession::from_file(file, &name);
        Ok(Self {
            saved_changes: session.changes(),
            session,
            storage: Box::new(storage),
            name: Some(name),
        })
    }

    pub fn competition(&self) -> &Competition {
        self.session.competition()
    }

    /// The name the competition is saved under unless a save is given another one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.session.changes() != self.saved_changes
    }

    /// Executes `command`, returning what to show and whether to go on.
    ///
    /// # Errors
    /// Returns an error if the command cannot be executed, in which case the session is unchanged.
    pub fn execute(&mut self, command: Command) -> Result<Outcome, Error> {
        let output = match command {
            Command::Entrants => self.entrants(),
            Command::AddEntrant { names, rating } => self.add_entrants(names, rating)?,
            Command::Rate { name, rating } => self.rate(&name, rating)?,
            Command::RemoveEntrant { name } => self.remove_entrant(&name)?,
            Command::AddPhase {
                format,
                answers,
                name,
                from,
            } => {
                let format = format.ok_or(Error::NotConfigured)?;
                self.add_phase_in(&format, &answers, Configuring::Added { name, from })?
            }
            Command::Templates => templates(),
            Command::AddTemplate { template } => self.add_template(&template)?,
            Command::EditPhase { .. } => return Err(Error::NotEdited),
            Command::Start => self.start()?,
            Command::StartPhase { phase } => self.start_phase(phase)?,
            Command::Phases => self.phases(),
            Command::Matches {
                open,
                round,
                phase,
                division,
            } => self.matches(self.played_phase(phase)?, division, open, round)?,
            Command::Report {
                phase,
                number,
                entry,
            } => self.report(self.played_phase(phase)?, number, entry)?,
            Command::Pair { phase, division } => self.pair(self.played_phase(phase)?, division)?,
            Command::Unpair { phase, division } => {
                self.unpair(self.played_phase(phase)?, division)?
            }
            Command::Swap {
                first,
                second,
                round,
                phase,
            } => self.swap(self.played_phase(phase)?, &first, &second, round)?,
            Command::UndoReport { phase, number } => {
                self.undo_report(self.played_phase(phase)?, number)?
            }
            Command::Ranking {
                competition: true, ..
            } => self.competition_ranking(),
            Command::Ranking {
                phase, division, ..
            } => self.ranking(self.played_phase(phase)?, division)?,
            Command::Undo => self.undo()?,
            Command::Redo => self.redo()?,
            Command::Save { name } => self.save(name)?,
            Command::Exit { force } => {
                if self.has_unsaved_changes() && !force {
                    return Err(Error::UnsavedChanges);
                }
                return Ok(Outcome::Exit);
            }
        };
        Ok(Outcome::Continue(output))
    }

    fn entrants(&self) -> String {
        let entrants = self.competition().entrants();
        if entrants.is_empty() {
            return "there are no entrants yet".to_owned();
        }
        let seeds = self.session.seeds();
        self.session
            .entrants()
            .iter()
            .map(|row| {
                let name = self.name_of(&row.id);
                match (row.rating, seeds.get(&row.id)) {
                    (Some(rating), Some(seed)) => format!("{name} (rating {rating}, seed {seed})"),
                    _ => name.to_owned(),
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn entrant_named(&self, name: &str) -> Option<&Entrant> {
        // a name is kept tidied
        let name = tournament_app::session::tidied(name);
        self.competition()
            .entrants()
            .values()
            .find(|entrant| self.name_of(&entrant.id()) == name)
    }

    /// The name the entrant `id` is shown with. Every entrant this CLI adds has one, so the
    /// fallback is only for a log written by someone else.
    fn name_of(&self, id: &EntrantId) -> &str {
        self.session.people().name(id).unwrap_or("<unnamed>")
    }

    /// Adds all of `names`, each rated `rating`, or, if any of them is not a valid new name, none
    /// of them.
    fn add_entrants(
        &mut self,
        names: Vec<String>,
        rating: Option<Rating>,
    ) -> Result<String, Error> {
        if rating.is_some() && self.competition().is_started() {
            return Err(app_error::AddEntrantError::Started.into());
        }
        let ids = self.session.add_named_entrants(&names)?;
        for id in ids {
            self.session.set_rating(id, rating)?;
        }
        Ok(format!(
            "{} entrant(s) added, {} in total",
            names.len(),
            self.competition().entrants().len()
        ))
    }

    /// Rates the entrant named `name` `rating`, or removes its rating if `None`.
    fn rate(&mut self, name: &str, rating: Option<Rating>) -> Result<String, Error> {
        let entrant_id = self
            .entrant_named(name)
            .ok_or_else(|| Error::UnknownEntrant(name.to_owned()))?
            .id();
        self.session.set_rating(entrant_id, rating)?;
        Ok(match rating {
            Some(rating) => format!("{name} rated {rating}"),
            None => format!("{name} is not rated"),
        })
    }

    fn remove_entrant(&mut self, name: &str) -> Result<String, Error> {
        let entrant_id = self
            .entrant_named(name)
            .ok_or_else(|| Error::UnknownEntrant(name.to_owned()))?
            .id();
        self.session.remove_entrant(entrant_id)?;
        Ok(format!("{name} removed"))
    }

    /// Adds the phase `draft` configures or edits a phase to it, as `configuring` says. `draft` is
    /// a [`Competition::phase_draft`] of this session's competition.
    ///
    /// A calculator that has nothing to be configured is added for a metric the phase needs and
    /// nothing calculates, see [`Draft::add_implied`]; one with fields is never added unasked.
    /// `draft` itself is left as it is, so that it can be fixed and applied again.
    ///
    /// # Errors
    /// Returns an error if the plugins `draft` configures do not fit together, e.g.
    /// [`Error::InvalidPhase`], the sources of an added phase are refused, or, for an edit, there
    /// is no such phase or a change made after the phase was added, e.g. a reported result, does
    /// not fit the edited phase.
    pub fn apply_phase(
        &mut self,
        configuring: &Configuring,
        draft: &Draft<PhasePlugins>,
    ) -> Result<String, Error> {
        match configuring {
            Configuring::Added { name, from } => self.add_phase(draft, name.clone(), from),
            Configuring::Edited { phase } => self.edit_phase(*phase, draft),
        }
    }

    /// Adds the phase `draft` configures, named `name` and taking entrants `from`, by default
    /// the whole registration for the first phase, else every place of the phase before.
    fn add_phase(
        &mut self,
        draft: &Draft<PhasePlugins>,
        name: Option<String>,
        from: &[SourceArg],
    ) -> Result<String, Error> {
        let sources = self.sources(from)?;
        let mut form = self
            .session
            .phase_form_with(draft.clone(), None)
            .map_err(|_| Error::NoPhase)?;
        form.set_name(name.as_deref().unwrap_or_default());
        form.set_sources(sources);
        let id = self.session.add_phase(&form).map_err(|error| match error {
            app_error::AddPhaseError::Invalid(issues) => Error::InvalidPhase(issues),
            error => Error::AddPhase(error),
        })?;
        let summary = summary(&self.phase(id)?.config());
        Ok(format!("phase added: {summary}"))
    }

    /// The sources of a phase taking entrants `from`, by default the whole registration for the
    /// first phase, else every place of the phase before.
    ///
    /// # Errors
    /// Returns an error if `from` names a phase the competition does not have.
    fn sources(&self, from: &[SourceArg]) -> Result<Vec<Source>, Error> {
        if from.is_empty() {
            return Ok(vec![match self.competition().phases().values().last() {
                Some(before) => Source::everyone(SourceOf::Phase(before.id())),
                None => Source::registration(),
            }]);
        }
        from.iter()
            .map(|source| {
                let of = match source.phase {
                    None => SourceOf::Registration,
                    Some(number) => SourceOf::Phase(self.phase_id(Some(number))?),
                };
                Ok(Source::new(of, source.from, source.to))
            })
            .collect()
    }

    /// A draft of a new phase taking entrants `from` (see `add-phase`), with nothing answered, to
    /// be configured and handed to [`Self::apply_phase`].
    ///
    /// # Errors
    /// Returns an error if `from` names a phase the competition does not have.
    pub fn new_phase_draft(&self, from: &[SourceArg]) -> Result<Draft<PhasePlugins>, Error> {
        Ok(self.competition().phase_draft(&self.sources(from)?))
    }

    /// A draft of the phase of the number `phase`, by default the only running one, holding the
    /// configuration it is played with, see [`Phase::config`], to be changed and handed to
    /// [`Self::apply_phase`].
    ///
    /// # Errors
    /// Returns [`Error::NoPhase`] if the competition has no phase, and an error if there is no
    /// such phase.
    pub fn phase_draft_to_edit(
        &self,
        phase: Option<NonZeroUsize>,
    ) -> Result<Draft<PhasePlugins>, Error> {
        self.session
            .phase_draft_to_edit(self.phase_id(phase)?)
            .map_err(|_| Error::NoPhase)
    }

    /// Plays the phase of the number `phase`, by default the only running one, as `draft`
    /// configures it, keeping its name, sources and columns, as if it had been added that way, see
    /// [`reconfigure_phase`].
    ///
    /// [`reconfigure_phase`]: tournament_engine::CompetitionStateMachineExt::reconfigure_phase
    fn edit_phase(
        &mut self,
        phase: Option<NonZeroUsize>,
        draft: &Draft<PhasePlugins>,
    ) -> Result<String, Error> {
        let id = self.phase_id(phase)?;
        let form = self
            .session
            .phase_form_with(draft.clone(), Some(id))
            .map_err(|_| Error::NoPhase)?;
        let edited = self
            .session
            .edit_phase(id, &form)
            .map_err(|error| match error {
                app_error::EditPhaseError::NoPhase(_) => Error::NoPhase,
                app_error::EditPhaseError::Invalid(issues) => Error::InvalidPhase(issues),
                error => Error::EditPhase(error),
            })?;
        Ok(if edited {
            format!("phase changed: {}", summary(&self.phase(id)?.config()))
        } else {
            "nothing changed".to_owned()
        })
    }

    /// The phase `id`, whether started or not.
    fn phase(&self, id: PhaseId) -> Result<&Phase, Error> {
        self.competition().phase(&id).ok_or(Error::NoPhase)
    }

    /// The phase of the number `number` as [`Self::phase_id`] finds it, of a started competition.
    fn played_phase(&self, number: Option<NonZeroUsize>) -> Result<PhaseId, Error> {
        if !self.competition().is_started() {
            return Err(Error::NotStarted);
        }
        self.phase_id(number)
    }

    /// The phase of the number `number`, from 1; by default the only running phase, or else the
    /// last started one, or else the first one.
    ///
    /// # Errors
    /// Returns an error if there is no phase, none of that number, or several are running.
    fn phase_id(&self, number: Option<NonZeroUsize>) -> Result<PhaseId, Error> {
        let phases = self.competition().phases();
        if let Some(number) = number {
            return phases
                .get_index(number.get() - 1)
                .map(|(id, _)| *id)
                .ok_or(Error::UnknownPhase(number));
        }
        let running: Vec<_> = phases
            .values()
            .filter(|phase| phase.is_started() && !phase.is_finished())
            .collect();
        match running[..] {
            [phase] => Ok(phase.id()),
            [] => phases
                .values()
                .rev()
                .find(|phase| phase.is_started())
                .or_else(|| phases.values().next())
                .map(Phase::id)
                .ok_or(Error::NoPhase),
            _ => Err(Error::SeveralRunning),
        }
    }

    /// Adds the phase played in the format named `format`, with its fields answered by `answers`,
    /// each written as `FIELD=VALUE`, and every other part answered as offered, see
    /// [`AcceptDefaults`], as `configuring` says.
    fn add_phase_in(
        &mut self,
        format: &str,
        answers: &[String],
        configuring: Configuring,
    ) -> Result<String, Error> {
        let entry = AnyAxis::of::<dyn PhaseFormat>()
            .entries()
            .find(|entry| {
                // the latest versions only, so the id without the version names one of them
                [entry.id(), entry.unversioned_id()].contains(&format)
                    || format_name(entry).eq_ignore_ascii_case(format)
            })
            .ok_or_else(|| Error::UnknownFormat(format.to_owned()))?;
        let schema = entry.schema();
        let mut config = PluginConfig::new(entry.id());
        let phase_schema = PhasePlugins::schema();
        // the answers to the phase's own fields, e.g. `divisions=3` or `draw=blocks`
        let mut own = Vec::new();
        for answer in answers {
            let (field, value) = answer
                .split_once('=')
                .ok_or_else(|| Error::NotAnAnswer(answer.clone()))?;
            let unknown = || Error::UnknownField {
                format: entry.label(),
                field: field.to_owned(),
            };
            let Some(kind) = schema.field_named(field).map(Field::kind) else {
                let kind = phase_schema
                    .field_named(field)
                    .filter(|field| field.name() != PhasePlugins::FORMAT)
                    .ok_or_else(unknown)?
                    .kind();
                let invalid = || Error::InvalidAnswer {
                    field: field.to_owned(),
                    value: value.to_owned(),
                };
                let answer = match kind {
                    FieldKind::Plugin(axis) => axis
                        .entries()
                        .find(|entry| {
                            entry.id() == value || format_name(entry).eq_ignore_ascii_case(value)
                        })
                        .map(|entry| Value::from(PluginConfig::new(entry.id())))
                        .ok_or_else(invalid)?,
                    kind => questionnaire::parse_answer(kind, value).ok_or_else(invalid)?,
                };
                own.push((field, answer));
                continue;
            };
            let value =
                questionnaire::parse_answer(kind, value).ok_or_else(|| Error::InvalidAnswer {
                    field: field.to_owned(),
                    value: value.to_owned(),
                })?;
            config = config.with(field, value);
        }
        let mut draft = match &configuring {
            Configuring::Added { from, .. } => self.new_phase_draft(from)?,
            Configuring::Edited { phase } => self.phase_draft_to_edit(*phase)?,
        };
        draft.set(&ConfigPath::ROOT.field(PhasePlugins::FORMAT), config)?;
        for (field, answer) in own {
            draft.set(&ConfigPath::ROOT.field(field), answer)?;
        }
        questionnaire::fill_phase(&mut draft, &mut AcceptDefaults)?;
        self.apply_phase(&configuring, &draft)
    }

    /// Adds the phases of the template named `template`.
    fn add_template(&mut self, template: &str) -> Result<String, Error> {
        let entry = AnyAxis::of::<dyn Template>()
            .entries()
            .find(|entry| {
                entry.id() == template || format_name(entry).eq_ignore_ascii_case(template)
            })
            .ok_or_else(|| Error::UnknownTemplate(template.to_owned()))?;
        let english = Translator::new(Language::English, &[]);
        let ids = self
            .session
            .add_template(entry.id(), &english)
            .map_err(Error::AddTemplate)?;
        let mut output = format!("{} phases added:", ids.len());
        for (number, id) in ids.iter().enumerate() {
            let phase = self.phase(*id)?;
            let name = phase.name().unwrap_or_default();
            let summary = summary(&phase.config());
            write!(output, "\n{}. {name}: {summary}", number + 1).expect("writing to a string");
        }
        Ok(output)
    }

    fn start(&mut self) -> Result<String, Error> {
        self.session.start()?;
        let scheduled: usize = self
            .competition()
            .phases()
            .values()
            .flat_map(|phase| phase.divisions())
            .map(|division| division.data().matches().len())
            .sum();
        let hints: String = self
            .competition()
            .phases()
            .keys()
            .filter_map(|phase| self.to_pair_hint(*phase))
            .collect();
        Ok(format!(
            "competition started, {scheduled} match(es) scheduled{hints}"
        ))
    }

    /// A line saying which round of the phase `phase` can be paired now, if one can.
    fn to_pair_hint(&self, phase: PhaseId) -> Option<String> {
        let to_pair = self.session.rounds_to_pair(phase);
        let round = to_pair.first()?.round;
        let number = self.phase_number(phase);
        Some(format!(
            "\nround {round} of phase {number} can be paired now: `pair --phase {number}`"
        ))
    }

    /// The number of the phase `phase`, from 1.
    fn phase_number(&self, phase: PhaseId) -> usize {
        self.competition()
            .phases()
            .get_index_of(&phase)
            .map_or(0, |index| index + 1)
    }

    /// Unpairs the latest round of the division `division` of the phase `phase`, or of every
    /// division of it whose latest round paired has no result yet.
    fn unpair(&mut self, phase: PhaseId, division: Option<usize>) -> Result<String, Error> {
        let several = self.phase(phase)?.divisions().len() > 1;
        let divisions: Vec<_> = match division {
            // refused with why, if it cannot be unpaired
            Some(division) => vec![DivisionRef { phase, division }],
            None if !several => vec![DivisionRef::first(phase)],
            None => self
                .session
                .rounds_to_unpair(phase)
                .into_iter()
                .map(|to_unpair| to_unpair.division)
                .collect(),
        };
        if divisions.is_empty() {
            return Err(app_error::UnpairError::NothingToUnpair.into());
        }
        let mut lines = Vec::new();
        for division in divisions {
            let unpaired = self.session.unpair_round(division)?;
            let of = if several {
                format!(" of division {}", division_letter(division.division))
            } else {
                String::new()
            };
            lines.push(format!(
                "round {}{of} is unpaired, to pair again with `pair`",
                unpaired.round
            ));
        }
        Ok(lines.join("\n"))
    }

    /// Swaps the teams of the entrants named `first` and `second` in the round `round` of the phase
    /// `phase`, or else in the first round in which both have an open match or a bye the format
    /// left.
    fn swap(
        &mut self,
        phase: PhaseId,
        first: &str,
        second: &str,
        round: Option<NonZeroU32>,
    ) -> Result<String, Error> {
        let team = |name: &str| -> Result<Vec<EntrantId>, Error> {
            let entrant = self
                .entrant_named(name)
                .ok_or_else(|| Error::UnknownEntrant(name.to_owned()))?
                .id();
            self.session
                .phase_teams(phase)
                .into_iter()
                .find(|team| team.iter().any(|row| row.id == entrant))
                .map(|team| team.into_iter().map(|row| row.id).collect())
                .ok_or_else(|| Error::NotInPhase(name.to_owned()))
        };
        let (a, b) = (team(first)?, team(second)?);
        let divisions = self.phase(phase)?.divisions();
        let several = divisions.len() > 1;
        let last = divisions
            .iter()
            .flat_map(|division| {
                let data = division.data();
                data.matches()
                    .values()
                    .map(Match::round)
                    .chain(data.byes().values().map(|bye| bye.round()))
            })
            .max();
        let rounds: Vec<_> = match round {
            Some(round) => vec![round],
            None => (1..=last.map_or(0, NonZeroU32::get))
                .filter_map(NonZeroU32::new)
                .collect(),
        };
        let found = rounds.into_iter().find_map(|round| {
            (0..divisions.len()).find_map(|division| {
                let of = view::RoundOf {
                    division: DivisionRef { phase, division },
                    round,
                };
                let mut pairing = self.session.round_pairing(of)?;
                pairing.swap(&a, &b).then_some((of, pairing))
            })
        });
        let Some((of, pairing)) = found else {
            return Err(match round {
                Some(round) => Error::NothingToSwapIn(first.to_owned(), second.to_owned(), round),
                None => Error::NothingToSwap(first.to_owned(), second.to_owned()),
            });
        };
        self.session.change_round(of, &pairing)?;
        let in_division = if several {
            format!(" of division {}", division_letter(of.division.division))
        } else {
            String::new()
        };
        Ok(format!(
            "{first} and {second} are swapped in round {}{in_division}",
            of.round
        ))
    }

    /// Pairs the next round of the division `division` of the phase `phase`, or of every division
    /// of it with a round to pair.
    fn pair(&mut self, phase: PhaseId, division: Option<usize>) -> Result<String, Error> {
        let to_pair: Vec<_> = self
            .session
            .rounds_to_pair(phase)
            .into_iter()
            .filter(|to_pair| division.is_none_or(|division| to_pair.division.division == division))
            .collect();
        if to_pair.is_empty() {
            return Err(Error::NothingToPair);
        }
        let several = self.phase(phase)?.divisions().len() > 1;
        let mut lines = Vec::new();
        for to_pair in to_pair {
            let paired = self.session.pair_round(to_pair.division)?;
            let of = if several {
                format!(" of division {}", division_letter(paired.division.division))
            } else {
                String::new()
            };
            let absent = to_pair.absent.iter().map(|team| (team, "absent"));
            let withdrawn = to_pair.withdrawn.iter().map(|team| (team, "withdrawn"));
            let left_out: Vec<_> = absent
                .chain(withdrawn)
                .map(|(team, why)| {
                    let names: Vec<_> = team
                        .iter()
                        .map(|entrant| entrant.name.clone().unwrap_or_default())
                        .collect();
                    format!("{} ({why})", names.join(" & "))
                })
                .collect();
            let left_out = if left_out.is_empty() {
                String::new()
            } else {
                format!(", without {}", left_out.join(", "))
            };
            lines.push(if paired.matches == 0 {
                format!(
                    "round {}{of}: no pairing fits, so the phase ends here",
                    paired.round
                )
            } else {
                format!(
                    "round {}{of} paired, {} match(es) scheduled{left_out}",
                    paired.round, paired.matches
                )
            });
        }
        Ok(lines.join("\n"))
    }

    /// Starts the phase of the number `phase`.
    fn start_phase(&mut self, phase: NonZeroUsize) -> Result<String, Error> {
        let id = self.phase_id(Some(phase))?;
        let warning = match self.session.start_phase_refusal(id) {
            Some(tie @ app_error::StartPhaseError::CutThroughTie(_)) => {
                format!("\nnote: {tie}")
            }
            _ => String::new(),
        };
        self.session.start_phase(id)?;
        Ok(format!(
            "phase {phase} started, {} match(es) scheduled{warning}",
            self.divisions(id, None)?
                .iter()
                .map(|(_, division)| division.data().matches().len())
                .sum::<usize>()
        ))
    }

    /// The phases, with where they take entrants from and how far they are.
    fn phases(&self) -> String {
        let phases = self.session.phases();
        if phases.is_empty() {
            return "there are no phases yet".to_owned();
        }
        let english = Translator::new(Language::English, &[]);
        let number_of = |id: PhaseId| {
            phases
                .iter()
                .position(|phase| phase.id == id)
                .map_or_else(|| "?".to_owned(), |index| (index + 1).to_string())
        };
        let rows: Vec<_> = phases
            .iter()
            .map(|phase| {
                let from = phase
                    .sources
                    .iter()
                    .map(|source| {
                        let of = source
                            .phase
                            .map_or_else(|| "registration".to_owned(), number_of);
                        let to = source.to.map(|to| to.to_string()).unwrap_or_default();
                        format!("{of}:{}-{to}", source.from)
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let state = match &phase.state {
                    view::PhaseState::NotStarted { waiting_for } if waiting_for.is_empty() => {
                        "not started".to_owned()
                    }
                    view::PhaseState::NotStarted { waiting_for } => format!(
                        "waiting for {}",
                        waiting_for
                            .iter()
                            .map(|source| number_of(source.phase))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    view::PhaseState::Running => "running".to_owned(),
                    view::PhaseState::Finished { .. } => "finished".to_owned(),
                };
                vec![
                    phase.name.number.to_string(),
                    plain(&english.phase_name(&phase.name)),
                    from,
                    state,
                ]
            })
            .collect();
        table(&["#", "name", "from", "state"], &rows)
    }

    /// The divisions of the phase `phase` with their indices, once started: every one, or the
    /// one of index `only`.
    fn divisions(
        &self,
        phase: PhaseId,
        only: Option<usize>,
    ) -> Result<Vec<(usize, &Division)>, Error> {
        if !self.competition().is_started() {
            return Err(Error::NotStarted);
        }
        let divisions = self.phase(phase)?.divisions();
        if divisions.is_empty() {
            return Err(Error::PhaseNotStarted);
        }
        match only {
            None => Ok(divisions.iter().enumerate().collect()),
            Some(index) => divisions
                .get(index)
                .map(|division| vec![(index, division)])
                .ok_or(Error::UnknownDivision(division_letter(index))),
        }
    }

    /// Lists the matches of the phase `phase`, of all its divisions or of the one of index
    /// `division`, numbered the way [`Self::report`] addresses them and independently of the
    /// filters applied, followed by the byes unless only open matches are asked for. A phase of
    /// several divisions gets a column for the division of each.
    fn matches(
        &self,
        phase: PhaseId,
        division: Option<usize>,
        only_open: bool,
        only_round: Option<NonZeroU32>,
    ) -> Result<String, Error> {
        let several = self.phase(phase)?.divisions().len() > 1;
        let divisions = self.divisions(phase, division)?;
        let stage_of = |division: &Division, entity: &TypeMap| {
            division
                .format()
                .stage(entity)
                .map(|stage| stage.to_string())
        };
        let all_matches = || {
            divisions.iter().flat_map(|&(index, division)| {
                division
                    .data()
                    .matches()
                    .values()
                    .map(move |r#match| (index, division, r#match))
            })
        };
        let all_byes = || {
            divisions.iter().flat_map(|&(index, division)| {
                division
                    .data()
                    .byes()
                    .values()
                    .map(move |bye| (index, division, bye))
            })
        };
        // only a format that names its stages gets a column for them
        let has_stages = all_matches()
            .any(|(_, division, r#match)| stage_of(division, r#match.annotations()).is_some());
        let mut listed: Vec<_> = all_matches()
            .filter(|(.., r#match)| !(only_open && r#match.is_finished()))
            .filter(|(.., r#match)| only_round.is_none_or(|round| r#match.round() == round))
            .collect();
        // by number, which a bracket gives its matches before it schedules them
        listed.sort_by_key(|(.., r#match)| r#match.number());
        let rows: Vec<_> = listed
            .into_iter()
            .map(|(index, division, r#match)| {
                let data = division.data();
                [r#match.number().to_string(), r#match.round().to_string()]
                    .into_iter()
                    .chain(several.then(|| division_letter(index)))
                    .chain(
                        has_stages
                            .then(|| stage_of(division, r#match.annotations()).unwrap_or_default()),
                    )
                    .chain([
                        self.team_name(data, r#match.team_a()),
                        "vs".to_owned(),
                        self.team_name(data, r#match.team_b()),
                        self.result_text(phase, r#match),
                    ])
                    .collect()
            })
            .collect();
        // a bye is named by its stage only if its round has several, e.g. one of the loser
        // bracket in a round of the winner bracket
        let mut stages_of_round: HashMap<NonZeroU32, HashSet<Option<String>>> = HashMap::new();
        let all_stages = all_matches()
            .map(|(_, division, r#match)| {
                (r#match.round(), stage_of(division, r#match.annotations()))
            })
            .chain(
                all_byes()
                    .map(|(_, division, bye)| (bye.round(), stage_of(division, bye.annotations()))),
            );
        for (round, stage) in all_stages {
            stages_of_round.entry(round).or_default().insert(stage);
        }
        // a bye is never open: it has nothing to report
        let byes: Vec<_> = all_byes()
            .filter(|_| !only_open)
            .filter(|(.., bye)| only_round.is_none_or(|round| bye.round() == round))
            .map(|(index, division, bye)| {
                let stage = (stages_of_round[&bye.round()].len() > 1)
                    .then(|| stage_of(division, bye.annotations()))
                    .flatten();
                (index, division, bye, stage)
            })
            .collect();
        let byes_have_stages = byes.iter().any(|(.., stage)| stage.is_some());
        let bye_rows: Vec<_> = byes
            .into_iter()
            .map(|(index, division, bye, stage)| {
                [bye.round().to_string()]
                    .into_iter()
                    .chain(several.then(|| division_letter(index)))
                    .chain(byes_have_stages.then(|| stage.unwrap_or_default()))
                    .chain([self.team_name(division.data(), &[bye.ranking()])])
                    .collect()
            })
            .collect();
        let bye_header = ["round"]
            .into_iter()
            .chain(several.then_some("division"))
            .chain(byes_have_stages.then_some("stage"))
            .chain(["bye"])
            .collect::<Vec<_>>();
        if rows.is_empty() && bye_rows.is_empty() {
            let open = if only_open { " open" } else { "" };
            return Ok(match only_round {
                Some(round) => format!("there are no{open} matches in round {round}"),
                None => format!("there are no{open} matches"),
            });
        }
        // naming the two sides `A` and `B` is what `report <number> a|b` reports a win for
        let header = ["#", "round"]
            .into_iter()
            .chain(several.then_some("division"))
            .chain(has_stages.then_some("stage"))
            .chain(["A", "vs", "B", "result"])
            .collect::<Vec<_>>();
        let tables = [
            (!rows.is_empty()).then(|| table(&header, &rows)),
            (!bye_rows.is_empty()).then(|| table(&bye_header, &bye_rows)),
        ];
        Ok(tables
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n\n"))
    }

    /// The match of the phase `phase` numbered `number` (see [`Match::number`]), as
    /// [`Self::matches`] lists it.
    ///
    /// # Errors
    /// Returns an error if the phase has not started or has no such match.
    fn match_numbered(&self, phase: PhaseId, number: NonZeroUsize) -> Result<MatchId, Error> {
        let divisions = self.divisions(phase, None)?;
        let match_id = divisions
            .iter()
            .flat_map(|(_, division)| division.data().matches().values())
            .find(|r#match| usize::try_from(r#match.number().get()) == Ok(number.get()))
            .map(Match::id)
            .ok_or(Error::UnknownMatch(number))?;
        Ok(match_id)
    }

    /// Reports `entry` for the match `number`: its scores, the match's own or else those of its
    /// parts in order, then its result, if not the one they give.
    fn report(
        &mut self,
        phase: PhaseId,
        number: NonZeroUsize,
        entry: Vec<Reported>,
    ) -> Result<String, Error> {
        let match_id = self.match_numbered(phase, number)?;
        let (scores, result) = match entry.split_last() {
            Some((Reported::Result(result), scores)) => (scores, Some(*result)),
            _ => (&entry[..], None),
        };
        let scores = scores
            .iter()
            .map(|reported| match reported {
                Reported::Score(score) => Ok(Sides::new(Some(score.a), Some(score.b))),
                Reported::Result(_) => Err(Error::ResultBeforeScores),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let result = result.map(|result| match result {
            ReportedResult::A => MatchResult::AWins,
            ReportedResult::B => MatchResult::BWins,
            ReportedResult::Draw => MatchResult::Draw,
        });
        let reported = if scores.is_empty() {
            let result = result.expect("an entry is a result or scores");
            self.session.report(phase, match_id, result)?
        } else {
            let mut form = self.session.result_form(phase, match_id)?;
            if form.enter_scores(&scores).is_err() {
                return Err(Error::ScoresNotTaken(number));
            }
            form.choose(&[], result);
            self.session.report_form(&form)?
        };

        let (_, division) = self
            .phase(phase)?
            .division_of(&match_id)
            .expect("the match reported is of the phase");
        let mut output = format!(
            "#{number}: {}",
            self.result_text(phase, &division.data().matches()[&match_id])
        );
        let new_matches = reported.new_matches;
        if new_matches > 0 {
            write!(output, "\n{new_matches} new match(es) scheduled").unwrap();
        } else if let Some(hint) = self.to_pair_hint(phase) {
            output.push_str(&hint);
        } else if reported.winners.is_some() {
            output.push_str("\nall matches are finished");
        } else if reported.finished_phase {
            output.push_str("\nevery match of the phase is finished");
        }
        Ok(output)
    }

    /// Undoes the result reported for the match `number`, which may be any reported match rather
    /// than only the one reported last. Every other change stays in effect.
    fn undo_report(&mut self, phase: PhaseId, number: NonZeroUsize) -> Result<String, Error> {
        let match_id = self.match_numbered(phase, number)?;
        let reopened = self
            .session
            .undo_report(phase, match_id)
            .map_err(|error| match error {
                app_error::UndoReportError::NotStarted => Error::NotStarted,
                app_error::UndoReportError::UnknownMatch => Error::UnknownMatch(number),
                app_error::UndoReportError::NotReported => Error::NotReported(number),
                app_error::UndoReportError::DependedOn
                | app_error::UndoReportError::DependedOnBy(_) => Error::ReportDependedOn(number),
                error @ (app_error::UndoReportError::PhaseStarted(_)
                | app_error::UndoReportError::MatchesStarted(_)
                | app_error::UndoReportError::PairedAfter(_)) => Error::UndoReport(error),
            })?;

        let (_, division) = self
            .phase(phase)?
            .division_of(&match_id)
            .expect("the match reopened is of the phase");
        let division = division.data();
        let r#match = &division.matches()[&match_id];
        let mut output = format!(
            "#{number} is open again: {} vs {}",
            self.team_name(division, r#match.team_a()),
            self.team_name(division, r#match.team_b())
        );
        // a match that was only scheduled because of the undone result is gone with it
        let unscheduled = reopened.unscheduled;
        if unscheduled > 0 {
            write!(output, "\n{unscheduled} match(es) no longer scheduled").unwrap();
        }
        Ok(output)
    }

    /// Every entrant's place in the competition, as things stand.
    fn competition_ranking(&self) -> String {
        let ranking = self.session.ranking();
        if ranking.rows.is_empty() {
            return "nobody is placed yet".to_owned();
        }
        let english = Translator::new(Language::English, &[]);
        let rows: Vec<_> = ranking
            .rows
            .iter()
            .map(|row| {
                vec![
                    row.place.to_string(),
                    row.entrants
                        .iter()
                        .map(|entrant| entrant.name.as_deref().unwrap_or("<unnamed>"))
                        .collect::<Vec<_>>()
                        .join(" & "),
                    self.session
                        .name_of_phase(row.phase)
                        .map(|name| plain(&english.phase_name(&name)))
                        .unwrap_or_default(),
                ]
            })
            .collect();
        let note = if ranking.is_final {
            ""
        } else {
            "\nas things stand: not every phase is finished"
        };
        format!("{}{note}", table(&["#", "name", "phase"], &rows))
    }

    /// The standings of the division of index `division` of the phase `phase`, or else its
    /// overall standings, with a column for the division of each row if it has several.
    fn ranking(&self, phase: PhaseId, division: Option<usize>) -> Result<String, Error> {
        let divisions = self.divisions(phase, division)?;
        let several = division.is_none() && divisions.len() > 1;
        let of = self.phase(phase)?;
        let columns = of.shown(Table::Division);
        let headers: Vec<String> = columns.iter().map(ShownColumn::header).collect();
        let overall = of.standings();
        let standings;
        let rows: Vec<(usize, Standing, NonZeroU32)> = match division {
            Some(index) => {
                standings = divisions[0].1.standings();
                standings
                    .iter()
                    .map(|&standing| (index, standing, standing.rank()))
                    .collect()
            }
            None => overall
                .iter()
                .map(|row| (row.division(), row.in_division(), row.rank()))
                .collect(),
        };
        let header: Vec<_> = ["#"]
            .into_iter()
            .chain(several.then_some("division"))
            .chain(["name"])
            .chain(headers.iter().map(String::as_str))
            .collect();
        let rows: Vec<_> = rows
            .into_iter()
            .map(|(index, standing, rank)| {
                let ranking = standing.ranking();
                let data = of.divisions()[index].data();
                [rank.to_string()]
                    .into_iter()
                    .chain(several.then(|| division_letter(index)))
                    .chain([self.team_name(data, &[ranking.id()])])
                    // a column of a metric its calculator does not calculate is left empty
                    .chain(columns.iter().map(|column| {
                        column
                            .cell(ranking, data)
                            .map(|cell| cell.to_string())
                            .unwrap_or_default()
                    }))
                    .collect()
            })
            .collect();
        Ok(table(&header, &rows))
    }

    /// Undoes the latest change of this session that is still in effect, which may be an
    /// `undo-report`, bringing the result back.
    fn undo(&mut self) -> Result<String, Error> {
        self.session.undo().map_err(|error| match error {
            UndoError::NothingToUndo => Error::NothingToUndo,
            UndoError::ChangedElsewhere => Error::UndoChangedElsewhere,
        })?;
        Ok("undone".to_owned())
    }

    /// Redoes the change this session undid last, as long as it made no other change since.
    fn redo(&mut self) -> Result<String, Error> {
        self.session.redo().map_err(|error| match error {
            RedoError::NothingToRedo => Error::NothingToRedo,
            RedoError::ChangedElsewhere => Error::RedoChangedElsewhere,
        })?;
        Ok("redone".to_owned())
    }

    fn save(&mut self, name: Option<String>) -> Result<String, Error> {
        let name = name.or_else(|| self.name.clone()).ok_or(Error::NoName)?;
        let mut saved = self.session.file();
        saved.name = None;
        let json = serde_json::to_vec_pretty(&saved).map_err(Error::Serialize)?;
        if let Err(source) = self.storage.write(&name, &json) {
            return Err(Error::Write { name, source });
        }
        let output = format!("saved to {name}");
        self.name = Some(name);
        self.saved_changes = self.session.changes();
        Ok(output)
    }

    fn team_name(&self, division: &DivisionData, rankings: &[RankingId]) -> String {
        rankings
            .iter()
            .flat_map(|id| division.rankings()[id].entrants())
            .map(|id| self.name_of(id))
            .collect::<Vec<_>>()
            .join(" & ")
    }

    /// What `r#match`, a match of the phase `phase`, ended in, as a line says it.
    fn result_text(&self, phase: PhaseId, r#match: &Match) -> String {
        let (_, division) = self
            .phase(phase)
            .ok()
            .and_then(|phase| phase.division_of(&r#match.id()))
            .expect("a match has a division");
        let data = division.data();
        let a = self.team_name(data, r#match.team_a());
        let b = self.team_name(data, r#match.team_b());
        let text = match r#match.result() {
            Some(MatchResult::AWins) => format!("{a} beat {b}"),
            Some(MatchResult::BWins) => format!("{b} beat {a}"),
            Some(MatchResult::Draw) => "draw".to_owned(),
            Some(MatchResult::DoubleForfeit) => "both forfeited".to_owned(),
            None => "open".to_owned(),
        };
        let text = if r#match.decision().is_some_and(|decision| {
            decision.is_forfeit() && decision.result() != MatchResult::DoubleForfeit
        }) {
            format!("{text} by forfeit")
        } else {
            text
        };
        let root = division
            .match_format()
            .template(division.data(), r#match)
            .root;
        let scores = view::scores(&root, r#match);
        let parts_won = view::parts_won(&root, r#match);
        if scores.is_empty() && parts_won.is_none() {
            text
        } else {
            // in the order of the sides, as `matches` lists them
            let scores = Translator::new(Language::English, &[]).match_scores(parts_won, &scores);
            format!("{text}: {scores}")
        }
    }
}

/// `text` without the marks isolating the variables of a translated text, which a terminal shows.
fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

/// The name `add-phase` takes the format of `entry` by: its label with hyphens for spaces, e.g.
/// `round-robin`.
fn format_name(entry: &PluginEntry) -> String {
    entry.label().replace(' ', "-").to_lowercase()
}

/// The templates, each by its name and what it does.
fn templates() -> String {
    AnyAxis::of::<dyn Template>()
        .entries()
        .map(|entry| match entry.description() {
            Some(description) => format!("{} — {description}", format_name(entry)),
            None => format_name(entry),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The names of all formats, see [`format_name`].
fn format_names() -> Vec<String> {
    AnyAxis::of::<dyn PhaseFormat>()
        .entries()
        .map(format_name)
        .collect()
}

/// Why a file is not loaded, as [`Error::Load`] says it: where reading it stopped, or which formats
/// this version reads.
fn not_loaded(error: &ImportError) -> String {
    match error {
        ImportError::NoCompetition(error) | ImportError::Damaged(error) => error.to_string(),
        ImportError::Newer(format) => format!(
            "the file is of format {format}, this version reads formats {} to {}",
            Format::FIRST,
            Format::CURRENT
        ),
    }
}

/// Names the format and the ranking `answers`, the answers of a phase draft, configure in
/// one line, the way a phase that was just added is reported, e.g. "round robin, ranked by more
/// points, then more Sonneborn-Berger".
fn summary(answers: &Config) -> String {
    let format = answers
        .get(PhasePlugins::FORMAT)
        .and_then(|format| questionnaire::describe(AnyAxis::of::<dyn PhaseFormat>(), format))
        .expect("a phase has a format");
    let ranked_by: Vec<_> = answers
        .get(PhasePlugins::RANKING)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|ranker| questionnaire::describe(AnyAxis::of::<dyn SliceRanker>(), ranker))
        .collect();
    if ranked_by.is_empty() {
        return format!("{format}, not ranked by anything");
    }
    format!("{format}, ranked by {}", ranked_by.join(", then "))
}

/// Lays `header` and `rows` out as left-aligned columns, with the header underlined.
fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<_> = header.iter().map(|cell| cell.chars().count()).collect();
    for row in rows {
        widths.resize(widths.len().max(row.len()), 0);
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let underline: Vec<_> = widths.iter().map(|width| "-".repeat(*width)).collect();
    let body = rows
        .iter()
        .map(|row| row.iter().map(String::as_str).collect());
    [
        header.to_vec(),
        underline.iter().map(String::as_str).collect(),
    ]
    .into_iter()
    .chain(body)
    .map(|row: Vec<&str>| {
        let mut line = String::new();
        for (cell, width) in row.iter().zip(&widths) {
            write!(line, "{cell:width$}  ").unwrap();
        }
        line.trim_end().to_owned()
    })
    .collect::<Vec<_>>()
    .join("\n")
}

#[cfg(test)]
mod tests {
    use plugin_factory::{PluginType, draft::Problem};
    use tournament_app::error::{AddEntrantError, EditPhaseError, ReportError, StartError};
    use tournament_engine::{
        AbsenceKind,
        plugins::{
            match_format::{BestOf, WinnerOnly},
            metrics_calculator::{
                FewerMatchesPlayed, MorePoints, MoreSonnebornBerger, MoreWins, PointsCalculator,
                SonnebornBergerCalculator, WinsDrawsLossesCalculator,
            },
            phase_format::{MonsterDyp, RoundRobin, SingleElimination},
        },
    };
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::storage::MemoryStorage;

    /// The header and its underline, which every table shown by a command starts with.
    const HEADER_LINES: usize = 2;

    /// A draft of a phase of the competition of `session` played in `format`, ranked by `ranking`
    /// and calculating the metrics of `metrics`.
    fn draft(
        session: &Session,
        format: PluginConfig,
        ranking: Vec<PluginConfig>,
        metrics: Vec<PluginConfig>,
    ) -> Draft<PhasePlugins> {
        session
            .competition()
            .phase_draft(&[Source::registration()])
            .with("format", format)
            .and_then(|draft| draft.with("ranking", ranking))
            .and_then(|draft| draft.with("metrics", metrics))
            .and_then(|draft| draft.with_defaults())
            .and_then(|draft| draft.with("match_format", plugin::<WinnerOnly>()))
            .unwrap()
    }

    /// The plugin `P` with nothing answered.
    fn plugin<P: PluginType>() -> PluginConfig {
        PluginConfig::of::<P>()
    }

    /// The scoring system of chess: a win is worth a point, a draw half of one, a bye nothing.
    fn chess_points() -> PluginConfig {
        plugin::<PointsCalculator>()
            .with("points_for_win", 1.0)
            .with("points_for_draw", 0.5)
            .with("points_for_bye", 0.0)
    }

    #[track_caller]
    fn execute(session: &mut Session, line: &str) -> Result<Outcome, Error> {
        let command = Command::parse_line(line)
            .expect("line must parse")
            .expect("line must hold a command");
        session.execute(command)
    }

    /// Executes `line`, which has to succeed, and returns what it shows.
    #[track_caller]
    fn output(session: &mut Session, line: &str) -> String {
        match execute(session, line) {
            Ok(Outcome::Continue(output)) => output,
            other => panic!("{line:?} must succeed and continue, got {other:?}"),
        }
    }

    fn names(session: &Session) -> Vec<&str> {
        session
            .competition()
            .entrants()
            .keys()
            .map(|id| session.name_of(id))
            .collect()
    }

    /// A session with a started competition between Alice, Bob, Carol and Dave in a phase of
    /// `preset`.
    fn started(preset: &str) -> Session {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, &format!("add-phase {preset}"));
        output(&mut session, "start");
        session
    }

    #[test]
    fn a_template_adds_its_phases_which_one_undo_takes_back() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave Eve Frank");
        assert!(output(&mut session, "templates").contains("groups-and-knockout — "));

        let added = output(&mut session, "add-template groups-and-knockout");

        assert!(added.starts_with("2 phases added:\n1. Group phase: round robin"));
        assert!(added.contains("\n2. Knockout: single elimination"));
        assert!(output(&mut session, "phases").contains("1:1-4"));
        output(&mut session, "undo");
        assert_eq!(output(&mut session, "phases"), "there are no phases yet");
    }

    #[test]
    fn a_template_is_refused_unknown_or_once_there_are_phases() {
        let mut session = Session::new(MemoryStorage::default());

        assert!(matches!(
            execute(&mut session, "add-template nothing"),
            Err(Error::UnknownTemplate(_))
        ));
        output(&mut session, "add-template round-robin");
        assert!(matches!(
            execute(&mut session, "add-template round-robin"),
            Err(Error::AddTemplate(app_error::AddTemplateError::HasPhases))
        ));
    }

    #[test]
    fn entrants_are_listed_by_name() {
        let mut session = Session::new(MemoryStorage::default());

        output(&mut session, "add Alice 'Bob B.'");

        assert_eq!(output(&mut session, "entrants"), "Alice\nBob B.");
    }

    #[test]
    fn rated_entrants_are_listed_with_rating_and_seed() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob --rating 1500");
        output(&mut session, "add Carol");

        assert_eq!(output(&mut session, "rate Bob 1600"), "Bob rated 1600");
        assert_eq!(
            output(&mut session, "entrants"),
            "Alice (rating 1500, seed 2)\nBob (rating 1600, seed 1)\nCarol"
        );
        assert_eq!(output(&mut session, "rate Bob"), "Bob is not rated");
        assert!(matches!(
            execute(&mut session, "rate Dave 1500"),
            Err(Error::UnknownEntrant(_))
        ));
    }

    #[test]
    fn the_start_seeds_by_rating_and_closes_the_ratings() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "rate Dave 2000");
        output(&mut session, "add-phase round-robin");

        output(&mut session, "start");

        let registration = session.competition().registration();
        assert_eq!(session.name_of(&registration[0]), "Dave");
        assert!(matches!(
            execute(&mut session, "rate Alice 1500"),
            Err(Error::Rate(_))
        ));
        assert!(matches!(
            execute(&mut session, "add Eve --rating 1500"),
            Err(Error::AddEntrant(AddEntrantError::Started))
        ));
    }

    #[test]
    fn spaces_in_a_quoted_name_are_tidied_when_adding_and_removing() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add ' Alice ' Bob");

        output(&mut session, "remove ' Alice '");
        assert_eq!(names(&session), ["Bob"]);
        output(&mut session, "undo");
        assert_eq!(names(&session), ["Alice", "Bob"]);
    }

    #[test]
    fn a_duplicate_name_adds_none_of_the_entrants() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice");

        let result = execute(&mut session, "add Bob Alice");

        assert!(
            matches!(result, Err(Error::AddEntrant(AddEntrantError::DuplicateName(name))) if name == "Alice")
        );
        assert_eq!(names(&session), ["Alice"]);
    }

    #[test]
    fn a_name_cannot_be_given_twice_in_one_command() {
        let mut session = Session::new(MemoryStorage::default());

        let result = execute(&mut session, "add Bob Bob");

        assert!(matches!(
            result,
            Err(Error::AddEntrant(AddEntrantError::DuplicateName(_)))
        ));
        assert!(names(&session).is_empty());
    }

    #[test]
    fn an_entrant_is_removed_by_name() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob");

        output(&mut session, "remove Alice");

        assert_eq!(names(&session), ["Bob"]);
        assert!(matches!(
            execute(&mut session, "remove Alice"),
            Err(Error::UnknownEntrant(_))
        ));
    }

    #[test]
    fn a_further_phase_takes_every_place_of_the_phase_before() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add-phase round-robin");

        output(&mut session, "add-phase single-elimination --name Final");

        let phases = output(&mut session, "phases");
        let rows: Vec<Vec<_>> = phases
            .lines()
            .skip(HEADER_LINES)
            .map(|row| {
                row.split("  ")
                    .filter(|cell| !cell.is_empty())
                    .map(str::trim)
                    .collect()
            })
            .collect();
        assert_eq!(
            rows,
            [
                ["1", "1 · Round robin", "registration:1-", "not started"],
                ["2", "Final", "1:1-", "waiting for 1"],
            ]
        );
    }

    #[test]
    fn a_phase_taking_places_another_takes_is_refused() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add-phase round-robin");

        let result = execute(
            &mut session,
            "add-phase single-elimination --from registration:1-4",
        );

        let Err(Error::AddPhase(error)) = &result else {
            panic!("got {result:?}");
        };
        assert!(
            error.to_string().contains("takes some of these places"),
            "{error}"
        );
    }

    /// A qualification of four, then a final of its places 1–2, played through at the prompt.
    #[test]
    fn a_phase_is_started_once_the_one_it_takes_entrants_from_is_finished() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "add-phase round-robin");
        output(
            &mut session,
            "add-phase single-elimination --from 1:1-2 --name Final",
        );
        output(&mut session, "start");
        assert!(matches!(
            execute(&mut session, "start-phase 2"),
            Err(Error::StartPhase(_))
        ));
        for number in 1..=6 {
            output(&mut session, &format!("report {number} a"));
        }

        let started = output(&mut session, "start-phase 2");

        assert!(
            started.starts_with("phase 2 started, 1 match(es) scheduled"),
            "{started}"
        );
        // the final is the only running phase, its match numbered after the round robin's
        output(&mut session, "report 7 a");
        let ranking = output(&mut session, "ranking --competition");
        assert_eq!(ranking.lines().count(), HEADER_LINES + 4, "{ranking}");
        assert!(
            ranking
                .lines()
                .nth(HEADER_LINES)
                .unwrap()
                .ends_with("Final"),
            "{ranking}"
        );
        assert_eq!(
            output(&mut session, "ranking --phase 1").lines().count(),
            HEADER_LINES + 4
        );
    }

    /// Every preset is its format with the plugins the format recommends, which the engine checks
    /// against what the plugins declare when the phase is added.
    #[test]
    fn every_preset_adds_the_phase_its_format_recommends() {
        let presets = [
            (
                "round-robin",
                "round robin, ranked by more points, then more Sonneborn-Berger (lowest left out: \
                 0, highest left out: 0)",
            ),
            (
                "single-elimination",
                "single elimination (match for third place: yes), ranked by later first loss, \
                 then fewer losses",
            ),
            (
                "single-elimination third_place_match=no",
                "single elimination (match for third place: no), ranked by later first loss",
            ),
            (
                "double-elimination",
                "double elimination (grand final reset: yes), ranked by later elimination, then \
                 fewer losses",
            ),
            (
                "random-rounds rounds=3",
                "random rounds (rounds: 3), ranked by more points, then more Buchholz (lowest left \
                 out: 0, highest left out: 0), then more Sonneborn-Berger (lowest left out: 0, \
                 highest left out: 0), then more Buchholz of Buchholz",
            ),
            (
                "monster-dyp",
                "Monster DYP (rounds: 5, opponents by points: no, rounds with the same partner: 1, \
                 rounds against the same opponent: 2), ranked by more points",
            ),
            (
                "tournament_engine::monster_dyp rounds=4 swiss=yes",
                "Monster DYP (rounds: 4, opponents by points: yes, rounds with the same partner: \
                 1, rounds against the same opponent: 2), ranked by more points",
            ),
        ];

        for (preset, summary) in presets {
            let mut session = Session::new(MemoryStorage::default());

            match execute(&mut session, &format!("add-phase {preset}")) {
                Ok(Outcome::Continue(added)) => {
                    assert_eq!(added, format!("phase added: {summary}"));
                }
                other => panic!("{preset} adds no phase: {other:?}"),
            }
        }
    }

    /// A preset of a format offering points calculates them the way the points calculator offers,
    /// i.e. scoring a bye like a win.
    #[test]
    fn a_preset_calculates_the_metrics_its_format_recommends() {
        let mut session = started("round-robin");

        let ranking = output(&mut session, "ranking");

        assert_eq!(
            ranking
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "name", "points", "Sonneborn-Berger", "W-D-L"],
            "{ranking}"
        );
    }

    /// A format or an answer the session cannot make sense of adds no phase, and says why.
    #[test]
    fn an_unknown_format_or_answer_is_rejected() {
        let mut session = Session::new(MemoryStorage::default());

        for (line, message) in [
            ("add-phase swiss", "there is no format \"swiss\""),
            ("add-phase random-rounds rounds", "\"rounds\" is no answer"),
            (
                "add-phase random-rounds turns=3",
                "random rounds has no field \"turns\"",
            ),
            (
                "add-phase random-rounds rounds=many",
                "\"many\" does not answer \"rounds\"",
            ),
        ] {
            let error = execute(&mut session, line).unwrap_err().to_string();
            assert!(error.starts_with(message), "{line}: {error}");
        }
        assert!(session.competition().phases().is_empty());
    }

    /// A session executes commands and never asks the operator anything, so the phase of an
    /// `add-phase` without a format has to be configured before the command reaches it.
    #[test]
    fn a_phase_to_be_configured_cannot_be_added_by_the_session_itself() {
        let mut session = Session::new(MemoryStorage::default());

        let result = execute(&mut session, "add-phase");

        assert!(matches!(result, Err(Error::NotConfigured)));
        assert!(session.competition().phases().is_empty());
    }

    /// An edit starts out at the configuration the phase is played with, so changing the ranking
    /// keeps the metrics, and the results reported so far stay.
    #[test]
    fn a_phase_is_edited_starting_out_at_its_configuration() {
        let mut session = started("round-robin");
        output(&mut session, "report 1 a");
        let result = output(&mut session, "matches")
            .lines()
            .nth(HEADER_LINES)
            .unwrap()
            .to_owned();

        let mut draft = session.phase_draft_to_edit(None).unwrap();
        draft
            .set(
                &ConfigPath::ROOT.field("ranking"),
                vec![plugin::<MoreWins>()],
            )
            .unwrap();
        let edited = session
            .apply_phase(&Configuring::Edited { phase: None }, &draft)
            .unwrap();

        assert_eq!(edited, "phase changed: round robin, ranked by more wins");
        assert_eq!(
            output(&mut session, "matches").lines().nth(HEADER_LINES),
            Some(result.as_str())
        );
        assert_eq!(
            output(&mut session, "ranking")
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "name", "W-D-L"],
            "ranked by wins alone, the table shows the record alone"
        );
        assert_eq!(
            session.session.competition().phases()[0]
                .plugins()
                .metrics()
                .len(),
            3,
            "the metrics are kept"
        );
    }

    #[test]
    fn a_phase_edited_without_a_change_is_left_as_it_is() {
        let mut session = started("round-robin");
        let changes = session.session.changes();

        let draft = session.phase_draft_to_edit(None).unwrap();

        assert_eq!(
            session
                .apply_phase(&Configuring::Edited { phase: None }, &draft)
                .unwrap(),
            "nothing changed"
        );
        assert_eq!(session.session.changes(), changes);
    }

    /// What a table of standings shows is not changed by the CLI, but kept by its edits.
    #[test]
    fn an_edit_keeps_the_columns_of_the_phase() {
        let mut session = started("round-robin");
        let id = session.competition().phases()[0].id();
        let mut form = session.session.phase_form_to_edit(id).unwrap();
        form.set_shown(WinsDrawsLossesCalculator::ID, Table::Division, false);
        session.session.edit_phase(id, &form).unwrap();
        let mut draft = session.phase_draft_to_edit(None).unwrap();
        draft
            .set(
                &ConfigPath::ROOT.field("ranking"),
                vec![plugin::<MorePoints>()],
            )
            .unwrap();

        session
            .apply_phase(&Configuring::Edited { phase: None }, &draft)
            .unwrap();

        assert_eq!(session.phase(id).unwrap().columns(), form.columns());
        assert_eq!(
            output(&mut session, "ranking")
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "name", "points"]
        );
    }

    /// The teams of a Monster DYP are pairs, so it never schedules the match of single entrants
    /// whose result was reported.
    #[test]
    fn an_edit_a_reported_result_does_not_fit_is_rejected() {
        let mut session = started("round-robin");
        output(&mut session, "report 1 a");
        let mut draft = session.phase_draft_to_edit(None).unwrap();
        draft
            .set(
                &ConfigPath::ROOT.field("format"),
                plugin::<MonsterDyp>().with("rounds", 3),
            )
            .unwrap();
        let draft = draft.with_defaults().unwrap();

        let result = session.apply_phase(&Configuring::Edited { phase: None }, &draft);

        assert!(
            matches!(
                &result,
                Err(Error::EditPhase(EditPhaseError::ResultDoesNotFit(matches)))
                    if matches.len() == 1 && matches[0].numbers == [1]
            ),
            "{result:?}"
        );
        assert_eq!(
            format!(
                "{:?}",
                session
                    .competition()
                    .only_phase()
                    .unwrap()
                    .plugins()
                    .format()
            ),
            "RoundRobin",
            "the phase must stay as it was"
        );
    }

    #[test]
    fn an_edit_is_undone_like_any_change() {
        let mut session = started("round-robin");
        let before = session.phase_draft_to_edit(None).unwrap().answers().clone();
        let mut draft = session.phase_draft_to_edit(None).unwrap();
        draft
            .set(
                &ConfigPath::ROOT.field("ranking"),
                vec![plugin::<MoreWins>()],
            )
            .unwrap();
        session
            .apply_phase(&Configuring::Edited { phase: None }, &draft)
            .unwrap();

        output(&mut session, "undo");

        assert_eq!(
            session.phase_draft_to_edit(None).unwrap().answers(),
            &before
        );
    }

    #[test]
    fn only_a_phase_that_was_added_can_be_edited() {
        let mut session = Session::new(MemoryStorage::default());

        assert!(matches!(
            session.phase_draft_to_edit(None),
            Err(Error::NoPhase)
        ));
        assert!(matches!(
            execute(&mut session, "edit-phase"),
            Err(Error::NotEdited)
        ));
    }

    /// A configured phase calculates exactly the metrics it was configured with, and scores them
    /// the way it was configured to.
    #[test]
    fn a_configured_phase_is_played_the_way_it_was_configured() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");

        let draft = draft(
            &session,
            plugin::<RoundRobin>(),
            vec![plugin::<MorePoints>()],
            vec![plugin::<WinsDrawsLossesCalculator>(), chess_points()],
        );
        let added = session.add_phase(&draft, None, &[]).unwrap();

        assert_eq!(added, "phase added: round robin, ranked by more points");
        output(&mut session, "start");
        for number in 1..=6 {
            output(&mut session, &format!("report {number} a"));
        }
        let ranking = output(&mut session, "ranking");
        assert_eq!(
            ranking
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "name", "points", "W-D-L"],
            "the Sonneborn-Berger of the preset was not configured, so it is not calculated"
        );
        for row in ranking.lines().skip(HEADER_LINES) {
            let columns: Vec<_> = row.split_whitespace().collect();
            let wins = columns[3].split('-').next().unwrap();
            assert_eq!(
                columns[2], wins,
                "every win is worth a single point, {row:?}"
            );
        }
    }

    /// Which metrics a metric is derived from is the engine's business: the Sonneborn-Berger sums
    /// the points of the opponents a ranking met, so a phase calculating it also calculates the
    /// results the points are scored from, which have nothing to be configured.
    #[test]
    fn a_phase_calculates_the_metrics_its_own_are_derived_from() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        let sonneborn_berger = plugin::<SonnebornBergerCalculator>()
            .with("weight_for_win", 1.0)
            .with("weight_for_draw", 0.5);
        let draft = draft(
            &session,
            plugin::<RoundRobin>(),
            vec![plugin::<MoreSonnebornBerger>()],
            vec![chess_points(), sonneborn_berger],
        );
        session.add_phase(&draft, None, &[]).unwrap();
        output(&mut session, "start");
        for number in 1..=6 {
            output(&mut session, &format!("report {number} a"));
        }

        let ranking = output(&mut session, "ranking");

        assert_eq!(
            ranking
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "name", "Sonneborn-Berger", "W-D-L", "points"],
            "{ranking}"
        );
    }

    /// The points can be scored in many ways, so a phase ranked by them without a points
    /// calculator is not added with one the operator was not asked about.
    #[test]
    fn a_calculator_that_has_to_be_configured_is_not_added_unasked() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");

        let draft = draft(
            &session,
            plugin::<RoundRobin>(),
            vec![plugin::<MorePoints>()],
            Vec::new(),
        );

        let result = session.add_phase(&draft, None, &[]);

        let Err(Error::InvalidPhase(issues)) = result else {
            panic!("got {result:?}");
        };
        assert!(
            issues.iter().any(|issue| matches!(
                issue.problem(),
                Problem::Unprovided { providers, .. } if providers.contains(&PointsCalculator::ID)
            )),
            "got {issues:?}"
        );
        assert!(session.competition().phases().is_empty());
    }

    /// A started round robin of Alice and Bob whose results are a best of three games.
    fn best_of_three() -> Session {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob");
        let draft = draft(&session, plugin::<RoundRobin>(), Vec::new(), Vec::new())
            .with("match_format", plugin::<BestOf>().with("games", 3))
            .and_then(|draft| draft.with_defaults())
            .unwrap();
        session.add_phase(&draft, None, &[]).unwrap();
        output(&mut session, "start");
        session
    }

    #[test]
    fn the_scores_of_the_games_decide_a_match_and_show_with_it() {
        let mut session = best_of_three();

        let reported = output(&mut session, "report 1 21-17 15-21 21-9");

        let line = reported.lines().next().unwrap();
        assert!(line.starts_with("#1: "), "{reported}");
        assert!(line.ends_with(": 2–1 (21–17 15–21 21–9)"), "{reported}");
        assert!(output(&mut session, "matches").contains(": 2–1 (21–17 15–21 21–9)"));
    }

    #[test]
    fn a_result_after_the_scores_overrides_what_they_give() {
        let mut session = best_of_three();

        output(&mut session, "report 1 21-17 b");

        let listed = output(&mut session, "matches");
        let line = listed.lines().last().unwrap();
        let (b, a) = line.split_once(" beat ").unwrap();
        assert!(a.contains("(21–17)") && !b.is_empty(), "{line}");
    }

    #[test]
    fn scores_go_before_the_result_and_fit_the_games() {
        let mut session = best_of_three();

        assert!(matches!(
            execute(&mut session, "report 1 a 21-17"),
            Err(Error::ResultBeforeScores)
        ));
        // more scores than games, and a decimal in a game scored in counts
        for scores in ["1-0 1-0 1-0 1-0", "21.5-17 21-15"] {
            assert!(
                matches!(
                    execute(&mut session, &format!("report 1 {scores}")),
                    Err(Error::ScoresNotTaken(_))
                ),
                "{scores}"
            );
        }
    }

    /// Wins, draws, losses and the matches they add up to are four criteria of a single metric, so
    /// a phase can be ranked by the wins alone, without calculating anything besides that metric.
    #[test]
    fn a_phase_can_be_ranked_by_wins_alone() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        let draft = draft(
            &session,
            plugin::<RoundRobin>(),
            vec![plugin::<MoreWins>()],
            Vec::new(),
        );
        let added = session.add_phase(&draft, None, &[]).unwrap();

        assert_eq!(added, "phase added: round robin, ranked by more wins");
        output(&mut session, "start");
        for number in 1..=6 {
            output(&mut session, &format!("report {number} a"));
        }
        let ranking = output(&mut session, "ranking");
        assert_eq!(
            ranking
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "name", "W-D-L"],
            "ranking by wins needs no metric besides the one holding them"
        );
        let wins: Vec<&str> = ranking
            .lines()
            .skip(HEADER_LINES)
            .map(|row| {
                let columns: Vec<_> = row.split_whitespace().collect();
                columns[2].split('-').next().unwrap()
            })
            .collect();
        assert!(
            wins.windows(2).all(|pair| pair[0] >= pair[1]),
            "the entrants must be ordered by their wins, got {wins:?}"
        );
        // every match was won by a team, so the six wins cannot be spread evenly over the four
        // entrants, which is what makes the order above more than a tie
        assert!(
            wins.iter().any(|win| win != &wins[0]),
            "the entrants must differ in their wins, got {wins:?}"
        );
    }

    /// Fewer matches played is the better end of that criterion, which a knockout shows most
    /// plainly because it is the simplest way to have entrants play a different number of matches:
    /// the two that went out in the semifinal rank above the two finalists.
    #[test]
    fn ranking_by_the_matches_played_puts_the_entrants_that_played_fewest_first() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        // a match for third place would have every entrant play two matches, which is exactly the
        // tie this criterion is shown by breaking
        let draft = draft(
            &session,
            plugin::<SingleElimination>().with("third_place_match", false),
            vec![plugin::<FewerMatchesPlayed>()],
            Vec::new(),
        );
        session.add_phase(&draft, None, &[]).unwrap();
        output(&mut session, "start");

        output(&mut session, "report 1 a");
        output(&mut session, "report 2 b");
        output(&mut session, "report 3 a");

        let ranking = output(&mut session, "ranking");
        let ranks_and_matches: Vec<(&str, u32)> = ranking
            .lines()
            .skip(HEADER_LINES)
            .map(|row| {
                let columns: Vec<_> = row.split_whitespace().collect();
                let played = columns[2]
                    .split('-')
                    .map(|count| count.parse::<u32>().expect("a result count"))
                    .sum();
                (columns[0], played)
            })
            .collect();
        assert_eq!(
            ranks_and_matches,
            [("1", 1), ("1", 1), ("3", 2), ("3", 2)],
            "the two that played one match tie above the finalists, who played two: {ranking}"
        );
    }

    #[test]
    fn a_phase_configured_without_a_ranking_leaves_every_entrant_tied() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        let draft = draft(
            &session,
            plugin::<RoundRobin>(),
            Vec::new(),
            vec![plugin::<WinsDrawsLossesCalculator>()],
        );
        let added = session.add_phase(&draft, None, &[]).unwrap();
        assert_eq!(added, "phase added: round robin, not ranked by anything");
        output(&mut session, "start");

        for number in 1..=6 {
            output(&mut session, &format!("report {number} a"));
        }

        let ranking = output(&mut session, "ranking");
        assert!(
            ranking
                .lines()
                .skip(HEADER_LINES)
                .all(|row| row.starts_with('1')),
            "nothing sorts the entrants, so all of them share the first rank: {ranking}"
        );
    }

    #[test]
    fn matches_and_ranking_need_a_started_competition() {
        let mut session = Session::new(MemoryStorage::default());

        assert!(matches!(
            execute(&mut session, "matches"),
            Err(Error::NotStarted)
        ));
        assert!(matches!(
            execute(&mut session, "ranking"),
            Err(Error::NotStarted)
        ));
    }

    #[test]
    fn adding_an_entrant_after_the_start_is_refused() {
        let mut session = started("round-robin");

        let result = execute(&mut session, "add Eve");

        assert!(matches!(
            result,
            Err(Error::AddEntrant(AddEntrantError::Started))
        ));
    }

    #[test]
    fn a_round_robin_is_played_to_the_end() {
        let mut session = started("round-robin");
        let matches = output(&mut session, "matches --open");
        assert_eq!(
            matches.lines().skip(HEADER_LINES).count(),
            6,
            "everyone plays everyone"
        );

        for number in 1..=5 {
            output(&mut session, &format!("report {number} a"));
        }
        let last = output(&mut session, "report 6 draw");

        assert_eq!(
            output(&mut session, "matches --open"),
            "there are no open matches"
        );
        assert!(last.ends_with("all matches are finished"), "{last}");
        let ranking = output(&mut session, "ranking");
        let header = ranking.lines().next().unwrap();
        assert_eq!(
            header.split_whitespace().collect::<Vec<_>>(),
            ["#", "name", "points", "Sonneborn-Berger", "W-D-L"]
        );
        assert_eq!(ranking.lines().skip(HEADER_LINES).count(), 4);
    }

    /// The number and the round of every match listed by `matches`.
    fn numbered_rounds(listing: &str) -> Vec<(&str, &str)> {
        listing
            .lines()
            .skip(HEADER_LINES)
            .map(|row| {
                let mut columns = row.split_whitespace();
                (columns.next().unwrap(), columns.next().unwrap())
            })
            .collect()
    }

    /// Filtering by round narrows the listing down to that round while leaving the numbers the
    /// matches are reported by untouched.
    #[test]
    fn matches_can_be_filtered_by_round() {
        let mut session = started("round-robin");
        let all = output(&mut session, "matches");
        let in_round_two: Vec<_> = numbered_rounds(&all)
            .into_iter()
            .filter(|(_, round)| *round == "2")
            .collect();
        assert_eq!(
            in_round_two.len(),
            2,
            "a round robin between four entrants plays two matches a round"
        );

        let filtered = output(&mut session, "matches --round 2");

        assert_eq!(numbered_rounds(&filtered), in_round_two);
    }

    /// The stage of every match listed by `matches`, i.e. its third column.
    fn listed_stages(listing: &str) -> Vec<&str> {
        listing
            .lines()
            .skip(HEADER_LINES)
            .map(|row| row.split_whitespace().nth(2).unwrap())
            .collect()
    }

    #[test]
    fn a_knockout_lists_the_stage_of_every_match() {
        let mut session = started("single-elimination");
        assert_eq!(
            listed_stages(&output(&mut session, "matches")),
            ["Semifinals"; 2]
        );
        output(&mut session, "report 1 a");
        output(&mut session, "report 2 a");

        let listing = output(&mut session, "matches --round 2");

        assert_eq!(listed_stages(&listing), ["Final", "Third"]);
        assert!(listing.contains("Third place"), "{listing}");
    }

    /// Side A wins every match, so the favourite of every match advances and the champion of the
    /// winner bracket wins the grand final, which needs no reset then.
    #[test]
    fn a_double_elimination_plays_through_both_brackets() {
        let mut session = started("double-elimination");
        for number in 1..=6 {
            output(&mut session, &format!("report {number} a"));
        }

        let listing = output(&mut session, "matches");
        let stages: Vec<_> = listing
            .lines()
            .skip(HEADER_LINES)
            .map(|row| {
                row.split("  ")
                    .filter(|cell| !cell.is_empty())
                    .nth(2)
                    .unwrap()
                    .trim()
            })
            .collect();
        assert_eq!(
            stages,
            [
                "Winners semifinals",
                "Winners semifinals",
                "Winners final",
                "Losers round 1",
                "Losers final",
                "Grand final",
            ],
            "{listing}"
        );

        let ranking = output(&mut session, "ranking");
        let rows: Vec<Vec<&str>> = ranking
            .lines()
            .skip(HEADER_LINES)
            .map(|row| row.split_whitespace().collect())
            .collect();
        assert_eq!(
            rows.iter().map(|row| row[0]).collect::<Vec<_>>(),
            ["1", "2", "3", "4"],
            "every entrant is knocked out in a round of its own: {ranking}"
        );
        assert_eq!(rows[0][2..], ["-", "3-0-0"], "{ranking}");
        assert_eq!(rows[1][2..], ["round", "4", "2-0-2"], "{ranking}");
    }

    /// A round robin of three has one entrant sit out every round, which is listed after the
    /// matches but not among the open ones.
    #[test]
    fn byes_are_listed_after_the_matches() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol");
        output(&mut session, "add-phase round-robin");
        output(&mut session, "start");

        let listing = output(&mut session, "matches --round 2");

        let (matches, byes) = listing.split_once("\n\n").expect("two tables");
        assert_eq!(matches.lines().skip(HEADER_LINES).count(), 1, "{listing}");
        let byes: Vec<Vec<&str>> = byes
            .lines()
            .map(|row| row.split_whitespace().collect())
            .collect();
        assert_eq!(byes[0], ["round", "bye"], "{listing}");
        assert_eq!(byes.len(), HEADER_LINES + 1, "{listing}");
        assert_eq!(byes[HEADER_LINES][0], "2", "{listing}");
        assert!(
            !output(&mut session, "matches --open").contains("bye"),
            "a bye is never open"
        );
    }

    /// Of six entrants in a double elimination, the two that lose in the first round of the
    /// winner bracket sit out the first round of the loser bracket, in the round of the second
    /// round of the winner bracket.
    #[test]
    fn a_bye_is_listed_with_its_stage_where_its_round_has_several() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add A B C D E F");
        output(&mut session, "add-phase double-elimination");
        output(&mut session, "start");
        let bye_header = |session: &mut Session, round| {
            let listing = output(session, &format!("matches --round {round}"));
            let (_, byes) = listing.split_once("\n\n").expect("two tables");
            byes.lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            bye_header(&mut session, 1),
            "round bye",
            "every match and bye of the first round is of the winner bracket"
        );

        output(&mut session, "report 1 a");
        output(&mut session, "report 2 a");

        let listing = output(&mut session, "matches --round 2");
        let (_, byes) = listing.split_once("\n\n").expect("two tables");
        let byes: Vec<String> = byes
            .lines()
            .map(|row| row.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        assert_eq!(byes[0], "round stage bye", "{listing}");
        assert_eq!(byes.len(), HEADER_LINES + 2, "{listing}");
        assert!(
            byes[HEADER_LINES..]
                .iter()
                .all(|row| row.starts_with("2 Losers round 1 ")),
            "{listing}"
        );
    }

    #[test]
    fn a_format_without_stages_lists_no_stage_column() {
        let mut session = started("round-robin");

        let listing = output(&mut session, "matches");

        assert_eq!(
            listing
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>(),
            ["#", "round", "A", "vs", "B", "result"]
        );
    }

    #[test]
    fn a_round_that_is_not_played_is_reported_as_empty() {
        let mut session = started("round-robin");

        assert_eq!(
            output(&mut session, "matches --round 4"),
            "there are no matches in round 4",
            "a round robin between four entrants is played in three rounds"
        );
    }

    #[test]
    fn the_round_filter_combines_with_the_open_filter() {
        let mut session = started("round-robin");
        let listing = output(&mut session, "matches --round 2");
        for (number, _) in numbered_rounds(&listing) {
            output(&mut session, &format!("report {number} a"));
        }

        assert_eq!(
            output(&mut session, "matches --open --round 2"),
            "there are no open matches in round 2"
        );
        assert_eq!(
            output(&mut session, "matches --open --round 1")
                .lines()
                .skip(HEADER_LINES)
                .count(),
            2,
            "reporting the matches of round 2 leaves those of round 1 open"
        );
    }

    #[test]
    fn a_match_is_reported_once() {
        let mut session = started("round-robin");
        output(&mut session, "report 1 b");

        let result = execute(&mut session, "report 1 a");

        assert!(matches!(
            result,
            Err(Error::Report(ReportError::AlreadyFinished))
        ));
    }

    #[test]
    fn a_swiss_round_is_played_once_paired() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "add-phase dutch-system rounds=2");

        assert_eq!(
            output(&mut session, "start"),
            "competition started, 0 match(es) scheduled\nround 1 of phase 1 can be paired now: \
             `pair --phase 1`"
        );

        assert!(matches!(
            execute(&mut session, "report 1 a"),
            Err(Error::UnknownMatch(_))
        ));
        assert_eq!(
            output(&mut session, "pair"),
            "round 1 paired, 2 match(es) scheduled"
        );
        output(&mut session, "report 1 a");
        let reported = output(&mut session, "report 2 a");
        assert!(
            reported.ends_with("\nround 2 of phase 1 can be paired now: `pair --phase 1`"),
            "{reported}"
        );
        output(&mut session, "pair");

        assert!(matches!(
            execute(&mut session, "pair"),
            Err(Error::NothingToPair)
        ));
    }

    #[test]
    fn a_round_paired_names_the_absent_and_the_withdrawn() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "add-phase dutch-system rounds=2");
        output(&mut session, "start");
        let phase = session.competition().phases()[0].id();
        let [alice, bob] = ["Alice", "Bob"].map(|name| session.entrant_named(name).unwrap().id());
        session
            .session
            .mark_absent(phase, bob, NonZeroU32::MIN, None, AbsenceKind::Absent)
            .unwrap();
        session.session.withdraw(alice).unwrap();

        assert_eq!(
            output(&mut session, "pair"),
            "round 1 paired, 1 match(es) scheduled, without Bob (absent), Alice (withdrawn)"
        );
    }

    #[test]
    fn a_swiss_round_is_unpaired_to_undo_a_result_before_it() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "add-phase dutch-system rounds=2");
        output(&mut session, "start");
        output(&mut session, "pair");
        output(&mut session, "report 1 a");
        output(&mut session, "report 2 a");
        output(&mut session, "pair");

        let refused = execute(&mut session, "undo-report 1").unwrap_err();

        assert_eq!(
            refused.to_string(),
            "round 2 is paired after this; unpair it first"
        );
        assert_eq!(
            output(&mut session, "unpair"),
            "round 2 is unpaired, to pair again with `pair`"
        );
        output(&mut session, "undo-report 1");
    }

    #[test]
    fn two_entrants_are_swapped_in_their_round() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "add-phase dutch-system rounds=2");
        output(&mut session, "start");
        output(&mut session, "pair");
        let paired = output(&mut session, "matches");

        assert_eq!(
            output(&mut session, "swap Alice Bob"),
            "Alice and Bob are swapped in round 1"
        );
        let swapped = output(&mut session, "matches");
        assert_ne!(swapped, paired);
        output(&mut session, "swap Bob Alice");
        // the matches added are numbered anew, after those kept
        let unnumbered = |matches: &str| -> Vec<String> {
            let mut lines: Vec<_> = matches
                .lines()
                .skip(HEADER_LINES)
                .map(|line| line.split_once(' ').unwrap().1.to_owned())
                .collect();
            lines.sort();
            lines
        };
        assert_eq!(
            unnumbered(&output(&mut session, "matches")),
            unnumbered(&paired)
        );
        output(&mut session, "undo");
        assert_eq!(output(&mut session, "matches"), swapped);
    }

    #[test]
    fn a_swap_is_refused_where_it_does_not_fit() {
        let mut session = started("single-elimination");

        assert_eq!(
            execute(&mut session, "swap Alice Bob")
                .unwrap_err()
                .to_string(),
            "the format of this phase takes no such change of its matches"
        );
        assert!(matches!(
            execute(&mut session, "swap Alice Nobody"),
            Err(Error::UnknownEntrant(_))
        ));
        assert!(matches!(
            execute(&mut session, "swap Alice Bob --round 2"),
            Err(Error::NothingToSwapIn(..))
        ));
    }

    #[test]
    fn an_unknown_match_number_is_rejected() {
        let mut session = started("round-robin");

        let result = execute(&mut session, "report 7 a");

        assert!(matches!(result, Err(Error::UnknownMatch(number)) if number.get() == 7));
    }

    #[test]
    fn single_elimination_schedules_the_final_and_rejects_draws() {
        let mut session = started("single-elimination");
        let changes = session.session.changes();

        let draw = execute(&mut session, "report 1 draw");

        assert_eq!(
            draw.unwrap_err().to_string(),
            "a match of this format cannot end in a draw"
        );
        assert_eq!(session.session.changes(), changes);
        output(&mut session, "report 1 a");
        let semifinal = output(&mut session, "report 2 b");
        assert!(
            semifinal.ends_with("2 new match(es) scheduled"),
            "the final and the match for third place: {semifinal}"
        );
        output(&mut session, "report 3 a");
        let third_place = output(&mut session, "report 4 a");
        assert!(
            third_place.ends_with("all matches are finished"),
            "{third_place}"
        );

        let ranking = output(&mut session, "ranking");
        let rows: Vec<Vec<&str>> = ranking
            .lines()
            .skip(HEADER_LINES)
            .map(|row| row.split_whitespace().collect())
            .collect();
        assert_eq!(
            rows.iter().map(|row| row[0]).collect::<Vec<_>>(),
            ["1", "2", "3", "4"],
            "the match for third place leaves no two entrants tied: {ranking}"
        );
        assert_eq!(rows[0][2..], ["-", "2-0-0"], "{ranking}");
        assert_eq!(rows[1][2..], ["round", "2", "1-0-1"], "{ranking}");
        // both entrants that lost the semifinal first lost in round 1, so what tells them apart is
        // the match for third place, which the one ranked third won and the one ranked fourth lost
        assert_eq!(rows[2][2..], ["round", "1", "1-0-1"], "{ranking}");
        assert_eq!(rows[3][2..], ["round", "1", "0-0-2"], "{ranking}");
    }

    /// Turning the match for third place off ends the bracket with the final, which leaves the two
    /// entrants knocked out in the semifinals tied for the third rank.
    #[test]
    fn a_knockout_without_a_match_for_third_place_ends_with_the_final() {
        let mut session = started("single-elimination third_place_match=no");

        output(&mut session, "report 1 a");
        let semifinal = output(&mut session, "report 2 b");
        assert!(
            semifinal.ends_with("1 new match(es) scheduled"),
            "the final and nothing else: {semifinal}"
        );
        let r#final = output(&mut session, "report 3 a");
        assert!(r#final.ends_with("all matches are finished"), "{final}");

        let ranking = output(&mut session, "ranking");
        let ranks: Vec<_> = ranking
            .lines()
            .skip(HEADER_LINES)
            .map(|row| row.split_whitespace().next().expect("a rank"))
            .collect();
        assert_eq!(ranks, ["1", "2", "3", "3"], "{ranking}");
    }

    /// The result of a match reported long ago is undone by its number, which leaves every result
    /// reported after it alone — unlike `undo`, which would walk back through all of them.
    #[test]
    fn a_reported_result_is_undone_by_match_number() {
        let mut session = started("round-robin");
        for number in 1..=4 {
            output(&mut session, &format!("report {number} a"));
        }

        let undone = output(&mut session, "undo-report 2");

        assert!(undone.starts_with("#2 is open again: "), "{undone}");
        let listing = output(&mut session, "matches --open");
        let open: Vec<_> = numbered_rounds(&listing)
            .into_iter()
            .map(|(number, _)| number)
            .collect();
        assert_eq!(open, ["2", "5", "6"]);
    }

    #[test]
    fn a_match_without_a_result_has_nothing_to_undo() {
        let mut session = started("round-robin");

        assert!(matches!(
            execute(&mut session, "undo-report 1"),
            Err(Error::NotReported(number)) if number.get() == 1
        ));
        assert!(matches!(
            execute(&mut session, "undo-report 7"),
            Err(Error::UnknownMatch(number)) if number.get() == 7
        ));
    }

    /// A reported result can be undone and reported again, which is what correcting a result that
    /// was reported wrongly a while ago comes down to.
    #[test]
    fn a_match_can_be_reported_again_after_its_result_was_undone() {
        let mut session = started("round-robin");
        output(&mut session, "report 1 a");
        let ranking = output(&mut session, "ranking");

        output(&mut session, "undo-report 1");
        output(&mut session, "report 1 b");

        assert_ne!(output(&mut session, "ranking"), ranking);
        output(&mut session, "undo-report 1");
        output(&mut session, "report 1 a");
        assert_eq!(output(&mut session, "ranking"), ranking);
    }

    /// Undoing the result of a semifinal unschedules the final it decided the participants of, so
    /// a final that has a result itself has to be undone first.
    #[test]
    fn undoing_a_result_a_later_result_depends_on_is_refused() {
        let mut session = started("single-elimination");
        output(&mut session, "report 1 a");
        output(&mut session, "report 2 a");
        output(&mut session, "report 3 a");

        assert!(matches!(
            execute(&mut session, "undo-report 1"),
            Err(Error::ReportDependedOn(number)) if number.get() == 1
        ));
        output(&mut session, "undo-report 3");
        let undone = output(&mut session, "undo-report 1");

        assert!(
            undone.ends_with("2 match(es) no longer scheduled"),
            "the final and the match for third place are unscheduled with it: {undone}"
        );
    }

    #[test]
    fn undo_and_redo_walk_back_and_forth_through_the_changes() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice");
        output(&mut session, "add Bob");

        output(&mut session, "undo");
        assert_eq!(names(&session), ["Alice"]);
        output(&mut session, "undo");
        assert!(names(&session).is_empty());
        output(&mut session, "redo");
        assert_eq!(names(&session), ["Alice"]);
        output(&mut session, "redo");
        assert_eq!(names(&session), ["Alice", "Bob"]);
        assert!(matches!(
            execute(&mut session, "redo"),
            Err(Error::NothingToRedo)
        ));
        output(&mut session, "undo");
        assert_eq!(names(&session), ["Alice"]);
    }

    #[test]
    fn a_new_change_discards_what_could_be_redone() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice");
        output(&mut session, "undo");

        output(&mut session, "add Bob");

        assert!(matches!(
            execute(&mut session, "redo"),
            Err(Error::NothingToRedo)
        ));
    }

    #[test]
    fn the_seed_of_a_session_is_never_undone() {
        let mut session = Session::new(MemoryStorage::default());

        assert!(matches!(
            execute(&mut session, "undo"),
            Err(Error::NothingToUndo)
        ));
    }

    #[test]
    fn undoing_the_start_reopens_the_registration() {
        let mut session = started("round-robin");

        output(&mut session, "undo");

        assert!(!session.competition().is_started());
        output(&mut session, "add Eve");
    }

    /// What can be undone is what a session did itself, so a loaded competition has the state it
    /// was saved with but nothing to undo.
    #[test]
    fn a_saved_competition_loads_without_anything_to_undo() {
        let storage = MemoryStorage::default();
        let mut session = Session::new(storage.clone());
        output(&mut session, "add Alice Bob Carol Dave");
        output(&mut session, "add-phase round-robin");
        output(&mut session, "start");
        output(&mut session, "report 1 a");
        let ranking = output(&mut session, "ranking");

        output(&mut session, "save cup");
        let mut loaded = Session::load(storage, "cup").unwrap();

        assert_eq!(loaded.name(), Some("cup"));
        assert!(!loaded.has_unsaved_changes());
        assert_eq!(output(&mut loaded, "ranking"), ranking);
        assert_eq!(
            output(&mut loaded, "matches"),
            output(&mut session, "matches")
        );
        assert!(matches!(
            execute(&mut loaded, "undo"),
            Err(Error::NothingToUndo)
        ));
        // a single result can still be undone, as it is found in the log
        output(&mut loaded, "undo-report 1");
    }

    /// `undo-report` is a change like any other, so `undo` brings the result back rather than
    /// undoing the change made before it.
    #[test]
    fn undo_brings_back_a_result_undone_by_undo_report() {
        let mut session = started("round-robin");
        output(&mut session, "report 1 a");
        output(&mut session, "report 2 a");
        let reported = output(&mut session, "matches");
        output(&mut session, "undo-report 1");

        output(&mut session, "undo");

        assert_eq!(output(&mut session, "matches"), reported);
    }

    #[test]
    fn a_save_without_a_name_goes_under_the_last_one() {
        let storage = MemoryStorage::default();
        let mut session = Session::new(storage.clone()).named("cup");
        output(&mut session, "add Alice");

        output(&mut session, "save");
        output(&mut session, "add Bob");
        output(&mut session, "save");

        assert_eq!(
            names(&Session::load(storage, "cup").unwrap()),
            ["Alice", "Bob"]
        );
    }

    #[test]
    fn a_failed_save_keeps_the_previous_name_and_unsaved_changes() {
        use std::{cell::Cell, rc::Rc};

        struct SometimesFails {
            storage: MemoryStorage,
            fail: Rc<Cell<bool>>,
        }

        impl Storage for SometimesFails {
            fn read(&self, name: &str) -> io::Result<Vec<u8>> {
                self.storage.read(name)
            }

            fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
                if self.fail.get() {
                    Err(io::Error::other("write failed"))
                } else {
                    self.storage.write(name, bytes)
                }
            }
        }

        let storage = MemoryStorage::default();
        let fail = Rc::new(Cell::new(false));
        let mut session = Session::new(SometimesFails {
            storage: storage.clone(),
            fail: Rc::clone(&fail),
        });
        output(&mut session, "add Alice");
        output(&mut session, "save cup");
        output(&mut session, "add Bob");

        fail.set(true);
        assert!(matches!(
            execute(&mut session, "save other"),
            Err(Error::Write { .. })
        ));
        assert_eq!(session.name(), Some("cup"));
        assert!(session.has_unsaved_changes());
        assert_eq!(
            names(&Session::load(storage.clone(), "cup").unwrap()),
            ["Alice"]
        );

        fail.set(false);
        output(&mut session, "save");
        assert!(!session.has_unsaved_changes());
        assert_eq!(
            names(&Session::load(storage, "cup").unwrap()),
            ["Alice", "Bob"]
        );
    }

    #[test]
    fn a_format_needing_more_entrants_does_not_start() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol");
        output(&mut session, "add-phase monster-dyp");

        assert!(matches!(
            execute(&mut session, "start"),
            Err(Error::Start(StartError::TooFewForFormat(4)))
        ));
        assert!(!session.competition().is_started());
    }

    /// The log knows the entrants by id only, so that their names can be deleted without touching
    /// the log.
    #[test]
    fn names_are_saved_apart_from_the_log() {
        let storage = MemoryStorage::default();
        let mut session = Session::new(storage.clone()).named("cup");
        output(&mut session, "add Alice");

        output(&mut session, "save");

        let saved: Value = serde_json::from_slice(&storage.read("cup").unwrap()).unwrap();
        assert!(!saved["log"].to_string().contains("Alice"));
        assert_eq!(saved["people"][0]["name"], "Alice");
    }

    /// A competition moves between the CLI and the GUI as a file, which the CLI saves without the
    /// name the GUI adds.
    #[test]
    fn a_file_of_the_gui_is_loaded_and_the_gui_imports_what_is_saved() {
        let mut storage = MemoryStorage::default();
        let mut exported = tournament_app::session::Session::new("cup");
        exported.add_entrant("Alice").unwrap();
        storage.write("cup", exported.export().as_bytes()).unwrap();

        let mut session = Session::load(storage.clone(), "cup").unwrap();
        assert_eq!(names(&session), ["Alice"]);
        output(&mut session, "add Bob");
        output(&mut session, "save");

        let saved = String::from_utf8(storage.read("cup").unwrap()).unwrap();
        let imported = tournament_app::session::Session::import(&saved, "cup", &[]).unwrap();
        let entrants = imported.entrants();
        let names: Vec<_> = entrants
            .iter()
            .map(|entrant| entrant.name.as_deref())
            .collect();
        assert_eq!(names, [Some("Alice"), Some("Bob")]);
    }

    #[test]
    fn a_session_that_was_never_saved_needs_a_name() {
        let mut session = Session::new(MemoryStorage::default());

        assert!(matches!(execute(&mut session, "save"), Err(Error::NoName)));
    }

    #[test]
    fn exit_refuses_to_discard_unsaved_changes_unless_forced() {
        let mut session = Session::new(MemoryStorage::default());
        assert_eq!(execute(&mut session, "exit").unwrap(), Outcome::Exit);
        output(&mut session, "add Alice");

        assert!(matches!(
            execute(&mut session, "exit"),
            Err(Error::UnsavedChanges)
        ));
        assert_eq!(
            execute(&mut session, "quit --force").unwrap(),
            Outcome::Exit
        );
    }

    #[test]
    fn undo_is_an_unsaved_change_too() {
        let mut session = Session::new(MemoryStorage::default()).named("cup");
        output(&mut session, "add Alice");
        output(&mut session, "save");

        output(&mut session, "undo");

        assert!(session.has_unsaved_changes());
    }

    #[test]
    fn what_is_no_competition_is_rejected() {
        let mut storage = MemoryStorage::default();
        storage.write("notes", b"{}").unwrap();

        assert!(matches!(
            Session::load(storage, "notes"),
            Err(Error::Load { .. })
        ));
    }

    #[test]
    fn a_file_of_a_newer_format_is_rejected_for_its_format() {
        let mut storage = MemoryStorage::default();
        let mut session = Session::new(storage.clone()).named("cup");
        output(&mut session, "save");
        let mut saved: Value = serde_json::from_slice(&storage.read("cup").unwrap()).unwrap();
        let newer = saved["format"].as_u64().unwrap() + 1;
        saved["format"] = newer.into();
        storage.write("cup", saved.to_string().as_bytes()).unwrap();

        let Err(error @ Error::Load { .. }) = Session::load(storage, "cup") else {
            panic!("a file of a newer format must not load");
        };
        assert!(
            error.to_string().contains(&format!("format {newer}")),
            "{error}"
        );
    }

    #[test]
    fn a_name_nothing_is_saved_under_cannot_be_loaded() {
        assert!(matches!(
            Session::load(MemoryStorage::default(), "cup"),
            Err(Error::Read { .. })
        ));
    }

    #[test]
    fn a_table_aligns_its_columns_under_an_underlined_header() {
        let rows = [
            vec!["1".to_owned(), "Alice".to_owned(), "3".to_owned()],
            vec!["10".to_owned(), "Bo".to_owned(), "0".to_owned()],
        ];

        assert_eq!(
            table(&["#", "name", "points"], &rows),
            "#   name   points\n--  -----  ------\n1   Alice  3\n10  Bo     0"
        );
    }

    /// A phase of several divisions lists the division of each match and row, and is narrowed
    /// down to one by its letter.
    #[test]
    fn the_divisions_of_a_phase_are_named_by_their_letters() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol Dave");
        output(
            &mut session,
            "add-phase round-robin divisions=2 draw=back-and-forth",
        );
        output(&mut session, "start");

        let all = output(&mut session, "matches");
        let of_b = output(&mut session, "matches --division b");

        assert!(all.lines().next().unwrap().contains("division"));
        assert_eq!(
            all.lines().count(),
            4,
            "a header, a rule and a match of each group"
        );
        assert_eq!(of_b.lines().count(), 3);
        assert!(of_b.lines().nth(2).unwrap().contains(" B "));
        let number = of_b
            .lines()
            .nth(2)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        output(&mut session, &format!("report {number} a"));
        let ranking = output(&mut session, "ranking");
        assert!(ranking.lines().next().unwrap().contains("division"));
        assert_eq!(ranking.lines().count(), 6);
        let of_a = output(&mut session, "ranking --division a");
        assert!(!of_a.lines().next().unwrap().contains("division"));
        assert_eq!(of_a.lines().count(), 4);
        assert!(matches!(
            execute(&mut session, "ranking --division c"),
            Err(Error::UnknownDivision(letter)) if letter == "C"
        ));
    }

    /// A phase of drawn pairs ranks teams of two, and does not start with an odd number.
    #[test]
    fn a_phase_of_drawn_pairs_ranks_teams_of_two() {
        let mut session = Session::new(MemoryStorage::default());
        output(&mut session, "add Alice Bob Carol");
        output(&mut session, "add-phase round-robin teams=drawn-pairs");

        assert!(
            execute(&mut session, "start").is_err(),
            "three are no pairs"
        );
        output(&mut session, "add Dave");
        output(&mut session, "start");

        let ranking = output(&mut session, "ranking");
        assert_eq!(ranking.lines().count(), 4, "a header, a rule and two pairs");
    }
}
