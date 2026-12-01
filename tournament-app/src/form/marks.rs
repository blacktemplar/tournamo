//! Which fields shown differ from what is expected of them, see [`FormField::mark`]: a field
//! answered otherwise, and in a list a plugin not expected in it, or expected elsewhere in its
//! order, compared as a diff compares lines, so that a plugin inserted marks only itself.

use plugin_factory::{
    config::{Config, PluginConfig, Value},
    draft::Draft,
};
use tournament_engine::PhasePlugins;

use super::{FormField, Input, ListInput, PluginOption};
use crate::i18n::{Arg, Text};

/// How a field shown, or a plugin of a list, differs from what is expected of it, see
/// [`FormField::mark`].
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// Answered otherwise, than with what it says if anything, e.g. "3" or the label of the
    /// plugin expected; for a field taking a plugin, another plugin chosen. A field whose plugin
    /// is the one expected is not marked, the fields of the plugin that differ are.
    Differs(Option<Text>),
    /// A plugin of a list that is not expected in it.
    Added,
    /// A plugin of a list whose order matters, expected in it, but elsewhere in its order: at
    /// this place, from 1.
    Moved(usize),
}

#[cfg(test)]
impl Mark {
    /// The mark in plain English for tests: `differs: <what was expected>`, `added`, or
    /// `moved: <place>`.
    pub(crate) fn said(&self) -> String {
        match self {
            Self::Differs(None) => "differs".to_owned(),
            Self::Differs(Some(value)) => {
                format!(
                    "differs: {}",
                    crate::i18n::Translator::plain_english().text(value)
                )
            }
            Self::Added => "added".to_owned(),
            Self::Moved(place) => format!("moved: {place}"),
        }
    }
}

/// What `value`, an answer of `field` taking `input`, says, e.g. "3", "on", "not set" or, where
/// the field says what no answer means, that; `None` for a plugin or a list, which
/// [`plugin_said`] says.
fn said(field: &FormField, input: &Input, value: &Value) -> Option<Text> {
    match input {
        Input::Optional {
            none: Some(english),
            ..
        } if value.is_null() => Some(Text::new("value-left-out").with(
            "meaning",
            Arg::FieldNone {
                plugin: field.plugin,
                name: field.name,
                english,
            },
        )),
        Input::Optional { .. } if value.is_null() => Some(Text::new("value-none")),
        Input::Optional { inner, .. } => said(field, inner, value),
        Input::Bool(_) => value
            .as_bool()
            .map(|on| Text::new(if on { "value-on" } else { "value-off" })),
        Input::Integer { .. } | Input::Decimal { .. } => value
            .as_f64()
            .map(|number| Text::new("value-number").with("number", number)),
        Input::Plugin(_) | Input::List(_) => None,
    }
}

/// What the plugin `id` of the field at `path` says, its label; "not set" for `None`.
fn plugin_said(
    draft: &Draft<PhasePlugins>,
    path: &plugin_factory::config::Path,
    id: Option<&str>,
) -> Option<Text> {
    let Some(id) = id else {
        return Some(Text::new("value-none"));
    };
    let entry = draft.field_at(path)?.field.kind().axis()?.entry(id)?;
    let plugin = PluginOption::of(entry, false);
    Some(Text::new("value-plugin").with(
        "plugin",
        Arg::Plugin {
            id: plugin.id,
            english: plugin.label,
        },
    ))
}

/// Marks `fields`, the fields of `draft` or of a plugin of it, answered by `current`, where they
/// differ from `expected`; a field `expected` does not answer is not marked.
pub(super) fn mark(
    draft: &Draft<PhasePlugins>,
    fields: &mut [FormField],
    current: &Config,
    expected: &Config,
) {
    for field in fields {
        if let Some(expected) = expected.get(field.name) {
            mark_field(draft, field, current.get(field.name), expected);
        }
    }
}

/// Whether anything of `fields` is marked, however deep, see [`mark`].
pub(super) fn any(fields: &[FormField]) -> bool {
    fields.iter().any(|field| {
        field.mark.is_some()
            || match &field.input {
                Input::Plugin(plugin) => plugin
                    .chosen
                    .as_ref()
                    .is_some_and(|chosen| any(&chosen.fields)),
                Input::List(list) => {
                    !list.removed.is_empty()
                        || list
                            .items
                            .iter()
                            .any(|item| item.mark.is_some() || any(&item.fields))
                }
                _ => false,
            }
    })
}

fn mark_field(
    draft: &Draft<PhasePlugins>,
    field: &mut FormField,
    current: Option<&Value>,
    expected: &Value,
) {
    match &mut field.input {
        Input::Plugin(plugin) => {
            let current = current.and_then(PluginConfig::from_answer);
            let expected = PluginConfig::from_answer(expected);
            let id = |config: &Option<PluginConfig>| {
                config.as_ref().map(|config| config.plugin().to_owned())
            };
            if id(&current) != id(&expected) {
                field.mark = Some(Mark::Differs(plugin_said(
                    draft,
                    &field.path,
                    id(&expected).as_deref(),
                )));
            } else if let (Some(chosen), Some(current), Some(expected)) =
                (&mut plugin.chosen, current, expected)
            {
                mark(
                    draft,
                    &mut chosen.fields,
                    current.config(),
                    expected.config(),
                );
            }
        }
        Input::List(list) => mark_list(draft, &field.path, list, current, expected),
        _ => {
            if current.unwrap_or(&Value::Null) != expected {
                field.mark = Some(Mark::Differs(said(field, &field.input, expected)));
            }
        }
    }
}

/// Marks the plugins of `list`, the list at `path`, answered by `current`, where they differ from
/// `expected`: matched as a diff matches lines where the order matters, else by plugin; a plugin
/// matched is not marked itself, its fields that differ are. Lists the plugins expected and
/// removed in [`ListInput::removed`].
fn mark_list(
    draft: &Draft<PhasePlugins>,
    path: &plugin_factory::config::Path,
    list: &mut ListInput,
    current: Option<&Value>,
    expected: &Value,
) {
    let configs = |value: Option<&Value>| -> Vec<PluginConfig> {
        value
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(PluginConfig::from_answer).collect())
            .unwrap_or_default()
    };
    let (current, expected) = (configs(current), configs(Some(expected)));
    let ids = |configs: &[PluginConfig]| -> Vec<String> {
        configs
            .iter()
            .map(|config| config.plugin().to_owned())
            .collect()
    };
    let (current_ids, expected_ids) = (ids(&current), ids(&expected));
    let matched = if list.ordered {
        in_order(&current_ids, &expected_ids)
    } else {
        by_plugin(&current_ids, &expected_ids)
    };
    for (index, item) in list.items.iter_mut().enumerate() {
        match matched.get(index).copied().flatten() {
            Some(at) => mark(
                draft,
                &mut item.fields,
                current[index].config(),
                expected[at].config(),
            ),
            None => {
                item.mark = Some(
                    match expected_ids.iter().position(|id| *id == current_ids[index]) {
                        Some(at) => Mark::Moved(at + 1),
                        None => Mark::Added,
                    },
                );
            }
        }
    }
    let axis = draft
        .field_at(path)
        .and_then(|node| node.field.kind().axis());
    list.removed = expected_ids
        .iter()
        .filter(|id| !current_ids.contains(id))
        .filter_map(|id| axis?.entry(id))
        .map(|entry| PluginOption::of(entry, false))
        .collect();
}

/// For each of `current`, the position of `expected` it is matched with, if any: the longest
/// sequence of both in the same order, as a diff matches lines.
fn in_order(current: &[String], expected: &[String]) -> Vec<Option<usize>> {
    let (n, m) = (current.len(), expected.len());
    // the length of the longest common sequence of the ends from each pair of positions
    let mut longest = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            longest[i][j] = if current[i] == expected[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let mut matched = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if current[i] == expected[j] {
            matched[i] = Some(j);
            i += 1;
            j += 1;
        } else if longest[i + 1][j] >= longest[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    matched
}

/// For each of `current`, the position of `expected` of the same plugin it is matched with, if
/// any, each matched once.
fn by_plugin(current: &[String], expected: &[String]) -> Vec<Option<usize>> {
    let mut taken = vec![false; expected.len()];
    current
        .iter()
        .map(|id| {
            let at = (0..expected.len()).find(|&at| !taken[at] && expected[at] == *id)?;
            taken[at] = true;
            Some(at)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::i18n::Translator;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn a_plugin_inserted_leaves_the_others_matched() {
        assert_eq!(
            in_order(&ids(&["c", "a", "b"]), &ids(&["a", "b"])),
            [None, Some(0), Some(1)]
        );
    }

    #[test]
    fn plugins_inserted_moved_and_removed_leave_the_longest_order_matched() {
        assert_eq!(
            in_order(&ids(&["x", "b", "d", "a"]), &ids(&["a", "b", "c", "d"])),
            [None, Some(1), Some(3), None],
            "x inserted, a moved down, c removed"
        );
    }

    #[test]
    fn of_two_plugins_swapped_one_is_matched() {
        assert_eq!(
            in_order(&ids(&["b", "a"]), &ids(&["a", "b"])),
            [None, Some(0)]
        );
    }

    /// A field of the plugin `coloured` that may be left out, meaning `none` then.
    fn optional(none: Option<&'static str>) -> FormField {
        FormField {
            path: "format.white_first".parse().unwrap(),
            plugin: Some("coloured"),
            name: "white_first",
            label: "white first",
            description: None,
            input: Input::Optional {
                answered: true,
                inner: Box::new(Input::Bool(Some(true))),
                none,
            },
            issues: Vec::new(),
            warnings: Vec::new(),
            mark: None,
        }
    }

    fn said_of(field: &FormField, value: Value) -> String {
        let text = said(field, &field.input, &value).unwrap();
        Translator::plain_english().text(&text)
    }

    #[test]
    fn an_answer_left_out_says_what_that_means_where_its_field_does() {
        let field = optional(Some("drawn by lot"));
        assert_eq!(said_of(&field, Value::Null), "drawn by lot");
        assert_eq!(said_of(&field, Value::Bool(false)), "off");
        assert_eq!(said_of(&optional(None), Value::Null), "not set");
    }
}
