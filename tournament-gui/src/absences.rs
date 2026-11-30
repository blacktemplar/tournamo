//! The absences of the teams of a started phase, in a dialog: marking a team absent from rounds,
//! with a bye asked for where the format gives one, and taking an absence back or ending it
//! earlier. Its matches of those rounds without a result are lost by forfeit.

use std::num::NonZeroU32;

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Text, Translator},
    view::AbsenceRow,
};
use tournament_engine::{AbsenceKind, PhaseId};

use crate::{
    announcement::Announcement,
    competition::Ctx,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    i18n::t,
    team_name,
};

/// The button opening the dialog of the absences of the phase `phase`, and the dialog.
#[component]
pub fn AbsencesDialog(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let mut open = use_signal(|| false);
    // why marking one was refused, until the next try
    let mut error = use_signal(|| None::<Text>);
    // what the form of a new absence holds: the team by its index, the rounds as typed, the kind
    let mut team = use_signal(|| 0_usize);
    let mut from = use_signal(String::new);
    let mut until = use_signal(String::new);
    let mut kind = use_signal(|| AbsenceKind::Absent);
    let (teams, absences, kinds, first_open) = {
        let session = ctx.session.read();
        (
            session.phase_teams(phase),
            session.absences(phase),
            session.absence_kinds(phase),
            session.first_open_round(phase),
        )
    };
    // only changed by the tab that changes the competition
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    let names: Vec<String> = teams.iter().map(|team| team_name(&tr, team)).collect();
    let mut close = move || {
        open.set(false);
        focus_later(&["#absences-button"]);
    };
    let mut mark = move || {
        let Some(entrant) = teams.get(team()).and_then(|team| team.first()) else {
            return;
        };
        let entrant = entrant.id;
        let (Some(first), Ok(last)) = (round_typed(&from()), last_round_typed(&until())) else {
            error.set(Some(Text::new("absence-round-not-taken")));
            return;
        };
        let kind = kind();
        match ctx.try_act(|session| session.mark_absent(phase, entrant, first, last, kind)) {
            Ok(row) => {
                error.set(None);
                ctx.announce(Announcement::MarkedAbsent(row));
                focus_later(&["#absent-team"]);
            }
            Err(why) => error.set(Some(why)),
        }
    };
    rsx! {
        button {
            id: "absences-button",
            r#type: "button",
            class: "quiet small",
            onclick: move |_| {
                error.set(None);
                team.set(0);
                from.set(first_open.to_string());
                until.set(String::new());
                kind.set(AbsenceKind::Absent);
                open.set(true);
                focus_later(&["#absent-team"]);
            },
            {tr.get("absences")}
        }
        Dialog {
            open: Some(open()),
            on_open_change: move |is_open: bool| {
                if !is_open {
                    close();
                }
            },
            DialogTitle { {tr.get("absences")} }
            DialogDescription { {tr.get("absences-description")} }
            if open() {
                div { class: "dialog-form",
                    if absences.is_empty() {
                        p { class: "empty", {tr.get("no-absences")} }
                    } else {
                        ul { id: "absence-list", class: "absence-list",
                            for (position , row) in absences.into_iter().enumerate() {
                                AbsenceItem { key: "{position}", row, position, disabled }
                            }
                        }
                    }
                    form {
                        id: "absence-form",
                        onsubmit: move |event| {
                            event.prevent_default();
                            mark();
                        },
                        h3 { {tr.get("mark-absent-heading")} }
                        div { class: "field number-field",
                            label { r#for: "absent-team", {tr.get("absent-entrant")} }
                            select {
                                id: "absent-team",
                                disabled,
                                onchange: move |event| {
                                    if let Ok(index) = event.value().parse() {
                                        team.set(index);
                                    }
                                },
                                for (index , name) in names.iter().enumerate() {
                                    option {
                                        key: "{index}",
                                        value: "{index}",
                                        selected: index == team(),
                                        "{name}"
                                    }
                                }
                            }
                        }
                        div { class: "field number-field",
                            label { r#for: "absent-from", {tr.get("absent-from")} }
                            input {
                                id: "absent-from",
                                class: "number",
                                r#type: "text",
                                inputmode: "numeric",
                                autocomplete: "off",
                                disabled,
                                value: "{from}",
                                oninput: move |event| from.set(event.value()),
                            }
                        }
                        div { class: "field number-field",
                            label { r#for: "absent-until", {tr.get("absent-until")} }
                            input {
                                id: "absent-until",
                                class: "number",
                                r#type: "text",
                                inputmode: "numeric",
                                autocomplete: "off",
                                aria_describedby: "absent-until-hint",
                                disabled,
                                value: "{until}",
                                oninput: move |event| until.set(event.value()),
                            }
                            span { id: "absent-until-hint", class: "hint",
                                {tr.get("absent-until-hint")}
                            }
                        }
                        div { class: "field number-field",
                            label { r#for: "absent-kind", {tr.get("absent-as")} }
                            select {
                                id: "absent-kind",
                                disabled,
                                onchange: move |event| {
                                    if let Some(chosen) = AbsenceKind::ALL
                                        .into_iter()
                                        .find(|kind| kind_key(*kind) == event.value())
                                    {
                                        kind.set(chosen);
                                    }
                                },
                                for offered in kinds {
                                    option {
                                        key: "{kind_key(offered)}",
                                        value: kind_key(offered),
                                        selected: offered == kind(),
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
                                {tr.get("mark-absent")}
                            }
                            button {
                                r#type: "button",
                                onclick: move |_| close(),
                                {tr.get("close")}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// An absence of the list, at `position` from 0: what it is, taking it back, and changing its last
/// round.
#[component]
fn AbsenceItem(row: AbsenceRow, position: usize, disabled: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let mut until = use_signal(|| row.until.map(|until| until.to_string()).unwrap_or_default());
    let mut error = use_signal(|| None::<Text>);
    let tr = ctx.translator.read();
    let name = team_name(&tr, &row.entrants);
    let field = format!("absence-until-{position}");
    let (phase, absence) = (row.phase, row.absence);
    let taken_back = row.clone();
    let mut change = move || {
        let Ok(last) = last_round_typed(&until()) else {
            error.set(Some(Text::new("absence-round-not-taken")));
            return;
        };
        match ctx.try_act(|session| session.change_absence(phase, &absence, last)) {
            Ok(changed) => {
                error.set(None);
                ctx.announce(Announcement::ChangedAbsence(changed));
            }
            Err(why) => error.set(Some(why)),
        }
    };
    let mut take_back = move || {
        let row = taken_back.clone();
        match ctx.try_act(|session| session.take_back_absence(phase, &absence)) {
            Ok(()) => {
                error.set(None);
                ctx.announce(Announcement::TookBackAbsence(row));
                focus_later(&["#absent-team"]);
            }
            Err(why) => error.set(Some(why)),
        }
    };
    rsx! {
        li {
            span { class: "absence", {absence_text(&tr, &row)} }
            form {
                class: "row",
                onsubmit: move |event| {
                    event.prevent_default();
                    change();
                },
                label { r#for: "{field}", class: "visually-hidden",
                    {t!(tr, "absence-last-round-of", name = name.as_str())}
                }
                input {
                    id: "{field}",
                    class: "number",
                    r#type: "text",
                    inputmode: "numeric",
                    autocomplete: "off",
                    placeholder: tr.get("absent-until-hint"),
                    disabled,
                    value: "{until}",
                    oninput: move |event| until.set(event.value()),
                }
                button {
                    r#type: "submit",
                    class: "small",
                    disabled,
                    aria_label: t!(tr, "change-absence-of", name = name.as_str()),
                    {tr.get("change-absence")}
                }
                button {
                    r#type: "button",
                    class: "small",
                    disabled,
                    aria_label: t!(tr, "take-back-absence-of", name = name.as_str()),
                    onclick: move |_| take_back(),
                    {tr.get("take-back-absence")}
                }
                p { class: "error", role: "alert",
                    if let Some(why) = error() {
                        {tr.sentence(&why)}
                    }
                }
            }
        }
    }
}

/// The round typed, a number from 1.
fn round_typed(typed: &str) -> Option<NonZeroU32> {
    typed.trim().parse().ok()
}

/// The last round typed: none if nothing was typed, to the end.
fn last_round_typed(typed: &str) -> Result<Option<NonZeroU32>, ()> {
    if typed.trim().is_empty() {
        Ok(None)
    } else {
        round_typed(typed).map(Some).ok_or(())
    }
}

/// The key of the name of `kind`, also the value of its option.
pub fn kind_key(kind: AbsenceKind) -> &'static str {
    match kind {
        AbsenceKind::FullPointBye => "absence-kind-full-point-bye",
        AbsenceKind::HalfPointBye => "absence-kind-half-point-bye",
        AbsenceKind::ZeroPointBye => "absence-kind-zero-point-bye",
        AbsenceKind::Absent => "absence-kind-absent",
    }
}

/// The name of `kind`, e.g. "half-point bye".
pub fn kind_name(tr: &Translator, kind: AbsenceKind) -> String {
    tr.get(kind_key(kind))
}

/// The rounds of `row`, e.g. "rounds 2–3".
pub fn rounds_text(tr: &Translator, row: &AbsenceRow) -> String {
    match row.until {
        Some(until) if until == row.from => t!(tr, "absence-round", from = row.from.get()),
        Some(until) => t!(
            tr,
            "absence-rounds",
            from = row.from.get(),
            until = until.get()
        ),
        None => t!(tr, "absence-rounds-on", from = row.from.get()),
    }
}

/// What `row` is, e.g. "Alice: rounds 2–3, half-point bye".
pub fn absence_text(tr: &Translator, row: &AbsenceRow) -> String {
    t!(
        tr,
        "absence-of",
        name = team_name(tr, &row.entrants),
        rounds = rounds_text(tr, row),
        kind = kind_name(tr, row.kind),
    )
}
