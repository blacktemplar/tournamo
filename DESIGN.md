# Tournamo — Design

Tournamo is a generic core library for running tournaments of matches
between two sides (single elimination, round robin, Swiss, ...), whose key
components are pluggable and selected at runtime, with a CLI and a browser GUI
on top. [`README.md`](README.md) says what it does today and
[`requirements.md`](requirements.md) what it is meant to do. Each section here
states the decision, why, and the alternatives rejected. Sections marked
*planned* are not implemented.

## Global constraints

These apply to every mechanism below.

- **Runtime selection.** Which implementation of a pluggable axis is used is
  chosen at runtime, not by monomorphization.
- **Third-party openness.** Another crate can add an implementation of any axis,
  a metric, or consumer data, without changing this crate and without
  special-casing.
- **Two persistence paths.** A `Competition` persists as a snapshot and as its
  transition log. Both survive a recompile, a dependency bump or a redeploy as
  long as the concrete types are still linked in, so nothing process-local (raw
  `TypeId`) appears in a serialized form.
- **Determinism under replay.** Progress is a log of transitions replayed from
  the initial state, so `Transition::apply` is a pure function of state and the
  transition's data. Anything from the clock, the environment or a service
  arrives as transition data.
- **No untyped data bags.** `HashMap<String, Value>` turns wrong keys and shapes
  into runtime failures and carries no behavior. Open-ended data is keyed by
  Rust type instead (`TypeMap`).

## Pluggable axes

Every axis of behavior (`PhaseFormat`, `SliceRanker`, `MetricsCalculator`, more
as they turn up) is its own public, unsealed trait, used as `Box<dyn Trait>`.
Writing an implementation for one axis never touches another's trait. The
mechanics come from `plugin-factory`: the trait is declared with `#[axis]` and
has `plugin_factory::Plugin` as a supertrait; a plugin derives `Plugin` and
registers with `#[register]` (see [The plugin catalog](#the-plugin-catalog)).
Every engine axis also has `DynClone` as a supertrait, since `AddPhase::apply`
clones the plugins on every replay.

**The ranker is not an axis.** A phase is always ranked by a
`HierarchicalRanker` built from its list of `SliceRanker`s, each breaking the
ties the ones before left. Every ranking foreseen is such a chain. A criterion
sorting by one metric (e.g. `MorePoints`) implements `RankingCriterion` (metric
type plus comparison) and is a slice ranker through `rank_by`; others (e.g.
head-to-head) implement `SliceRanker` directly.

Rejected:
- A closed `Kind` enum per axis (`enum_dispatch`): third parties cannot add
  variants.
- Generic type parameters per axis: conflicts with runtime selection, and every
  combination is a distinct type.
- A `Ranker` axis above `SliceRanker`: a layer of trait objects and tags with no
  second implementation.

## Plugin state

A plugin may need memory beyond what matches and rankings record (a precomputed
bracket, a structure it would otherwise rebuild on every reported result).

**Plugins own their state and update it through `&mut self`.** The methods
following the phase's progress take `&mut self` and the phase's data:

```rust
fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule;       // PhaseFormat
fn update_after_match_result(&mut self, phase_data: &DivisionData, /* ... */)
    -> Vec<(RankingId, Metric)>;                                           // MetricsCalculator
```

Methods describing configuration (`default_metric_value`) stay `&self`; whether
a format allows draws is the fact `NoDraws` (below). A slice ranker follows no
progress: it ranks whenever the standings are read (see
[Metrics](#metrics-plugin-produced-ranking-data)), so `SliceRanker::rank` takes
`&self`.

- **`DivisionData` is everything in a `Division` but its plugins** (rankings,
  matches, byes, seed). A division holds its copy of the phase's
  `PhasePlugins` whole (see [Phases, divisions and
  qualification](#phases-divisions-and-qualification)) next to its `data`: a
  call borrows a plugin mutably and `data` immutably, disjoint fields, so no
  plugin is moved out. A plugin other than the format does not see the other
  plugins; what it needs of them reaches it through `DivisionData` (metrics,
  annotations). The format gets a `DivisionView`: the data, the standings on
  request, ranked by the slice rankers, and the other plugins of the division
  to read (match format, calculators, slice rankers; `calculator::<C>()` finds
  one by its type), fields of the plugins beside the format, borrowed
  immutably. Reading a plugin's configuration is safe where the format
  requires what it provides, e.g. the points of a loss of the
  `PointsCalculator` whose points it pairs by. `data` is a nested field, not `#[serde(flatten)]`, which
  postcard cannot read.
- **State is a field left out of the schema**: `#[plugin(skip)]` plus
  `#[serde(default)]`. A plugin built from a configuration starts at the
  default; a saved one comes back with its state. It is always serialized
  (`skip_serializing_if` breaks postcard); an answer to a skipped field is
  dropped.
- **Undo needs nothing extra.** The plugin is part of the state, so a replay
  rebuilds it from its configuration through the same calls. The contract is
  determinism: its state depends only on the `DivisionData` and calls it has seen.

Rejected:
- Stateless plugins recomputing from `&Phase` on every call: cost grows with the
  phase on the hot path.
- State in a `TypeMap` of `DivisionData`: exposed to every plugin, and two plugins
  of one type collide.
- Interior mutability: hides the mutation the replay contract governs.
- Passing `&Phase` with the plugin taken out: the plugin sees a phase that
  exists nowhere else.
- A configuration plugin building a separately tagged runtime object: a second
  trait and tag per stateful axis.
- Rebuilding state lazily after a load: every stateful plugin would need its own
  replay.

## Compatibility between plugins

Not every combination of plugins is valid, and the check must not be a list of
concrete type pairs, which is blind to third-party plugins. Dependencies run
between every pair of axes and both ways: a calculator reads another's metric
(Buchholz on points) or annotations only some formats write (round of
elimination on `Eliminates`); a criterion sorts by a metric some calculator must
produce; a format needs something of the ranker (Swiss pairs by rank) or of the
phase's input (Monster DYP needs rankings of single players). A phase is a loop
(schedule, results, metrics, ranks, schedule), so there is no pipeline order to
sort these into. *Compatibility* (does a set fit) and *execution order* (in
which order plugins of one pass run) are kept apart.

**Compatibility is checked on typed facts.** A fact is a value of a type
implementing the marker trait `plugin_factory::compatibility::Fact`, identified
by `TypeId`. A plugin states what it provides and requires in a `Declaration`:
`declare_static` for what every configuration declares (read by the catalog
before configuring) and `declare` for what depends on configuration.

```rust
impl Declaration {
    pub fn provide<T>(&mut self, value: T) -> &mut Self;
    pub fn require<T>(&mut self, name: Phrase) -> &mut Self;  // present at all
    pub fn require_that<T>(&mut self, name: Phrase, description: Phrase,
                           holds: fn(&T) -> bool) -> &mut Self;
}
```

- **What does not fit is said in words an operator reads.** A requirement names
  its fact and condition by a `Phrase` (key, English, numbers), and a fact with
  a value says it (`Fact::phrase`: "teams of 2"), never its `Debug` form; a
  consumer translates them by key (the app: attributes of the message `facts`,
  checked against the engine's plugins by a test). For an unmet condition the
  draft names the plugin providing the fact (or the context) and the choices
  that would fit (`Problem::Unmet`), found by trying each plugin of the
  provider's field, or where the context provides the fact, of the requiring
  plugin's: the fix is usually the other field (the teams of a Monster DYP, not
  its format).

- A plugin's declaration includes those of the plugins in its fields. Each slice
  ranker is checked on its own, so an issue names the one that has it.
- **Facts are opted into** by `impl Fact for T {}`, no blanket impl: requiring a
  type never provided as a fact (a metric instead of its `CalculatesMetric`)
  does not compile, and by the orphan rule each fact belongs to the crate owning
  its concept, so crates cannot collide on `bool` or `u32`.
- Facts come from the phase's plugins and its context, the competition
  (`Competition::declare_phase_context` from the sources of the phase:
  `EntrantsPerQualifier`, how many entrants each qualifier coming in stands
  for). A plugin may provide a fact derived from a fact of the context
  (`Declaration::provide_from`): the teams of a phase provide
  `EntrantsPerRanking` from `EntrantsPerQualifier`. It derives only from the
  context, never from another plugin, so there is no order among plugins to
  resolve; where only the type of a fact matters (implied plugins, irrelevant
  fields) a derived fact counts as provided. The check is flat: any plugin may require any fact, mutual requirements are fine,
  since a requirement states what is true of the phase, not what ran first. A
  fact provided twice (also by a plugin and the context) is an error.
- The vocabulary is open: core defines facts about what it owns
  (`MatchAnnotation<A>`, `EntrantsPerRanking`), other crates about theirs. A
  fact carries a value, so a requirement can ask *how* as well as *whether*,
  and a fact holding a `fn` or trait object carries behavior.
- **Calculating a metric is a fact**, `CalculatesMetric<M>`. Two calculators of
  one metric are a fact provided twice; a metric nobody calculates is unmet. A
  criterion requires it through `requires_metric::<Self>`, read off its
  `C::Metric`, so it cannot drift from what it compares. A test checks that each
  calculator declares the metric its `default_metric_value()` returns.
- **A field can be irrelevant while a fact holds**
  (`#[plugin(irrelevant_with = NoDraws)]` on the points for a draw), so that a
  form leaves it out (`Draft::irrelevant`); it stays answered, and a plugin
  reads it as before. The condition is negative, a fact making the field
  irrelevant rather than one it needs: a plugin of another crate forgetting to
  provide a fact shows a field too many rather than hiding one that matters.
  `NoDraws` is the format's only statement about draws: `allows_draws` of a
  `dyn PhaseFormat` reads it, so the form and the rejection of a draw cannot
  disagree.
- **Self-reported, accepted.** Facts like "rankings are pairs" are not something
  the compiler can derive. A criterion leaving out `declare_static` requires
  nothing and panics in `rank_by`; test helpers building a phase from a plugin
  plus only its declared facts catch undeclared reads.
- **The mechanism knows no axes.** `plugin-factory` holds declarations, the
  check, ordering and implied plugins; only the composite `PhasePlugins` (one
  format, a list of slice rankers, a set of calculators) knows the phase's axes.

**Execution order is fixed by the engine, except among calculators.** On a
result the calculators run, then the ranker, then the format schedules; matches
and their annotations exist before their results. The only plugins reading what
another wrote in the same pass are calculators, so only they are ordered: one
requiring a fact runs after its provider, ties keep the configured order, a
cycle is an error. The calculators are a `DependencyOrderedSet`, which sorts
itself on `new` and on deserialization (how `Draft::build` builds a composite
and how a log loads), rejects duplicates and cycles, and keeps an order that is
valid already. The slice rankers stay a `Vec`, since their order is the ranking.

**Implied plugins.** For a required fact nothing provides, `Draft::add_implied`
adds the registered plugin providing it if exactly one exists and it has no
fields (nothing to choose or configure; the win-draw-loss record is never asked
about). Several candidates, or a provider with fields, add nothing: a default is
never filled in unasked, and a UI offers such a provider instead. It only
appends to list fields (never a second format), repeats until a pass adds
nothing (so it is idempotent), and adds a fact's plugins **all or nothing**:
only if the chain raises no issue (a fact twice, one still missing, a condition
unmet, a cycle), so an addition never leaves a problem with a plugin nobody
chose. `Draft::build` adds nothing; whether to add the implied plugins is the
consumer's choice, and a consumer whose draft may still change adds them to a
clone.

**Adding implied plugins happens before the transition; validation is in it.**
In production, building from `Competition::phase_draft` (which carries the
phase context) is the only way to make `PhasePlugins` besides deserializing.
`AddPhase` holds the complete sorted list, so neither log nor snapshot depends
on the catalog, which depends on what is linked in. `AddPhase::check_applicable`
checks facts; facts known only at the start (the number of entrants) are checked
at `StartCompetition`. All of it runs once per phase; the hot path pays nothing.

**Tests build plugins directly**, behind the `test-util` feature: constructors
of plugins with fields, `PhasePluginsBuilder` (defaults: round robin, empty
ranking, no metrics: a phase that can be played) and `DivisionBuilder`. A consumer
enables the feature only in dev-dependencies, so production code cannot skip
configuration. Tests of configuration still use drafts.

*Planned, once a metric has a second calculator:* a preference among candidates,
so a fact can imply a plugin where it is ambiguous today.

Rejected:
- Marker traits via `intertrait`: answers only "does some plugin implement X",
  no conditions on values, a link-time registry, no generic impls.
- A closed `Capability` enum, or a match over concrete type pairs: closed to
  third parties.
- Fixed stages requiring only earlier stages: the format needs the ranker and
  the ranker the format.
- Consumers adding needed calculators themselves: a table of plugins in every
  consumer.
- A default provider on the fact type, or the requiring plugin naming one: core
  facts would name concrete plugins, and two plugins could suggest different
  defaults.
- Adding a provider whatever it brings along: turns one missing fact into a
  problem with a plugin the operator never chose.
- Resolving inside `AddPhase::apply`: linking a crate in would change every
  saved log's replay.
- A typed builder for `PhasePlugins` in production: a second way to make a
  phase, skipping implied plugins.
- A plugin replacing a fact of the context (teams providing
  `EntrantsPerRanking(2)` over a context's 1): a fact would hold two values.
  The context says what comes in, the teams what the phase ranks, two facts.
- Deriving from facts of other plugins: an order among plugins to resolve,
  for what only the context has needed.

## The plugin catalog

A consumer configuring a phase must not hold a table of plugins (which a
third-party plugin would never appear in), and the engine needs the same
knowledge to imply plugins.

**A plugin registers itself, described.** Deriving `Plugin` states its id,
label and description and reads its schema (the questions a UI asks, with the
answers offered) from its fields. `#[register]` submits it to its axis's catalog
via `inventory`, so the catalog is whatever is linked in:

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Plugin)]
#[plugin(id = "tournament_engine::points", label = "points",
         description = "…", declare_static = Self::declare_static)]
pub struct PointsCalculator {
    #[plugin(label = "points for a win", default = Score::ONE)]
    points_for_win: Score,
    // …
}

impl Calculator for PointsCalculator { /* … */ }
// `#[register]` on the `impl MetricsCalculator for PointsCalculator` it writes
register_calculator!(PointsCalculator);
```

- **One typed registry per axis**, generated by `#[axis]`: a consumer gets a
  `Box<dyn MetricsCalculator>`, never something to downcast.
- **Ids are a contract**: the id is the plugin's `typetag` tag, naming it in
  logs, snapshots and configurations; namespaced by crate and pinned in a test.
- **Defaults are offered, never filled in.** `#[plugin(default ..)]` is what a
  UI offers; building still needs every field answered. It is separate from
  `#[serde(default)]`, which only says how a missing field loads: offering an
  answer must not make a saved plugin lacking the field load silently.
- **UI text lives on the plugin** in English; translation is keyed by the id.

Rejected: one global registry returning `Box<dyn Any>` (a downcast instead of a
type); generating the CLI's enums from a plugin list (still a consumer table);
hand-written registrations (strings repeated, no schema); a field's serde
default as its offered answer (one attribute for two concerns).

## Metrics: plugin-produced ranking data

A `Ranking` carries the data it is sorted by (points, wins/draws/losses,
Buchholz, ...), which varies per phase and must be extensible.

**Metrics are identified by Rust type**: a metric implements `TypeMapValue`,
`Metric = Box<dyn TypeMapValue>`, `MetricId = TypeId`. `TypeId` is fine here
because the checks run in-process on live values, never on serialized data,
where the `typetag` tag is used. A `Ranking` stores its metrics in a `TypeMap`
(`Ranking::metric::<T>()`), a hash lookup rather than a scan.

**Calculators work incrementally:**

```rust
#[axis]
pub trait MetricsCalculator: Plugin + DynClone {
    fn default_metric_value(&self) -> Metric;
    fn update_after_match_result(&mut self, phase_data: &DivisionData, r#match: &Match,
                                 old_metrics: &OldMetrics) -> Vec<(RankingId, Metric)>;
    fn update_after_bye(&mut self, phase_data: &DivisionData, bye: &Bye,
                        old_metrics: &OldMetrics) -> Vec<(RankingId, Metric)>;
}
```

`default_metric_value()` seeds every ranking and names the metric the
calculator owns. A calculator depending on another (Buchholz on points) reads
the pre-update values through `OldMetrics::of::<M>()` and the new ones in
`DivisionData`, which is why calculators run in dependency order.

**The order of the results does not matter.** Whatever the order in which the
results were reported and the byes reached, the same results and byes give a
calculator the same metrics (a ranking knocked out twice is out since the
earlier round, not since the one reported first). So the metrics of a division
can be calculated again from its matches and byes as it keeps them, e.g. after
a result was corrected in place (issue 16), without remembering the order they
counted in. A test plays a schedule in several orders with every registered
calculator, each with the calculators of the metrics it reads.

**A calculator states its metric as a type.** It implements `Calculator`, whose
associated `Metric` (with its `Default` as the starting value) is what
`after_match` and `after_bye` return, and registers with
`register_calculator!`, which implements the axis by boxing; it declares the
metric it provides with `provides_metric::<Self>`. The compiler thus checks
what the axis can only state: every returned metric has the type of
`default_metric_value()`, and the provided fact names that type. This is the
shape of `RankingCriterion` + `register_criterion!` for slice rankers. The
boxing stays where it was, one allocation per updated metric; collecting the
boxes into a new `Vec` adds one allocation per calculator and update, not
measurable on `large_tournament`.

- **The matches a ranking played are core data** (`Ranking::played_matches`, in
  report order, but those played before the metrics were last calculated anew
  by round), not a metric every opponent-based metric had to require and that
  was cloned on every result.
- **Comparison stays typed.** `rank_by` looks up its metric once per ranking of
  the slice and sorts the typed values, so a comparison neither looks up nor
  downcasts. Each criterion sees only the slices still tied. One sort over
  pre-extracted columns of every metric was measured ~20% slower on
  `large_tournament`.

**Ranks are computed when the standings are read**; only the metrics are
stored. `Division::standings` ranks the rankings by the phase's slice rankers on
every call and returns them best first, each with its rank and its unique rank
(the rank, ties broken by the initial unique rank). The standings borrow the
division, so they are never stale; a reader asks once and keeps them. A format
asks through the `DivisionView` it schedules with, as a Swiss system will once per
round; the standings count every result reported and every bye reached.
Sorting after every result made each replay (undo, redo, loading, editing a
phase) sort once per result in the log, about 90% of its time. Natively, on the
`large_tournament` benchmark (1000 entrants, 5000 results, every metric, four
criteria):

| ranks | replay (`full_tournament`) |
|---|---|
| sorted and stored after every result | 644 ms |
| computed when the standings are read | 58 ms |

Reading the standings there sorts once: 0.08 ms.

Rejected: string-keyed metrics; a fixed `RankData` comparison per ranking type;
discovering produced metrics by running calculation; recomputing all metrics
per result (cost grows with the tournament on the hottest path); ranks stored
and sorted after every result (most of a replay, for standings nobody reads in
between); a cache of the standings in the phase (interior mutability, for a
sort of 0.08 ms); computing the metrics when read as well (most of the
remaining replay, but every calculator would be rewritten from its incremental
updates).

## Scores

Points and the tiebreaks built from them are compared, sorted and hashed, and
must be identical after a replay on every platform.

**They are `Score`, a finite `f64` with a total order**: never NaN or infinite,
`-0.0` made `0.0`, so `Eq`, `Ord` (`total_cmp`) and `Hash` (the bits) agree; a
non-finite result panics.

- **Deterministic**: `+`, `-`, `*` are exactly rounded by IEEE 754 natively and
  in wasm; scores use no transcendental functions.
- **Exact for what is played**: scoring systems count in halves or quarters,
  which `f64` holds exactly. A field that must rule out values like `0.1`
  narrows itself with `#[plugin(multiple_of = 0.25)]`.
- A wrapper was needed anyway, since `FieldType` and float types are both
  foreign to the engine.

Rejected: plain `f32`/`f64` (no `Eq`/`Ord`/`Hash`, NaN); `OrderedFloat` (orders
NaN instead of ruling it out); an `i32` of quarters (own parsing, display,
serialization, rounding of products); `rust_decimal` (16 bytes, slower);
`fixed` (lossy display and parsing, odd serde form); rationals (gcd and
cross-multiplication on the hot path).

## Ranges of numbers

A numeric field states its numbers in the schema, so a UI can show and check
them before anything is built.

- `FieldKind::Integer(IntegerRange)` always has `min` and `max` (the type's
  bounds unless narrowed) and `multiple_of` (1 unless narrowed). A bound is
  *stated* if chosen for its meaning, else only a *limit* (`u32::MAX`); a UI's
  description names only stated ones. `FieldKind::Decimal(DecimalRange)` has
  each optionally.
- **`multiple_of` is anchored at 0**, as JSON Schema's `multipleOf`; `min` and
  `max` are multiples. For decimals it is a whole number or a power of two, so
  `%` checks it exactly.
- **The type declares, a field narrows** (`FieldType::kind`, then
  `#[plugin(min, max, multiple_of)]`), never widens. An impossible narrowing or
  a default out of range panics when the schema is built.
- **Checked by the schema and by the type**: `FieldKind::walk` rejects with
  `ConfigError::OutOfRange`, and the type's `Deserialize` still checks, since
  logs and snapshots load without a schema.

Rejected: a step anchored at `min` (HTML's `step`: depends on two declarations,
inexact for decimals); checking only in `Deserialize` (late, and tells a UI
nothing).

## A choice among named answers

Fields have no kind choosing among named values. A choice of three where one
means "none of the two", e.g. the Dutch system's colour of the top player in
round 1 (white, black, or drawn by lot), is an `Option<bool>` whose field says
what leaving it out means (`#[plugin(none = "drawn by lot")]`, `Field::none`,
translated as `.field-<name>-none`). A form shows an optional yes or no as one
choice of three (the GUI: a group of radio buttons, leaving it out first); a
summary and a mark name the meaning of no answer instead of "not set".

Rejected for now: a choice field kind in `plugin-factory` (the derive, the
schema, drafts, the app's forms, the GUI, the CLI and translations, for one
field); a plugin axis of fieldless plugins per setting (each a tag, a page of
the manual and translations); two fields, one of them ignored by the other,
which every form would show. **Revisit** once enum-like fields recur: then a
choice kind is added and such `Option<bool>`s become enums, with a converter of
the saved files once released.

## Consumer data on entities

Consumers attach data core never reads (a table, a database id, a club).

**It lives in a `TypeMap` field on the entity, and enters through the log at the
transition where it becomes known.** Determinism forces the second half: a
factory at creation could only compute derivable data, which needs no storage.
A field on the entity (not a side map) makes it reachable from a bare `&Match`
(`r#match.annotation::<TableNumber>()`).

- **Entrants** are written by `AddEntrant`
  (`Entrant::new(id).with_annotation(..)`).
- **Matches** are annotated by the format when scheduling
  (`NewMatch::new(..).with_annotation(..)`). Consumer annotations of a match
  need a second step, *planned* as an `AnnotateMatch` transition; the `Option`
  on lookup is honest, as the annotation does not exist at birth.
- **Rankings** get nothing: data fixed at the start derives from the entrants,
  data evolving with results is a metric.
- The cost is accepted: an empty `TypeMap` (56 bytes) does not allocate.
  `TypeMapValue: DynClone`, since `apply` clones its payload on every replay.

**Personal data stays out of the log.** Names and contacts must be deletable,
and a log replays as written. So they live in `People`, keyed by `EntrantId` and
saved next to the log, keeping everyone ever entered, since undo can bring them
back. Renaming an entrant changes only its `Person`, at any time; being in no
log entry, it is no action of a session's undo.

Rejected: a sparse `Map<MatchId, TypeMap>` on `Phase` (unreachable from a bare
`&Match`); consumer side-tables in general (in neither persistence path, not
undone); a core `name` field (no principle to refuse the next field); generic
entities (below).

## Why entities are not generic

`Competition<E, M, R>` with the library working through traits is the natural
idea, and fails on three blockers verified against `typetag` 0.2.23's source:

1. Generic entities make `DivisionData<M, R>` and so every plugin trait generic,
   and `typetag` rejects generic traits for deserialization
   (`tagged_trait.rs:7`), so `Box<dyn PhaseFormat>` would lose `Deserialize`.
2. Reusable third-party plugins need generic impls
   (`impl<M: MatchLike> PhaseFormat<M> for RoundRobin`), which `typetag` rejects
   too (`tagged_impl.rs:7`).
3. A generic `AddEntrant<X>` cannot be registered for the log, so core could
   ship no loggable transitions.

One `Extension` parameter with associated types per entity avoids 1 and 2 but
not 3, buys only non-optional access where `Option` is honest anyway, and cannot
compose: a CLI, a web layer and a third-party scheduler could not annotate
independently. Generics would only decide the *type* of consumer data, never how
it arrives, which is the actual constraint.

## Core-owned identity

Ids are deterministic so replay reproduces them: `MatchId`, `RankingId` and
`ByeId` are UUIDv5s of their content (the rankings, plus the round for a match
or bye), so a match is identified by who plays it in which round.

UUIDs are no good for human input, so a match also has a number:

- **A format schedules a `NewMatch`; the phase stores a `Match`** with a
  `number: NonZeroU32`, so no reader needs a fallback.
- **Numbered in scheduling order unless the format asks**
  (`NewMatch::with_number`, unique within the phase, checked in debug builds).
- **A bracket numbers its pairings from the start** (`BracketPairing::number`,
  by round, skipping pairings that can only be byes), so a semifinal keeps its
  number whichever quarterfinal ends first, and a side not scheduled yet reads
  "Winner of 9". The numbers follow from the tree, fixed once it is built, so
  `BracketBuilder::build` works them out and every pairing stores its own,
  rather than every reported result walking the tree again; a bracket saved
  before format 4 gets them from the converter.
- **Not part of the identity**: `MatchId` excludes it, so old logs replay and
  get their numbers on replay. Numbers are per phase.

Rejected: the insertion index (a knockout's match not scheduled yet has none to
be named by); a number annotation (every reader needs a fallback); a
`PhaseFormat::match_number` method (format code at every reader); the number in
`MatchId` (breaks saved logs).

## Rounds and stages

**A round is a scheduling slot, nothing more.** `Match::round` is a
`NonZeroU32` with a contract: a ranking plays at most once per round, and its
later rounds are played after earlier ones. Core relies on that alone (the
check, `MatchId` telling rematches apart, metrics like `RoundOfFirstLoss`).

**Stages are a typed annotation written by the format** (e.g.
`KnockoutRound::RoundOf(8)`, `KnockoutRound::ThirdPlace`), since the round alone
cannot tell the final from the match for third place, or a winner-bracket from a
loser-bracket round. Consumers name a stage through `PhaseFormat::stage`, a
`Stage` (a `Phrase`: key, numbers, English `Display`) they translate. Formats
without stages attach nothing.

Rejected: names as strings in core (language-dependent, an untyped bag); a core
enum of round kinds (closed); a format-defined round type (unrelated types to
order, virtual calls on the hot path); consumers interpreting the round number
(cannot tell stages sharing a round).

### The rounds and sides of a round robin

The second versions of the round robin and the random rounds play FIDE's Berger
tables (Handbook C.05, Annex 1; `round_robin/berger.rs`): the pairings, the
order of the rounds and the sides as printed, with an odd number of entrants
the highest number being the bye. FIDE prints them for up to 16; larger ones
follow the same rule. The numbers are drawn by lot from the division's seed.
Chess clubs know the tables, and they balance the sides on their own: in a full
round robin everyone has each side equally often but for one match and never
three times in a row, in its first rounds alone the counts differ by two at
most. The sides are balanced whether or not they
[have roles](#roles-of-the-sides).

- **A round robin ends with the match of the top two seeds.** Its drawn numbers,
  all but the highest of the table, are turned until the two meet in the last
  round, which exactly one of the turns does. So the seeding decides that match
  alone, and the lot the rest.
- **Random rounds play the first rounds of the table**, without that turn: more
  rounds then keep those drawn, so that rounds can be added after results. The
  lot of the numbers draws who meets whom.
- **Only the matches added for a late entrant balance the sides by a rule**
  (`round_robin/sides.rs`), since they are in no table: match by match, side A
  gets whoever had it less often, else whoever had side B last. The matches that
  stay count with the sides they have (their results and ids hang on them): in a
  round robin those of every round, which keeps the counts two apart at most
  (three in one of 312 groups simulated with four late entrants); in random
  rounds only those up to the round of the match, since rounds added later would
  otherwise change the sides of matches with results. The rounds added come last.

Matches changed by hand have the sides the operator gives them. A knockout with
results can hardly be changed to a round robin, whose first round is another.

The first versions go around the circle of the circle method step by step (random
rounds: in steps drawn by lot), where the top two meet about halfway and the
last seed of an even number is on side B throughout. They are frozen together
in `deprecated/round_robin_v1`, where random rounds share the frozen circle and
late entrants of the round robin, as the latest versions share theirs.

Rejected: numbers by the seeding instead of by lot (the top two would meet in
round 2, and turned to meet last, everyone's opponents would follow from the
seeding, the same in every group); the circle method in steps of half the
circle, with a rule balancing the sides match by match (keeps the first round of
a knockout, but is no table anyone knows, and random rounds differ by three);
only balancing where the sides have roles (turning the roles on after the start
would swap the sides of matches with results); a setting of the formats, off for
saved phases, instead of second versions (far less code than the frozen copies,
but an option hardly anyone needs).

## Byes

A ranking without a match in a round (odd field, a bracket not full, sitting a
Monster DYP round out) often scores anyway, and only the format knows whether a
missing ranking has a bye, was knocked out or is not scheduled yet.

- **A bye is an entity of its own, scheduled by the format**: `Bye` holds its
  ranking, round and annotations; the format returns `Schedule { matches, byes }`
  and the phase stores byes apart from matches. A ranking is in at most one
  match or bye per round; the bracket formats copy a pairing's annotations onto
  its bye, so its stage can be named.
- **A bye counts once its ranking reaches it** (`Bye::is_reached`: no open match
  of the ranking in an earlier round), as if it were a match reported as soon as
  playable. For a format scheduling round by round that is when it is
  scheduled; for a round robin, which schedules everything at once, later, so
  the standings never count a bye of a round the ranking has not reached. Then
  `MetricsCalculator::update_after_bye` runs. After a result only the byes of
  that match's rankings are checked.
- **`update_after_bye` has no default**: whether a bye counts differs per
  metric (points: configurable; rounds of loss: no; Buchholz: the bye's points
  count for opponents), and the compiler makes every calculator answer.
- **Scheduling byes alone schedules again once one is reached**: a round of
  byes alone (too few present for a match) has no result to make the format
  schedule what follows, so the division asks it again at once, until it
  schedules a match or reaches no bye. A schedule with a match does not ask
  again: the format knew of its byes, and the match's result will.
  A format pairing when asked offers the next round to pair instead (see
  [Pairing when asked](#pairing-when-asked)).
- `WinsDrawsLosses` counts byes (not as matches played); `PointsCalculator`
  scores them with `points_for_bye`.

Forfeits are not byes but match results.

**Absences.** A ranking of a started phase is marked absent from a range of
rounds (`MarkAbsent` of an `Absence`: its ranking, first round, last round or
none for every round from the first on, and its `AbsenceKind`: a full-, half-
or zero-point bye asked for, or absent without one, as FIDE's Tournament Report
Files tell them apart). One mechanism covers a bye asked for, an absence,
open-ended, a withdrawal, and the rounds a late entrant missed (#65). Whether a round was scheduled does not matter,
whether it was played does:

- **A match of a round absent from that has no result is lost by forfeit** by
  the absent side as soon as both exist (when marked, or when scheduled later),
  a double forfeit where both sides are absent; a forfeit decided by one side's
  absence is corrected in place to a double forfeit when the other side is
  marked absent too, where the format accepts the correction, and reported so
  in a knockout (below). A team is absent if one of its rankings is. A reported
  result is never touched: a round played cannot be covered.
- **A bye asked for is refused for a round already paired for the ranking**,
  as in chess, where byes are asked for before the pairing. An absence without
  a bye asked for covers such a round. A round paired without a match for the
  ranking gives it a `Bye` of `ByeKind::Absence(kind)` (its id as any bye's, so
  a ranking has one per round), when marked and when the format schedules the
  round, so every ranking has a match or a bye in every round paired; the
  format leaves it out. Not in a bracket: it schedules a round match by match,
  so it may still pair the ranking in a round others are paired in already, and
  a ranking knocked out misses nothing.
- **A bye the format gave the ranking becomes one of the absence**, worth the
  points for an absence, 0 by default, so that a no-show of an odd field does
  not score for the round of its bye; one that had counted recounts the
  division. A withdrawal does the same with the byes of the rounds it covers;
  one saved by 0.6.0 or earlier leaves them as they were
  (`WithdrawEntrant::voids_byes`, false where a save does not say), since it
  has to replay as played. Not in a bracket, where the ranking does move on by
  the bye.
- **New matches never include a ranking absent from their round, where the
  format can help it.** A format pairing round by round leaves it out (the
  Monster DYP draws among those not absent); one scheduling everything when the
  phase starts does so trivially. A format that has to pair a ranking where it
  stands, a knockout's bracket, pairs it all the same, and the match is lost by
  forfeit at once: the opponent's walkover, which every metric and the cross
  table see as a match won. Only a format taking no double forfeit (an earlier
  version of the double elimination) takes absences only of rounds with a
  match or bye of the ranking already, since it might pair two absent rankings.
- **A match decided by an absence is derived until it is edited; then it is a
  reported result** (`CompetitionStateMachineExt::report_over_absence`). One
  action of existing entries, so nothing new is saved: the absences covering
  the match end before its round, are marked again from the round after it on
  where they went on, and the match is reported as entered. Marking the second
  no-show of a knockout match absent does the same by itself
  (`CompetitionStateMachineExt::mark_absent`), since the bracket has moved the
  winner on and takes no correction to another; their own absence from the next
  round on is marked before the report, so that the bracket knows of every
  absence when it moves on. It works in a final too, though the first absence
  has finished the phase. Results since the match, and a phase started from it,
  are in the way: a dry run finds them, the change is refused naming them, and
  the log stays as it was. That refuses more than necessary in a double
  elimination, where a match of the loser bracket played after the walkover may
  not depend on who won it. An entrant of the match who withdrew is in the way
  as well: a withdrawal starts with the first round without a result, so
  replaying it would cover the match again; it is taken back first.
- **Taken back by undoing its entry, changed by replacing it**
  (`take_back_absence`, `change_absence`): no transition of its own, and the
  conflicts with later results are found as for any change.
- `PointsCalculator` scores each kind with an expert field (1, 0.5, 0, 0 by
  default); `WinsDrawsLosses` counts each kind apart from the byes the format
  leaves (`byes`), so Buchholz and the like see the points as for any bye.

**Withdrawals.** An entrant withdraws from the whole competition
(`WithdrawEntrant`; taken back by undoing its entry, `reinstate`): their ranking
of the latest started phase they play in, the one placing them in the
competition, is absent to the end from the first round it has no result of
(`DivisionData::withdrawals`, kept apart from absences and going before them),
so its matches left are lost by forfeit, a team's with any of its members.
Results it has stay, also for its opponents' metrics (FIDE's way of counting
unplayed games is #132), but it ranks after every row not withdrawn, in its
division's standings, its phase's and so the competition ranking, by its
results among the rows withdrawn: one rule everywhere, rather than a row standing
by its results in its phase but last in the competition. It goes on to no later
phase: each row of the overall standings has a `place`, which sources take; it
is the unique rank, unless a withdrawn row holds a place, so the next place
moves up (a phase taking the last places may get fewer). Whether a field fits
the teams of its phase is judged without those withdrawn, too. A row withdrawn
from a finished phase while a started phase had taken places of it after its own
holds its place (`Phase::held`): nobody moves up past places taken, and the phase
taking the place held starts one short. In groups, those behind the entrant in
their group may still overtake others in the overall standings; a start then takes
whom no started phase holds, as after a correction (*Phases, divisions and
qualification*).
Refusing that withdrawal instead would leave the operator no way to record an
entrant who has left. A phase not started yet takes no place of the
registration with the entrant, without moving the next one up, since the phases
of the registration started with the competition.

Rejected: an entity of its own with a calculator hook of its own (every
calculator answering what a bye already answers); separate transitions for a
bye asked for, an absence and a withdrawal (the same rule thrice); a
transition taking an absence back (the log undoes and replaces any entry);
dropping a scheduled match of an absent ranking (its opponent loses a result
it was paired for; a forfeit is what happened); a bracket played again from its
results when the second no-show of a match is marked absent (it refuses less in
a double elimination, for a second way to play a division, which every format
with a bracket and every replay has to keep right); for a withdrawal, removing its
matches left instead of forfeiting them, or a choice per phase (e.g. by the
share of matches played, as some sports' rules have it): the same reason, and
the forfeits already keep a withdrawn entrant's results from distorting the
others' (a forfeit win counts as such, and tiebreaks can tell it apart).
Rejected too: ranking a finalist who withdraws before the final by the round
reached, as the runner-up many sports would make them. It would split the one
rule by format, and rank saved competitions differently, for a rare case with a
way out: a finalist marked absent instead loses the final by forfeit and is
second. More than three sharing third place win no bronze, though (the app's
`Medal`), as the losers of the quarterfinals do once a finalist and the loser
of a semifinal have withdrawn. That goes by how many share the place, whatever
the reason: telling withdrawals apart would take a second ranking without them.

**Late entrants.** An entrant arriving after the start joins a running phase
taking places of the registration whose teams are single entrants and whose
format takes them (`AddLateEntrant`: the entrant, the phase, their place by
rating and an `AbsenceKind`; `PhaseFormat::accepts_late_entrants`). No operator
choice decides where they go, but rules of the plugins dealing the field: the
transition carries the place in the registration their rating gives (the app's
count of those rated as high or higher; none if unrated), as FIDE lets a late
entrant be inserted by rating, and the competition keeps it
(`Competition::joined_late`) to compare later late entrants by. The phase's
`Draw` picks the division (`Draw::late_division`: back and forth where the
snake deals next, at random one of the smallest by lot, in blocks the first
level with a ranking rated below them, the last if unrated), its `Seeding` the
initial unique rank there (`Seeding::late_position`: by rank before the first
rated below, at random by lot), the ranks from there on moving back by one.
Then the format fits them in (`PhaseFormat::take_late_entrant`), returning a
`Replan`: open matches and byes dropped, matches and byes added. By default
nothing: a format pairing round by round (the Monster DYP in the Swiss system,
the Dutch system) pairs them from the next round it pairs on (see
[Pairing when asked](#pairing-when-asked): one joining before the operator
pairs a round plays it), and where a format leaves them out of rounds paired so
far they are absent as the kind given from each run of them
(`DivisionData::missed`, kept apart from the absences the operator takes back or
changes), with a bye of that kind in each. A bye dropped that had counted
recounts the division. They have the lot after every other and no place of the
registration, so no phase taking places of it shifts; they are placed by their
phase as anyone else, and withdraw as anyone else. Taken back by undoing the
entry, refused where later results depend on them.

A round robin keeps its rounds: every ranking has one match or bye per round,
but for a catch-up (`Match::is_catch_up`), a match of the late entrant in a
round under way (up to the last round with a result not forfeited for an
absence, or the first with an open match but a catch-up if later) next to its
opponent's match there, at most one per ranking and round. Catch-ups are what
the operator finds hard to fit in, so they come first in what is minimised;
each costs two byes later, and an extra round costs more than a catch-up. The
rounds are as many as the new size needs where that fits. Joining an odd number
the late entrant plays the ranking with the bye in each round, then catch-ups,
one matching of rounds to opponents growing from the byes filled (a minimum-cost
assignment of the fewest catch-ups per join used up the byes of rounds under
way that later late entrants need, and needed extra rounds three times as
often). Joining an even number, two rounds are added: the byes are filled, the
rounds under way first; every planned round left is split (X–Y becomes the
late entrant against X, Y has a bye, X–Y moves to a new round, the moved
matches an edge colouring of the new rounds), the rankings given a bye by a
split all different where that can be, so later late entrants find byes to
fill; the late entrant plays in the new rounds whom they leave free; catch-ups
for the rest. Where nothing fits, one more round and again; with more rounds
than needed the late entrant may sit out a planned round, and a plan that
always exists ends it. The searches count steps, not time, so a replay plans
the same. Only open matches move; one played ahead stays in its round.
Simulated on groups of 3 to 30 taking up to six late entrants, one or two
never needed an extra round; with three to six in the first rounds, one or two
joins in a hundred did, nearly all of the fourth or later.

Random rounds keep their number of rounds, also where they are a full round
robin of a small group (they would grow past the rounds asked for). Nobody
needs to meet everyone, so the late entrant needs only a match or bye per round
and no opponent twice, and nobody else may get a match more than the others (a
catch-up would be one, which counts in a ranking by points) or a second bye.
The byes are filled first, the rounds under way first, by a matching of rounds
to the rankings with a bye there (joining an odd number, every round); in each
planned round left an open match X–Y is split by lot (`DivisionData::rng_of_late`):
the late entrant plays X, Y has a bye, Y one without another bye, all different,
found by a search counting its steps; a planned round where nothing fits gives
the late entrant a bye (none in simulations of groups of 3 to 30); a round
under way without a match they miss, absent as for a format pairing round by
round, where no bye can be asked for (`NoAbsenceByes`).

Both fill the bye of an absent or withdrawn ranking as any other, the match
lost by forfeit, since skipping it could add a round for that match alone; only
the rounds an earlier late entrant missed are not filled.

Rejected: the operator choosing the division and the pairing number (the draw
dealt the field by a rule, a late entrant should follow it); late entrants in
a bracket; moving played or running matches of random rounds to a later round
to make room in the rounds under way (a match's id derives from its round, and
a finished or running match keeps it); matches without a round for a
round robin (the round orders the matches, names a bye and identifies a match);
the round robin drawn anew (matches players have seen change); the next free
pairing number (a strong late entrant would be paired as the weakest); a place
at the end of the registration (a phase taking places of the registration not
started yet would take them, and a phase taking an open-ended range besides the
one they joined).

Rejected: one `Match | Bye` enum for calculators (an arm that never runs); a bye
as a match without opponent (every calculator silently wrong); a phantom bye
ranking (gets metrics and a rank); inferring byes from gaps; the format stating
a bye's worth (the points calculator's concern); a default no-op hook; counting
a bye when scheduled (a round robin's odd field led with future byes); hiding
unreached byes only in the standings (metrics stay wrong).

## Pairing when asked

A format pairing each round on the standings of the rounds before it (the
Dutch system, a Monster DYP by points) pairs a round only when the operator
asks for it, round 1 included, since a round paired cannot take absences, byes
asked for or late entrants any more. The format declares it
(`PhaseFormat::pairs_when_asked`), and its division schedules nothing for it on
its own, neither at the start nor after a result. Once every match of the
division has a result, `Division::round_to_pair` names the round the format
pairs next (`PhaseFormat::next_round`; none once the last round is paired),
and `PairRound` (phase, division, round) pairs it: one transition per division,
so groups finish their rounds apart. Before it the round is prepared: absences
and byes asked for, withdrawals and late entrants all take effect in it. Undoing
it unpairs the round. A phase is not finished while a division has a round to
pair. A round of byes alone (nobody left to pair) is followed by the next round
to pair; a round no pairing fits pairs nothing and ends the phase (the Dutch
system keeps the round, `unpaired`, so that it is not offered again). The app
tells it by the `PairRound` that scheduled nothing
(`Session::rounds_without_pairing`), and keeps saying so in the rounds and the
settings; the round is unpaired from the last one.

`PairRound` applies only to the round to pair, so a change that would leave a
pairing in the log on another round is refused, as one leaving a result
without its match is: a result of the round before a round paired is not
undone, nor an absence or withdrawal taken back that it was paired on, until
the round is unpaired. A result replaced by another leaves that round complete,
so the `PairRound` still applies, but may pair other matches, which is asked
about (see [Correcting a result](#correcting-a-result)). The dry run of a change
names the pairings in its way next to the results (`Conflicting::Pairing`, see
[Undoing a change by what it did](#undoing-a-change-by-what-it-did)).
Unpairing is an action of its own, not only undo
(`CompetitionStateMachineExt::unpair_round`, the app's `unpair_round`, the
CLI's `unpair`, the GUI's *Unpair round N* while no match of the round has a
result): an undo entry of the division's latest `PairRound`, refused while a
result depends on it. A late entrant joins as before: a round paired before
they joined leaves them out, unpairing it or not.

**The log always holds the pairings.** Whether a round is paired by the
operator or as soon as it can be is no setting of the format or the
competition: every round is a `PairRound` in the log, however it came to be
appended, so a convenience pairing on its own (a preference of the screen, a
competition run without an operator) would change nothing saved. For now the
operator always asks (the CLI's `pair`, the GUI's *Pair round N*); where such a
convenience belongs, and how other programs do it, is open. Saved phases of the
versions pairing on their own (the Dutch system 1, the Monster DYP 2) hold no
`PairRound` and keep pairing as they were played, as plugins of their own (see
[Versions of a plugin](#versions-of-a-plugin)): the Dutch system 2 and the
Monster DYP 3 pair when asked.

Rejected: one transition for every division of a phase (a group waiting for
another); a field of the format saying whether it pairs on its own (the log
would differ by a convenience); a hidden flag of saved phases set by a
converter instead of new versions (see *Versions of a plugin*); refusing a
`PairRound` that pairs nothing once its round is not the one to pair, so that
undoing a result of the round before unpairs the round after it on the way (a
side effect the operator would not see, and an entry without effect left in
the log); unpairing by undo alone (the undo of a session reaches only its own
latest actions, and none after reloading).

## Changing matches by hand

The operator changes the matches of a division by hand (`ChangeMatches`, #4):
open matches and byes the format left dropped, matches and byes added, in
rounds paired already, e.g. two players of a round swapped, a match moved to
another round of a round robin, or the bye given to someone else. The log
holds what changed, as a delta: the matches and byes dropped by id, those
added by their rankings and round (a match may be added `WithoutRoles`, see
[Roles of the sides](#roles-of-the-sides)). It is appended after the pairing,
which stays as the format paired it, so a replay never asks the format again
for a round changed by hand.

- **One rule for every round touched:** after the change each ranking has at
  most one match or bye there and at most one catch-up, and every ranking that
  had any of them still has one. A finished match is never dropped (its result
  stays, also for a round changed around it), nor the bye of an absence (it
  goes with the absence).
- **Catch-ups are a layer of their own.** A catch-up is the only match of the
  late entrant in its round but an extra one of its opponent, so it is added
  only in place of a catch-up dropped in its round that shares a ranking with
  it: the late entrant gets another opponent, or plays a match of its own, or
  has a bye, and playing twice in a round stays the late entrant's exception.
  Dropping it alone would leave the late entrant nothing in the round, which
  the rule refuses; the app gives it a bye then. A match added is none the
  round has already (a catch-up next to the same match would have its id).
- **The format says whether it takes a change**
  (`PhaseFormat::accepts_changed_matches`, no by default): it schedules on from
  the matches as changed, so only a format deriving what it schedules from the
  division takes one, as the Dutch system and the Monster DYP do, pairing each
  round on the rounds before it, and the round robin and random rounds,
  scheduling every round at the start; a late entrant is fitted into the rounds
  as changed. A knockout keeps its bracket, which a change would contradict. A
  format may refuse matches it would never schedule: of one ranking against
  one, or of two against two for the Monster DYP.
- **The matches added are numbered after every match**, as scheduled matches
  are, but each stands in the round where one dropped stood, in the order of
  both, so that the others keep their boards ([Places](#places)); a bye dropped
  that had counted recalculates the metrics of the division
  (`Division::recount`), a bye added counts once reached.
- **Unpairing a round takes back the changes of its division's matches since
  its pairing** (`CompetitionStateMachineExt::unpair_round`), in the same
  action: they apply only to the round as paired. The dry run of a change names
  a change of matches in its way (`Conflicting::Change`) next to results and
  pairings.

- **Rematches are pointed out, not refused** (`Session::rematches`, #241): the
  arbiter decides. One rule serves every format: a match the round does not
  have yet, between two teams that have a match in any other round of the
  division, a later one too (a round robin has scheduled it already), but for
  one decided by a forfeit, which may be repeated in a Swiss system. In a
  Monster DYP only the same two teams meeting again counts: its single
  opponents may meet as often as its settings allow.

Not yet: setting a round the format paired nothing in (the Dutch system finding
no pairing, which an imported history may need, #128): a change adds only to
rounds paired already.

Rejected: a pairing given to `PairRound`, replacing its entry to change a round
(the round would be the format's pairing no more, and replacing an entry
recomputes what it applies to); the round as it should be instead of a delta
(a replay would depend on which matches are open then, e.g. after a result
before it was undone); transitions of their own for a swap, a move and a bye
(one delta covers them all); catch-ups kept as they are (the late entrant
could not get another opponent, nor be spared a match that cannot be played);
catch-ups added freely (anyone could play twice in a round).

## Places

A match can be started, which lists it as being played, and a competition may
name the places its matches are played at (courts, tables, boards), so that a
match is started at one. Two transitions: `SetPlaces` holds the whole list of
the open places and always applies, `StartMatch` a match and its place, if any.
A start is an offer: a result is reported without one just the same.

- **Whether a match is played is told on reading** (`Competition::playing`). The
  competition keeps the matches started, each with its place; one is played
  while it has no result. So reporting a result, the hot path, knows nothing of
  starts and places and still frees one; a match reopened is played again where
  it was started, even if another is by now, and then both are listed there.
- **A start applies only to an open match**, and so stands in the way of whatever
  would unschedule the match or give it a result: unpairing its round, reopening
  or editing a result it was scheduled on, taking back an absence or a
  withdrawal, editing its phase or undoing its start. That is refused, naming the
  matches started (`Conflicting::Start`, `Obstacle::Started`), whose starts are
  taken back first; results in the way are named before them. A round changed by
  hand (`ChangeMatches`) drops no match started either: its start would be left
  without a match, on no screen to be taken back, and keep the round from being
  unpaired.
- **Taking a start back undoes its entry** (`take_back_start`) rather than adding
  one that ends it, as an absence or a result is taken back: the start was a
  mistake, or the match does not go on. A match is moved by starting it again
  elsewhere; taking it back then undoes every start of it as one action.
- **What may be started where is the app's to check** (`Session::start_match`): a
  free place on the list, and no entrant of the match playing another. Checked by
  the engine, starts at one place, or a start and a change of the list, would
  stand in each other's way on replay, e.g. once a result between them is
  undone. Whether another match of a player comes first is not asked, since the
  order of play is a suggestion.
- **A place is its name**, as the signs in the hall have it (*Centre Court*,
  courts 5 to 8), so renaming one closes it and opens another. A place closed
  keeps its match until that is finished.
- **Since when a match is played** is the `EntryMeta` of its first start
  (`PlayingMatch::since`), wherever it moved, so nothing about it is stored, and
  how long matches took can be told from any saved log.
- **The app** (`session/places.rs`) lists the matches played apart from those
  to play next (`Floor::playing`, `Floor::upcoming`) and the places free
  (`Floor::free`). A name typed finds the matches played first, since a result
  coming in is mostly of one of them; the number of matches ready leaves them
  out.
- **The screen** calls them *Courts and tables*, since a place is a rank
  elsewhere (`tournament-gui/src/courts.rs`). They are listed in a dialog from
  the heading of *Matches*, where they open and close while playing, and before
  the start from the page *How it is played*, as they are part of that. There
  the button is quiet and optional: no step of the checklist, and nothing asks
  for what few need. The floor lists the matches played first, by court, since the next
  result is mostly one of theirs, then those to play next. A row says
  the court and since when with its round; one upcoming has a button naming the
  first court free, the others a step away in the dialog that also moves a match
  and takes its start back. One out of turn has the same buttons, only quieter,
  and one a player of which plays has none. Without courts listed, the row has a
  quiet *Start*, and once started *Take back*; with them, no start without a
  court is offered. The
  buttons stand beside the match's number, where they widen no column of the
  names. Starting moves the focus to the next match to start, and like a report
  it ignores the second click of a double click, under which the next match has
  moved.

**A round at once.** Chess, bridge and a quiz start every match of a round
together, each at its board. That is a setting of the competition,
`SetPlaces::round_at_once`, off by default and chosen in the dialog of the
places, where one match after another is the other choice.

- **Its matches need no start**, and none is offered. One started before that
  was chosen stays started, since it still stands in the way of unpairing its
  round: its row says so and takes the start back, but names no court, as the
  board says where it is played. Changed back, it is played at its court again.
- **Boards are derived, never logged** (`session/boards.rs`,
  `ListedMatch::board`): the k-th match of a round is at the k-th place listed,
  or at board k beyond them. So pairing a round starts nothing, and unpairing it
  leaves nothing behind. The order is that of scheduling, the top pairing first
  in the Dutch system (*The criteria of the Dutch system*), or that of the
  numbers where the format numbers its matches itself, as a bracket does. A match
  changed by hand stands where the one it replaces stood, though its number is
  new, so that nobody else changes seats.
- **A group keeps its boards**: it begins after as many as the groups before it
  could need, everyone playing, not after the matches they have in that round.
  Groups pair and finish their rounds each on their own, so counting those would
  move a group in the middle of its round or give a board twice. The price is a
  gap where a group plays fewer, e.g. parallel knockouts after their first round.
  Two phases side by side both begin at board 1; their names tell them apart.
- **The floor stays the same screen**, only that the matches to play next come by
  round, then by board, since the order of the boards is that of the hall, and
  that none offers a start. A match of a later round is out of turn as ever, so
  the round being played is what is ready.
- **The board leads the row, the number follows it**, each by its name (*Board
  2*, *Match 17*), since a typed result goes by the number.

Rejected: a start that always applies and stands in the way of nothing (a round
is then unpaired under the people playing it); adding, closing and renaming a
place by an id, and freeing it with the result (more transitions, state to clear
in the hot path, and conflicts to explain); a kind of place (court, table) and a
number, which the app could translate (the hall's names are not, and every sport
would need its word); places in the browser alone (helpers' devices have to
agree on them); the time as data of the match (clock times in replayed state).
Accepted: of two devices changing the list at the same time, the later list
counts.

## The draw of a Monster DYP

A Monster DYP draws partners and opponents anew every round. Its draw stays
random (strong and weak players teamed up are the fun of it) but avoids
teaming up two rankings more often than `max_same_partner` and letting them
meet more often than `max_same_opponent` (defaults 1 and 2: with 1, small
fields would run out of opponents early). With `swiss`, teams of as many
points together play each other.

- **One pairing function** (`monster_dyp/pairing.rs`) pairs up items by a cost
  of a pair that is only `Ord`, so pairings are compared by their costs, the
  worst first. Greedy, most constrained first: the item whose best partner
  left costs most, then the one with the fewest such partners, takes its best
  partner; each item counts its best partners left and looks again only when
  none is left, about `n²` costs per pairing. Then a local search: two pairs
  swap partners while that lowers the worse of their costs, or keeping it, the
  better. Ties go to the earlier item, so the round's single shuffle is all the
  randomness, and items all equally good pair in shuffled order.
- **A round**: the rankings of the fewest byes sit out, of these the ones with a
  bye in the round before (an absence's too) last, as waiting twice in a row is
  what players notice, then in Swiss those of the fewest points first; the
  others pair into teams by how often they were partners beyond the most, the
  teams into matches by how often their four pairs of opponents met beyond the
  most (the most, then the sum), in Swiss then by the difference of their
  points. Below the most every count costs the same, so the draw is as random as
  the limits allow. Teams are drawn before who plays whom, so a round is drawn
  again (at most 8 times, from the same stream) while it exceeds a limit,
  keeping the best; that costs nothing where the first fits, as in large fields.
- **Swiss draws each round once the one before is finished**, from a stream
  of its own (`DivisionData::rng_of_round`), reading the points (a Swiss
  Monster DYP requires them: `Plugin::declare`, which the form reads too, so
  turning it on adds the points). A correction in place keeps the rounds
  drawn: the format keeps nothing of the results. Without Swiss, all rounds
  are drawn at the start, from the same per-round streams.
- **The points before a round** (`PointsByRound`) are suggested with Swiss, not
  required: only the lists of matches read them (`MatchRow::points_before`), to
  say what the teams were paired by, as they do for the Dutch system. They do
  where a format pairs when asked, so that every round before is finished, and
  the metric is calculated. Rejected: a method of the format saying that it
  pairs by points (public, for display alone); wherever the metric is
  calculated (a round robin has rounds scheduled whose rounds before are open).
- The first version, purely random, is `plugins::deprecated::MonsterDypV1`:
  the new draw gives saved logs other matches.

Rejected: an exact minimum-cost perfect matching (blossom: much code for
little over the local search); switching strategies by the size of the field
(the draw would change at some count, two paths to test); Swiss by groups of
four close in points (fixes teams by strength, against the random teams);
the standings' ranks for Swiss (finer than points, so near-random draws
would turn into strict ones); `#[serde(default)]` fields reproducing the old
draw (the old algorithm kept inside the new one); random tie-breaks drawing
from the stream (one shuffle gives the same uniformity).

## Match details

A result is more than who won:
a score (21–17), games of a best of three, rubbers of a league fixture each with
games of points, legs of a relay whose score carries over. Some rankings read
these details (goal difference, sets won, fair-play cards), and a UI must show
and enter them for sports it does not know.

**One generic shape, interpreted by a plugin.** What was played is a tree of
`Part`s with a fixed shape; what it means is the business of the phase's
`MatchFormat`, the `match_format` of `PhasePlugins` (default `WinnerOnly`: who won,
nothing more):

```rust
pub struct Part {                      // a match, or a game, set, rubber, leg of one
    decision: Option<Decision>,        // Some ⇔ decided
    values: Vec<(FieldKey, Sides<Option<EnteredValue>>)>, // goals, games, cards, …
    parts: Vec<Part>,                  // in playing order, as deep as entered
    annotations: TypeMap,
}
pub struct Decision { result: MatchResult, reason: Option<ResultReason> }
pub enum EnteredValue { Count(u16), Decimal(Score) }  // durations when a sport needs them
```

- **A match is a part**: `Match::contest`, holding the match's annotations too.
  A match is finished if and only if its decision is `Some`; finished and open
  matches have one type. `ReportMatchResult` carries a `Decision` (not an
  `Option`), so reporting always decides; the decision is set once, and
  formats and rankers never see a result change (a correction undoes or
  replaces the report, and the log replays).
- **The decision is stored, not derived.** The log says who won, so replay does
  not depend on a plugin's reading of the values, and changing a plugin cannot
  change a saved winner. A part without a winner of its own (a relay leg, an
  unfinished set) has none. `ResultReason` names a decision not reached by
  play (walkover, retired, overtime).
- **A forfeit is a match not played**: `ResultReason::FORFEIT`, the engine's
  one reason meaning so, decides a whole match won or lost without values or
  parts (`Template::check`), whatever the match format; a match format need
  not declare it, and a forfeited draw or game is refused. `Match::was_played`
  is false for it, which formats pairing by what was played read (a Swiss
  system: no colour, the two may meet again). Nothing is made up for it: a
  forfeit is not tallied, so the balances leave it out, while it counts as a
  match won or lost wherever matches are counted (`WinsDrawsLosses`,
  `PointsPerMatch`). `WinsDrawsLosses` counts the losses by forfeit among its
  losses, so that `PointsCalculator` scores a loss played and one by forfeit
  apart (`points_for_loss`, `points_for_forfeit_loss`, expert fields of 0, as
  most competitions give a loss nothing; a win by forfeit scores as a win).
  Rejected: each match format declaring which of its reasons mean not played
  (every consumer would need the template to know); a forfeit's score as a
  setting of the match format (a made-up score distorts the balances).
- **A double forfeit is a result of its own**, `MatchResult::DoubleForfeit`:
  both sides lose a match not played, without a reason, values or parts. A new
  variant rather than something next to the result, so that the compiler makes
  every consumer of a result answer it (`for_team` is a loss for both).
  A format accepts one only if it says so (`PhaseFormat::accepts_double_forfeits`,
  false by default, since a format may need a winner, as an earlier version of
  a plugin does that never heard of it). A double forfeit is a loss for both,
  each keeping the lives left; in a bracket, what it does is the format's
  (`OnDoubleForfeit`, set per pairing when building it):
  - **Both out** (the default, every pairing of a single elimination and the
    loser bracket): byes move on in place of its winner and its loser, so
    whoever they would have met moves on without a match; nobody moves on from
    a grand final lost by both (no reset). As both lose, `Eliminates::Loser`
    knocks out both, `Eliminates::Only(side)` only that side: the champion of
    the winner bracket, who lost once, wins a grand final with a reset lost by
    both; a final lost by both leaves them out in the same round, told apart by
    the further criteria as after a draw.
  - **Drop later** (the winner bracket of a double elimination below its
    final): a coin flip (`DivisionData::coin_flip`, from the seed, so a replay
    flips the same) sends one into the loser bracket as the loser, the other on
    as `Seat::Forfeited`, which goes on as the loser of the next pairing without
    playing it, whose other side moves on with a bye: both keep their second
    life, the coin deciding who drops in later. Two such seats meeting are a
    double forfeit of that pairing.
  - **On to the decider** (the final of the winner bracket): the coin flip sends
    one into the loser bracket, the other into the grand final, which then
    knocks out its loser, without a reset (both sides have lost once).

  Nobody loses a pairing without a match: the elimination round and the losses
  of everyone come from matches. Rejected: knocking out both in the winner
  bracket (a double elimination always leaves a second chance); the coin
  winner losing the next pairing without playing it (no match would record the
  loss, so the ranks could not count it), which a single elimination's
  match for third place would need after a semifinal lost by both. Dave, who
  gets that match as a bye, ties with the two who did not turn up, on purpose:
  three lost a semifinal and nobody played for third, so they share the place;
  ranking him above them would make a bye decide a medal. Rejected too:
  refusing a double forfeit in a final (both lost, as both drew a match of a
  round robin).
- **The engine trusts what is reported.** 25–21 in a game to 21, or values
  disagreeing with the decision, are accepted: the referee is the authority,
  and rules vary from tournament to tournament. The engine refuses only what it
  cannot use: a draw where the format allows none, a field, reason or kind of
  value the template does not declare.
- **The match format** gives per match a `Template` (levels with their names,
  their parts, fields with kind and `Hints` like the winning score, reasons),
  `suggest`s a result from a part's values for a consumer filling one in (the
  app's `ResultForm`), and derives **tallies** when a match is decided: typed
  `TypeMapValue`s (`PointsScored`, `GamesWon`, …) stored on the match, which
  metrics read with one lookup (`PointsBalanceCalculator`,
  `GamesBalanceCalculator`). A tally is a fact in the compatibility check
  (`MatchTally<T>`): a calculator requiring `PointsScored` needs a match
  format providing it. The template sees the
  match, so it may depend on the stage or on annotations. Match formats:
  `WinnerOnly`, `Scored`, `BestOf`.
- **Scores are shown generically**: a match's own score, else those of its
  parts in order (`MatchRow::scores`), after the parts each side won of a
  match played in parts at one level (`MatchRow::parts_won`: 2–1 in games),
  counted from the parts' decisions rather than read from a tally, so that a
  form shows them before the match is decided too, and a warning of parts
  entered after the match was decided says where it was (3–0). Always in the
  order of the sides, as the scores beside them, also after who won (Bob wins
  (1–3)), rather than the winner's first. A `MatchFormat::show` for a sport
  writing its scores its own way (tennis: 40–30, 7–6⁽⁵⁾) waits for such a
  sport.
- **Count limits**: entered counts and winning-score hints are `u16` (0–65535).
  Point tallies and points/games balances use `u32`; accumulated totals saturate
  at `u32::MAX`, identically in checked and unchecked builds. Differences use
  those saturated totals.
- **Hints are not rules**: the app turns them into warnings ("23–19 in a game
  to 21?"), never refusals.
- **The winning score is what a winner has, not a maximum**: in a game to 21
  the winner has 21, or more when winning by one or two (22–20, 30–29). Both
  sides below it, or a lead other than one or two from it on, is warned of.
  Whether a game needs a lead of two, and where it is capped, is not
  configured: the warning takes either, which covers sports and tournaments
  varying it game by game (a fifth game won by two where the others end at
  5–4). A drawn score needs no check of its own: with a winning score every
  one is warned of, and without one (football) draws are usual.
- **A score far below the winning score completes the other side**
  (`ResultForm::complete_score`): with at most two below it (19 in a game to
  21), the winner can only have the winning score itself, as more would lead by
  three or more. From one below on it cannot be told (20: 21–20 or 22–20; 21 or
  more: either side may have won), so nothing is filled in. The GUI completes
  a value once it is left, not while it is typed (the 1 of 15 would complete
  it too early), only when the other side is empty, and selects what it filled
  in when Tab moves there, so that typing replaces it. Tab completes before it
  moves, and moves only once the page shows the score: else it would pass a
  game the completed score makes the match need, which appears after it.
- **What a field cannot take stays as typed** (`ResultForm::enter`): a count
  above 65535, below 0 or with a fraction, read as the phase form reads a
  number (comma or point, `1e3`), leaves the side without a value but shown
  with why (`issue-out-of-range`), and keeps the match from being reported
  (`ReportError::NotTaken`). The form keeps the text, not the GUI: values
  commit on input, and Dioxus writes an input's value whenever the one
  rendered changes, so a value dropped to none would empty the field at the
  digit that makes it too large. Nothing is completed onto such a side, as it
  is not empty. Rejected: refusing the keystroke (a `type=number` input has no
  selection to tell where a key went, and reverting the text from script says
  nothing to a screen reader). The inputs stay `type=number`, keeping the
  browser's own check on submit; text the browser cannot read as a number
  (`1e`) reaches the form as nothing, which the browser flags on submit.
- **Field keys and reasons are strings** (`Cow<'static, str>`), declared by the
  template and checked on report, as a config's field names are: a generic UI
  needs keys it can list. What the engine reads, the tallies, stays typed. The
  app enters no reasons yet, as no match format of the catalog declares any.
- **Counts, not events**: cards or tries that a ranking reads are fields. A
  timeline of goals, assists or a chess game's moves is no ranking's business
  and stays outside, keyed by match id, or in annotations.

- **A result in one row where it fits** (`ResultForm::quick_entry`): read from
  the shape of the template, not from a list of match formats or a flag one
  declares: a match with one field and no parts (a score), or with no field of
  its own and parts of one level with one field each (the games of a best of).
  The GUI enters it beside the names, each side's value beside its name, the
  parts as a scoreboard (see *Layout*); the dialog is a button away (*Details*,
  starting from what the row holds) for overriding and what a row
  cannot hold, such as a fixture's rubbers. The row never chooses a result: it
  reports what the values suggest, or says that they decide nothing.
- **Best-of completion counts decisions, including draws**: a side wins early
  when its lead in games won exceeds the games still undecided. Otherwise all
  configured games are played, and equal win totals suggest a draw. Where the
  phase format takes no draws, the app's `ResultForm` leaves the match without a
  suggestion and warns that it needs a winner, as for a tied score; the winner
  chosen (e.g. after penalties) is then no result against the score.
- **A draw of an odd number of games is questioned** where it was chosen or
  typed and the games do not suggest it (`1 x` in a best of three): one side
  usually wins more. It is read from the template (`Parts::Same` with an odd
  `max`), and a typed result is chosen in a `ResultForm` too, so its preview
  warns as the dialog does. A draw made by a drawn game is not questioned, nor
  one of a match decided by its winner alone, where nothing says whether the
  sport has draws.
- **A best of takes at most 99 games**: its form shows the fewest games that
  may decide the match from the start, more than half of them, so a mistyped
  number of games would hold the page up. The longest played, a snooker final,
  has 35 frames.
- **Parts appear as the match needs them**: `Parts::Same` says the fewest parts
  that may decide a part (`min`, two of a best of three), and the form shows
  those, the parts up to the last one entered, and one more while each shown is
  decided and the match is not, in the row and the dialog alike. It never hides
  a part entered, and warns of parts entered after the match was decided
  rather than refusing them. It makes entries only for the parts entered and
  views only for those it shows, so a large `max` costs nothing before it is
  reached. Values commit on input, so the next game is there before Tab moves
  on. Rejected: every part at once (a best of five shows five
  boxes for a 3–0, as Challonge does), one part at a time behind an *Add game*
  button (a tap per game, and start.gg's fixed best of three makes adding
  games by hand a chore), and moving the focus to *Report* once decided as
  ezBadminton does (typing 21–17 decides the game at 21–1, so the focus would
  jump away mid-score; ezBadminton avoids it by filling in the winner's
  score, a guess the row does not make).

- **A forfeit is entered in the dialog** (`ResultForm::set_forfeit`, a
  `Forfeit` of a side or of both, offered where the format takes it): a choice
  below the parts, hiding them while chosen; what was entered stays in the form
  for a forfeit taken back, but is not reported. A match decided by its winner
  alone, which has no dialog otherwise, opens it from a quiet *Other result…*
  below its buttons, named for what may come later (retired). A forfeit is
  shown as won by forfeit (`MatchRow::forfeit`), in the cross table as `+` and
  `−`, as chess writes it, whatever its points. Rejected: a forfeit button in
  every row (three more buttons a row, for a rare result); reporting a win
  first and editing it into a forfeit (two steps for every forfeit).
- **A finished match is shown as reported** (`Session::reported_result`): the
  view of a `ResultForm` rebuilt from the match's contest, a result chosen
  where the values do not suggest it, so that a result reported against them
  shows with its warning. The GUI shows it read-only in a dialog opened by a
  click anywhere on the finished match, in the list or the bracket, but its
  *Reopen*: a button without text covering the card, named for screen readers
  ("Details of the result of match 1"), its focus ring around the card. On
  every screen alike, rather than in a second row on a phone: a finished match
  keeps to one row, and a fixture's rubbers would not fit one. Its parts are a
  table, a row each, the winner's values marked with ✓ as in the list of
  matches, rather than a column naming the winner, which long names would push
  off a phone. What shows that a finished match opens is its score, underlined
  as a link is (opening changes nothing), in the list, the bracket and the
  cross table alike, since touch has no hover to tint it; its colour stays, so
  that finished matches still recede. A match showing no score is not marked:
  it opens to no more than who won. Rejected: a *Details* label or an icon by every
  finished match (room in a row kept to one line), a chevron (the card steps
  through rounds by chevrons).
- **A result is corrected by editing it** (`Session::edit_form`,
  `Session::edit_report`; issue 62): the form of a finished match starts out
  at its result and, once saved, replaces the report (see *Correcting a
  result*), one action, without the match being open in between. So a typo in
  one game of a best of five is corrected in that game, also where reopening is
  refused since a later result depends on the match, as long as that result
  still applies (the same winner). Reopening leaves the match open with an
  empty form: the match is to be entered anew, e.g. played again. Undoing a
  report (`Session::undo`) is taking back a step just done, so the form starts
  out at the result undone: the session keeps what was reported for each match
  whose report it undid, the latest of each, as it keeps the configuration of
  a phase whose adding it undid, while the match keeps the template it was
  reported with (another match format may read it otherwise, e.g. a winner
  alone as chosen against the score); reopening the match or catching up
  drops it. Rejected: a reopened match starting out at its result (editing
  does that job without a transition in between, and an empty form says that
  the result is gone); reading the result from the undone report in the log
  (it would come back after a reload or in another tab, in a form nobody
  undid, and every form would search the log).

*Planned:* lineups on parts (with rosters of players), league fixtures nesting
the match formats of their rubbers, live reporting (an `UpdatePlay` on open
matches carrying the whole play, a plain assignment no format or metric reacts
to).

Rejected: a plugin-defined details type (metrics and UIs could not read it
without knowing the plugin); events (no ranking needs more than counts); an
optional decision on a reported match, or one derived from the values (replay
would depend on plugin code); a separate type for the match level (two places
for the match's decision); checking the rules of a sport in the engine; the
name `MatchRules` (the plugin describes the shape of a match, as a
`PhaseFormat` does of a phase, not the rules of a sport).

### Roles of the sides

Whether the side named first in a match has a role of its own (white in
chess, playing at home) is a matter of the sport, not of the format that
paired it: an expert setting of the phase, `PhasePlugins::sides_have_roles`, a
yes or no, no by default. A format suggests it (`PhaseSuggestions`), as the
Dutch system suggests yes, and it follows the format in the form while it holds
the suggestion, like the settings following a template's. The Dutch system
pairs by colours where sides have roles, reading it from the `DivisionView`,
unless its own field says otherwise; nothing else that is played depends on it. Consumers read it
(the TRF converters of the tests write a game's colours only where its sides
have roles). A match whose sides have no roles although its phase gives them
some, as a game forfeited before its colours were drawn, which a file of
another program may hold, is annotated `WithoutRoles` by whoever schedules it
(`GivenRounds` from its pairings, a change of matches by hand: `ChangeMatches`);
`Division::sides_have_roles` answers for a match.

The lists of matches mark the sides where they have roles, on screen and in
print: a light square before side A, a dark one before side B, their colours the
same in the dark scheme, where an outline and the colour of the text would swap
white and black. Chess reads them as its colours, any other sport as two sides
told apart. Rejected: a mark at side A alone (a dark one would read as black, a
light one says little without the other); a heading over the list (a row more,
far from the match on a phone); words, which need the kinds of roles left open
below.

Rejected: asking the format (`PhaseFormat::sides_have_roles`), since the same
format is played in sports with and without roles; the phase's roles deciding
the Dutch system's colours with no way for the format to say otherwise (a home
side named need not be balanced); a yes or no of the format defaulting to the
roles, which no form could follow, as only the phase's own fields follow
anything; a field of every match
format, which would repeat it in each of them; a flag on the forfeit's
`Decision`, since the roles are fixed when the match is scheduled, not when it
is decided, and every saved result would carry it; a field of `Match`, since
nothing in the engine relies on it and the exception is what annotations are
for. A choice of kinds of roles (colours, home and away, serving first) waits
until a consumer needs to tell them apart.

## Phases, divisions and qualification

A competition is played in phases (issue #6). A phase is one configuration of
plugins, played by one or more divisions: the groups of a group phase, the
knockouts A, B and C of a phase of knockouts. Each phase takes its entrants
from its **sources**: ranges of places of the registration or of the overall
standings of earlier phases; its **draw** deals the field to its divisions,
and its **seeding** orders each division.

The entry of a phase is one ordered list going through steps, each keeping
the order it gets unless changing it is its job: the **registration** (the
entrants in the order the start gave, the rest by lot), the **field** (which places of which sources, in order:
`AddPhase::sources`), the **draw** (which division a qualifier goes to, and
whether the divisions are parallel or levels: `PhasePlugins::draw`) and the
**seeding** (the order within a division: `PhasePlugins::seeding`); between
the field and the draw, the **teams** (which qualifiers form a ranking, and the
order of the new list: `PhasePlugins::teams`).

- **Sources are typed data of `AddPhase`**, next to an optional name, not
  fields of the schema: the schema has no kind for a reference to a phase, and
  a set refuses the same plugin twice (an ordered list the same answer twice). A `Source` is a `SourceOf`
  (`Registration` or `Phase(PhaseId)`) and the places `from..=to`, to the last
  place where `to` is `None`. Should sources become a plugin axis, they move
  into the schema then.
- **Ranges of places do not overlap.** `AddPhase` refuses a source that names
  a phase not added before it, ends before it starts, or takes a place another
  source of any phase takes. Every row of a phase then goes on to at most one
  phase, which the ranking of the competition relies on. Places nobody takes
  are fine. After the start, a phase taking entrants from the registration
  alone is refused, since nothing would ever start it.
- **Starting.** A phase is started by the operator, never automatically.
  `StartCompetition` closes the registration: it draws the **lots** and starts
  every phase fed by the registration alone; `StartPhase` starts any other
  once every phase it takes entrants from is finished. Its **field** is its
  sources in order, each the rows of its range best first, as many as there
  are (`Competition::field_of`, each `Qualifier` with its `Origin`). There is
  no qualification object between phases and no log entry of its own: the
  qualification is the entry of the receiving phase.
- **Lots, and the order of the registration.** At the start every entrant
  gets a lot: their place in the entrants sorted by uuid and shuffled with
  `Entropy::CompetitionStart`, exactly the order the start drew before, so an
  old log replays into the same competition (`Competition::lots`). A ranking's
  lot is the best of its entrants', and the unique rank of a standing breaks a
  tie by it, not by the initial rank, which may come from a given order or an
  earlier phase.
- **The order of the registration comes from a rating.** `StartCompetition`
  carries an `order`: tiers of entrant ids, best first. The registration
  (`Competition::registration`, saved next to the lots) is the tiers in order,
  each ordered by lot, then everyone in no tier by lot; without an order it is
  the lots, which is how an old log replays. The app keeps an optional rating
  per person, next to the names outside the log (higher is better), and starts
  with the rated entrants by rating, equal ratings one tier. No rating is ever
  in the log, only the order of ids: a rating could identify a person, and the
  log cannot be partly deleted. A source of the registration taking a range
  whose cut goes through a tier, or through the unrated, is decided by lot,
  which the app warns of (`Session::lot_cuts`) before the start.
- **A tie at a cut is decided by lot, and the operator is told.** A source
  takes places by unique rank, so the engine always has an answer and never
  refuses a start; where rows sharing a rank end up on both sides of a cut, the
  app names them and whom the lot favours (`StartPhaseError::CutThroughTie`),
  and the operator starts anyway or adds a criterion first. Rows a started
  phase took are left out: the lot decides nothing about them any more.
- **Match numbers are unique in the competition.** The competition keeps the
  highest number given so far, handed down to a division when it schedules. A
  match that asks for no number gets the next one. A format that numbers its
  matches from the start, a bracket, asks relative to its division: the
  division gets the highest number so far as its base when it starts, and
  after each scheduling the numbers up to `base +
  PhaseFormat::highest_number()` are kept for it, so that a division started
  next to it numbers on after its bracket.
- **The competition ranking is derived, never stored**
  (`Competition::ranking`): an entrant is placed by the latest started phase
  they are in, by their row there, the members of a team sharing it. A row's
  place is one more than the rows before it (rows of a rank sharing the
  place of the first), whatever their size: a pair is one row, so a
  competition of pairs is placed 1, 2, 3. The order comes from *slots*
  counting entrants, so that phases of teams of different sizes compare: a
  phase's rows take the slots of the rows of its sources it took on, a pair
  split into two singles two slots, two singles paired one each; a phase
  starts at the smallest slot its sources start at, a source of the
  registration at its first place, one of a phase at the slot of its row at
  its first place, and a row's slot is its phase's start plus the entrants
  of the rows before it. Numbering each phase's rows by its own ranks
  instead put a pair left behind before a phase of six singles at place
  four, among them. Where a
  cut goes through rows sharing a rank, each side of the cut shares the slot
  of its first row, so that the rows the lot left behind are placed after
  those it took on (the plain sum would place them with the rows that went
  on). Which rows a phase takes on is one rule (`Competition::takers_of`): a
  phase remembers from its start which rows it took and at which places, also
  those withdrawn, whose places stayed empty (`Phase::taken`, derived by every
  replay). They keep those places, and the others follow on the places left,
  where one not started yet takes its field. That differs from the places as
  they stand only after a correction in place across the cut (*Correcting a
  result*), or where a withdrawal or an absence moved them: a row corrected into
  a qualifying place is the first of those left behind. By place alone it took
  the slot of a phase it never played, and its medal, and an entrant could play
  two phases of one source and another none. Starts saved before follow the
  rule too, an exception to *How long saves keep playing*, made while this is an
  alpha: keeping the old way next to it was not worth a second phase that had
  the wrong entrants. A
  row going on to a phase not started yet counts as the rows that phase will
  form of it, but at least as one: a pair to be split up counts as
  two, so the places after it are already those they will be (no provisional
  medal for a pair left behind), while entrants to be paired keep a row each
  until the pairs are drawn (counted as half a row, two of them would share a
  place as if they were a pair, which the draw may never make them), so the
  rows after them move up once the phase starts. Entrants of
  the registration in no started phase keep a place free each. A medal in a
  table of standings is by this place.
- **Undo across phases needs no mechanism of its own.** Undoing a result of a
  finished phase leaves it unfinished, so a `StartPhase` after it no longer
  applies and the undo is refused; the app names the phase started. Undoing a
  start is refused where, after a correction, a withdrawal or an absence, a phase
  started since took whom this one left, and would take others without it: a dry
  run tells (`UnstartPhaseError::StartsOtherwise`), made only where one of those
  followed the start. Editing
  a phase replays the starts after it with the field they have then, asking first
  where that is another. A phase
  is removed by a targeted undo of its `AddPhase`, refused while it has
  started or another phase takes entrants from it.

- **A phase keeps its configuration, each division a copy of it.** `Phase`
  holds its `PhasePlugins` as configured, never changed after it was added,
  its seed, whether it has started, and its divisions, none until it starts. A
  `Division` is what a phase was before: its own copy of the plugins, which
  holds the state of its format and calculators, and its `DivisionData`.
  Configuring reads the phase's plugins (`Phase::config`), playing a
  division's.
- **Names.** `Phase` is the upper level. What every plugin signature names is
  `DivisionData` and `DivisionView`: a plugin plays a division and never sees
  its phase.
- **Addressing.** A match stays addressed by `(PhaseId, MatchId)`: a ranking
  is in one division of a phase, so a match id is unique within its phase, and
  `ReportMatchResult` is saved as it was. `Phase::division_of` asks the
  `IdMap` of each division: k lookups on the result path, no scan of matches.
  A division is addressed by its index.
- **Seeds.** Division 0 has the seed of its phase, so an old log replays into
  the same competition; a later division derives its seed from the phase's and
  its index (`Entropy::Division`), the draw its random stream from the phase's
  (`Entropy::Draw`), the seeding of a division its stream from the division's
  (`Entropy::Seeding`).
- **No redraw.** Everything drawn derives from the competition's seed, set
  when it is created, and a phase's seed from it when the phase is added. So
  undoing a start and starting again draws the same: an operator cannot draw
  again until the draw suits someone. A draw changes only with what it is
  drawn of (the entrants, the phase). Rejected: a fresh seed carried by each
  start.
- **Divisions, draw and seeding are fields of `PhasePlugins`**: `divisions`
  (at least 1, a `NonZeroU32`), `draw` (the axis `Draw`), `seeding` (the axis
  `Seeding`) and `across` (slice rankers), so forms, questionnaire, compatibility and translation cover them
  as every field. One configuration per phase: differently configured parallel
  units are separate phases. The restriction lives only in the data of
  `AddPhase`, so a converter can loosen it.
- **Each division gets an ordered list; the format interprets the order** (a
  knockout seeds its bracket by it). `Draw::draw` gets a `DrawView` (the
  field, the number of divisions, the entrants with their annotations, a
  random stream), which can grow without breaking third-party draws, and
  returns for each division the positions of its qualifiers, in no order that
  matters; the engine sorts each division's positions into the order of the
  field and asks `Seeding::seed` once per division, with a `SeedingView` (the
  field, the positions dealt, the division and how many there are, the
  entrants, the division's random stream), for a permutation of them. The
  engine checks both results with debug assertions. A phase with fewer entrants than its
  divisions need (`PhaseFormat::min_entrants` in each) is refused its start by
  the app (`TooFewForDivisions`), as one with fewer than its format needs, so
  the operator lowers the divisions while the phase can still be edited. The
  engine refuses neither, so that a log started elsewhere still replays: it
  then starts no more divisions than give each the entrants its format needs,
  so a draw dealing evenly never leaves a division too small. The engine's
  draws: `snake` (the field in its order, back and forth), `random` (shuffled,
  then dealt in turn) and `blocks` (consecutive places, as even in size as
  they can be, the first one larger). Its seedings: `seeded_in_order`,
  `seeded_at_random` and `group_winners_apart` (ordered by rank in the group,
  then, changing that order as little as it takes, found by a bounded
  depth-first search, so that no two of a group meet in the first round of the
  bracket the order seeds and the best two of a group are in opposite halves
  where every group sends two). Plugin ids are unique across axes, since the
  translation is keyed by them, hence `seeded_`. A format whose order means
  nothing to it, as one drawing its pairings by lot, says so
  (`PhaseFormat::reads_seeding`), and the app does not ask for its seeding.
- **Teams are an axis** (`Teams`, issue #1), a field of `PhasePlugins`
  after the format. `Teams::form` gets a `TeamsView` (the field, the
  entrants, the phase's random stream, `Entropy::Teams`) and returns the teams,
  each its entrants, in the order of the new field
  (`Competition::teams_of`, what the draw deals; `field_of` stays the field
  of the sources). A team's `Qualifier` carries the `origins` of the rows its
  entrants come from, each once, so `group_winners_apart` keeps a team of
  several groups as a group of its own, and both singles of a pair split up
  in the pair's group, which keeps partners apart. The lot of a team is the
  best of its entrants'. The engine's teams: `keep` (unchanged, the
  default), `random_pairs` (drawn pairs), `best_with_worst` and `split`
  (everyone on their own, the members of a qualifier in the order it lists
  them). `Teams::fits` says whether a field can be formed (an even one into
  pairs); `StartCompetition` and `StartPhase` refuse a start otherwise
  (`FieldDoesNotFit`), in `check_applicable`, since `apply` cannot fail, and
  the app says so before. How many entrants a ranking stands for follows the
  sources: the registration sends single entrants, a phase rankings of
  `Teams::entrants_per_team` of what came into it
  (`Competition::entrants_per_ranking`). Sources sending different sizes
  provide no `EntrantsPerQualifier`; `Teams::entrants_per_team` of `None` says
  whether the teams make one size of them all the same (`split` does), and
  `AddPhase` refuses them otherwise (`MixedTeamSizes`), as a refusal of the
  sources rather than of the plugins, which the form names among the sources.
  A phase edited so that it sends another size
  than a later phase was built for is refused by the replay of that phase's
  `AddPhase`. A Monster DYP requires single players, so it refuses drawn
  pairs and pairs coming in, unless they are split. The form of a phase makes
  its draft anew when its sources change (`PhasePlugins::draft`), so what
  fits follows them.
- **A pair stands by the sum of its members' places** in the incoming field,
  ties by its better member, which is listed first, the order `split` takes
  a pair apart in: a DYP, then a knockout played singles for the one winner.
  With a rated registration that is the best estimate of its strength the
  engine has; with one by lot it is random anyway, so there is nothing to
  configure. Rejected: always by lot (a rated registration could not seed a
  DYP knockout); the best member's place (ignores the partner).
- **Draw and seeding are two axes.** A draw deciding both who is in which
  division and each division's order needed a draw of its own for every
  combination: "knockouts A/B/C in blocks, each seeded at random" was neither
  `blocks` nor `random`. Rejected: the seeding as a field of the formats that
  seed (every such format repeats it, and a third-party seeding needs a
  format).
- **How the divisions stand to each other is declared by the draw**
  (`Draw::order`): **parallel**, as groups (the default), or **levels**, as
  knockouts A/B/C. The overall standings (`Phase::standings`, a
  `PhaseStandings` of rows each with its division's `Standing`, its division
  and its overall ranks) of levels are the divisions' standings one after the
  other. Of parallel divisions they are by unique rank in the division, so
  that each place of a division is a place of the overall standings and a
  cut of `k` places per division takes `k` of each, ties in a division broken
  by its lots; the rankings of one unique rank form a slice ranked on by the
  `across` rankers, which see
  `RankingScope::AcrossDivisions` instead of a division's data (no ranker read
  the data before; one by direct encounters leaves such a slice tied); what
  stays tied shares an overall rank, the lot breaking it for the unique rank.
  The rank in the division is not a criterion the operator could move or drop:
  a ranking with a better rank than another in their division has a better
  overall rank and unique rank (tested as a property), which the lines of who
  advances by place rely on. With one division the overall standings are its
  standings. Sources and the competition ranking read the overall standings;
  a qualifier's `Origin` names its division and both ranks.
- **Who advances, seen from a division.** The app works it out on the overall
  standings by unique rank, ties broken by lot as the next phase takes them,
  and shows it in each division's: the first `k` places going on are sure (as
  things stand), so a solid line follows them ("Places 1–2 go on to
  Knockout"), not a column of markers. Of parallel divisions, where a cut
  goes through a place, the rows of it taken go on by comparison: a dashed
  line follows such a row in its division, and `Session::compared` lists the
  rows of the place with the columns of the `across` criteria ("the third
  places compared"), a line below those taken, without a rank, since every
  other rank shown is one in a division. After a correction across the cut of
  a started phase the lines follow who went on, so a row above one may stay
  behind, while the places compared stay those the cut goes through. A tie in
  a division or of the overall rank that the cut goes through shows only in
  the warning on starting the next phase. There is no table of the overall standings in the
  GUI; the cards of the groups and of the comparison say it all. Medals are of
  the competition's places, which are not the ranks of a group, so the tables
  of groups side by side and the comparison show none; a source taking places
  of them says where its places lie in the groups ("places 1–6 are places 1–2
  of each group").
- **Points per match** compare groups of different sizes: the points scored in
  matches divided by the matches played, byes left out of both (`Points` holds
  its total and the points of its matches apart, so that equal records of
  matches compare equal whatever the byes).
- **Saved layout.** A phase is saved as `{"id", "name", "sources", "plugins",
  "columns", "seed", "started", "divisions": [{"plugins", "data",
  "number_base"}]}`
  (format 5), a division's data in the layout a phase's had, each ranking with
  its `lot`, ranks written, read and dropped; the competition holds its `lots`
  and the `highest_number` of a match. The converter from format 4 gives an
  `AddPhase` and a phase no name, the whole registration and no columns, the rankings
  their initial unique rank as their lot, the competition the order its phase
  started in as its lots and the highest number of a match or of a pairing of
  a bracket, a division the base 0. The converter from
  format 4 moves a started phase's `plugins` and `data` into its only division
  and leaves the phase its plugins whole: knowing no plugin, it cannot tell
  their state from their configuration. It also gives plugins of format 4 their
  `keep` teams and one division dealt in order and compared across
  divisions by nothing, and splits the points of every ranking, a number, into
  their `total` and the points of its matches (`of_matches`), its wins and
  draws as the division's points calculator scores them. The typed
  read of a phase drops the
  state (`PhasePlugins::without_state`, each plugin built again from its
  answer in the config), since `#[serde(default)]` fills a state that is
  missing but keeps one that is there.

Rejected:
- Every start saving its field, so that no rule need tell whom it takes: the log
  would repeat what replaying it derives, for a rare correction.
- Working out from the standings as they are now which rows a started phase took:
  who left one of its places empty cannot be told any more once corrections moved
  them, and the phase started last could leave an entrant out.
- A qualification object between phases, or a log entry of its own: the
  receiving phase's sources say everything, and edit with the phase.
- Starting a phase automatically once its sources are finished: the operator
  decides when, e.g. after a tie at the cut.
- Breaking ties of the standings by the initial rank: it may come from a
  given order or an earlier phase, so a lot that is the same for every phase
  is fairer, and in an old log both are the same.
- The start carrying a total order made by the app, rather than tiers: the
  engine would not know which neighbours the app ordered by lot, so equal
  ratings would be decided by a lot of the app's, outside the competition's
  seed and its replay; with tiers the engine's lot decides them, as it decides
  every other tie. The ratings themselves in the log: personal data, which the
  log cannot drop. Arranging the entrants by hand: not in the first version.
- Empty divisions from the moment a phase is added, with the plugins split
  into a configuration and a state type: saves the copy, but needs divisions
  before the draw has dealt the entrants.
- Keeping `PhaseData` and `PhaseView` as names: every plugin signature would
  name the wrong level.
- Addressing a match by its division too: changes the saved `ReportMatchResult`
  for what k lookups give.
- Slicing parallel divisions by their ranks instead of their unique ranks:
  the rows tied in a group fall into one slice, so a group whose rows are all
  tied (e.g. before its matches) sends either all or none of them on, and the
  best eight of three groups no longer take two of each. The tie in a group
  the unique ranks set apart is noticed by the app instead, in the division.
- The order of the divisions as a plugin axis: two ways are known; should more
  turn up, it becomes one, the rule against going against a division part of
  its contract.
- Starting fewer divisions than configured without a word: the summary would
  still say how many were configured, and the operator would miss a group.
  Refusing in the engine instead of the app: a log would no longer replay
  wherever a consumer lets such a start through.
- Hiding `across` by a fact: facts come from plugins, not from a number
  answered; the form hides it while there is one division and it is empty.

### Metrics and their calculators

A metric (`Points`) and its calculator (`PointsCalculator`) are two things: the
metric is what a table shows and a criterion ranks by, the calculator how it is
calculated. Several calculators may calculate one metric (a phase has at most
one of them, `Incompatibility::FactProvidedTwice`).

- **A metric is a type implementing `Metric`** (label, description, column)
  declared with `metric!(Points, id = "..")`. The macro writes the id both as
  `MetricId::ID` and as the `typetag` tag, so the two cannot differ, and
  `Metric` requires `MetricId`, so a metric without the macro does not
  compile. The id is a persistence contract (the tag of saved metrics, the key
  of `Columns`) and keys its translations (`metric-<id>`).
- **The column belongs to the metric**, so two calculators of one metric cannot
  disagree about it; `Columns` name metrics.
- **No axis of metrics.** A metric is never chosen or configured itself; what
  is known of it (`MetricEntry`) is registered by the macro, and which
  calculators calculate it is read from their static declarations
  (`CalculatesMetric<M>`), so a calculator declares nothing new. At runtime a
  metric is its `TypeId`.
- Saves made while `Columns` named calculators read the same: every
  calculator of then has the id of its metric (pinned by a test).

Rejected:
- Identifying a metric by `TypeId` alone: not stable across builds, so it can
  neither be saved nor key a translation.
- Taking the id from `typetag` (`typetag_name` of a default value): hidden API
  of `typetag`, and the id a translation needs would not be visible in the
  code.
- A derive (`#[derive(Metric)]`): needs a proc-macro crate of the engine
  (`plugin-factory-derive` must not know engine concepts) for what one
  `macro_rules!` does; a macro wrapping the type's definition hides it from
  rustfmt and rust-analyzer.

### What the standings show

A phase has two tables of standings (`Table`): those of a division, ranked by
`ranking`, and the rows of one place compared across parallel divisions,
ranked by `across`. Each shows a column per metric it shows, decided per
metric (`Phase::shown`, the one rule for every consumer):

- **By rule a table shows what it is ranked by and what that is calculated
  from**, however far back (`columns::by_rule`): ranked by points per match,
  it shows them, the points and the wins, draws and losses; a metric
  calculated for the other table alone (points per match for the comparison)
  stays out. "Ranked by" is a criterion of the table requiring the metric,
  "calculated from" a calculator so shown requiring it, both read from the
  static declarations. The rule is not stored, so it holds for competitions
  saved before too, and a phase nobody touched follows it when its criteria
  change.
- **The operator decides otherwise per metric and table**, and only where it
  differs from the rule (`Columns`, by metric id, a `Shown` of two
  `Option<bool>`). Only metrics offering a column are shown; those a
  criterion ranks by come first, in the order of the criteria, then the
  others in the running order of their calculators.
- **The choice is data of `AddPhase`**, like the name and the sources, so a
  change is logged, undoable and edits a running phase without touching a
  result (`reconfigure_phase` counts a change of the columns alone).
  `AddPhase::with_columns` drops what is said about a metric no calculator of
  the phase calculates, so a column never names a metric that is not
  calculated.
- **The metrics of a phase are those added and those needed**, a row each
  (`PhaseForm`, `form/metrics.rs`): the operator adds a metric ("Add metric")
  and removes it again, unless something needs it; a metric a criterion or
  another metric needs is there while that is, and goes with it, also what it
  needed in turn. A plugin of another field needs what it requires as
  configured (`PluginNode::requires`), e.g. a Monster DYP the points only to
  draw opponents by them; a calculator what it requires whatever its
  configuration. The checkboxes only say where a metric is shown. After every
  change the form settles the metrics: removes those neither added nor needed,
  and adds a calculator for each that has none, the one chosen before, else
  the only one, else the format's suggestion, else the only one without fields
  (as `Draft::add_implied` would); otherwise the row asks which calculator.
  What it removes (a calculator's settings, the calculator chosen for a
  metric) it remembers while it is open, so taking a criterion out and back in
  costs nothing. A metric only needed that cannot be calculated names, at the
  field that fixes it, what needs it ("games difference needs games won and
  lost, which needs one of these: best of games"). A phase opened again counts
  every metric nothing needs as added, so opening a form changes nothing.
- **A criterion may show a column of its own** (`SliceRanker::column`, a
  `CriterionColumn`: its header and label as phrases of its plugin, and the
  cell it makes of its metric), where what it ranks by is not what its
  metric's column shows: a Buchholz leaving out rounds ("Bh C1"), as chess
  software shows a column per tie-break. It shows in the place of the
  criterion, wherever its metric would (by rule or as the operator said, also
  for a metric offering no column), so the operator's choice per metric
  covers it and nothing is saved for it; the metric shows where a criterion
  ranks by it plainly, else after the columns of the criteria. Rejected: a
  column per criterion for every criterion (the same metric twice where two
  criteria rank by it, e.g. points first and the points of a match), and
  choices per criterion (a criterion has no id of its own in a list where it
  may stand twice).
- Nothing of this runs when a result is reported.

Rejected:
- Every metric registered as a row of checkboxes, a metric calculated once a
  box is ticked and no longer once none is and nothing needs it: ticking a
  metric only to have it calculated mixed showing with calculating, the list
  grows with every metric registered, and unticking checked only the metric
  unticked, leaving what it needed behind with its issue.
- An ordered list of columns per table: it can name a metric nobody
  configured, and is a second place to keep in step with the metrics. A free
  order of the columns: the order of the criteria is what an operator
  expects.
- The two booleans as fields of every calculator in the schema: each plugin,
  third-party ones too, would repeat them; `plugin-factory` has no list whose
  elements carry fields of the list's owner, and adding that touches schema,
  draft, implied plugins, compatibility and both prompters.
- Storing the choice outside the log like the names: a change would not be
  undoable, and the log would not say what a table showed.
- The format naming extra columns (every format would repeat it); a column
  saying of itself that it is shown with what it is calculated from, directly
  only (ranked by points per match alone, a table had no wins, draws and
  losses, and a plugin had one more thing to declare); only what is ranked by
  (a league table without wins, draws and losses); keeping the tables of old
  saves by a converter (their group tables lose the columns nothing there
  needs, and whoever misses one edits the phase).
- A third checkbox "calculated" (a choice without effect), a button adding a
  metric for show (ticking its box does it), a text next to a box on by rule
  (the look tells it apart, the reason is its description).

### FIDE's tie-breaks

The tie-breaks follow FIDE's regulations in force since 1 March 2026 (C.07)
where FIDE defines them (#132, #165); **Gacrux** (`OttoMilvang/TieBreakServer`,
MIT), the checker FIDE's endorsement of tournament programs uses, is the
reference: `tournament-engine/tests/fide_tie_breaks` reads tournaments of its
tests into a competition (with the converters of the comparison with
bbpPairings) and compares every value with the table Gacrux gives for them
under the rules of 2026, its fixtures and their tables in `fixtures/` (how each
table was made in its `README.md`). Where `GACRUX_CORPUS` names the corpus (see
*bbpPairings as the reference*), every tournament of it that is ours and whose
list of tie-breaks (record `212`) we offer is ranked by that list, and each
player's rank in the corpus must be one the tie it is in here takes up (ties
are broken by lot here; the corpus records only the final ranks, not the
values). No format is asked for pairings here: the rounds are those of the file.

**Rounds not played (Article 16).** Buchholz counts a round a ranking did not
play as a game against a dummy of the ranking's own score, capped for a forfeit
at the scheduled opponent's score and for a bye at the points of a draw times
the number of rounds; for its opponents, a ranking's bye it asked for (a half-
or zero-point bye, or absent, which FIDE counts as a zero-point bye) that only
rounds it was not available to play follow (byes asked for, forfeits lost) or
that is in the last round counts as a draw (`unplayed_rounds.rs`).
Sonneborn-Berger counts the same rounds, each weighted by the result of the
ranking against it, for a dummy of a bye the result its points correspond to
(a win for the points of a win, a draw for those of a draw, else a loss). The number of rounds is the last round counted so far, so
the values are final once the last round is; FIDE defines them for the final
standings only.

- **The existing plugins change, not new ones.** With every game played FIDE's
  Buchholz and Sonneborn-Berger are ours; with byes ours penalised a ranking
  for a bye (one opponent fewer), in any sport, so nothing is lost by following FIDE everywhere, and an
  operator gets no second Buchholz to choose from. A phase saved before keeps
  counting as it did, so that saved competitions rank as they were played: the
  calculator has a field left out of its schema (`UnplayedRounds`), FIDE's way
  for a phase configured now, the old way where the converter of the file
  format gives it to a saved phase (which had no field). Editing the phase
  configures it anew, FIDE's way, as a new version of a plugin would be taken
  up. A new version was not needed, since a converter keeps the old behaviour
  (see *Versions of a plugin*); a setting shown to the operator was rejected,
  since the old behaviour has no use but replaying.
- **Partners are subtracted.** Where teams have several rankings (only in a
  Monster DYP), a match counts once: the scores of the opponents less those of
  the partners, as a strong partner makes a match easier just as a strong
  opponent makes it harder. With one ranking a side that is FIDE's Buchholz, so
  it keeps its name and description, and there is one plugin for every format;
  the manual names the partners. A match has one opponent more than partners,
  so a bye still counts one dummy, a forfeit one of the ranking's own score
  capped by what the match as scheduled would count, and a cut leaves out the
  match as a whole. Sonneborn-Berger weights the same difference. In a
  simulation (strengths normally distributed, a team as strong as its two, 8 to
  40 entrants, 5 to 10 rounds) this puts the stronger of two entrants level on
  points and byes first in 55 to 59% of the pairs, 0.5 to 1.7 points more than
  the opponents alone, Sonneborn-Berger 0.7 to 1.4 more. Between entrants of
  unequal byes the opponents alone guess better, as they counted a match two
  opponents and a bye one, which penalised a bye scored as a win; that is no
  measure of the opponents met. The Buchholz of Buchholz and the average
  Buchholz of the opponents are below 50% in most cases with or without
  partners, so they stay as they are and the manual advises against them there.
  Phases saved by 0.6.0 say `Fide` in `UnplayedRounds` and count every opponent
  and no partner; a phase configured now says `FideLessPartners`. Everyone of a
  match concerned is calculated anew rather than a round replaced: 66 instead
  of 23 microseconds a result with both tie-breaks and 500 entrants
  (`benches/monster_dyp.rs`); formats of one ranking a side still replace
  rounds, at 0.1 to 0.3% more instructions for a whole tournament
  (`benches/large_tournament.rs`). Rejected: a metric of its own (two to choose
  from, one of them worse); a new version of the plugins (the saved field tells
  the two apart).
- **Modifiers are settings of the criterion** (FIDE's cut and median,
  Article 14): how many of the lowest and of the highest rounds the criterion
  leaves out, so that a list ranks by Buchholz cut 1 and then Buchholz with one
  metric and one calculator. The metric holds what each round added (in an
  order of their own, so that it does not depend on the order results came
  in), with the opponent's score and whether the round was not played by
  choice, and the criterion cuts when it compares; a cut of the lowest leaves
  out such a round first (Article 16.5). Two whole numbers, not a choice of
  FIDE's four names, since plugins have no field of named choices and the
  numbers cover the four. A metric per modifier was rejected: a calculator and
  a column per variant. **An ordered list takes a plugin again configured
  otherwise** (`plugin-factory`: a set, the metrics, still refuses a plugin
  twice; an ordered list offers a plugin with fields again, and a draft holds
  one given twice with the same answer as an issue until the two differ, since
  it is added with the settings it offers and changed only then), so that the
  ranking holds more Buchholz cut 1 and more Buchholz. The settings are at the
  expert level: where a phase is described, a setting hidden by the level shows
  where it differs from what it offers, so the summary tells the two apart
  ("lowest left out: 1") without listing the settings of every criterion. A
  criterion leaving rounds out shows what it ranks by in a column of its own
  (*What the standings show*).
- **The points of a draw come from the points calculator**, which a calculator
  reads through `Calculator::prepare`: every calculator is handed all the
  calculators of its division before anything is counted (when the division
  starts and whenever its metrics are calculated anew) and keeps what it needs
  as state (`#[plugin(skip)]`). Handing every update the other calculators would
  have changed every calculator for one need.
- **Incremental on the hot path.** A result or a bye changes the score and the
  rounds of its rankings, so they are calculated anew from their rounds. Their
  opponents count them only by their adjusted score, so each opponent's round
  against them is replaced in its `Tally` (the rounds in a fixed order, summed
  anew, so that the value is the one a calculation anew gives), but where it
  was a forfeit, whose dummy that score caps; a new last round changes the cap
  of every bye, so those rankings are calculated anew. Buchholz and
  Sonneborn-Berger hold a `Tally` each and share this code. Measured in
  instructions: recalculating every ranking made a phase of 1000 entrants
  three times slower to play; calculating the opponents anew too, 2.3 times;
  replacing their round, 1.3 times, about 2.5 times what the old Buchholz and
  Sonneborn-Berger themselves cost (a list of rounds kept for the modifiers,
  the rankings of each result in full), while the Buchholz of Buchholz, which
  dominates that benchmark, is unchanged; a Swiss tournament of 200 players,
  where the pairing dominates, takes 6% more. In time the gap is larger: 118
  instead of 81 ms (229 ms calculating the opponents anew), part of it
  allocating the lists of rounds; updating them in place would change what a
  calculator may do (it returns new values, the division keeps the old ones
  for the calculators after it). One plugin for every sport was
  kept rather than a fast one without FIDE's rules: a result costs some
  microseconds more natively.
- **Wins (Articles 7.1 and 7.2)**: FIDE's WIN counts the rounds that scored
  a win's points, byes included, WON the games won over the board. A metric
  of its own (`RoundsWon`, from the points by round and the points of a win)
  holds both, and its criterion picks one (a setting), rather than settings
  of "more wins": its metric, the wins, draws and losses, knows neither which
  byes are worth a win nor which wins were forfeits, and changing it and its
  criterion, saved as a unit, would have needed a converter.
- **Games with black (Articles 7.3 and 7.4)** are the matches played and won
  as side B (`MatchesAsSideB`), which plays black where the sides have roles,
  with a criterion for each: labelled by the side, as the engine names it,
  not by a colour, so that it reads for any sport with roles (away
  matches), and offered whatever the roles, as nothing else checks them.
- **Average of opponents' Buchholz (Article 8.2)** is calculated when the
  standings are read too, from the Buchholz of the opponents played (forfeits
  left out), as Koya is; compared unrounded, where Gacrux rounds to the
  decimals that usually suffice (two below nine rounds), which changed no rank
  of the corpus. Only its column rounds, to two decimals (`Cell::average`).
  Fore Buchholz (8.3), which AOB may use instead, needs to know the last round
  and no list of the corpus uses it, so it is left out.
- **Rounds elected to play (Article 7.6)** are a criterion of the wins,
  draws and losses, which count every kind of bye and the forfeits lost: the
  matches played minus the forfeits lost, plus the byes the format allocated
  and the full-point byes; the rounds a ranking has nothing in yet do not
  count, so no number of rounds is needed.
- **The tournament pairing number (Article 7.8)** is the place a ranking
  started its division in (`Ranking::initial_unique_rank`), which its format
  seeds by: the start number of a tournament of FIDE, read into ours as the
  order of the start. A slice ranker of no metric, reversed by a setting.
- **Koya (Article 9.2)** depends on every opponent's points, which every
  result changes, so the criterion calculates it when the standings are read
  (a slice ranker of its own, from the points against each opponent, which
  keep forfeits apart for it: Gacrux counts them here, not in the direct
  encounter), not a metric updated on the hot path; its column reads the
  division (`CriterionColumn::of_division`), and a criterion's column shows
  where its metric would, whether or not the metric offers one. The most
  points possible are a win in every match of the ranking that played the
  most so far, which is Gacrux's number of rounds in a Swiss tournament and
  its matches per player in a round robin of an odd number. The limit is a
  setting in percent (FIDE's modifier L, KS-L40 in the corpus).
- **Direct encounter (Article 6)** ranks a slice as a whole, so it is a
  slice ranker of its own, not a criterion of a metric: it reads the points
  each ranking of the slice scored against each other one, a metric
  (`PointsAgainstOpponents`) whose calculator takes what a match scored from
  the change of the points, so it follows how the phase scores (3-1-0 too),
  and keeps the points of a win, the most a match not played could give
  (Article 6.3). If every ranking of the slice met every other, their points
  rank them (6.2), else one ranks ahead only once no other can catch up, and
  so on (6.3); a group still tied is ranked again by its matches alone, as
  Gacrux does. Forfeits never count (6.1.1); FIDE counts them in round robins
  (15.2), which a setting could follow. Rankings of parallel divisions stay
  tied.
- **Progressive scores (Article 7.5)** are a metric of their own, the points
  after each round from the first to the last round anything counted in of
  the division, calculated from the points by round (which the Swiss system
  keeps anyway); a round later than any before reaches every ranking, with
  the points it has so far, so a new round updates every ranking once. Their
  cut leaves out the first rounds (FIDE's PS-C1), a setting of the criterion
  as for the Buchholz, with a column of its own.

### Templates

A template (`plugins::template::Template`, an axis whose plugins have no
fields) is a quick start: the phases of a whole competition
(`TemplatePhase`: a name as a `Phrase` or none, sources naming earlier phases
of the template by position, and answers to the draft of the phase), which
applying it adds as ordinary phases. Before they are added, its phases are
forms (`PhasesForm`), changed as the form of a new phase is; "Save" adds them
as they stand, as one action (`Session::save_phases`), and "Edit" opens them
again, all together (see [below](#saving-the-phases-together)).
`PhasesForm` holds the phases of any competition before its start, those added
too (`Session::phases_form`), each with its id and the phase of the template it
is. A form of a later phase knows the
forms before it as the phases before it (its context, which the form of a new
phase takes from the phases added), so it takes places of a phase not added
yet and the teams it sends; the match format and drawn pairs are set across
the forms as across added phases. `Competition::expand` turns the phases into `AddPhase`s: each phase
is drafted from its sources (the context of a later one knows what the teams
of the phases before it send, before any of them is added), answered,
completed by the format's suggestions and the implied plugins, and built. A
phase that does not expand is a bug of the template (`TemplateError`); a test
over the catalog expands every template registered and adds its phases.

- **Data, not a calculation**: a template has no fields of its own that are
  translated into phases and then lost, as presets had ("groups", "advancing
  per group"). What a template sets up is said in the configuration of its
  phases, so that templates made from a past competition, or shared, can be
  data too: `expand` takes the phases, not the template. A knockout after
  groups takes how many go on **in total** (places 1..=N of the group phase),
  not per group: a total fills a bracket, which is what matters, and stays
  right when the number of groups changes; where it does not divide by the
  groups, the best of the next place go on, compared across the groups.
- **The same phases whatever the number of entrants**: groups and knockout sets
  up two groups and the best four, and the operator alone decides how many
  groups suit the field; each phase says how many rounds and matches it takes
  with the entrants there are, and warns where they are many. Rejected: a number
  of groups derived from the entrants (it moves while entrants are entered, or
  stands beside a field it no longer fits, and which size of a group is right
  depends on the time and the courts, which the template does not know).
- **Only while the competition has no phase** (D19): a template sets up a
  competition, its first phase taking the registration. A template of one
  phase (a round robin, a single elimination, ...) leaves the phase unnamed,
  as one added by hand.
- **Remembered by its phases, not saved**: the log records the phases it
  expanded into, each edited and removed through its own `AddPhase` as any
  phase. Each remembers where it came from (`TemplateOrigin`: the template's
  id and the phase's position in it), which `reconfigure_phase` keeps whatever
  the edit says, so a template's id is a persistence contract. The competition
  is based on the template of its phases while one of them is left
  (`Session::based_on`, which names the phases added besides and those of it
  removed). A phase of a template counts the hidden fields that differ from
  what is expected of them: the overrides of its phase of the template
  that still fit, else the defaults (`PhaseForm::compared_with`, see
  *Expected values, followed while held*). The template is compared **as it is
  now**: its name is what the operator sees, so what is expected of it is
  what it says now, and a template changed for a good reason makes the
  phases it set up earlier differ where they no longer match. Its phases
  follow the rule of what the standings show; a template says nothing about
  columns.
- **One undo step** (D20): the session adds its phases with
  `SessionHistory::apply_all`, so one undo takes all of them back.
- **Names in the operator's language**: the app expands with the names its
  `Translator` gives the template's phrases (`.phase-<key>`), as the operator
  would have typed them; they are names like any other afterwards.
- **No DYP templates**: whether the phases taking the registration are played
  by drawn pairs is the operator's choice for any template but a Monster DYP,
  which is a DYP of its own; no template sets it.

Rejected: a read-only preview of the phases, refined once added (it read as
the form it is not: settings shown that could not be changed, unlike the form
of a new phase); a draft copy of the competition the phases are added to
before they are (the forms need only know each other, as a new phase knows
the phases added); a transition adding a template's phases, or recording which
template set up a competition (removing a phase is an undo of its `AddPhase`,
which would leave such an entry behind; the origin on each `AddPhase` follows
it by itself); saving the template's phases as they were when applied (what
the operator expects of a template is what its name stands for now, and
saving them would make every template a frozen copy in every log); only
templates whose hidden settings are the defaults, so that nothing needs
remembering (it holds for the first templates, not for those to come);
templates as code of the app
(a third party could not add one, and the CLI would repeat them); fields of a
template (they are lost once applied, and the operator then edits what they
turned into in another vocabulary); a template of several knockouts by places
(rare, and usually of different sizes, i.e. separate phases).

## Persistence

### Snapshots

`Competition` and everything in it serializes through `typetag`: each trait
opts in once, each impl names an explicit namespaced tag (`#[axis]` and
`#[register]` do it for plugins, with the plugin id):

```rust
#[typetag::serde(tag = "type", content = "value")]
pub trait TypeMapValue: Any + Debug + DynClone {}

#[typetag::serde(name = "tournament_engine::eliminates")]
impl TypeMapValue for Eliminates {}
```

A metric's tag may equal its calculator's id, since every trait has its own
registry. Two findings from `typetag`'s source:

- **Adjacent tagging is required for non-self-describing formats** (postcard).
  Internal tagging serializes the content through an adapter claiming
  `is_human_readable() == true` while deserialization sees the real format, so a
  `Uuid` is written as a string and read as bytes. (Upstream bug, reported
  against 0.2.23.)
- **A tag collision fails loudly** on deserialization ("non-unique tag").

`IdMap` and `TypeMap` serialize as plain sequences with keys omitted (each value
carries its key); sound because both wrap an `IndexMap`, so insertion order
round-trips. Tags are strings, so keep them short.

### The transition log

The log holds a `CompetitionTransition`, an enum of the engine's transitions,
each written under the name of its variant as `{<variant>: <transition>}`
(serde's external tagging):
`CompetitionStateMachine = StateMachine<Competition, CompetitionTransition>`.
The transitions are a closed set: plugins are the extension points, and a
consumer recognizes what an entry did by an exhaustive `match` rather than by
downcasting. Until format 3 the log held a `typetag` trait object, written
`{"type": <tag>, "value": <transition>}` under a namespaced tag
(`tournament_engine::add_entrant`); a converter rewrites it. A variant's name is
its tag: no namespace, since nothing outside the enum shares the name space,
and renaming one needs a converter, which the pinned names in
`tests/transition_log_serialization.rs` make deliberate.

Rejected: a `typetag` trait open to third-party transitions (none has been
needed, and every consumer recognizing an entry would downcast with a
fallback); serde's derived adjacent tagging, which kept the old layout but
reads the tag as an identifier, which postcard does not support; serializing
the enum by hand in the old layout (a serializer of its own, to save one
converter).

With `undoable-state-machine`'s `serde` feature the machine
serializes as its log, undo entries included. Deserializing replays it
(`StateMachine::build`) rather than trusting a stored state, so the state cannot
drift from its log, and a log that no longer replays fails to load.

A snapshot loads without replay but holds only the current state; a log keeps
how it came about, so a result reported before a restore can still be undone.

### When each entry was appended

Every entry of the log, undo entries included, records when it was appended:
`CompetitionStateMachine` keeps `undoable-state-machine`'s entry metadata as an
`EntryMeta`, its `at` a `Timestamp` (UTC, milliseconds since the Unix epoch,
written as that number: `"meta": {"at": 1764000000000}`). It is no transition
data: an undo entry holds no transition, and `Transition::apply` never sees it,
so replays stay deterministic.

- **The state machine carries it, opaque.** `LogEntry<T, M>` holds whatever the
  consumer records about an entry; every operation appending one takes it,
  those of `SessionHistory` too (an action's entries share it, as do the undos
  `apply_all` appends after a refusal). So the compiler sees that every entry
  has one, also those the state machine appends itself. The crate stays free of
  clocks and hashing.
- **The clock is the app's** (`clock.rs`: `SystemTime` natively, `Date.now()`
  on wasm, where `SystemTime` panics); `Session` dates each action by it, tests
  set their own. The engine reads no clock.
- **Times are only told, never relied on.** The order of the log is the order
  of what happened; a device's clock may be wrong or go back, and nothing
  checks that times increase. An entry saved before times were recorded has
  `"at": null`, which only a converted file holds: `EntryMeta::recorded_at` is
  the only way to make one.
- **More of the same kind goes into `EntryMeta`**, e.g. who appended an entry.
  A hash chain over the log is a matter of the saved form rather (converters
  rewrite older entries), computed when saving and checked when loading.

Rejected: the time as transition data (an undo has none); times kept next to
the log by entry id or position (whether every entry has one would rest on
every path appending, the state machine's own undos among them); the clock in
the state machine (it would no longer be generic over what is recorded); the
time as an RFC 3339 string (readable in a file, but a date crate or hand-written
formatting for nothing the program needs).

### The competition next to its log

A log replays only as long as every transition and plugin behaves as it did:
a changed pairing leaves later results naming matches that no longer exist, a
fixed metric changes the standings of a finished competition. Every
behaviour is kept for two years after it was replaced (see
[How long saves keep playing](#how-long-saves-keep-playing)), not for ever. So a file holds the competition its log replayed into next to the
log, and so does the browser's storage (which stores the file), for a version that can no longer
replay it to show it read-only instead (*planned*), and to tell a replay that
comes out otherwise. The log stays what
is loaded; the competition is only read in place of it. Its serialized form is
a persistence contract too: a change of it raises the file's format and adds a
converter, as one of the log does (see [Golden saves](#golden-saves)). Holding
it did not raise the format, since older versions ignore it. It still
holds the rank and unique rank of every ranking and the order of the standings,
as when they were stored: a division computes them when it is written, and reads
but drops them when it is read (see [Metrics](#metrics-plugin-produced-ranking-data)).

Loading or importing compares the two, phase by phase, on what a replay must
keep: the matches with their results and byes (annotations left out, since a
later version may add one, and the stored competition read and written again,
so that a field it adds is in both) and the ranks as stored (a division sorts
them anew when read). Where a phase differs, the operator is told, naming it,
and the competition as stored is kept as the file's `played` next to the
replay, with the number of entries of the log it was played with, until the
operator lets go of it: every save and export holds it, and later loads compare
it with the replay of that many entries, so that a fix bringing back how it was
played ends the notice. Holding it did not raise the format either.

Rejected: every version of every behaviour for ever (unbounded, and keeps old bugs);
only the competition (no undo, no history); a smaller, display-only archive
instead of the competition (cannot be continued from or compared with a
replay).

### Tag stability

A tag is a persistence contract, not a name: renaming or moving a type must not
change it, so tags are written out and pinned in tests, for plugins, metrics
and annotations alike (a transition is named by its variant, see
[The transition log](#the-transition-log)). Since v0.1.0 saved competitions of real users
depend on them: a tag may be added, never changed or given another meaning.

The namespace is the crate defining the type (`tournament_engine::points`), not
the product: published as Tournamo, the tags stayed, since a crate's tags
should not change with what an application built on it is called. Rejected:
renaming them to the product's namespace before the release (churn in every
tag, plugin id and Fluent key, for a name the crates do not carry).

Rejected: `TypeId` (stable only within a build); a hand-rolled binary tag
registry (reimplements `typetag`); auto-derived tags from the type path
(silently change on a rename).

### Versions of a plugin

What a change of a plugin must keep is that every saved log replays as it was
played (see [Golden saves](#golden-saves)), not that it replays into the
competition saved with it. A new version is the last resort; first, in this
order:

1. **Nothing**, where saved logs still replay as played and only the
   competition differs, e.g. a format attaching an annotation to its matches
   that it did not before.
2. **A default**: a new field whose `#[serde(default)]` is how saved phases
   were played, while `#[plugin(default ..)]` offers new phases what they are
   to get.
3. **A converter** of the file format (`file/convert.rs`), rewriting what
   saved files hold so that their logs replay as played, where a default
   cannot express it (a field renamed or of another type, an old behaviour
   that is no default of the field's type).

A plugin that would replay saved logs differently even then (other matches,
results that no longer fit, other ranks) gets a new version rather than a
change: `#[plugin(id = .., version = 2)]`
is a type of its own, tagged `<id>@2`, while the first keeps the bare id. Each
version replays what was saved with it exactly. An earlier version moves to
`plugins::deprecated` as a frozen copy of the plugin as it was, which is
never changed and referenced nowhere outside its file, its tests included: it shares no code with its
later versions, only what the engine provides every plugin (the bracket of a
knockout, the traits) and the types a saved competition holds (annotations,
metrics), whose tags have one type each. So a later change of the plugin cannot
reach the version saved competitions replay with, and dropping that version
deletes a file. The versions share the id their texts, templates and suggestions
go by (`plugin_factory::unversioned`).
The catalog offers the latest version only (`AnyAxis::entries`, which is also
what is implied and suggested from); any version is found by its id
(`AnyAxis::entry`), and an earlier one names its successor
(`PluginEntry::successor`).

A phase keeps the version it was added with. Its form shows an earlier one as
such (`FormView::outdated`), and `PhaseForm::update_plugins` answers it by the
latest version, keeping the answers that takes (`Draft::update`). The update is
an ordinary edit of the phase: a `Replace` of its `AddPhase`, refused, naming
the matches, where results reported do not fit the new version, which the
dry run of the edit finds (see
[Changing a phase after it was added](#changing-a-phase-after-it-was-added)).

Dropping a version once it is old, two years after its successor was released
at the earliest (*planned*, see [How long saves keep playing](#how-long-saves-keep-playing)): the log keeps the original
`AddPhase` even after an update, and the competition next to it holds the
version too, so deleting its type would break every competition that ever used
it. Dropping it is a converter instead (see [Golden saves](#golden-saves)),
rewriting its tag to the next version's in log and competition, with whatever
its configuration and state need; a log that then no longer replays is shown
read-only from the competition next to it (see
[The competition next to its log](#the-competition-next-to-its-log)).

Rejected: a new plugin under a new id with the old one marked deprecated
(duplicates label, translations and templates, and says nothing about which
replaces which); a hidden revision field in one type (a draft builds a plugin
by deserializing its answers, so a field left out would be read as the oldest
revision unless the draft special-cased it, and the old behaviour would live
on as branches of the current type); versions sharing their code where they
agree (a change meant for the latest version reaches the earlier ones unseen).

### Golden saves

Stable tags keep a log loading, not playing the same: a changed format, metric
or check replays an old log into another competition, or not at all, and every
round-trip test still passes, since it saves and replays with the same code.
So each release commits saves of a few scripted competitions (`tournament-app/tests/saves/v<version>/`:
every format, byes, undo, redo, reopened results, edited phases), each the file
that version exports next to the competition it held, serialized. Every later
version must load them, replay each as it was played (the same matches with
the same results, ranked alike) and still show it. The competition it replays
into need not be identical to the one saved: it may hold what a later version
adds, e.g. an annotation a format now attaches to its matches, and is saved
with the next change. Saves are never rewritten: a failing one is a bug,
unless what it was played with was dropped (see
[How long saves keep playing](#how-long-saves-keep-playing)), which drops the
save and goes into `CHANGELOG.md`.

The serialized competition is the expected result: its matches, results and
ranks, compared as JSON since `Competition` has no `PartialEq`, so a test also
catches nondeterminism (e.g. iterating a `HashMap`) and differences between
native and wasm.

**Older layouts are converted, then read by the current types.** A change of
what is saved raises the file's format (`file::Format`) and adds one converter
from the format before to the chain in `tournament-app/src/file/convert.rs`:
a function on the untyped JSON of a log entry and one on that of the
competition, each writing literal JSON of its format, never through the
engine's types, which keep changing. Reading a file of an older format applies
the converters one format at a time and only then deserializes; a file of the
current format is read directly. So a change costs one small function rather
than a reader in every changed type, listing all its fields again; the engine's
types read only the current layout, and no old struct is kept. The crate does
not build while a format lacks its converter, and a converter, like a save, is
never changed once released. The golden saves of older versions are what shows
that the chain reads them. Only a file is versioned: a consumer that serializes
a bare `Competition` or log by itself reads back only what the current version
writes.

Rejected: typed readers per changed type (each repeats all its fields, and
they live in the engine), a crate for versioned structs (keeps every old
struct).

### How long saves keep playing

A competition saved by a released version replays as it was played (see
[Golden saves](#golden-saves)) for at least two years after the release that
replaced how it was played: a behaviour no release adds any more may be
dropped two years after the first release without it at the earliest, so every
competition still played with it is at least two years old by then.

This holds for every change, not only of plugins. A change that would replay
saved logs differently goes the way of [Versions of a plugin](#versions-of-a-plugin):
nothing where they still replay as played, else a default in what is saved
(a field of a transition, phase or competition whose `#[serde(default)]` is
the old behaviour, which new ones are given the new one), else a converter of
the file format; only where none of these keeps them playing, the old
behaviour is kept next to the new one, chosen by what the save holds, as a
version of a plugin is. That covers the engine's own code (scheduling, byes,
numbering, ties broken by lot, the checks of the transitions) and its
dependencies: an upgrade that changes the values a seeded generator draws
(`rand`'s `StdRng` and its sampling are not stable across its minor versions)
is such a change.

A change found to have broken saved competitions after its release is a bug:
the fix restores how competitions saved before it are played. Competitions
continued with the release in between may hold entries of either behaviour;
the competition stored next to each log shows which one it was played with
(see [The competition next to its log](#the-competition-next-to-its-log)).

Dropping a behaviour is a converter to its successor; a log that then no longer
replays is shown read-only from the competition stored next to it (*planned*).

Rejected: keeping every behaviour for ever (unbounded, and every frozen copy
of a plugin is paid for by the page's size, see [Offline and installing](#offline-and-installing));
promising only what golden saves cover (a save of a behaviour nobody scripted
would break unnoticed and unannounced).

## Progression as an undoable state machine

Progress is a sequence of transitions on an initial state, through the generic
`undoable-state-machine` crate. Undo replays the still-active entries from the
initial state, which is why determinism is global: it is why ids derive from
content, consumer data arrives as transition data, and plugin state needs no
undo of its own. `Transition` keeps `check_applicable` and `apply` separate, and
`Competition`'s mutators are crate-internal, so state changes only through
logged transitions.

### Undoing a change by what it did

`CompetitionStateMachineExt::undo_match_result` takes a phase and match, finds
the latest entry in effect that reported it and undoes that, so an operator
correcting an old result does not walk back through everything since. It lives
in the engine because it knows the shape of the log.

- **Found by its variant**: the latest `CompetitionTransition::ReportMatchResult`
  in effect for the match.
- **Refused, not cascaded,** when a later entry depends on it (a final reported
  after the semifinal): the state machine names the failing entry and the log
  stays unchanged.
- **No new transition**: an undo entry, itself undoable.

The same holds for removing a phase (`remove_phase`, the undo of its
`AddPhase`) and undoing the start of a phase (`unstart_phase`, the undo of its
`StartPhase`, or of the `StartCompetition` for a phase fed by the registration
alone, which unstarts the competition with every phase started with it), and
for unpairing a round (`unpair_round`, the undo of the division's latest
`PairRound`; see [Pairing when asked](#pairing-when-asked)). Every
action has a way back of its own, since the session's undo is gone after a
reload: undoing a start is refused while a phase it would unstart has a result
or a phase taking entrants from it has started, which the operator takes back
first. Starting again draws the same lots, from the competition's seed.

### Correcting a result

`CompetitionStateMachineExt::replace_match_result` appends a
`LogEntryKind::Replace` of the `ReportMatchResult` in effect for the match
(`reported_by`), unless the new report enters the match as it was
(`Part::is_entered_as`). Everything after it replays: a later result stays as
long as it applies, which a knockout's next match does while the winner stays,
since `MatchId`s come from content. No new transition and nothing new saved.

- **Refused, not cascaded,** like an undo: a replacement that does not apply
  itself (a draw where the format allows none) or that a later entry does not
  apply after (another winner of a semifinal whose final is played);
  `effects_of(Change::Replace { .. })` names the results in the way.
- **Asked before anything is drawn anew.** A `PairRound` and a `StartPhase` hold
  no pairing and no field, so replaying them on another result can pair a round
  or start a phase otherwise although every entry still applies. One query of
  the engine, `effects_of`, tells from a single replay both what is in the way
  of a change (`Effects::conflicts`) and which matches and teams of the started
  phases would no longer exist (`Effects::gone`); the state machine itself makes
  the change by a plain replay, as it does any. The app makes the query before
  the edit (`Session::edit_report`). Of the phase of the match it asks about the
  matches of rounds paired when asked only, so that the open match of a knockout
  gets its other winner without a question; of later phases about anything gone.
  With nothing to ask and nothing in the way, the edit is made at once; else the
  dialog names the rounds and phases (`EditReportError::Redraws`) and offers to
  keep the matches (correcting in place, where the format takes it) and, with
  nothing in the way, to pair or start again.
- **The answer is checked against the log as it is then**
  (`Session::edit_report_redrawing`): another tab, later a server, may have
  appended entries while the dialog was open. The query is made anew, and the
  edit only if what would be drawn anew is what was agreed to, or nothing; else
  it is asked again.
- **What exists is told by ids**: a match by its teams, their sides and its round,
  a team by its entrants and its division. So another order of the matches or of
  the seeding alone is no question, but swapped sides are, e.g. the colours in
  chess; a result reported for such a match would not apply either. The earlier
  versions of the Dutch system and the Monster DYP, which pair on their own, pair
  anew without a question.
- Rejected: refusing instead of asking (the operator would have to unpair the
  round or undo the start, then edit, then pair or start again); asking whenever
  a round is paired or a phase started since (every correction of a score would
  be); keeping the matches without asking (the operator would not learn that a
  round was paired on a wrong result while it could still be paired again).

**Correcting in place** (`CompetitionStateMachineExt::correct_match_result`,
the transition `CorrectMatchResult`, saved as the `ReportMatchResult` it
holds): the match gets the corrected decision, values and parts, and nothing
else changes. Matches scheduled and reported after it stay as they are, even
where the format would have scheduled otherwise, and so does a phase started
from its phase, with the field it started with; the competition's ranking,
the medals and the lines of who goes on follow that field
(`Competition::takers_of`), and a phase started later takes whom it left. Offered only once a
replacement was refused or asked about (`Session::correctable`), e.g. for a
result of a phase whose next phase has started.

- **The metrics are calculated anew** (`Division::recount`): every calculator,
  a fresh copy of the phase's as configured, starts from its default and counts
  every finished match and reached bye again, round by round, matches before
  byes. Since a calculator's metrics do not depend on the order results come
  in (*Metrics*), that is what the results give, and nothing of the order is
  saved. Calculators need nothing new.
- **The format is asked** (`PhaseFormat::accepts_correction`), since its state
  stays as it was: by default it accepts a correction keeping who won, as a
  knockout must, which keeps who moved on; the formats drawing every round at
  the start accept any.
- **One logged transition**, an action like any other: undoing it replays the
  log without it. Reopening a corrected match undoes its corrections with its
  report, as one action; replacing its report is refused, since the
  corrections would replay after it, so a corrected match is corrected in place
  again. A dry run (`effects_of`) treats a correction that no longer applies
  like a report.
- Rejected: storing the order results and byes counted in, to count them again
  in it (a change of what is saved, for what the order independence of the
  calculators gives for free); a hook on every calculator to take a result
  back.

### Changing a phase after it was added

A consumer reads `Phase::config`, puts it into a draft (`Draft::with_answers`),
lets the operator change it, and hands the built plugins to
`CompetitionStateMachineExt::reconfigure_phase`, which appends a
`LogEntryKind::Replace` of the phase's `AddPhase` with one of the same phase id
(found by downcasting), unless nothing changed.

- **A replacement, not a transition of its own**: everything after it replays on
  the changed phase, results staying while it still schedules their matches,
  metrics recalculated rather than patched. A change a later entry does not fit
  is refused. Changing in place would make every plugin migrate state from
  another configuration.
- **Later phases are asked about**, as for a result (see
  [Correcting a result](#correcting-a-result)): an edit after which a later
  phase would start with other teams or matches is made only once that is agreed
  to (`Session::edit_phase_redrawing`). There is nothing to correct in place, so
  the choice is to start it again or to cancel. What the edit draws anew in the
  phase itself is what it is for, and not asked about.
- **The config is serialized from the state, not stored**: a plugin serializes
  as its answers plus skipped state fields, which `Config::of` drops by the
  schema. So snapshots can be reconfigured too. Rejected: `AddPhase` holding the
  config and building on every replay (built twice, and non-self-describing
  formats cannot read a JSON value back).
- **A format drawing at random draws what does not depend on a field first**, so
  a change keeps what it can: random rounds draws the numbers of a whole table and
  plays as many of its rounds as it has, so rounds can be added after results.

### Saving the phases together

Before the start, `Session::save_phases` makes the phases of the competition
those of a `PhasesForm`: added, changed and removed as one action
(`Action::ChangePhases`, unless it only adds or removes one alone).

- **From the first phase that differs on, all are taken back and added anew**:
  an undo of each `AddPhase`, the last first, then an `AddPhase` of each phase
  of the form, with its id. A phase keeps its id, and so its seed and what it
  draws, and the phase of the template it is; nothing else in the log refers to
  the entry before the start. Those before the first difference stay as they
  were added, and saving what is there appends nothing.
- **Checked before anything is appended**: a form that is not complete is
  refused naming its phase, since `apply_all` would leave what it took back in
  the log.

Rejected: a replacement per phase changed, an undo per phase removed. Each entry
is checked on its own, so a result that fits is refused on the way: two phases
exchanging the places they take overlap after the first replacement, in either
order. A transition setting all phases at once: a second way to add a phase, in
every saved log from then on.

In the GUI, "How it is played" is before the start either that form
(`phase/set_up.rs`), the same for a template, own phases and an edit at every
level, or a summary of the phases saved, to read, with one button opening the
form of all of them. Nothing counts until it is saved: so a change need not fit
at every step, as a Monster DYP chosen before the drawn pairs are taken back,
and what several changes lead to is one undo. Saving with a conflict goes to the
first one; cancelling asks before it loses changes. *Start*, *Undo* and *Redo*
wait while there are any, each saying so; without any, an undo or redo that
changes the phases closes the form. The form goes with its page, which asks
before it is left with changes (*The overview*). The choice of how the
competition is played shows above it while it has no phase, or those just chosen.
The summary marks what differs from the template, like the form, and is laid out
like it: at the basic level the match format and drawn pairs stand once above
the phases, or that the phases differ in them, else in each phase
(`PhasesForm::view_told`). Rejected: in each phase at the basic level too, which
repeats the same line per phase.

Rejected: a form per phase, each change of the basic view made at once and the
rest in a dialog per phase, as it was. The same settings were then edited in two
ways, one of which had to refuse, or keep aside, a change that did not fit yet.

After the start each phase is changed on its own, see
[Changing a phase after it was added](#changing-a-phase-after-it-was-added), by
the results it has to fit.

### Undo and redo of a session

`undo`/`redo` work as in an editor: they undo what the operator did, not what
the log ends with. `undoable_state_machine::SessionHistory` keeps the ids of the
entries the session appended as actions (any change, including a targeted undo
and a reconfiguration), each a group of one or more entries; `undo_last` undoes
the latest in effect, `redo_last` redoes what it undid last while no action was
taken since, each by an ordinary undo entry naming its target, one per entry of
the action. Operations appending an action take the history
(`apply_in`, `undo_match_result`, `reconfigure_phase`).

- **Per session, outside the log**: with a shared log, an operator's undo must
  revert what they did, not what was pulled in or done in another session. A
  loaded competition has nothing to undo; a single result can still be undone
  by `undo_match_result`. The GUI says so under the pointer on Undo while it
  has nothing to undo, since a reload or another tab taking over loses it.
- **A targeted undo is an action**: after `undo-report`, `undo` brings the
  result back.
- **Several entries can be one action** (`SessionHistory::apply_all`): who
  pastes a list of entrants or applies a template of several phases
  and dislikes it expects one undo to take all of it back. The log keeps one
  entry per entrant or phase, each edited and removed through its own entry, so
  the grouping belongs to the history, which is not saved. `apply_all` undoes
  the entries it applied if a later one is refused, which leaves them and their
  undos in the log: the session checks first what it can (the names of a list),
  and the engine refuses adding an entrant for all of them or none. The
  `Action` of a group says what it was as a whole (`AddEntrants`, `AddPhases`,
  `ChangePhases`).
- **Explicit targets**, so an undo means the same however logs are merged.
- **Changes of other sessions leave the history as it is**: what this session
  can undo and redo stays after catching up with them.
- **Fails only because of other sessions** (a dependent change, or the action
  undone or redone elsewhere); then it fails rather than skipping the action,
  and that direction ends there: a failed undo leaves nothing to undo, a failed
  redo nothing to redo, while the other direction stays. `next_undo` and
  `next_redo` do not offer an action undone or redone elsewhere, which is
  cheap to tell; whether a change depends on it shows only by trying, which
  replays the log.
- **The history holds ids, the log says what they did**: `Session` describes
  an action (`Action`, for the announcement) from its log entry, an exhaustive
  `match` on `CompetitionTransition`, rather than keeping descriptions next to
  the history. What a form starts out at after an undo (the phase config, a
  result taken back) is kept apart, since it outlives what can be redone.
- **The seed is no action**, applied outside any history, never undone.

Rejected: deriving the history from the log (`undo` after `undo-report` undid an
unrelated change); dedicated undo/redo log entries (record navigation, not
whose); an origin per user (a user with two sessions); persisting the history
(not part of the competition); ending the history when catching up with another
session (a result reported elsewhere would keep the operator from undoing their
own); keeping an action to try again after it failed (it fails again until the
other session's change is undone); a transition adding several entrants or
phases (editing or removing one of them would need entries of its own); grouping
actions in the app's `Session` alone (every consumer of the history would repeat
it).

## Tournament Report Files

FIDE's Tournament Report File (TRF16, plus the TRF-2026 codes bbpPairings
writes: `142`, `162`) is how chess tools exchange tournaments; the engine reads
and writes it to test a Swiss system against bbpPairings (feature `trf`, off by
default: a consumer that needs it turns it on). Two layers, so that the file
and its meaning change apart:

- `trf::TrfFile` mirrors the file line by line, each field of a player line as
  its columns hold it, and knows nothing of what results mean. Lines of no
  known code stay as they were, a line of a code and a text is a `Header`, so a
  file is written back without losing anything; `parse` then `write` gives
  lines that parse the same, and a written file comes back byte for byte (CR
  line endings, as TRF16 asks and bbpPairings writes; no trailing whitespace,
  no trailing blank rounds). The parser tolerates trailing whitespace, CR LF or
  LF, short lines and lowercase codes, and refuses text between the columns,
  which a misaligned file has, naming its line and column.
- `trf::History` is what was played, in the engine's types: players with
  their starting numbers, each round's games (`Sides` of `EntrantId`s, side A
  white; a `Decision` for side A, `ResultReason::FORFEIT` and `trf::NOT_RATED` its reasons, or a
  double forfeit) and its unpaired players with why (`Absence`), and the
  points of each kind of result (`Scoring`, read as bbpPairings reads `BB?`
  and `162` lines). It is not a `Competition`: no phase format schedules the
  pairings a file lists, and a test format that did would be thrown away once
  the Swiss system exists, which will then produce a `History` of its matches
  to compare them. Each player is in every round once, a game or unpaired, so
  that what the Dutch rules need (colours, floats, byes) is derived from it
  alone.

A starting number is kept as it is, gaps too (a tournament program's file may
have them, though bbpPairings refuses them), and gives the player's id (a
UUIDv5), so reading a file twice gives the same ids; lines may come in any
order. Writing a history back goes into the file it came
from (`write_into`), replacing only the points and rounds, so names, ratings and
headers stay, as bbpPairings writes a generated tournament into its model file.
The points a file states are checked against those its results give and differ
only as a warning: a tool's tiebreak or acceleration may be in them.

Refused rather than guessed: a bye code (`U`, `F`, `H`, `Z`) with an opponent,
a game result without one (which bbpPairings reads as a bye, `0000 - +` as a
pairing-allocated one), and the two entries of a game disagreeing. A game paired but not played
(an opponent and a colour, no result) is read as a game without outcome, which
bbpPairings refuses but a tournament program exports while a round is played.

### bbpPairings as the reference

The Dutch system is compared with bbpPairings, the reference implementation, in
the two directions FIDE's endorsement of a pairing program takes (a random
tournament generator and a pairing checker), both on real competitions built
and played through the existing transitions alone, so that the pairing code,
metrics, byes and points take the path they take in the app
(`tournament-engine/tests/bbp_pairings`):

1. **bbpPairings' tournaments, our pairing.** A tournament bbpPairings
   generates holds its pairing of every round given the rounds before it. Read
   into a competition (TRF → Competition: an `AddEntrant` per starting number,
   an `AddPhase`, `StartCompetition` ordering the entrants by starting number in
   tiers of one, a `PairRound` per round, a `ReportMatchResult` per game), its
   phase asks the format
   compared to pair each round and compares the answer with the file's round:
   the same pairs, the same colours (side A white), the same bye.
2. **Our tournaments, checked by bbpPairings.** A seeded generator of results
   (the higher-rated side wins more often, as the Elo rating predicts, and a
   share of the games is drawn) plays whole competitions of the format, in
   three of four with games forfeited by one side or both, and, before each
   round is paired, round 1 included, players marked absent from it (with a bye
   asked for or without), withdrawing and joining late, which
   go through Competition → TRF (rounds by `Match::round`, side A white, byes
   as `U`, starting numbers in the order of `initial_unique_rank`) to `-c`.
   The log of each, saved and replayed, gives the same tournament.

A competition's matches come only from its format, so the rounds of a file are
played by **`GivenRounds`** (`plugins::phase_format`, behind `test-util`): a
generic phase format holding the given rounds (matches as sides of entrants,
side A first, and byes; by entrant, since ranking ids exist only once the
phase starts) and an inner format. Each time it pairs a round (when asked, as
its inner format does), it asks the
inner format what it would schedule from exactly that division and keeps the
answer (`GivenRounds::answers`), then schedules the given round; after them it
stops, or lets the inner format go on. Everything else of `PhaseFormat` is the
inner format's. One replay thus compares every round, each on the history the
file gives, and a difference in one round leaves the rounds after it to be
compared. It only makes sense with an inner format that derives everything from
the `DivisionView`, as the Dutch system will (#120) and the Monster DYP does: a
format keeping state of its own (a knockout's bracket) builds it from answers
that were thrown away. It is a test plugin, kept out of the catalog, not a way
to import a tournament: a production plugin would freeze the whole history in
a phase's configuration and become something saved files depend on. The app's
TRF import logs the pairings as given instead, by changing the matches of a
round (see [Changing matches by hand](#changing-matches-by-hand)).

A round the format compared schedules nothing for is paired otherwise. A tournament's unplayed games are converted
too: forfeits and double forfeits are reported, and a player not paired other
than for the pairing-allocated bye is marked absent (`MarkAbsent`) from the
round before it is paired (`PairRound`, appended for each round once it is the
round to pair), so that the format compared pairs it without them, with the bye
they asked for (`F`, `H`, `Z`) or none (a blank
round), scored by every kind of points TRF has; a game not rated takes a
test match format declaring its reason. Every test reading or writing a TRF
file goes through a competition (TRF → Competition → TRF): bbpPairings' own
tournaments check without a discrepancy, the next round of arbitrary
competitions (every result and bye, rounds without a game after the first,
other points, histories no pairing system would give) is paired as our Dutch system pairs it, also in that neither finds
a valid pairing (1000 in every run with the program, 30000 in the full set:
the tournaments of either direction resemble real ones and rarely reach the
edge cases these do), and each request is cut from a competition. The number of rounds (`XXR`) and the colour of the
top player in round 1 (`XXC`) are those of the competition's Dutch system, the
colour as drawn where it is drawn by lot (`Dutch::top_white_in`); a file
without them is played with as many rounds as it has and the colour
bbpPairings infers from round 1, so that it comes back with them. The phase
gives sides roles (side A white), and a forfeit whose colours were never drawn
is scheduled `WithoutRoles` (see [Roles of the sides](#roles-of-the-sides)), so
that it comes back without colours. bbpPairings refuses gaps
in the starting numbers, which a test pins. A round paired otherwise saves the
request in `target/cargo/tmp/bbp-mismatches/`, named by tournament and round: what
the competition compared played before the round, with its number of rounds
and initial colour, and who is absent from the round with a bye they asked
for, as a file for `bbpPairings.exe --dutch <file> -p`. The competition may
have marked them absent from a round it has not paired yet: an arbitrary
request is made by a competition that plays its history and marks who it names
absent from the round after. TRF writes a player not paired as a blank round,
so after a round pairing nobody (byes asked for and blanks) a request naming
nobody absent would read as one for that round; an arbitrary request after such
a round names someone. A test with the binary checks that bbpPairings pairs
each request cut from its tournaments as it did, byes asked for included, which
is what makes such a file reproduce the round.

**The corpus of Gacrux.** Gacrux (`OttoMilvang/TieBreakServer`, MIT, FIDE's
checker of pairings and tie-breaks, which its endorsement of tournament
programs uses) tests itself on a corpus of TRF-2026 tournaments, each marked
valid if its pairings are those the rules prescribe (and its ranks those its
tie-breaks give). Its tournaments of individuals that are valid and use no
record changing the pairings that we lack (`250` acceleration, `260` players
who must not meet, `299` adjustments of a score) are read into a competition
and paired by the Dutch system as in direction 1, once bbpPairings has checked
them (`-c`) without a discrepancy: the corpus is a source of tournaments, not a
second reference. A tournament bbpPairings pairs otherwise would be a
disagreement between the corpus and bbpPairings, decided like any doubt about
bbpPairings' reading of the rules; at the commit pinned, there is none (and it
refuses each of these tournaments marked invalid), while Gacrux refuses some the
corpus marks valid. The records it holds that do not change the pairings of a finished
tournament are read as lines without meaning (`152` the colour of the top
player, inferred from round 1; `212` the tie-breaks). Its ranks are not
compared here: those of its tournaments whose tie-breaks we offer are compared
in `tests/fide_tie_breaks`, see [FIDE's tie-breaks](#fides-tie-breaks).

The **fast set** runs in every `cargo test`, natively and in wasm, without the
program: the fixtures of `tests/bbp_pairings/fixtures/` (several sizes, odd
fields, 3-1-0 scoring, and a sample of the corpus of Gacrux), read and played
round by round, their round trip TRF → Competition → TRF, and the replay of our
competitions. Everything calling the program needs `BBP_PAIRINGS` and is
skipped without it, the corpus also `GACRUX_CORPUS`. The **full set** (2500
tournaments of each direction, of up to 61 and 80 players, 18 large ones of
100 to 300 players and 13 to 15 rounds in both directions, and the corpus) is
`#[ignore]`d and runs through `full-set.sh` (the manual hook `bbp-pairings`,
by default with `bbpPairings` on the PATH and the corpus in `target/gacrux`), in
CI on the release of bbpPairings the workflow pins by checksum and the corpus
at the commit `fetch-gacrux-corpus.sh` pins, with its checksums. CI splits it
over three runners: the pairings of the corpus, most of the work, in two parts
(`GACRUX_PART`, every other tournament), and all other tests.
The converters live in the tests until the app imports and exports TRF.

### The matching of the Dutch system

The Dutch rules are a lexicographic order of criteria, which the pairing turns
into edge weights (#124) of a maximum-weight matching on a general graph
(`plugins::phase_format::dutch::matching`, #123): vertices are indices, the
weight of an edge a function, and the module depends on no other type of the
engine, so that it could move into a crate of its own. **Our own
implementation**, since no crate fits: `mwmatching` takes `i32` weights only and
is unmaintained since 2018, `blossom` matches by cardinality only, and
`integer-blossom` (young, little used) takes a dense matrix of its weight type
and offers no maximum cardinality. bbpPairings (Apache-2.0) has its own too; we
took no code from it, only the observation below on updates.

- **The algorithm** is the primal-dual method of Edmonds as Galil presents it
  (1986), laid out like Joris van Rantwijk's `mwmatching.py`: `O(n³)` on dense
  graphs, the shape of a Swiss round (everyone may meet everyone not met yet).
  Galil's stages remove every label after each augmentation, so every free
  vertex scans all its edges again: about `n³/4` slack computations, 40 s for
  2000 players. An augmentation here dissolves only the two alternating trees
  it joins; the others keep their labels, and only what they noted about the
  dissolved trees' S-vertices (least-slack edges, vertices of T-blossoms
  reached) is found anew. Early on the trees are small, so this scans 30 to 60
  times fewer edges. A round of 500 players takes 30 ms natively, one of 2000
  about 0.6 s, and under a second in wasm (benchmark `dutch_matching`, on
  weights shaped like a round: closeness of scores above a random tiebreak).
- **Maximum cardinality first** comes from the weights: every edge weighs
  `c = ⌊n / 2⌋ · max + 1` more, which outweighs any matching, so the
  maximum-weight matching has the most pairs. Unlike `mwmatching`'s maximum
  cardinality mode, whose dual variables may turn negative, the duals then
  stay within `0..=4 · (max + c)`: **unsigned weights**, generic over a
  `Weight` trait implemented for the standard unsigned integers and for
  `Wide<LIMBS>`, an integer of a fixed number of 64-bit limbs (`Copy`, so
  the matcher's arithmetic stays that of plain integers), since the criteria
  need hundreds of bits. A weight too large for its type with that headroom
  panics; the pairing picks the width by the size of the field. The duals are
  doubled, so integers hold them.
- **Weights in a dense matrix** (`n²` of them, as bbpPairings keeps them; 64 MB
  of `u128` for 2000 players), read row by row on the hot path, so the weight
  function is asked once per pair. Next to it a matrix of whether there is an
  edge, which the scans ask first: comparing a weight of several limbs with
  zero took a quarter of the time of a Dutch round.
- **Updates** (`Matching`): the Dutch criteria ask for a matching per
  player of each bracket, each after changing the edges of a vertex or two,
  so the matcher repairs its last solution as bbpPairings' does rather than
  start anew: `set_weight` releases the vertex whose edges change, unless
  the other end of the edge is released already (unmatched, its former
  partner too, out of its blossoms, which hand their duals to their vertices
  so that every slack stays non-negative and every matched and blossom edge
  tight), and `solve` gives each vertex released the least dual its edges
  allow and grows trees from the vertices unmatched, everything else kept:
  `O(k · n²)` for `k` vertices released. The vertices unmatched then have different duals, so a
  tree ends when any of its S-vertices reaches zero, the path from its root
  flipped if that is another one (Galil's stages assume equal duals of the
  unmatched, and stop when the first reaches zero); a vertex unmatched at
  zero stays out of the trees, and a tight edge to it is an augmenting path.
  The slack between two S-blossoms stays even as long as the roots' duals
  have the same parity, so a root of another parity than the first is raised
  by one (in a blossom, which hands one of its dual to its vertices, or is
  dissolved at zero). A weight set unchanged releases nothing. The declared
  greatest weight fixes `c`, since the weights change; a released vertex's
  dual, at most `2 · (max + c)`, keeps every sum within the same
  `4 · (max + c)`.
- **Starting anew where most changed**: where at least half the vertices were
  released (as every round starts, its weights set before the first bracket),
  `solve` starts from a greedy matching instead: each vertex's dual the weight
  of its heaviest edge, the edges as heavy as both their vertices' heaviest
  matched. Galil's equal duals grow blossom after blossom on the nearly equal
  weights before the first bracket (a round of 200 took 0.4 s to match them);
  the greedy start leaves little to augment. After an augmentation, only the
  S-vertices left are searched for the least-slack edges noted, and a
  least-slack edge is compared by the slack noted with it.
- **Tests** compare it with trying every matching on thousands of random small
  graphs (ties and large weights included), and check on larger ones that the
  dual variables prove the matching optimal (complementary slackness), natively
  and in wasm.

### The pairing state of the Dutch system

What the Dutch rules need of each player before a round (#120) is worked out
from the division each time a round is paired, never stored:
`dutch::PairingState::of(view, round)` reads the finished matches and reached
byes of the rounds before `round`, in `O(matches + byes)`, small next to the
matching. Opponents and colours are no metrics: they are lookups of what each
match keeps, and as metrics they would copy the matches into every ranking on
every result and into every saved snapshot, saving no work.

- **The score before a round** is the one thing the matches do not tell, since
  what a result is worth depends on how the points are configured: the metric
  `PointsByRound` records the points each ranking gained in each round, the
  change of its `Points` that a match or bye made (from `OldMetrics`), by
  round, so that it follows any scoring and does not depend on the order
  results come in. A format reading it requires it, and the form adds it.
- **Colours and opponents** come from the games played: a forfeit has neither,
  so its opponents may meet again. The colour preference follows C.04.3 A.6
  as bbpPairings decides where its rules disagree: a colour difference beyond
  one first, then two games of a colour last, then a difference of one, then
  the other colour than last.
- **Floats**: a game floats the player of the higher score before the round
  down and the other up; a round not played floats down where it gained more
  points than a loss of the division's `PointsCalculator` gives, as
  bbpPairings decides it (none without one).
- **The bye**: a player who had the pairing-allocated bye, won by forfeit or
  had a full-point bye may not get it again, by kind, not by points.

These match the checklist bbpPairings writes with a pairing (`-l`): after
each tournament of the fixtures with games not played (checklists committed
next to the fixtures), and, where `BBP_PAIRINGS` names the program, before
every round of every fixture and of tournaments it generates.

### The colours of the Dutch system

Side A of a match plays white, where the phase gives sides roles (see [Roles
of the sides](#roles-of-the-sides)). The GUI and the CLI show the sides as they do
for every format, without naming colours: chess players read the first named
as white, and what side A means in another sport (the home side, say) is not
the format's to say; the manual's page says it.

For such a sport, the phase gives sides no roles (see [Roles of the
sides](#roles-of-the-sides); the Dutch system suggests roles), which the
format's field `colours` (expert, a choice of three like the initial colour)
follows unless it says yes or no, e.g. no for a home side named but not
balanced. Without colours for the pairing: no player has a colour preference, so the absolute
criterion of colours keeps nobody apart, and the criteria of colours are left
out of the weights, so the floats decide among the pairings of a bracket. The
sides are still given as the colours would be (`colour_of` is unchanged),
alternating them for free. Out of bbpPairings' reach, this is tested on its
own; the full set covers only colours counting.

The colours of a pair are given once the pairing is made (#121), by a function
of the two players' pairing state and pairing numbers alone
(`dutch::colour_of`), the rules of C.04.3 E in order, decided as
bbpPairings decides them:

1. Both preferences granted, or the only one.
2. The stronger one granted; of two absolute ones, that of the wider colour
   difference. bbpPairings does not ask whether they are topscorers' (only
   topscorers of the same absolute preference may meet), and neither do we.
3. Alternating from the most recent game in which the colours differed, the
   games of each player counted back from their last game played, so that
   rounds without a game are skipped rather than aligned by round.
4. The preference of the player ranking higher (score, then pairing number).
5. Without games: the player ranking higher gets the initial colour with an
   odd pairing number, else the other one.

**The initial colour**, that of the top player in round 1, is a field of the
format: white, black, or by lot (no answer, see [A choice among named
answers](#a-choice-among-named-answers)), drawn from the division's
`rng`, so that it replays the same and every round reads it anew (rule 5
needs it in every round) without the format keeping it. Round 1 is these
rules applied to players without games: the top half against the bottom half
by pairing number, colours alternating from the top board.

**Pairing numbers** are the order of the division's rankings
(`initial_unique_rank`), counted as bbpPairings counts them (its effective
pairing numbers, `Tournament::updateRanks`): every player paired in the round,
and a player absent from it only if they took part in a pairing before, with
a match (a forfeit too) or the pairing-allocated bye. A player who only ever
asked for byes takes no number, which changes the parity rule 5 reads for
everyone after them.

Besides unit tests of each rule and of the colours not depending on which
player of a pair is asked about, every pair of every round of the fixtures
(and, with the program, of tournaments it generates without absences) has the
colours bbpPairings gave it, each rule deciding some.

### The bye of the Dutch system

With an odd number of players to pair, one gets the pairing-allocated bye
(#122): the eligible player (see the pairing state) of the lowest score whom
the others leave pairable, and of those, the one the criteria below choose,
the lowest ranked where nothing else decides. In round 1 that is the last
player.

- **No vertex for the bye**, as bbpPairings does it too (checked in its
  source, v6.0.0): a matching of the most pairs leaves exactly one of an odd
  number of players unpaired, who gets the bye. A vertex of its own would only
  add edges that say the same thing.
- **Its score first, as bbpPairings finds it**: a first matching of all
  players, before any bracket, whose edges weigh 1 plus 1 for each player not
  eligible, above the sum of the fields of their score groups, leaves out an
  eligible player of the lowest score the others leave pairable; its score is
  the score of the bye, and every player above it (or not eligible) weighs one
  more in the top field of the criteria from then on (see *The criteria of the
  Dutch system*), so that no later matching gives the bye to anyone else. An
  earlier version of this section weighed every score at once in one
  matching; it was replaced by bbpPairings' two steps when the procedure was
  ported, as the steps after it read the score of the bye.
- **Who of that score gets it** is left to the criteria: the fewest games not
  played (C9), where the bye goes to the one player the bracket of its score
  leaves over, and then the brackets' own order, the lowest ranked where
  nothing else decides. A matching that leaves out a player not eligible, or
  more than one, is no pairing. Random small fields check that the score of
  the bye is the one trying every candidate in turn finds.

### The criteria of the Dutch system

The rules (C.04.3 C) are a lexicographic order of criteria: absolute ones a
pairing must meet, quality ones it should meet as well as it can, each before
all those below it. `dutch::pair` pairs a round by them (#124) as bbpPairings
v6.0.0 does, since conformance is measured against it and the rules leave
choices to the program (how far an exchange reaches, which of equal pairings
is taken): we ported its procedure (`dutch.cpp`, `computeMatching`; Apache-2.0,
whose terms allow it, and noted here) step by step, its arithmetic included,
and took no code of the other programs (the Go chesspairing, caissify), which
were not studied. What it computes is integers, so a port computing the same
integers pairs the same; where the rules and bbpPairings differ, we follow
bbpPairings and record the difference once one is found.

- **The criteria as weights** (`pairing::Criteria`): each edge weighs
  fields of bits, the most significant first, each holding a sum over the
  pairs of a matching without carrying into the field above (with a rare
  exception bbpPairings has too, kept as it is): completion and the bye, the
  pairs and their scores of the current bracket, then of the next one (so
  that those moved down leave it pairable), the games not played of the bye
  (C9), four colour criteria (the same absolute colour difference, absolute
  preference, preference, strong preference), and the floats of the two
  rounds before (C14 to C21: how many float again, then their scores), with
  room below for the procedure. A field counting pairs takes as many bits as
  the largest score group needs, one counting by score group a field per
  group: a few hundred bits for a few hundred players, more with many scores.
  The absolute criteria are the edges themselves: no edge between players who
  met, or of the same absolute colour preference unless one is a topscorer
  in the last round (a score above half the most points the rounds before
  could give, as bbpPairings rounds it).
- **The weight type is chosen by the field**: `Wide<LIMBS>` of 4, 8, 16, 32,
  64 or 256 limbs, the least that holds the weights with the matcher's
  headroom; beyond 16384 bits (thousands of different scores) the pairing
  panics. Copying weights wider than needed is most of the time a matching
  takes (a field of 200 needs about 6 limbs, and took twice as long with 16);
  each width is a monomorphized copy of the procedure, about 10 KB of the
  GUI's wasm with gzip, so widths of 1 and 2 limbs, which save little on small
  fields, are left out.
- **Bracket by bracket** (`pairing::Bracketing`): before the first bracket a
  matching of everyone checks that a pairing exists and finds the score of
  the bye. Then each bracket (the players moved down and the score group)
  sets the weights of its edges and of those to the next score group, and
  fixes its pairs step by step, each step a matching of all players after
  changing the weights of a few edges: which players moved down are paired
  (the highest of each score where not all are), their opponents (the
  highest the criteria allow), which players of S1 and S2 are exchanged (the
  fewest, the smallest differences of their numbers, the lowest of S1 and
  the highest of S2), then each player's opponent, the highest the criteria
  allow. A pair fixed weighs more than any other edge and its players have
  no other.
- **Our matcher differs** from bbpPairings' in two ways the procedure does
  not see: it always pairs the most players (bbpPairings' weights make the
  heaviest matching the largest), and it breaks ties between matchings of the
  same weight otherwise; every step reads only what the weights decide.
- **Cost**: the procedure asks for a matching per player of each bracket,
  each repaired from the last one (*The matching of the Dutch system*,
  *Updates*), so a round costs about `O(n³)`. Nine rounds (benchmark
  `large_tournament`, `swiss`, played or loaded alike) take natively 0.07 s
  for 100 players, 0.44 s for 200 and 7.5 s for 500, in wasm about 0.13 s,
  0.6 s and 13 s; bbpPairings took 0.16 s, 1.2 s and 21 s for seven rounds
  (generating a tournament, which pairs every round too), matching from
  scratch each time 3.2 s for 100 and 61 s for 200. Every replay pairs every
  round again, which large fields still feel.
- **The format** pairs round 1 as before and each later one once the round
  before is finished, until its number of rounds (a field), leaving out the
  players absent from it; pairing numbers count those paired and those absent
  who took part in a pairing before (see [The colours of the Dutch
  system](#the-colours-of-the-dutch-system)). Where no
  pairing exists (more rounds than a small field can play without a
  rematch), it schedules nothing, so the phase ends early: FIDE's rules leave
  that case to the arbiter, and a pairing breaking an absolute criterion is
  what bbpPairings refuses too.
- **In the catalog**, it suggests more points, then Buchholz cut 1, Buchholz
  and Sonneborn-Berger, as chess commonly ranks (the points of each round it pairs by among the metrics),
  takes late entrants (paired from the next round paired, as every round is
  paired among the rankings there are) and double forfeits, and accepts any
  correction, keeping the later pairings as FIDE's rules keep them; undoing a
  result is refused as usual where a later round depends on it.

Each criterion has unit tests on small hand-built fields, showing that it
decides against those below it, among them bbpPairings' own tests of C5 and
C9. Every round of every fixture is paired as bbpPairings paired it, and,
with the program, every round of the tournaments it generates (absences,
forfeits and other points included), and it finds our competitions paired as
it would pair them.

The full set of the comparison (2500 tournaments bbpPairings generated, of 7
to 61 players and 5 to 11 rounds, and 2500 competitions of ours of 2 to 80
players) has no mismatch, so no finding of a difference between the rules and
bbpPairings is recorded yet.

The matches of a round are scheduled from the top board down, in FIDE's order:
the higher score of the pair, then the sum of both, then the pairing number of
the higher player. So their numbers and [boards](#places) follow it; bbpPairings
lists its pairs in an order of its own, which the comparison ignores.

### How many rounds the Dutch system plays

`PhaseFormat::length` says before the start how many rounds and matches a
division takes. The other formats know it exactly, but for the second grand
final of a double elimination. The Dutch system plays its rounds unless no
pairing is left: two players never meet twice, nor, by colours, two who must
both get the same colour, so the players may be split into groups that cannot
be paired within themselves before everyone has met everyone. Whether that
happens depends on the results, and no simple rule tells the first round it can
happen in.

So the number of rounds relied on comes from simulations: 1 round for 2 players,
3 for 3 or 4, and n - 3 from 5 on, n being the number of players rounded up to
an even one, whether colours count or not. Up to it, less than 1 % of simulated
tournaments with up to 50 % draws ended early, for every number of players tried
(up to 16). The exception are 10 players over 7 rounds with more draws: about
5 % end early with 70 % of draws and 17 % with 80 %, by colours. With more
rounds set than that, the format says that it may end early (`may_end_early`),
which a consumer warns of. The tests of `length.rs` play every format out
with random results from fixed seeds and compare what it says.

Rejected: playing the phase out before the start, as was done until then. Two
plays do not bound what depends on the results (6 players over 5 rounds were
said to take 3 to 4 rounds, and mostly took 5), and pairing a large field takes
seconds.

### How many rounds a running phase plays

`PhaseFormat::last_round` says of a running division which round is its last, so
that the GUI can say "Round 2 of 5" (`Session::last_round`, of several divisions
that of the one playing the most). By default it is what `length` says for the
rankings there are, if that is exact; `Division::last_round` never names one
before a round scheduled already, since a late entrant may take a round robin
more rounds than its new size needs. Two formats say it themselves: random
rounds keep the rounds drawn at the start whoever joins, and the Dutch system
names the rounds it is set to, though it may end early, since that is the number
the operator chose and is warned about, but no more than everyone can meet
everyone in, and the last one paired once it found no pairing.

Where the number depends on the results, as with a grand final that may be
played again, there is none and the GUI says "Round 4". Rejected: "of up to 7",
more words in a narrow line for the few rounds of a double elimination no stage
names; "of 6", wrong once the final is played again. The total is shown where
something says how far a phase is (the list of phases, the heading of the round
shown, a group's card), not on every match of the floor, where it would repeat
in each row.

## Dependencies this implies

- `typetag` (with `inventory`, `erased_serde`) and `serde` for trait objects;
  `postcard` and `serde_json` in tests for a non-self-describing and a
  self-describing format.
- `plugin-factory` (with `inventory`) for axes, catalog, schemas, drafts and
  compatibility; `dyn-clone` for boxed plugins and values.
- `indexmap` for deterministic order, `rustc-hash` for small id keys; `uuid`
  (v5); `rand` and `rand_seeder` for seeded shuffling; `vec1`.
- No `enum_dispatch`, `linkme`, `ambassador` or `intertrait`: each served only
  an alternative ruled out above.

## Frontend

The GUI an organizer runs a competition with, in the browser and offline
(`requirements.md` says what it must do). `tournament-web`,
the CLI's command line in the browser, stays a thin text layer; the GUI is a
separate app, not built on it.

### Framework

**Dioxus** (0.7), rendering real DOM, built with `dx`.

- **Real HTML**: WCAG 2.1 AA, print, embeds and phones need the browser's
  accessibility tree, print styles and text.
- **Readable code**: components are plain functions of the rows they get,
  re-run and diffed.
- **Fast where it matters**: updating long lists was 1.5–2× faster than Leptos
  (see [Performance](#performance)).
- Desktop and mobile stay possible with the same components (a PWA for now).
- **Plain CSS** (`assets/style/`, a file per screen), no Tailwind: no extra tool, a small page.

Rejected: **Leptos** 0.8 (spiked alongside Dioxus on a shared core, commit
`0902482`): loaded slightly faster, but reporting a result took 160–200 ms
against 75–90 ms, and `view!` with memos read worse than `rsx!`. **Canvas GUIs**
(egui, iced, Slint): no accessibility tree, print or browser text.

### The app crate

**A UI-free crate between engine and its interfaces** (`tournament-app`) owns
the operator's session: competition operations, undo history, names (`People`),
storage, forms, data for screens and messages. Both the GUI and the CLI use its
`Session`, which returns typed data instead of text and builds natively and for
wasm, so the operations and what a screen shows are tested without a browser.

The CLI's session wraps it with command parsing, English tables, and explicit
whole-file saves. It does not own another state machine, people map, or undo
history. Action errors come from the app; errors specific to commands, match
numbers, file I/O, and configuration questions belong to the CLI. Its tables
keep their own layout and column order.

`file::File` is the shared serialization envelope. `Session::file` borrows the
log and people for export; a decoded file opens through `Session::from_file`
with no undo history. The CLI omits the optional name and tracks its last saved
log length, keeping its explicit save/exit policy independent of the app's
incremental storage. Neither file path persists history.

Adding several entrants validates the whole batch before appending any entry;
each entrant remains a separate undoable action. The batch API keeps names as
supplied, including spaces inside the CLI's quotes. The single-entrant API
trims input for the GUI. Both share validation and the logged operation.

- **An error type per action**, so a GUI handles exactly what its action can
  return; engine errors are recognized by downcasting, anything unknown is
  `Rejected` with the engine's message.
- **Names are `Option`s** in rows: a log from elsewhere may lack them.
- **The session keeps the actions it did** (`view::Action`, with rows and names
  as they were), so `undo`/`redo` can say what they walked through without
  rebuilding rows from a changed state.

Rejected: in the engine (mixes the log with one screen's needs); in the GUI
crate (testable only in a browser); the CLI's `Session` as it is (answers with
text).

### Storage

**IndexedDB, one record per competition: its file** (see below), without the
name, rewritten whole with each change as it is accepted, so no accepted result
is lost. One format for files and the browser means one thing to keep loading
(golden saves cover both) and one to migrate. **One writer tab per
competition**, holding a Web Lock; other tabs are read-only and follow it
through a `BroadcastChannel`.

- **The `Storage` trait is async** (IndexedDB is), returning `impl Future`
  without `Send`; so not dyn-compatible, and the session takes the storage where
  it loads or saves rather than being generic over it. It knows records (the
  text the session hands it) and listings (key, name, progress).
- **The session changes in memory first; storage catches up.** A transition is
  known accepted only once applied, and the log cannot take an entry back. A
  save is take (`to_save`), write (no borrow of the session across the
  `await`), mark (`mark_saved`); a failed write leaves its changes for the next,
  which writes everything anyway. The session counts its changes (log entries
  and people), so a save marks only those made before it was taken, whatever
  order writes finish in. A storage stores writes in the order they are made:
  IndexedDB runs read-write transactions over the same stores in the order they
  were created.
- **The listing carries the progress** (not started, the round being played,
  won by whom), written with each save, so the list need not replay or read
  every competition. It is a record of its own, since every list and every
  write reads all listings.
- **What the log replays into is in the record** (see [The competition next to
  its log](#the-competition-next-to-its-log)). A competition an older version
  saved lacks it; the session counts that as unsaved, and the tab changing it
  saves right after opening it (not a read-only tab, which catches up
  regardless).
- **A write is one transaction** over the listings and the records. Opening at
  a higher version closes older pages' connections (`idb` does so on
  `versionchange`) rather than waiting for them; their next write fails. A
  transaction stays active only in the microtasks after a request's result, so
  it runs on wasm-bindgen-futures' executor, not the awaiting one. The crate
  `idb` binds IndexedDB (thin, few dependencies).
- **Older databases are moved over lazily.** Up to the database's version 2
  (0.2.0) a competition was stored as records of each log entry and person
  (`entries` under `[key, position]`, `people` under `[key, entrant]`) plus
  `replayed` under the key. Reading a competition without a record puts its
  file together from those; its next write stores the record and removes them.
  So no upgrade has to read and write everything inside IndexedDB's
  `versionchange` transaction, and a competition that no longer loads stays as
  it was.
- **Cost.** Measured in Chrome (wasm, desktop CPU) with the benchmark's
  competition after its last result (log and competition 3.5 MB of JSON at 1000
  entrants, 7.0 MB at 2000): a save takes ~28 ms at 1000 entrants and ~54 ms at
  2000, of which serializing is about two thirds and the write the rest; before,
  with records per entry but the competition rewritten anyway, ~18 and ~34 ms.
  A mid-range phone takes about four times as long for the serializing.
- **The lock** is held by the tab with the competition open and by each save
  under way, so a change made just before leaving is written before another tab
  takes over; the save outlives the screen. Web Locks are bound by hand, since
  web-sys has them only behind `web_sys_unstable_apis`.
- **A tab takes over only once it has caught up.** A save rewrites the whole
  record, so a tab behind it (one of an older version that cannot read what a
  newer one saved, or after a failed read) would overwrite results. It gives
  the lock back, for a tab that can read the competition, and stays read-only
  until reloaded. Rejected: refusing a write whose log is shorter than the
  stored one as well; every save would have to read the stored record, for a
  case the lock already rules out.
- **Catching up appends rather than reloads**: a session with N entries reads
  the record, reads its log entries without replaying them, and applies those
  from N on, replaying only for undo or replace entries, as the writer did. It
  refuses a session with unsaved changes (the log would fork). The same will
  serve syncing with a server.
- **Persistent storage is asked for when a competition is opened** (some
  browsers ask the operator, so not on load); a refusal shows a warning, see
  [Offline and installing](#offline-and-installing).
- **Files are the CLI's**: `{"format", "log", "people", "competition"}` plus `"name"`, so
  competitions move between CLI and GUI. `"format"` (`file::Format`, first, a
  missing one is 1) is raised with every change of what is saved; a newer one
  is refused as such rather than as a broken log, and older ones are converted
  when read (see [Golden saves](#golden-saves)), a record in IndexedDB as well.
  Importing makes a new competition under a new key, numbered (`Cup (2)`) if
  the name exists (a number, not a translated word in stored data). Exporting
  from the list writes the stored record as it is, with the name, so a log that
  no longer replays can still be exported. Files are not compressed: gzip would
  make them about 3.5× smaller, but compressing takes longer than serializing
  (in Chrome `CompressionStream` at its default level ~170 ms for 7 MB,
  blocking the page; `flate2` at level 1 ~50 ms). It can be added later without
  breaking older files, which a reader tells apart by gzip's first bytes
  (`1f 8b`).
- **The competition open is in the URL** after `#`, and a fragment naming none
  shows the list saying so. Renaming changes only the
  listing (the name is not in the log); deleting removes everything in one
  transaction, under the lock, so it is refused while a tab holds it open.
- **Look-alike entrant names are refused** (case and NFKC,
  `Session::entrant_like`), and pointed out while typed: two entrants a list
  tells apart only by case are a typo far more often than two people.
- Without the APIs (plain HTTP away from `localhost`) every tab writes and
  persistence is not asked for.

Rejected: a synchronous trait with the GUI writing IndexedDB itself (record
format untested outside a browser); the session owning its storage (borrowed
across every write); a record per log entry and person (a second format next to
the file's, saving little, since the competition is rewritten with every save
anyway); postcard instead of JSON (a save 3–4× faster, ~16 ms at 2000 entrants,
and 2.7× smaller, but not self-describing: a field added with a default, one
left out or variants reordered no longer read, so every change of a saved type
would need a frozen copy of the old one, and a forgotten one may read as wrong
values rather than fail); saving in a Web Worker (the session lives on the
page's thread, so the data would have to be serialized to get there); several
writer tabs (forks the log: that is the sync problem).

### Configuring a phase

**Suggestions belong to the tournament layer.** `PhaseFormat::suggestions` gets
the match format and returns `PhaseSuggestions`: separate lists of ranking
criteria, metrics and criteria comparing groups (`across`), with any suggested
settings.
`PhasePlugins::default_value` offers those answers for the root ranking, metrics
and `across` fields, the last only where the draft answers several groups (a
comparison of one group would only add a hidden metric); `with_suggestions` fills unanswered sections while
preserving explicit choices and filling schema defaults. The form and the phase
questionnaire use these operations. Third-party formats implement the same trait;
consumers need no table of formats.

**A score breaks the ties of the points.** A format asks the match format which
tallies it provides (`provides_fact::<MatchTally<..>>`), not which plugin it is,
so one of a third party counts as the engine's do. Round robin, random rounds
and Monster DYP suggest, right after the points, the games difference where
games are tallied, then the points difference and the points scored where those
are (`ByScore`), then their own tie breaks, which still tell apart results
reported without a score. Across groups the same follow the points per match and
the points: they decide between entrants of as many points from as many matches,
so the total is fair and needs no metric per match. In random rounds the score
comes before Buchholz, behind which it would hardly ever decide. The Dutch
system keeps Buchholz first, as Swiss systems do, and a knockout ranks by the
round reached. The points for a win stay: a score does not tell the sport.
The calculators are suggested too, in the order they run in, rather than left to
be implied, so that a phase added compares equal to what is suggested and
follows. Rejected: a method of the match format naming criteria, which
`PhasePlugins` would have to merge into those of the format (where, and for
which formats?).

`plugin-factory` offers only schema defaults. It does not collect sibling
recommendations, select their destination by axis, or filter them for compatibility.
Suggestions are ordinary answers: a suggested combination that is incompatible
remains visible and must pass the same validation as an operator's choices.
Implied fieldless dependencies remain a separate generic operation.

**The form is data of the app crate**: `PhaseForm` holds the `Draft` and hands
out a `FormView` (fields by `Path`, inputs by kind, options, implied plugins,
issues), taking changes by path. The GUI only lays it out and knows no plugin.
It serves adding a phase and editing it at any point (`reconfigure_phase`).

`Draft::fields` enumerates the schema and answers together: each field has its
schema, current answer, and chosen plugins, and each plugin has its fields.
Readers descend through these nodes instead of resolving each field from the
root. The draft's compatibility tree and the app's form use this enumeration.
It includes unanswered fields and adds neither defaults nor implied plugins.
The form enumerates a copy with implied plugins to distinguish them from choices.

The enumeration is an owned snapshot, rebuilt after edits. Nodes carry paths for
checked edits and diagnostics. Paths are addresses in the current structure, not stable ids
across replacing a plugin or moving a list item. Live mutable handles would need
invalidation and synchronization with those structural changes; snapshots keep
one owner of the answers. The CLI already descends through the schema as it asks
questions, discovering children after choosing their plugin; it keeps that walk
rather than snapshotting fields before they have been chosen.

- **Expected values, followed while held**. Every field of a phase has an
  expected value: what it offers for the phase as configured (the format's
  suggestions for ranking, metrics and `across`, else its default), unless
  the phase of the template it was added as **overrides** it. An override is
  an answer of the template's phase that differs from what the field offers
  with the template's own format and match format; an answer the same as
  that is none, and follows the defaults (a knockout of a template keeping
  its groups apart keeps them apart as a double elimination, and seeds in
  order as random rounds, which read no seeding). An override is expected
  while it fits the phase as configured and matters there (no more issues
  than what the field offers, the field not irrelevant), else what the field
  offers. A field holding its expected value follows it when a change moves
  it; one answered otherwise stays as it is, however it came to differ. The
  format and match format are what the others follow, and follow nothing.
  Ranking, metrics and `across` follow as one section, while all three are
  what is suggested (`PhaseForm::apply_suggestions` makes them so); a number
  typed into them and refused stops them following. Nothing is stored for
  it: an existing or undone phase follows as a new one does, and editing a
  field back to its expected value follows again. The form says what
  followed its last change (`FormView::followed`) below the field changed,
  and announces it: the fields its level shows by name, those it hides only
  by the levels showing them, with a button showing the lowest, so that an
  operator of the basic view need not know the settings behind it. The
  format and match format say that settings not changed follow them.
  Rejected: following per level, while every field of a level holds its
  expected value (one change of a field freezes the others of its level,
  keeping e.g. the groups kept apart in random rounds, and looking at a
  level, which leaves no trace, would not keep it either); a button keeping
  the settings from before a change (what to keep is rarely all or nothing,
  so the operator goes through them anyway); naming hidden settings in the
  basic view (it is for operators who need not know them); templates
  pinning an answer equal to the default, so that it never follows (no
  template needs it yet; it may come if following surprises). The GUI has no
  button applying suggestions: it read as the way back to following, which
  needs none now; resetting a phase to the defaults of its format and match
  format may come.
- **What differs is marked**: a field shown that differs from its expected
  value gets a dot in the accent (`FormField::mark`), whose toggletip says
  what it differs from, the template or the default, and what that has
  (a number, on or off, the label of a plugin, a name, a source; a plugin
  moved, the place it has there), on hover, focus or a tap. Not a star, which reads as mandatory. No legend below the form: it
  came and went with the first mark, moving what is below it, e.g. the
  button adding the phase, away from under a click. A
  field taking a plugin is marked for another plugin; for the one expected,
  its fields that differ are. A list is compared as a diff compares lines: by
  the longest sequence of plugins in the expected order where the order
  matters (a criterion inserted marks only itself, of two swapped one is
  "in another place"), by plugin where it does not; a plugin matched is not
  marked, its fields that differ are; one not expected is "added"; one
  expected and gone is named at the list's label. A metric only needed is
  not marked: what needs it is. The format of a phase of no template is
  never marked, as nothing expects one; that of a phase of a template, and
  its match format, are expected as the template has them even where it
  leaves them as offered, since they follow nothing. The name and sources
  are marked against those of the template's phase (a source by position;
  fewer sources mark the label), and drawn pairs where the teams of a phase
  they set differ. A hidden field is counted in
  `FormView::hidden` as before. Rejected: comparing lists by position (an
  insertion marked everything after it).
- **Fields have levels: basic, advanced, expert**. A form at a level shows the
  fields up to it, so what a lower level shows is always part of what a higher
  one shows. A plugin declares the level of each field (`#[plugin(level = ..)]`,
  advanced by default, so a plugin that ignores levels still shows to those
  who know the formats); the phase's own fields have theirs: the format basic;
  teams, groups, match format, ranking and metrics advanced; draw, seeding and
  `across` expert. A field hidden by the level hides the fields of the plugins
  answering it, and keeps its answer. The level is what the operator does now,
  not who they are: nothing remembers it. A competition opens at basic while
  it has no phase or was set up by a template, else at advanced, where its
  own phases were set up (`Session::opening_level`); "Own phases (advanced)"
  and adding a phase by hand switch to advanced, since a phase set up by hand
  needs its name and sources. The level chosen holds for every form of the
  competition while it is open. A basic operator who once needs an advanced
  setting does not become an advanced one, and an advanced one starts with
  the basic settings and goes on to the details; since nothing hidden is
  forgotten, each view says what it hides that differs. Where hidden
  fields differ from what is expected of them (the overrides of the phase
  of its template that fit, or else what the draft would answer by itself), the form, and each phase of the
  basic view, says how many and which level shows them all
  (`FormView::hidden`), so that a seeding set by someone else is no surprise;
  a field counts once, whatever its plugins hold. The basic view leaves out
  what it shows for every phase at once: the match format, and the teams of
  the phases taking the registration. Where a phase is described rather than
  edited (its summary, the settings told beside a column of its standings),
  it shows the fields of the level, the match format, its groups where the basic
  view shows them, and the hidden ones that differ
  (`PhaseForm::view_told`): what differs is what matters to a reader, and a
  summary listing every expert field at its default (the points of a loss)
  reads as noise. Rejected: a level
  per form, which an operator would set again in every dialog; the level
  chosen last kept in the browser, as the theme is (one advanced change made
  a basic operator advanced for every competition after it); hiding own
  phases at basic (the choice says it is advanced instead).
- **The basic view** (the GUI's form of all phases at level basic) reads only the phases, not the template they came from, so it
  works for any competition and survives a reload. Each phase shows its name,
  where its entrants come from (a line per source with the last place taken
  editable; none for a phase taking everyone registered), its format and the
  basic fields of its plugins, and its groups where there are several or its
  format says they are basic (`PhaseFormat::has_basic_divisions`: a round
  robin's matches grow with the square of the group size, so groups are its
  lever). Which of these show is decided when it opens
  (`PhaseForm::basic_fields`), not on every change, so a field does not go
  while it is edited (groups set to one). No ranking or metrics, and no note about what a template
  set beyond the basic fields, which is part of what the template is; the
  setup names the template ("Based on the template …").
- **Settings of the whole competition** in the basic view, each a view of the
  forms of the phases (`PhasesForm`), never saved, set on each of them, so that
  what follows a change follows
  (`PhaseForm::with_answer`): the match format (`PhasesForm::match_formats`), shown
  only where every phase has the same with the same settings, else "mixed …,
  see the advanced settings"; and drawn pairs (`PhasesForm::dyp`), `RandomPairs`
  as the teams of the phases taking the registration, offered where each of
  their drafts with it builds, the generic form of "the format takes pairs",
  so not for a Monster DYP. The forms take a format that does not fit yet, so
  pairs drawn already stay offered, to take them back. A match format that does
  not fit a phase is refused naming the phase, rather than leaving that phase at
  another one. A number of it that is not taken is kept by the first form, whose
  match format the setting shows, so that saving leads to it.
- **Visibility does not change what follows**. The levels expose different
  fields without changing what they hold or follow. Suggestion outputs are
  ranking, metrics and `across`; other basic settings remain inputs, the match
  format among them.
- **Implied plugins are shown, not chosen**: added to a copy for the view, never
  to the draft, so they go when nothing needs them.
- **Issues where they are fixed**, at the deepest field or item their path is in;
  **warnings** (a ranking of nothing) do not block. A view names nothing of a
  higher level, in its errors too: where the level hides the field of an error,
  or what its text would name, the form says at its end only that there are
  errors in the advanced (or expert) settings, with a link showing them
  (`FormView::hidden_issues`, the level that shows all of them), so that
  nothing keeps a phase from being added without a word. An error at a field
  shown is said there only if everything it names is shown, e.g. not that a
  format does not take the teams chosen. One exception is worth a text of its
  own: a Monster DYP that does not take the drawn pairs says so at the format in
  the basic view, whose checkbox takes them back (`PhaseForm::view_basic`; not
  where that checkbox does not show). In a phase fed by one of drawn pairs it
  says too that unticking is for all phases, and that the advanced settings
  split the pairs for this phase alone, without the link to them, which would
  say the same again. The basic view counts what is wrong
  with a source beyond its last place, which has no input there, and the form of all phases
  says it once, below them. Rejected: naming the hidden field and what is wrong
  with it in the lower view; saying at a field shown only what it needs, as that
  is a text of the plugin, which may name anything; forgetting what was typed
  when the level changes.
- **A set keeps one order**, by label, so a checkbox stays under the pointer,
  also when another format recommends other metrics.
- **All registered options, recommended first**. Compatibility does not hide a
  choice. Selecting an incompatible combination shows issues where they can be
  fixed; adding or saving a phase requires a valid configuration. A plugin
  repeated in an ordered list is such an issue; a set does not offer one again.
  Partial library issues postpone a missing fact while an unanswered field's
  axis could provide it, without recursively proving a feasible completion. The
  CLI checks a completed copy with implied providers
  before returning, and retries unresolved conflicts and missing dependencies.
  Its lists start with recommendations or existing answers, without sole-supplier
  preselection. The recursive completion predictor was removed rather than kept
  behind a visibility switch; the levels of the fields are separate.
- **The form of a new phase, after the start, starts at the phase undone last**, so adding it again
  adds the same phase, as long as the phases are those the undo left: once it is
  redone or added again, or other phases are added, the form starts afresh.
- **A new phase takes over the match format of the phase before**, with its
  settings (a best of five, games to 21), from the phase its sources start out
  at, where the form then has no issue and it is the latest version of its
  plugin; else it starts at the default. Changing the sources later does not
  carry it over again. Rejected: a match format of the competition that phases
  inherit or override. Inherited live, changing it would change phases already
  played, whose plugins never change; copied when a phase is added, it is this
  default with a setting more. A match format that fits only some formats (a
  best of five in the winners' bracket, a best of three in the losers') would
  make the inherited one silently differ from phase to phase; such a format
  reads the stage of the match within one phase's match format instead.
- **Numbers are typed as text** (`type=text` with `inputmode`), taken on change
  or Enter, comma or point; what is not a number of the range stays shown with
  why, the answer unchanged, until it is entered again or an edit replaces or
  removes its field. In a list it moves along with its entry; in the metrics,
  which the form adds and removes itself, it may go. A `type=number` hands
  over nothing for what the browser cannot read (`0,5`).
- **The focus stays with the operator's work** after a change moves or removes
  what had it (`focus::focus_later`); buttons that become unavailable while
  focused are `aria-disabled`.
- **Once saved, a phase is a summary**, edited before the start in the form of
  all phases, after it in a dialog starting at its config; a refusal shows in
  the dialog. A dialog holding a form of a phase
  closes as any other (its buttons, Escape, a click beside it), but asks, in
  a dialog on top of it, before discarding changes made in it
  (`PhaseForm::changed_since` the form as it opened), since Escape or a click
  may well be a slip.
- **The help explains every plugin** from the catalog (`Session::glossary`), by
  its translated label and description, so it needs no text of its own per
  plugin, each linked to its entry in the manual. It is a dialog over the
  screen shown, opened at the top or at a section (the phase and the empty
  list of entrants open their sections), so closing it leaves the operator
  where they were, with the session and what can be undone. A URL `#help` or
  `#help-<section>` opens it as well, over the list or the screen the URL named
  before, which it names again. Rejected: a screen of its own at `#help`,
  whose way back led to all competitions also when it was opened from a
  competition, and whose links from a competition opened a tab of their own to
  keep the session.
- **How long a phase takes shows before the start** (`Session::scale`), as its
  format says for the teams of each division (`PhaseFormat::length`), and
  nothing where it does not say. What depends on the results is a range (a
  grand final played again), but "up to" the most where the phase may end early
  (see *How many rounds the Dutch system plays*): the fewest is not guaranteed
  there. Only the start asks about it, before it starts
  (`Session::early_ends_at_start`), since the phases are often set up before
  most entrants are entered; it is not refused, as ending early may be fine, and
  fewer rounds can be set later. While the phase runs, its settings warn of it
  (`Session::may_end_early`) as long as a round is left to pair, going by the
  entrants not withdrawn. Every phase shown in the setup says it, those of a
  template before they are added too: a template is chosen by how long it
  takes. Its later phases take places of phases that are only forms, so the
  calculation is handed the template's forms and looks a source up there first
  (`Session::field_taken`). Each line is a live region of its own, so that only
  the lines a change alters are said. Rejected: warning in the form, where it
  says nothing while the entrants are missing.
- **Widgets from the Dioxus team's components** (`select`, `dialog`), copied
  into `src/components/` and changed there: a plugin's option shows its
  description, which a native `option` cannot.

Rejected: the GUI walking the schema (browser-only tests, repeated per
frontend); the questionnaire one question at a time (long, and a correction
walks through everything); replacing the draft by the format's defaults (loses
other changes); native selects (no descriptions where the choice is made).

Also rejected: the draft offering the suggestions itself, through a function a
field of the composite names, so that `Draft::default_value` and
`with_defaults` include them. It would spare a consumer the choice between the
draft's defaults and those of `PhasePlugins`, but only the app and the CLI
make it. It would move a tournament concept into `plugin-factory`, where a
default would then depend on the answers before it. And the match format's part
in the suggestions does not need it: the functions of `PhasePlugins` see every
answer already.

### The overview

The home of a competition, what an organiser looks at first: what is left to do.

- **Before the start a checklist** (`Session::checklist`): the entrants (done at
  two, what a start needs), how it is played (done once a phase starts with the
  competition) and the start, which says why it is refused (`start_refusal`) or
  else how long the first phase takes (`Session::scale`). Each step leads to a
  page of its own, so that a phone sets up a club night one step at a time; the
  start stays at the end of the setup of the phases too, where the last step
  ends.
- **The form of the phases is not left with changes** that are not saved: it asks
  whether to save them, discard them or keep editing, by *Cancel*, a link or
  going back alike, so nothing unsaved is kept for a place not shown, where it
  would be forgotten. Then the page goes on to where the operator was going.
  Saving is not offered while the phases do not fit, and the question says so. A
  template or own phases just chosen count as a change. Choosing another template
  or own phases above the form drops it as well, by a single arrow key, so with
  changes made since the form opened it asks whether to discard them, as the
  dialog of a phase does; saving is no answer there, since the other choice would
  replace the phases saved. Without changes it asks nothing, so that templates can
  be compared freely. The page notices a link or
  a step back only once the URL changed (`hashchange`, the one place where the
  page follows it), so it goes back first and repeats the move once answered:
  the entries of the history are numbered in their state (`leaving.rs`), which
  says how many steps that is and leaves the history as it was. Closing or
  reloading the tab gets the browser's own question (`beforeunload`, listened to
  only while there are changes). Rejected: keeping the form while other places are
  looked at (what is not saved would be out of sight while the start, undo and
  redo wait for it); the Navigation API (not every browser lets a page cancel going back with it);
  putting the form's URL back as a new entry (the place left to would then lie
  before the form in the history, and going back lead there).
- **While running, *Needs you now* beside the phases**: what the phases need
  (`Session::due`, the floor's `Due`: rounds to pair, phases that can start,
  each with the tie at its cut the lot would decide), and how many matches are
  ready, leading to the floor; first in the page's order (on a phone on top),
  right of the phases where there is room. The phases are the list of the
  phases (the phone's tab of the phases shows the same), each with its state,
  its current round (`Session::current_round`: the earliest with a match
  without a result) of how many (*How many rounds a running phase plays*),
  its matches played of all its matches, also as a bar (hidden from screen
  readers, which hear the numbers), and of groups how far each group is. All its
  matches include those not scheduled yet (`PhaseFormat::matches_to_come`: what
  is left in a bracket, or in the rounds of a Swiss system for those present),
  so that a result or a round paired never takes the bar back. Where a match
  depends on a result (a grand final played again), it counts until it is clear
  it is not played. A group is done once it is finished, not once its matches
  are played: a round may be left to pair. Rejected: the most matches the format
  says before the start (`PhaseFormat::length`), a total too large after
  withdrawals and absences until the phase is finished; and the progress of the
  current round, whose bar would start again with every round.
- **Finished, the podium** (`Session::podium`: the places with a medal of the
  final ranking) in place of what needs the operator, below who won.

### Running a competition

- **The floor is the competition's, a phase's rounds its record.** *Matches*
  (`Session::floor`, of a `Scope`: the competition, a phase or a division) lists
  the open matches of every started phase: what the phases need first (`Due`:
  a round to pair, a phase that can start), the matches **playing**, then those
  **upcoming**, one list in the order of play (*What to play next* below), whose
  heading says how many are ready. Last among them, by number, come the matches
  of a bracket not scheduled yet (`Floor::to_come`, `Session::matches_to_come`),
  each side by name or by the match it comes from, without anything to start or
  report: what is left to play is seen from the start, and the number of a match
  typed too early is refused with the same matches it waits for. A pairing
  decided without a match, or never reached, is none; a reset of the grand final
  is listed as "if needed" until that is clear, as in the bracket. They count in
  the heading, but neither as ready nor among the matches a player has left.
  Rounds are a division's (a group of five plays five rounds, one of four three),
  so the floor has none: each line names its phase (where several run), its group
  and its round. Finished matches are in the phase's rounds only. A phase's *Rounds* keep
  every match, round by round, with pairing and unpairing a round. They open at the current round and keep it as results
  come in, so that the last result of a round stays where it was reported, to
  be reopened at once, rather than the next round taking its place; a result
  typed in shows the round of its match. Where the phase has several
  divisions, a card per division (`Session::division_rounds`) instead of one
  list with one stepper, since rounds of different divisions mean nothing side
  by side: each card lists its rounds up to the current one, and any later one
  with a result, in full, the others folded to a line of their pairings (a
  `details`, which opens to their matches: a round robin schedules them all at
  the start, and a match ahead of its turn is still reported there), its menu
  concerning its current round; the matches a typed result fits stay one list.
- **Who plays is a phase's *Players*, reached from the entrants.** Absences
  count in a phase's rounds, so they are listed, marked, changed and taken back
  in its *Players* (`Session::players`: every team in its seeding order, by
  division, with what it is in the round to come, `first_open_round`, a
  `PlayerStatus`, until the phase is finished; who joined late, with the rounds
  missed, `DivisionData::missed`). The dialog marking one absent proposes the
  round to come, or for whoever just won by the absence of the opponent the
  round of that match, since both may have been missing (`Session::absent_from`;
  outside a knockout only once the phase is finished, which leaves the dialog to
  them alone). The entrants after the start reach the same
  dialog by a name (`Session::playing_in`: the phases marking the entrant absent;
  the phase chosen where several), tag who is absent (`Session::absences_of`)
  with a link to those players, and add a late entrant
  (`Session::late_entries`: the phases taking one, chosen where several do), a
  person joining the competition rather than a phase's business. Names and
  ratings stay the entrants'; *Players* only show them.
- **What to play next is one list, a suggestion never logged**
  (`session/upcoming.rs`), the same for every competition, so that no group
  holds up the end and the operator also sees an important match that cannot
  start yet, to prepare it and to call its players. Its terms are per player
  rather than per team, since partners change in a Monster DYP, and within a
  division:
  - An *open match* has no result and is not started.
  - The *next round* of a player is, of those they have an open match in, the one
    with the fewest open matches in the division, of several the lowest: a round
    begun, be it the last, is finished before another. Their *next match* is the
    first scheduled open one in it, so only one; a catch-up comes after the match
    of its round.
  - The *matches left* of a player are their open ones and one for each round
    their division has not scheduled yet (`Division::last_round` less the
    highest round scheduled, 0 where the last is not known). A Swiss system or a
    knockout schedules only what comes next, so beside a round robin its matches
    would always come last, although its next round waits for them. A knockout's
    loser plays fewer, so a line says "up to" then.
  - A match is *blocked* if one of its players plays now, *out of turn* for each
    player whose next match is another one, and *ready* if it is neither.

  Matches come by (1) urgency, the most matches left of a player whose next match
  it is, 0 if it is nobody's: a player plays one at a time, so that a division
  cannot finish before its busiest player has played them all; (2) not blocked
  before blocked; (3) the fewest players it is out of turn for; (4) the lowest
  round; (5) the longest rest, counted by the results reported in effect since a
  player of it last played (the log's order, so that saves without times rank
  too); (6) the most matches left of any player of it; (7) the lowest number.
  Urgency comes before being blocked on purpose: a blocked match may be at the
  very top. A ready line says the matches left only where another ready match has
  fewer. The rule is the app's, free to change; later perhaps an axis, if hosts
  want others; where a round is played at once (*Places*) they come by round,
  then by board. Rejected: a view of the round at once with its number in the
  heading (groups are in different rounds, and what comes next is the same
  question everywhere); the matches not ready folded apart (the one to prepare
  is among them); a minimum rest between matches.
- **Results by keyboard, two ways.** A typed result (`Session::report_entered`):
  the match number and `1`/`X`/`2` (football pools' notation, no language
  needed; `3 1`, `3-1`, `3x`), or part of the winner's name, with the number
  and `X` where needed (`ali`, `ali 5 X`), as an entrant at the desk says who
  won. Names are found ignoring case and accents (`view::NameSearch`). It
  reports only what fits one side of one open match and **never guesses** among
  several, not even the one playable now: a wrong match reported is worse than a
  number typed. A trailing number or `X` is part of the name while a name
  contains it (`Malcolm X`, `Team 7`). Scores follow the number, side A's first
  (`3 21-17 19-21 21-15`), or the name, the named side's first (`ali 21-17`),
  as an entrant says them; the match's own or else one per part, as the CLI
  takes them. A result typed must be the one they say, if any: overriding the
  scores, rare, belongs in the result dialog. While typing, the list shows the matches
  it fits and the field says what Enter does (`Session::read_entered`). The
  field is always shown where there is room, `/` focusing it from anywhere but
  a field or a dialog (as in GitHub or YouTube); on a phone, where few results
  are typed, it folds behind *Type in results*, which the browser remembers. Result
  buttons move the focus to the next match without a result, so it never falls
  back to the page's start.
- **A round to pair is a button below the round** (*Pair round N*, per
  division, naming who is absent from it), where a format pairs when asked
  (see [Pairing when asked](#pairing-when-asked)), above the matches of the
  floor too; unpairing the latest round while none of its matches has a
  result is in the round's menu (*Unpair round N*); the absences are open before
  it, round 1 included, and the list of competitions says the round is to pair
  (`Progress::Playing` with no match open, which older versions read too).
- **What else concerns a round is in its menu**, in the heading of a phase's
  *Rounds* (not after the stepper, so that the next stop after *Next round* is
  the round's first match): unpairing it and changing its matches by hand
  (`Session::rounds_to_change`: a division's round with a match without a
  result, where the format takes changes of its matches). Changing them is a
  dialog swapping two teams at a time (`RoundPairing::swap`, then
  `Session::change_round` once), so that every step keeps one match or bye per
  team and the operator sees the round as it would be before it is changed;
  picking a match and its sides anew would let them leave a team out.
- **What an action did is announced** in a live region, kept as data and said
  when shown, so it follows a language change. A result says what it did beyond
  itself (`Reported`): in a bracket, where each side goes (`Session::moves`,
  following the seats of the bracket through pairings against byes: the next
  pairing reached, its stage named, a drop into the loser bracket, out, or the
  place a match deciding one leaves it in: the stage says which, and it is said
  only where the standings give the team that place alone, since a knockout may
  be ranked by anything; of the phase or group where there are several); once a
  round has every result, that it is finished, and to pair the next where the
  format pairs when asked (not in a bracket, whose rounds are its stages); a
  group finished among several; the phase's winners once it is finished, unless
  the competition's winners are said.
- **The start opens the draw** (`Session::opening_view`): a started phase shows
  who meets whom in its bracket, else its cross table where its format pairs
  every round at once, else its rounds; the start of the competition shows it
  where it started one phase (`Session::opening_after_start`), the overview
  where it started several; starting a later phase shows its own. The focus
  goes to the content, so that a screen reader reads on from there.
- **Undoing the start asks first** (`Session::next_undo`): it leaves play for the
  setup, unexpected when stepping back through results.
- **Finding an entrant is the browser's find in page**: with 10–20 matches a
  list, it answers "whom does Carol play" as well as a filter, which would have
  overlapped the typed entry. So every name shown is text on the page, and what
  is not shown is `hidden`. *Planned:* with running matches, entry belongs to
  their list, where a name fits one match. Starting a match is then an action of
  its own, perhaps following a suggestion of what to start next that the keyboard
  can confirm; any order of rounds stays allowed.
- **A finished competition says who won** (`Session::competition_winners`, all tied
  for first by name); the list says it too through `Progress::Won` (older
  listings keep `Progress::Finished` until their next save).

Rejected: single-key shortcuts (clash with screen readers, differ by language,
a hidden mode); merging search and result entry (an Enter out of habit would
report, and a read-only tab can search but not report); `Finished` gaining the
winners (old listings would not read). Opening the floor at the start
(the draw is what an operator announces first, and a bracket's or cross
table's draw does not show on the floor); opening the standings where nothing
else shows the draw (all zero, e.g. of a Monster DYP's random rounds).

### The bracket

- **What the GUI cannot know is in the engine.** Matches exist only once both
  sides are known, so the pairings to come are in the knockout formats' state,
  their `Bracket`, handed out read-only by `PhaseFormat::bracket` (so a
  third-party knockout shows its bracket too): pairings with round,
  annotations (so stage), match once scheduled, and each side's source
  (`BracketSide`).
- **The app knows the engine's stages, not its formats**: `Session::bracket`
  splits pairings into sections (`BracketPart`) by the stage annotations of the
  two knockouts (`KnockoutRound`, `DoubleEliminationRound`; any other is one
  knockout section), and columns by stage (third place `below` the final), and works out the lines
  and how an undecided side is named (by the number of its match).
- **What can only be a bye is worked out from the tree**: a side waiting on a
  pairing against a bye names who plays the bye, and one waiting on a pairing
  not played since a double forfeit names who goes on from it, so a side to
  come always names a match that is played. A reset says "if needed", then "not
  needed" (`Unplayed::NotNeeded`), also once a double forfeit in the winners
  final made the grand final the last match.
- **Drawn as columns of equal slots**: each column a grid of `1fr` rows, so a
  pairing is level with the middle of the two it follows from at any size,
  without measuring; lines are pseudo-element borders; long names wrap within
  the narrowest column (`7rem`); all sections scroll sideways together. Read in
  order it is the list of matches by stage, so no text alternative is needed.
- **A bye is a pairing of its own**: every column has every pairing of the
  whole tree, as if the field were a power of two, a pairing against a bye
  ("Alice – bye") or of two byes (in a loser bracket) too, drawn as finished,
  with no number, its line leading on as any other; the next column names who
  moved on. That is how brackets are printed, so operators read it at a
  glance. Rejected: folding a column with pairings decided by a bye into the
  rows of the next one and tagging the side moving on as "bye" (twenty
  entrants in eight rows rather than sixteen): smaller, but unusual and
  unintuitive to read.
- **A bracket higher than the screen scrolls with the page**; its box scrolls
  only sideways. A box of its own, as high as the screen, kept the stages
  sticky on top, but trapped the wheel in a scrolling page (testers). The
  stages cannot be sticky against the page, since the box scrolling sideways
  is their scroll container. Its edges fade out where more is out of sight,
  over the pairings, measured on scroll and resize, since a shadow behind them
  is covered.
- **Printed split over sheets** (`tournament-app`'s `bracket_sheets`): a sheet
  takes a power of two of the pairings of its first round, as many as fit its
  height, and the rounds after it that fit its width, up to the one before two
  sheets meet, so that no line crosses sheets; the rounds left go on on new
  sheets the same way. Each part of a double elimination is split on its own,
  its parts sharing a sheet where they fit. Groups are all on one sheet if they
  fit it, else each starts its own, so that players find theirs. Scaled down, to
  75 % at most, only where that takes fewer sheets; long names, which make rows
  higher and columns wider, leave less on a sheet instead.
  - The GUI measures a copy of the bracket as `beforeprint` fires and lays the
    sheets out of copies of its columns, removed on `afterprint`: Dioxus would
    render a change only after the browser took the page.
  - The paper is chosen after `beforeprint`, so the sheets are planned for A4
    upright and for A4 sideways, and the print style shows those of its
    orientation, scaled down where the paper is smaller (Letter, A5). On larger
    paper they are the same; the scale of the print dialog enlarges them.
  - Rejected: scaling the whole bracket to one sheet (64 entrants on A4 at a
    third of their size); letting the browser break it, which cuts pairings in
    two; groups sharing sheets wherever they fit, which saves paper but may put
    the parts of one on two sheets.
- **Shown in place of the columns** by the view switch, the rest kept `hidden`
  so state survives; the URL names the view (`#<key>/bracket`), so that a
  reload and the history keep it, and a competition opened shows its matches
  rather than what was chosen in another.
- **A result is a click on the winner's name** (a button "Alice wins", styled as
  a link, since touch has no hover; a finger's height where the pointer is
  coarse); the focus moves on as in the list. The pairing to be played now is
  outlined in the accent. A finished match is reopened by a small button
  below its number, which takes no room of its own, so the bracket keeps its
  size; typed results stay in the list. One decided by an absence has no such
  button, but "Absent" at the right edge of the line of each side absent, where
  it says who and takes no line of its own; it is edited in the list. A reopen a later result depends on is
  refused naming that match; knowing beforehand would need a trial replay per
  result on every render.
- **A match for third place against nobody is drawn against a bye** (three
  entrants): the loser of the one semifinal is third without it, as the tree
  shows.
- **A round playing several stages is named by each** in the list of rounds
  ("Winners semifinals, Losers round 1"), as the bracket names them, without
  its number: the round of the phase matches neither bracket's own count. The
  winner bracket names its rounds as a single elimination does.

Rejected: a trait method for views (moves the table of kinds, self-reported);
the format drawing itself (the engine knows no display); rebuilding the tree
from matches (no future pairings); SVG (CSS lines keep pairings as HTML text);
the bracket below the columns (far down, unnoticed); result buttons in every
pairing (every slot grows); the bracket in half the width.

### The cross table

- **A phase whose teams stay the same shows a cross table** in the bracket's
  place: a row and column per team, each cell the matches between them from the
  row's side, each at the highest level of its result (`CrossMatch::score`: its
  own score, else the parts won, so `3–2` for a best of five rather than its
  games), or else the points of the result (`CrossMatch::points`, e.g. `3`,
  `1`, `0`), or else, in a phase counting no points, `1`, `½`, `0`; said as
  won/drawn/lost, followed by the score or the points it shows (`won, 3–2`,
  `won, 3 points`), as an overridden result need not follow from the score. A
  click on a match with more than who won opens its details, as in the list.
  `Session::cross_table` offers it where every match is between two single
  rankings and the format plays no bracket (round robin, random rounds; not
  Monster DYP or knockouts), so no table of formats beyond the bracket's.
- **Rows by rank**, as published cross tables are; columns headed by row
  numbers (names would make 20 columns too wide), names said to screen readers
  and kept in sight while scrolling.
- **Read-only**, an open match's cell empty: with rows by rank, reporting in the
  table would move the cell under the operator's hand, and narrow cells fit
  many teams.
- **The points last** (`CrossRow::total`), the `Points` metric the standings
  show, so the two views never disagree; before them the points of byes
  (`CrossRow::byes`), where a bye scored any, so the row adds up. A phase
  counting no points has neither column. The points of a result come from the
  phase's `PointsCalculator` (`plugin_factory::downcast_ref`): what a result
  is worth is its configuration, which no metric records per match. Wins and
  losses are tinted (`--win-subtle`, `--error-subtle`), a win also bold, so
  that it reads without colours where a score does not say who won.
- **Printed scaled down to the paper's width** where it is wider, as every table
  that scrolls sideways on the screen: the GUI notes the width each needs as
  `beforeprint` fires, and the print style scales it by the paper's, chosen only
  after that. Rejected: splitting the columns over sheets as a bracket is, which
  prints larger but tears every row and repeats the names on each sheet; a
  smallest scale, below which columns would be lost again.

Rejected: rows in entry or draw order (stable, but an order seen nowhere else);
open matches shown by number (wider columns, the list tells it anyway); a total
of `1`, `½`, `0` whatever the points of the phase (it disagreed with the
standings, e.g. 4 against 14 points with 3 for a win and 2 for a bye); the
points of byes only in the total (the row would not add up).

### Layout

For laptops and tablets, and small events on a phone alone; typically 20–40
entrants, but any number and format, and screens up to a wide desktop's, where
an organizer of a large event wants to see as much of it as fits. **Density
follows the room, not the size of the event**: what is shown is the same at
every size, laid out more densely where a list or column has room (container
queries), so that no mode needs choosing and a small event on a big screen gets
the same overview as a large one.

- **Places of their own**: a competition has the same places before and after
  its start, each with its fragment (`#<key>` the overview, `/matches` with the
  phase and group shown alone, `/entrants`, `/phases`, `/ranking`,
  `/<phase number>/<view>/<group letter>`), so that a reload, the browser's back
  button and links keep them: the overview (before the start a checklist of
  the entrants, how they play and the start, each step a page of its own, so
  that a club night is set up step by step on a phone too; after it *Needs you
  now* beside the phases with how far each is, see *The overview*), how they
  play before the start (`/phases`, the setup of the phases, whose start is
  there as well, at the end of the last step), once started the matches to
  play (the floor, its filter a choice of a phase or one of its groups,
  shown where there is more than one), the entrants, each phase, and the
  ranking once started. Before the start the address of a phase shows
  the setup, which has all of them. A phase not started shows how it is played; a started one its
  views as tabs (*Standings*, *Bracket* or *Cross table*, *Rounds*,
  *Settings*), all of them on the page and hidden while not shown, so that what
  a view was left at (the round chosen, a result typed) stays while another is
  looked at. A phase reopens in the view seen last in the tab. Groups are never
  a place: chips below the tabs show one group or all, in every view, kept in
  the URL while switching views. A quick swipe sideways across the views
  clicks the chip after or before (`places::use_division_swipe`, a listener of
  the page): not one starting in what scrolls sideways itself (a table, the
  bracket), which takes the stroke.
- **Where there is room (64rem) a sidebar** of the places: back to the list,
  the competition's name and state, the overview, the matches with how many
  are ready, the entrants with their count, before the start how it is played, after it
  each phase with its state (by icon and colour) and matches played, adding a
  phase, the ranking. **Narrower, one
  bar at the bottom**, the same on every place: the overview, the matches (a
  badge of those ready), the phases (before the start how they are set up, then
  straight to the only one, else their list) and the entrants; the arrow of the bar on top leads from a phase up to
  the list of phases, not to all competitions.
- **One sticky bar on top**: the place's title (with the competition's name
  below it where there is no sidebar), its actions (undo, redo, export; icons
  only on narrow screens), and a phase's tabs below it, so undo is always at
  hand; `scroll-padding-top` keeps keyboard targets clear. The help, the
  manual, the source code, the language and the theme are icons at the right
  of the bar, a competition's at the bottom of its sidebar; where there is no
  room for the sidebar, in a menu "…" at the right of the bar. Not in a
  footer, which a phone shows only after scrolling all the way down.
- **One width for every view, more where it is needed**: a competition may use
  the screen beside the sidebar (`--page-width`, which the bar lines up with),
  since its standings and brackets are what grows with the event, but a view
  is as wide as the view width (`--view-width`, 52rem, a width for reading)
  unless what it shows needs more, so that the page keeps still as the
  operator goes from one view to another rather than each filling the screen
  (the list of competitions and the help, without a sidebar, keep 48rem). A
  list, a form, the matches (the floor, a phase's rounds) and the overview
  (the phases with what needs the operator beside them) never need more. A
  table (standings, ranking, cross table, who plays) and a bracket are as wide
  as they need, their card with them, so that a row reads across at a glance
  rather than spread over the screen. Groups side by side fill columns of the
  same width, so that they line up, at most 40rem each (`--group-width`):
  their standings where there is room for several (24rem each), so that eight
  groups are seen at once, the metrics of a narrow column scrolling, as many
  columns as groups while they fit; their rounds as many columns as fit, each
  as wide as a match's line needs (36rem). Names in the standings keep their line where the
  table has room (30rem of a group's column; else a screen of 40rem), wrapping
  only where the metrics would otherwise be out of sight.
- **The entrants grow with the page** (no inner scroll box), the field below
  them keeping the focus; a line each (number, name, seed, rating, renaming and
  removing as icons, in columns that line up), the controls below the name only
  where the list is narrower than 22rem, so that 40 entrants are not 80 lines.
- **What can be clicked looks like a button**: bordered, 44px where the pointer
  is coarse; one primary action per card.
- **A form shows its fields, little else**: what a field is, the numbers it
  takes and what follows it are behind the ⓘ by its label; what the plugin
  chosen does behind an ⓘ in its choice, shown while the pointer is on it or
  the keyboard's focus, and in the list opened, at the option chosen until
  another is under the pointer or the focus, which is how a touch screen sees
  it. A number not taken says why at once, which is enough.
- **A match to play is a line where the list has room** (34rem, a laptop's
  column beside the standings, and 7rem for each name, about a long word, beside
  the buttons, whose words are longer in one language than in another: the
  browser lays them out unseen beside the list, so that a container query can ask
  for the room they leave, without a width per language or measuring by script,
  which would show a list laid out wrongly first): where it belongs (its number, below it in small
  its phase, group and round or stage and why it comes there, so that they take
  no row of their own), side A beside the button of its win, the draw, B's
  button beside side B, then any other result as `…` (named in full), so that a
  round of 20 matches fits about a screen rather than three. The open lines
  share a template of their own, not the columns of the finished ones, whose
  results and icons at the end would leave the names too little room; a name
  breaks only between words there. **Where the list is narrower, the sides are
  stacked** below the number ("Match 3", with the letter of its group, then its
  group and round on the same row), each beside its button, the draw and any
  other result beside both, on a phone the draw in a row below. **Values are
  entered beside the names too**: a score on the line of the names from 42rem,
  each value where the button of a win would be, else beside the stacked names;
  the games of a best of as a scoreboard, the names stacked at every width, a
  column per game with its number above, each value in the row of its side, with
  *Report* and *Details* on the right where there is room, else below, and what
  the values say below or beside them. The room of every game there may be is
  kept, so that nothing moves or grows as another appears. More than seven
  games, on a phone more than three, wrap below the names: chosen by the games
  there may be, not those shown, so that the layout never changes while typing.
  Where the pointer is fine the buttons and fields are 36px high, as small
  buttons are. Each part names a grid area and only the areas move
  (`matches.css`), so that a layout is one template. On paper, without buttons
  and fields, every match is a line. One match per line, since a list is read to
  find who plays whom. With a result it shrinks to one row in place (number,
  sides with a dash between, result, then editing and reopening as quiet icons,
  the pencil and the bracket's arrow back), so a round is mostly what is left to
  play. Finished matches share the columns of the list (subgrid), so their
  pairings line up whatever their scores, as in a table, the dash in the
  column of the draws to play; where the list is narrower than 40rem, the
  scores of the games of a best of give way to the games won (`3–1`), still
  read out.
- **Names are never cut or shrunk**, they wrap: a cut name may no longer tell
  two entrants apart, and reporting for the wrong one is the worst mistake
  possible. So result buttons say only "Wins", named "Alice wins" by
  `aria-label`.
- **Rounds are stepped through** (a select between previous/next), since a round
  robin of 40 has 39 rounds; a division's card among several lists them, since a
  group is small.
- **A match upcoming that is not ready recedes**, and says why in words, not by
  colour alone: one out of turn is a little muted, names the matches it comes
  after and has a quieter *Start*; a blocked one is greyed, says who plays in
  which match and has none. Neither has the quick buttons of a result, which is
  rare there and entered behind the ellipsis or typed. The first 50 are shown,
  more when asked, since a round robin of 100 has nearly 5,000.
- **Standings** scroll sideways with the names sticky, and a long table scrolls
  within a box as high as the screen below the tabs, its header row sticky (a
  header cannot stick to the page from within a box scrolling sideways, so a
  long table scrolls on its own, as a spreadsheet does); they abbreviate long headers
  as chess does (`SB`, `Bh`, the `.column` translation) with the whole name and
  the calculator's settings in the header's toggletip, and count matches
  played.
- **Matches are a list, not a table**: tables laid out as cards lose their
  semantics in some browsers.
- **Colours are tokens** named by role in `style/tokens.css`, each
  `light-dark(light, dark)`, following `color-scheme`: the system's or the one
  chosen (`theme.rs`, `<html data-theme>`, applied by an inline script before
  the first paint); print is always light. No rule names a colour. Neutral
  greys and one navy accent.
  Every pair meets WCAG AA (text 4.5:1, control borders and focus ring 3:1);
  what is chosen is tinted and bold, not colour alone. Motion is short (150 ms:
  a result settling into its line, `Ctx::since_report` telling the match just
  reported, the toast, a menu opening by `@starting-style`) and ends at once
  under `prefers-reduced-motion`, except the toast, which then shows and goes
  without fading. Nothing that may hold a dialog moves by `transform`, not even
  for a moment: it would become the frame of the dialog's fixed position, which
  would then sit on it rather than in the middle of the window.
- **The toast takes a tap, which dismisses it.** It lies over the page for four
  seconds, where a button reporting a result may be below it: a tap aimed at it
  must not report one. The price is that a tap meant for what it covers has to
  be repeated. It is hidden from screen readers, which the live region tells
  the same, and goes by itself, so the keyboard needs no way to dismiss it.
  Rejected: letting taps through (reported the match below); an *Undo* in it
  (the bar has one, and a control that goes after four seconds is hard to
  reach); a strip of its own (takes room from the page all the time).
- **Tokens come in two tiers**: the brand (`--brand-*`: the accent and its
  shades, the font, the roundness), which a host's theme would set in a
  stylesheet of its own, and the semantic tokens the rules use, named by role
  and derived from the brand or neutral. Sizes of text are a scale
  (`--text-xs` to `--text-2xl`); cards lift off the page by a soft shadow in
  the light and by a hairline in the dark, which shows no shadow; joined
  buttons are a pill, unlike a single button; a phase's state is coloured too
  (running green, waiting amber, done in the accent), its icon telling it
  without colour. The stylesheets are not in cascade layers yet: the components' styles
  (`src/components`, CSS modules) are unlayered and would then win over every
  rule of the page that changes them; layers wait for themes.

Rejected: one screen of a competition with the links to its phases on a line
under the bar and the matches beside the standings (a large event's phases and
views no longer fit one screen); views of the competition first (*Matches*,
*Standings*, each split by phase: standings mean nothing across phases); a
drawer beside the phone's bottom bar, and a switcher of phases behind a phase's
title (hidden); a phase's views as separate pages mounted anew (what a view was
left at would be lost on every look at another); the floor by round, as a
phase's rounds were (rounds of different groups mean nothing side by side, and
one round at a time holds up a group of five behind one of four). Rejected too: a match to play
on one line at every width (cramped on a phone, and beside the standings before
they had the width of the screen); the games of a best of a row each (a best of five
took nine rows), or side by side in one row below the names (a fifth game
wrapped, and which value is whose had to be worked out); several cards per line (less room for names,
numbers run across and down); a density chosen by the operator or by the size of
the event (one more setting, and the room is what decides); a draggable split
(rarely found, hard to make accessible); sticky add-phase buttons (covered the
focused field).

### Offline and installing

The page is a PWA (files in `tournament-gui/public/`, copied next to
`index.html`).

- **A service worker of its own** (`sw.js`): `dx` names assets by content, so
  once kept they come from the cache; everything else comes from the network and
  from the cache only when that fails. A changed page drops the old assets.
- **The first visit is handed over**: `pwa.js` watches what the page loads
  (`PerformanceObserver`) and hands it to the worker once active, so a page
  opened once works at a venue without network.
- **Relative URLs**, so it works under any path (`dx build --base-path`).
- **The storage warning** words both causes the page cannot tell apart (a
  browser deciding by use or space, a private window) and offers what helps:
  exporting, installing while the browser offers it (`beforeinstallprompt`,
  kept by `pwa.js` since it may come before the wasm runs; persistence is asked
  again once installed), and not showing it again. It folds to one line once
  read.
- **The release build** is `dx build --release --debug-symbols false` (dx keeps
  debug symbols otherwise) with the `wasm-release` profile (`opt-level = "s"`,
  LTO, one codegen unit), at about the speed of `release`; `"z"` is smaller but
  much slower. CI keeps the wasm within a budget (`tournament-gui/check-size.sh`,
  2.2 MB with gzip): a guard against a change making it much larger, not a
  target, since the page is installed once and cached; a page for visitors,
  who load it once, would need a budget of its own. Raised from 1.5 MB, from
  1.6 MB, from 1.7 MB, from 1.8 MB, from 1.9 MB and from 2 MB as the page grew by its
  features (the Monster DYP's draw by about 17 KB, absences and late entrants
  by about 37 KB each, FIDE's tie-breaks for rounds not played and their
  modifiers by about 28 KB, pairing rounds when asked by about 59 KB, nearly
  all of it the frozen copies of the Dutch system 1 and the Monster DYP 2 that
  saved phases replay with, a place of its own for each part of a competition
  by about 10 KB, the floor, the overview, the players and the round menu, a
  card of rounds per group, the typed entry always shown, swiping and motion by
  about 90 KB together, with no new dependency), in steps of 100 KB, keeping room for a few more
  without letting through a large new dependency. Frozen copies of released
  plugins (see [Versions of a plugin](#versions-of-a-plugin)) are a cost the
  page keeps paying until their version is dropped.

Rejected: precaching a build-time list (dx makes none); network first for
assets (waits on a bad venue connection, and content-named assets never go
stale); dismissing the warning per session only (nags in every tab).

**Hosting**: static files over HTTPS on GitHub Pages, under `/tournamo/`
(hence `--base-path`), built and deployed by CI for each release tag
(`v<major>.<minor>.<patch>` on `main`, naming the version in `Cargo.toml`,
which the help shows; not a pre-release like `v0.2.0-rc.1`) that passes it, so that what is
hosted is always a release (deploying every
push to `main` would make releases meaningless): the wasm holds the absolute paths of its asset sources, so what is
hosted must not be built on a developer's machine. Navigation is after `#`, so
no 404 fallback is needed. The command line in the browser (`tournament-web`)
is a development tool and not hosted.

### The manual

The help is the short version and works offline: what to do in each step and
when something goes wrong, where in the app, a glossary of every plugin, and
what an operator must know about their data. Everything else (how each format
behaves, every setting, absences, late entrants) is in the manual (`manual/`),
an mdBook per language, built in the release's deploy into `manual/` next to
the GUI, linked from the help's sections and glossary and from the footer, in a
tab of its own. The service worker skips `manual/`: the manual is online only,
so what the PWA installs and caches does not grow with it.

- **Behaviour of a format lives on its page** (Reference), the tasks on pages of
  their own (Running a competition), whose tables per format are assembled
  from a one-line summary at the start of a paragraph of each format's page
  (`**Late entrants:**`), so the two never disagree.
- **Generated where the code knows it**: each plugin's settings (label, level,
  default, range, description, from the catalog and `plugins.ftl`), behind an
  anchor of its id the same in every language, which the help links to. They
  are committed, so that a change of what the manual says shows in review, and
  written anew by a hook (`manual-generated`) before every commit touching what
  they come from; a test of `tournament-app` fails while they are stale, while a plugin has no page,
  a format no page named after it, or the books differ in their pages.
- **A book per language**, the same pages in each: the generated parts come
  from the translations the app has already.

Rejected: one book translated by gettext (`mdbook-i18n-helpers`: the generated
tables would need their translations twice, and a change of an English
paragraph leaves its German fuzzy rather than missing); the manual inside the
PWA (its size in every install, for what most operators read once); caching it
for offline use (a second cache to keep apart; the help covers the essentials
offline); MkDocs or Docusaurus (a Python or Node toolchain besides Rust); an
mdBook preprocessor generating them at build time (nothing generated to review,
and every build of the book compiling the app).

### Translation

**Fluent** (`fluent-bundle`) for all UI text, English and German. The machinery
is in `tournament-app` (`i18n`), tested natively and in wasm.

- A `Translator` of a `Language` holds the app's messages (`app.ftl`, what its
  errors say) and a consumer's, handed over as `Resources`, an exhaustive
  `match` over languages, so a new language does not compile until every
  consumer has its messages. `i18n::check` tests a consumer's resources.
- **Errors say a `Text`** (key and variables) through `Message`, not a string,
  so a shown error follows a language change. An error's `Display` is its
  English message (`i18n::english`, without the marks isolating variables), so
  the English is written once, in `app.ftl`.
- **One message per plugin** (`plugin-<id>`, `::` as `-`), its texts as
  attributes (`.label`, `.description`, `.field-<name>`,
  `.field-<name>-description`): kept together, no collisions; likewise one per
  metric (`metric-<id>`: `.label`, `.description`, `.column`, `.cell-<key>`).
  English is the code; a test checks German translates every engine plugin and
  metric and nothing else.
  Third-party plugins show in English until translated. The phase's own fields
  are attributes of `phase`.
- **A missing message falls back to English**, then to its key, rather than
  failing.
- **Stages and cells are `Phrase`s** (a key, its numbers, an English `Display`),
  translated as `.stage-<key>` / `.cell-<key>` with the numbers as variables,
  so a language words them its way (German `Achtelfinale` for `Round of 16`).
  Rejected: the GUI translating the engine's annotations (a table of plugins);
  cells as `String`s (untranslatable).
- **A plugin's label can be a variable** (`Arg::Plugin`), translated when said,
  so issues name plugins in the operator's language; what a plugin says inside
  an issue stays English.
- **Numbers are written as the language does** (`Translator::number`, `0,5`),
  and a comma is taken when entered.
- **An error's detail stays apart** (`Text::with_detail`: serde's position, a
  storage error), folded away below the alert, outside it so screen readers do
  not read it out, marked `lang="en"`; `Display` leaves it to `source`.
- **Messages are lowercase fragments** like Rust's errors; `Translator::sentence`
  makes a sentence for the screen. A plugin label standing alone is capitalized
  by the GUI.
- **Isolation marks are kept**: Fluent wraps variables in U+2068/U+2069, so a
  right-to-left name next to numbers or punctuation is not reordered. Tests
  compare without them; the page title has none (tabs show them as boxes).
- **The language** is the one chosen last (local storage), else the browser's
  first preferred one the GUI speaks, else English; `<html lang>` follows.

### Accessibility

**WCAG 2.1 AA.** Semantic HTML everywhere; widgets needing more (select,
dialog) are the Dioxus team's components (`dx components add`, on the
unreleased `dioxus-primitives`, a git dependency pinned in `Cargo.lock`), whose
source in the project lets each be replaced on its own later. Rejected: own
components from the start (ARIA patterns are much work to get right).

**End-to-end tests**: `e2e-harness` serves a built page, runs Chrome, fails on
logged errors and on axe-core WCAG 2.1 A/AA violations (axe-core downloaded at a
pinned version, checked by SHA-256, cached; too large to commit), and keeps what
a failed test leaves. One crate per page (`tournament-web-e2e`,
`tournament-gui-e2e`) wraps a `Page` in what an operator does there, so each
page is built by its own tool (trunk, dx) in its own hook and fails on its own.

### Performance

Fine for the first use cases (20–50 entrants). Undo, redo and loading replay
the whole log, which at 1000 entrants and 5000 results took ~1.8 s in wasm and
several seconds on a phone, missing the requirement (< 1 s with 500 entrants on
a mid-range phone), while ranks were sorted after every result. Computing them
when the standings are read (see [Metrics](#metrics-plugin-produced-ranking-data))
cut that replay natively from 644 ms to 58 ms (`full_tournament`); reading the
standings takes 0.08 ms, and serializing the competition 0.1–0.2 ms more than
before, as it sorts once. Wasm and phones are not measured again yet.
*Planned:* snapshot checkpoints; reading the competition stored next to the log
takes 13 ms at 1000 entrants and 29 ms at 2000 (Chrome, JSON), against 1.3 s
and 6.3 s to replay its log (measured while ranks were sorted after every
result). The UI shows one round of matches at a time rather than thousands of
rows.

Measured while ranks were sorted after every result, with the
`large_tournament` benchmark's competition (1000 entrants, random rounds over
10 rounds, every metric, 4 criteria), the engine in wasm, in ms:

| results reported | report one | undo / redo / load (replay) | native undo |
|---|---|---|---|
| 0 | 2.0 | 7–13 | 5 |
| 2500 | 0.4 | 760–810 | 505 |
| 4999 | 0.5 | 1680–1810 | 1120 |

Building 5000 match rows and 1000 standings rows takes 2–4 ms; saving the log as
JSON 3–8 ms. In headless Chrome, also measured then, with all rows on the page
and 2500 results, in ms until the page shows the change (4× CPU is a mid-range
phone):

| | Leptos 1× | Dioxus 1× | Leptos 4× CPU | Dioxus 4× CPU |
|---|---|---|---|---|
| load and render | 1750 | 1850 | 6660 | 7470 |
| report one result | 160–200 | 75–90 | 480–510 | 320–350 |
| undo it | 850–890 | 770–820 | 3410–3760 | 3080–3140 |
| back to 5000 rows | 630–720 | 370–390 | 2710–2780 | 1550–1560 |
