//! How a competition is played, before its start: the form of all its phases, with the settings of
//! the whole competition, whose phases count once saved, and else a summary of them to read.

use dioxus::prelude::*;
use tournament_app::{form::PhasesForm, i18n::Message as _, session::Session};
use tournament_engine::{PhaseId, plugin_factory::schema::Level};

use super::{
    BasedOn, Form, HiddenIssues, PhaseAnswers, PhaseScale, RemoveButton, ScaleOf,
    basic::{BasicFieldsOf, CompetitionAnswers, CompetitionSettings},
    fields::{MarkDot, OfTemplate},
    focus_first_issue,
};
use crate::{
    announcement::Announcement,
    competition::{Ctx, is_repeated},
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    i18n::t,
    icons,
    leaving::Way,
    phases::{phase_id_text, sources_text},
};

/// How the competition is played: by a template or own phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Played {
    /// By the template of this id.
    Template(&'static str),
    OwnPhases,
}

/// The form of all phases before the start, while it is open; it goes with the page showing it.
/// Only the tab changing the competition opens it.
#[derive(Clone, Copy)]
pub struct SetUp {
    open: Signal<Option<Open>>,
    /// The scope owning the forms, that of the page.
    owner: ScopeId,
}

/// The form of all phases, open.
#[derive(Clone, Copy, PartialEq)]
pub struct Open {
    /// How the competition is played as chosen for the phases of the form; `None` for those it had.
    pub played: Option<Played>,
    form: Signal<PhasesForm>,
    /// The form as it opened.
    opened: Signal<PhasesForm>,
    /// The phases the competition has, as a form of them says it.
    saved: Signal<PhasesForm>,
}

impl Open {
    /// Whether the choice of how the competition is played shows above the form: while it has no
    /// phase, or those of a choice.
    pub fn is_choosing(&self) -> bool {
        self.played.is_some() || self.form.read().ids().is_empty()
    }

    /// Whether the form holds changes made since it opened, which another choice of how the
    /// competition is played would drop: none where every phase was removed.
    pub(super) fn is_edited(&self) -> bool {
        let form = self.form.peek();
        !form.ids().is_empty() && form.changed_since(&self.opened.peek())
    }
}

impl SetUp {
    /// No form open; one opened is kept as long as the scope this is made in, that of the page
    /// showing it.
    pub fn new() -> Self {
        Self {
            open: Signal::new(None),
            owner: dioxus::core::current_scope_id(),
        }
    }

    /// The form, while it is open.
    pub fn open(&self) -> Option<Open> {
        *self.open.read()
    }

    /// Closes the form, and with it what is not saved.
    fn close(mut self) {
        self.open.set(None);
    }

    /// Opens `form`, of the phases `played` chose, or else of those `session` has.
    fn show(mut self, session: &Session, played: Option<Played>, form: PhasesForm) {
        self.open.set(Some(Open {
            played,
            opened: Signal::new_in_scope(form.clone(), self.owner),
            form: Signal::new_in_scope(form, self.owner),
            saved: Signal::new_in_scope(session.phases_form(), self.owner),
        }));
    }
}

/// Opens the form of the phases of `played`, in place of those of the form open, if any. Own phases
/// show the advanced settings, which setting up phases by hand needs.
pub(super) fn choose(ctx: Ctx, set_up: SetUp, played: Played) {
    let form = match played {
        Played::Template(id) => {
            ctx.act(|session| session.template_form(id, &ctx.translator.peek()))
        }
        Played::OwnPhases => {
            show_advanced(ctx);
            ctx.act(|session| session.own_phases_form())
        }
    };
    if let Some(form) = form {
        set_up.show(&ctx.session.peek(), Some(played), form);
    }
}

/// Shows the advanced settings, unless the level shows them already: a phase set up by hand needs
/// its name and sources.
fn show_advanced(ctx: Ctx) {
    if *ctx.level.peek() < Level::Advanced {
        ctx.choose_level(Level::Advanced);
    }
}

/// The form `open` of all phases: the settings of the whole competition at the basic level, each
/// phase at the level shown, a button adding one, and those saving the phases as they stand and
/// closing the form. While it says anything that is not saved, closing it or leaving the page asks
/// first, see [`UnsavedChanges`].
#[component]
pub fn PhasesSetUp(open: Open) -> Element {
    let ctx = use_context::<Ctx>();
    let set_up = use_context::<SetUp>();
    let Open {
        played,
        mut form,
        saved,
        ..
    } = open;
    // a template or own phases just chosen count as a change
    let changed = use_memo(move || form.read().changed_since(&saved.read()));
    use_effect(move || ctx.leaving.set_unsaved(changed()));
    use_drop(move || ctx.leaving.set_unsaved(false));
    // Undo and Redo, which wait while there are changes, may change the phases under the form
    use_effect(move || {
        if ctx
            .session
            .read()
            .phases_form()
            .changed_since(&saved.peek())
        {
            set_up.close();
        }
    });
    let discard = move || {
        set_up.close();
        focus_later(&["#edit-phases", ".how-played input"]);
    };
    // saves the phases, which closes the form, and returns whether they are saved
    let save = move || {
        let Some(changed) = ctx.act(|session| session.save_phases(&form.peek())) else {
            return false;
        };
        if changed {
            ctx.announce(Announcement::SavedPhases(form.peek().ids().len()));
        }
        set_up.close();
        // the form is gone, and with it what had the focus
        focus_later(&["#start:enabled", "#phase"]);
        true
    };
    let level = *ctx.level.read();
    let basic = level == Level::Basic;
    let ids = form.read().ids();
    // the only phase of a choice goes with the choice
    let removable = ids.len() > 1 || played.is_none();
    let tr = ctx.translator.read();
    rsx! {
        div { id: "phases-form",
            if basic && !ids.is_empty() {
                CompetitionSettings { phases: form }
            }
            ol {
                class: if basic { "phases numbered basic" } else { "phases numbered" },
                aria_labelledby: "phase",
                for id in ids.iter().copied() {
                    li { key: "{id:?}",
                        PhaseSetUp {
                            phases: form,
                            id,
                            basic,
                            removable,
                        }
                    }
                }
            }
            if !ids.is_empty() {
                HiddenIssues { level: form.read().hidden_issues(level) }
                button {
                    id: "add-phase",
                    r#type: "button",
                    onclick: move |_| {
                        let added = form.write().add();
                        if ctx.act(|_| added).is_none() {
                            return;
                        }
                        show_advanced(ctx);
                        if let Some(id) = form.peek().ids().last() {
                            focus_later(&[&format!("#{}-field-name", phase_id_text(*id))]);
                        }
                    },
                    icons::Plus {}
                    {tr.get("add-phase")}
                }
            }
            div { class: "form-actions",
                button {
                    id: "cancel-phases",
                    r#type: "button",
                    onclick: move |_| {
                        if ctx.leaving.unsaved() {
                            ctx.leaving.ask(Way::Closing);
                        } else {
                            discard();
                        }
                    },
                    {tr.get("cancel")}
                }
                button {
                    id: "save-phases",
                    class: "primary",
                    r#type: "button",
                    onclick: move |_| {
                        if !form.peek().complete() {
                            focus_first_issue("phases-form");
                            return;
                        }
                        save();
                    },
                    {tr.get("save-phases")}
                }
            }
        }
        UnsavedChanges { phases: form, save, discard }
    }
}

/// The question whether to save the changes made in the form of `phases` before it is left, while
/// [`Leaving`](crate::leaving::Leaving) asks it: saving them by `save`, which returns whether it
/// did, or discarding them, then going on to where the operator was going, or else, also by Escape
/// or a click beside it, keeping on editing. Saving is not offered while the phases cannot be.
#[component]
fn UnsavedChanges(
    phases: Signal<PhasesForm>,
    save: Callback<(), bool>,
    discard: Callback<()>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let leaving = ctx.leaving;
    let asked = leaving.asked().is_some();
    use_effect(move || {
        if leaving.asked().is_some() {
            // what is safe is what a second Enter does
            focus_later(&["#keep-editing"]);
        }
    });
    let complete = use_memo(move || phases.read().complete());
    // the form is closed, and what it focused instead goes with this page where that is left
    let leave = move || {
        if let Some(Way::Steps(_)) = leaving.leave() {
            focus_later(&["main"]);
        }
    };
    let tr = ctx.translator.read();
    rsx! {
        Dialog {
            role: "alertdialog",
            class: "discard-changes",
            open: Some(asked),
            on_open_change: move |open: bool| {
                if !open {
                    leaving.stay();
                }
            },
            DialogTitle { {tr.get("unsaved-changes-title")} }
            DialogDescription {
                if complete() {
                    {tr.get("unsaved-changes-description")}
                } else {
                    {tr.get("unsaved-changes-conflict")}
                }
            }
            div { class: "dialog-buttons",
                if complete() {
                    button {
                        class: "primary",
                        r#type: "button",
                        onclick: move |click| {
                            if is_repeated(&click) {
                                return;
                            }
                            if save.call(()) {
                                leave();
                            } else {
                                // why it is refused shows above the form
                                leaving.stay();
                            }
                        },
                        {tr.get("save-phases")}
                    }
                }
                button {
                    r#type: "button",
                    onclick: move |click| {
                        if is_repeated(&click) {
                            return;
                        }
                        discard.call(());
                        leave();
                    },
                    {tr.get("discard-changes")}
                }
                button {
                    id: "keep-editing",
                    r#type: "button",
                    onclick: move |_| leaving.stay(),
                    {tr.get("keep-editing")}
                }
            }
        }
    }
}

/// The phase `id` of `phases`: in the basic view's layout if `basic`, else its whole form at the
/// level shown, and a button removing it if `removable`. It edits a copy of its form, which it
/// hands back to `phases` after every change, and takes anew once the other forms change it (see
/// [`PhasesForm::revision`]).
#[component]
fn PhaseSetUp(phases: Signal<PhasesForm>, id: PhaseId, basic: bool, removable: bool) -> Element {
    let ctx = use_context::<Ctx>();
    // the place of the phase among those there are, which a phase removed before it moves
    let index_in = move |phases: &PhasesForm| phases.ids().iter().position(|other| *other == id);
    let at = index_in(&phases.read());
    let mut form = use_signal(|| {
        let phases = phases.peek();
        let index = index_in(&phases).expect("a phase is shown while it is one of the form");
        phases.form(index).clone()
    });
    let mut seen = use_signal(|| at.map(|index| phases.peek().revision(index)));
    use_effect(move || {
        let edited = form.read().clone();
        let index = index_in(&phases.peek());
        if let Some(index) = index {
            phases.write().replace(index, edited);
        }
    });
    use_effect(move || {
        let phases = phases.read();
        let Some(index) = index_in(&phases) else {
            return;
        };
        let revision = Some(phases.revision(index));
        if revision != *seen.peek() {
            seen.set(revision);
            form.set(phases.form(index).clone());
        }
    });
    let Some(index) = at else {
        return rsx! {};
    };
    let refusal = phases
        .read()
        .remove_refusal(index)
        .map(|refusal| refusal.text());
    let tr = ctx.translator.read();
    let name = tr.phase_name(&phases.read().name(index));
    rsx! {
        h3 { "{name}" }
        if basic {
            BasicFieldsOf { form, of: id, dyp: phases.read().dyp() }
        } else {
            Form {
                form,
                disabled: false,
                level_choice: false,
                of: id,
            }
        }
        PhaseScale { of: ScaleOf::SetUp(phases, index) }
        if removable {
            div { class: "phase-actions",
                RemoveButton {
                    phase: id,
                    name: Some(name),
                    refusal,
                    on_remove: move |()| {
                        let index = index_in(&phases.peek());
                        // refused before, by the button
                        if let Some(index) = index && phases.write().remove(index).is_ok() {
                            focus_later(&["#phases-form #add-phase", ".how-played input"]);
                        }
                    },
                }
            }
        }
    }
}

/// How the phases of the competition are played, as saved, to read, marked where that differs from
/// their template: at the basic level what the form sets for all of them once above them. Below
/// them the button opening the form of all of them.
#[component]
pub fn PhasesSummary() -> Element {
    let ctx = use_context::<Ctx>();
    let set_up = use_context::<SetUp>();
    let phases = ctx.session.read().phases();
    let several = phases.len() > 1;
    let form = ctx.session.read().phases_form();
    let level = *ctx.level.read();
    let tr = ctx.translator.read();
    rsx! {
        BasedOn {}
        if level == Level::Basic {
            CompetitionAnswers {}
        }
        ol {
            id: "phases",
            class: if several { "phases numbered" } else { "phases" },
            tabindex: "-1",
            for (index , phase) in phases.iter().enumerate() {
                li { key: "{phase.id:?}",
                    if several {
                        h3 { {tr.phase_name(&phase.name)} }
                        p { class: "sources",
                            span { class: "from",
                                {sources_text(&tr, &phases, &phase.sources)}
                            }
                            EntryMarks { phase: phase.id }
                        }
                    }
                    PhaseAnswers {
                        phase: phase.id,
                        view: form.view_told(index, level),
                        marked: form.form(index).of_template(),
                    }
                }
            }
        }
        if ctx.actions().edit_phase {
            button {
                id: "edit-phases",
                onclick: move |_| {
                    let session = ctx.session.peek();
                    set_up.show(&session, None, session.phases_form());
                    // the form starts right below it
                    focus_later(&["#phase"]);
                },
                icons::Pencil {}
                {tr.get("edit-phases")}
            }
        }
    }
}

/// The marks saying how the name and the sources of the phase `phase` differ from those of its
/// template, if it is of one.
#[component]
fn EntryMarks(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    use_context_provider(|| OfTemplate(true));
    let Ok(form) = ctx.session.read().phase_form_to_edit(phase) else {
        return rsx! {};
    };
    let entry = form.entry_view();
    let tr = ctx.translator.read();
    let id = phase_id_text(phase);
    rsx! {
        MarkDot { id: "{id}-told-name-mark", subject: tr.get("phase-name"), mark: entry.name_mark }
        MarkDot {
            id: "{id}-told-sources-mark",
            subject: tr.get("entrants-from"),
            mark: entry.sources_mark,
        }
        for (index , row) in entry.rows.into_iter().enumerate() {
            MarkDot {
                key: "{index}",
                id: "{id}-told-source-{index}-mark",
                subject: t!(tr, "source-of", number = index + 1),
                mark: row.mark,
            }
        }
    }
}
