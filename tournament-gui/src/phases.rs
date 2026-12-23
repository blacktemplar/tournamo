//! The phases of a competition after its start: the links to each and to the ranking, starting a
//! phase, and the ranking of the competition.

use std::num::NonZeroUsize;

use dioxus::prelude::*;
use tournament_app::{
    error::StartPhaseError,
    i18n::{Message as _, Text, Translator, capitalized},
    session::Session,
    view::{PhaseName, PhaseOverview, PlacedRow, SourceRow},
};
use tournament_engine::PhaseId;

use crate::{
    announcement::Announcement,
    competition::Ctx,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    copy::CopyTable,
    focus::focus_later,
    i18n::t,
    places::{Place, go_to_opening, go_to_place},
    play::MedalOf,
    team_name,
};

/// Where a phase takes its entrants from, as a list says it, e.g. "Places 1–8 of Group phase".
pub fn sources_text(tr: &Translator, phases: &[PhaseOverview], sources: &[SourceRow]) -> String {
    let name_of = |id| {
        phases
            .iter()
            .find(|phase| phase.id == id)
            .map(|phase| &phase.name)
    };
    let texts: Vec<_> = sources
        .iter()
        .filter_map(|source| source.text(name_of))
        .map(|text| tr.text(&text))
        .collect();
    capitalized(&texts.join(&tr.get("list-separator")))
}

/// The button starting the phase `phase`, the primary action where `primary`: `aria-disabled`
/// with the reason while it cannot start; a tie at a cut is asked about first, then that the
/// phase may end early.
#[component]
pub fn StartPhaseButton(phase: PhaseId, primary: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let mut tie = use_signal(|| None::<Text>);
    let mut ending_early = use_signal(|| false);
    let refusal = ctx.session.read().start_phase_refusal(phase);
    let refused = match &refusal {
        None | Some(StartPhaseError::CutThroughTie(_)) => None,
        Some(refusal) => Some(refusal.text()),
    };
    let name = ctx.session.read().name_of_phase(phase);
    let tr = ctx.translator.read();
    let label = match &name {
        Some(name) => t!(tr, "start-phase", phase = tr.phase_name(name)),
        None => tr.get("start"),
    };
    let disabled = !ctx.changes() || refused.is_some();
    let described = format!("start-refusal-{}", phase_id_text(phase));
    let start = move || {
        if ctx
            .act(move |session: &mut Session| session.start_phase(phase))
            .is_some()
        {
            let session = ctx.session.peek();
            let phases = session.phases();
            let matches =
                phases
                    .iter()
                    .find(|overview| overview.id == phase)
                    .map_or(0, |overview| {
                        overview
                            .divisions
                            .iter()
                            .map(|division| division.matches - division.played)
                            .sum()
                    });
            let opening = session.opening_view(phase).map(|view| (phase, view));
            drop(session);
            // what shows its draw, whatever else is running
            go_to_opening(ctx, opening);
            ctx.announce(Announcement::StartedPhase(name.clone(), matches));
        }
    };
    let ask_or_start = {
        let start = start.clone();
        move || {
            if ctx.session.peek().may_end_early(phase) {
                ending_early.set(true);
            } else {
                start();
            }
        }
    };
    let mut start_after_tie = ask_or_start.clone();
    let mut ask_or_start = ask_or_start;
    rsx! {
        button {
            class: if primary { "primary" },
            aria_disabled: disabled.then_some("true"),
            aria_describedby: refused.is_some().then(|| described.clone()),
            onclick: move |_| {
                if disabled {
                    return;
                }
                // bound first: a guard in the scrutinee lives through the arms, and starting
                // writes the session
                let refusal = ctx.session.peek().start_phase_refusal(phase);
                match refusal {
                    Some(warning @ StartPhaseError::CutThroughTie(_)) => {
                        tie.set(Some(warning.text()));
                    }
                    _ => ask_or_start(),
                }
            },
            {label}
        }
        if let Some(refused) = &refused {
            " "
            span { id: "{described}", class: "hint", {tr.sentence(refused)} }
        }
        Dialog {
            open: Some(tie.read().is_some()),
            on_open_change: move |open: bool| {
                if !open {
                    tie.set(None);
                }
            },
            DialogTitle { {tr.get("tie-at-cut-title")} }
            DialogDescription {
                if let Some(tie) = tie() {
                    {tr.sentence(&tie)}
                }
                " "
                {tr.get("tie-at-cut-description")}
            }
            div { class: "dialog-buttons",
                button {
                    class: "primary",
                    onclick: move |_| {
                        tie.set(None);
                        start_after_tie();
                    },
                    {tr.get("start-anyway")}
                }
                button { onclick: move |_| tie.set(None), {tr.get("cancel")} }
            }
        }
        if let Some(name) = ctx.session.read().name_of_phase(phase) {
            EarlyEndDialog {
                open: ending_early,
                settings: Place::Phase {
                    number: NonZeroUsize::new(name.number),
                    view: None,
                    division: None,
                },
                phases: vec![name],
                on_start: move |()| start(),
            }
        }
    }
}

/// The question, while `open`, whether to start `phases` (`on_start`) although they may end early,
/// or first to change their rounds or format, at `settings`, or before the start of the
/// competition to add more entrants.
#[component]
pub fn EarlyEndDialog(
    open: Signal<bool>,
    phases: Vec<PhaseName>,
    settings: Place,
    on_start: EventHandler<()>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let several = session.phases().len() > 1;
    let started = session.competition().is_started();
    drop(session);
    let tr = ctx.translator.read();
    let names = several.then(|| {
        let names: Vec<_> = phases.iter().map(|name| tr.phase_name(name)).collect();
        t!(
            tr,
            "may-end-early-phases",
            phases = names.join(&tr.get("list-separator"))
        )
    });
    let mut go = move |place, focus: &'static str| {
        open.set(false);
        go_to_place(ctx, place);
        focus_later(&[focus]);
    };
    rsx! {
        Dialog {
            open: Some(open()),
            on_open_change: move |now: bool| open.set(now),
            DialogTitle { {tr.get("may-end-early-title")} }
            DialogDescription {
                if let Some(names) = names {
                    {names}
                    " "
                }
                {tr.get("may-end-early")}
                " "
                {tr.get("may-end-early-later")}
            }
            div { class: "dialog-buttons",
                button {
                    class: "primary",
                    onclick: move |_| {
                        open.set(false);
                        on_start.call(());
                    },
                    {tr.get("start-anyway")}
                }
                if !started {
                    button {
                        onclick: move |_| go(Place::Entrants, "#entrant-name"),
                        {tr.get("add-entrants")}
                    }
                }
                button {
                    onclick: move |_| go(settings, "#phase"),
                    {tr.get("change-rounds-or-format")}
                }
                button { onclick: move |_| open.set(false), {tr.get("cancel")} }
            }
        }
    }
}

/// The id of `phase` as the id of an element takes it.
pub fn phase_id_text(phase: PhaseId) -> String {
    format!("{phase:?}")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// The ranking of the competition: every entrant's place, the phase they reached, and a note
/// while it is not final with, for each phase entrants wait for, what it waits for itself.
#[component]
pub fn Ranking() -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let ranking = session.ranking();
    let phases = session.phases();
    // for each phase rows wait for, what it waits for itself, in the order of the phases
    let waiting: Vec<Text> = phases
        .iter()
        .filter(|phase| {
            ranking
                .rows
                .iter()
                .any(|row| row.waiting && row.phase == phase.id)
        })
        .filter_map(|phase| match session.start_phase_refusal(phase.id)? {
            refusal @ StartPhaseError::Waiting(_) => Some(
                Text::new("ranking-phase-waits")
                    .with("phase", phase.name.clone())
                    .with("why", refusal.text()),
            ),
            _ => None,
        })
        .collect();
    drop(session);
    let tr = ctx.translator.read();
    // the phase a row reached, or waits for
    let reached = |row: &PlacedRow| {
        let phase = phases.iter().find(|phase| phase.id == row.phase)?;
        let name = tr.phase_name(&phase.name);
        Some(if row.waiting {
            t!(tr, "phase-not-started-yet", phase = name.as_str())
        } else {
            name
        })
    };
    // the table as text to copy, as it shows it
    let copied: Vec<Vec<String>> = std::iter::once(vec![
        tr.get("place"),
        tr.get("name"),
        tr.get("phase-reached"),
    ])
    .chain(ranking.rows.iter().map(|row| {
        vec![
            row.place.to_string(),
            team_name(&tr, &row.entrants),
            reached(row).unwrap_or_default(),
        ]
    }))
    .collect();
    let copy_label = t!(tr, "copy-table", table = tr.get("ranking").as_str());
    rsx! {
        section { class: "card fits", aria_labelledby: "ranking",
            h2 { id: "ranking", tabindex: "-1", {tr.get("ranking")} }
            if !ranking.is_final {
                p { class: "hint", {tr.get("ranking-provisional")} }
            }
            for why in &waiting {
                p { class: "hint", {tr.sentence(why)} }
            }
            div {
                class: "scroll",
                role: "group",
                tabindex: "0",
                aria_labelledby: "ranking",
                table { id: "ranking-list", class: "standing-list ranking-list",
                    caption { class: "visually-hidden", {tr.get("ranking")} }
                    thead {
                        tr {
                            th { class: "rank", scope: "col", {tr.get("place")} }
                            th { class: "name", scope: "col", {tr.get("name")} }
                            th { class: "phase", scope: "col", {tr.get("phase-reached")} }
                        }
                    }
                    tbody {
                        for row in ranking.rows {
                            tr { class: if row.medal.is_some() { "podium" },
                                td { class: "rank",
                                    if let Some(medal) = row.medal {
                                        MedalOf { medal, rank: row.place.get() }
                                    } else {
                                        span { class: "place", "{row.place}" }
                                    }
                                }
                                th { class: "name", scope: "row",
                                    {team_name(&tr, &row.entrants)}
                                }
                                td { class: "phase words", {reached(&row)} }
                            }
                        }
                    }
                }
            }
            CopyTable { label: copy_label, rows: copied }
        }
    }
}
