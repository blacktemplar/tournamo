//! How the phase is played, read from the fields of its form.

use dioxus::prelude::*;
use tournament_app::{
    form::{FormField, FormView, Input, Item, ListInput, Path, PluginInput},
    i18n::{Translator, capitalized},
};
use tournament_engine::{PhaseId, PhasePlugins, Table};

use super::fields::{self, field_mark_text, mark_text, metric_label, plugin_label};
use crate::{competition::Ctx, phases::phase_id_text, toggletip::Toggletip};

/// How the phase is played, read from the fields of its form, then what its tables of standings
/// show or hide against the rule, as `columns` of a term and the metrics. Where a field, or a
/// plugin of a list, differs from the template of the phase `marked`, it is marked; for `None`
/// nothing is.
#[component]
pub(super) fn Summary(
    fields: Vec<FormField>,
    #[props(default)] columns: Vec<(String, String)>,
    marked: Option<PhaseId>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    // the mark of what is at `path`, called `subject`, saying `text`
    let mark = |path: &Path, subject: String, text: Option<String>| {
        let (phase, text) = marked.zip(text)?;
        let id = format!("{}-told-{}-mark", phase_id_text(phase), fields::id(path));
        Some(rsx! {
            " "
            Toggletip { id, subject, text, mark: true }
        })
    };
    let item_mark = |item: &Item| {
        let text = item.mark.as_ref().map(|mark| mark_text(&tr, mark));
        mark(&item.path, plugin_label(&tr, &item.plugin), text)
    };
    rsx! {
        dl { class: "summary",
            for field in fields {
                dt { key: "{field.path}",
                    {capitalized(&tr.field_label(&field))}
                    {mark(&field.path, tr.field_label(&field), field_mark_text(&tr, &field))}
                }
                dd {
                    match &field.input {
                        // each item of a list on a line of its own, with its fields below it
                        Input::List(list) if has_fields(list) || is_marked(list, marked) => rsx! {
                            ul { class: "summary-items",
                                for item in list.items.clone() {
                                    li {
                                        span { class: "answer",
                                            {capitalized(&plugin_label(&tr, &item.plugin))}
                                        }
                                        {item_mark(&item)}
                                        if !item.fields.is_empty() {
                                            Summary { fields: item.fields, marked }
                                        }
                                    }
                                }
                                for implied in list.implied.clone() {
                                    li {
                                        span { class: "answer",
                                            {capitalized(&plugin_label(&tr, &implied.plugin))}
                                        }
                                    }
                                }
                            }
                        },
                        input => rsx! {
                            span { class: "answer", {capitalized(&answer(&tr, &field))} }
                            if let Input::Plugin(PluginInput { chosen: Some(chosen), .. }) = input
                                && !chosen.fields.is_empty()
                            {
                                Summary { fields: chosen.fields.clone(), marked }
                            }
                        },
                    }
                }
            }
            for (term, metrics) in columns {
                dt { key: "{term}", "{term}" }
                dd {
                    span { class: "answer", {capitalized(&metrics)} }
                }
            }
        }
    }
}

/// What the tables of standings of the phase `view` shows show or hide against the rule, as
/// [`Summary`] takes it: nothing where they follow it, nor for the rows compared where the phase
/// compares nothing.
pub(super) fn columns(tr: &Translator, view: &FormView) -> Vec<(String, String)> {
    let compared = view
        .fields
        .iter()
        .any(|field| field.plugin.is_none() && field.name == PhasePlugins::ACROSS);
    [
        (Table::Division, true, "columns-also-shows"),
        (Table::Division, false, "columns-hides"),
        (Table::Across, true, "columns-compared-also-shows"),
        (Table::Across, false, "columns-compared-hides"),
    ]
    .into_iter()
    .filter(|&(table, ..)| compared || table == Table::Division)
    .filter_map(|(table, on, term)| {
        let metrics: Vec<_> = view
            .overridden(table, on)
            .iter()
            .map(|metric| metric_label(tr, metric))
            .collect();
        (!metrics.is_empty()).then(|| (tr.get(term), metrics.join(&tr.get("list-separator"))))
    })
    .collect()
}

/// Whether any plugin of `list` is marked, in a summary of the phase `marked`, see [`Summary`].
fn is_marked(list: &ListInput, marked: Option<PhaseId>) -> bool {
    marked.is_some() && list.items.iter().any(|item| item.mark.is_some())
}

/// Whether any plugin of `list` has fields.
fn has_fields(list: &ListInput) -> bool {
    list.items.iter().any(|item| !item.fields.is_empty())
}

/// `field`'s answer as the summary reads it, without the fields of the plugins in it.
pub fn answer(tr: &Translator, field: &FormField) -> String {
    answer_of(tr, field, &field.input)
}

/// The answer of `field`, taking `input`, as [`answer`] reads it.
fn answer_of(tr: &Translator, field: &FormField, input: &Input) -> String {
    match input {
        Input::Bool(Some(true)) => tr.get("yes"),
        Input::Bool(Some(false)) => tr.get("no"),
        Input::Integer {
            value: Some(value), ..
        } => value.to_string(),
        Input::Decimal {
            value: Some(value), ..
        } => tr.number(*value),
        Input::Optional {
            answered: true,
            inner,
            ..
        } => answer_of(tr, field, inner),
        Input::Optional { none: Some(_), .. } => tr.field_none(field).unwrap_or_default(),
        Input::Plugin(PluginInput {
            chosen: Some(chosen),
            ..
        }) => plugin_label(tr, &chosen.plugin),
        Input::List(list) => {
            let labels: Vec<_> = list
                .items
                .iter()
                .map(|item| plugin_label(tr, &item.plugin))
                .chain(
                    list.implied
                        .iter()
                        .map(|implied| plugin_label(tr, &implied.plugin)),
                )
                .collect();
            if labels.is_empty() {
                tr.get("no-plugin")
            } else {
                labels.join(", ")
            }
        }
        _ => tr.get("no-plugin"),
    }
}
