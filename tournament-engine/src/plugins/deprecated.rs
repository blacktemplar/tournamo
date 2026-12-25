//! Earlier versions of plugins, which competitions saved with them keep playing, see
//! [`PluginType::VERSION`](plugin_factory::PluginType::VERSION). Each is a frozen copy of the
//! plugin as it was, sharing nothing with its later versions but what the engine provides every
//! plugin, and the types a saved competition holds (annotations, metrics, the bracket); it is
//! never changed, only dropped once old enough.

pub mod double_elimination_v1;
pub mod dutch_v1;
pub mod monster_dyp_v1;
pub mod monster_dyp_v2;
pub mod round_robin_v1;

pub use double_elimination_v1::DoubleEliminationV1;
pub use dutch_v1::DutchV1;
pub use monster_dyp_v1::MonsterDypV1;
pub use monster_dyp_v2::MonsterDypV2;
pub use round_robin_v1::{RoundRobinV1, random_rounds::RandomRoundsV1};
