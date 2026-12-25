//! Tournament suggestions stay separate from schema defaults and compatibility validation.

use serde::{Deserialize, Serialize};
use tournament_engine::{
    Competition, DivisionView, PhasePlugins, Score, Source,
    plugin_factory::{
        Plugin, PluginType as _,
        config::{Path, PluginConfig, Value},
        downcast_ref, register,
    },
    plugins::{
        match_format::{BestOf, MatchFormat, Scored, WinnerOnly},
        metrics_calculator::{
            HigherGamesDifference, HigherPointsDifference, LaterElimination, MorePoints,
            MorePointsPerMatch, MorePointsScored, MoreSonnebornBerger, PointsByRoundCalculator,
            PointsCalculator, RoundOfEliminationCalculator,
        },
        phase_format::{
            DoubleElimination, Dutch, MonsterDyp, PhaseFormat, PhaseSuggestions, RandomRounds,
            RoundRobin, Schedule, SingleElimination,
        },
    },
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// A third-party format can suggest configured plugins without any consumer knowing its type.
#[derive(Debug, Clone, Deserialize, Serialize, Plugin)]
#[plugin(id = "suggestions_test::custom", label = "custom format")]
struct Custom {
    #[plugin(label = "points for a win")]
    points: u32,
}

#[register]
impl PhaseFormat for Custom {
    fn suggestions(&self, _: &dyn MatchFormat) -> PhaseSuggestions {
        PhaseSuggestions {
            // Deliberately incompatible: this format provides no elimination annotation.
            ranking: vec![PluginConfig::of::<LaterElimination>()],
            metrics: vec![
                PluginConfig::of::<RoundOfEliminationCalculator>(),
                PluginConfig::of::<PointsCalculator>().with("points_for_win", self.points),
            ],
            across: Vec::new(),
            ..PhaseSuggestions::default()
        }
    }

    fn create_new_matches(&mut self, _: &DivisionView<'_>) -> Schedule {
        Schedule::default()
    }
}

#[test]
fn suggestions_use_the_configured_format_and_leave_conflicts_for_validation() {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with("format", PluginConfig::of::<Custom>().with("points", 7))
        .unwrap();
    let mut draft = PhasePlugins::with_suggestions(draft).unwrap();

    assert_eq!(
        draft
            .answers()
            .get_at(&Path::ROOT.field("metrics").index(1).field("points_for_win")),
        Some(&7.into())
    );
    assert_eq!(
        draft.answers().get_at(
            &Path::ROOT
                .field("metrics")
                .index(1)
                .field("points_for_draw")
        ),
        Some(&0.5.into())
    );
    draft.add_implied();
    assert!(draft.build().is_err());
    assert!(!draft.issues().is_empty());
}

#[test]
fn an_incomplete_format_defers_suggestions_until_its_settings_are_answered() {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with("format", PluginConfig::of::<Custom>())
        .unwrap();
    let mut draft = PhasePlugins::with_suggestions(draft).unwrap();

    assert!(draft.answers().get("ranking").is_none());
    assert!(draft.answers().get("metrics").is_none());
    assert!(draft.issues().is_empty());
    assert!(draft.build().is_err());

    draft
        .set(&Path::ROOT.field("format").field("points"), 7)
        .unwrap();
    let draft = PhasePlugins::with_suggestions(draft).unwrap();
    assert!(
        !draft
            .answers()
            .get("ranking")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn accepting_schema_defaults_does_not_apply_phase_suggestions() {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with_defaults()
        .unwrap();

    assert!(draft.answers().get("ranking").is_none());
    assert!(draft.answers().get("metrics").is_none());
}

#[test]
fn filling_unanswered_settings_preserves_an_explicit_empty_ranking() {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with("ranking", Vec::<PluginConfig>::new())
        .unwrap();
    let mut draft = PhasePlugins::with_suggestions(draft).unwrap();

    assert!(
        draft
            .answers()
            .get("ranking")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        !draft
            .answers()
            .get("metrics")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    draft.add_implied();
    assert!(draft.build().is_ok());
}

#[test]
fn comparing_across_groups_is_suggested_only_for_several_groups() {
    let across = |divisions: u32| {
        let draft = Competition::default()
            .phase_draft(&[Source::registration()])
            .with("format", PluginConfig::of::<RoundRobin>())
            .unwrap()
            .with("divisions", divisions)
            .unwrap();
        PhasePlugins::with_suggestions(draft)
            .unwrap()
            .answers()
            .get("across")
            .cloned()
    };

    assert_eq!(across(1), Some(Vec::<PluginConfig>::new().into()));
    assert_eq!(
        across(2),
        Some(
            vec![
                PluginConfig::of::<MorePointsPerMatch>(),
                PluginConfig::of::<MorePoints>(),
            ]
            .into()
        )
    );
}

/// The answers suggested for `field` for a phase of two groups played in `format`, its matches
/// entered by `match_format`, once they build.
fn suggested(format: PluginConfig, match_format: PluginConfig, field: &str) -> Value {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with("format", format)
        .unwrap()
        .with("divisions", 2)
        .unwrap()
        .with("match_format", match_format)
        .unwrap();
    let mut draft = PhasePlugins::with_suggestions(draft).unwrap();
    let answer = draft.answers().get(field).cloned().unwrap();
    draft.add_implied();
    draft.build().unwrap();
    answer
}

/// The ids of the plugins of the list `answer`, in order.
fn ids(answer: &Value) -> Vec<String> {
    let plugins = answer.as_array().unwrap().iter();
    plugins
        .map(|answer| {
            PluginConfig::from_answer(answer)
                .unwrap()
                .plugin()
                .to_owned()
        })
        .collect()
}

#[test]
fn a_score_breaks_the_ties_of_the_points_before_the_other_tie_breaks() {
    let ranking = |match_format| {
        ids(&suggested(
            PluginConfig::of::<RoundRobin>(),
            match_format,
            "ranking",
        ))
    };

    assert_eq!(
        ranking(PluginConfig::of::<Scored>()),
        [
            MorePoints::ID,
            HigherPointsDifference::ID,
            MorePointsScored::ID,
            MoreSonnebornBerger::ID,
        ]
    );
    assert_eq!(
        ranking(PluginConfig::of::<BestOf>()),
        [
            MorePoints::ID,
            HigherGamesDifference::ID,
            HigherPointsDifference::ID,
            MorePointsScored::ID,
            MoreSonnebornBerger::ID,
        ]
    );
    assert_eq!(
        ranking(PluginConfig::of::<WinnerOnly>()),
        [MorePoints::ID, MoreSonnebornBerger::ID,]
    );
}

#[test]
fn a_score_compares_across_groups_after_the_points() {
    assert_eq!(
        ids(&suggested(
            PluginConfig::of::<RoundRobin>(),
            PluginConfig::of::<Scored>(),
            "across"
        )),
        [
            MorePointsPerMatch::ID,
            MorePoints::ID,
            HigherPointsDifference::ID,
            MorePointsScored::ID,
        ]
    );
}

#[test]
fn the_score_ranks_in_the_formats_ranking_by_points_but_the_dutch_system() {
    let follows = |format: PluginConfig| {
        ["ranking", "across"].map(|field| {
            suggested(format.clone(), PluginConfig::of::<BestOf>(), field)
                != suggested(format.clone(), PluginConfig::of::<WinnerOnly>(), field)
        })
    };

    assert_eq!(follows(PluginConfig::of::<RandomRounds>()), [true, true]);
    assert_eq!(follows(PluginConfig::of::<MonsterDyp>()), [true, true]);
    assert_eq!(follows(PluginConfig::of::<Dutch>()), [false, false]);
    assert_eq!(
        follows(PluginConfig::of::<SingleElimination>()),
        [false, false]
    );
    assert_eq!(
        follows(PluginConfig::of::<DoubleElimination>()),
        [false, false]
    );
}

#[test]
fn a_bye_scores_no_point_in_a_round_robin_but_a_win_in_random_rounds() {
    let points_for_bye = |format: PluginConfig| {
        let draft = Competition::default()
            .phase_draft(&[Source::registration()])
            .with("format", format)
            .unwrap();
        let mut draft = PhasePlugins::with_suggestions(draft).unwrap();
        draft.add_implied();
        let plugins = draft.build().unwrap();
        plugins
            .metrics()
            .iter()
            .find_map(|calculator| downcast_ref::<PointsCalculator, _>(&**calculator))
            .unwrap()
            .points_for_bye()
    };

    assert_eq!(
        points_for_bye(PluginConfig::of::<RoundRobin>()),
        Score::ZERO
    );
    assert_eq!(
        points_for_bye(PluginConfig::of::<RandomRounds>()),
        Score::ONE
    );
}

/// The Dutch system's suggestions make a phase it can play: the points of each round it pairs by
/// among them.
#[test]
fn the_suggestions_of_the_dutch_system_build() {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with("format", PluginConfig::of::<Dutch>())
        .unwrap();
    let mut draft = PhasePlugins::with_suggestions(draft).unwrap();
    draft.add_implied();

    let plugins = draft.build().unwrap();

    assert!(
        plugins
            .metrics()
            .iter()
            .any(|calculator| downcast_ref::<PointsByRoundCalculator, _>(&**calculator).is_some())
    );
}

/// The points a round was paired by are known for a Monster DYP in the Swiss system, while one
/// drawn at the start calculates nothing for them.
#[test]
fn a_monster_dyp_suggests_the_points_by_round_only_in_the_swiss_system() {
    let by_round =
        |swiss: bool| {
            let format = PluginConfig::of::<MonsterDyp>().with("swiss", swiss);
            let draft = Competition::default()
                .phase_draft(&[Source::registration()])
                .with("format", format)
                .and_then(|draft| draft.with_defaults())
                .unwrap();
            let mut draft = PhasePlugins::with_suggestions(draft).unwrap();
            draft.add_implied();
            draft.build().unwrap().metrics().iter().any(|calculator| {
                downcast_ref::<PointsByRoundCalculator, _>(&**calculator).is_some()
            })
        };

    assert!(by_round(true));
    assert!(!by_round(false));
}

#[test]
fn the_dutch_system_suggests_sides_with_roles_and_other_formats_none() {
    let roles = |format: PluginConfig| {
        let draft = Competition::default()
            .phase_draft(&[Source::registration()])
            .with("format", format)
            .unwrap();
        PhasePlugins::with_suggestions(draft)
            .unwrap()
            .answers()
            .get("sides_have_roles")
            .cloned()
    };

    assert_eq!(roles(PluginConfig::of::<Dutch>()), Some(true.into()));
    assert_eq!(roles(PluginConfig::of::<RoundRobin>()), Some(false.into()));
}

#[test]
fn sides_without_roles_answered_stay_without_them_in_the_dutch_system() {
    let draft = Competition::default()
        .phase_draft(&[Source::registration()])
        .with("format", PluginConfig::of::<Dutch>())
        .unwrap()
        .with("sides_have_roles", false)
        .unwrap();
    let draft = PhasePlugins::with_suggestions(draft).unwrap();

    assert_eq!(draft.answers().get("sides_have_roles"), Some(&false.into()));
}
