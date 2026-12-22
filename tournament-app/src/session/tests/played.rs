use serde_json::{Value, json};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;

/// A competition with a result, saved to `storage`.
fn saved(storage: &MemoryStorage) -> Session {
    let mut session = Given::new().started();
    session
        .report(session.first(), numbered(&session, 1), MatchResult::AWins)
        .unwrap();
    now(session.save(storage)).unwrap();
    session
}

/// The record of the competition `key` in `storage`, as JSON.
fn record(storage: &MemoryStorage, key: CompetitionKey) -> Value {
    let stored = now(storage.read(key)).unwrap().unwrap();
    serde_json::from_str(&stored.record).unwrap()
}

/// Changes the competition stored of `key` in `storage` by `change`, as if a version that replays
/// its log otherwise had played it.
fn played_otherwise(storage: &MemoryStorage, key: CompetitionKey, change: fn(&mut Value)) -> Value {
    let mut record = record(storage, key);
    change(&mut record["competition"]);
    storage.set_record(key, record.to_string());
    record["competition"].take()
}

/// The match of the only division of the first phase that has a result, as serialized.
fn finished(competition: &mut Value) -> &mut Value {
    competition["phases"][0]["divisions"][0]["data"]["matches"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r#match| !r#match["contest"]["decision"].is_null())
        .unwrap()
}

fn other_result(competition: &mut Value) {
    finished(competition)["contest"]["decision"]["result"] = json!("BWins");
}

fn other_ranks(competition: &mut Value) {
    let data = &mut competition["phases"][0]["divisions"][0]["data"];
    let order = data["ranking_ids_ordered_by_unique_rank"]
        .as_array_mut()
        .unwrap();
    order.reverse();
}

#[test]
fn a_competition_stored_with_other_results_than_its_log_replays_into_names_its_phase() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    played_otherwise(&storage, session.key(), other_result);

    let loaded = now(Session::load(&storage, session.key())).unwrap();

    assert_eq!(
        loaded.played_otherwise(),
        Some(&[loaded.name_of_phase(loaded.first()).unwrap()][..])
    );
    assert_eq!(matches(&loaded), matches(&session), "as the log replays");
    assert!(!loaded.has_unsaved_changes(), "nothing stored is lost");
}

#[test]
fn a_competition_stored_with_other_ranks_than_its_log_replays_into_is_played_otherwise() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    played_otherwise(&storage, session.key(), other_ranks);

    let loaded = now(Session::load(&storage, session.key())).unwrap();

    assert_eq!(loaded.played_otherwise().map(<[_]>::len), Some(1));
}

/// A later version may annotate a match where an earlier one did not.
#[test]
fn what_a_later_version_only_adds_is_no_difference() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    played_otherwise(&storage, session.key(), |competition| {
        finished(competition)["contest"]["annotations"] =
            json!([{ "type": "of a later version", "value": null }]);
    });

    let loaded = now(Session::load(&storage, session.key())).unwrap();

    assert_eq!(loaded.played_otherwise(), None);
}

#[test]
fn the_competition_as_played_is_kept_in_every_save_and_export() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    let as_played = played_otherwise(&storage, session.key(), other_result);
    let mut loaded = now(Session::load(&storage, session.key())).unwrap();

    loaded
        .report(loaded.first(), numbered(&loaded, 2), MatchResult::AWins)
        .unwrap();
    now(loaded.save(&storage)).unwrap();

    let record = record(&storage, session.key());
    assert_eq!(record["played"]["competition"], as_played);
    assert_eq!(
        record["competition"],
        serde_json::to_value(loaded.competition()).unwrap()
    );
    let exported: Value = serde_json::from_str(&loaded.export()).unwrap();
    assert_eq!(exported["played"], record["played"]);
    let stored = now(storage.read(session.key())).unwrap().unwrap();
    let exported: Value = serde_json::from_str(&stored.export()).unwrap();
    assert_eq!(exported["played"], record["played"]);
    let reloaded = now(Session::load(&storage, session.key())).unwrap();
    assert_eq!(
        reloaded.played_otherwise(),
        loaded.played_otherwise(),
        "compared with the log as it was played with"
    );
}

#[test]
fn an_imported_file_played_otherwise_is_said_to_be_and_kept() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    let as_played = played_otherwise(&storage, session.key(), other_result);
    let file = now(storage.read(session.key())).unwrap().unwrap().export();

    let mut imported = Session::import(&file, "", &[]).unwrap();

    assert_eq!(imported.played_otherwise().map(<[_]>::len), Some(1));
    let exported: Value = serde_json::from_str(&imported.export()).unwrap();
    assert_eq!(exported["played"]["competition"], as_played);
    now(imported.save(&storage)).unwrap();
    assert_eq!(
        record(&storage, imported.key())["played"]["competition"],
        as_played
    );
}

#[test]
fn the_competition_as_played_is_forgotten_only_when_asked() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    played_otherwise(&storage, session.key(), other_result);
    let mut loaded = now(Session::load(&storage, session.key())).unwrap();

    loaded.forget_played();

    assert_eq!(loaded.played_otherwise(), None);
    assert!(loaded.has_unsaved_changes());
    now(loaded.save(&storage)).unwrap();
    assert!(record(&storage, session.key()).get("played").is_none());
    let reloaded = now(Session::load(&storage, session.key())).unwrap();
    assert_eq!(reloaded.played_otherwise(), None);
}

#[test]
fn a_session_catching_up_takes_how_the_competition_was_played_as_stored() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    played_otherwise(&storage, session.key(), other_result);
    let mut reading = now(Session::load(&storage, session.key())).unwrap();
    let mut writing = now(Session::load(&storage, session.key())).unwrap();

    writing.forget_played();
    now(writing.save(&storage)).unwrap();
    now(reading.catch_up(&storage)).unwrap();

    assert_eq!(reading.played_otherwise(), None);
}

/// The version that played it stored only the competition, and nothing was saved since.
#[test]
fn a_session_catching_up_with_the_save_it_loaded_still_says_it_was_played_otherwise() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    let as_played = played_otherwise(&storage, session.key(), other_result);
    let mut reading = now(Session::load(&storage, session.key())).unwrap();

    now(reading.catch_up(&storage)).unwrap();

    assert_eq!(reading.played_otherwise().map(<[_]>::len), Some(1));
    let exported: Value = serde_json::from_str(&reading.export()).unwrap();
    assert_eq!(exported["played"]["competition"], as_played);
}

/// E.g. a fix bringing back how an earlier version played.
#[test]
fn a_competition_replaying_as_played_again_is_no_longer_played_otherwise() {
    let storage = MemoryStorage::default();
    let session = saved(&storage);
    let mut record = record(&storage, session.key());
    record["played"] = json!({
        "entries": session.machine.log().len(),
        "competition": record["competition"],
    });
    storage.set_record(session.key(), record.to_string());

    let loaded = now(Session::load(&storage, session.key())).unwrap();

    assert_eq!(loaded.played_otherwise(), None);
}
