//! What is done before the start: entering the entrants, adding the phase, starting; and the
//! entrants after it: their names corrected, their absences, withdrawals and late entrants.

use std::num::NonZeroUsize;

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Message as _, Text},
    session::{MAX_NAME, Session},
    view::{AbsenceRow, EntrantRow},
};
use tournament_engine::{EntrantId, plugin_factory::schema::Level};
use wasm_bindgen::JsCast as _;

use crate::{
    absences::{MarkAbsentDialog, kind_name, rounds_text},
    announcement::Announcement,
    competition::Ctx,
    focus::focus_later,
    help,
    i18n::t,
    icons,
    late_entrants::LateEntrantDialog,
    notices::use_cleared_on_language_change,
    phase::{BasedOn, BasicView, HowPlayed, LevelChoice, NewPhase, PhaseSummary, Played},
    phases::{EarlyEndDialog, sources_text},
    places::{Place, View, go_to_opening},
    team_name,
};

#[component]
pub fn Entrants() -> Element {
    let ctx = use_context::<Ctx>();
    let mut name = use_signal(String::new);
    // why the name was refused, shown at its field until it is changed
    let mut error = use_signal(|| None::<Text>);
    use_cleared_on_language_change(ctx.translator, error);
    // the lines of a list pasted that were not added, each with why, until the field is changed
    let mut refused = use_signal(Vec::<Text>::new);
    let entrants = ctx.session.read().entrants();
    let seeds = ctx.session.read().seeds();
    // an entrant whose name the one typed looks like, e.g. differing in case only
    let like = ctx.session.read().entrant_like(&name.read());
    let actions = ctx.actions();
    let tr = ctx.translator.read();
    let entrants: Vec<_> = entrants
        .into_iter()
        .map(|entrant| {
            let name = team_name(&tr, std::slice::from_ref(&entrant));
            (entrant, name)
        })
        .collect();
    let count = entrants.len();
    // a competition without entrants, e.g. one just created, opens at the field of the first
    let opened_empty = use_hook(|| count == 0);
    // the ratings are shown once asked for, and always while an entrant has one, which counts as
    // asking for them: clearing the last one must not remove the fields being edited
    let mut ratings_asked = use_signal(|| false);
    let rated = entrants.iter().any(|(entrant, _)| entrant.rating.is_some());
    use_effect(use_reactive!(|rated| {
        if rated {
            ratings_asked.set(true);
        }
    }));
    let ratings = ratings_asked() || rated;
    rsx! {
        section { class: "card", aria_labelledby: "entrants",
            h2 { id: "entrants",
                {tr.get("entrants")}
                if count > 0 {
                    " "
                    span { class: "count", "({count})" }
                }
            }
            if count == 0 {
                p { class: "empty",
                    {tr.get("no-entrants")}
                    " "
                    help::HelpButton { section: help::RUNNING, text: tr.get("how-it-works") }
                }
            } else {
                div { class: "toolbar",
                    label {
                        input {
                            id: "ratings-switch",
                            r#type: "checkbox",
                            role: "switch",
                            checked: ratings,
                            // on by itself while an entrant has a rating
                            disabled: rated || !actions.rate_entrant,
                            aria_describedby: rated.then_some("ratings-locked"),
                            onchange: move |event| ratings_asked.set(event.checked()),
                        }
                        {tr.get("ratings")}
                    }
                    if rated {
                        span { id: "ratings-locked", class: "hint", {tr.get("ratings-locked")} }
                    }
                }
            }
            // past the stops of every entrant to the field adding one, shown only while it has
            // the focus
            if count > 0 {
                button {
                    class: "skip-link",
                    r#type: "button",
                    onclick: |_| focus_later(&["#entrant-name"]),
                    {tr.get("skip-to-new-entrant")}
                }
            }
            ol { id: "entrant-list", class: if ratings { "rated" },
                for (position, (row, name)) in entrants.into_iter().enumerate() {
                    EntrantItem {
                        key: "{row.id:?}",
                        seed: seeds.get(&row.id).copied(),
                        row,
                        name,
                        position,
                        ratings,
                    }
                }
            }
            if ratings {
                p { id: "ratings-note", class: "hint how-to",
                    {tr.get("ratings-note")}
                    " "
                    help::HelpButton { section: help::SEEDING, text: tr.get("seeding-explained") }
                }
            }
            // below the list, so that the entrant just added shows right above the field, which
            // keeps the focus for the next
            form {
                class: "row add-entrant",
                onsubmit: move |event| {
                    event.prevent_default();
                    // as `Ctx::act`, but with why it is refused at the field
                    if !ctx.changes() {
                        return;
                    }
                    // a line typed as one pasted, so that `Bo;1500` rates Bo
                    let added = ctx.try_act(|session| {
                        let pasted = session.add_entrants(&name.peek())?;
                        match pasted.refused.into_iter().next() {
                            Some(line) => Err(line.why),
                            None => Ok(pasted.added[0]),
                        }
                    });
                    refused.set(Vec::new());
                    match added {
                        Ok(id) => {
                            name.set(String::new());
                            scroll_to_field();
                            let added =
                                ctx.session.peek().entrants().into_iter().find(|e| e.id == id);
                            if let Some(added) = added {
                                ctx.announce(Announcement::AddedEntrant(added));
                            }
                        }
                        Err(refused) => error.set(Some(refused)),
                    }
                },
                label { r#for: "entrant-name", class: "visually-hidden", {tr.get("name")} }
                input {
                    id: "entrant-name",
                    value: "{name}",
                    autocomplete: "off",
                    placeholder: tr.get("name"),
                    // what is typed while it cannot be added would be lost
                    disabled: !actions.add_entrant,
                    aria_invalid: (error.read().is_some() || !refused.read().is_empty())
                        .then_some("true"),
                    aria_describedby: "entrant-name-error entrant-like",
                    onmounted: move |event| async move {
                        if opened_empty {
                            _ = event.data().set_focus(true).await;
                        }
                    },
                    oninput: move |event| {
                        error.set(None);
                        refused.set(Vec::new());
                        name.set(event.value());
                    },
                    // a list pasted adds an entrant for each of its lines, which a field of one
                    // line would join
                    onpaste: move |event| {
                        let Some(lines) = pasted_lines(&event) else {
                            return;
                        };
                        event.prevent_default();
                        if !ctx.changes() {
                            return;
                        }
                        match ctx.try_act(|session| session.add_entrants(&lines)) {
                            Ok(pasted) => {
                                error.set(None);
                                scroll_to_field();
                                let lines = pasted.refused.iter().map(|line| line.text());
                                refused.set(lines.collect());
                                if !pasted.added.is_empty() {
                                    ctx.announce(Announcement::AddedEntrants(pasted.added.len()));
                                }
                            }
                            Err(why) => error.set(Some(why)),
                        }
                    },
                }
                button {
                    class: "primary",
                    r#type: "submit",
                    disabled: !actions.add_entrant,
                    {tr.get("add-entrant")}
                }
                div { id: "entrant-name-error", class: "error", role: "alert",
                    if let Some(error) = error() {
                        p { {tr.sentence(&error)} }
                    }
                    if !refused.read().is_empty() {
                        p { {t!(tr, "lines-not-added", count = refused.read().len())} }
                        ul {
                            for line in refused.read().iter() {
                                li { {tr.sentence(line)} }
                            }
                        }
                    }
                }
                // said as it is typed, before Enter refuses the name; once refused, the refusal
                // says it instead
                p { id: "entrant-like", class: "warnings", role: "status",
                    if let Some(like) = like.filter(|_| error.read().is_none()) {
                        {t!(tr, "entrant-like", name = like.as_str())}
                    }
                }
            }
        }
    }
}

/// The entrants of a competition that has started: each is renamed in place, e.g. to correct a
/// typo, which changes nothing else, marked absent from rounds of a phase, or withdrawn; an
/// entrant arriving late is added where a phase takes them.
#[component]
pub fn EntrantList() -> Element {
    let ctx = use_context::<Ctx>();
    // the entrant marked absent in the dialog, while it is open
    let mut marking = use_signal(|| None::<(EntrantId, usize)>);
    let mut open = use_signal(|| false);
    let tr = ctx.translator.read();
    let entrants: Vec<_> = ctx
        .session
        .read()
        .entrants()
        .into_iter()
        .map(|entrant| {
            let name = team_name(&tr, std::slice::from_ref(&entrant));
            (entrant, name)
        })
        .collect();
    let count = entrants.len();
    let late_entries = ctx.session.read().late_entries();
    let (marked, opener) = match marking() {
        Some((entrant, position)) => (
            Some(entrant),
            format!(
                "#entrant-list > li:nth-child({}) .mark-absent",
                position + 1
            ),
        ),
        None => (None, String::new()),
    };
    let phases = marked
        .map(|entrant| ctx.session.read().playing_in(entrant))
        .unwrap_or_default();
    rsx! {
        div { class: "narrow-page",
            section { class: "card", aria_labelledby: "entrants",
                div { class: "card-heading",
                    h2 { id: "entrants", tabindex: "-1",
                        {tr.get("entrants")}
                        " "
                        span { class: "count", "({count})" }
                    }
                    if !late_entries.is_empty() {
                        LateEntrantDialog { entries: late_entries }
                    }
                }
                p { class: "hint how-to", {tr.get("entrants-after-start")} }
                ol { id: "entrant-list", class: "started",
                    for (position , (row , name)) in entrants.into_iter().enumerate() {
                        EntrantItem {
                            key: "{row.id:?}",
                            row,
                            name,
                            position,
                            ratings: false,
                            mark_absent: move |entrant| {
                                marking.set(Some((entrant, position)));
                                open.set(true);
                            },
                        }
                    }
                }
                MarkAbsentDialog { open, phases, entrant: marked, opener }
            }
        }
    }
}

/// An entrant of the list, `row` shown as `name`, at `position` from 0: its name, which is
/// renamed in place, its rating and `seed` if `ratings` are shown, and its removal until the
/// start; after it, where it is absent, and `mark_absent` marking it absent where it plays.
#[component]
fn EntrantItem(
    row: EntrantRow,
    seed: Option<u32>,
    name: String,
    position: usize,
    ratings: bool,
    mark_absent: Option<EventHandler<EntrantId>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    // the name typed while the entrant is renamed
    let mut renaming = use_signal(|| None::<String>);
    // why the new name was refused, shown at its field until it is changed
    let mut error = use_signal(|| None::<Text>);
    use_cleared_on_language_change(ctx.translator, error);
    // why withdrawing it, or taking that back, was refused
    let mut withdraw_error = use_signal(|| None::<Text>);
    use_cleared_on_language_change(ctx.translator, withdraw_error);
    let actions = ctx.actions();
    let started = ctx.session.read().competition().is_started();
    let withdrawn = ctx.session.read().is_withdrawn(row.id);
    let playing = started && !ctx.session.read().playing_in(row.id).is_empty();
    let absences = ctx.session.read().absences_of(row.id);
    let tr = ctx.translator.read();
    let item = format!("#entrant-list > li:nth-child({})", position + 1);
    let field = format!("entrant-new-name-{position}");
    // back to the name, with the focus on the button renaming it
    let stop_renaming = {
        let rename_button = format!("{item} .rename");
        move || {
            renaming.set(None);
            error.set(None);
            focus_later(&[&rename_button]);
        }
    };
    let Some(typed) = renaming() else {
        let removed = row.clone();
        let rated = row.clone();
        let rename_to = row.name.clone().unwrap_or_default();
        let id = row.id;
        let withdraw_button = format!("{item} .withdraw");
        let withdraw = move |_| {
            let done = if withdrawn {
                ctx.try_act(|session| session.reinstate(id))
                    .map(Announcement::Reinstated)
            } else {
                ctx.try_act(|session| session.withdraw(id))
                    .map(Announcement::Withdrew)
            };
            match done {
                Ok(announcement) => {
                    withdraw_error.set(None);
                    ctx.announce(announcement);
                    focus_later(&[&withdraw_button]);
                }
                Err(why) => withdraw_error.set(Some(why)),
            }
        };
        return rsx! {
            li {
                span { class: "name", "{name}" }
                if withdrawn {
                    span { class: "withdrawn-tag", {tr.get("withdrawn")} }
                }
                if !absences.is_empty() {
                    span { class: "absent-tags",
                        for (index , absence) in absences.into_iter().enumerate() {
                            AbsenceTag { key: "{index}", absence }
                        }
                    }
                }
                // wrapping together below the name where the row is too narrow
                span { class: "controls",
                    if ratings {
                        span { class: "seed",
                            if let Some(seed) = seed {
                                span { aria_hidden: "true", "#{seed}" }
                                span { class: "visually-hidden", {t!(tr, "seed", seed = seed)} }
                            }
                        }
                        RatingField { row: rated, name: name.clone(), position }
                    }
                    // quiet, so that a long list is no column of outlines
                    button {
                        class: "small quiet icon-only rename",
                        aria_label: t!(tr, "rename-entrant", name = name.as_str()),
                        title: t!(tr, "rename-entrant", name = name.as_str()),
                        disabled: !actions.rename_entrant,
                        onclick: move |_| renaming.set(Some(rename_to.clone())),
                        icons::Pencil {}
                    }
                    if let Some(mark_absent) = mark_absent.filter(|_| playing && !withdrawn) {
                        button {
                            class: "small quiet mark-absent",
                            disabled: !ctx.changes(),
                            aria_label: t!(tr, "mark-entrant-absent", name = name.as_str()),
                            onclick: move |_| mark_absent.call(id),
                            {tr.get("mark-absent")}
                        }
                    }
                    // once started, an entrant leaving withdraws instead of being removed
                    if started {
                        button {
                            class: "small quiet withdraw",
                            disabled: !ctx.changes(),
                            aria_label: if withdrawn {
                                t!(tr, "reinstate-entrant", name = name.as_str())
                            } else {
                                t!(tr, "withdraw-entrant", name = name.as_str())
                            },
                            onclick: withdraw,
                            if withdrawn {
                                {tr.get("reinstate")}
                            } else {
                                {tr.get("withdraw")}
                            }
                        }
                    }
                    // the entrants are fixed once the competition has started
                    if !started {
                    button {
                        class: "small quiet icon-only remove",
                        aria_label: t!(tr, "remove-entrant", name = name.as_str()),
                        title: t!(tr, "remove-entrant", name = name.as_str()),
                        disabled: !actions.remove_entrant,
                        onclick: move |_| {
                            let id = removed.id;
                            if ctx.act(|session| session.remove_entrant(id)).is_some() {
                                ctx.announce(Announcement::RemovedEntrant(removed.clone()));
                                // the entrant after it, which takes its place, else the field
                                // adding one
                                let next = format!("{item} .remove");
                                focus_later(&[&next, "#entrant-name"]);
                            }
                        },
                        icons::Trash {}
                    }
                    }
                }
                p { class: "error", role: "alert",
                    if let Some(why) = withdraw_error() {
                        {tr.sentence(&why)}
                    }
                }
            }
        };
    };
    let (mut on_cancel, mut on_renamed) = (stop_renaming.clone(), stop_renaming);
    rsx! {
        li {
            form {
                class: "row rename-entrant",
                onsubmit: move |event| {
                    event.prevent_default();
                    if !ctx.changes() {
                        return;
                    }
                    let id = row.id;
                    let typed = renaming.peek().clone().unwrap_or_default();
                    match ctx.try_act(|session| session.rename_entrant(id, &typed)) {
                        Ok(()) => {
                            let renamed = ctx
                                .session
                                .peek()
                                .entrants()
                                .into_iter()
                                .find(|entrant| entrant.id == id);
                            if let Some(renamed) = renamed.filter(|renamed| *renamed != row) {
                                ctx.announce(Announcement::RenamedEntrant(row.clone(), renamed));
                            }
                            on_renamed();
                        }
                        Err(refused) => error.set(Some(refused)),
                    }
                },
                label { r#for: "{field}", class: "visually-hidden",
                    {t!(tr, "entrant-new-name", name = name.as_str())}
                }
                input {
                    id: "{field}",
                    value: "{typed}",
                    maxlength: MAX_NAME as i64,
                    autocomplete: "off",
                    aria_invalid: error.read().is_some().then_some("true"),
                    aria_describedby: "{field}-error",
                    // Escape cancels renaming alone, also in the dialog of the entrants, which
                    // it would close as well: kept from the dialog's listener on the document,
                    // and so from the page, it presses Cancel
                    onmounted: {
                        let field = field.clone();
                        move |_| {
                            document::eval(&format!(
                                r#"
                                const field = document.getElementById('{field}');
                                field?.select();
                                field?.addEventListener("keydown", (event) => {{
                                    if (event.key === "Escape") {{
                                        event.stopPropagation();
                                        field.form?.querySelector(".cancel")?.click();
                                    }}
                                }});
                                "#
                            ));
                        }
                    },
                    oninput: move |event| {
                        error.set(None);
                        renaming.set(Some(event.value()));
                    },
                }
                button { class: "small primary", r#type: "submit", {tr.get("rename")} }
                button {
                    class: "small quiet cancel",
                    r#type: "button",
                    onclick: move |_| on_cancel(),
                    {tr.get("cancel")}
                }
                p { id: "{field}-error", class: "error", role: "alert",
                    if let Some(error) = error() {
                        {tr.sentence(&error)}
                    }
                }
            }
        }
    }
}

/// Where an entrant is absent, `absence`, as a link to the players of its phase.
#[component]
fn AbsenceTag(absence: AbsenceRow) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let session = ctx.session.read();
    let number = session
        .phases()
        .iter()
        .position(|phase| phase.id == absence.phase)
        .and_then(|index| NonZeroUsize::new(index + 1));
    let phase = session
        .name_of_phase(absence.phase)
        .map(|name| tr.phase_name(&name))
        .unwrap_or_default();
    let place = Place::Phase {
        number,
        view: Some(View::Players),
        division: None,
    };
    rsx! {
        a { class: "absent-tag", href: "#{ctx.fragment(place)}",
            {
                t!(
                    tr,
                    "absent-in",
                    phase = phase.as_str(),
                    rounds = rounds_text(& tr, & absence),
                    kind = kind_name(& tr, absence.kind),
                )
            }
        }
    }
}

/// The rating of the entrant `row`, shown as `name`, at `position` from 0 of the list: a field
/// rating it as it is left. Text it cannot take stays shown with why.
#[component]
fn RatingField(row: EntrantRow, name: String, position: usize) -> Element {
    let ctx = use_context::<Ctx>();
    // what was typed since the rating was taken last
    let mut typed = use_signal(|| None::<String>);
    // why what was typed is no rating, shown until it is changed
    let mut error = use_signal(|| None::<Text>);
    use_cleared_on_language_change(ctx.translator, error);
    let actions = ctx.actions();
    let tr = ctx.translator.read();
    let field = format!("entrant-rating-{position}");
    let value = typed().unwrap_or_else(|| {
        row.rating
            .map(|rating| tr.number(rating.get()))
            .unwrap_or_default()
    });
    let id = row.id;
    rsx! {
        input {
            id: "{field}",
            class: "rating",
            inputmode: "decimal",
            autocomplete: "off",
            value: "{value}",
            aria_label: t!(tr, "rating-of", name = name.as_str()),
            aria_invalid: error.read().is_some().then_some("true"),
            aria_describedby: "{field}-error",
            disabled: !actions.rate_entrant,
            oninput: move |event| {
                error.set(None);
                typed.set(Some(event.value()));
            },
            onchange: move |event| {
                match ctx.try_act(|session| session.enter_rating(id, &event.value())) {
                    Ok(()) => typed.set(None),
                    Err(refused) => error.set(Some(refused)),
                }
            },
        }
        p { id: "{field}-error", class: "error rating-error", role: "alert",
            if let Some(error) = error() {
                {tr.sentence(&error)}
            }
        }
    }
}

/// The text `event` pastes, if it has more than one line that is not blank.
fn pasted_lines(event: &Event<ClipboardData>) -> Option<String> {
    let data = event.data();
    let event = data
        .downcast::<web_sys::Event>()?
        .dyn_ref::<web_sys::ClipboardEvent>()?;
    let text = event.clipboard_data()?.get_data("text").ok()?;
    let lines = text.lines().filter(|line| !line.trim().is_empty()).count();
    (lines > 1).then_some(text)
}

/// Scrolls the field of the name into view, once the entrant just added is rendered above it, so
/// that the list growing with the page does not push it out of sight.
fn scroll_to_field() {
    document::eval(
        "requestAnimationFrame(() => document.getElementById('entrant-name')\
         ?.form.scrollIntoView({ block: 'nearest' }))",
    );
}

/// The phases: the form of the first until it is added, then how each is played, where its
/// entrants come from, and a button opening the form of another; and the start.
#[component]
pub fn Phases() -> Element {
    let ctx = use_context::<Ctx>();
    let actions = ctx.actions();
    let asking = use_signal(|| false);
    let phases = ctx.session.read().phases();
    // the form of a further phase, while it is open
    let further = ctx.unadded.further();
    // what keeps the competition from starting, said only to the tab that could start it
    let refusal = ctx
        .changes()
        .then(|| ctx.session.read().start_refusal())
        .flatten()
        .map(|refusal| refusal.text());
    // the start would leave the form of a further phase behind, and what was entered in it, so it
    // waits until the phase is added or discarded; focusable, so that why is said
    let waiting = further.is_some() && actions.start;
    let has_phase = !phases.is_empty();
    // the phases set up under how it is played but not added yet: the start names that step,
    // and a click goes to the button adding them
    let unadded = (!has_phase && ctx.changes())
        .then(|| ctx.unadded.shown(&ctx.session.read()))
        .flatten()
        .map(|played| match played {
            Played::Template(_) => ("start-template-unadded", "#add-template-phases"),
            Played::OwnPhases => ("start-phase-unadded", "#new-phase button[type='submit']"),
        });
    let tr = ctx.translator.read();
    let hint = if waiting {
        Some(tr.get("start-new-phase-open"))
    } else if let Some((key, _)) = unadded {
        Some(tr.get(key))
    } else {
        refusal.map(|refusal| tr.sentence(&refusal))
    };
    let several = phases.len() > 1;
    let basic = *ctx.level.read() == Level::Basic;
    rsx! {
        section { class: "card", aria_labelledby: "phase",
            div { class: "card-heading",
                // focused once the phase is added, unless it can start
                h2 { id: "phase", tabindex: "-1", {tr.get("phases")} }
                LevelChoice {}
            }
            p {
                help::HelpButton { section: help::FORMATS, text: tr.get("formats-explained") }
            }
            if has_phase {
                BasedOn {}
                if basic {
                    BasicView {}
                } else {
                    ol {
                        id: "phases",
                        class: if several { "phases numbered" } else { "phases" },
                        tabindex: "-1",
                        for phase in phases.iter() {
                            li { key: "{phase.id:?}",
                                if several {
                                    h3 { {tr.phase_name(&phase.name)} }
                                    p { class: "sources",
                                        {sources_text(&tr, &phases, &phase.sources)}
                                    }
                                }
                                PhaseSummary { phase: phase.id }
                            }
                        }
                    }
                }
                if let Some(form) = further {
                    h3 { id: "new-phase-heading", {tr.get("new-phase")} }
                    NewPhase {
                        form,
                        on_added: move |()| {
                            ctx.unadded.close_further();
                            focus_later(&["#phases"]);
                        },
                        on_discarded: move |()| {
                            ctx.unadded.close_further();
                            focus_later(&["#add-phase"]);
                        },
                    }
                } else if actions.add_phase {
                    button {
                        id: "add-phase",
                        onclick: move |_| {
                            let form = match ctx.session.peek().phase_form() {
                                Ok(form) => form,
                                Err(error) => {
                                    ctx.act(|_| Err::<(), _>(error));
                                    return;
                                }
                            };
                            // a phase set up by hand needs its name and sources
                            if *ctx.level.peek() < Level::Advanced {
                                ctx.choose_level(Level::Advanced);
                            }
                            ctx.unadded.open_further(form);
                            focus_later(&["#field-name"]);
                        },
                        icons::Plus {}
                        {tr.get("add-phase")}
                    }
                }
            } else {
                HowPlayed {}
            }
            // apart from the phases above it, the card's primary action once a phase is added
            div { class: "start",
                button {
                    id: "start",
                    class: if has_phase { "primary" },
                    disabled: !actions.start && unadded.is_none(),
                    aria_disabled: (waiting || unadded.is_some()).then_some("true"),
                    aria_describedby: hint.is_some().then_some("start-refusal"),
                    onclick: move |_| {
                        if let Some((_, add)) = unadded {
                            focus_later(&[add]);
                        } else if !waiting {
                            ask_or_start(ctx, asking);
                        }
                    },
                    {tr.get("start")}
                }
                AskToStart { open: asking }
                if let Some(hint) = &hint {
                    " "
                    span { id: "start-refusal", class: "hint", {hint.clone()} }
                }
            }
        }
    }
}

/// Starts the competition, or opens the question `asking` first, [`AskToStart`], where a phase
/// starting may end early.
pub fn ask_or_start(ctx: Ctx, mut asking: Signal<bool>) {
    if ctx.session.peek().early_ends_at_start().is_empty() {
        start(ctx);
    } else {
        asking.set(true);
    }
}

/// The question, while `open`, whether to start the competition although a phase may end early.
#[component]
pub fn AskToStart(open: Signal<bool>) -> Element {
    let ctx = use_context::<Ctx>();
    rsx! {
        EarlyEndDialog {
            open,
            phases: ctx.session.read().early_ends_at_start(),
            settings: Place::Phases,
            on_start: move |()| start(ctx),
        }
    }
}

/// Starts the competition and goes to what shows its draw, see [`go_to_opening`], which the setup
/// gives way to.
fn start(ctx: Ctx) {
    if ctx.act(Session::start).is_some() {
        let matches = ctx
            .session
            .peek()
            .phases()
            .iter()
            .flat_map(|phase| &phase.divisions)
            .map(|division| division.matches - division.played)
            .sum();
        let opening = ctx.session.peek().opening_after_start();
        go_to_opening(ctx, opening);
        ctx.announce(Announcement::Started(matches));
    }
}
