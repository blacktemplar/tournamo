//! Entrants arriving after the start, in a dialog under the entrants: added to a running phase
//! whose format takes them, e.g. one drawing its rounds one at a time, a round robin or random
//! rounds, chosen where several do.

use dioxus::prelude::*;
use tournament_app::{i18n::Text, view::LateEntry};
use tournament_engine::{AbsenceKind, PhaseId};

use crate::{
    absences::kind_key,
    announcement::Announcement,
    competition::Ctx,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    icons,
    play::divisions_of,
};

/// The button opening the dialog adding an entrant arriving late to one of the phases of
/// `entries`, each taking them as its entry says, and the dialog.
#[component]
pub fn LateEntrantDialog(entries: Vec<(PhaseId, LateEntry)>) -> Element {
    let ctx = use_context::<Ctx>();
    let mut open = use_signal(|| false);
    // the phase they join, by its index in `entries`
    let mut chosen = use_signal(|| 0_usize);
    let phase_names: Vec<String> = {
        let session = ctx.session.read();
        let tr = ctx.translator.read();
        entries
            .iter()
            .map(|(phase, _)| {
                session
                    .name_of_phase(*phase)
                    .map(|name| tr.phase_name(&name))
                    .unwrap_or_default()
            })
            .collect()
    };
    // why adding one was refused, until the next try
    let mut error = use_signal(|| None::<Text>);
    // what the form holds: the name and rating as typed, the kind of the rounds missed
    let mut name = use_signal(String::new);
    let mut rating = use_signal(String::new);
    let mut missed = use_signal(|| AbsenceKind::Absent);
    let Some((phase, entry)) = entries.get(chosen()).or(entries.first()).cloned() else {
        return rsx! {};
    };
    let tr = ctx.translator.read();
    // where the format leaves no round out, there is nothing to choose
    let choose_missed = entry.kinds.len() > 1;
    // only changed by the tab that changes the competition
    let disabled = !ctx.changes();
    let mut close = move || {
        open.set(false);
        focus_later(&["#late-entrant-button"]);
    };
    let mut add = move || {
        let added =
            ctx.try_act(|session| session.add_late_entrant(phase, &name(), &rating(), missed()));
        match added {
            Ok(joined) => {
                error.set(None);
                name.set(String::new());
                rating.set(String::new());
                let heading = joined.division.and_then(|division| {
                    let tr = ctx.translator.read();
                    divisions_of(&ctx.session.read(), &tr, phase)
                        .into_iter()
                        .find(|(of, _)| *of == division)
                        .and_then(|(_, heading)| heading)
                });
                ctx.announce(Announcement::JoinedLate(joined.entrant, heading));
                focus_later(&["#late-name"]);
            }
            Err(why) => error.set(Some(why)),
        }
    };
    rsx! {
        button {
            id: "late-entrant-button",
            r#type: "button",
            class: "small",
            disabled,
            // the name starting with what shows
            aria_label: tr.get("add-a-late-entrant"),
            onclick: move |_| {
                error.set(None);
                name.set(String::new());
                rating.set(String::new());
                missed.set(AbsenceKind::Absent);
                chosen.set(0);
                open.set(true);
                focus_later(&["#late-name"]);
            },
            icons::Plus {}
            {tr.get("add")}
        }
        Dialog {
            open: Some(open()),
            on_open_change: move |is_open: bool| {
                if !is_open {
                    close();
                }
            },
            DialogTitle { {tr.get("late-entrant")} }
            DialogDescription { {tr.get("late-entrant-description")} }
            if open() {
                form {
                    id: "late-entrant-form",
                    class: "dialog-form",
                    onsubmit: move |event| {
                        event.prevent_default();
                        add();
                    },
                    if phase_names.len() > 1 {
                        div { class: "field",
                            label { r#for: "late-phase", {tr.get("late-entrant-phase")} }
                            select {
                                id: "late-phase",
                                disabled,
                                onchange: move |event| {
                                    if let Ok(index) = event.value().parse() {
                                        chosen.set(index);
                                        missed.set(AbsenceKind::Absent);
                                    }
                                },
                                for (index , phase_name) in phase_names.iter().enumerate() {
                                    option {
                                        key: "{index}",
                                        value: "{index}",
                                        selected: index == chosen(),
                                        "{phase_name}"
                                    }
                                }
                            }
                        }
                    }
                    div { class: "field",
                        label { r#for: "late-name", {tr.get("late-entrant-name")} }
                        input {
                            id: "late-name",
                            r#type: "text",
                            autocomplete: "off",
                            disabled,
                            value: "{name}",
                            oninput: move |event| name.set(event.value()),
                        }
                    }
                    div { class: "field number-field",
                        label { r#for: "late-rating", {tr.get("late-entrant-rating")} }
                        input {
                            id: "late-rating",
                            class: "number",
                            r#type: "text",
                            inputmode: "decimal",
                            autocomplete: "off",
                            aria_describedby: "late-rating-hint",
                            disabled,
                            value: "{rating}",
                            oninput: move |event| rating.set(event.value()),
                        }
                        span { id: "late-rating-hint", class: "hint",
                            {tr.get("late-entrant-rating-hint")}
                        }
                    }
                    if choose_missed {
                        div { class: "field number-field",
                            label { r#for: "late-missed", {tr.get("late-entrant-missed")} }
                            select {
                                id: "late-missed",
                                disabled,
                                onchange: move |event| {
                                    if let Some(chosen) = AbsenceKind::ALL
                                        .into_iter()
                                        .find(|kind| kind_key(*kind) == event.value())
                                    {
                                        missed.set(chosen);
                                    }
                                },
                                for offered in entry.kinds.iter().copied() {
                                    option {
                                        key: "{kind_key(offered)}",
                                        value: kind_key(offered),
                                        selected: offered == missed(),
                                        {tr.get(kind_key(offered))}
                                    }
                                }
                            }
                        }
                    }
                    div { class: "dialog-buttons",
                        p { class: "error", role: "alert",
                            if let Some(why) = error() {
                                {tr.sentence(&why)}
                            }
                        }
                        button { r#type: "submit", class: "primary", disabled,
                            {tr.get("add-late-entrant")}
                        }
                        button { r#type: "button", onclick: move |_| close(),
                            {tr.get("close")}
                        }
                    }
                }
            }
        }
    }
}
