//! The operator's language: what the app and a GUI on it say, translated with
//! [Fluent](https://projectfluent.org).
//!
//! A [`Translator`] holds the messages of one [`Language`]: those of this crate, which are what its
//! errors say (each is a [`Message`]), and those of a GUI, which it hands over as [`Resources`].
//! A message missing in the language is taken from English.
//!
//! Plugins are translated by keys derived from their ids, see [`PluginText`], and are shown with
//! the English of their code where no translation has them, so that a plugin needs no change to be
//! shown, and to be translated. The fields of a phase itself are translated in the same way, see
//! [`Translator::field_label`], and so are the stages a format names, see [`Translator::stage`],
//! and what a calculator's column shows, see [`Translator::cell`]. Numbers are written as the
//! language writes them, in messages too.

use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
    num::NonZeroU32,
};

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use fluent_syntax::{ast, parser};
use tournament_engine::{
    EnteredValue, Sides,
    plugins::{
        Phrase,
        metrics_calculator::{Cell, sign},
    },
};

use crate::{
    form::{FormField, Input},
    view::{Column, PhaseName, Plugin, StageName},
};

/// A language the app speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    /// Every language, in the order a list to choose one from shows them.
    pub const ALL: [Self; 2] = [Self::English, Self::German];

    /// Its language tag (BCP 47), e.g. for the `lang` attribute of HTML.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
        }
    }

    /// Its name in itself, as a list to choose a language from shows it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
        }
    }

    /// The language the language tag `tag` names, whatever its region or script, e.g. German for
    /// `"de-AT"`; `None` if the app does not speak it.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let language = tag.split(['-', '_']).next()?;
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.tag().eq_ignore_ascii_case(language))
    }

    /// The first language of `preferred`, language tags as a browser lists them (most preferred
    /// first), that the app speaks, or else English.
    pub fn negotiate<'a>(preferred: impl IntoIterator<Item = &'a str>) -> Self {
        preferred
            .into_iter()
            .find_map(Self::from_tag)
            .unwrap_or_default()
    }

    /// The messages of this crate in this language: its own, and those of the engine's plugins.
    fn resources(self) -> [&'static str; 2] {
        match self {
            Self::English => [
                include_str!("../locales/en/app.ftl"),
                include_str!("../locales/en/plugins.ftl"),
            ],
            Self::German => [
                include_str!("../locales/de/app.ftl"),
                include_str!("../locales/de/plugins.ftl"),
            ],
        }
    }
}

/// The messages of a consumer in each language, in Fluent's syntax, e.g. `include_str!` of a file
/// per language.
pub type Resources = fn(Language) -> &'static str;

/// Something to be said in the operator's language: the key of a Fluent message, and the values of
/// its variables, and possibly a detail, which is not translated.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    key: &'static str,
    args: Vec<(&'static str, Arg)>,
    detail: Option<String>,
}

impl Text {
    /// The message `key`.
    pub const fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
            detail: None,
        }
    }

    /// This text with the variable `name` set to `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<Arg>) -> Self {
        self.args.push((name, value.into()));
        self
    }

    /// This text with `detail`, which says more for whoever looks into it, e.g. where a file
    /// stops being readable, as a library says it, in English.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The key of its message.
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// Its detail, see [`Self::with_detail`].
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }
}

/// The value of a variable of a [`Text`].
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    String(String),
    Number(f64),
    /// Whether something is so, which a message selects by as `yes` or `no`.
    Bool(bool),
    /// The label of the plugin `id` in the language, else `english`, see [`Translator::plugin`].
    Plugin {
        id: &'static str,
        english: &'static str,
    },
    /// The labels of plugins, each as [`Self::Plugin`] by id and English label, joined by commas.
    Plugins(Vec<(&'static str, &'static str)>),
    /// What a phase is called, see [`Translator::phase_name`].
    Phase(PhaseName),
    /// What phases are called, joined by commas.
    Phases(Vec<PhaseName>),
    /// Texts, each said by [`Translator::text`], joined by semicolons: parts that may be lists
    /// themselves.
    Parts(Vec<Text>),
    /// The name of a stage, see [`Translator::stage`].
    Stage(StageName),
    /// Texts, each said by [`Translator::text`], joined as a list: `a, b and c`.
    List(Vec<Text>),
    /// A text, said by [`Translator::text`].
    Text(Box<Text>),
    /// A phrase about a fact of compatibility, see [`Translator::fact`].
    Fact(Phrase),
    /// The label of the field `name` of the plugin `plugin`, or of the phase itself if `None`, in
    /// the language, else `english`, see [`Translator::field_label`].
    Field {
        plugin: Option<&'static str>,
        name: &'static str,
        english: &'static str,
    },
    /// What leaving out the answer of the optional field `name` of the plugin `plugin`, or of the
    /// phase itself if `None`, means, in the language, else `english`, see
    /// [`Translator::field_none`].
    FieldNone {
        plugin: Option<&'static str>,
        name: &'static str,
        english: &'static str,
    },
}

impl From<Text> for Arg {
    fn from(value: Text) -> Self {
        Self::Text(Box::new(value))
    }
}

impl From<StageName> for Arg {
    fn from(value: StageName) -> Self {
        Self::Stage(value)
    }
}

impl From<PhaseName> for Arg {
    fn from(value: PhaseName) -> Self {
        Self::Phase(value)
    }
}

impl From<Plugin> for Arg {
    fn from(value: Plugin) -> Self {
        Self::Plugin {
            id: value.id,
            english: value.label,
        }
    }
}

impl From<String> for Arg {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for Arg {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<bool> for Arg {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f64> for Arg {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<u32> for Arg {
    fn from(value: u32) -> Self {
        Self::Number(value.into())
    }
}

impl From<NonZeroU32> for Arg {
    fn from(value: NonZeroU32) -> Self {
        value.get().into()
    }
}

impl From<usize> for Arg {
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts of what is on a screen are far below 2^52"
    )]
    fn from(value: usize) -> Self {
        Self::Number(value as f64)
    }
}

/// Something the operator is told, e.g. why an action was refused.
pub trait Message {
    /// What it says.
    fn text(&self) -> Text;
}

/// What cannot happen says nothing, for an action that is never refused.
impl Message for std::convert::Infallible {
    fn text(&self) -> Text {
        match *self {}
    }
}

/// What is translated of a plugin, in a language that has it. Each is an attribute of the Fluent
/// message `plugin-<id>`, with each `::` of the id replaced by `-`:
///
/// ```text
/// plugin-tournament_engine-points =
///     .label = Punkte
///     .description = für jeden Sieg, jedes Unentschieden und jedes Freilos
///     .field-points_for_bye = Punkte für ein Freilos
///     .field-points_for_bye-description = eine Runde ohne Spiel, …
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginText<'a> {
    /// Its label, `.label`.
    Label,
    /// Its description, `.description`.
    Description,
    /// The label of its field of this name, `.field-<name>`.
    Field(&'a str),
    /// The description of its field of this name, `.field-<name>-description`.
    FieldDescription(&'a str),
    /// What leaving out the answer of its optional field of this name means, `.field-<name>-none`.
    FieldNone(&'a str),
    /// The name of a format's stage of this key, `.stage-<key>`, with the stage's numbers as its
    /// variables, see [`Translator::stage`] and
    /// [`Stage::key`](tournament_engine::plugins::phase_format::Stage::key).
    Stage(&'a str),
    /// What a match format calls a part of a match at the level of this key, e.g. a game,
    /// `.level-<key>`.
    Level(&'a str),
    /// The label of a value of this key that a match format enters for each side, e.g. the score,
    /// `.value-<key>`.
    EnteredValue(&'a str),
    /// A phrase of this key a criterion's column of its own says, its header or its label,
    /// `.column-<key>`, with the phrase's numbers as its variables, see
    /// [`CriterionTexts`](crate::view::CriterionTexts).
    Column(&'a str),
    /// The name of a template's phase of this key, `.phase-<key>`, see
    /// [`Translator::template_phase`].
    Phase(&'a str),
}

impl PluginText<'_> {
    /// The key of the message of the plugin `id`, shared by all its versions.
    fn key(id: &str) -> String {
        format!(
            "plugin-{}",
            plugin_factory::unversioned(id).replace("::", "-")
        )
    }

    /// The name of its attribute.
    fn attribute(self) -> String {
        match self {
            Self::Label => "label".to_owned(),
            Self::Description => "description".to_owned(),
            Self::Field(name) => format!("field-{name}"),
            Self::FieldDescription(name) => format!("field-{name}-description"),
            Self::FieldNone(name) => format!("field-{name}-none"),
            Self::Stage(key) => format!("stage-{key}"),
            Self::Level(key) => format!("level-{key}"),
            Self::EnteredValue(key) => format!("value-{key}"),
            Self::Column(key) => format!("column-{key}"),
            Self::Phase(key) => format!("phase-{key}"),
        }
    }
}

/// What is translated of a metric, in a language that has it. Each is an attribute of the Fluent
/// message `metric-<id>`, with each `::` of the id replaced by `-`:
///
/// ```text
/// metric-tournament_engine-wins_draws_losses =
///     .label = Bilanz aus Siegen, Unentschieden und Niederlagen
///     .description = wie viele Spiele gewonnen, unentschieden gespielt und verloren wurden
///     .column = S-U-N
///     .cell-wins-draws-losses = { $wins }-{ $draws }-{ $losses }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetricText<'a> {
    /// Its label, `.label`.
    Label,
    /// Its description, `.description`.
    Description,
    /// The header of its column, `.column`.
    Column,
    /// The phrase of this key in a cell of its column, `.cell-<key>`, with the phrase's numbers as
    /// its variables, see [`Translator::cell`].
    Cell(&'a str),
}

impl MetricText<'_> {
    /// The key of the message of the metric `id`.
    fn key(id: &str) -> String {
        format!("metric-{}", id.replace("::", "-"))
    }

    /// The name of its attribute.
    fn attribute(self) -> String {
        match self {
            Self::Label => "label".to_owned(),
            Self::Description => "description".to_owned(),
            Self::Column => "column".to_owned(),
            Self::Cell(key) => format!("cell-{key}"),
        }
    }
}

/// The numbers of `phrase` as the variables of its message.
fn phrase_args(phrase: &Phrase) -> FluentArgs<'static> {
    let mut args = FluentArgs::new();
    for (name, value) in phrase.numbers() {
        args.set(*name, *value);
    }
    args
}

/// The message whose attributes translate the fields of a phase itself, as those of a plugin's
/// message translate its fields, see [`Translator::field_label`].
const PHASE: &str = "phase";

/// The message whose attributes translate the phrases about facts of compatibility, each by its
/// key, see [`Translator::fact`].
pub(crate) const FACTS: &str = "facts";

/// The messages of one language.
pub struct Translator {
    language: Language,
    bundle: FluentBundle<FluentResource>,
    /// Where a message missing in the language comes from; `None` for English itself.
    english: Option<FluentBundle<FluentResource>>,
}

impl Translator {
    /// The messages of this crate and of `resources` in `language`.
    pub fn new(language: Language, resources: &[Resources]) -> Self {
        Self {
            language,
            bundle: bundle(language, resources),
            english: (language != Language::English).then(|| bundle(Language::English, resources)),
        }
    }

    /// The messages of this crate in English, with no marks around the values of variables: what
    /// [`english`] says.
    pub(crate) fn plain_english() -> Self {
        let mut bundle = bundle(Language::English, &[]);
        bundle.set_use_isolating(false);
        Self {
            language: Language::English,
            bundle,
            english: None,
        }
    }

    /// The language it speaks.
    pub fn language(&self) -> Language {
        self.language
    }

    /// `text` in the language, or else in English, or else its key.
    ///
    /// The value of each variable is enclosed in the invisible marks U+2068 and U+2069, which
    /// isolate its writing direction from the text around it. A variable `text` does not set shows
    /// as `{$name}`.
    pub fn text(&self, text: &Text) -> String {
        let mut args = FluentArgs::new();
        for (name, value) in &text.args {
            args.set(
                *name,
                match value {
                    Arg::String(string) => FluentValue::from(string.as_str()),
                    Arg::Number(number) => FluentValue::from(*number),
                    Arg::Bool(so) => FluentValue::from(if *so { "yes" } else { "no" }),
                    Arg::Plugin { id, english } => {
                        FluentValue::from(self.plugin(id, PluginText::Label, english))
                    }
                    Arg::Plugins(plugins) => FluentValue::from(
                        plugins
                            .iter()
                            .map(|(id, english)| self.plugin(id, PluginText::Label, english))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    Arg::Phase(phase) => FluentValue::from(self.phase_name(phase)),
                    Arg::Phases(phases) => FluentValue::from(
                        phases
                            .iter()
                            .map(|phase| self.phase_name(phase))
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    Arg::Parts(texts) => FluentValue::from(
                        texts
                            .iter()
                            .map(|text| self.text(text))
                            .collect::<Vec<_>>()
                            .join("; "),
                    ),
                    Arg::Stage(stage) => FluentValue::from(self.stage(stage)),
                    Arg::Text(text) => FluentValue::from(self.text(text)),
                    Arg::Fact(phrase) => FluentValue::from(self.fact(phrase)),
                    Arg::Field {
                        plugin,
                        name,
                        english,
                    } => FluentValue::from(self.field_text(
                        *plugin,
                        PluginText::Field(name),
                        english,
                    )),
                    Arg::FieldNone {
                        plugin,
                        name,
                        english,
                    } => FluentValue::from(self.field_text(
                        *plugin,
                        PluginText::FieldNone(name),
                        english,
                    )),
                    Arg::List(texts) => {
                        let mut said: Vec<String> =
                            texts.iter().map(|text| self.text(text)).collect();
                        let last = said.pop().unwrap_or_default();
                        FluentValue::from(if said.is_empty() {
                            last
                        } else {
                            self.text(
                                &Text::new("list")
                                    .with("first", said.join(", "))
                                    .with("last", last),
                            )
                        })
                    }
                },
            );
        }
        self.format(text.key, None, Some(&args))
            .unwrap_or_else(|| text.key.to_owned())
    }

    /// `text` as a sentence of its own, as [`Self::text`] says it beginning with a capital letter
    /// and ending with a full stop, e.g. an error, which says itself as part of a sentence.
    pub fn sentence(&self, text: &Text) -> String {
        sentence(&self.text(text))
    }

    /// The message `key`, which has no variables, see [`Self::text`].
    pub fn get(&self, key: &'static str) -> String {
        self.text(&Text::new(key))
    }

    /// What `message` says, see [`Self::text`].
    pub fn message(&self, message: &(impl Message + ?Sized)) -> String {
        self.text(&message.text())
    }

    /// What the phase `phase` is called: the name it was given, or else its number and the label
    /// of its format, e.g. "2 · Single elimination".
    pub fn phase_name(&self, phase: &PhaseName) -> String {
        match &phase.name {
            Some(name) => name.clone(),
            None => self.text(
                &Text::new("phase-unnamed")
                    .with("number", phase.number)
                    // standing alone after the number, the label is capitalized
                    .with(
                        "format",
                        capitalized(&self.plugin(
                            phase.format.id,
                            PluginText::Label,
                            phase.format.label,
                        )),
                    ),
            ),
        }
    }

    /// `text` of the plugin `id` in the language, or else `english`, what the plugin's code says.
    pub fn plugin(&self, id: &str, text: PluginText<'_>, english: &str) -> String {
        self.format(&PluginText::key(id), Some(&text.attribute()), None)
            .unwrap_or_else(|| english.to_owned())
    }

    /// The name of `stage` in the language, as the [`PluginText::Stage`] of its format with its
    /// numbers set, or else in English, as the format's code names it.
    pub fn stage(&self, stage: &StageName) -> String {
        self.plugin_phrase(
            stage.format,
            PluginText::Stage(stage.stage.key()),
            &stage.stage,
        )
    }

    /// `text` of the metric `id` in the language, or else `english`, what the metric's code says.
    pub fn metric(&self, id: &str, text: MetricText<'_>, english: &str) -> String {
        self.format(&MetricText::key(id), Some(&text.attribute()), None)
            .unwrap_or_else(|| english.to_owned())
    }

    /// The header of `column` in the language: its criterion's, or else its metric's.
    pub fn column_header(&self, column: &Column) -> String {
        match &column.criterion {
            Some(criterion) => self.plugin_phrase(
                criterion.id,
                PluginText::Column(criterion.header.key()),
                &criterion.header,
            ),
            None => self.metric(column.metric, MetricText::Column, column.header),
        }
    }

    /// The whole name of what `column` shows in the language: its criterion's label, or else its
    /// metric's.
    pub fn column_label(&self, column: &Column) -> String {
        match &column.criterion {
            Some(criterion) => self.plugin_phrase(
                criterion.id,
                PluginText::Column(criterion.label.key()),
                &criterion.label,
            ),
            None => self.metric(column.metric, MetricText::Label, column.label),
        }
    }

    /// What `cell` of the column of the metric `metric` shows in the language: a number as the
    /// language writes it, see [`Self::number`], a signed one after its sign, a round as the
    /// message `cell-round`, and a phrase as the [`MetricText::Cell`] of the metric with its
    /// numbers set, or else in English, as the metric's code says it.
    pub fn cell(&self, metric: &str, cell: &Cell) -> String {
        match cell {
            Cell::Number(number) => self.number(number.get()),
            Cell::Signed(number) => format!("{}{}", sign(*number), self.number(number.get().abs())),
            Cell::Round(round) => self.text(&Text::new("cell-round").with("round", round.get())),
            Cell::Text(phrase) => self
                .format(
                    &MetricText::key(metric),
                    Some(&MetricText::Cell(phrase.key()).attribute()),
                    Some(&phrase_args(phrase)),
                )
                .unwrap_or_else(|| phrase.to_string()),
        }
    }

    /// `scores` as the language writes them, e.g. `21–17 19–21`: each the numbers of its sides
    /// joined by an en dash, a side without one shown as `-`, separated by spaces.
    pub fn scores(&self, scores: &[Sides<Option<EnteredValue>>]) -> String {
        let side = |value: Option<EnteredValue>| match value {
            Some(EnteredValue::Count(count)) => self.number(count.into()),
            Some(EnteredValue::Decimal(decimal)) => self.number(decimal.get()),
            None => "-".to_owned(),
        };
        scores
            .iter()
            .map(|score| format!("{}–{}", side(score.a), side(score.b)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The scores of a match as [`scores`](Self::scores) says them, after the parts each side won,
    /// if any, e.g. `3–1 (21–17 19–21 21–15 21–8)`.
    pub fn match_scores(
        &self,
        parts_won: Option<Sides<u32>>,
        scores: &[Sides<Option<EnteredValue>>],
    ) -> String {
        let Some(won) = parts_won else {
            return self.scores(scores);
        };
        let won = self.score(won);
        if scores.is_empty() {
            won
        } else {
            format!("{won} ({})", self.scores(scores))
        }
    }

    /// `score`, side A's first, e.g. `3–1`.
    pub fn score(&self, score: Sides<u32>) -> String {
        format!(
            "{}–{}",
            self.number(score.a.into()),
            self.number(score.b.into())
        )
    }

    /// `number` as the language writes it, e.g. `0,5` in German.
    pub fn number(&self, number: f64) -> String {
        written(self.language, &number.to_string())
    }

    /// `phrase` of the plugin `id` as its `text` with the phrase's numbers set, or else in English,
    /// e.g. a level of the match format `id` as [`PluginText::Level`] of the phrase's key.
    pub fn plugin_phrase(&self, id: &str, text: PluginText<'_>, phrase: &Phrase) -> String {
        self.format(
            &PluginText::key(id),
            Some(&text.attribute()),
            Some(&phrase_args(phrase)),
        )
        .unwrap_or_else(|| phrase.to_string())
    }

    /// `phrase`, about a fact of compatibility (what a plugin requires, or what a fact is), in the
    /// language as the attribute of its key of the message `facts`, with the phrase's numbers
    /// set, or else in English.
    pub fn fact(&self, phrase: &Phrase) -> String {
        self.format(FACTS, Some(phrase.key()), Some(&phrase_args(phrase)))
            .unwrap_or_else(|| phrase.to_string())
    }

    /// The name of the phase `phrase` of the template `template` in the language, as the
    /// template's [`PluginText::Phase`] with the phrase's numbers set, or else in English, as the
    /// template's code names it.
    pub fn template_phase(&self, template: &str, phrase: &Phrase) -> String {
        self.plugin_phrase(template, PluginText::Phase(phrase.key()), phrase)
    }

    /// The label of `field` in the language, or else its English one. A field of a plugin is
    /// translated as the plugin's [`PluginText::Field`]; a field of the phase itself, which is no
    /// plugin's, as the attribute `.field-<name>` of the message `phase`.
    pub fn field_label(&self, field: &FormField) -> String {
        self.field_text(field.plugin, PluginText::Field(field.name), field.label)
    }

    /// The description of `field`, if it has one, translated as [`Self::field_label`] is with
    /// [`PluginText::FieldDescription`].
    pub fn field_description(&self, field: &FormField) -> Option<String> {
        let english = field.description?;
        Some(self.field_text(
            field.plugin,
            PluginText::FieldDescription(field.name),
            english,
        ))
    }

    /// What leaving out the answer of `field` means, if it is an optional one saying so (e.g.
    /// "drawn by lot"), translated as [`Self::field_label`] is with [`PluginText::FieldNone`].
    pub fn field_none(&self, field: &FormField) -> Option<String> {
        let Input::Optional {
            none: Some(english),
            ..
        } = field.input
        else {
            return None;
        };
        Some(self.field_text(field.plugin, PluginText::FieldNone(field.name), english))
    }

    /// `text` of a field of the plugin `plugin`, or of the phase itself if `None`.
    fn field_text(&self, plugin: Option<&str>, text: PluginText<'_>, english: &str) -> String {
        match plugin {
            Some(plugin) => self.plugin(plugin, text, english),
            None => self
                .format(PHASE, Some(&text.attribute()), None)
                .unwrap_or_else(|| english.to_owned()),
        }
    }

    /// The message `key`, or its attribute `attribute`, in the language or else in English.
    fn format(
        &self,
        key: &str,
        attribute: Option<&str>,
        args: Option<&FluentArgs>,
    ) -> Option<String> {
        iter::once(&self.bundle)
            .chain(&self.english)
            .find_map(|bundle| format(bundle, key, attribute, args))
    }
}

/// What `message` says in English, as [`Translator::message`] says it but with no marks around the
/// values of variables, e.g. for its `Display`.
pub(crate) fn english(message: &(impl Message + ?Sized)) -> String {
    thread_local! {
        static ENGLISH: Translator = Translator::plain_english();
    }
    ENGLISH.with(|english| english.message(message))
}

/// Checks the messages of a consumer for a test: each language's have to parse, give no key twice,
/// none of the app's own keys, and have the same messages with the same attributes as English.
///
/// # Errors
/// Returns what is wrong, one line each.
pub fn check(resources: Resources) -> Result<(), Vec<String>> {
    let mut problems = check_languages(resources).err().unwrap_or_default();
    // the bundle keeps the first message of a key, so the app's would hide the consumer's
    for language in Language::ALL {
        let tag = language.tag();
        let own = messages(resources(language), tag, &mut Vec::new());
        for source in language.resources() {
            let apps = messages(source, tag, &mut Vec::new());
            for key in own.keys().filter(|key| apps.contains_key(*key)) {
                problems.push(format!("{tag}: {key} is a message of the app"));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Checks `resources` as [`check`] does, but for whether they give keys of the app's, e.g. the
/// app's own.
fn check_languages(resources: Resources) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    let english = messages(
        resources(Language::English),
        Language::English.tag(),
        &mut problems,
    );
    for language in Language::ALL {
        if language == Language::English {
            continue;
        }
        let tag = language.tag();
        let translated = messages(resources(language), tag, &mut problems);
        for (key, attributes) in &english {
            match translated.get(key) {
                None => problems.push(format!("{tag}: {key} is missing")),
                Some(translated) if translated != attributes => problems.push(format!(
                    "{tag}: {key} has the attributes {translated:?} rather than {attributes:?}"
                )),
                Some(_) => {}
            }
        }
        for key in translated.keys().filter(|key| !english.contains_key(*key)) {
            problems.push(format!("{tag}: {key} is not in English"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// The keys of the messages of `source`, in the language `tag`, each with its attributes.
fn messages(
    source: &'static str,
    tag: &str,
    problems: &mut Vec<String>,
) -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let resource = parser::parse(source).unwrap_or_else(|(resource, errors)| {
        for error in errors {
            problems.push(format!("{tag}: does not parse: {error:?}"));
        }
        resource
    });
    let mut messages = BTreeMap::new();
    for entry in resource.body {
        let (key, attributes) = match entry {
            ast::Entry::Message(message) => (message.id.name, message.attributes),
            ast::Entry::Term(term) => (term.id.name, term.attributes),
            _ => continue,
        };
        let attributes = attributes
            .iter()
            .map(|attribute| attribute.id.name)
            .collect();
        if messages.insert(key, attributes).is_some() {
            problems.push(format!("{tag}: {key} is given twice"));
        }
    }
    messages
}

/// Whether `char` is one of the invisible marks isolating a variable from the text around it.
fn isolating(char: char) -> bool {
    matches!(char, '\u{2068}' | '\u{2069}')
}

/// `text` with its first letter in upper case, as a label or a sentence on the screen starts.
pub fn capitalized(text: &str) -> String {
    // a text beginning with a variable begins with the mark isolating it
    let start = text.find(|char| !isolating(char)).unwrap_or(text.len());
    let (marks, rest) = text.split_at(start);
    let mut rest = rest.chars();
    let first = rest.next().into_iter().flat_map(char::to_uppercase);
    marks.chars().chain(first).chain(rest).collect()
}

/// `text`, a lowercase fragment like a plugin's description, as a sentence: [`capitalized`], with a
/// full stop unless it ends with a mark of its own. An empty text stays empty.
pub fn sentence(text: &str) -> String {
    let mut sentence = capitalized(text);
    let said = sentence.trim_end_matches(isolating);
    if !said.is_empty() && !said.ends_with(['.', '!', '?', '…']) {
        sentence.push('.');
    }
    sentence
}

/// The messages of this crate and of `resources` in `language`.
fn bundle(language: Language, resources: &[Resources]) -> FluentBundle<FluentResource> {
    let tag = language
        .tag()
        .parse()
        .expect("the tag of a language is a language identifier");
    // Fluent wraps each value put into a message in the invisible marks U+2068 and U+2069, which
    // isolate its writing direction, so that a name written right to left keeps its place in the
    // sentence; they are kept, and tests comparing texts ignore them
    let mut bundle = FluentBundle::new(vec![tag]);
    // Fluent writes every number as English does; a formatter is a function, which cannot capture
    // the language
    if language == Language::German {
        bundle.set_formatter(Some(|value, _| match value {
            FluentValue::Number(number) => Some(written(Language::German, &number.as_string())),
            _ => None,
        }));
    }
    let sources = language
        .resources()
        .into_iter()
        .chain(resources.iter().map(|resources| resources(language)));
    for source in sources {
        // a resource that does not parse still has the messages that do, and a key given twice
        // keeps its first message; the tests of the resources check that neither happens
        let resource =
            FluentResource::try_new(source.to_owned()).unwrap_or_else(|(resource, _)| resource);
        _ = bundle.add_resource(resource);
    }
    bundle
}

/// The number `english`, as English writes it, as `language` writes it.
fn written(language: Language, english: &str) -> String {
    match language {
        Language::English => english.to_owned(),
        Language::German => english.replace('.', ","),
    }
}

/// The message `key` of `bundle`, or its attribute `attribute`, if it has it.
fn format(
    bundle: &FluentBundle<FluentResource>,
    key: &str,
    attribute: Option<&str>,
    args: Option<&FluentArgs>,
) -> Option<String> {
    let message = bundle.get_message(key)?;
    let pattern = match attribute {
        None => message.value()?,
        Some(attribute) => message.get_attribute(attribute)?.value(),
    };
    // what goes wrong, a variable not set, is written into the text
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned(),
    )
}

#[cfg(test)]
mod tests;
