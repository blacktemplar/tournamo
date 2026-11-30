//! Entrants arriving after the start, in a dialog: added to a running phase that draws its rounds
//! one at a time, from the next round drawn on.

use dioxus::prelude::*;
use tournament_app::{i18n::Text, view::LateEntry};
use tournament_engine::{AbsenceKind, PhaseId};

use crate::{
    absences::kind_key,
    announcement::Announcement,
    competition::Ctx,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    play::divisions_of,
};

/// The button opening the dialog adding an entrant arriving late to the phase `phase`, which
/// takes them as `entry` says, and the dialog.
#[component]
pub fn LateEntrantDialog(phase: PhaseId, entry: LateEntry) -> Element {
    let ctx = use_context::<Ctx>();
    let mut open = use_signal(|| false);
    // why adding one was refused, until the next try
    let mut error = use_signal(|| None::<Text>);
    // what the form holds: the name and rating as typed, the division by its index, the kind
    let mut name = use_signal(String::new);
    let mut rating = use_signal(String::new);
    let mut division = use_signal(|| entry.smallest);
    let mut missed = use_signal(|| AbsenceKind::Absent);
    let tr = ctx.translator.read();
    let divisions: Vec<String> = if entry.divisions > 1 {
        divisions_of(&ctx.session.read(), &tr, phase)
            .into_iter()
            .map(|(_, heading)| heading.unwrap_or_default())
            .collect()
    } else {
        Vec::new()
    };
    // only changed by the tab that changes the competition
    let disabled = !ctx.changes();
    let smallest = entry.smallest;
    let mut close = move || {
        open.set(false);
        focus_later(&["#late-entrant-button"]);
    };
    let mut add = move || {
        let added = ctx.try_act(|session| {
            session.add_late_entrant(phase, division(), &name(), &rating(), missed())
        });
        match added {
            Ok(row) => {
                error.set(None);
                name.set(String::new());
                rating.set(String::new());
                ctx.announce(Announcement::JoinedLate(row));
                focus_later(&["#late-name"]);
            }
            Err(why) => error.set(Some(why)),
        }
    };
    rsx! {
        button {
            id: "late-entrant-button",
            r#type: "button",
            class: "quiet small",
            onclick: move |_| {
                error.set(None);
                name.set(String::new());
                rating.set(String::new());
                division.set(smallest);
                missed.set(AbsenceKind::Absent);
                open.set(true);
                focus_later(&["#late-name"]);
            },
            {tr.get("late-entrant")}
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
                    if !divisions.is_empty() {
                        div { class: "field number-field",
                            label { r#for: "late-division", {tr.get("late-entrant-division")} }
                            select {
                                id: "late-division",
                                disabled,
                                onchange: move |event| {
                                    if let Ok(index) = event.value().parse() {
                                        division.set(index);
                                    }
                                },
                                for (index , heading) in divisions.iter().enumerate() {
                                    option {
                                        key: "{index}",
                                        value: "{index}",
                                        selected: index == division(),
                                        "{heading}"
                                    }
                                }
                            }
                        }
                    }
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
