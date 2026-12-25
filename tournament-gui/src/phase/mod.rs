//! The phase: the form configuring it, generated from the [`FormView`] of a [`PhaseForm`], a
//! summary of how it is played, and the dialog changing it once added.

mod basic;
mod entry;
mod fields;
mod lists;
mod summary;
mod template;

use dioxus::prelude::*;
use tournament_app::{
    error::{EditPhaseError, PhaseDraftError},
    form::{FormView, Hidden, Path, PhaseForm, Section, TemplateForm, by_section},
    i18n::{Arg, Message as _, Text},
    view::{MatchesOf, PhaseName},
};
use tournament_engine::{
    PhaseId, PhasePlugins,
    plugin_factory::schema::Level,
    plugins::phase_format::{Extent, Length},
};

pub use self::{
    basic::BasicView,
    summary::answer,
    template::{BasedOn, HowPlayed, Played, Unadded},
};
use self::{
    entry::Entry,
    fields::{EditedForm, Fields, Issues, OfTemplate},
    summary::Summary,
};
use crate::{
    announcement::Announcement,
    competition::{Ctx, is_repeated},
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    go_to,
    i18n::t,
    icons, level,
    phases::{StartPhaseButton, phase_id_text, sources_text},
    places::Place,
    play::NoPairing,
};

/// The form of a new phase, `form` or else one of its own, and the button adding it; once added,
/// `on_added` runs. With `on_discarded`, a button beside it discards the form, which then runs.
#[component]
pub fn NewPhase(
    form: Option<Signal<PhaseForm>>,
    on_added: Option<EventHandler<()>>,
    on_discarded: Option<EventHandler<()>>,
    /// Whether it is in a dialog, which then offers the choice of the level of its settings,
    /// which the page offers otherwise.
    #[props(default)]
    in_dialog: bool,
) -> Element {
    let ctx = use_context::<Ctx>();
    let created = use_hook(|| match form {
        Some(form) => Ok(form),
        None => ctx
            .session
            .peek()
            .phase_form()
            .map(Signal::new)
            .map_err(|error| error.text()),
    });
    let actions = ctx.actions();
    let tr = ctx.translator.read();
    let form = match created {
        Ok(form) => form,
        Err(error) => {
            return rsx! {
                p { class: "error", {tr.sentence(&error)} }
            };
        }
    };
    rsx! {
        form {
            id: "new-phase",
            onsubmit: move |event| {
                event.prevent_default();
                if !form.read().view().complete {
                    focus_first_issue("new-phase");
                    return;
                }
                if ctx.act(|session| session.add_phase(&form.read())).is_some() {
                    ctx.announce(Announcement::AddedPhase);
                    match on_added {
                        Some(on_added) => on_added.call(()),
                        // the form is gone, and with it what had the focus
                        None => focus_later(&["#start:enabled", "#phase"]),
                    }
                }
            },
            Form { form, disabled: !actions.add_phase, level_choice: in_dialog }
            PhaseScale { of: ScaleOf::Form(form) }
            div { class: "form-actions",
                if let Some(on_discarded) = on_discarded {
                    button {
                        id: "discard-phase",
                        r#type: "button",
                        onclick: move |_| on_discarded.call(()),
                        {tr.get("discard-phase")}
                    }
                }
                button {
                    class: "primary",
                    r#type: "submit",
                    disabled: !actions.add_phase,
                    {tr.get("add-phase")}
                }
            }
        }
    }
}

/// A button opening a dialog with the form of a new phase, for a competition that has started.
#[component]
pub fn AddPhaseDialog() -> Element {
    let ctx = use_context::<Ctx>();
    // while the dialog is open: the form and the form as it opened, or why there is none
    let mut adding = use_signal(|| None::<Result<(Signal<PhaseForm>, PhaseForm), Text>>);
    let discarding = use_discarding();
    let mut close = move || {
        adding.set(None);
        discarding.keep_editing();
    };
    let tr = ctx.translator.read();
    let form = adding
        .read()
        .as_ref()
        .map(|adding| adding.as_ref().map(|(form, _)| *form).map_err(Clone::clone));
    rsx! {
        button {
            class: "quiet add-phase",
            onclick: move |_| {
                let created = ctx.session.peek().phase_form().map_err(|error| error.text());
                adding.set(Some(created.map(|form| (Signal::new(form.clone()), form))));
                focus_later(&["#field-name"]);
            },
            icons::Plus {}
            {tr.get("add-phase")}
        }
        Dialog {
            open: Some(form.is_some()),
            on_open_change: move |open: bool| {
                if !open {
                    let changed = adding.peek().as_ref().is_some_and(|adding| {
                        adding
                            .as_ref()
                            .is_ok_and(|(form, opened)| form.peek().changed_since(opened))
                    });
                    discarding.close_asked(changed, close);
                }
            },
            DialogTitle { {tr.get("add-phase")} }
            DialogDescription { {tr.get("add-phase-description")} }
            match form {
                Some(Ok(form)) => rsx! {
                    div { class: "dialog-form",
                        NewPhase { form, on_added: move |()| close(), in_dialog: true }
                        div { class: "dialog-buttons",
                            button {
                                r#type: "button",
                                onclick: move |_| close(),
                                {tr.get("cancel")}
                            }
                        }
                    }
                },
                Some(Err(error)) => rsx! {
                    p { class: "error", {tr.sentence(&error)} }
                },
                None => rsx! {},
            }
        }
        DiscardChanges { discarding, on_discard: move |()| close() }
    }
}

/// Whether a dialog holding the form of a phase asks if the changes made in it are to be
/// discarded, in a dialog on top of it, see [`DiscardChanges`].
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Discarding {
    asked: Signal<bool>,
}

/// Whether a dialog holding the form of a phase asks if the changes made in it are to be
/// discarded: it does when asked to close (Escape, or a click beside it) with changes made.
pub(super) fn use_discarding() -> Discarding {
    Discarding {
        asked: use_signal(|| false),
    }
}

impl Discarding {
    /// What the dialog with the form does when asked to close: closes by `close` if nothing is
    /// `changed`, else asks whether to discard the changes. While it asks, a request comes from
    /// the question on top (a press or the focus there, outside the form's dialog), which
    /// answers it itself.
    fn close_asked(mut self, changed: bool, close: impl FnOnce()) {
        if *self.asked.peek() {
            return;
        }
        if changed {
            self.asked.set(true);
            // what is safe is what a second Enter does
            focus_later(&["#keep-editing"]);
        } else {
            close();
        }
    }

    /// Asks no more: the question closes, and its dialog hands the focus back to the form.
    fn keep_editing(mut self) {
        if *self.asked.peek() {
            self.asked.set(false);
        }
    }
}

/// The dialog asking, on top of the dialog with the form of a phase, whether to discard the
/// changes made in it, while `discarding` asks: discarding by `on_discard`, else, by its button,
/// Escape or a click beside it, keeping on editing.
#[component]
pub(super) fn DiscardChanges(discarding: Discarding, on_discard: EventHandler<()>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        Dialog {
            role: "alertdialog",
            class: "discard-changes",
            open: Some((discarding.asked)()),
            on_open_change: move |open: bool| {
                if !open {
                    discarding.keep_editing();
                }
            },
            DialogTitle { {tr.get("discard-changes-title")} }
            DialogDescription { {tr.get("discard-changes-description")} }
            div { class: "dialog-buttons",
                button {
                    class: "primary danger",
                    r#type: "button",
                    onclick: move |_| on_discard.call(()),
                    {tr.get("discard-changes")}
                }
                button {
                    id: "keep-editing",
                    r#type: "button",
                    onclick: move |_| discarding.keep_editing(),
                    {tr.get("keep-editing")}
                }
            }
        }
    }
}

/// The phase a [`PhaseScale`] is about.
#[derive(Clone, Copy, PartialEq)]
pub enum ScaleOf {
    /// A phase of the competition.
    Added(PhaseId),
    /// The phase a form configures, which takes places only of phases added.
    Form(Signal<PhaseForm>),
    /// The phase at a position of a template not added yet.
    Template(Signal<TemplateForm>, usize),
}

/// How many rounds and matches the phase `of` takes with the entrants its sources take, as many
/// as there are now, or why it cannot start with them, until it starts. Said as it changes, since
/// it is what a format is chosen by.
#[component]
pub fn PhaseScale(of: ScaleOf) -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let scale_of =
        |form: &PhaseForm, unadded: Option<&TemplateForm>| match session.unfit(form, unadded) {
            Some(unfit) => Some(Err(unfit)),
            None => session.scale(form, unadded).map(Ok),
        };
    let scale = match of {
        ScaleOf::Added(phase) => session
            .competition()
            .phase(&phase)
            .filter(|phase| !phase.is_started())
            .and_then(|_| session.phase_form_to_edit(phase).ok())
            .and_then(|form| scale_of(&form, None)),
        ScaleOf::Form(form) => scale_of(&form.read(), None),
        ScaleOf::Template(template, index) => {
            let template = template.read();
            scale_of(&template.forms()[index], Some(&template))
        }
    };
    drop(session);
    let tr = ctx.translator.read();
    let warning = match &scale {
        Some(Ok(scale)) => scale.warning(),
        _ => None,
    };
    let text = scale.map(|scale| match scale {
        Ok(scale) => {
            let Length {
                rounds,
                matches,
                may_end_early,
            } = scale.length;
            let count = |extent: Extent, [exact, range, up_to]: [&'static str; 3]| {
                tr.text(&if extent.min == extent.max {
                    Text::new(exact).with("count", extent.max)
                } else if may_end_early {
                    Text::new(up_to).with("count", extent.max)
                } else {
                    Text::new(range)
                        .with("least", extent.min)
                        .with("most", extent.max)
                })
            };
            let key = if scale.teams == scale.entrants {
                "phase-scale"
            } else {
                "phase-scale-teams"
            };
            tr.text(
                &Text::new(key)
                    .with("entrants", scale.entrants)
                    .with("teams", scale.teams)
                    .with(
                        "rounds",
                        count(
                            rounds,
                            ["scale-rounds", "scale-rounds-range", "scale-rounds-up-to"],
                        ),
                    )
                    .with(
                        "matches",
                        count(
                            matches,
                            [
                                "scale-matches",
                                "scale-matches-range",
                                "scale-matches-up-to",
                            ],
                        ),
                    ),
            )
        }
        Err(unfit) => tr.sentence(&unfit),
    });
    rsx! {
        p { class: "hint phase-scale", role: "status",
            {text}
            if let Some(warning) = warning {
                " "
                span { class: "warnings", {tr.sentence(&warning)} }
            }
        }
    }
}

/// How the phase `phase` is played, where it takes its entrants from where the competition has
/// several phases, and the buttons changing it and removing it, or undoing its start once started.
#[component]
pub fn PhaseSummary(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let Ok(form) = ctx.session.read().phase_form_to_edit(phase) else {
        return rsx! {};
    };
    let actions = ctx.actions();
    // as far as the level of the settings shows them, or they differ from what they offer
    let view = form.view_told(*ctx.level.read());
    let columns = summary::columns(&ctx.translator.read(), &view);
    let started = ctx
        .session
        .read()
        .competition()
        .phase(&phase)
        .is_some_and(|phase| phase.is_started());
    // before the start more entrants may still be entered, so only the start asks about it
    let may_end_early = started && ctx.session.read().may_end_early(phase);
    rsx! {
        Summary { fields: view.summary(), columns }
        PhaseScale { of: ScaleOf::Added(phase) }
        if may_end_early {
            p { class: "warnings", {ctx.translator.read().get("may-end-early")} }
        }
        NoPairing { phase }
        if actions.edit_phase {
            div { class: "phase-actions",
                EditPhase { phase }
                // a started phase is never removed
                if started {
                    UnstartPhase { phase }
                } else {
                    RemovePhase { phase }
                }
            }
        }
    }
}

/// A phase that has not started: how it is played, where its entrants come from, and once the
/// competition is started the button starting it.
#[component]
pub fn PendingPhase(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let phases = session.phases();
    let started = session.competition().is_started();
    let Some(overview) = phases.iter().find(|overview| overview.id == phase).cloned() else {
        return rsx! {};
    };
    drop(session);
    let tr = ctx.translator.read();
    rsx! {
        div { class: "narrow-page",
            section { class: "card", aria_labelledby: "phase",
                h2 { id: "phase", tabindex: "-1", {tr.phase_name(&overview.name)} }
                p { class: "sources", {sources_text(&tr, &phases, &overview.sources)} }
                PhaseSummary { phase }
                if started {
                    div { class: "start",
                        StartPhaseButton { phase, primary: true }
                    }
                }
            }
        }
    }
}

/// The button editing the phase `phase`, and the dialog it opens: the form of the phase as it is.
#[component]
fn EditPhase(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    // the form while the dialog is open, and the form as it opened: at once with a change the
    // basic view could not make
    let mut editing = use_signal(|| {
        let form = ctx.unadded.take_edited(phase)?;
        let opened = ctx.session.peek().phase_form_to_edit(phase).ok()?;
        Some((Signal::new(form), opened))
    });
    let mut error = use_signal(|| None::<Text>);
    // the later phases the edit would start anew, asked about, and the form it was asked for
    let mut asked = use_signal(|| None::<(Vec<PhaseName>, PhaseForm)>);
    let discarding = use_discarding();
    let mut close = move || {
        editing.set(None);
        discarding.keep_editing();
    };
    let tr = ctx.translator.read();
    let edited = editing.read().as_ref().map(|(form, _)| *form);
    // only while the form is as it was asked for
    let agreeing = asked.read().as_ref().and_then(|(phases, of)| {
        let form = edited?;
        (!form.read().changed_since(of)).then(|| phases.clone())
    });
    let asking = agreeing.is_some();
    let name = ctx.session.read().name_of_phase(phase);
    let several = ctx.session.read().phases().len() > 1;
    rsx! {
        button {
            aria_label: several
                .then(|| {
                    name.as_ref()
                        .map(|name| t!(tr, "edit-phase-named", phase = tr.phase_name(name)))
                })
                .flatten(),
            onclick: move |_| {
                if let Ok(form) = ctx.session.peek().phase_form_to_edit(phase) {
                    error.set(None);
                    asked.set(None);
                    editing.set(Some((Signal::new(form.clone()), form)));
                    // the first field, rather than the first button, what is said about it,
                    // whose text would cover the field
                    focus_later(&["#field-format"]);
                }
            },
            icons::Pencil {}
            {tr.get("edit-phase")}
        }
        Dialog {
            open: Some(edited.is_some()),
            on_open_change: move |open: bool| {
                if !open {
                    let changed = editing
                        .peek()
                        .as_ref()
                        .is_some_and(|(form, opened)| form.peek().changed_since(opened));
                    discarding.close_asked(changed, close);
                }
            },
            DialogTitle { {tr.get("edit-phase-title")} }
            DialogDescription { {tr.get("edit-phase-description")} }
            if let Some(form) = edited {
                form {
                    id: "edit-phase",
                    class: "dialog-form",
                    onsubmit: move |event| {
                        event.prevent_default();
                        if !form.read().view().complete {
                            error.set(None);
                            focus_first_issue("edit-phase");
                            return;
                        }
                        let agreed = agreeing.clone().unwrap_or_default();
                        asked.set(None);
                        let done = ctx.try_act(|session| {
                            session
                                .edit_phase_redrawing(phase, &form.read(), &agreed)
                                .inspect_err(|refused| {
                                    if let EditPhaseError::Redraws(phases) = refused {
                                        asked.set(Some((phases.clone(), form.peek().clone())));
                                    }
                                })
                        });
                        match done {
                            Ok(edited) => {
                                close();
                                if edited {
                                    let results = ctx
                                        .session
                                        .read()
                                        .rounds(MatchesOf::phase(phase))
                                        .iter()
                                        .map(|summary| summary.matches - summary.open)
                                        .sum();
                                    ctx.announce(Announcement::EditedPhase(results));
                                }
                            }
                            Err(refused) => error.set(Some(refused)),
                        }
                    },
                    Form { form, disabled: false, level_choice: true }
                    // next to the buttons, which stay in sight below a long form
                    div { class: "dialog-buttons",
                        p { class: "error", role: "alert",
                            if let Some(error) = error() {
                                {tr.sentence(&error)}
                            }
                        }
                        // the same button, so that it keeps the focus
                        button {
                            class: "primary",
                            r#type: "submit",
                            onclick: move |click| {
                                if asking && is_repeated(&click) {
                                    click.prevent_default();
                                }
                            },
                            if asking {
                                {tr.get("start-again")}
                            } else {
                                {tr.get("save-changes")}
                            }
                        }
                        button {
                            r#type: "button",
                            onclick: move |_| close(),
                            {tr.get("cancel")}
                        }
                    }
                }
            }
        }
        DiscardChanges { discarding, on_discard: move |()| close() }
    }
}

/// The button removing the phase `phase`, without a question, since undo brings it back:
/// `aria-disabled` with the reason while it cannot be removed.
#[component]
fn RemovePhase(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let refusal = ctx
        .session
        .read()
        .remove_phase_refusal(phase)
        .map(|refusal| refusal.text());
    let name = ctx.session.read().name_of_phase(phase);
    let several = ctx.session.read().phases().len() > 1;
    let tr = ctx.translator.read();
    let described = format!("remove-refusal-{}", phase_id_text(phase));
    let disabled = refusal.is_some();
    rsx! {
        button {
            aria_disabled: disabled.then_some("true"),
            aria_describedby: disabled.then(|| described.clone()),
            aria_label: several
                .then(|| {
                    name.as_ref()
                        .map(|name| t!(tr, "remove-phase-named", phase = tr.phase_name(name)))
                })
                .flatten(),
            onclick: move |_| {
                if disabled {
                    return;
                }
                if ctx.act(|session| session.remove_phase(phase)).is_some() {
                    ctx.announce(Announcement::RemovedPhase);
                    focus_later(&["#phases", "#phase"]);
                }
            },
            icons::Trash {}
            {tr.get("remove-phase")}
        }
        if let Some(refusal) = &refusal {
            " "
            span { id: "{described}", class: "hint", {tr.sentence(refusal)} }
        }
    }
}

/// The button undoing the start of the phase `phase`: `aria-disabled` with the reason while it
/// cannot be undone. A phase taking its entrants from the registration started with the
/// competition, so undoing its start takes the competition back to its setup, which is asked
/// about first; the start of a later phase is undone without a question, since starting it again
/// brings it back.
#[component]
fn UnstartPhase(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let mut asking = use_signal(|| false);
    let session = ctx.session.read();
    let refusal = session
        .unstart_phase_refusal(phase)
        .map(|refusal| refusal.text());
    let phases = session.phases();
    let Some(overview) = phases.iter().find(|overview| overview.id == phase) else {
        return rsx! {};
    };
    let name = overview.name.clone();
    let with_competition = overview.sources.iter().all(|source| source.phase.is_none());
    let several = phases.len() > 1;
    drop(session);
    let tr = ctx.translator.read();
    let label = several.then(|| t!(tr, "undo-start-named", phase = tr.phase_name(&name)));
    let described = format!("unstart-refusal-{}", phase_id_text(phase));
    let disabled = refusal.is_some();
    let unstart = move || {
        if ctx.act(|session| session.unstart_phase(phase)).is_some() {
            if with_competition {
                // back in the setup, whose checklist the overview is
                go_to(&ctx.fragment(Place::Overview));
                ctx.announce(Announcement::Unstarted);
                focus_later(&["#get-ready"]);
            } else {
                ctx.announce(Announcement::UnstartedPhase(name.clone()));
                focus_later(&["#phase"]);
            }
        }
    };
    let unstart_asked = unstart.clone();
    rsx! {
        button {
            aria_disabled: disabled.then_some("true"),
            aria_describedby: disabled.then(|| described.clone()),
            aria_label: label,
            onclick: move |_| {
                if disabled {
                    return;
                }
                if with_competition {
                    asking.set(true);
                } else {
                    unstart();
                }
            },
            icons::Undo {}
            {tr.get("undo-start")}
        }
        if let Some(refusal) = &refusal {
            " "
            span { id: "{described}", class: "hint", {tr.sentence(refusal)} }
        }
        Dialog {
            open: Some(asking()),
            on_open_change: move |open: bool| asking.set(open),
            DialogTitle { {tr.get("undo-start-title")} }
            DialogDescription { {tr.get("unstart-description")} }
            div { class: "dialog-buttons",
                button {
                    class: "primary",
                    onclick: move |_| {
                        asking.set(false);
                        unstart_asked();
                    },
                    {tr.get("undo-start")}
                }
                button { onclick: move |_| asking.set(false), {tr.get("cancel")} }
            }
        }
    }
}

/// The fields of `form` at the level the operator chose, which they change unless `disabled`,
/// with what is wrong with the answers as a whole, and the choice of the level if `level_choice`.
/// The ids of its elements name the phase `of`, where several forms show at once.
#[component]
pub(super) fn Form(
    form: Signal<PhaseForm>,
    disabled: bool,
    level_choice: bool,
    #[props(default)] of: Option<PhaseId>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let edited = match of {
        Some(phase) => EditedForm::of_phase(form, phase),
        None => EditedForm::new(form),
    };
    use_context_provider(|| OfTemplate(form.peek().of_template()));
    let tr = ctx.translator.read();
    let mut update_error = use_signal(|| None::<Text>);
    let FormView {
        fields,
        issues,
        hidden_issues,
        entry,
        outdated,
        hidden,
        followed,
        ..
    } = form.read().view_at(*ctx.level.read());
    // the sections with a field shown, and who plays always, with the name and the sources
    let mut sections: Vec<_> = by_section(fields)
        .into_iter()
        .filter(|(section, fields)| *section == Section::WhoPlays || !fields.is_empty())
        .map(|(section, fields)| (section, fields, None))
        .collect();
    if let Some(followed) = followed {
        let at = followed.at.as_ref().and_then(|at| {
            sections
                .iter()
                .position(|(_, fields, _)| fields.iter().any(|field| field.path == *at))
        });
        if let Some((_, _, said)) = at
            .or(sections.len().checked_sub(1))
            .and_then(|index| sections.get_mut(index))
        {
            *said = Some(followed);
        }
    }
    let outdated = (!outdated.is_empty()).then(|| {
        t!(
            tr,
            "outdated-plugins",
            plugins = Arg::Plugins(
                outdated
                    .iter()
                    .map(|plugin| (plugin.id, plugin.label))
                    .collect()
            )
        )
    });
    rsx! {
        div { class: "phase-form",
            if level_choice {
                LevelChoice {}
            }
            if let Some(outdated) = outdated {
                div { class: "notice",
                    p { id: edited.element("outdated-plugins"), "{outdated}" }
                    button {
                        r#type: "button",
                        disabled,
                        aria_describedby: edited.element("outdated-plugins"),
                        onclick: move |_| update_error.set(update(form)),
                        {tr.get("update-plugins")}
                    }
                    if let Some(error) = update_error() {
                        Issues { id: edited.element("update-issues"), issues: vec![error] }
                    }
                }
            }
            // what followed the last change is said in the section of the field changed, or else
            // below the last
            for (section , fields , followed) in sections {
                section {
                    key: "{section.message()}",
                    class: "form-section",
                    aria_labelledby: edited.element(section.message()),
                    h3 { id: edited.element(section.message()), {tr.get(section.message())} }
                    if section == Section::WhoPlays {
                        Entry { edited, entry: entry.clone(), disabled }
                    }
                    Fields {
                        form: edited,
                        fields,
                        disabled,
                        followed,
                    }
                }
            }
            HiddenSettings { id: edited.element("hidden-settings"), hidden }
            Issues { id: edited.element("phase-issues"), issues }
            // several forms shown at once say it once, below them all
            if of.is_none() {
                HiddenIssues { level: hidden_issues }
            }
        }
    }
}

/// The choice of how many settings of a phase the forms and the setup show, which every form of
/// the competition follows.
#[component]
pub fn LevelChoice() -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let chosen = *ctx.level.read();
    rsx! {
        // a track of the levels, the chosen one raised on it, which needs no words on the
        // screen to say what it chooses
        fieldset { class: "levels",
            legend { class: "visually-hidden", {tr.get("levels")} }
            span { class: "level-track",
                for option in level::ALL {
                    label { key: "{level::message(option)}",
                        input {
                            r#type: "radio",
                            name: "level",
                            value: level::message(option),
                            checked: option == chosen,
                            onchange: move |_| ctx.choose_level(option),
                        }
                        {tr.get(level::message(option))}
                    }
                }
            }
        }
    }
}

/// Updates the plugins of `form` to their latest versions and moves the focus from the button,
/// which goes with the notice, to the format; or else why not.
fn update(mut form: Signal<PhaseForm>) -> Option<Text> {
    let Err(error) = form.write().update_plugins() else {
        let format = fields::id(&Path::ROOT.field(PhasePlugins::FORMAT));
        let selectors = [format!("#edit-phase #{format}"), format!("#{format}")];
        focus_later(&selectors.each_ref().map(String::as_str));
        return None;
    };
    Some(PhaseDraftError::Configuration(error).text())
}

/// The selector of what says what is wrong in the form whose element has the id `form`: a field
/// marked as invalid, a list of issues, or the link to those the level hides.
fn issues_of(form: &str) -> String {
    format!("#{form} :is([aria-invalid=true], .issues, .hidden-issues button)")
}

/// Moves the focus to the first thing that says what is wrong in the form whose element has the id
/// `form`, scrolled into the middle of the screen, so that the operator sees and hears what keeps
/// the phase from being played.
pub(super) fn focus_first_issue(form: &str) {
    let issues = issues_of(form);
    _ = document::eval(&format!(
        r##"
        const issue = document.querySelector("{issues}");
        issue?.scrollIntoView({{ block: "center" }});
        issue?.focus({{ preventScroll: true }});
        "##
    ));
}

/// The hint that `hidden` settings differ from the template or from the defaults, naming the level
/// showing them, if any do.
#[component]
pub(crate) fn HiddenSettings(id: String, hidden: Hidden) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let level = level_name(hidden.shown_at);
    let baseline = if hidden.of_template {
        "template"
    } else {
        "defaults"
    };
    let text = t!(
        tr,
        "hidden-settings",
        count = hidden.count,
        level = level,
        baseline = baseline,
    );
    rsx! {
        if hidden.count > 0 {
            p { class: "hint hidden-settings", id, {text} }
        }
    }
}

/// That there are errors in settings the level shown hides, which `level` shows, if there are any,
/// without naming them: a link showing that level, which moves the focus to the first of them;
/// `on_show` runs before.
#[component]
pub(super) fn HiddenIssues(level: Option<Level>, on_show: Option<EventHandler<()>>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let Some(level) = level else {
        return rsx! {};
    };
    rsx! {
        p { class: "error hidden-issues",
            button {
                class: "text-link",
                r#type: "button",
                onclick: move |_| {
                    if let Some(on_show) = on_show {
                        on_show.call(());
                    }
                    ctx.choose_level(level);
                    // a dialog lies above the forms of the page
                    let forms = ["edit-phase", "new-template", "new-phase"].map(issues_of);
                    focus_later(&forms.each_ref().map(String::as_str));
                },
                {t!(tr, "hidden-issues", level = level_name(level))}
            }
        }
    }
}

/// How the messages name `level`, one hiding settings from a lower one.
fn level_name(level: Level) -> &'static str {
    match level {
        Level::Expert => "expert",
        _ => "advanced",
    }
}
