//! Whether a log replays into the competition stored next to it: what a replay must keep is the
//! matches with their results and the ranks; what a later version only adds, e.g. an annotation of
//! a match, is no difference.

use plugin_factory::catalog::AnyAxis;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tournament_engine::{Competition, plugins::phase_format::PhaseFormat};

use crate::view::{PhaseName, Plugin};

/// The competition as it was played, which the log of a file replays otherwise, kept next to the
/// competition the log replays into, see
/// [`Session::played_otherwise`](crate::session::Session::played_otherwise).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Played {
    /// How many entries of the log it was played with: the log may have grown since.
    pub entries: usize,
    /// The competition, serialized in the layout of [`Format::CURRENT`](super::Format::CURRENT).
    pub competition: Value,
}

/// The phases of `stored`, a serialized competition in the layout of
/// [`Format::CURRENT`](super::Format::CURRENT), whose matches, results or ranks `replayed`, what
/// its log replays into, has otherwise, in the order of `stored`, then of `replayed`: a phase only
/// one of them has differs. Empty if the log replays as it was played.
///
/// # Panics
/// Panics if `replayed` does not serialize as JSON.
pub fn phases_played_otherwise(stored: &Value, replayed: &Competition) -> Vec<PhaseName> {
    let replayed = serde_json::to_value(replayed).expect("a competition serializes as JSON");
    // read and written again, so that what this version adds to a match is in both; its ranks are
    // not stored but sorted anew, so they are taken as stored
    let read = serde_json::from_value::<Competition>(stored.clone())
        .ok()
        .map(|read| serde_json::to_value(read).expect("a competition serializes as JSON"));
    let normalized = read.as_ref().unwrap_or(stored);
    let stored_phases = phases(stored);
    let normalized_phases = phases(normalized);
    let replayed_phases = phases(&replayed);
    let mut ids: Vec<&Value> = Vec::new();
    for (_, phase) in stored_phases.iter().chain(&replayed_phases) {
        if !ids.contains(&&phase["id"]) {
            ids.push(&phase["id"]);
        }
    }
    ids.into_iter()
        .filter(|id| {
            let of = |phases| phase_of(phases, id);
            match (
                of(&stored_phases),
                of(&normalized_phases),
                of(&replayed_phases),
            ) {
                (Some(stored), Some(normalized), Some(replayed)) => {
                    played_in(normalized) != played_in(replayed)
                        || ranks_in(stored) != ranks_in(replayed)
                }
                _ => true,
            }
        })
        // as the replay names it, where it has the phase
        .filter_map(|id| {
            [&replayed_phases, &stored_phases]
                .into_iter()
                .find_map(|phases| phases.iter().find(|(_, phase)| &phase["id"] == id))
                .and_then(|&(number, phase)| named(number, phase))
        })
        .collect()
}

/// The phase `id` of `phases`, if they have it.
fn phase_of<'a>(phases: &[(usize, &'a Value)], id: &Value) -> Option<&'a Value> {
    phases
        .iter()
        .find(|(_, phase)| &phase["id"] == id)
        .map(|(_, phase)| *phase)
}

/// The phases of a serialized competition, each with its number, from 1.
fn phases(competition: &Value) -> Vec<(usize, &Value)> {
    competition["phases"]
        .as_array()
        .map(|phases| phases.iter().enumerate().map(|(i, p)| (i + 1, p)).collect())
        .unwrap_or_default()
}

/// What a serialized phase played: per division its matches with their results and its byes, each
/// without the annotations its format attached.
fn played_in(phase: &Value) -> Vec<Value> {
    let without_annotations = |entity: &Value, annotations: &str| {
        let mut entity = entity.clone();
        if let Some(Value::Array(attached)) = entity.pointer_mut(annotations) {
            attached.clear();
        }
        entity
    };
    divisions(phase)
        .map(|division| {
            let data = &division["data"];
            let entities = |of: &str, annotations: &str| -> Vec<Value> {
                data[of]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|entity| without_annotations(entity, annotations))
                    .collect()
            };
            serde_json::json!([
                entities("matches", "/contest/annotations"),
                entities("byes", "/annotations")
            ])
        })
        .collect()
}

/// What a serialized phase says of the ranks in its divisions: per division the order of the
/// rankings and the ranks of each.
fn ranks_in(phase: &Value) -> Vec<Value> {
    divisions(phase)
        .map(|division| {
            let data = &division["data"];
            let rankings: Vec<_> = data["rankings"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| (&r["id"], &r["rank"], &r["unique_rank"]))
                .collect();
            serde_json::json!([data["ranking_ids_ordered_by_unique_rank"], rankings])
        })
        .collect()
}

fn divisions(phase: &Value) -> impl Iterator<Item = &Value> {
    phase["divisions"].as_array().into_iter().flatten()
}

/// What the serialized phase `number` is called; `None` if its format is no plugin of this
/// version.
fn named(number: usize, phase: &Value) -> Option<PhaseName> {
    let id = phase.pointer("/plugins/format/type")?.as_str()?;
    let entry = AnyAxis::of::<dyn PhaseFormat>().entry(id)?;
    Some(PhaseName {
        number,
        name: phase["name"].as_str().map(str::to_owned),
        format: Plugin {
            id: entry.id(),
            label: entry.label(),
            description: entry.description(),
        },
    })
}
