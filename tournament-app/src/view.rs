//! What a [`Session`](crate::session::Session) hands a screen to show: plain data, laid out by the
//! GUI.

use std::num::NonZeroU32;

use tournament_engine::{
    Absence, AbsenceKind, Decision, Division, EnteredValue, EntrantId, Match, MatchId, MatchResult,
    Part, PhaseId, Score, Sides, Source, SourceOf, Timestamp,
    plugins::{
        Phrase,
        draw::DivisionOrder,
        match_format::{Level, Parts},
        metrics_calculator::Cell,
        phase_format::{Length, Stage},
    },
    vec1::Vec1,
};
use unicode_normalization::{UnicodeNormalization as _, char::is_combining_mark};

use crate::{
    error::{ReportEnteredError, StartError},
    i18n::Text,
    people::Rating,
};

/// An entrant as a screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntrantRow {
    pub id: EntrantId,
    /// The name the entrant is shown by, `None` for an entrant of a log written elsewhere that came
    /// without one.
    pub name: Option<String>,
    /// How strong the entrant is rated, see [`Session::set_rating`].
    ///
    /// [`Session::set_rating`]: crate::session::Session::set_rating
    pub rating: Option<Rating>,
}

/// A plugin as a list of them shows it, e.g. a format a phase can be played in; its texts are
/// translated by its id, see [`PluginText`](crate::i18n::PluginText).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Plugin {
    /// Its id; that of a format is what
    /// [`Session::phase_draft`](crate::session::Session::phase_draft) takes.
    pub id: &'static str,
    /// The label in English.
    pub label: &'static str,
    /// What is said about it in English.
    pub description: Option<&'static str>,
}

/// How long a phase takes with the entrants entered, see
/// [`Session::scale`](crate::session::Session::scale).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scale {
    /// The entrants it takes, each member of a team counted, see
    /// [`Session::entrants_taken`](crate::session::Session::entrants_taken).
    pub entrants: usize,
    /// The teams it forms of them, as many as entrants where everyone plays on their own.
    pub teams: usize,
    /// The rounds and matches of all its divisions together.
    pub length: Length,
}

impl Scale {
    /// The rounds above which [`Self::warning`] warns.
    pub const MOST_ROUNDS: usize = 50;

    /// That the phase may take more than [`Self::MOST_ROUNDS`] rounds, e.g. a round robin of
    /// hundreds of entrants, which may not be meant; a competition that big is slow to save.
    pub fn warning(&self) -> Option<Text> {
        let rounds = self.length.rounds.max;
        (rounds > Self::MOST_ROUNDS).then(|| Text::new("warning-many-rounds").with("count", rounds))
    }
}

/// Every plugin a phase can be configured with, by what it is, e.g. for a help explaining them,
/// see [`Session::glossary`](crate::session::Session::glossary). Each list is in the order of the
/// ids.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Glossary {
    pub formats: Vec<Plugin>,
    /// The criteria the standings can be ordered by.
    pub criteria: Vec<Plugin>,
    /// The metrics calculated from the results.
    pub metrics: Vec<Plugin>,
}

/// The record of a division of a phase of several, round by round, as its card shows it, see
/// [`Session::division_rounds`](crate::session::Session::division_rounds).
#[derive(Debug)]
pub struct DivisionRounds {
    /// Every round, in order.
    pub rounds: Vec<RecordedRound>,
    /// The first round with a match without a result, or else the last.
    pub current: NonZeroU32,
    /// The round to pair now, if any, see
    /// [`Session::rounds_to_pair`](crate::session::Session::rounds_to_pair).
    pub to_pair: Option<RoundToPair>,
    /// The round that can be unpaired now, if any, see
    /// [`Session::rounds_to_unpair`](crate::session::Session::rounds_to_unpair).
    pub to_unpair: Option<RoundOf>,
    /// The current round, if its matches can be changed by hand, see
    /// [`Session::rounds_to_change`](crate::session::Session::rounds_to_change).
    pub to_change: Option<RoundOf>,
    /// Whether a match shown is of a stage.
    pub with_stage: bool,
}

/// A round of a division's record.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecordedRound {
    pub summary: RoundSummary,
    /// Whether the round is folded to a line: it comes after the current round and none of its
    /// matches has a result yet.
    pub folded: bool,
    /// Its matches, as [`Round::matches`]; [`ListedMatch::next_open`] goes on through the rounds
    /// that follow it, then from the first.
    pub matches: Vec<ListedMatch>,
    pub byes: Vec<ByeRow>,
}

/// The matches of a started phase as a list of rounds shows them, see
/// [`Session::rounds_view`](crate::session::Session::rounds_view).
#[derive(Debug)]
pub struct RoundsView {
    /// Every round, in order, see [`Session::rounds`](crate::session::Session::rounds).
    pub rounds: Vec<RoundSummary>,
    /// The rounds to pair now, of the divisions shown, see
    /// [`Session::rounds_to_pair`](crate::session::Session::rounds_to_pair).
    pub to_pair: Vec<RoundToPair>,
    /// The rounds that can be unpaired now, of the divisions shown, where that is the round shown,
    /// or one that no pairing was found for, after the last, which is shown; see
    /// [`Session::rounds_to_unpair`](crate::session::Session::rounds_to_unpair).
    pub to_unpair: Vec<RoundOf>,
    /// The round shown of each division shown whose matches can be changed by hand, see
    /// [`Session::rounds_to_change`](crate::session::Session::rounds_to_change).
    pub to_change: Vec<RoundOf>,
    /// The round shown when the operator chose none: the first with a match without a result, or
    /// else the last.
    pub current: NonZeroU32,
    /// The round chosen if it still exists, else [`Self::current`].
    pub shown: NonZeroU32,
    /// The rounds before and after the one shown, if any.
    pub previous: Option<NonZeroU32>,
    pub next: Option<NonZeroU32>,
    /// Whether a match may end in a [`MatchResult::Draw`].
    pub draws: bool,
    /// Whether a match of [`Self::current`] enters more than who won, e.g. a score.
    pub scores: bool,
    /// Whether every match has a result, so that nothing is left to enter until one is reopened.
    pub finished: bool,
    /// The entry of a result typed, if it holds more than spaces while [`Self::finished`] is
    /// not; the matches shown are then those it found.
    pub entry: Option<TypedEntry>,
    /// The matches shown: those the entry found, else those of [`Self::shown`], in order.
    pub matches: Vec<ListedMatch>,
    /// The byes of the round shown; none while the entry is shown.
    pub byes: Vec<ByeRow>,
    /// Whether the matches shown are of several rounds, so that each names its own.
    pub with_round: bool,
    /// Whether a match shown is of a stage.
    pub with_stage: bool,
}

impl RoundsView {
    /// The summary of the round shown, whatever the entry found.
    pub fn shown_round(&self) -> Option<&RoundSummary> {
        self.rounds
            .iter()
            .find(|summary| summary.round == self.shown)
    }
}

/// A result typed, as a list of rounds shows it.
#[derive(Debug)]
pub struct TypedEntry {
    /// What was typed, without spaces around it.
    pub text: String,
    /// The match whose result it says, with that result, or why it reports none, see
    /// [`Entered::report`].
    pub report: Result<MatchRow, ReportEnteredError>,
    /// What looks wrong about that result, see [`Entered::warnings`].
    pub warnings: Vec<Text>,
}

/// A match in a list of matches.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ListedMatch {
    pub row: MatchRow,
    /// For a match without a result, the next one listed without a result, after it or else
    /// before it, where the operator goes on once its result is reported; `None` if it has a
    /// result or is the only one without.
    pub next_open: Option<MatchId>,
    /// Where it is played, if a round is played at once, see
    /// [`Session::set_round_at_once`](crate::session::Session::set_round_at_once): the first match
    /// of a round at the first board, which is the top pairing where the format has one.
    pub board: Option<Board>,
}

/// The board a match of a round played at once is played at.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Board {
    /// The place of this name: the first board is the first of
    /// [`Session::places`](crate::session::Session::places), and so on.
    Place(String),
    /// The board of this number, from 1, beyond the places listed.
    Number(usize),
}

/// A round of the phase as a list of rounds shows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoundSummary {
    pub round: NonZeroU32,
    /// The matches scheduled in the round.
    pub matches: usize,
    /// Those of [`Self::matches`] without a result.
    pub open: usize,
    /// The stage every match of the round belongs to, which names the round, e.g. the
    /// semifinals; `None` if they belong to several, or to none.
    pub stage: Option<StageName>,
    /// Where no one stage names the round, the stages its matches and byes belong to, in the order
    /// they first appear, e.g. a round of a double elimination playing round 2 of the winner
    /// bracket and round 1 of the loser bracket; empty if one belongs to none.
    pub stages: Vec<StageName>,
}

/// The matches and byes of a round.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Round {
    pub round: NonZeroU32,
    /// By number, or by board where a round is played at once.
    pub matches: Vec<MatchRow>,
    pub byes: Vec<ByeRow>,
    /// Whether a match of the round may end in a [`MatchResult::Draw`].
    pub draws: bool,
}

/// A match as a screen lists it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MatchRow {
    /// The phase the match is of.
    pub phase: PhaseId,
    /// The index of the division of the phase the match is of.
    pub division: usize,
    pub id: MatchId,
    /// The number of the match, unique in the competition, from 1, which never changes.
    pub number: usize,
    pub round: NonZeroU32,
    /// The stage the format names the match by, e.g. the final.
    pub stage: Option<StageName>,
    /// The entrants of the side a [`MatchResult::AWins`] is a win of.
    pub a: Vec<EntrantRow>,
    pub b: Vec<EntrantRow>,
    /// Whether side A has a role of its own, such as white in chess or playing at home, see
    /// [`Division::sides_have_roles`](tournament_engine::Division::sides_have_roles).
    pub sides_have_roles: bool,
    /// The points of each side, a team's entrants together, before the round of the match,
    /// whatever was played since; `None` in round 1, where nobody has any, and unless the format
    /// pairs each round when asked, so once every round before is finished, and the
    /// [`PointsByRound`](tournament_engine::plugins::metrics_calculator::PointsByRound) are
    /// calculated.
    pub points_before: Option<Sides<Score>>,
    pub result: Option<MatchResult>,
    /// Whether the match may end in a [`MatchResult::Draw`].
    pub draws: bool,
    /// Whether the match was decided by a forfeit, of one side or of both, without being played.
    pub forfeit: bool,
    /// Why each side lost the match by not being there, `None` for a side that did not, e.g. for
    /// both where a forfeit was reported. The result goes with the absence or withdrawal: it is not
    /// edited or reopened, but the absence changed or taken back, or the withdrawal taken back.
    pub lost_by: Sides<Option<LostBy>>,
    /// The scores of the match once finished, as entered: its own, or else those of its parts in
    /// order, e.g. the games of a best of; none if it has none. Said in the operator's language by
    /// [`Translator::scores`](crate::i18n::Translator::scores).
    pub scores: Vec<Sides<Option<EnteredValue>>>,
    /// The parts each side won once the match is finished, if it is played in parts at one level,
    /// e.g. 3–1 in games of a best of; none if no part was decided. Said with the scores by
    /// [`Translator::match_scores`](crate::i18n::Translator::match_scores).
    pub parts_won: Option<Sides<u32>>,
    /// Whether its match format enters more than who won, e.g. a score, which a
    /// [`ResultForm`](crate::result_form::ResultForm) enters.
    pub details: bool,
    /// Whether it is a catch-up of an entrant who joined late, played besides the match an
    /// entrant has in its round, see [`Match::is_catch_up`](tournament_engine::Match::is_catch_up).
    pub catch_up: bool,
    /// Whether it is played now: started
    /// ([`Session::start_match`](crate::session::Session::start_match)) and without a result.
    pub playing: bool,
    /// The name of the place it is played at, if it is played now at one; `None` where a round is
    /// played at once, as its board says it.
    pub place: Option<String>,
}

/// Why a side lost a match by not being there. The order is that of what to say where both come
/// together, e.g. in a team: the least, an absence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LostBy {
    /// It is [absent](AbsenceRow) from the round.
    Absence,
    /// It withdrew, see [`Session::withdraw`](crate::session::Session::withdraw).
    Withdrawal,
}

impl MatchRow {
    /// Why the match was lost by not being there, said once for both sides, see
    /// [`Self::lost_by`]; `None` if it was not.
    pub fn lost_by_either(&self) -> Option<LostBy> {
        [self.lost_by.a, self.lost_by.b].into_iter().flatten().min()
    }

    /// [`Self::parts_won`] and [`Self::scores`] with the winner's side first: side B's where it
    /// won, else side A's, e.g. for saying them after the winner's name.
    pub fn scores_winner_first(&self) -> (Option<Sides<u32>>, Vec<Sides<Option<EnteredValue>>>) {
        if self.result != Some(MatchResult::BWins) {
            return (self.parts_won, self.scores.clone());
        }
        fn swapped<T>(sides: Sides<T>) -> Sides<T> {
            Sides {
                a: sides.b,
                b: sides.a,
            }
        }
        (
            self.parts_won.map(swapped),
            self.scores.iter().copied().map(swapped).collect(),
        )
    }
}

/// What an operator typed to find entrants by their name: it finds those whose name contains it,
/// whatever the case and the accents of either. Nothing typed, or only spaces, finds every
/// entrant.
///
/// ```
/// use tournament_app::view::NameSearch;
///
/// assert!(NameSearch::new(" ali").finds_name("Alice"));
/// assert!(NameSearch::new("muller").finds_name("Müller"));
/// assert!(NameSearch::new("ZOË").finds_name("Zoe"));
/// assert!(!NameSearch::new("bob").finds_name("Alice"));
/// assert!(NameSearch::new("").finds_name("Alice"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct NameSearch {
    /// Trimmed and [folded](fold).
    text: String,
}

impl NameSearch {
    pub fn new(text: &str) -> Self {
        Self {
            text: fold(text.trim()),
        }
    }

    /// Whether nothing was typed but spaces, which finds everything.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn finds_name(&self, name: &str) -> bool {
        fold(name).contains(&self.text)
    }

    /// Whether it is all of `entrant`'s name, not just a part.
    pub fn is_name_of(&self, entrant: &EntrantRow) -> bool {
        entrant
            .name
            .as_deref()
            .is_some_and(|name| fold(name.trim()) == self.text)
    }

    /// Whether it finds `entrant`; one without a name only when nothing was typed.
    pub fn finds(&self, entrant: &EntrantRow) -> bool {
        match &entrant.name {
            Some(name) => self.finds_name(name),
            None => self.is_empty(),
        }
    }
}

/// `text` in lower case without accents: each letter split from its accents (Unicode's canonical
/// decomposition), which are dropped, e.g. `Müller` as `muller`.
fn fold(text: &str) -> String {
    text.nfd()
        .filter(|&char| !is_combining_mark(char))
        .flat_map(char::to_lowercase)
        .collect()
}

/// A team that sits out a round.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ByeRow {
    pub entrants: Vec<EntrantRow>,
    /// The kind of its absence, if it is absent from the round, else `None`: the format left it
    /// without a match.
    pub absence: Option<AbsenceKind>,
    /// Whether its absence from the round is its withdrawal, see
    /// [`Session::withdraw`](crate::session::Session::withdraw).
    pub withdrawn: bool,
    /// The stage the format names the bye by, only if the matches and byes of its round belong to
    /// more than one stage, e.g. a bye of the loser bracket in a round of the winner bracket.
    pub stage: Option<StageName>,
}

/// The stage of the phase a match or a bye belongs to, as its format names it, which is said in
/// the operator's language by [`Translator::stage`](crate::i18n::Translator::stage).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StageName {
    /// The id of the format, whose message translates the stage.
    pub format: &'static str,
    /// Shows as its name in English.
    pub stage: Stage,
}

/// What a phase shows of all its matches at once, see
/// [`Session::chart`](crate::session::Session::chart).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chart {
    /// Its [`Bracket`], e.g. of a knockout.
    Bracket,
    /// Its [`CrossTable`], e.g. of a round robin.
    CrossTable,
}

/// The bracket of a knockout phase, every pairing in it from the start, in sections of columns.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bracket {
    /// In the order they are played.
    pub sections: Vec<BracketSection>,
}

/// A part of a [`Bracket`], whose columns are drawn left to right, joined by lines.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BracketSection {
    pub part: BracketPart,
    /// In the order they are played.
    pub columns: Vec<BracketColumn>,
}

/// Which part of its bracket a [`BracketSection`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BracketPart {
    /// The knockout of a single elimination, with its match for third place below the final.
    Knockout,
    /// The winner bracket of a double elimination.
    Winners,
    /// The loser bracket of a double elimination.
    Losers,
    /// The grand final of a double elimination, and its reset.
    GrandFinal,
}

/// The pairings of a stage of a [`BracketSection`], each drawn in a row of its own, those decided
/// by a bye too, so that a column has as many pairings as the whole tree has at its stage.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BracketColumn {
    pub stage: Option<StageName>,
    /// Top to bottom, so that the winners of two neighbours that meet next are drawn either side
    /// of the pairing they meet in.
    pub pairings: Vec<BracketPairing>,
    /// A stage drawn below the pairings, in the bottom quarter of the column, apart from the lines:
    /// the match for third place below the final.
    pub below: Option<Box<BracketColumn>>,
}

/// A pairing of a [`Bracket`]: a match, once both of its sides are known.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BracketPairing {
    /// The number its match has once scheduled (see [`MatchRow::number`]), from the start, which
    /// the sides waiting for it name it by, see [`BracketEntry`]; `None` if it is never a match.
    pub number: Option<usize>,
    /// Its match, once scheduled.
    pub r#match: Option<MatchRow>,
    /// Sides A and B; a pairing against a bye is never a match, and its other side moves on.
    pub sides: [BracketEntry; 2],
    /// The line from it to the pairing its winner plays next, if that is in the next column.
    pub line_out: Option<BracketLine>,
    /// Whether a line comes in from the previous column.
    pub line_in: bool,
    /// Whether it is only played if the pairing before it ends a certain way, e.g. a grand final
    /// reset, which is not decided yet.
    pub only_if_needed: bool,
    /// Why it is never played, if it is not: then it has no lines, and its sides say nothing.
    pub unplayed: Option<Unplayed>,
}

/// Why a [`BracketPairing`] is never played, beyond a bye on one of its sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unplayed {
    /// It was only played if needed, see [`BracketPairing::only_if_needed`], and was not.
    NotNeeded,
}

/// Who takes a side of a [`BracketPairing`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BracketEntry {
    Team(Vec<EntrantRow>),
    /// Nobody, so the other side moves on without a match.
    Bye,
    /// The winner of the match of this number, not decided yet, see [`BracketPairing::number`].
    WinnerOf(usize),
    /// The loser of the match of this number, not decided yet.
    LoserOf(usize),
}

/// Where the line from a [`BracketPairing`] to the pairing its winner plays next goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BracketLine {
    /// Straight on, the next pairing taking the winner of this one alone from this column.
    Straight,
    /// Down, to meet the winner of the pairing below.
    Down,
    /// Up, to meet the winner of the pairing above.
    Up,
}

/// The matches of every two teams of a phase, as a square table with a row and a column per team.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CrossTable {
    /// In the order of the [`Standings`]; the columns are in the same order.
    pub rows: Vec<CrossRow>,
}

/// A team's row of a [`CrossTable`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CrossRow {
    pub entrants: Vec<EntrantRow>,
    /// One per column, i.e. per row of the table, in the same order: the matches of this team
    /// against that row's team, by their numbers; none against itself.
    pub cells: Vec<Vec<CrossMatch>>,
    /// The points of its byes, if a bye scored points in the division: of every row then.
    pub byes: Option<Score>,
    /// Its points, those of its results and of its byes, as the standings show them, if the
    /// phase counts points: of every row then.
    pub total: Option<Score>,
}

/// A match in a cell of a [`CrossTable`], seen from the team of the cell's row.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CrossMatch {
    pub row: MatchRow,
    /// How it ended for the team of the cell's row, once it has a result.
    pub outcome: Option<Outcome>,
    /// What the result is worth for the team of the cell's row, once it has one, if the phase
    /// counts points.
    pub points: Option<Score>,
    /// Its result at the highest level entered, the row's team first, once finished: its own
    /// score, else the parts each side won, e.g. 3–2 in games of a best of; none if it has neither.
    pub score: Option<Sides<Option<EnteredValue>>>,
}

/// How a match ended for one of its teams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

/// The standings of the phase.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Standings {
    /// The metric columns, one per calculator of the phase that offers one: first those of the
    /// metrics the phase is ranked by, in the order of its criteria, then the others in running
    /// order.
    pub columns: Vec<Column>,
    /// Best first.
    pub rows: Vec<StandingRow>,
}

/// A column of the standings: of a metric, or of a criterion of its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Column {
    /// The id of the metric the column shows, which its texts are translated by, see
    /// [`MetricText`](crate::i18n::MetricText).
    pub metric: &'static str,
    /// The id of the phase's calculator of the metric.
    pub calculator: &'static str,
    /// The header in English.
    pub header: &'static str,
    /// The metric's label in English, its whole name where the header abbreviates it.
    pub label: &'static str,
    /// What the metric counts, in English.
    pub description: Option<&'static str>,
    /// Whether a criterion of the phase ranks by its metric, or by what the column shows.
    pub ranks: bool,
    /// What the column says instead of its metric's header and label where it is a criterion's
    /// own, see [`ShownColumn::Criterion`].
    ///
    /// [`ShownColumn::Criterion`]: tournament_engine::entities::columns::ShownColumn::Criterion
    pub criterion: Option<CriterionTexts>,
}

/// The texts of the column of a criterion of its own, phrases translated as the
/// [`PluginText::Column`](crate::i18n::PluginText::Column) of the criterion.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CriterionTexts {
    /// The id of the criterion's plugin.
    pub id: &'static str,
    pub header: Phrase,
    /// Its whole name where the header abbreviates it.
    pub label: Phrase,
}

/// One line of the standings.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StandingRow {
    /// Shared by tied teams: in the standings of a division the rank there, in the overall
    /// standings of a phase the overall rank.
    pub rank: NonZeroU32,
    /// The index of the division of the row.
    pub division: usize,
    pub entrants: Vec<EntrantRow>,
    /// How many matches it has a result of, which tells one that lost every match from one that
    /// has not played yet.
    pub played: usize,
    /// One cell per column of [`Standings::columns`], `None` where the metric is not calculated.
    pub cells: Vec<Option<StandingCell>>,
    /// The medal of its place in the competition, once every match has a result, if it goes on to
    /// no other phase; never in the standings of a division side by side with others, e.g. a
    /// group, whose places in the competition are not by its ranks, nor in rows compared across
    /// them.
    pub medal: Option<Medal>,
    /// Where the row goes on to from here, as the standings are now, or went on to once that phase
    /// started, whatever its place is since a correction; `None` if no phase takes it.
    pub advances: Option<Advance>,
    /// Whether the team has withdrawn, see
    /// [`Session::withdraw`](crate::session::Session::withdraw): it ranks after the others and
    /// goes on to no other phase.
    pub withdrawn: bool,
    /// The line drawn below the row where the rows going on alike end, see [`Cut`].
    pub cut: Option<Cut>,
}

/// A line below the last of the rows that go on alike, from the row after the line before (or
/// the first): to the phase `to`, all by their place or all compared across the divisions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Cut {
    pub to: PhaseId,
    pub how: Advancing,
    /// The places in their divisions (unique ranks) of the first and the last of the rows, the
    /// same for rows compared across the divisions.
    pub from: NonZeroU32,
    pub through: NonZeroU32,
    /// The teams right after the line sharing the rank of the last row before it in its division,
    /// which the lot put after the line; none before that row played a match, when everyone is
    /// tied.
    pub below_by_lot: Vec<Vec<EntrantRow>>,
}

/// That a row of the standings goes on to the phase `to`, and how sure that is as the standings
/// are now: neither says that a place can no longer be lost while matches are left. Ties are
/// broken by lot, as the next phase takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Advance {
    pub to: PhaseId,
    pub how: Advancing,
}

/// How a row of the standings advances, see [`Advance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Advancing {
    /// Its place alone takes it there.
    ByPlace,
    /// Of parallel divisions: rows of other divisions with its place in their division go
    /// elsewhere, so what decides is the comparison across the divisions, in the end the lot.
    Compared,
}

/// The rows of one rank in parallel divisions that a cut goes through, compared across the
/// divisions, see [`Session::compared`](crate::session::Session::compared).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Compared {
    /// The rank in their divisions, e.g. 3 for the third places.
    pub rank: NonZeroU32,
    /// The columns of the metrics the phase compares across divisions by, in the order of its
    /// criteria.
    pub columns: Vec<Column>,
    /// Best first, each with its overall rank as [`StandingRow::rank`] and one cell per column.
    pub rows: Vec<StandingRow>,
}

/// A division of a phase: the phase and the index of the division, from 0, in the order the
/// phase has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DivisionRef {
    pub phase: PhaseId,
    pub division: usize,
}

impl DivisionRef {
    /// The first division of the phase `phase`, the only one of a phase of one division.
    pub fn first(phase: PhaseId) -> Self {
        Self { phase, division: 0 }
    }

    /// The letter of the division, see [`division_letter`].
    pub fn letter(&self) -> String {
        division_letter(self.division)
    }
}

/// The letter a division is known by, from its index: A, B, ..., Z, then AA, AB, ...
pub fn division_letter(index: usize) -> String {
    let mut letters = Vec::new();
    let mut rest = index + 1;
    while rest > 0 {
        rest -= 1;
        letters.push(char::from(b'A' + (rest % 26) as u8));
        rest /= 26;
    }
    letters.into_iter().rev().collect()
}

/// The matches of a phase: of all its divisions, or of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MatchesOf {
    pub phase: PhaseId,
    pub division: Option<usize>,
}

impl MatchesOf {
    /// The matches of every division of the phase `phase`.
    pub fn phase(phase: PhaseId) -> Self {
        Self {
            phase,
            division: None,
        }
    }
}

impl From<DivisionRef> for MatchesOf {
    fn from(division: DivisionRef) -> Self {
        Self {
            phase: division.phase,
            division: Some(division.division),
        }
    }
}

/// The matches of the competition a screen shows: of every phase, of one, or of one division of
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    Competition,
    Phase(PhaseId),
    Division(DivisionRef),
}

impl From<MatchesOf> for Scope {
    fn from(of: MatchesOf) -> Self {
        match of.division {
            None => Self::Phase(of.phase),
            Some(division) => Self::Division(DivisionRef {
                phase: of.phase,
                division,
            }),
        }
    }
}

impl Scope {
    /// Whether the phase `phase` is in it.
    pub fn has_phase(self, phase: PhaseId) -> bool {
        match self {
            Self::Competition => true,
            Self::Phase(of) => of == phase,
            Self::Division(of) => of.phase == phase,
        }
    }

    /// Whether the division `division` is in it.
    pub fn has_division(self, division: DivisionRef) -> bool {
        match self {
            Self::Division(of) => of == division,
            _ => self.has_phase(division.phase),
        }
    }
}

/// What is set up of a competition for its start, see
/// [`Session::checklist`](crate::session::Session::checklist).
#[derive(Debug)]
pub struct Checklist {
    /// How many entrants it has.
    pub entrants: usize,
    /// How many of them have a rating.
    pub rated: usize,
    /// How many phases it is played in.
    pub phases: usize,
    /// Why it cannot start yet; `None` once it can.
    pub refusal: Option<StartError>,
}

impl Checklist {
    /// Whether it has the entrants a start needs at least: two.
    pub fn has_entrants(&self) -> bool {
        self.entrants >= 2
    }

    /// Whether how it is played is chosen: a phase starts with it.
    pub fn is_played(&self) -> bool {
        self.phases > 0 && !matches!(self.refusal, Some(StartError::NoPhase(_)))
    }
}

/// The matches to play in a part of the competition, as the floor shows them, see
/// [`Session::floor`](crate::session::Session::floor).
#[derive(Debug)]
pub struct Floor {
    /// What the phases need of the operator now, phase by phase: a round to pair, a phase to
    /// start.
    pub due: Vec<Due>,
    /// The matches played now, in the order of the places, those at no place last, each with the
    /// next one listed among them.
    pub playing: Vec<PlayingMatch>,
    /// The names of the places open without a match, in their order, whatever part of the
    /// competition the floor shows.
    pub free: Vec<String>,
    /// The first of the other matches without a result, as many as asked for, in the order of
    /// play.
    pub upcoming: Vec<UpcomingMatch>,
    /// How many there are in all, and how many of them are ready.
    pub open_count: usize,
    pub ready_count: usize,
    /// The first of the matches of brackets still to come, by number, after all of
    /// [`Self::upcoming`], and how many there are in all.
    pub to_come: Vec<MatchToCome>,
    pub to_come_count: usize,
    /// The entry of a result typed, if it holds more than spaces; [`Self::found`] are then the
    /// matches it found.
    pub entry: Option<TypedEntry>,
    pub found: Vec<ListedMatch>,
    /// Whether a match shown may end in a [`MatchResult::Draw`], or enters more than who won,
    /// e.g. a score, which the entry of results typed takes too.
    pub draws: bool,
    pub scores: bool,
    /// Whether matches of several phases can be shown, so that each names its phase.
    pub several_phases: bool,
}

/// What a phase needs of the operator before its matches go on, see [`Floor::due`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Due {
    /// A round to pair, see [`Session::pair_round`](crate::session::Session::pair_round).
    Pair(RoundToPair),
    /// The phase can start, see [`Session::start_phase`](crate::session::Session::start_phase).
    Start(PhaseId),
}

/// A match played now, at the place its row names, if any, see [`Floor::playing`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayingMatch {
    pub listed: ListedMatch,
    /// When it was started, by the clock of the device that did, wherever it moved since; `None` if
    /// not recorded.
    pub since: Option<Timestamp>,
}

/// A match without a result that is not started, among those to play next, see
/// [`Session::floor`](crate::session::Session::floor).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UpcomingMatch {
    pub row: MatchRow,
    /// See [`ListedMatch::board`].
    pub board: Option<Board>,
    pub turn: Turn,
}

/// A match of a bracket not scheduled yet, since a side of it is not decided.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MatchToCome {
    pub phase: PhaseId,
    /// The index of its division in the phase.
    pub division: usize,
    pub number: usize,
    pub stage: Option<StageName>,
    /// Sides A and B, neither a [`BracketEntry::Bye`].
    pub sides: [BracketEntry; 2],
    /// See [`BracketPairing::only_if_needed`].
    pub only_if_needed: bool,
    /// The numbers of the matches to be decided first, ascending: those its sides come from, or,
    /// where both are known already, those that still hold it up.
    pub after: Vec<usize>,
}

/// Whether a match can be played now, see [`Session::floor`](crate::session::Session::floor).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Turn {
    Ready {
        /// The most matches a player of it has left to play in the division, this one included,
        /// where that puts it before others: where another ready match has fewer.
        left: Option<MatchesLeft>,
        /// The ready match to go on with once its result is reported: the next one listed, or
        /// else the first; `None` if there is no other.
        next_ready: Option<MatchId>,
    },
    /// Players of it have another match to play first: the numbers of those, ascending.
    OutOfTurn { after: Vec<usize> },
    /// These players of it play now, each with the number of their match.
    Blocked(Vec<(EntrantRow, usize)>),
}

/// The matches the players of a side have left to play, see [`Turn::Ready`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MatchesLeft {
    /// The side of the player with the most, by its entrants; `None` where both sides have one
    /// with as many.
    pub team: Option<Vec<EntrantRow>>,
    pub matches: usize,
    /// Whether they may be fewer, since rounds not scheduled yet count, which e.g. the loser of a
    /// knockout does not play.
    pub at_most: bool,
}

/// What a phase is called: the name it was given, or else its number and the label of its
/// format, e.g. "2 · Single elimination", as
/// [`Translator::phase_name`](crate::i18n::Translator::phase_name) says it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PhaseName {
    /// The place of the phase among the phases, from 1.
    pub number: usize,
    pub name: Option<String>,
    /// The id and English label of the format of the phase.
    pub format: Plugin,
}

/// A phase as the list of phases shows it, see
/// [`Session::phases`](crate::session::Session::phases).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PhaseOverview {
    pub id: PhaseId,
    pub name: PhaseName,
    /// Where its entrants come from, in order.
    pub sources: Vec<SourceRow>,
    pub state: PhaseState,
    /// How many divisions it is configured with; it starts fewer where its field is too small to
    /// give each the entrants its format needs.
    pub configured_divisions: usize,
    /// How its divisions stand to each other: parallel groups, or levels such as knockouts A/B/C.
    pub order: DivisionOrder,
    /// Its divisions, none before it is started.
    pub divisions: Vec<DivisionOverview>,
}

/// A source of a phase: the places `from..=to` of the registration or of a phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceRow {
    /// The phase it takes places of, `None` for the registration.
    pub phase: Option<PhaseId>,
    pub from: NonZeroU32,
    /// To the last place if `None`.
    pub to: Option<NonZeroU32>,
}

impl SourceRow {
    /// The row of `source`.
    pub fn of(source: &Source) -> Self {
        Self {
            phase: match source.of() {
                SourceOf::Registration => None,
                SourceOf::Phase(id) => Some(id),
            },
            from: source.from(),
            to: source.to(),
        }
    }

    /// What it says, e.g. "places 1–4 of Group phase", the phases named by `name_of`; `None` if
    /// that does not know the phase.
    pub fn text<'a>(&self, name_of: impl Fn(PhaseId) -> Option<&'a PhaseName>) -> Option<Text> {
        let (from, to) = (self.from, self.to);
        let everyone = from.get() == 1 && to.is_none();
        Some(match self.phase {
            None => match to {
                _ if everyone => Text::new("everyone-registered"),
                Some(to) => Text::new("registration-places")
                    .with("from", from)
                    .with("to", to),
                None => Text::new("registration-places-from").with("from", from),
            },
            Some(id) => {
                let name = name_of(id)?;
                let text = match to {
                    _ if everyone => Text::new("every-place-of"),
                    Some(to) => Text::new("places-of").with("from", from).with("to", to),
                    None => Text::new("places-from-of").with("from", from),
                };
                text.with("phase", name.clone())
            }
        })
    }
}

/// Where a phase is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PhaseState {
    /// Not started: waiting for the phases it takes entrants from that are not finished, or, if
    /// none, it can start now, or with the competition if it takes entrants from the registration
    /// alone.
    NotStarted {
        waiting_for: Vec<SourceProgress>,
    },
    Running,
    /// Every match has a result; the phases that can start now, taking entrants from it.
    Finished {
        can_start: Vec<PhaseId>,
    },
}

/// A phase another one waits for, with what it has left to play.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceProgress {
    pub phase: PhaseId,
    pub open: Open,
}

/// What a phase not finished has left to play.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Open {
    /// It has not started.
    NotStarted,
    /// It has several divisions, ordered so: those with something left, each by its index with
    /// what it has left, in the order of the divisions.
    Divisions {
        order: DivisionOrder,
        open: Vec<(usize, Left)>,
    },
    /// It has one division: its matches scheduled without a result, by number.
    Matches(Vec<OpenMatch>),
    /// It has one division, whose every match is finished, and the round it pairs next when
    /// asked, see [`Session::pair_round`](crate::session::Session::pair_round).
    Round(NonZeroU32),
}

/// What a division of a phase not finished has left to play, see [`Open::Divisions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Left {
    /// This many matches scheduled without a result.
    Matches(usize),
    /// Every match is finished, and it pairs this round next when asked.
    Round(NonZeroU32),
}

/// A match scheduled without a result, see [`Open::Matches`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OpenMatch {
    /// The number of the match, see [`MatchRow::number`].
    pub number: usize,
    /// The stage the format names the match by, e.g. the final.
    pub stage: Option<StageName>,
}

/// A division of a phase, as the list of phases shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DivisionOverview {
    pub division: DivisionRef,
    /// Its matches with a result.
    pub played: usize,
    /// All its matches, those still to be scheduled included as far as its format can tell, see
    /// [`Division::matches_to_come`].
    pub matches: usize,
    /// Whether it has neither a match left to play nor a round to pair.
    pub finished: bool,
}

/// Every entrant's place in the competition, see
/// [`Session::ranking`](crate::session::Session::ranking).
#[derive(Debug, Clone, PartialEq)]
pub struct CompetitionRanking {
    /// Best first, the entrants of one ranking kept together.
    pub rows: Vec<PlacedRow>,
    /// Whether every phase is finished; else the places are as things stand.
    pub is_final: bool,
    /// The phases rows wait for that wait for phases before them themselves, in the order of the
    /// phases, each with why it cannot start yet.
    pub waiting: Vec<(PhaseName, Text)>,
}

/// A row of the [`CompetitionRanking`]: entrants ranked together and their place.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlacedRow {
    /// Shared by rows placed equal.
    pub place: NonZeroU32,
    pub entrants: Vec<EntrantRow>,
    /// The phase they stopped in, i.e. the latest started phase they are in, or the phase they
    /// wait for if [`Self::waiting`].
    pub phase: PhaseId,
    /// Whether they wait for [`Self::phase`] to start, entrants of the registration it takes.
    pub waiting: bool,
    /// The medal of the place, once the ranking is final.
    pub medal: Option<Medal>,
}

/// A cell of the standings.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StandingCell {
    /// What the calculator of the column shows, said in the operator's language by
    /// [`Translator::cell`](crate::i18n::Translator::cell).
    Metric(Cell),
    /// A round of the phase, which the calculator shows as a phrase with the number `round`, e.g.
    /// that of the first loss, named by the stage of the team's match or bye in it, e.g. the final.
    Stage(StageName),
}

/// A medal of the first three ranks. Teams tied share the rank and its medal, and the next rank
/// is counted past them: two teams tied for first both win gold, and the next one bronze. No bronze
/// is won where more than three teams share third place, e.g. the losers of the quarterfinals once
/// a finalist and the loser of a semifinal have withdrawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Medal {
    Gold,
    Silver,
    Bronze,
}

impl Medal {
    /// The medal of `rank`, shared by `sharing` teams, if any.
    pub(crate) fn of(rank: NonZeroU32, sharing: usize) -> Option<Self> {
        match rank.get() {
            1 => Some(Self::Gold),
            2 => Some(Self::Silver),
            3 if sharing <= 3 => Some(Self::Bronze),
            _ => None,
        }
    }
}

/// What the operator can do now. Each is true exactly when doing it would not be refused for the
/// state the competition is in; it can still fail for what is done, e.g. a duplicate name.
///
/// The default is that nothing can be done, as for a competition shown read-only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Actions {
    pub add_entrant: bool,
    pub remove_entrant: bool,
    pub rename_entrant: bool,
    /// An entrant can be rated, see [`Session::set_rating`](crate::session::Session::set_rating).
    pub rate_entrant: bool,
    pub add_phase: bool,
    /// A phase can be edited: there is one. What keeps a phase from being removed or started is
    /// said for each, see [`Session::remove_phase_refusal`] and [`Session::start_phase_refusal`].
    ///
    /// [`Session::remove_phase_refusal`]: crate::session::Session::remove_phase_refusal
    /// [`Session::start_phase_refusal`]: crate::session::Session::start_phase_refusal
    pub edit_phase: bool,
    /// The competition can start.
    pub start: bool,
    /// Some match of a started phase has no result yet.
    pub report: bool,
    pub undo: bool,
    pub redo: bool,
}

/// What a list of entrants added, see
/// [`Session::add_entrants`](crate::session::Session::add_entrants).
#[derive(Debug)]
pub struct Pasted {
    /// The entrants added, in the order of their lines.
    pub added: Vec<EntrantId>,
    /// The lines refused, in order.
    pub refused: Vec<crate::error::RefusedLine>,
}

/// What an entry of a result fits and says, see
/// [`Session::read_entered`](crate::session::Session::read_entered).
#[derive(Debug)]
pub struct Entered {
    /// The matches it fits, for a screen to show: the match of the number entered, or the open
    /// matches with an entrant of the name entered, those ready first in the order of urgency,
    /// then those waiting by number, as [`Session::floor`](crate::session::Session::floor) lists
    /// them; none where it fits none.
    pub found: Vec<MatchRow>,
    /// The match whose result it says, one of [`Self::found`], with that result; or why it
    /// reports none.
    pub report: Result<MatchRow, ReportEnteredError>,
    /// What looks wrong about the result it says, though it is reported, as a
    /// [`ResultView`](crate::result_form::ResultView) warns of it, e.g. a game entered after the
    /// match was decided; none where it reports none.
    pub warnings: Vec<Text>,
}

/// What reporting a result led to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reported {
    /// The match, with the result reported.
    pub row: MatchRow,
    /// The matches the result made the format schedule.
    pub new_matches: usize,
    /// Whether the result finished the phase of the match.
    pub finished_phase: bool,
    /// Once the competition ranking is final, who is placed first, as
    /// [`Session::competition_winners`](crate::session::Session::competition_winners) says;
    /// `None` before.
    pub winners: Option<Vec<Vec<EntrantRow>>>,
    /// The round the division of the match can pair now, if the result finished the round before
    /// it, see [`Session::rounds_to_pair`](crate::session::Session::rounds_to_pair).
    pub to_pair: Option<NonZeroU32>,
    /// Where the teams of the match go in its bracket, if its format plays one (see
    /// [`Session::bracket`](crate::session::Session::bracket)): the winner first, then the loser;
    /// nothing for a double forfeit.
    pub moves: Vec<BracketMove>,
    /// Whether the competition has several phases, so that a place in this one is said to be of
    /// it.
    pub several_phases: bool,
    /// What the result finished of its phase short of the whole phase (see
    /// [`Self::finished_phase`]), if anything.
    pub finished: Option<Finished>,
    /// Who is placed first in the phase of the match, if the result finished it and it is played
    /// in one division, as [`Session::winners`](crate::session::Session::winners) says.
    pub phase_winners: Option<Vec<Vec<EntrantRow>>>,
}

/// Where a team of a match of a bracket goes after its result, see [`Reported::moves`]; the winner
/// of a final, going nowhere further, has none.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BracketMove {
    pub team: Vec<EntrantRow>,
    pub to: MovedTo,
}

/// Where a [`BracketMove`] leads.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MovedTo {
    /// The winner plays next at the stage, past any pairing against a bye on the way.
    Reaches(Option<StageName>),
    /// The loser plays next at the stage, in the same part of the bracket, e.g. for third place.
    PlaysNext(Option<StageName>),
    /// The loser drops into the loser bracket of a double elimination.
    DropsToLosers,
    /// The team plays no more in the bracket and has this place in its division, which the match
    /// decided: the loser of a final, both teams of the match for third place, the loser of the
    /// last round of a loser bracket, and the loser of a semifinal who has no opponent in the match
    /// for third place.
    Finishes(NonZeroU32),
    /// The loser plays no more in the bracket.
    Out,
}

/// What a result finished of its phase, short of the whole phase, see [`Reported::finished`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finished {
    /// Every match of its round in its division has a result, in a phase without a bracket, where
    /// rounds are what the operator follows.
    Round(NonZeroU32),
    /// Its division is finished (see [`Division::is_finished`]), in a phase of several divisions.
    Division,
}

/// What a start scheduled, see [`Session::start`](crate::session::Session::start) and
/// [`Session::start_phase`](crate::session::Session::start_phase).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Started {
    /// The matches to play, without those decided at once, e.g. by an absence.
    pub matches: usize,
    /// Whether round 1 of a phase started is still to be paired, see
    /// [`Session::rounds_to_pair`](crate::session::Session::rounds_to_pair).
    pub to_pair: bool,
}

/// The view of a started phase that shows best what it is about, which a GUI opens when the phase
/// starts, see [`Session::opening_view`](crate::session::Session::opening_view).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpeningView {
    /// Its bracket: its format hands one out.
    Bracket,
    /// Its cross table: each match is played by two teams that stay the same, e.g. a round robin,
    /// and its format schedules on its own.
    CrossTable,
    /// Its rounds, at the current one, otherwise: e.g. a format pairing round by round, whose
    /// first round is what was drawn, or teams drawn anew each round.
    Rounds,
}

/// What undoing a result led to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reopened {
    /// The match, with the result it had.
    pub row: MatchRow,
    /// The matches that were only scheduled because of the result, and are gone with it.
    pub unscheduled: usize,
}

/// What editing a result led to, see
/// [`Session::edit_report`](crate::session::Session::edit_report).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Edited {
    /// The match, with the result it was given.
    pub row: MatchRow,
}

/// An action of the operator that undo and redo walk through, as it was when it was done, e.g. so
/// that a GUI can tell what an undo undid.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Action {
    AddEntrant(EntrantRow),
    /// Several entrants added at once, e.g. a pasted list, in the order added: one action, see
    /// [`Session::add_entrants`](crate::session::Session::add_entrants).
    AddEntrants(Vec<EntrantRow>),
    RemoveEntrant(EntrantRow),
    AddPhase(PhaseName),
    /// Several phases added at once, e.g. by a template, in the order added: one action, see
    /// [`Session::save_phases`](crate::session::Session::save_phases).
    AddPhases(Vec<PhaseName>),
    EditPhase(PhaseName),
    /// Several phases changed at once, by a setting of the whole competition, in order: one
    /// action, see [`Session::set_match_format`](crate::session::Session::set_match_format).
    EditPhases(Vec<PhaseName>),
    /// The phases set up anew, some changed or several removed: one action, see
    /// [`Session::save_phases`](crate::session::Session::save_phases).
    ChangePhases,
    /// A phase removed, as it was called.
    RemovePhase(PhaseName),
    /// The competition started.
    Start,
    /// A phase started on its own, see
    /// [`Session::start_phase`](crate::session::Session::start_phase).
    StartPhase(PhaseName),
    /// The start of the competition undone, see
    /// [`Session::unstart_phase`](crate::session::Session::unstart_phase).
    Unstart,
    /// The start of a phase undone, see
    /// [`Session::unstart_phase`](crate::session::Session::unstart_phase); `None` if the phase is
    /// not there any more, since another session removed it.
    UnstartPhase(Option<PhaseName>),
    /// A result reported, see [`Reported::row`].
    Report(MatchRow),
    /// The result of the match of this number undone, see
    /// [`Session::undo_report`](crate::session::Session::undo_report); `None` as for
    /// [`Self::StartMatch`].
    Reopen(Option<usize>),
    /// A result replaced, see [`Edited::row`]: the match with the result it was given; `None` as
    /// for [`Self::StartMatch`].
    EditResult(Option<MatchRow>),
    /// A team marked absent, see
    /// [`Session::mark_absent`](crate::session::Session::mark_absent).
    MarkAbsent(AbsenceRow),
    /// An absence taken back, as it was.
    TakeBackAbsence(AbsenceRow),
    /// An absence changed, see
    /// [`Session::change_absence`](crate::session::Session::change_absence): as it is now.
    ChangeAbsence(AbsenceRow),
    /// An entrant withdrawn, see [`Session::withdraw`](crate::session::Session::withdraw).
    Withdraw(EntrantRow),
    /// The withdrawal of an entrant taken back, see
    /// [`Session::reinstate`](crate::session::Session::reinstate).
    Reinstate(EntrantRow),
    /// An entrant arriving late added to a phase, see
    /// [`Session::add_late_entrant`](crate::session::Session::add_late_entrant).
    AddLateEntrant(EntrantRow),
    /// A round of a division paired, see
    /// [`Session::pair_round`](crate::session::Session::pair_round).
    PairRound(DivisionRef, NonZeroU32),
    /// The pairing of a round of a division undone, see
    /// [`Session::unpair_round`](crate::session::Session::unpair_round).
    UnpairRound(DivisionRef, NonZeroU32),
    /// The matches of a round of a division changed by hand, see
    /// [`Session::change_round`](crate::session::Session::change_round): the earliest round the
    /// change touches.
    ChangeRound(DivisionRef, NonZeroU32),
    /// The places changed, see [`Session::set_places`](crate::session::Session::set_places).
    SetPlaces,
    /// The match of this number started or moved, see
    /// [`Session::start_match`](crate::session::Session::start_match), to a place if it has one.
    /// The number is `None` if the match is not scheduled any more, e.g. since another session
    /// unpaired its round.
    StartMatch {
        number: Option<usize>,
        place: Option<String>,
    },
    /// The start of the match of this number taken back, see
    /// [`Session::take_back_start`](crate::session::Session::take_back_start); `None` as for
    /// [`Self::StartMatch`].
    TakeBackStart(Option<usize>),
}

/// The round a division pairs next when asked, see
/// [`Session::rounds_to_pair`](crate::session::Session::rounds_to_pair).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoundToPair {
    pub division: DivisionRef,
    pub round: NonZeroU32,
    /// The teams absent from the round, which it is paired without, in the order of the names of
    /// their entrants; not those of [`Self::withdrawn`].
    pub absent: Vec<Vec<EntrantRow>>,
    /// The teams withdrawn by the round, which it is paired without too, in the order of the
    /// names of their entrants, see [`Session::withdraw`](crate::session::Session::withdraw).
    pub withdrawn: Vec<Vec<EntrantRow>>,
}

/// What an edited result would draw anew: at least one round or phase. See
/// [`EditReportError::Redraws`](crate::error::EditReportError::Redraws).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Redraw {
    /// The rounds of the phase of the match, paired when asked, that would be paired otherwise.
    pub rounds: Option<RoundsInTheWay>,
    /// The later phases, started, that would start with other teams or matches, in order.
    pub phases: Vec<PhaseName>,
}

/// Rounds of one phase that are in the way of a change, e.g. the round paired after a result to
/// undo, or that a change would pair anew.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoundsInTheWay {
    pub phase: PhaseName,
    /// How the divisions of the phase relate, which they are named by.
    pub order: DivisionOrder,
    /// Whether the phase has several divisions, so that each round names its own.
    pub several: bool,
    /// The rounds, each of a division (by index), each once, in the order they were paired or
    /// changed; at least one.
    pub rounds: Vec<(usize, NonZeroU32)>,
}

/// A round of a division, e.g. one that can be unpaired, see
/// [`Session::rounds_to_unpair`](crate::session::Session::rounds_to_unpair).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoundOf {
    pub division: DivisionRef,
    pub round: NonZeroU32,
}

/// A match of a changed round whose teams have a match in other rounds too, see
/// [`Session::rematches`](crate::session::Session::rematches).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rematch {
    /// The entrants of side A.
    pub a: Vec<EntrantRow>,
    /// The entrants of side B.
    pub b: Vec<EntrantRow>,
    /// The other rounds the two meet in, in order; at least one.
    pub rounds: Vec<NonZeroU32>,
}

/// The matches and byes of a round as the operator has them, see
/// [`Session::change_round`](crate::session::Session::change_round): its open matches and its
/// open catch-ups (see [`MatchRow::catch_up`]), each side by its entrants, side A first, and the
/// teams its format left with a bye, each by an entrant of it. Matches with a result and byes of
/// absences are no part of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoundPairing {
    pub matches: Vec<Sides<Vec1<EntrantId>>>,
    pub catch_ups: Vec<Sides<Vec1<EntrantId>>>,
    pub byes: Vec<EntrantId>,
}

impl RoundPairing {
    /// Swaps the teams `a` and `b`, each by its entrants as
    /// [`Session::phase_teams`](crate::session::Session::phase_teams) lists them: each takes the
    /// other's places, in a match, on a side, in a catch-up or with a bye; within the same match
    /// they change sides. Returns whether both have a place in it, else it changes nothing.
    pub fn swap(&mut self, a: &[EntrantId], b: &[EntrantId]) -> bool {
        let has = |team: &[EntrantId], pairing: &Self| {
            pairing
                .matches
                .iter()
                .chain(&pairing.catch_ups)
                .flat_map(|sides| sides.a.iter().chain(sides.b.iter()))
                .chain(&pairing.byes)
                .any(|entrant| team.contains(entrant))
        };
        if a.len() != b.len() || !has(a, self) || !has(b, self) {
            return false;
        }
        let swapped = |entrant: &mut EntrantId| {
            if let Some(index) = a.iter().position(|of| of == entrant) {
                *entrant = b[index];
            } else if let Some(index) = b.iter().position(|of| of == entrant) {
                *entrant = a[index];
            }
        };
        for sides in self.matches.iter_mut().chain(&mut self.catch_ups) {
            sides.a.iter_mut().for_each(swapped);
            sides.b.iter_mut().for_each(swapped);
        }
        self.byes.iter_mut().for_each(swapped);
        true
    }
}

/// A round paired, see [`Session::pair_round`](crate::session::Session::pair_round).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PairedRound {
    pub division: DivisionRef,
    pub round: NonZeroU32,
    /// How many matches it has: none where the format found no pairing.
    pub matches: usize,
}

/// How an entrant arriving late joins a running phase, see
/// [`Session::late_entry`](crate::session::Session::late_entry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LateEntry {
    /// What the entrant can be absent as from the rounds paired before they joined, where the
    /// format leaves them out of those, see
    /// [`Session::absence_kinds`](crate::session::Session::absence_kinds).
    pub kinds: Vec<AbsenceKind>,
}

/// An entrant who joined a phase late, see
/// [`Session::add_late_entrant`](crate::session::Session::add_late_entrant).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JoinedLate {
    pub entrant: EntrantRow,
    /// The division they joined, where the phase has several.
    pub division: Option<DivisionRef>,
}

/// A team of a phase [absent](Absence) from some of its rounds, see
/// [`Session::absences`](crate::session::Session::absences).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AbsenceRow {
    pub phase: PhaseId,
    pub entrants: Vec<EntrantRow>,
    /// The first round it is absent from.
    pub from: NonZeroU32,
    /// The last round it is absent from, `None` for every round from [`Self::from`] on.
    pub until: Option<NonZeroU32>,
    pub kind: AbsenceKind,
    /// The absence, to take back or change.
    pub absence: Absence,
}

/// Who plays in a phase, see [`Session::players`](crate::session::Session::players).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Players {
    /// The round to come, which [`PlayerRow::status`] is of; `None` once the phase is finished.
    pub round: Option<NonZeroU32>,
    pub rows: Vec<PlayerRow>,
}

/// A team of a phase, as its players show it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerRow {
    pub entrants: Vec<EntrantRow>,
    /// The division it plays in, where the phase has several.
    pub division: Option<DivisionRef>,
    pub status: PlayerStatus,
    /// Whether it joined after the start.
    pub joined_late: bool,
    /// The rounds it missed since it joined late, each run of them as an absence.
    pub missed: Vec<AbsenceRow>,
}

/// What a team of a phase is in the round to come, [`Players::round`]: the first of these that
/// applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerStatus {
    /// It withdrew from the competition.
    Withdrawn,
    Absent(AbsenceKind),
    /// It has no match left in the phase: knocked out, or everything it plays is played.
    NoMoreMatches,
    Bye,
    /// It plays on, but not in this round, e.g. while only the loser bracket plays.
    Waits,
    /// It has a match in the round, or the round is not paired yet.
    Plays,
}

/// The parts of `r#match`, of the template `root`, each side won, as [`MatchRow::parts_won`]
/// shows them.
pub fn parts_won(root: &Level, r#match: &Match) -> Option<Sides<u32>> {
    if !r#match.is_finished() {
        return None;
    }
    parts_won_of(root, r#match.contest())
}

/// The parts of `part` each side won, if it is played in parts at the same `level`, e.g. the games
/// of a best of, and any of them is decided.
pub(crate) fn parts_won_of(level: &Level, part: &Part) -> Option<Sides<u32>> {
    if !matches!(level.parts, Parts::Same { .. }) {
        return None;
    }
    let mut won = Sides::new(0, 0);
    let mut decided = false;
    for result in part
        .parts()
        .iter()
        .filter_map(|part| part.decision().map(Decision::result))
    {
        decided = true;
        match result {
            MatchResult::AWins => won.a += 1,
            MatchResult::BWins => won.b += 1,
            MatchResult::Draw | MatchResult::DoubleForfeit => {}
        }
    }
    decided.then_some(won)
}

/// The scores of `r#match`, of the template `root`, as [`MatchRow::scores`] shows them.
pub fn scores(root: &Level, r#match: &Match) -> Vec<Sides<Option<EnteredValue>>> {
    if !r#match.is_finished() {
        return Vec::new();
    }
    scores_of(root, r#match.contest())
}

/// The scores entered as `contest` for a match of the template `root`, as [`MatchRow::scores`]
/// shows them.
pub(crate) fn scores_of(root: &Level, contest: &Part) -> Vec<Sides<Option<EnteredValue>>> {
    match score(root, contest) {
        Some(score) => vec![score],
        None => contest
            .parts()
            .iter()
            .enumerate()
            .filter_map(|(index, part)| score(root.level_of_part(index)?, part))
            .collect(),
    }
}

/// The score of `r#match` at its highest level once finished, as [`CrossMatch::score`] has it,
/// side A's first.
pub(crate) fn top_score(
    division: &Division,
    r#match: &Match,
) -> Option<Sides<Option<EnteredValue>>> {
    if !r#match.is_finished() {
        return None;
    }
    let template = division.match_format().template(division.data(), r#match);
    let contest = r#match.contest();
    score(&template.root, contest).or_else(|| {
        parts_won_of(&template.root, contest).map(|won| {
            // Derived game totals can exceed the range of an entered count.

            Sides::new(
                Some(
                    u16::try_from(won.a)
                        .map_or_else(|_| EnteredValue::Decimal(won.a.into()), EnteredValue::Count),
                ),
                Some(
                    u16::try_from(won.b)
                        .map_or_else(|_| EnteredValue::Decimal(won.b.into()), EnteredValue::Count),
                ),
            )
        })
    })
}

/// The value of the first field of `level` entered for `part`.
fn score(level: &Level, part: &Part) -> Option<Sides<Option<EnteredValue>>> {
    level
        .fields
        .iter()
        .find_map(|field| part.value(&field.key).copied())
}

/// `rows` of cells as text to copy, e.g. a table of standings: the cells of a row apart by tabs,
/// the rows by line breaks, which a spreadsheet pastes as a table and a message shows as lines.
/// A tab or a line break within a cell becomes a space, and the invisible marks isolating the
/// variables of a translated text (U+2068, U+2069) are dropped, so that e.g. a number pastes as a
/// number.
pub fn tab_separated(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|cell| {
                    cell.replace(['\t', '\r', '\n'], " ")
                        .replace(['\u{2068}', '\u{2069}'], "")
                })
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use tournament_engine::uuid::Uuid;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::i18n::{Language, Translator};

    #[test]
    fn a_source_says_which_places_it_takes() {
        let known = PhaseId::new(Uuid::from_u128(1));
        let name = PhaseName {
            number: 1,
            name: Some("Groups".to_owned()),
            format: Plugin {
                id: "format",
                label: "format",
                description: None,
            },
        };
        let said = |phase, from, to: Option<u32>| {
            SourceRow {
                phase,
                from: NonZeroU32::new(from).unwrap(),
                to: to.and_then(NonZeroU32::new),
            }
            .text(|id| (id == known).then_some(&name))
            .map(|text| {
                Translator::new(Language::English, &[])
                    .text(&text)
                    .replace(['\u{2068}', '\u{2069}'], "")
            })
        };

        for (phase, from, to, expected) in [
            (None, 1, None, "everyone registered"),
            (None, 1, Some(4), "places 1–4 of the registration"),
            (None, 5, None, "places from 5 of the registration"),
            (Some(known), 1, None, "every place of Groups"),
            (Some(known), 1, Some(4), "places 1–4 of Groups"),
            (Some(known), 5, None, "places from 5 of Groups"),
        ] {
            assert_eq!(said(phase, from, to).as_deref(), Some(expected));
        }
        let unknown = PhaseId::new(Uuid::from_u128(2));
        assert_eq!(said(Some(unknown), 1, None), None);
    }

    #[test]
    fn a_table_is_copied_as_tab_separated_lines() {
        let rows = [
            vec!["Rank".to_owned(), "Name".to_owned()],
            vec!["1".to_owned(), "Ann\tLee\nJr.".to_owned()],
        ];

        assert_eq!(tab_separated(&rows), "Rank\tName\n1\tAnn Lee Jr.");
    }

    #[test]
    fn a_copied_cell_has_no_isolation_marks() {
        let rows = [vec![
            "\u{2068}2\u{2069} · \u{2068}Single elimination\u{2069}".to_owned(),
        ]];

        assert_eq!(tab_separated(&rows), "2 · Single elimination");
    }
}
