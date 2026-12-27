//! The form of the phases before the start at the basic level: for the whole competition its match
//! format and whether it is played by drawn pairs, then each phase with only what anyone setting up
//! a competition decides.

use dioxus::prelude::*;
use tournament_app::{
    form::{End, Mark, PhaseForm, PhasesForm},
    i18n::{Message as _, Text},
    session::{Dyp, MatchFormats},
    view::PhaseName,
};
use tournament_engine::{PhaseId, PhasePlugins, plugin_factory::schema::Level};

use super::{
    HiddenSettings,
    fields::{EditedForm, Fields, Issues, MarkDot, OfTemplate},
    summary::Summary,
};
use crate::{competition::Ctx, focus::focus_later_if_lost, i18n::t, phases::phase_id_text};

/// The match format of every phase of `phases`, and whether those taking the registration are
/// played by drawn pairs, where that is offered.
#[component]
pub(super) fn CompetitionSettings(phases: Signal<PhasesForm>) -> Element {
    let ctx = use_context::<Ctx>();
    let mut error = use_signal(|| None::<Text>);
    use_context_provider(|| OfTemplate(phases.peek().forms().any(PhaseForm::of_template)));
    let match_formats = phases.read().match_formats();
    let dyp = phases.read().dyp();
    let dyp_mark = dyp_mark(&phases.read());
    let tr = ctx.translator.read();
    rsx! {
        div { class: "competition-settings",
            match match_formats {
                Some(MatchFormats::Same(form)) => rsx! {
                    MatchFormat {
                        initial: Initial(*form),
                        phases,
                        error,
                    }
                },
                Some(MatchFormats::Mixed) => rsx! {
                    MixedMatchFormats {}
                },
                None => rsx! {},
            }
            match dyp {
                Some(Dyp::Other) => rsx! {
                    OtherTeams {}
                },
                Some(dyp) => rsx! {
                    div { class: "field",
                        label {
                            input {
                                r#type: "checkbox",
                                id: "dyp",
                                checked: dyp == Dyp::On,
                                onchange: move |event| {
                                    let set = phases.write().set_dyp(event.checked());
                                    error.set(set.err().map(|refused| refused.text()));
                                    // pairs that did not fit are no longer offered once taken back
                                    focus_later_if_lost(
                                        &["#dyp", "#field-match_format", "#save-phases"],
                                    );
                                },
                            }
                            " "
                            {tr.get("dyp")}
                        }
                        MarkDot { id: "dyp-mark", subject: tr.get("dyp"), mark: dyp_mark }
                    }
                },
                None => rsx! {},
            }
            if let Some(error) = error() {
                p { class: "error", role: "alert", {tr.sentence(&error)} }
            }
        }
    }
}

/// What the form of all phases sets for all of them at the basic level, as saved, to read: their
/// match format, and that those taking the registration are played by drawn pairs or in other
/// teams, marked where that differs from their template.
#[component]
pub(super) fn CompetitionAnswers() -> Element {
    let ctx = use_context::<Ctx>();
    use_context_provider(|| OfTemplate(true));
    let phases = ctx.session.read().phases_form();
    let tr = ctx.translator.read();
    rsx! {
        div { class: "competition-settings",
            match phases.match_formats() {
                Some(MatchFormats::Same(form)) => rsx! {
                    Summary {
                        fields: form
                            .view_told(Level::Basic)
                            .fields
                            .into_iter()
                            .filter(|field| field.name == PhasePlugins::MATCH_FORMAT)
                            .collect::<Vec<_>>(),
                        marked: form.of_template().then(|| phases.ids()[0]),
                    }
                },
                Some(MatchFormats::Mixed) => rsx! {
                    MixedMatchFormats {}
                },
                None => rsx! {},
            }
            match phases.dyp() {
                Some(Dyp::On) => rsx! {
                    p { id: "drawn-pairs",
                        span { class: "answer", {tr.get("dyp")} }
                        MarkDot {
                            id: "drawn-pairs-mark",
                            subject: tr.get("dyp"),
                            mark: dyp_mark(&phases),
                        }
                    }
                },
                Some(Dyp::Other) => rsx! {
                    OtherTeams {}
                },
                Some(Dyp::Off) | None => rsx! {},
            }
        }
    }
}

/// How drawn pairs differ from what is expected of `phases`, if they do: a checkbox differing has
/// the other state expected.
fn dyp_mark(phases: &PhasesForm) -> Option<Mark> {
    phases.dyp_differs().then(|| {
        let expected = if phases.dyp() == Some(Dyp::On) {
            "value-off"
        } else {
            "value-on"
        };
        Mark::Differs(Some(Text::new(expected)))
    })
}

/// That the phases differ in their match format.
#[component]
fn MixedMatchFormats() -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        p { id: "mixed-match-formats",
            span { class: "label", {tr.get("match-format")} }
            " "
            span { class: "answer", {tr.get("mixed-match-formats")} }
        }
    }
}

/// That the phases taking the registration form other teams than drawn pairs, or not all the same.
#[component]
fn OtherTeams() -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        p { id: "other-teams",
            span { class: "label", {tr.get("dyp")} }
            " "
            span { class: "answer", {tr.get("other-teams")} }
        }
    }
}

/// A form as a property of a component, which only its first value starts, so that any two
/// compare equal.
#[derive(Clone)]
struct Initial(PhaseForm);

impl PartialEq for Initial {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The match format of every phase of `phases`, with the basic fields of its plugin, set on each
/// as soon as it changes and fits.
#[component]
fn MatchFormat(
    initial: Initial,
    phases: Signal<PhasesForm>,
    error: Signal<Option<Text>>,
) -> Element {
    let mut form = use_signal(|| initial.0.clone());
    let answer = |form: &PhaseForm| {
        form.draft()
            .answers()
            .get(PhasePlugins::MATCH_FORMAT)
            .cloned()
    };
    // set on every phase, once the operator changed it and every number typed is taken
    use_effect(move || {
        let edited = form.read().clone();
        let field = edited.match_format_field(Level::Basic);
        let taken = field.is_some_and(|field| field.issues.is_empty()) && edited.view().complete;
        let changed = match phases.peek().match_formats() {
            Some(MatchFormats::Same(shown)) => answer(&shown) != answer(&edited),
            _ => false,
        };
        if taken && changed {
            let set = phases.write().set_match_format(&edited);
            error.set(set.err().map(|refused| refused.text()));
        }
    });
    // what a refusal, or a change of the phases, made of it
    use_effect(move || {
        if let Some(MatchFormats::Same(shown)) = phases.read().match_formats()
            && answer(&shown) != answer(&form.peek())
        {
            form.set(*shown);
        }
    });
    let field = form.read().match_format_field(Level::Basic);
    rsx! {
        if let Some(field) = field {
            Fields { form: EditedForm::new(form), fields: vec![field], disabled: false }
        }
    }
}

/// The phase `form` configures as the basic view shows it: where its entrants come from, its
/// fields, what is wrong with it, and the settings it hides that differ. What it shows is decided
/// as it opens, see [`PhaseForm::basic_fields`]. The ids of its elements name the phase `of`; `dyp`
/// is that of [`CompetitionSettings`].
#[component]
pub(super) fn BasicFieldsOf(form: Signal<PhaseForm>, of: PhaseId, dyp: Option<Dyp>) -> Element {
    let ctx = use_context::<Ctx>();
    let basic = use_hook(|| form.peek().basic_fields());
    use_context_provider(|| OfTemplate(form.peek().of_template()));
    let tr = ctx.translator.read();
    let phase = of;
    let view = form.read().view_basic(basic, dyp);
    let entry = view.entry.clone();
    let name_of = |id: Option<PhaseId>| -> Option<PhaseName> {
        entry
            .choices
            .iter()
            .find(|choice| choice.phase == id)
            .and_then(|choice| choice.name.clone())
    };
    // what each row takes its places of, as it reads: "of Group phase"
    let taken_of: Vec<String> = entry
        .rows
        .iter()
        .map(|row| match name_of(row.of) {
            Some(of) => t!(tr, "basic-of-phase", phase = tr.phase_name(&of)),
            None => tr.get("basic-of-registration"),
        })
        .collect();
    rsx! {
        if basic.sources {
            for (index, (row, taken_of)) in entry.rows.iter().zip(&taken_of).enumerate() {
                p { key: "{index}", class: "basic-source",
                    label {
                        if row.from == "1" {
                            {tr.get("basic-best")}
                        } else {
                            {t!(tr, "basic-places", from = row.from.as_str())}
                        }
                        " "
                        input {
                            r#type: "text",
                            class: "number",
                            inputmode: "numeric",
                            autocomplete: "off",
                            aria_invalid: (row.to_rejected.is_some() || row.issue.is_some())
                                .then_some("true"),
                            aria_describedby: format!(
                                "basic-source-{}-{index}-issues",
                                phase_id_text(phase)
                            ),
                            value: "{row.to}",
                            onchange: move |event| {
                                form.write().enter_place(index, End::To, &event.value());
                            },
                        }
                        " "
                        {taken_of.clone()}
                    }
                    MarkDot {
                        id: format!("basic-source-{}-{index}-mark", phase_id_text(phase)),
                        subject: if row.from == "1" {
                            t!(tr, "basic-source-best", of = taken_of.as_str())
                        } else {
                            t!(
                                tr,
                                "basic-source-places",
                                from = row.from.as_str(),
                                of = taken_of.as_str()
                            )
                        },
                        mark: row.mark.clone(),
                    }
                    span { id: format!("basic-source-{}-{index}-issues", phase_id_text(phase)),
                        for issue in row.to_rejected.iter().chain(&row.issue) {
                            " "
                            span { class: "error", {tr.sentence(issue)} }
                        }
                    }
                }
            }
        }
        Fields {
            form: EditedForm::of_phase(form, phase),
            fields: view.fields,
            disabled: false,
            followed: view.followed,
        }
        Issues {
            id: format!("basic-issues-{}", phase_id_text(phase)),
            issues: view.issues,
        }
        HiddenSettings {
            id: format!("hidden-settings-{}", phase_id_text(phase)),
            hidden: view.hidden,
        }
    }
}
