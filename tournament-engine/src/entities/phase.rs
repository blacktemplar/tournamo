use std::num::NonZeroU32;

use itertools::Itertools;
use plugin_factory::config::Config;
#[cfg(doc)]
use plugin_factory::draft::Draft;
use rand::RngExt;
use serde::{Deserialize, Deserializer, Serialize};
use vec1::{Vec1, vec1};

use crate::{
    Columns, Division, Entrant, MatchId, Part, PhaseId, PhaseStandings, Qualifier, RankingId, Seed,
    Source, Standing, Standings,
    entities::{
        Entropy,
        columns::{self, Rule, ShownColumn, Table},
    },
    map::{IdAble, IdMap, Map},
    plugins::{
        PhasePlugins,
        draw::{DivisionOrder, DrawView, LateDrawView},
        metrics_calculator::MetricEntry,
        ranker::{RankingScope, SliceRanker},
        seeding::{LateSeedingView, SeedingView},
        template::TemplateOrigin,
    },
};
#[cfg(doc)]
use crate::{
    Competition, PhaseStanding,
    plugins::{draw::Draw, phase_format::PhaseFormat, seeding::Seeding},
};

/// A phase of a competition: where its entrants come from, one configuration of plugins, played
/// once it is started by its divisions, each with its own copy of the plugins.
#[derive(Debug, Serialize)]
pub struct Phase {
    id: PhaseId,
    name: Option<String>,
    /// In the order the field of the phase takes them.
    sources: Vec1<Source>,
    /// As configured; never changed after the phase is added.
    plugins: PhasePlugins,
    columns: Columns,
    template: Option<TemplateOrigin>,
    seed: Seed,
    started: bool,
    /// Empty until the phase is started.
    divisions: Vec<Division>,
    /// The places rankings withdrawn hold, see [`PhaseStanding::place`].
    held: Vec<(RankingId, NonZeroU32)>,
    /// See [`Self::taken`].
    taken: Vec<(PhaseId, RankingId, NonZeroU32)>,
}

impl IdAble for Phase {
    type Id = PhaseId;

    fn id(&self) -> Self::Id {
        self.id
    }
}

impl Phase {
    /// A phase that has not started, `seed` derived from the competition seed and `id`.
    pub(super) fn new(
        id: PhaseId,
        name: Option<String>,
        sources: Vec1<Source>,
        plugins: PhasePlugins,
        columns: Columns,
        template: Option<TemplateOrigin>,
        seed: Seed,
    ) -> Self {
        Self {
            id,
            name,
            sources,
            plugins,
            columns,
            template,
            seed,
            started: false,
            divisions: Vec::new(),
            held: Vec::new(),
            taken: Vec::new(),
        }
    }

    pub fn id(&self) -> PhaseId {
        self.id
    }

    /// The name the phase was given, if any.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Where the entrants of this phase come from, in the order its field takes them.
    pub fn sources(&self) -> &Vec1<Source> {
        &self.sources
    }

    /// Whether every source of this phase is the registration, so that the phase starts with the
    /// competition.
    pub fn is_fed_by_registration_alone(&self) -> bool {
        self.sources
            .iter()
            .all(|source| source.of() == crate::SourceOf::Registration)
    }

    /// The plugins this phase is configured with, without the state its divisions play them
    /// with, see [`Division::plugins`].
    pub fn plugins(&self) -> &PhasePlugins {
        &self.plugins
    }

    /// The answers to a [`Competition::phase_draft`] the plugins of this phase are built from,
    /// without their runtime state, see [`PhasePlugins::config`]. Put back into a draft with
    /// [`Draft::with_answers`], they are changed and built into the plugins the phase is
    /// reconfigured with, see
    /// [`reconfigure_phase`](crate::CompetitionStateMachineExt::reconfigure_phase).
    pub fn config(&self) -> Config {
        self.plugins.config()
    }

    /// What the operator said about the columns of its tables of standings, see [`Self::shown`].
    pub fn columns(&self) -> &Columns {
        &self.columns
    }

    /// The phase of a template this phase was added as, if it was, see [`Competition::expand`].
    pub fn template(&self) -> Option<&TemplateOrigin> {
        self.template.as_ref()
    }

    /// The criteria `table` is ranked by.
    fn criteria(&self, table: Table) -> &[Box<dyn SliceRanker>] {
        match table {
            Table::Division => self.plugins.ranking(),
            Table::Across => self.plugins.across(),
        }
    }

    /// The metrics of this phase that `table` shows by rule, by id, with why, see
    /// [`columns::by_rule`].
    pub fn rule(&self, table: Table) -> Vec<(&'static str, Rule)> {
        let criteria: Vec<&str> = self
            .criteria(table)
            .iter()
            .map(|criterion| plugin_factory::id_of(&**criterion))
            .collect();
        columns::by_rule(&criteria, &self.calculator_ids())
    }

    /// The ids of the calculators of this phase, in running order.
    fn calculator_ids(&self) -> Vec<&'static str> {
        self.plugins
            .metrics()
            .iter()
            .map(|calculator| plugin_factory::id_of(&**calculator))
            .collect()
    }

    /// The columns `table` shows, in order. A metric's column shows where the [rule](Self::rule)
    /// shows it and the operator did not hide it, or the operator showed it ([`Self::columns`]),
    /// if it offers a column ([`MetricEntry::column`]); a criterion of the table offering a column
    /// of its own ([`SliceRanker::column`]) shows it where its metric would, whether or not the
    /// metric offers a column. First come those of
    /// the criteria, in their order: a criterion's own column, or else the metric it ranks by;
    /// then the other metrics, those a criterion ranks by first, then in the running order of
    /// their calculators.
    ///
    /// [`SliceRanker::column`]: crate::plugins::ranker::SliceRanker::column
    pub fn shown(&self, table: Table) -> Vec<ShownColumn> {
        let rule = self.rule(table);
        // whether the metric shows, if it offers a column
        let wanted = |metric: &MetricEntry| {
            self.columns
                .get(metric.id())
                .of(table)
                .unwrap_or_else(|| rule.iter().any(|&(ruled, _)| ruled == metric.id()))
        };
        let mut metrics: Vec<MetricEntry> = self
            .plugins
            .metrics()
            .iter()
            .map(|calculator| calculator.metric())
            .filter(|metric| wanted(metric) && metric.column().is_some())
            .collect();
        // stable, so that the others stay in running order; the rule lists those ranked by
        // first, in the order of the criteria
        metrics.sort_by_key(|metric| {
            rule.iter()
                .position(|&(ruled, why)| ruled == metric.id() && matches!(why, Rule::RankedBy(_)))
                .unwrap_or(usize::MAX)
        });
        let mut shown = Vec::new();
        for criterion in self.criteria(table) {
            let id = plugin_factory::id_of(&**criterion);
            match criterion.column() {
                Some(column) if wanted(&column.metric()) => {
                    shown.push(ShownColumn::Criterion(id, column));
                }
                Some(_) => {}
                None => {
                    // what it ranks by, read from its static declaration as the rule does
                    let ranked = columns::by_rule(&[id], &self.calculator_ids());
                    for (ranked, _) in ranked
                        .into_iter()
                        .filter(|(_, why)| *why == Rule::RankedBy(id))
                    {
                        if let Some(at) = metrics.iter().position(|metric| metric.id() == ranked) {
                            shown.push(ShownColumn::Metric(metrics.remove(at)));
                        }
                    }
                }
            }
        }
        shown.extend(metrics.into_iter().map(ShownColumn::Metric));
        shown
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    /// The rows of earlier phases this phase took when it started, each with its phase and the
    /// place it was taken at; also those withdrawn, whose places stayed empty.
    pub(crate) fn taken(&self) -> &[(PhaseId, RankingId, NonZeroU32)] {
        &self.taken
    }

    /// The seed of this phase, derived from the competition seed and its id.
    pub(crate) fn seed(&self) -> Seed {
        self.seed
    }

    /// The divisions of this phase, none before it is started.
    pub fn divisions(&self) -> &[Division] {
        &self.divisions
    }

    /// The division holding the match `match_id`, with its index.
    pub fn division_of(&self, match_id: &MatchId) -> Option<(usize, &Division)> {
        self.divisions
            .iter()
            .enumerate()
            .find(|(_, division)| division.data().matches().contains_key(match_id))
    }

    /// The overall standings of this phase, empty before it is started. Sorted on every call: a
    /// caller reading them more than once keeps them.
    ///
    /// With one division they are its standings. Otherwise they depend on how its draw sets the
    /// divisions against each other ([`Draw::order`]), but never against a division: a ranking
    /// with a better rank than another in their division has a better overall rank and unique
    /// rank too.
    ///
    /// - [`DivisionOrder::Levels`]: the standings of the divisions one after the other.
    /// - [`DivisionOrder::Parallel`]: by unique rank in the division, so that each place of a
    ///   division is one place of the overall standings, ties in a division broken by its lots;
    ///   the rankings of one unique rank in their divisions are ranked against each other by the
    ///   slice rankers of [`PhasePlugins::across`], with [`RankingScope::AcrossDivisions`], and
    ///   what stays tied shares an overall rank.
    ///
    /// Ties of the overall rank are broken by [lot](crate::Ranking::lot).
    pub fn standings(&self) -> PhaseStandings<'_> {
        let mut divisions = self.divisions.iter().map(Division::standings);
        let rows = match (self.divisions.len(), self.plugins.draw().order()) {
            (0 | 1, _) => divisions
                .next()
                .map(|standings| {
                    standings
                        .iter()
                        .map(|&standing| (standing, 0, standing.rank()))
                        .collect()
                })
                .unwrap_or_default(),
            (_, DivisionOrder::Levels) => {
                let mut rows = Vec::new();
                for (division, standings) in divisions.enumerate() {
                    let before = rows.len() as u32;
                    rows.extend(standings.iter().map(|&standing| {
                        let rank = standing
                            .rank()
                            .checked_add(before)
                            .expect("fewer rankings than u32::MAX");
                        (standing, division, rank)
                    }));
                }
                rows
            }
            (_, DivisionOrder::Parallel) => self.parallel_rows(divisions.collect()),
        };
        PhaseStandings::new(
            rows,
            |standing, division| {
                self.divisions[division]
                    .data()
                    .is_withdrawn(standing.ranking().id())
            },
            |standing| {
                self.held
                    .iter()
                    .find(|&&(ranking, _)| ranking == standing.ranking().id())
                    .map(|&(_, place)| place)
            },
        )
    }

    /// The rows of the overall standings of parallel divisions with the `standings` of each: by
    /// unique rank in the division, then by the ranking across divisions.
    fn parallel_rows<'a>(
        &'a self,
        standings: Vec<Standings<'a>>,
    ) -> Vec<(Standing<'a>, usize, NonZeroU32)> {
        let mut rows: Vec<(Standing, usize)> = standings
            .iter()
            .enumerate()
            .flat_map(|(division, standings)| {
                standings.iter().map(move |&standing| (standing, division))
            })
            .collect();
        rows.sort_by_key(|&(standing, _)| standing.unique_rank());
        let row_of: Map<RankingId, (Standing, usize)> = rows
            .iter()
            .map(|&(standing, division)| (standing.ranking().id(), (standing, division)))
            .collect();
        let across = self.plugins.across_ranker();
        let mut ranked = Vec::with_capacity(rows.len());
        for slice in rows.chunk_by(|(s1, _), (s2, _)| s1.unique_rank() == s2.unique_rank()) {
            let start = NonZeroU32::new(ranked.len() as u32 + 1).expect("one more than a count");
            let mut slice: Vec<_> = slice
                .iter()
                .map(|(standing, _)| (standing.ranking(), start))
                .collect();
            across.rank_tied(RankingScope::AcrossDivisions, &mut slice);
            ranked.extend(slice.into_iter().map(|(ranking, rank)| {
                let (standing, division) = row_of[&ranking.id()];
                (standing, division, rank)
            }));
        }
        ranked
    }
    /// Whether this phase is started and all its divisions are finished (see
    /// [`Division::is_finished`]).
    pub fn is_finished(&self) -> bool {
        self.started && self.divisions.iter().all(Division::is_finished)
    }

    /// Starts this phase with `field`, each qualifier with the best lot of its entrants: its draw
    /// deals the field to its divisions, its seeding orders each division's qualifiers (given in
    /// the order of the field), and each division starts with a ranking of each of its qualifiers
    /// in that order. It deals to as many divisions as the phase is configured with, but no more
    /// than leave each the entrants its format needs (see [`PhaseFormat::min_entrants`]): a
    /// consumer refuses to start a phase with too few for its divisions, this only keeps a start
    /// it does not refuse, e.g. of a log written elsewhere, from leaving a division too small.
    /// The first division has the seed of the phase, every other one a seed derived from it.
    /// Their matches are numbered after `highest`, see [`Division::start`]. `taken` are the rows
    /// its sources gave, see [`Self::taken`].
    pub(crate) fn start(
        &mut self,
        field: Vec<(Qualifier, NonZeroU32)>,
        taken: Vec<(PhaseId, RankingId, NonZeroU32)>,
        entrants: &IdMap<Entrant>,
        highest: &mut u32,
    ) {
        let needed = self.plugins.format().min_entrants().max(1);
        let count = (self.plugins.divisions().get() as usize).min((field.len() / needed).max(1));
        let (qualifiers, lots): (Vec<_>, Vec<_>) = field.into_iter().unzip();
        let mut dealt =
            self.plugins
                .draw()
                .draw(&DrawView::new(&qualifiers, count, entrants, self.seed));
        debug_assert!(
            dealt.len() == count
                && dealt
                    .iter()
                    .flatten()
                    .copied()
                    .sorted()
                    .eq(0..qualifiers.len())
                && (qualifiers.is_empty() || dealt.iter().all(|positions| !positions.is_empty())),
            "a draw deals every qualifier to one of the divisions, none empty"
        );
        self.divisions = dealt
            .iter_mut()
            .enumerate()
            .map(|(index, positions)| {
                let seed = if index == 0 {
                    self.seed
                } else {
                    Seed::new(self.seed.rng(Entropy::Division(index)).random())
                };
                positions.sort_unstable();
                let seeded = self.plugins.seeding().seed(&SeedingView::new(
                    &qualifiers,
                    positions,
                    (index, count),
                    entrants,
                    seed,
                ));
                debug_assert!(
                    seeded
                        .iter()
                        .copied()
                        .sorted()
                        .eq(positions.iter().copied()),
                    "a seeding orders the qualifiers of its division"
                );
                let mut division = Division::new(self.plugins.clone(), seed);
                let field = seeded
                    .into_iter()
                    .map(|position| (qualifiers[position].entrants.clone(), lots[position]))
                    .collect();
                division.start(field, highest);
                division
            })
            .collect();
        self.taken = taken;
        self.started = true;
    }

    /// Finishes the match `match_id` with what was `entered` for it, see [`Division::report`].
    ///
    /// # Panics
    /// Panics if no division of this phase holds the match, or as `Division::report` does.
    pub(crate) fn report_match(&mut self, match_id: MatchId, entered: Part, highest: &mut u32) {
        let (index, _) = self
            .division_of(&match_id)
            .expect("a division holds the match");
        self.divisions[index].report(match_id, entered, highest);
    }

    /// The division holding the ranking `ranking`, with its index.
    pub fn division_of_ranking(&self, ranking: &RankingId) -> Option<(usize, &Division)> {
        self.divisions
            .iter()
            .enumerate()
            .find(|(_, division)| division.data().rankings().contains_key(ranking))
    }

    /// Withdraws the ranking `ranking` of the division at `index`, see [`Division::withdraw`],
    /// holding the place `held`, if any, see [`PhaseStanding::place`].
    pub(crate) fn withdraw(
        &mut self,
        index: usize,
        ranking: RankingId,
        held: Option<NonZeroU32>,
        voids_byes: bool,
        highest: &mut u32,
    ) {
        self.held.extend(held.map(|place| (ranking, place)));
        let calculators = self.plugins.metrics().clone();
        self.divisions[index].withdraw(ranking, voids_byes, calculators, highest);
    }

    /// Adds a ranking of `entrant`, who has the lot `lot`, to the division its draw deals them
    /// to (see [`Draw::late_division`]), at the place in its order its seeding gives (see
    /// [`Seeding::late_position`]), each told which rankings are rated above the entrant by
    /// `rated_above`; absent as `missed` from the rounds paired so far where the format leaves
    /// them out, see [`Division::add_late`]. Returns the index of the division.
    ///
    /// # Panics
    /// Panics if the phase has not started, if the draw or the seeding answers out of range, or
    /// as `Division::add_late` does.
    pub(crate) fn add_late(
        &mut self,
        entrant: crate::EntrantId,
        lot: NonZeroU32,
        missed: crate::AbsenceKind,
        rated_above: impl Fn(&crate::Ranking) -> bool,
        highest: &mut u32,
    ) -> usize {
        let above: Vec<Vec<bool>> = self
            .divisions
            .iter()
            .map(|division| {
                division
                    .data()
                    .rankings()
                    .values()
                    .map(&rated_above)
                    .collect()
            })
            .collect();
        let index = match above.len() {
            0 => panic!("a started phase has a division"),
            1 => 0,
            _ => self
                .plugins
                .draw()
                .late_division(&LateDrawView::new(&above, entrant, self.seed)),
        };
        let division = &mut self.divisions[index];
        let at = self.plugins.seeding().late_position(&LateSeedingView::new(
            &above[index],
            entrant,
            division.data().seed(),
        ));
        assert!(
            at <= above[index].len(),
            "a seeding places within its division"
        );
        let position = NonZeroU32::new(at as u32 + 1).expect("one more than an index");
        let calculators = self.plugins.metrics().clone();
        division.add_late(vec1![entrant], position, lot, missed, calculators, highest);
        index
    }

    /// Marks `absence` in the division of its ranking, see [`Division::mark_absent`].
    ///
    /// # Panics
    /// Panics if no division holds the ranking, or as [`Division::mark_absent`] does.
    pub(crate) fn mark_absent(&mut self, absence: crate::Absence, highest: &mut u32) {
        let (index, _) = self
            .division_of_ranking(&absence.ranking())
            .expect("a division holds the ranking");
        let calculators = self.plugins.metrics().clone();
        self.divisions[index].mark_absent(absence, calculators, highest);
    }

    /// Pairs round `round` of its division `division`, see [`Division::pair_round`].
    ///
    /// # Panics
    /// Panics if there is no such division.
    pub(crate) fn pair_round(&mut self, division: usize, round: NonZeroU32, highest: &mut u32) {
        self.divisions[division].pair_round(round, highest);
    }

    /// Changes the matches of the division `change` names as it says, see
    /// [`Division::change_matches`], its metrics calculated anew where needed by the calculators as
    /// configured for the phase.
    ///
    /// # Panics
    /// Panics if there is no such division.
    pub(crate) fn change_matches(&mut self, change: &crate::ChangeMatches, highest: &mut u32) {
        let calculators = self.plugins.metrics().clone();
        self.divisions[change.division()].change_matches(change, calculators, highest);
    }

    /// Corrects the finished match `match_id` in place, see [`Division::correct`], its division's
    /// metrics calculated anew by the calculators as configured for the phase.
    ///
    /// # Panics
    /// Panics if no division holds the match, or as [`Division::correct`] does.
    pub(crate) fn correct_match(&mut self, match_id: MatchId, entered: Part) {
        let (index, _) = self
            .division_of(&match_id)
            .expect("a division holds the match");
        let calculators = self.plugins.metrics().clone();
        self.divisions[index].correct(match_id, entered, calculators);
    }
}

impl<'de> Deserialize<'de> for Phase {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename = "Phase")]
        struct Saved {
            id: PhaseId,
            name: Option<String>,
            sources: Vec1<Source>,
            plugins: PhasePlugins,
            columns: Columns,
            template: Option<TemplateOrigin>,
            seed: Seed,
            started: bool,
            divisions: Vec<Division>,
            #[serde(default)]
            held: Vec<(RankingId, NonZeroU32)>,
            #[serde(default)]
            taken: Vec<(PhaseId, RankingId, NonZeroU32)>,
        }

        let saved = Saved::deserialize(deserializer)?;
        // A phase of a competition saved before it had divisions held the plugins of its only one,
        // with their runtime state, which the converter, knowing no plugin, leaves in place.
        Ok(Self {
            id: saved.id,
            name: saved.name,
            sources: saved.sources,
            plugins: saved.plugins.without_state(),
            columns: saved.columns,
            template: saved.template,
            seed: saved.seed,
            started: saved.started,
            divisions: saved.divisions,
            held: saved.held,
            taken: saved.taken,
        })
    }
}
