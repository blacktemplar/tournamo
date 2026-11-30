//! The match format of a game of chess as TRF records it.

use serde::{Deserialize, Serialize};
use tournament_engine::{
    DivisionData, Match, MatchResult, Part, TypeMap,
    plugin_factory::{Phrase, Plugin, PluginType},
    plugins::match_format::{Level, MatchFormat, ReasonSpec, Template},
    trf::NOT_RATED,
};

/// Who won a game, or that it was drawn, also in a game played but not rated ([`NOT_RATED`]).
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(id = "test::chess", label = "chess")]
pub struct Chess;

// not in the catalog, as GivenRounds
#[typetag::serde(name = <Chess as PluginType>::ID)]
impl MatchFormat for Chess {
    fn template(&self, _: &DivisionData, _: &Match) -> Template {
        let mut root = Level::new(Phrase::new("game", "game"));
        root.reasons.push(ReasonSpec {
            reason: NOT_RATED,
            label: Phrase::new("not-rated", "not rated"),
        });
        Template { root }
    }

    fn tally(&self, _: &DivisionData, _: &Match) -> TypeMap {
        TypeMap::new()
    }

    fn suggest(&self, _: &Level, _: &Part) -> Option<MatchResult> {
        None
    }
}
