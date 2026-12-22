//! The result of a match being entered on a screen, as a form generated from the template of its
//! match format.
//!
//! A [`ResultForm`] holds what was entered for each part of a match: the match itself, and its
//! games, sets or rubbers, as deep as the match format divides it. It hands out a [`ResultView`]:
//! every part played so far with its fields and their values (a game of a best of appears once the
//! match needs it), the result chosen or else the one the match format suggests from what was
//! entered, and warnings of what looks like a typo. A screen lays it out and
//! hands what the operator does back to the form, by the path of the part it was done to; once
//! done, it hands the form to [`Session::report_form`](crate::session::Session::report_form).
//!
//! A match whose result takes no more than a row, e.g. a score or the score of each game, may be
//! entered beside it instead ([`ResultForm::quick_entry`]), into the same form.
//!
//! A score at least two below the one its winner usually has completes the other side's, once a
//! screen asks ([`ResultForm::complete_score`]).
//!
//! A finished match is shown as it was reported by the view of a form of it
//! ([`Session::reported_result`](crate::session::Session::reported_result)), and corrected in a
//! form starting out at that result ([`Session::edit_form`](crate::session::Session::edit_form)).
//!
//! A match may also be decided without being played, by a [`Forfeit`] of one side or, where the
//! format takes one, of both ([`ResultForm::set_forfeit`]): then nothing entered is reported.
//!
//! A result chosen by hand overrides the one suggested, which is rare: a screen may offer the
//! choice only on request, except for a part that only a choice decides
//! ([`PartView::needs_choice`]) and a form with a result chosen already, e.g. that of a result
//! edited ([`ResultForm::is_chosen`]).
//!
//! Nothing entered is refused for breaking the rules of a sport: the form only warns of a score
//! unlike those the match format hints a winner usually has, of a result chosen against the one the
//! values suggest, of parts entered after those before them decided the match, and of values that
//! make a draw of a match whose phase takes none, which suggest no result: its winner is chosen by
//! hand, or the match stays undecided. What is typed as
//! no value its field takes at all, e.g. a count above 65535, stays shown with why, and keeps the
//! match from being reported until it is corrected ([`ResultForm::enter`]).

use plugin_factory::schema::{DecimalRange, IntegerRange, NumberRange};
use tournament_engine::{
    Decision, EnteredValue, FieldKey, MatchId, MatchResult, Part, PhaseId, ResultReason, Score,
    Sides, Team, Values,
    plugins::{
        Phrase,
        match_format::{FieldSpec, Level, MatchFormat, Parts, Template, ValueKind},
    },
};

use crate::{
    form::{NotTaken, typed_number, with_range},
    i18n::{Language, Text},
    number,
    rejected::Rejections,
    view,
};

/// The result of a match being entered, see the [module](self).
#[derive(Clone)]
pub struct ResultForm {
    phase: PhaseId,
    match_id: MatchId,
    format: Box<dyn MatchFormat>,
    template: Template,
    root: Entry,
    /// Who forfeited the match, which then is reported as decided by that alone.
    forfeit: Option<Forfeit>,
    /// Whether the format of the phase takes a match lost by both sides.
    double_forfeits: bool,
    /// Whether the format of the phase takes a drawn match.
    draws: bool,
    /// The language numbers are typed in, see [`Self::in_language`].
    language: Language,
}

/// Who forfeited a match, which was decided by that without being played, see
/// [`ResultForm::set_forfeit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forfeit {
    /// This side did not turn up, so the other one won.
    By(Team),
    /// Neither side did, so both lost.
    Both,
}

impl Forfeit {
    /// The forfeit `decision` says, if it is one.
    pub fn of(decision: &Decision) -> Option<Self> {
        if !decision.is_forfeit() {
            return None;
        }
        Some(match decision.result().winner() {
            Some(winner) => Self::By(winner.opponent()),
            None => Self::Both,
        })
    }

    /// The result of the match it decided.
    pub fn result(self) -> MatchResult {
        match self {
            Self::By(Team::A) => MatchResult::BWins,
            Self::By(Team::B) => MatchResult::AWins,
            Self::Both => MatchResult::DoubleForfeit,
        }
    }

    fn decision(self) -> Decision {
        match self {
            Self::By(_) => Decision::new(self.result()).with_reason(ResultReason::FORFEIT),
            Self::Both => Decision::new(MatchResult::DoubleForfeit),
        }
    }
}

/// What was entered for a part.
#[derive(Debug, Clone, Default)]
struct Entry {
    /// The result chosen by hand, which overrides the one suggested.
    chosen: Option<MatchResult>,
    reason: Option<ResultReason>,
    values: Values,
    /// What was typed for a side of a field and not taken, by the field and side, which leaves the
    /// side without a value.
    rejected: Rejections<(FieldKey, Team)>,
    /// What was entered for its parts, from the first on: nothing for a part after them. Made as
    /// they are entered, since a level may take many parts.
    parts: Vec<Entry>,
}

impl Entry {
    /// The entry of `part`, reported at `level` and read by `format`: its values, reason and
    /// parts, and its result chosen where the values and parts do not suggest it.
    fn reported(format: &dyn MatchFormat, level: &Level, part: &Part) -> Self {
        let parts = part
            .parts()
            .iter()
            .enumerate()
            .map(|(index, reported)| {
                let level = level
                    .level_of_part(index)
                    .expect("a reported part fits the template");
                Self::reported(format, level, reported)
            })
            .collect();
        let mut entry = Self {
            values: part.values().clone(),
            parts,
            ..Self::default()
        };
        if let Some(decision) = part.decision() {
            entry.reason = decision.reason().cloned();
            let result = decision.result();
            entry.chosen = (format.suggest(level, part) != Some(result)).then_some(result);
        }
        entry
    }

    fn is_empty(&self) -> bool {
        self.chosen.is_none()
            && self.reason.is_none()
            && self.values.is_empty()
            && self.rejected.is_empty()
            && self.parts.iter().all(Self::is_empty)
    }

    fn has_rejected(&self) -> bool {
        !self.rejected.is_empty() || self.parts.iter().any(Self::has_rejected)
    }

    fn is_chosen(&self) -> bool {
        self.chosen.is_some() || self.parts.iter().any(Self::is_chosen)
    }

    /// Whether nothing but values was entered for the part and its parts: no result chosen, and no
    /// reason given.
    fn has_only_values(&self) -> bool {
        self.chosen.is_none()
            && self.reason.is_none()
            && self.parts.iter().all(Self::has_only_values)
    }

    fn follow_suggestions(&mut self) {
        self.chosen = None;
        self.parts.iter_mut().for_each(Self::follow_suggestions);
    }

    /// The entry of the part at `path` of this part, which is at `level`, made if there is none
    /// yet, with those of the parts before it.
    fn at(&mut self, level: &Level, path: &[usize]) -> &mut Self {
        let (mut entry, mut level) = (self, level);
        for &index in path {
            level = level
                .level_of_part(index)
                .expect("a path of a part of the view");
            if entry.parts.len() <= index {
                entry.parts.resize_with(index + 1, Self::default);
            }
            entry = &mut entry.parts[index];
        }
        entry
    }

    /// The entry of the part at `path` of this part, if one was made.
    fn get(&self, path: &[usize]) -> Option<&Self> {
        path.iter()
            .try_fold(self, |entry, &index| entry.parts.get(index))
    }
}

/// What a [`ResultForm`] shows: plain data for a screen to lay out.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultView {
    /// The id of the match format, whose message translates the phrases of the parts, see
    /// [`Translator::plugin_phrase`](crate::i18n::Translator::plugin_phrase).
    pub match_format: &'static str,
    /// The match itself: what was entered for it, which a forfeit leaves unreported.
    pub root: PartView,
    /// Who forfeited the match, if anyone.
    pub forfeit: Option<Forfeit>,
    /// The forfeits the match may be decided by, as offered: by side A, by side B, and by both
    /// where the format takes it.
    pub forfeits: Vec<Forfeit>,
}

/// A part of a match in a [`ResultView`].
#[derive(Debug, Clone, PartialEq)]
pub struct PartView {
    /// Where the part is: the index of each part from the match down, empty for the match.
    pub path: Vec<usize>,
    /// What the part is called, e.g. `game`.
    pub name: Phrase,
    pub fields: Vec<FieldView>,
    /// The result: the one chosen, or else the one suggested.
    pub result: Option<MatchResult>,
    /// The result the values and parts suggest; never a draw unless [`draws`](Self::draws).
    pub suggested: Option<MatchResult>,
    /// Whether the result was chosen by hand rather than suggested.
    pub chosen: bool,
    /// Whether a draw may be chosen for the part: not for a match of a format without draws.
    pub draws: bool,
    /// The parts each side won, if it is played in parts at one level, e.g. 2–1 in games of a
    /// best of; none while no part is decided.
    pub parts_won: Option<Sides<u32>>,
    /// Whether only a result chosen decides the part, as it has neither values nor parts that
    /// could suggest one.
    pub needs_choice: bool,
    /// Why the part may be decided other than in the usual way.
    pub reasons: Vec<(ResultReason, Phrase)>,
    pub reason: Option<ResultReason>,
    /// What looks wrong about the result, though it is taken.
    pub warnings: Vec<Text>,
    /// Its parts as far as they are played: of parts at the same level, the fewest that may
    /// decide it and those up to the last one entered, and one more while each of them is decided
    /// but the part is not, e.g. the fourth game of a best of five at 2–1.
    pub parts: Vec<PartView>,
}

impl ResultView {
    /// Every warning of the match, of its parts and of their fields, the match's first, then each
    /// part's in order, each said once.
    pub fn warnings(&self) -> Vec<Text> {
        fn all<'a>(part: &'a PartView, warnings: &mut Vec<&'a Text>) {
            warnings.extend(&part.warnings);
            warnings.extend(part.fields.iter().flat_map(|field| &field.warnings));
            for part in &part.parts {
                all(part, warnings);
            }
        }
        let mut warnings = Vec::new();
        all(&self.root, &mut warnings);
        said_once(warnings)
    }
}

impl PartView {
    /// Its parts as a table, a row each, if it has any: the columns are the values of each side of
    /// each field of the first part, which every part at one level shares.
    pub fn parts_table(&self) -> Option<PartsTable> {
        let first = self.parts.first()?;
        let fields: Vec<_> = first
            .fields
            .iter()
            .map(|field| field.label.clone())
            .collect();
        let rows = self
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| PartsRow {
                number: index + 1,
                values: first
                    .fields
                    .iter()
                    .map(|column| {
                        part.fields
                            .iter()
                            .find(|field| field.key == column.key)
                            .map_or(Sides::new(None, None), |field| field.values)
                    })
                    .collect(),
                result: part.result,
                warnings: part.warnings.clone(),
            })
            .collect();
        Some(PartsTable {
            name: first.name.clone(),
            fields,
            rows,
        })
    }
}

/// The parts of a part of a match as a table, see [`PartView::parts_table`].
#[derive(Debug, Clone, PartialEq)]
pub struct PartsTable {
    /// What the parts are called, e.g. `game`.
    pub name: Phrase,
    /// The labels of the fields whose values make up the columns, a column for each side.
    pub fields: Vec<Phrase>,
    pub rows: Vec<PartsRow>,
}

/// A part in a [`PartsTable`].
#[derive(Debug, Clone, PartialEq)]
pub struct PartsRow {
    /// Its number among the parts, from 1.
    pub number: usize,
    /// The values of each field of [`PartsTable::fields`], in their order; none for a field the
    /// part lacks.
    pub values: Vec<Sides<Option<EnteredValue>>>,
    pub result: Option<MatchResult>,
    /// What looks wrong about its result, though it is taken.
    pub warnings: Vec<Text>,
}

/// A field of a part in a [`ResultView`].
#[derive(Debug, Clone, PartialEq)]
pub struct FieldView {
    pub key: FieldKey,
    pub label: Phrase,
    pub kind: ValueKind,
    pub values: Sides<Option<EnteredValue>>,
    /// What was typed for each side and not taken, see [`ResultForm::enter`], which the field
    /// shows instead of the side's value, `None` then.
    pub entered: Sides<Option<String>>,
    /// Why what was typed is not taken, said once where both sides are alike.
    pub issues: Vec<Text>,
    /// What looks like a typo, though it is taken.
    pub warnings: Vec<Text>,
}

/// A result entered in one row, beside the match rather than in a form of its own: a value for
/// each side of each field, see [`ResultForm::quick_entry`].
#[derive(Debug, Clone, PartialEq)]
pub struct QuickEntry {
    /// The id of the match format, whose message translates the phrases, as in [`ResultView`].
    pub match_format: &'static str,
    /// The fields in the order they are entered: the one of the match, or the one of each of its
    /// parts.
    pub fields: Vec<QuickField>,
    /// The result the values suggest, `None` while they suggest none.
    pub result: Option<MatchResult>,
    /// The parts each side won, as in [`PartView::parts_won`].
    pub parts_won: Option<Sides<u32>>,
    /// Why what was typed into any field is not taken, each said once, see [`FieldView::issues`].
    pub issues: Vec<Text>,
    /// What looks like a typo in any field, or wrong about the match, each said once.
    pub warnings: Vec<Text>,
}

/// A field of a [`QuickEntry`].
#[derive(Debug, Clone, PartialEq)]
pub struct QuickField {
    /// The path of its part, as in [`PartView::path`].
    pub path: Vec<usize>,
    /// The part it is of, unless it is the match's: its name and number, from 1, e.g. game 2.
    pub part: Option<(Phrase, usize)>,
    pub field: FieldView,
}

impl ResultForm {
    /// A form with nothing entered for the match `match_id` of the phase `phase`, whose result
    /// looks like `template`, entered by `format`.
    pub(crate) fn new(
        phase: PhaseId,
        match_id: MatchId,
        format: Box<dyn MatchFormat>,
        template: Template,
    ) -> Self {
        Self {
            phase,
            match_id,
            format,
            template,
            root: Entry::default(),
            forfeit: None,
            double_forfeits: false,
            draws: true,
            language: Language::default(),
        }
    }

    /// This form with the numbers typed into it read as `language` writes them, see
    /// [`Self::enter`]; English if not set.
    #[must_use]
    pub fn in_language(mut self, language: Language) -> Self {
        self.language = language;
        self
    }

    /// The form of the match `match_id` as it was reported, `contest`, whose result looks like
    /// `template`, entered by `format`: the result of a part is chosen where its values and parts
    /// do not suggest it.
    pub(crate) fn reported(
        phase: PhaseId,
        match_id: MatchId,
        format: Box<dyn MatchFormat>,
        template: Template,
        contest: &Part,
    ) -> Self {
        let forfeit = contest.decision().and_then(Forfeit::of);
        let root = match forfeit {
            Some(_) => Entry::default(),
            None => Entry::reported(&*format, &template.root, contest),
        };
        Self {
            phase,
            match_id,
            format,
            template,
            root,
            forfeit,
            double_forfeits: false,
            draws: true,
            language: Language::default(),
        }
    }

    /// This form offering a [`Forfeit::Both`] if `accepted`, as the format of the phase takes a
    /// match lost by both sides.
    #[must_use]
    pub(crate) fn with_double_forfeits(mut self, accepted: bool) -> Self {
        self.double_forfeits = accepted;
        self
    }

    /// This form offering and suggesting a drawn match only if `allowed`, as the format of the
    /// phase allows draws; the parts of a match may be drawn whatever it says.
    #[must_use]
    pub(crate) fn with_draws(mut self, allowed: bool) -> Self {
        self.draws = allowed;
        self
    }

    /// The match whose result this is.
    /// The phase of the match.
    pub fn phase(&self) -> PhaseId {
        self.phase
    }

    pub fn match_id(&self) -> MatchId {
        self.match_id
    }

    /// What the result of the match looks like, which changes with the match format of its phase.
    pub fn template(&self) -> &Template {
        &self.template
    }

    /// Enters `value` for `team` into the field `field` of the part at `path`, or clears it, in
    /// place of what was typed there and not taken.
    ///
    /// # Panics
    /// Panics if `path` is no path of a part of the [view](Self::view).
    pub fn set_value(
        &mut self,
        path: &[usize],
        field: &FieldKey,
        team: Team,
        value: Option<EnteredValue>,
    ) {
        let entry = self.root.at(&self.template.root, path);
        entry.rejected.forget(&(field.clone(), team));
        let mut sides = entry.values.get(field).copied().unwrap_or_default();
        match team {
            Team::A => sides.a = value,
            Team::B => sides.b = value,
        }
        if sides.a.is_none() && sides.b.is_none() {
            entry.values.remove(field);
        } else {
            entry.values.set(field.clone(), sides);
        }
    }

    /// Enters `entered`, as an operator typed it, for `team` into the field `field` of the part at
    /// `path`: nothing clears the value, as [`set_value`](Self::set_value) does, and a number the
    /// field takes is entered as its value, with a point or a comma before its decimals, possibly
    /// with an exponent (`1e3`), a count as a whole number from 0 to 65535. Anything else leaves
    /// the side without a value, and the field shows what was typed, with why it is not taken
    /// ([`FieldView::issues`]), until the side is entered again; meanwhile no score is completed
    /// onto it, and the match is not reported.
    ///
    /// # Panics
    /// Panics if `path` is no path of a part of the [view](Self::view), or the part has no field
    /// `field`.
    pub fn enter(&mut self, path: &[usize], field: &FieldKey, team: Team, entered: &str) {
        let kind = self
            .level(path)
            .field(field)
            .expect("a field of the part")
            .kind;
        match read(entered, kind, self.language) {
            Ok(value) => self.set_value(path, field, team, value),
            Err(problem) => {
                self.set_value(path, field, team, None);
                self.root.at(&self.template.root, path).rejected.reject(
                    (field.clone(), team),
                    entered,
                    problem,
                );
            }
        }
    }

    /// Completes the score of a part won as usual: if `team` has a count in the field `field` of
    /// the part at `path` at least two below the score its winner usually has
    /// ([`Hints::winning_score`](tournament_engine::plugins::match_format::Hints::winning_score)),
    /// and nothing is entered for the other side, not even what was typed and not taken, the other
    /// side is entered as winning with that score, the only one it can win with by the usual lead,
    /// e.g. 21 for 19 or less in a game to 21. Returns whether it entered it.
    ///
    /// # Panics
    /// Panics if `path` is no path of a part of the [view](Self::view).
    pub fn complete_score(&mut self, path: &[usize], field: &FieldKey, team: Team) -> bool {
        let Some(winning) = self
            .level(path)
            .field(field)
            .and_then(|spec| spec.hints.winning_score)
        else {
            return false;
        };
        let Some(entry) = self.root.get(path) else {
            return false;
        };
        let values = entry.values.get(field).copied().unwrap_or_default();
        let (entered, other) = (*values.of(team), *values.of(team.opponent()));
        let other_typed = entry.rejected.contains(&(field.clone(), team.opponent()));
        // from one below the winning score on, the other side may win by more or lose
        let completes = match entered {
            Some(EnteredValue::Count(count)) => {
                winning.checked_sub(count).is_some_and(|gap| gap >= 2)
            }
            _ => false,
        };
        if !completes || other.is_some() || other_typed {
            return false;
        }
        self.set_value(
            path,
            field,
            team.opponent(),
            Some(EnteredValue::Count(winning)),
        );
        true
    }

    /// Enters `scores` as [`MatchRow::scores`](crate::view::MatchRow::scores) shows them, in place
    /// of everything entered: the one of the match into its first field, if it has one, or else
    /// one into the first field of each part in order, e.g. the games of a best of; a count goes
    /// into a field of decimals as its number.
    ///
    /// # Errors
    /// Returns why the match does not take them, having changed nothing: they are more than the
    /// parts with a score before the first part without one, or a decimal is of a field of
    /// counts.
    pub fn enter_scores(
        &mut self,
        scores: &[Sides<Option<EnteredValue>>],
    ) -> Result<(), ScoresRefused> {
        let root = &self.template.root;
        // where each score goes: the path of its part and its field, none for a part without one;
        // of every part there is a score for, not only those the view shows yet
        let places: Vec<Option<(Vec<usize>, &FieldSpec)>> = match root.fields.first() {
            Some(field) => vec![Some((Vec::new(), field))],
            None => (0..scores.len())
                .map_while(|index| {
                    let level = root.level_of_part(index)?;
                    Some(level.fields.first().map(|field| (vec![index], field)))
                })
                .collect(),
        };
        let scored = places.iter().take_while(|place| place.is_some()).count();
        if scores.len() > scored {
            return Err(ScoresRefused::TooMany(scored));
        }
        let Some(entries) = places
            .into_iter()
            .zip(scores)
            .map(|(place, score)| {
                let (path, field) = place.expect("a score of a part with a field");
                // `None` if the value does not fit the field, `Some(None)` for no value
                let fit = |value: Option<EnteredValue>| match value {
                    Some(value) => of_kind(value, field.kind).map(Some),
                    None => Some(None),
                };
                let (a, b) = (fit(score.a)?, fit(score.b)?);
                Some((path, field.key.clone(), Sides::new(a, b)))
            })
            .collect::<Option<Vec<_>>>()
        else {
            return Err(ScoresRefused::NotWhole);
        };
        self.root = Entry::default();
        self.forfeit = None;
        for (path, key, score) in entries {
            self.set_value(path.as_slice(), &key, Team::A, score.a);
            self.set_value(&path, &key, Team::B, score.b);
        }
        Ok(())
    }

    /// What is entered of the match in one row, if its result takes no more than a row: if the
    /// match has a single field and no parts, e.g. its score, or else no field of its own and parts
    /// of one level with a single field and no parts of their own, e.g. the score of each game of a
    /// best of. A match decided by its winner alone takes none, and neither does one of parts of
    /// several levels, e.g. the rubbers of a fixture, nor one with more entered than values, e.g. a
    /// result chosen by hand, of a result edited, or a forfeit.
    ///
    /// What the row enters goes into this form as [`enter`](Self::enter) or
    /// [`set_value`](Self::set_value) do; a result is never chosen there, so the form is reported
    /// as it suggests.
    pub fn quick_entry(&self) -> Option<QuickEntry> {
        if !self.root.has_only_values() || self.forfeit.is_some() {
            return None;
        }
        let level = &self.template.root;
        let mut root = self.view().root;
        let fields: Vec<QuickField> = match (&level.parts, level.fields.len()) {
            (Parts::None, 1) => std::mem::take(&mut root.fields)
                .into_iter()
                .map(|field| QuickField {
                    path: Vec::new(),
                    part: None,
                    field,
                })
                .collect(),
            (Parts::Same { level, .. }, 0)
                if level.fields.len() == 1 && matches!(level.parts, Parts::None) =>
            {
                std::mem::take(&mut root.parts)
                    .into_iter()
                    .enumerate()
                    .flat_map(|(index, part)| {
                        let name = part.name;
                        part.fields.into_iter().map(move |field| QuickField {
                            path: part.path.clone(),
                            part: Some((name.clone(), index + 1)),
                            field,
                        })
                    })
                    .collect()
            }
            _ => return None,
        };
        let issues = said_once(fields.iter().flat_map(|quick| &quick.field.issues));
        let warnings = said_once(
            fields
                .iter()
                .flat_map(|quick| &quick.field.warnings)
                .chain(&root.warnings),
        );
        Some(QuickEntry {
            match_format: plugin_factory::id_of(&*self.format),
            fields,
            result: root.result,
            parts_won: root.parts_won,
            issues,
            warnings,
        })
    }

    /// Chooses `result` for the part at `path` by hand, or follows what its values and parts
    /// suggest again, with `None`.
    ///
    /// # Panics
    /// Panics if `path` is no path of a part of the [view](Self::view).
    pub fn choose(&mut self, path: &[usize], result: Option<MatchResult>) {
        self.root.at(&self.template.root, path).chosen = result;
    }

    /// Whether a result was chosen by hand for any part.
    pub fn is_chosen(&self) -> bool {
        self.root.is_chosen()
    }

    /// Follows what the values and parts suggest again, for every part.
    pub fn follow_suggestions(&mut self) {
        self.root.follow_suggestions();
    }

    /// Decides the match by `forfeit`, without anything entered for it reported, which stays for
    /// a forfeit taken back with `None`.
    ///
    /// # Panics
    /// Panics if the form does not [offer](ResultView::forfeits) `forfeit`.
    pub fn set_forfeit(&mut self, forfeit: Option<Forfeit>) {
        assert!(
            forfeit != Some(Forfeit::Both) || self.double_forfeits,
            "a forfeit the form offers"
        );
        self.forfeit = forfeit;
    }

    /// Says why the part at `path` was decided, if not in the usual way.
    ///
    /// # Panics
    /// Panics if `path` is no path of a part of the [view](Self::view).
    pub fn set_reason(&mut self, path: &[usize], reason: Option<ResultReason>) {
        self.root.at(&self.template.root, path).reason = reason;
    }

    /// The result of the match: that of its forfeit, or else the one the [view](Self::view) shows,
    /// `None` while neither chosen nor suggested.
    pub fn result(&self) -> Option<MatchResult> {
        match self.forfeit {
            Some(forfeit) => Some(forfeit.result()),
            None => self.view().root.result,
        }
    }

    /// Whether anything typed into the form was not taken, see [`Self::enter`].
    pub(crate) fn has_rejected(&self) -> bool {
        self.root.has_rejected()
    }

    /// The level of the part at `path`.
    ///
    /// # Panics
    /// Panics if `path` is no path of a part of the [view](Self::view).
    fn level(&self, path: &[usize]) -> &Level {
        path.iter().fold(&self.template.root, |level, &index| {
            level
                .level_of_part(index)
                .expect("a path of a part of the view")
        })
    }

    pub fn view(&self) -> ResultView {
        let mut forfeits = vec![Forfeit::By(Team::A), Forfeit::By(Team::B)];
        if self.double_forfeits {
            forfeits.push(Forfeit::Both);
        }
        ResultView {
            match_format: plugin_factory::id_of(&*self.format),
            root: self
                .part_view(&self.template.root, &self.root, Vec::new())
                .0,
            forfeit: self.forfeit,
            forfeits,
        }
    }

    /// Whether `other` enters what this form does, e.g. to tell whether a refusal of one still
    /// holds for the other.
    pub fn enters_as(&self, other: &ResultForm) -> bool {
        self.report().is_entered_as(&other.report())
    }

    /// The match as entered, with its decision, if it says or suggests one, the parts after the
    /// last one with anything entered left out, or else decided by its forfeit alone: what is
    /// reported.
    pub(crate) fn report(&self) -> Part {
        match self.forfeit {
            Some(forfeit) => Part::new().with_decision(forfeit.decision()),
            None => {
                self.part_view(&self.template.root, &self.root, Vec::new())
                    .1
            }
        }
    }

    /// The view of the part `entry` makes up at `level`, at `path`, with that part.
    fn part_view(&self, level: &Level, entry: &Entry, path: Vec<usize>) -> (PartView, Part) {
        let entered = entry
            .parts
            .iter()
            .rposition(|part| !part.is_empty())
            .map_or(0, |last| last + 1);
        let empty = Entry::default();
        // the view and the part of the part at `index`, also if nothing was entered for it
        let child_at = |index: usize| {
            let child_level = level.level_of_part(index).expect("a part of the template");
            let mut child_path = path.clone();
            child_path.push(index);
            let child = entry.parts.get(index).unwrap_or(&empty);
            self.part_view(child_level, child, child_path)
        };
        // the parts shown, the only ones built, as a level may take many: of parts at the same
        // level, the fewest that may decide the part and those up to the last one entered
        let shown = match &level.parts {
            Parts::None => 0,
            Parts::Same { min, max, .. } => entered.max(*min as usize).min(*max as usize),
            Parts::Each(levels) => levels.len(),
        };
        let (mut views, mut children): (Vec<_>, Vec<_>) = (0..shown).map(&child_at).unzip();
        children.truncate(entered);
        let mut part = Part::new();
        for (key, values) in entry.values.iter() {
            part = part.with_value(key.clone(), *values);
        }
        // only the match itself may be kept from a draw by the format of its phase
        let draws = self.draws || !path.is_empty();
        let takes = |result: &MatchResult| draws || *result != MatchResult::Draw;
        let mut warnings = Vec::new();
        // whether the parts before the last one entered already decided the part
        if let Some((_, before)) = children.split_last()
            && matches!(level.parts, Parts::Same { .. })
        {
            let decided = before.iter().cloned().fold(part.clone(), Part::with_part);
            if self
                .format
                .suggest(level, &decided)
                .is_some_and(|result| takes(&result))
            {
                warnings.push(match view::parts_won_of(level, &decided) {
                    Some(won) => Text::new("warning-more-than-decided-at")
                        .with("a", won.a)
                        .with("b", won.b),
                    None => Text::new("warning-more-than-decided"),
                });
            }
        }
        for child in children {
            part = part.with_part(child);
        }
        let says = self.format.suggest(level, &part);
        let suggested = says.filter(takes);
        if says != suggested && entry.chosen.is_none() {
            warnings.push(Text::new("warning-needs-winner"));
        }
        let parts_won = view::parts_won_of(level, &part);
        let result = entry.chosen.or(suggested);
        // and one more while each of them is decided but the part is not
        if let Parts::Same { max, .. } = level.parts
            && result.is_none()
            && shown < max as usize
            && views.iter().all(|view| view.result.is_some())
        {
            views.push(child_at(shown).0);
        }
        if let (Some(chosen), Some(suggested)) = (entry.chosen, suggested)
            && chosen != suggested
        {
            warnings.push(Text::new("warning-result-disagrees"));
        }
        if let Some(result) = result {
            let decision = Decision::new(result);
            part = part.with_decision(match &entry.reason {
                Some(reason) => decision.with_reason(reason.clone()),
                None => decision,
            });
        }
        let view = PartView {
            path,
            name: level.name.clone(),
            fields: level
                .fields
                .iter()
                .map(|field| field_view(field, &entry.values, &entry.rejected))
                .collect(),
            result,
            suggested,
            chosen: entry.chosen.is_some(),
            draws,
            parts_won,
            needs_choice: level.fields.is_empty() && matches!(level.parts, Parts::None),
            reasons: level
                .reasons
                .iter()
                .map(|spec| (spec.reason.clone(), spec.label.clone()))
                .collect(),
            reason: entry.reason.clone(),
            warnings,
            parts: views,
        };
        (view, part)
    }
}

/// Why a match does not take scores entered, see [`ResultForm::enter_scores`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoresRefused {
    /// They are more than the match takes, which is this many, e.g. the games of a best of; none
    /// for a match decided by its winner alone.
    TooMany(usize),
    /// A decimal is of a score of whole numbers.
    NotWhole,
}

/// The score `word` says: the numbers of both sides, side A's first, joined by a `-`, a `:` or an
/// en dash, as [`Translator::scores`](crate::i18n::Translator::scores) joins them, e.g. `21-17`,
/// `21:17` or `21–17`. Each is a whole number, a count (so at most 65535), or one with a
/// fraction, a decimal, e.g. `9.5-10` or `9,5–10`, written as `language` writes numbers or with
/// the other decimal separator.
pub fn read_score(word: &str, language: Language) -> Option<Sides<EnteredValue>> {
    let (a, b) = word.split_once(['-', ':', '–'])?;
    Some(Sides::new(
        read_number(a, language)?,
        read_number(b, language)?,
    ))
}

/// The number `text` is: a count if whole, else a decimal, see [`read_score`].
fn read_number(text: &str, language: Language) -> Option<EnteredValue> {
    let typed = number::read(text, language, false)?;
    match typed.fraction {
        None => typed.whole.parse().ok().map(EnteredValue::Count),
        Some(_) => typed.plain().parse().ok().map(EnteredValue::Decimal),
    }
}

/// `value` as a value of `kind`: a count as a decimal of its number, a decimal as a count only if
/// it is a whole number.
fn of_kind(value: EnteredValue, kind: ValueKind) -> Option<EnteredValue> {
    match (value, kind) {
        (EnteredValue::Count(count), ValueKind::Decimal) => {
            Some(EnteredValue::Decimal(Score::from(u32::from(count))))
        }
        (EnteredValue::Decimal(decimal), ValueKind::Count) => {
            let number = decimal.get();
            (number.fract() == 0.0 && (0.0..=f64::from(u16::MAX)).contains(&number))
                .then_some(EnteredValue::Count(number as u16))
        }
        (value, _) => Some(value),
    }
}

/// What `entered`, as an operator typed it, is in a field of `kind`, see [`ResultForm::enter`]:
/// `None` if nothing, else its value, or why it is none.
fn read(entered: &str, kind: ValueKind, language: Language) -> Result<Option<EnteredValue>, Text> {
    if entered.trim().is_empty() {
        return Ok(None);
    }
    let out_of_range = || with_range(Text::new("issue-out-of-range"), range_of(kind));
    match typed_number(entered, language) {
        Ok(number) => of_kind(EnteredValue::Decimal(Score::new(number)), kind)
            .map(Some)
            .ok_or_else(out_of_range),
        Err(NotTaken::OutOfRange) => Err(out_of_range()),
        Err(NotTaken::NoNumber) => {
            Err(Text::new("issue-not-a-number").with("entered", entered.trim()))
        }
    }
}

/// The numbers a field of `kind` takes.
fn range_of(kind: ValueKind) -> NumberRange {
    match kind {
        ValueKind::Count => NumberRange::Integer(IntegerRange::new(0, u16::MAX.into())),
        ValueKind::Decimal => NumberRange::Decimal(DecimalRange::ALL),
    }
}

/// Each of `texts` once, in the order they first come in.
fn said_once<'a>(texts: impl IntoIterator<Item = &'a Text>) -> Vec<Text> {
    let mut once: Vec<Text> = Vec::new();
    for text in texts {
        if !once.contains(text) {
            once.push(text.clone());
        }
    }
    once
}

/// The view of `field`, with its values among `values` and what was typed for it and not taken
/// among `rejected`, warning of a score unlike one the winner of the part usually has.
fn field_view(
    field: &FieldSpec,
    values: &Values,
    rejected: &Rejections<(FieldKey, Team)>,
) -> FieldView {
    let values = values.get(&field.key).copied().unwrap_or_default();
    let rejected_of = |team: Team| rejected.get(&(field.key.clone(), team));
    let typed = Sides::new(rejected_of(Team::A), rejected_of(Team::B));
    let entered = Sides::new(
        typed.a.map(|rejected| rejected.entered.clone()),
        typed.b.map(|rejected| rejected.entered.clone()),
    );
    let issues = said_once(
        [typed.a, typed.b]
            .into_iter()
            .flatten()
            .map(|rejected| &rejected.problem),
    );
    let warnings = match (field.hints.winning_score, values.a, values.b) {
        (Some(winning), Some(EnteredValue::Count(a)), Some(EnteredValue::Count(b))) => {
            winning_score_warning(winning, a.max(b), a.min(b))
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    };
    FieldView {
        key: field.key.clone(),
        label: field.label.clone(),
        kind: field.kind,
        values,
        entered,
        issues,
        warnings,
    }
}

/// The warning of a score of `high` to `low` in a part usually won with `winning`, or more than
/// it, then by one or two, if it is no such score.
fn winning_score_warning(winning: u16, high: u16, low: u16) -> Option<Text> {
    let lead = high - low;
    if high < winning {
        Some(Text::new("warning-below-winning-score").with("winning", u32::from(winning)))
    } else if (high > winning && !(1..=2).contains(&lead)) || lead == 0 {
        Some(Text::new("warning-winning-lead").with("winning", u32::from(winning)))
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
