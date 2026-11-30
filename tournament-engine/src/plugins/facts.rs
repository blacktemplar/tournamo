//! The facts about a phase that the engine defines, which its plugins and the phase's context
//! provide and require, see [`plugin_factory::compatibility`].

use std::{
    any::type_name,
    fmt::{self, Debug, Formatter},
    marker::PhantomData,
    num::NonZeroU32,
};

use plugin_factory::{Phrase, compatibility::Fact};

use crate::type_map::TypeMapValue;

/// How many entrants every ranking of the phase stands for: one for rankings of single players,
/// two for a phase played between pairs.
///
/// Provided by the phase's [`Teams`], from the [`EntrantsPerQualifier`] coming in.
///
/// [`Teams`]: crate::plugins::teams::Teams
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntrantsPerRanking(pub NonZeroU32);

impl EntrantsPerRanking {
    /// One entrant per ranking, i.e. rankings of single players.
    pub const SINGLE: Self = Self(NonZeroU32::MIN);
}

/// Says "single entrants" or "teams of 2".
impl Fact for EntrantsPerRanking {
    fn phrase(&self) -> Option<Phrase> {
        Some(entrants_phrase(self.0))
    }
}

/// How many entrants every qualifier of the field of the phase stands for: one for the
/// registration, as many as a ranking of an earlier phase stands for for its standings.
///
/// Provided by the phase's context, which the [`Competition`] declares from the sources of the
/// phase, if they all send qualifiers of one size; [`AddPhase`] refuses sources that do not.
///
/// [`Competition`]: crate::entities::Competition
/// [`AddPhase`]: crate::AddPhase
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntrantsPerQualifier(pub NonZeroU32);

/// Says "single entrants" or "teams of 2", as [`EntrantsPerRanking`] does.
impl Fact for EntrantsPerQualifier {
    fn phrase(&self) -> Option<Phrase> {
        Some(entrants_phrase(self.0))
    }
}

/// What entrants of `entrants` each are: single entrants, or teams of as many.
fn entrants_phrase(entrants: NonZeroU32) -> Phrase {
    if entrants == NonZeroU32::MIN {
        Phrase::new("single-entrants", "single entrants")
    } else {
        Phrase::new("teams-of", format!("teams of {entrants}")).with("count", entrants.get())
    }
}

/// No match of the phase ends in a draw, e.g. since every match has to produce a winner who moves
/// on.
///
/// Provided by such a [`PhaseFormat`], which then allows no draw (`allows_draws` of a
/// `dyn PhaseFormat`); a field that only matters for draws, such as the points for one, names it
/// as the fact making it irrelevant.
///
/// [`PhaseFormat`]: crate::plugins::phase_format::PhaseFormat
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoDraws;

impl Fact for NoDraws {}

/// No ranking of the phase gets a bye for a round it is [absent](crate::Absence) from, since every
/// round is paired for it before it can be marked absent, as for a format scheduling every match
/// when the phase starts or a knockout, which takes absences only from rounds with a match of the
/// ranking.
///
/// Provided by such a [`PhaseFormat`], which then takes no bye asked for
/// ([`MarkAbsent`](crate::MarkAbsent)); a field that only matters for those byes, such as the
/// points for one, names it as the fact making it irrelevant.
///
/// [`PhaseFormat`]: crate::plugins::phase_format::PhaseFormat
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoAbsenceByes;

impl Fact for NoAbsenceByes {}

// Defines a fact about a type, e.g. that a metric is calculated. Each such fact is its own named
// type rather than one generic fact over the type, since the fact is the guarantee the name states
// (every ranking holds the metric, every match carries the annotation), not the type itself.
macro_rules! type_fact {
    ($(#[$doc:meta])* $name:ident<$param:ident>, $new_doc:literal) => {
        $(#[$doc])*
        pub struct $name<$param: TypeMapValue>(PhantomData<fn() -> $param>);

        impl<$param: TypeMapValue> $name<$param> {
            #[doc = $new_doc]
            pub const fn new() -> Self {
                Self(PhantomData)
            }
        }

        impl<$param: TypeMapValue> Default for $name<$param> {
            fn default() -> Self {
                Self::new()
            }
        }

        // written out rather than derived, which would print the `PhantomData` and demand
        // `$param: Debug`
        impl<$param: TypeMapValue> Debug for $name<$param> {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "<{}>"), type_name::<$param>())
            }
        }

        impl<$param: TypeMapValue> Fact for $name<$param> {}
    };
}

type_fact!(
    /// Every ranking of the phase holds the metric `M`.
    ///
    /// Provided by the [`MetricsCalculator`] calculating `M`, and required by everything reading
    /// it, e.g. a [`RankingCriterion`] sorting by it, see [`requires_metric`].
    ///
    /// [`MetricsCalculator`]: crate::plugins::metrics_calculator::MetricsCalculator
    /// [`RankingCriterion`]: crate::plugins::ranker::RankingCriterion
    /// [`requires_metric`]: crate::plugins::ranker::requires_metric
    CalculatesMetric<M>,
    "The fact that the phase calculates `M` for every ranking."
);

type_fact!(
    /// Every match the phase plays that `A` applies to carries it as an annotation.
    ///
    /// Provided by the phase format writing the annotation, and required by everything reading it,
    /// e.g. the calculator of the [round of elimination] requires `MatchAnnotation<Eliminates>`.
    /// Which matches `A` applies to is up to the format: a double elimination annotates only the
    /// matches that can knock an entrant out with `Eliminates`.
    ///
    /// [round of elimination]: crate::plugins::metrics_calculator::round_of_elimination
    MatchAnnotation<A>,
    "The fact that the matches of the phase carry an `A` annotation."
);

type_fact!(
    /// Every finished match of the phase holds the tally `T`.
    ///
    /// Provided by the [`MatchFormat`] tallying it, and required by everything reading it, e.g. a
    /// calculator of the points scored.
    ///
    /// [`MatchFormat`]: crate::plugins::match_format::MatchFormat
    MatchTally<T>,
    "The fact that every finished match of the phase holds the tally `T`."
);
