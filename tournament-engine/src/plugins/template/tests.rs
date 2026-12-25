use itertools::Itertools as _;
use plugin_factory::catalog::AnyAxis;
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::{CompetitionStateMachine, EntryMeta};

/// A test over the catalog, so that it covers every template registered.
#[test]
fn every_template_expands_into_phases_added_one_after_the_other() {
    let templates = AnyAxis::of::<dyn Template>();
    for (entry, teams) in templates.entries().cartesian_product([0, 40]) {
        let template = <dyn Template>::of(entry.id())
            .unwrap_or_else(|| panic!("{} is built without fields", entry.id()));
        let mut machine = CompetitionStateMachine::default();
        let mut next = 0;
        let phases = machine
            .current()
            .expand(
                entry.id(),
                &template.phases(teams),
                || {
                    next += 1;
                    PhaseId::new(Uuid::from_u128(next))
                },
                ToString::to_string,
            )
            .unwrap_or_else(|error| panic!("{} expands: {error}", entry.id()));
        assert_eq!(phases.len(), template.phases(0).len(), "{}", entry.id());
        for phase in phases {
            machine
                .apply_new(phase.into(), EntryMeta::default())
                .unwrap_or_else(|error| panic!("a phase of {} is added: {error}", entry.id()));
        }
    }
}

/// The groups double as soon as each has four teams, and the best two of each go on.
#[test]
fn the_groups_before_a_knockout_follow_the_number_of_teams() {
    for (teams, groups) in [
        (0, 2),
        (4, 2),
        (15, 2),
        (16, 4),
        (31, 4),
        (32, 8),
        (400, 64),
    ] {
        let [group_phase, knockout] = &GroupsAndKnockout.phases(teams)[..] else {
            panic!("two phases");
        };
        assert_eq!(
            group_phase.answers.get(PhasePlugins::DIVISIONS),
            Some(&groups.into()),
            "{teams} teams"
        );
        assert_eq!(knockout.sources[0].to, NonZeroU32::new(2 * groups));
    }
}

#[test]
fn a_template_is_found_by_its_id() {
    assert!(<dyn Template>::of(<GroupsAndKnockout as plugin_factory::PluginType>::ID).is_some());
    assert!(<dyn Template>::of("nothing").is_none());
}
