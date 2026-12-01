//! A field that may be left without an answer, and what leaving it out means, with a format of
//! the tests, since no plugin of the engine in the catalog has such a field.

use std::num::NonZeroU32;

use plugin_factory::{Plugin, register};
use serde::{Deserialize, Serialize};
use tournament_engine::{
    DivisionView, NewMatch,
    plugins::phase_format::{PhaseFormat, Schedule},
    vec1::vec1,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use super::*;
use crate::i18n::Resources;

/// A format of the tests with a choice of three: white first, black first, or drawn by lot.
#[derive(Debug, Clone, Serialize, Deserialize, Plugin)]
#[plugin(
    id = "tournament_app::coloured",
    label = "coloured",
    description = "a format of the tests"
)]
struct Coloured {
    #[serde(deserialize_with = "Option::deserialize")]
    #[plugin(label = "white first", none = "drawn by lot", default)]
    white_first: Option<bool>,
}

// one round, the rankings paired in order, since a session plays every registered format
#[register]
impl PhaseFormat for Coloured {
    fn create_new_matches(&mut self, phase: &DivisionView<'_>) -> Schedule {
        let data = phase.data();
        if data.has_schedule() {
            return Schedule::default();
        }
        let rankings: Vec<_> = data.rankings().keys().copied().collect();
        let (pairs, _) = rankings.as_chunks::<2>();
        Schedule::from(
            pairs
                .iter()
                .map(|[a, b]| NewMatch::new(vec1![*a], vec1![*b], NonZeroU32::MIN))
                .collect::<Vec<_>>(),
        )
    }
}

/// A new form of a phase of [`Coloured`].
fn coloured() -> PhaseForm {
    let mut form = new_form();
    form.choose(&path("format"), Some(Coloured::ID)).unwrap();
    form
}

const WHITE_FIRST: &str = "format.white_first";

#[track_caller]
fn input(form: &PhaseForm) -> Input {
    field(&form.view(), WHITE_FIRST).input.clone()
}

#[test]
fn an_optional_field_says_what_leaving_it_out_means() {
    let form = coloured();
    assert_eq!(
        input(&form),
        Input::Optional {
            answered: false,
            inner: Box::new(Input::Bool(None)),
            none: Some("drawn by lot"),
        }
    );
    let view = form.view();
    let tr = Translator::plain_english();
    assert_eq!(
        tr.field_none(field(&view, WHITE_FIRST)).as_deref(),
        Some("drawn by lot")
    );
    // a field that is not optional says nothing of it
    let rounds = Session::new("cup").phase_form().unwrap();
    let view = rounds.view();
    assert_eq!(tr.field_none(&view.fields[0]), None);
}

#[test]
fn an_optional_yes_or_no_is_answered_and_left_out_again() {
    let mut form = coloured();
    form.set_bool(&path(WHITE_FIRST), false).unwrap();
    assert!(matches!(
        input(&form),
        Input::Optional { answered: true, inner, .. } if *inner == Input::Bool(Some(false))
    ));
    form.set_bool(&path(WHITE_FIRST), true).unwrap();
    assert!(matches!(
        input(&form),
        Input::Optional { answered: true, inner, .. } if *inner == Input::Bool(Some(true))
    ));
    form.answer_optional(&path(WHITE_FIRST), false).unwrap();
    assert!(matches!(
        input(&form),
        Input::Optional {
            answered: false,
            ..
        }
    ));
}

#[test]
fn what_leaving_an_answer_out_means_is_translated_as_an_attribute_of_its_field() {
    let form = coloured();
    let view = form.view();
    let resources: Resources = |language| match language {
        Language::German => {
            "plugin-tournament_app-coloured =\n    .label = gefärbt\n    .field-white_first-none = \
             ausgelost\n"
        }
        _ => "",
    };
    let tr = Translator::new(Language::German, &[resources]);
    assert_eq!(
        tr.field_none(field(&view, WHITE_FIRST)).as_deref(),
        Some("ausgelost")
    );
}
