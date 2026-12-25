//! The absences of the teams of started phases: marking a team absent from rounds, with a bye
//! asked for where the format gives one, in a dialog opened from a phase's players or from an
//! entrant, and the list of a phase's absences, each taken back or ended earlier there. Its
//! matches of those rounds without a result are lost by forfeit.

use std::num::NonZeroU32;

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Text, Translator},
    view::AbsenceRow,
};
use tournament_engine::{AbsenceKind, EntrantId, PhaseId};

use crate::{
    announcement::Announcement,
    competition::Ctx,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    i18n::t,
    team_name,
};

/// The dialog marking a team absent while `open`: of one of `phases`, chosen where there are
/// several, the team of `entrant` chosen first, if given. Closing it moves the focus to
/// `opener`, a CSS selector, or to the heading above it where nobody else can be marked absent any
/// more, which removes the opener.
#[component]
pub fn MarkAbsentDialog(
    open: Signal<bool>,
    phases: Vec<PhaseId>,
    entrant: Option<EntrantId>,
    opener: String,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let close = use_callback(move |()| {
        open.set(false);
        focus_later(&[&opener, "#absences", "#entrants"]);
    });
    rsx! {
        Dialog {
            open: Some(open()),
            on_open_change: move |is_open: bool| {
                if !is_open {
                    close(());
                }
            },
            DialogTitle { {tr.get("mark-absent")} }
            DialogDescription { {tr.get("absences-description")} }
            // made anew each time it opens, so that it starts out empty
            if open() {
                MarkAbsentForm { phases, entrant, close: move |()| close(()) }
            }
        }
    }
}

/// The form of [`MarkAbsentDialog`], calling `close` once done or cancelled.
#[component]
fn MarkAbsentForm(
    phases: Vec<PhaseId>,
    entrant: Option<EntrantId>,
    close: EventHandler<()>,
) -> Element {
    let ctx = use_context::<Ctx>();
    // why marking one was refused, until the next try
    let mut error = use_signal(|| None::<Text>);
    // the phase, by its index in `phases`
    let mut chosen = use_signal(|| 0_usize);
    let phase = phases.get(chosen()).copied();
    let Some(phase) = phase else {
        return rsx! {};
    };
    let (teams, kinds) = {
        let session = ctx.session.read();
        (session.phase_teams(phase), session.absence_kinds(phase))
    };
    // the team of the entrant, else the first
    let team_of_entrant = teams
        .iter()
        .position(|team| team.iter().any(|row| Some(row.id) == entrant))
        .unwrap_or(0);
    // what the form holds: the team by its index, the rounds as typed, the kind; each `None`
    // until changed, so that a phase chosen gives its own
    let mut team = use_signal(|| None::<usize>);
    let mut from = use_signal(|| None::<String>);
    let mut until = use_signal(String::new);
    let mut kind = use_signal(|| AbsenceKind::Absent);
    let team_index = team().unwrap_or(team_of_entrant);
    let from_typed = from().unwrap_or_else(|| {
        let first = teams.get(team_index).and_then(|team| team.first());
        first
            .and_then(|entrant| ctx.session.read().absent_from(phase, entrant.id))
            .map(|round| round.to_string())
            .unwrap_or_default()
    });
    // only changed by the tab that changes the competition
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    let names: Vec<String> = teams.iter().map(|team| team_name(&tr, team)).collect();
    let phase_names: Vec<String> = {
        let session = ctx.session.read();
        phases
            .iter()
            .map(|phase| {
                session
                    .name_of_phase(*phase)
                    .map(|name| tr.phase_name(&name))
                    .unwrap_or_default()
            })
            .collect()
    };
    let mut mark = {
        let from_typed = from_typed.clone();
        move || {
            let Some(entrant) = teams.get(team_index).and_then(|team| team.first()) else {
                return;
            };
            let entrant = entrant.id;
            let (Some(first), Ok(last)) = (round_typed(&from_typed), last_round_typed(&until()))
            else {
                error.set(Some(Text::new("absence-round-not-taken")));
                return;
            };
            let kind = kind();
            match ctx.try_act(|session| session.mark_absent(phase, entrant, first, last, kind)) {
                Ok(row) => {
                    ctx.announce(Announcement::MarkedAbsent(row));
                    close.call(());
                }
                Err(why) => error.set(Some(why)),
            }
        }
    };
    rsx! {
        form {
            id: "absence-form",
            class: "dialog-form",
            onmounted: move |_| focus_later(&["#absent-phase", "#absent-team"]),
            onsubmit: move |event| {
                event.prevent_default();
                mark();
            },
            if phases.len() > 1 {
                div { class: "field",
                    label { r#for: "absent-phase", {tr.get("absent-phase")} }
                    select {
                        id: "absent-phase",
                        disabled,
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse() {
                                chosen.set(index);
                                team.set(None);
                                from.set(None);
                                kind.set(AbsenceKind::Absent);
                            }
                        },
                        for (index , name) in phase_names.iter().enumerate() {
                            option {
                                key: "{index}",
                                value: "{index}",
                                selected: index == chosen(),
                                "{name}"
                            }
                        }
                    }
                }
            }
            div { class: "field number-field",
                label { r#for: "absent-team", {tr.get("absent-entrant")} }
                select {
                    id: "absent-team",
                    disabled,
                    onchange: move |event| {
                        if let Ok(index) = event.value().parse() {
                            team.set(Some(index));
                        }
                    },
                    for (index , name) in names.iter().enumerate() {
                        option {
                            key: "{index}",
                            value: "{index}",
                            selected: index == team_index,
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
                    value: "{from_typed}",
                    oninput: move |event| from.set(Some(event.value())),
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
                span { id: "absent-until-hint", class: "hint", {tr.get("absent-until-hint")} }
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
                button { r#type: "submit", class: "primary", disabled, {tr.get("mark-absent")} }
                button { r#type: "button", onclick: move |_| close.call(()), {tr.get("cancel")} }
            }
        }
    }
}

/// The absences of the phase `phase`, each taken back or ended earlier in place, with the button
/// marking another while the phase takes one.
#[component]
pub fn Absences(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let open = use_signal(|| false);
    let absences = ctx.session.read().absences(phase);
    let takes_absences = ctx.session.read().takes_absences(phase);
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    rsx! {
        section { class: "card absences", aria_labelledby: "absences",
            div { class: "card-heading",
                h2 { id: "absences", tabindex: "-1", {tr.get("absences")} }
                if takes_absences {
                    MarkAbsentButton { open }
                }
            }
            if absences.is_empty() {
                p { class: "empty", {tr.get("no-absences")} }
            } else {
                ul { id: "absence-list", class: "absence-list",
                    for (position , row) in absences.into_iter().enumerate() {
                        // by what it is, so that the text typed at one stays with it; without the
                        // last round, whose change would make the item anew and drop the focus
                        AbsenceItem {
                            key: "{row.absence.ranking():?}-{row.from}",
                            row,
                            position,
                            disabled,
                        }
                    }
                }
            }
            p { class: "hint", {tr.get("absences-description")} }
            MarkAbsentDialog {
                open,
                phases: vec![phase],
                entrant: None,
                opener: "#mark-absent-button",
            }
        }
    }
}

/// The button opening the dialog marking a team of the phase shown absent.
#[component]
fn MarkAbsentButton(open: Signal<bool>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        button {
            id: "mark-absent-button",
            r#type: "button",
            class: "small",
            disabled: !ctx.changes(),
            onclick: move |_| open.set(true),
            {tr.get("mark-absent")}
        }
    }
}

/// An absence of the list, at `position` from 0: what it is, taking it back, and changing its last
/// round.
#[component]
fn AbsenceItem(row: AbsenceRow, position: usize, disabled: bool) -> Element {
    let ctx = use_context::<Ctx>();
    // the last round as typed, `None` until changed, so that the field shows that of `row`
    let mut until = use_signal(|| None::<String>);
    let until_typed =
        until().unwrap_or_else(|| row.until.map(|until| until.to_string()).unwrap_or_default());
    let mut error = use_signal(|| None::<Text>);
    let tr = ctx.translator.read();
    let name = team_name(&tr, &row.entrants);
    let field = format!("absence-until-{position}");
    let hint = format!("absence-until-hint-{position}");
    let (phase, absence) = (row.phase, row.absence);
    let taken_back = row.clone();
    let mut change = {
        let until_typed = until_typed.clone();
        move || {
            let Ok(last) = last_round_typed(&until_typed) else {
                error.set(Some(Text::new("absence-round-not-taken")));
                return;
            };
            match ctx.try_act(|session| session.change_absence(phase, &absence, last)) {
                Ok(changed) => {
                    until.set(None);
                    error.set(None);
                    ctx.announce(Announcement::ChangedAbsence(changed));
                }
                Err(why) => error.set(Some(why)),
            }
        }
    };
    let mut take_back = move || {
        let row = taken_back.clone();
        match ctx.try_act(|session| session.take_back_absence(phase, &absence)) {
            Ok(()) => {
                error.set(None);
                ctx.announce(Announcement::TookBackAbsence(row));
                focus_later(&["#absences"]);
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
                label { r#for: "{field}", {tr.get("absent-until")} }
                input {
                    id: "{field}",
                    class: "number",
                    r#type: "text",
                    inputmode: "numeric",
                    autocomplete: "off",
                    aria_label: t!(tr, "absence-last-round-of", name = name.as_str()),
                    aria_describedby: "{hint}",
                    disabled,
                    value: "{until_typed}",
                    oninput: move |event| until.set(Some(event.value())),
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
                span { id: "{hint}", class: "hint", {tr.get("absent-until-hint")} }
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
