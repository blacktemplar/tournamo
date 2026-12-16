//! The floor: the matches to play now of every running phase, or of one, or of a group of one, the
//! most urgent first (see [`Session::floor`](tournament_app::session::Session::floor)), what the
//! phases need of the operator to go on, and the matches waiting for others, folded.

use std::{collections::HashMap, num::NonZeroUsize};

use dioxus::prelude::*;
use tournament_app::{
    i18n::Message as _,
    view::{DivisionRef, Due, MatchesLeft, PhaseState, Scope},
};
use tournament_engine::{MatchId, PhaseId};

use crate::{
    competition::{Ctx, Finished},
    focus::use_focus,
    i18n::t,
    phases::StartPhaseButton,
    places::{Place, go_to_place},
    play::{
        Focus, MatchLine, PairRound, RESULT_ENTRY_OPEN, ResultEntry, ResultEntryToggle,
        divisions_of, remembered,
    },
    team_name,
};

/// How the floor names the phases and their groups: for each phase its name, and the heading of
/// each of its divisions where it has several.
type Names = HashMap<PhaseId, (String, Vec<Option<String>>)>;

/// The floor of the phase numbered `phase` from 1, or of every phase for `None`, of its division
/// `division` alone if given.
#[component]
pub fn Floor(phase: Option<NonZeroUsize>, division: Option<usize>) -> Element {
    let ctx = use_context::<Ctx>();
    let focus = use_signal(|| None::<Focus>);
    let on_heading_mounted = use_focus(focus, Focus::Heading);
    // whether the entry of results typed in is shown, and what is typed into it
    let typing = use_signal(|| remembered(RESULT_ENTRY_OPEN));
    let entry = use_signal(String::new);
    let typed = if typing() {
        entry.read().clone()
    } else {
        String::new()
    };
    let session = ctx.session.read();
    let tr = ctx.translator.read();
    let phases = session.phases();
    let names: Names = phases
        .iter()
        .map(|overview| {
            let headings = divisions_of(&session, &tr, overview.id)
                .into_iter()
                .map(|(_, heading)| heading)
                .collect();
            (overview.id, (tr.phase_name(&overview.name), headings))
        })
        .collect();
    // a phase or a division no longer there shows more
    let scope = match phase.and_then(|number| phases.get(number.get() - 1)) {
        None => Scope::Competition,
        Some(shown) => match division {
            Some(division) if division < shown.divisions.len() && shown.divisions.len() > 1 => {
                Scope::Division(DivisionRef {
                    phase: shown.id,
                    division,
                })
            }
            _ => Scope::Phase(shown.id),
        },
    };
    let floor = session.floor(scope, &typed);
    let winners = session.competition_winners();
    // what the filter offers: every phase played now, and the one shown alone
    let filters: Vec<(String, String)> = phases
        .iter()
        .enumerate()
        .filter(|(_, overview)| {
            overview.state == PhaseState::Running || scope.has_phase(overview.id)
        })
        .flat_map(|(index, overview)| {
            let (name, headings) = &names[&overview.id];
            let number = index + 1;
            let groups = headings
                .iter()
                .enumerate()
                .filter_map(move |(division, heading)| {
                    let heading = heading.as_ref()?;
                    Some((
                        format!("{number}/{division}"),
                        format!("{name} · {heading}"),
                    ))
                });
            std::iter::once((number.to_string(), name.clone())).chain(groups)
        })
        .collect();
    drop(session);
    // the value of the option chosen: the number of the phase, and the index of its division
    let number = phase.map_or(1, NonZeroUsize::get);
    let chosen = match scope {
        Scope::Competition => String::new(),
        Scope::Phase(_) => number.to_string(),
        Scope::Division(division) => format!("{number}/{}", division.division),
    };
    let open = !floor.ready.is_empty() || !floor.waiting.is_empty();
    let (entered, preview, warnings) = match floor.entry {
        Some(entry) => (
            Some(entry.text),
            Some(entry.report.map_err(|why| why.text())),
            entry.warnings,
        ),
        None => (None, None, Vec::new()),
    };
    let to_report = preview
        .as_ref()
        .and_then(|report| report.as_ref().ok())
        .map(|row| row.id);
    // where a match is played, as far as the floor shows several: its phase and its group
    let context = |phase: PhaseId, division: usize| -> Vec<String> {
        let Some((name, headings)) = names.get(&phase) else {
            return Vec::new();
        };
        let mut context = Vec::new();
        if floor.several_phases {
            context.push(name.clone());
        }
        if !matches!(scope, Scope::Division(_))
            && let Some(Some(heading)) = headings.get(division)
        {
            context.push(heading.clone());
        }
        context
    };
    let pair_heading = |division: DivisionRef| -> Option<String> {
        let (name, headings) = names.get(&division.phase)?;
        let heading = headings.get(division.division).cloned().flatten();
        match (floor.several_phases, heading) {
            (true, Some(heading)) => Some(format!("{name} · {heading}")),
            (true, None) => Some(name.clone()),
            (false, heading) => heading,
        }
    };
    let waits_for = |after: &[usize]| {
        let numbers: Vec<_> = after.iter().map(ToString::to_string).collect();
        t!(
            tr,
            "waits-for",
            count = after.len(),
            numbers = numbers.join(", ")
        )
    };
    // each match waiting: its id, number and sides, where it is played and its round, and what it
    // waits for
    let waiting: Vec<_> = floor
        .waiting
        .iter()
        .map(|waiting| {
            let row = &waiting.row;
            let mut meta = context(row.phase, row.division);
            meta.push(match &row.stage {
                Some(stage) => tr.stage(stage),
                None => t!(tr, "round", round = row.round),
            });
            let sides = (team_name(&tr, &row.a), team_name(&tr, &row.b));
            (row.id, row.number, sides, meta, waits_for(&waiting.after))
        })
        .collect();
    let versus = format!(" {} ", tr.get("versus"));
    // where the focus goes once a result is reported by the buttons of a match
    let after = |next: Option<MatchId>| next.map_or(Focus::Heading, Focus::Report);
    let left = |left: &MatchesLeft| match &left.team {
        Some(team) => t!(
            tr,
            "matches-left-for",
            count = left.matches,
            team = team_name(&tr, team)
        ),
        None => t!(tr, "matches-left-each", count = left.matches),
    };
    rsx! {
        if let Some(winners) = winners {
            div { class: "narrow-page", Finished { winners } }
        }
        section { class: "card floor", aria_labelledby: "matches",
            div { class: "card-heading",
                // focused at the start
                h2 { id: "matches", tabindex: "-1", {tr.get("matches")} }
                if open {
                    ResultEntryToggle { open: typing }
                }
            }
            if typing() && open {
                ResultEntry {
                    scope,
                    draws: floor.draws,
                    scores: floor.scores,
                    entry,
                    preview: preview.clone(),
                    warnings,
                    focus,
                }
            }
            if filters.len() > 1 {
                div { class: "toolbar",
                    label { r#for: "floor-filter", {tr.get("matches-of")} }
                    select {
                        id: "floor-filter",
                        onchange: move |event| {
                            let value = event.value();
                            let mut parts = value.split('/');
                            let phase = parts.next().and_then(|number| number.parse().ok());
                            let division = parts.next().and_then(|index| index.parse().ok());
                            go_to_place(ctx, Place::Matches { phase, division });
                        },
                        option { value: "", selected: chosen.is_empty(), {tr.get("all-phases")} }
                        for (value , label) in filters {
                            option {
                                key: "{value}",
                                selected: value == chosen,
                                value: "{value}",
                                {label}
                            }
                        }
                    }
                }
            }
            if !floor.due.is_empty() {
                ul { class: "due",
                    for due in floor.due {
                        li {
                            match due {
                                Due::Pair(to_pair) => rsx! {
                                    PairRound {
                                        heading: pair_heading(to_pair.division),
                                        to_pair,
                                        chosen: None,
                                        focus,
                                    }
                                },
                                Due::Start(phase) => rsx! {
                                    StartPhaseButton { phase, primary: true }
                                },
                            }
                        }
                    }
                }
            }
            // focused once no match shown is left without a result, so that the focus is not lost
            h3 { id: "ready", tabindex: "-1", onmounted: on_heading_mounted,
                match &entered {
                    Some(text) => t!(tr, "entry-found", text = text.as_str()),
                    None => t!(tr, "ready-heading", count = floor.ready.len()),
                }
            }
            if let Some(text) = &entered {
                if floor.found.is_empty() {
                    p { class: "empty", {t!(tr, "entry-nothing-found", text = text.as_str())} }
                } else {
                    ol { id: "match-list", class: "match-list",
                        for listed in floor.found {
                            MatchLine {
                                key: "{listed.row.id:?}",
                                division: None,
                                with_round: true,
                                with_stage: listed.row.stage.is_some(),
                                context: context(listed.row.phase, listed.row.division),
                                focus,
                                after_report: after(listed.next_open),
                                to_report: to_report == Some(listed.row.id),
                                row: listed.row,
                            }
                        }
                    }
                }
            } else {
                if floor.ready.is_empty() {
                    p { class: "empty",
                        if open {
                            {tr.get("nothing-ready")}
                        } else {
                            {tr.get("nothing-to-play")}
                        }
                    }
                } else {
                    ol { id: "match-list", class: "match-list",
                        for ready in floor.ready {
                            MatchLine {
                                key: "{ready.listed.row.id:?}",
                                division: None,
                                with_round: true,
                                with_stage: ready.listed.row.stage.is_some(),
                                context: context(ready.listed.row.phase, ready.listed.row.division),
                                note: ready.left.as_ref().map(left),
                                focus,
                                after_report: after(ready.listed.next_open),
                                to_report: false,
                                row: ready.listed.row,
                            }
                        }
                    }
                }
                if !waiting.is_empty() {
                    details { class: "waiting",
                        summary { {t!(tr, "waiting-heading", count = waiting.len())} }
                        // a line each, without buttons, since they are played later
                        ul { id: "waiting-list",
                            for (id , number , (a , b) , meta , note) in waiting {
                                li { key: "{id:?}", class: "waiting-match",
                                    span { class: "match-label",
                                        {tr.get("match")}
                                        " "
                                        span { class: "number", "{number}" }
                                    }
                                    span { class: "sides",
                                        {a}
                                        span { aria_hidden: "true", " – " }
                                        span { class: "visually-hidden", {versus.clone()} }
                                        {b}
                                    }
                                    span { class: "meta",
                                        for (index , part) in meta.into_iter().enumerate() {
                                            span { key: "{index}", {part} }
                                        }
                                        span { class: "note", {note} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
