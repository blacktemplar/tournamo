//! The overview of a competition, its home: before the start what is left to set up, a step each;
//! while it runs what needs the operator now and how far each phase is; once finished who won and
//! the podium.

use dioxus::prelude::*;
use tournament_app::{
    error::StartPhaseError,
    i18n::{Message as _, PluginText, capitalized},
    view::{Due, PlacedRow, Scope},
};

use crate::{
    competition::{Ctx, Finished},
    focus::use_focus,
    i18n::t,
    icons,
    phase::{PhaseScale, ScaleOf},
    phases::StartPhaseButton,
    places::{PhaseList, Place},
    play::{Focus, MedalOf, PairRound, divisions_of},
    setup, team_name,
};

/// The overview of the competition open.
#[component]
pub fn Overview() -> Element {
    let ctx = use_context::<Ctx>();
    if !ctx.session.read().competition().is_started() {
        return rsx! {
            div { class: "narrow-page", Checklist {} }
        };
    }
    let winners = ctx.session.read().competition_winners();
    let podium = ctx.session.read().podium();
    rsx! {
        if let Some(winners) = winners {
            Finished { winners }
        }
        // what needs the operator first, where there is room beside the phases
        div { class: "columns overview",
            if let Some(rows) = podium {
                Podium { rows }
            } else {
                NeedsNow {}
            }
            PhaseList { adding: false }
        }
    }
}

/// What is set up of the competition before its start, a step each: its entrants and how it is
/// played, each leading to its page, then the start.
#[component]
fn Checklist() -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let checklist = session.checklist();
    let phases = session.phases();
    let tr = ctx.translator.read();
    let based_on = session.based_on(&tr);
    drop(session);
    let actions = ctx.actions();
    let asking = use_signal(|| false);
    // the phase starting with the competition, of which the start says how long it takes
    let starting = phases
        .iter()
        .find(|phase| phase.sources.iter().all(|source| source.phase.is_none()))
        .map(|phase| phase.id);
    let entrants = match (checklist.entrants, checklist.rated) {
        (0, _) => tr.get("checklist-no-entrants"),
        (count, 0) => t!(tr, "checklist-entrants", count = count),
        (count, rated) => t!(tr, "checklist-entrants-rated", count = count, rated = rated),
    };
    let played = if checklist.is_played() {
        let names = phases
            .iter()
            .map(|phase| tr.phase_name(&phase.name))
            .collect::<Vec<_>>()
            .join(&tr.get("list-separator"));
        match based_on {
            Some(based_on) => t!(
                tr,
                "checklist-template",
                template = capitalized(&tr.plugin(
                    based_on.template.id,
                    PluginText::Label,
                    based_on.template.label,
                )),
                phases = names
            ),
            None => names,
        }
    } else {
        tr.get("checklist-not-chosen")
    };
    // what keeps the competition from starting, said only to the tab that could start it
    let refusal = checklist
        .refusal
        .as_ref()
        .filter(|_| ctx.changes())
        .map(|refusal| tr.sentence(&refusal.text()));
    let described = refusal.is_some().then_some("start-refusal");
    rsx! {
        section { class: "card checklist", aria_labelledby: "get-ready",
            h2 { id: "get-ready", tabindex: "-1", {tr.get("get-ready")} }
            p { class: "hint", {tr.get("get-ready-hint")} }
            ol { class: "steps",
                Step {
                    number: 1,
                    done: checklist.has_entrants(),
                    title: tr.get("entrants"),
                    text: rsx! {
                        {entrants}
                    },
                    a {
                        class: "button",
                        href: "#{ctx.fragment(Place::Entrants)}",
                        // the name starting with what shows
                        aria_label: if checklist.entrants == 0 {
                            tr.get("add-entrants")
                        } else {
                            tr.get("edit-entrants")
                        },
                        if checklist.entrants == 0 {
                            {tr.get("add")}
                        } else {
                            {tr.get("edit")}
                        }
                    }
                }
                Step {
                    number: 2,
                    done: checklist.is_played(),
                    title: tr.get("how-it-is-played"),
                    text: rsx! {
                        {played}
                    },
                    a {
                        class: "button",
                        href: "#{ctx.fragment(Place::Phases)}",
                        aria_label: if checklist.phases == 0 {
                            tr.get("choose-how-played")
                        } else {
                            tr.get("change-how-played")
                        },
                        if checklist.phases == 0 {
                            {tr.get("choose")}
                        } else {
                            {tr.get("change")}
                        }
                    }
                }
                Step {
                    number: 3,
                    done: false,
                    title: tr.get("start"),
                    text: rsx! {
                        if let Some(refusal) = refusal {
                            span { id: "start-refusal", {refusal} }
                        } else if let Some(phase) = starting {
                            PhaseScale { of: ScaleOf::Added(phase) }
                        }
                    },
                    button {
                        id: "start",
                        class: "primary",
                        disabled: !actions.start,
                        aria_describedby: described,
                        onclick: move |_| setup::ask_or_start(ctx, asking),
                        {tr.get("start")}
                    }
                    setup::AskToStart { open: asking }
                }
            }
        }
    }
}

/// A step of the checklist, numbered `number`, ticked once `done`: its `title`, `text` saying
/// where it stands, and `children` doing it.
#[component]
fn Step(number: usize, done: bool, title: String, text: Element, children: Element) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        li { class: if done { "step done" } else { "step" },
            span { class: "step-mark", aria_hidden: "true",
                if done {
                    icons::Check {}
                } else {
                    "{number}"
                }
            }
            div { class: "step-text",
                h3 {
                    {title}
                    if done {
                        span { class: "visually-hidden", {tr.get("step-done")} }
                    }
                }
                div { class: "hint", {text} }
            }
            div { class: "step-action", {children} }
        }
    }
}

/// What needs the operator now: the rounds to pair, the phases that can start, each with the
/// ties its cuts go through, and the matches ready to play.
#[component]
fn NeedsNow() -> Element {
    let ctx = use_context::<Ctx>();
    let focus = use_signal(|| None::<Focus>);
    let on_heading_mounted = use_focus(focus, Focus::Heading);
    let session = ctx.session.read();
    let tr = ctx.translator.read();
    let due = session.due(Scope::Competition);
    let ready = session.ready_count();
    let several = session.phases().len() > 1;
    // the heading of a round to pair: its phase where there are several, and its group
    let pair_heading = |to_pair: &tournament_app::view::RoundToPair| {
        let phase = to_pair.division.phase;
        let name = session
            .name_of_phase(phase)
            .filter(|_| several)
            .map(|name| tr.phase_name(&name));
        let group = divisions_of(&session, &tr, phase)
            .into_iter()
            .nth(to_pair.division.division)
            .and_then(|(_, heading)| heading);
        match (name, group) {
            (Some(name), Some(group)) => Some(format!("{name} · {group}")),
            (name, group) => name.or(group),
        }
    };
    let items: Vec<_> = due
        .into_iter()
        .map(|due| match due {
            Due::Pair(to_pair) => {
                let heading = pair_heading(&to_pair);
                (
                    due_key(&to_pair),
                    rsx! {
                        PairRound { heading, to_pair, chosen: None, focus }
                    },
                )
            }
            Due::Start(phase) => {
                let tie = match session.start_phase_refusal(phase) {
                    Some(tie @ StartPhaseError::CutThroughTie(_)) => Some(tr.sentence(&tie.text())),
                    _ => None,
                };
                (
                    format!("{phase:?}"),
                    rsx! {
                        StartPhaseButton { phase, primary: true }
                        if let Some(tie) = tie {
                            p { class: "warnings", {tie} }
                        }
                    },
                )
            }
        })
        .collect();
    drop(session);
    let nothing = items.is_empty() && ready == 0;
    rsx! {
        section { class: "card needs", aria_labelledby: "needs",
            // focused once a round is paired, whose button is gone then
            h2 { id: "needs", tabindex: "-1", onmounted: on_heading_mounted,
                {tr.get("needs-you-now")}
            }
            if !items.is_empty() {
                ul { class: "due",
                    for (key , item) in items {
                        li { key: "{key}", {item} }
                    }
                }
            }
            if ready > 0 {
                div { class: "needs-ready",
                    p { {t!(tr, "ready-to-play", count = ready)} }
                    a {
                        class: "button",
                        href: "#{ctx.fragment(Place::MATCHES)}",
                        onclick: move |_| ctx.forget_announcement(),
                        {tr.get("matches")}
                    }
                }
            }
            if nothing {
                p { class: "empty", {tr.get("nothing-needs-you")} }
            }
        }
    }
}

/// The key of a round to pair among what needs the operator.
fn due_key(to_pair: &tournament_app::view::RoundToPair) -> String {
    format!(
        "{:?}/{}/{}",
        to_pair.division.phase, to_pair.division.division, to_pair.round
    )
}

/// The first three places of a finished competition, `rows`, best first, each with its medal.
#[component]
fn Podium(rows: Vec<PlacedRow>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        section { class: "card podium", aria_labelledby: "podium",
            h2 { id: "podium", {tr.get("podium")} }
            ol { class: "podium-list",
                for (index , row) in rows.into_iter().enumerate() {
                    li { key: "{index}",
                        if let Some(medal) = row.medal {
                            MedalOf { medal, rank: row.place.get() }
                        }
                        span { class: "name", {team_name(&tr, &row.entrants)} }
                    }
                }
            }
            a {
                class: "button",
                href: "#{ctx.fragment(Place::Ranking)}",
                onclick: move |_| ctx.forget_announcement(),
                {tr.get("whole-ranking")}
            }
        }
    }
}
