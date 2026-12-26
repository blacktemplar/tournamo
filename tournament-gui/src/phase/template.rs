//! How a competition without phases is played: by a template, whose phases are changed before
//! they are added, as a phase of its own is, or by phases of its own, configured one by one at the
//! advanced level.

use dioxus::prelude::*;
use tournament_app::{
    form::{PhaseForm, TemplateForm},
    i18n::{Message as _, PluginText, capitalized, sentence},
    session::Session,
};
use tournament_engine::{PhaseId, plugin_factory::schema::Level};

use super::{
    Form, HiddenIssues, NewPhase, PhaseScale, ScaleOf,
    basic::{BasicFieldsOf, CompetitionSettings, Phases},
    focus_first_issue,
};
use crate::{
    announcement::Announcement,
    competition::Ctx,
    focus::focus_later,
    i18n::{collation_key, t},
};

/// How the competition is played: by a template or own phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Played {
    /// By the template of this id.
    Template(&'static str),
    OwnPhases,
}

/// What is set up of how the competition is played but not added yet, kept while the operator
/// looks at another place before the start: the choice of [`HowPlayed`] and the form of the phase
/// or the phases of the template chosen there, and the form of a further phase.
#[derive(Clone, Copy)]
pub struct Unadded {
    chosen: Signal<Option<Played>>,
    phase: Signal<Option<Signal<PhaseForm>>>,
    template: Signal<Option<(&'static str, Signal<TemplateForm>)>>,
    further: Signal<Option<Signal<PhaseForm>>>,
    /// A phase already added with a change of it the basic view could not make, until its dialog
    /// opens with that.
    edited: Signal<Option<(PhaseId, PhaseForm)>>,
    /// The scope owning the forms, that of the screen of the competition.
    owner: ScopeId,
}

impl Unadded {
    /// Nothing set up yet, kept as long as the scope it is made in, that of the screen of the
    /// competition.
    pub fn new() -> Self {
        Self {
            chosen: Signal::new(None),
            phase: Signal::new(None),
            template: Signal::new(None),
            further: Signal::new(None),
            edited: Signal::new(None),
            owner: dioxus::core::current_scope_id(),
        }
    }

    /// `value`, kept as long as this.
    fn keep<T: 'static>(&self, value: T) -> Signal<T> {
        Signal::new_in_scope(value, self.owner)
    }

    /// The form of a further phase, while it is open.
    pub fn further(&self) -> Option<Signal<PhaseForm>> {
        *self.further.read()
    }

    /// Opens the form of a further phase, `form`.
    pub fn open_further(&self, form: PhaseForm) {
        let mut further = self.further;
        further.set(Some(self.keep(form)));
    }

    /// Closes the form of a further phase, e.g. once it is added.
    pub fn close_further(&self) {
        let mut further = self.further;
        further.set(None);
    }

    /// Has the dialog editing the phase `phase`, once it is shown, open with `form`.
    pub(super) fn keep_edited(&self, phase: PhaseId, form: PhaseForm) {
        let mut edited = self.edited;
        edited.set(Some((phase, form)));
    }

    /// The form the dialog editing the phase `phase` is to open with, if any, only once.
    pub(super) fn take_edited(&self, phase: PhaseId) -> Option<PhaseForm> {
        let mut edited = self.edited;
        let kept = matches!(&*edited.peek(), Some((of, _)) if *of == phase);
        kept.then(|| edited.take()).flatten().map(|(_, form)| form)
    }

    /// How the competition is played as [`HowPlayed`] shows it: as chosen there, else by own
    /// phases where the adding of a phase was undone, whose form then comes back.
    pub fn shown(&self, session: &Session) -> Option<Played> {
        (*self.chosen.read()).or_else(|| session.has_undone_phase().then_some(Played::OwnPhases))
    }

    /// Forgets how the competition is played, once the phases chosen are added.
    fn added(&self) {
        let (mut chosen, mut phase, mut template) = (self.chosen, self.phase, self.template);
        chosen.set(None);
        phase.set(None);
        template.set(None);
    }
}

/// The choice of how the competition is played, templates first, in the order of their labels in
/// the language shown, and own phases last, none chosen at first unless a phase added by hand was
/// undone, and below it the phases of the template chosen, or the form of a phase. Choosing own
/// phases shows the advanced settings, which setting up phases by hand needs.
#[component]
pub fn HowPlayed() -> Element {
    let ctx = use_context::<Ctx>();
    let unadded = ctx.unadded;
    let mut chosen = unadded.chosen;
    let shown = unadded.shown(&ctx.session.peek());
    let tr = ctx.translator.read();
    let mut templates: Vec<_> = Session::templates()
        .into_iter()
        .map(|template| {
            let label = capitalized(&tr.plugin(template.id, PluginText::Label, template.label));
            (label, template)
        })
        .collect();
    templates.sort_by_cached_key(|(label, _)| collation_key(label));
    rsx! {
        fieldset { class: "how-played",
            legend { {tr.get("how-played")} }
            for (label , template) in templates {
                div { key: "{template.id}", class: "choice",
                    label {
                        input {
                            r#type: "radio",
                            name: "how-played",
                            id: "template-{template.id.replace(\"::\", \"-\")}",
                            checked: shown == Some(Played::Template(template.id)),
                            aria_describedby: template
                                .description
                                .is_some()
                                .then(|| format!("about-{}", template.id.replace("::", "-"))),
                            onchange: move |_| chosen.set(Some(Played::Template(template.id))),
                        }
                        " "
                        {label}
                    }
                    if let Some(description) = template.description {
                        p {
                            class: "hint",
                            id: "about-{template.id.replace(\"::\", \"-\")}",
                            {
                                sentence(
                                    &tr.plugin(template.id, PluginText::Description, description),
                                )
                            }
                        }
                    }
                }
            }
            div { class: "choice",
                label {
                    input {
                        r#type: "radio",
                        name: "how-played",
                        id: "own-phases",
                        checked: shown == Some(Played::OwnPhases),
                        onchange: move |_| {
                            chosen.set(Some(Played::OwnPhases));
                            if *ctx.level.peek() < Level::Advanced {
                                ctx.choose_level(Level::Advanced);
                            }
                        },
                    }
                    " "
                    {tr.get("own-phases")}
                }
            }
        }
        match shown {
            None => rsx! {},
            Some(Played::OwnPhases) => rsx! {
                OwnPhase {}
            },
            Some(Played::Template(id)) => rsx! {
                TemplateSetup { key: "{id}", id }
            },
        }
    }
}

/// The form of the first phase, set up by hand, kept while the operator looks elsewhere.
#[component]
fn OwnPhase() -> Element {
    let ctx = use_context::<Ctx>();
    let unadded = ctx.unadded;
    let kept = *unadded.phase.peek();
    let created = use_hook(|| match kept {
        Some(form) => Ok(form),
        None => ctx
            .session
            .peek()
            .phase_form()
            .map(|form| {
                let form = unadded.keep(form);
                let mut phase = unadded.phase;
                phase.set(Some(form));
                form
            })
            .map_err(|error| error.text()),
    });
    match created {
        Ok(form) => rsx! {
            NewPhase {
                form,
                on_added: move |()| {
                    unadded.added();
                    // the form is gone, and with it what had the focus
                    focus_later(&["#start:enabled", "#phase"]);
                },
            }
        },
        Err(error) => rsx! {
            p { class: "error", {ctx.translator.read().sentence(&error)} }
        },
    }
}

/// The phases of the template `id`, each changed as an added phase is, at the level shown, and
/// the button adding them as they stand; kept while the operator looks elsewhere.
#[component]
fn TemplateSetup(id: &'static str) -> Element {
    let ctx = use_context::<Ctx>();
    let unadded = ctx.unadded;
    let kept = *unadded.template.peek();
    let created = use_hook(|| match kept {
        Some((kept, form)) if kept == id => {
            // before the forms below take their copies
            follow_entrants(form, ctx.session.peek().competition().entrants().len());
            Ok(form)
        }
        _ => ctx
            .session
            .peek()
            .template_form(id, &ctx.translator.peek())
            .map(|form| {
                let form = unadded.keep(form);
                let mut template = unadded.template;
                template.set(Some((id, form)));
                form
            })
            .map_err(|error| error.text()),
    });
    let actions = ctx.actions();
    let tr = ctx.translator.read();
    let template = match created {
        Ok(template) => template,
        Err(why) => {
            return rsx! {
                p { class: "error", {tr.sentence(&why)} }
            };
        }
    };
    // an undo, or another tab, may change them while the forms are shown
    use_effect(move || {
        follow_entrants(template, ctx.session.read().competition().entrants().len());
    });
    let basic = *ctx.level.read() == Level::Basic;
    let ids = template.read().ids().to_vec();
    let disabled = !actions.add_phase;
    rsx! {
        div { id: "new-template",
            h3 { id: "template-phases", {tr.get("template-phases")} }
            p { class: "hint", {tr.get("template-refined")} }
            if basic {
                CompetitionSettings { phases: Phases::Template(template), disabled }
            }
            ol {
                class: if basic { "phases numbered basic" } else { "phases numbered" },
                aria_labelledby: "template-phases",
                for (index , id) in ids.iter().enumerate() {
                    li { key: "{id:?}",
                        TemplatePhase {
                            template,
                            index,
                            basic,
                            disabled,
                        }
                    }
                }
            }
            HiddenIssues { level: template.read().hidden_issues(*ctx.level.read()) }
            div { class: "form-actions",
                button {
                    id: "add-template-phases",
                    class: "primary",
                    r#type: "button",
                    disabled,
                    onclick: move |_| {
                        if !template.peek().complete() {
                            focus_first_issue("new-template");
                            return;
                        }
                        if let Some(ids) = ctx
                            .act(|session| session.add_template_form(&template.peek()))
                        {
                            ctx.announce(Announcement::AddedPhases(ids.len()));
                            unadded.added();
                            // the choice is gone, and with it what had the focus
                            focus_later(&["#start:enabled", "#phase"]);
                        }
                    },
                    {tr.get("add-phases")}
                }
            }
        }
    }
}

/// Proposes the phases of `template` for `entrants` entrants, unless it does.
fn follow_entrants(mut template: Signal<TemplateForm>, entrants: usize) {
    if template.peek().entrants() != entrants {
        template.write().set_entrants(entrants);
    }
}

/// The phase at `index` of `template`: in the basic view's layout if `basic`, else its whole form
/// at the level shown. It edits a copy of its form, which
/// it hands back to the template after every change, and takes anew once the other forms change
/// it (see [`TemplateForm::revision`]).
#[component]
fn TemplatePhase(
    template: Signal<TemplateForm>,
    index: usize,
    basic: bool,
    disabled: bool,
) -> Element {
    let ctx = use_context::<Ctx>();
    let mut form = use_signal(|| template.peek().forms()[index].clone());
    let mut seen = use_signal(|| template.peek().revision(index));
    use_effect(move || {
        let edited = form.read().clone();
        template.write().replace(index, edited);
    });
    use_effect(move || {
        let template = template.read();
        let revision = template.revision(index);
        if revision != *seen.peek() {
            seen.set(revision);
            form.set(template.forms()[index].clone());
        }
    });
    let tr = ctx.translator.read();
    let name = template.read().name(index);
    let id = template.read().ids()[index];
    rsx! {
        h4 { {tr.phase_name(&name)} }
        if basic {
            BasicFieldsOf { form, of: id, dyp: template.read().dyp(), disabled }
        } else {
            Form {
                form,
                disabled,
                level_choice: false,
                of: id,
            }
        }
        PhaseScale { of: ScaleOf::Template(template, index) }
    }
}

/// The template the phases were added by, with the phases added besides and those of it removed,
/// if they were added by one.
#[component]
pub fn BasedOn() -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let Some(based_on) = ctx.session.read().based_on(&tr) else {
        return rsx! {};
    };
    let template = capitalized(&tr.plugin(
        based_on.template.id,
        PluginText::Label,
        based_on.template.label,
    ));
    let added = based_on
        .added
        .iter()
        .map(|name| tr.phase_name(name))
        .collect::<Vec<_>>()
        .join(", ");
    let removed = based_on
        .removed
        .iter()
        .map(|phase| match &phase.name {
            Some(name) => name.clone(),
            None => t!(tr, "template-phase-number", number = phase.number),
        })
        .collect::<Vec<_>>()
        .join(", ");
    rsx! {
        p { id: "based-on", {t!(tr, "based-on", template = template)} }
        if !added.is_empty() {
            p { class: "hint", id: "added-to-template",
                {t!(tr, "added-to-template", phases = added)}
            }
        }
        if !removed.is_empty() {
            p { class: "hint", id: "removed-from-template",
                {t!(tr, "removed-from-template", phases = removed)}
            }
        }
    }
}
