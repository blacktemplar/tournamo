//! The fields of the form of a phase, each laid out by the kind of its answer.

use dioxus::prelude::*;
use tournament_app::{
    form::{
        Editable, Followed, FormField, Input, Mark, MetricOption, Path, PhaseForm, PluginInput,
        PluginOption,
    },
    i18n::{Arg, MetricText, PluginText, Text, Translator, capitalized, sentence},
};
use tournament_engine::{PhaseId, PhasePlugins, plugin_factory::config::ConfigError};

use super::{
    level_name,
    lists::{MetricsList, OrderedList, UnorderedList},
};
use crate::{
    announcement::Announcement,
    competition::Ctx,
    components::select::{Select, SelectOption},
    focus::focus_later,
    i18n::{collation_key, t},
    icons,
    phases::phase_id_text,
    toggletip::Toggletip,
};

/// The form of a phase whose fields are laid out, and the phase whose fields they are where
/// several forms show at once, as in the basic view, which their ids then name.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct EditedForm {
    pub(super) form: Signal<PhaseForm>,
    of: Option<PhaseId>,
}

impl EditedForm {
    pub(super) fn new(form: Signal<PhaseForm>) -> Self {
        Self { form, of: None }
    }

    /// The form of the phase `phase`, shown next to the forms of other phases.
    pub(super) fn of_phase(form: Signal<PhaseForm>, phase: PhaseId) -> Self {
        Self {
            form,
            of: Some(phase),
        }
    }

    /// The id of the element of the field at `path`, see [`id`].
    pub(super) fn id(self, path: &Path) -> String {
        self.element(&id(path))
    }

    /// The id of the element `name` of the form, e.g. `phase-issues`, naming its phase where
    /// several forms show at once.
    pub(super) fn element(self, name: &str) -> String {
        match self.of {
            Some(phase) => format!("{}-{name}", phase_id_text(phase)),
            None => name.to_owned(),
        }
    }

    /// Applies `edit` to the form. Its error is dropped: a field laid out is one of the form, and
    /// takes what its input hands over, or shows why not. Only a yes or no, or a plugin added, that
    /// would make two plugins of a list the same is refused without a word.
    pub(super) fn edit(self, edit: impl FnOnce(&mut dyn Editable) -> Result<(), ConfigError>) {
        let mut form = self.form;
        _ = edit(&mut *form.write());
    }

    /// Why the field at `path` would not take `typed`, see [`Editable::issue_entering`].
    fn issue_entering(self, path: &Path, typed: &str) -> Option<Text> {
        self.form.read().issue_entering(path, typed).ok().flatten()
    }
}

/// The fields `fields` of `form`, and what `followed` its last change, said below the field
/// changed, or else below them all.
#[component]
pub(super) fn Fields(
    form: EditedForm,
    fields: Vec<FormField>,
    disabled: bool,
    #[props(default)] followed: Option<Followed>,
) -> Element {
    // the rows compared across divisions show metrics where the phase shows its field comparing
    // them
    let compared = fields
        .iter()
        .any(|field| field.plugin.is_none() && field.name == PhasePlugins::ACROSS);
    let at = followed
        .as_ref()
        .and_then(|followed| followed.at.clone())
        .filter(|at| fields.iter().any(|field| field.path == *at));
    let below_all = followed.clone().filter(|_| at.is_none());
    let fields: Vec<_> = fields
        .into_iter()
        .map(|field| {
            let below = followed
                .clone()
                .filter(|_| at.as_ref() == Some(&field.path));
            (field, below)
        })
        .collect();
    rsx! {
        for (field , below) in fields {
            Fragment { key: "{field.path}",
                Field {
                    form,
                    field,
                    compared,
                    disabled,
                }
                if let Some(followed) = below {
                    FollowedNote { key: "{followed.said:?}", followed }
                }
            }
        }
        if let Some(followed) = below_all {
            FollowedNote { key: "{followed.said:?}", followed }
        }
    }
}

/// What `followed` a change of the form, said as it shows and to a screen reader, with the button
/// showing the level of what the level shown hides.
#[component]
fn FollowedNote(followed: Followed) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let said: Vec<String> = followed.said.iter().map(|text| tr.sentence(text)).collect();
    let announced = said.join(" ");
    use_effect(move || ctx.announce(Announcement::Followed(announced.clone())));
    rsx! {
        div { class: "notice followed",
            for (index , text) in said.into_iter().enumerate() {
                p { key: "{index}", "{text}" }
            }
            if let Some(level) = followed.show {
                button {
                    r#type: "button",
                    onclick: move |_| ctx.choose_level(level),
                    {t!(tr, "show-level", level = level_name(level))}
                }
            }
        }
    }
}

/// One field, laid out by the kind of its answer. `compared` is whether the phase compares its
/// divisions, so that a list of metrics has a column for the comparison.
#[component]
fn Field(form: EditedForm, field: FormField, compared: bool, disabled: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let id = form.id(&field.path);
    let label = capitalized(&tr.field_label(&field));
    // what the field is, what it takes, and what follows it, behind its ⓘ, so that the form shows
    // no more than the fields
    let mut about_text: Vec<String> = tr
        .field_description(&field)
        .iter()
        .map(|description| sentence(description))
        .collect();
    if let Input::Integer { hint, .. } | Input::Decimal { hint, .. } = &field.input {
        about_text.push(tr.sentence(hint));
    }
    if field.plugin.is_none()
        && [PhasePlugins::FORMAT, PhasePlugins::MATCH_FORMAT].contains(&field.name)
    {
        about_text.push(tr.get("followed-hint"));
    }
    let description = (!about_text.is_empty()).then(|| about_text.join(" "));
    let marked = field_mark_text(&tr, &field);
    let path = field.path.clone();
    let is_metrics = field.plugin.is_none() && field.name == PhasePlugins::METRICS;
    let described_by = format!("{id}-description {id}-issues {id}-warnings");
    let issues = rsx! {
        Issues { id: "{id}-issues", issues: field.issues.clone() }
        Warnings { id: "{id}-warnings", warnings: field.warnings.clone() }
    };
    // what is said about the field, next to its label
    let about = rsx! {
        if let Some(text) = marked {
            " "
            Toggletip {
                id: "{id}-mark",
                subject: tr.field_label(&field),
                text,
                mark: true,
            }
        }
        if let Some(text) = description {
            " "
            Toggletip {
                id: "{id}-description",
                subject: tr.field_label(&field),
                text,
            }
        }
    };
    // a yes or no that may be left out is one choice of three, leaving it out named by the field
    if let Input::Optional {
        answered, inner, ..
    } = &field.input
        && let Input::Bool(value) = **inner
    {
        let chosen = if *answered { value } else { None };
        let none = tr
            .field_none(&field)
            .unwrap_or_else(|| tr.get("value-none"));
        let options = [
            (None, none),
            (Some(true), tr.get("yes")),
            (Some(false), tr.get("no")),
        ];
        return rsx! {
            fieldset {
                class: "field choice",
                aria_describedby: "{described_by}",
                legend {
                    span { class: "label", "{label}" }
                    {about}
                }
                for (index , (option , text)) in options.into_iter().enumerate() {
                    label { key: "{index}",
                        input {
                            r#type: "radio",
                            // the field is reached by its first answer
                            id: if index == 0 { "{id}" } else { "{id}-{index}" },
                            name: "{id}",
                            checked: option == chosen,
                            disabled,
                            onchange: {
                                let path = path.clone();
                                move |_| {
                                    form.edit(|form| match option {
                                        None => form.answer_optional(&path, false),
                                        Some(answer) => form.set_bool(&path, answer),
                                    });
                                }
                            },
                        }
                        " {text}"
                    }
                }
                {issues}
            }
        };
    }
    match field.input.clone() {
        Input::Bool(value) => rsx! {
            div { class: "field",
                label {
                    input {
                        r#type: "checkbox",
                        id: "{id}",
                        checked: value.unwrap_or_default(),
                        disabled,
                        aria_describedby: "{described_by}",
                        onchange: move |event| {
                            form.edit(|form| form.set_bool(&path, event.checked()));
                        },
                    }
                    " {label}"
                }
                {about}
                {issues}
            }
        },
        Input::Integer {
            range,
            value,
            entered,
            ..
        } => {
            let shown = entered.or_else(|| value.map(|value| value.to_string()));
            rsx! {
                NumberField {
                    form,
                    path,
                    id,
                    label,
                    disabled,
                    value: shown,
                    // a minus as well, where the keyboard of the numbers has none
                    keyboard: if range.min() < 0 { "text" } else { "numeric" },
                    about,
                    issues: field.issues,
                    warnings: field.warnings,
                }
            }
        }
        Input::Decimal {
            range,
            value,
            entered,
            ..
        } => {
            let shown = entered.or_else(|| value.map(|value| tr.number(value)));
            let negative = range.min().is_none_or(|min| min < 0.0);
            rsx! {
                NumberField {
                    form,
                    path,
                    id,
                    label,
                    disabled,
                    value: shown,
                    keyboard: if negative { "text" } else { "decimal" },
                    about,
                    issues: field.issues,
                    warnings: field.warnings,
                }
            }
        }
        Input::Optional {
            answered, inner, ..
        } => {
            // described once, here
            let inner = FormField {
                input: *inner,
                description: None,
                issues: Vec::new(),
                warnings: Vec::new(),
                ..field.clone()
            };
            rsx! {
                div { class: "field",
                    label {
                        input {
                            r#type: "checkbox",
                            checked: answered,
                            disabled,
                            onchange: move |event| {
                                form.edit(|form| form.answer_optional(&path, event.checked()));
                            },
                        }
                        " {label}"
                    }
                    {about}
                    if answered {
                        Field {
                            form,
                            field: inner,
                            compared,
                            disabled,
                        }
                    }
                    {issues}
                }
            }
        }
        Input::Plugin(plugin) => rsx! {
            PluginField {
                form,
                path,
                id,
                label,
                plugin,
                disabled,
                about,
                {issues}
            }
        },
        // a group rather than a fieldset, whose legend would take the toggletip's button into its
        // name
        Input::List(list) => rsx! {
            div {
                class: "field list",
                role: "group",
                aria_labelledby: "{id}-label",
                aria_describedby: "{described_by}",
                div { class: "list-heading",
                    span { class: "label", id: "{id}-label", "{label}" }
                    {about}
                }
                if list.ordered {
                    OrderedList {
                        form,
                        path,
                        id: id.clone(),
                        list,
                        disabled,
                    }
                } else if is_metrics {
                    MetricsList {
                        edited: form,
                        list_id: id.clone(),
                        list,
                        compared,
                        disabled,
                    }
                } else {
                    UnorderedList {
                        form,
                        path,
                        list_id: id.clone(),
                        list,
                        disabled,
                    }
                }
                {issues}
            }
        },
    }
}

/// A field taking a number, entered as text and taken once the operator leaves the field, with
/// what is said about it, `about`, next to its label, and its `issues` and `warnings` below it.
/// `keyboard` is the `inputmode` of the input, the keyboard a touch screen shows. While a number is
/// typed, the issues are why the field would not take it.
///
/// The input is a text: one of the type `number` hands over nothing for what it does not read as
/// a number, e.g. `0,5` where the browser expects a point, so that the form could not say what was
/// entered, and it would read it otherwise than the form.
#[component]
fn NumberField(
    form: EditedForm,
    path: Path,
    id: String,
    label: String,
    value: Option<String>,
    keyboard: String,
    disabled: bool,
    about: Element,
    issues: Vec<Text>,
    warnings: Vec<Text>,
) -> Element {
    // what is typed and not taken yet, if anything, taken on Enter as well, which does not submit
    // the form
    let mut typed = use_signal(|| None::<String>);
    let issues = match &*typed.read() {
        Some(typed) => form.issue_entering(&path, typed).into_iter().collect(),
        None => issues,
    };
    let invalid = !issues.is_empty();
    let take = path.clone();
    rsx! {
        // on a grid of a column of labels and one of inputs
        div { class: "field number-field",
            span { class: "number-label",
                label { r#for: "{id}", "{label}" }
                {about}
            }
            input {
                r#type: "text",
                class: "number",
                id: "{id}",
                inputmode: keyboard,
                autocomplete: "off",
                value: typed().or(value).unwrap_or_default(),
                disabled,
                aria_invalid: invalid.then_some("true"),
                aria_describedby: "{id}-description {id}-issues {id}-warnings",
                oninput: move |event| typed.set(Some(event.value())),
                onkeydown: move |event| {
                    if event.key() == Key::Enter {
                        event.prevent_default();
                        if let Some(typed) = typed.take() {
                            form.edit(|form| form.enter(&take, &typed));
                        }
                    }
                },
                onchange: move |event| {
                    form.edit(|form| form.enter(&path, &event.value()));
                    typed.set(None);
                },
            }
            Issues { id: "{id}-issues", issues }
            Warnings { id: "{id}-warnings", warnings }
        }
    }
}

/// A field taking one plugin, chosen from its options, followed by the fields of the plugin, with
/// what is said about it, `about`, next to its label.
#[component]
fn PluginField(
    form: EditedForm,
    path: Path,
    id: String,
    label: String,
    plugin: PluginInput,
    disabled: bool,
    about: Element,
    children: Element,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let chosen = plugin
        .chosen
        .as_ref()
        .map(|chosen| chosen.plugin.id.to_owned());
    let none = plugin.optional.then(|| tr.get("no-plugin"));
    let options = in_label_order(&tr, &plugin.options);
    let choose = path.clone();
    let trigger = format!("#{id}");
    // what the plugin chosen does, behind an ⓘ of the choice, rather than one next to the field's
    let chosen_description = plugin
        .chosen
        .as_ref()
        .and_then(|chosen| plugin_description(&tr, &chosen.plugin));
    rsx! {
        // the label and the choice on the grid of the labels and the inputs of the form
        div { class: "field plugin-field",
            span { class: "field-label",
                span { class: "label", id: "{id}-label", "{label}" }
                {about}
            }
            Select {
                id: "{id}",
                labelled_by: "{id}-label",
                description: chosen_description.map(|description| sentence(&description)),
                value: chosen.or_else(|| plugin.optional.then(String::new)),
                placeholder: tr.get("choose-plugin"),
                disabled,
                // the option of no plugin has no id
                on_change: move |chosen: String| {
                    let chosen = Some(chosen.as_str()).filter(|chosen| !chosen.is_empty());
                    form.edit(|form| form.choose(&choose, chosen));
                    // back from the list, which is hidden once an option is chosen
                    focus_later(&[&trigger]);
                },
                for (index, option) in options.into_iter().enumerate() {
                    PluginChoice {
                        key: "{option.id}",
                        select: id.clone(),
                        index,
                        option,
                    }
                }
                if let Some(none) = none {
                    SelectOption {
                        index: plugin.options.len(),
                        value: String::new(),
                        text_value: none.clone(),
                        span { class: "option-label", "{none}" }
                    }
                }
            }
            {children}
            if let Some(chosen) = plugin.chosen {
                div { class: "plugin-fields",
                    Fields { form, fields: chosen.fields, disabled }
                }
            }
        }
    }
}

/// `option` as an option of the [`Select`] whose id is `select`, at `index`. Its description
/// shows next to the list while the option is under the pointer or has the focus, which the
/// keyboard moves through the options, and in the option, below its label, from a tap or click
/// on its ⓘ until the next, which is how a touch screen shows it before the option is chosen.
#[component]
pub(super) fn PluginChoice(select: String, index: usize, option: PluginOption) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        Choice {
            select,
            index,
            value: option.id.to_owned(),
            label: capitalized(&plugin_label(&tr, &option)),
            description: plugin_description(&tr, &option),
            recommended: option.recommended,
            outdated: option.outdated,
        }
    }
}

/// The metric `option` as an option of the [`Select`] whose id is `select`, at `index`, as
/// [`PluginChoice`] shows a plugin.
#[component]
pub(super) fn MetricChoice(select: String, index: usize, option: MetricOption) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        Choice {
            select,
            index,
            value: option.id.to_owned(),
            label: capitalized(&metric_label(&tr, &option)),
            description: metric_description(&tr, &option),
            recommended: false,
            outdated: false,
        }
    }
}

/// An option of the [`Select`] whose id is `select`, at `index`, for `value`, as
/// [`PluginChoice`] describes it.
#[component]
fn Choice(
    select: String,
    index: usize,
    value: String,
    label: String,
    description: Option<String>,
    recommended: bool,
    outdated: bool,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let mut tapped = use_signal(|| false);
    // ids of plugins and metrics are namespaced by `::`
    let described_by = format!("{select}-option-{}", value.replace("::", "-"));
    rsx! {
        SelectOption {
            index,
            value: value.clone(),
            text_value: label.clone(),
            aria_describedby: description.is_some().then(|| described_by.clone()),
            span { class: "option",
                span { class: "option-label", "{label}" }
                if recommended {
                    " "
                    span { class: "recommended", {tr.get("recommended")} }
                }
                if outdated {
                    " "
                    span { class: "recommended", {tr.get("earlier-version")} }
                }
                if let Some(description) = description {
                    // no button: a keyboard and a screen reader get the description through the
                    // option, and a button would be an element to use within one; the press is
                    // kept from the option, which would choose it on its release
                    span {
                        class: "option-info",
                        "aria-hidden": "true",
                        onpointerdown: move |event| {
                            event.stop_propagation();
                            event.prevent_default();
                        },
                        onclick: move |event| {
                            event.stop_propagation();
                            tapped.toggle();
                        },
                        icons::Info {}
                    }
                    span {
                        class: "option-description",
                        id: "{described_by}",
                        "data-tapped": tapped().then_some("true"),
                        span { class: "option-description-text", {sentence(&description)} }
                    }
                }
            }
        }
    }
}

/// Whether the marks of the forms below say what differs from a template rather than from the
/// defaults, see [`baseline`]; provided by a form of a phase of a template.
#[derive(Clone, Copy)]
pub(super) struct OfTemplate(pub(super) bool);

/// What the marks of the form say a field differs from, as the selector of their messages:
/// `template` or `defaults`, see [`OfTemplate`].
pub(super) fn baseline() -> &'static str {
    match try_consume_context::<OfTemplate>() {
        Some(OfTemplate(true)) => "template",
        _ => "defaults",
    }
}

/// The dot saying how `subject` differs from what is expected of it, see [`Mark`]; nothing if
/// `mark` is `None`. `id` is that of its text, unique on the page.
#[component]
pub(super) fn MarkDot(id: String, subject: String, mark: Option<Mark>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        if let Some(mark) = mark {
            " "
            Toggletip {
                id,
                subject,
                text: mark_text(&tr, &mark),
                mark: true,
            }
        }
    }
}

/// What `mark` says of a field or a plugin of a list, see [`Mark`].
pub(super) fn mark_text(tr: &Translator, mark: &Mark) -> String {
    let text = match mark {
        Mark::Differs(None) => Text::new("mark-differs"),
        Mark::Differs(Some(value)) => {
            Text::new("mark-differs-from").with("value", Arg::Text(Box::new(value.clone())))
        }
        Mark::Added => Text::new("mark-added"),
        Mark::Moved(place) => Text::new("mark-moved").with("place", *place),
    };
    tr.text(&text.with("baseline", baseline()))
}

/// What the mark of `field` says, if it differs from what is expected of it: how, or which plugins
/// its list lacks.
pub(super) fn field_mark_text(tr: &Translator, field: &FormField) -> Option<String> {
    match (&field.mark, &field.input) {
        (Some(mark), _) => Some(mark_text(tr, mark)),
        (None, Input::List(list)) if !list.removed.is_empty() => Some(t!(
            tr,
            "mark-removed",
            baseline = baseline(),
            plugins = Arg::Plugins(
                list.removed
                    .iter()
                    .map(|plugin| (plugin.id, plugin.label))
                    .collect()
            ),
        )),
        _ => None,
    }
}

/// What is wrong, as a list with the id `id`, which the inputs it is about name as their
/// description; nothing if nothing is. The list takes the focus from [`focus_first_issue`].
#[component]
pub(super) fn Issues(id: String, issues: Vec<Text>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        if !issues.is_empty() {
            ul { class: "issues", id: "{id}", tabindex: "-1",
                for issue in issues {
                    li { {tr.sentence(&issue)} }
                }
            }
        }
    }
}

/// What the answer of a field leads to that the operator may not want, although the phase can be
/// played with it, as a list with the id `id`; nothing if there is nothing to say.
#[component]
pub(super) fn Warnings(id: String, warnings: Vec<Text>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        if !warnings.is_empty() {
            ul { class: "warnings", id: "{id}",
                for warning in warnings {
                    li { {tr.sentence(&warning)} }
                }
            }
        }
    }
}

pub(super) fn plugin_label(tr: &Translator, option: &PluginOption) -> String {
    tr.plugin(option.id, PluginText::Label, option.label)
}

pub(super) fn plugin_description(tr: &Translator, option: &PluginOption) -> Option<String> {
    option
        .description
        .map(|english| tr.plugin(option.id, PluginText::Description, english))
}

pub(super) fn metric_label(tr: &Translator, option: &MetricOption) -> String {
    tr.metric(option.id, MetricText::Label, option.label)
}

pub(super) fn metric_description(tr: &Translator, option: &MetricOption) -> Option<String> {
    option
        .description
        .map(|english| tr.metric(option.id, MetricText::Description, english))
}

/// The id of the element of the field at `path`, e.g. `field-metrics-1-points_for_win`.
pub(super) fn id(path: &Path) -> String {
    let path = path
        .to_string()
        .replace(['.', '[', ']'], "-")
        .replace("--", "-");
    format!("field-{}", path.trim_end_matches('-'))
}

/// `options`, those recommended first as they are, the others in the order of their labels in the
/// language of `tr`, rather than in that of their English labels.
pub(super) fn in_label_order(tr: &Translator, options: &[PluginOption]) -> Vec<PluginOption> {
    let mut options = options.to_vec();
    let recommended = options
        .iter()
        .take_while(|option| option.recommended)
        .count();
    options[recommended..].sort_by_cached_key(|option| {
        collation_key(&tr.plugin(option.id, PluginText::Label, option.label))
    });
    options
}
