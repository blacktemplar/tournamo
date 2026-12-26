//! The floor: what is played now of every running phase, or of one, or of a group of one, and below
//! it what to play next, in the order of play (see
//! [`Session::floor`](tournament_app::session::Session::floor)), with what the phases need of the
//! operator to go on. A match is started from its row, at a court or table that is free where they
//! are listed.

use std::{collections::HashMap, num::NonZeroUsize};

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Message as _, Translator},
    view::{BracketEntry, DivisionRef, Due, MatchToCome, MatchesLeft, PhaseState, Scope, Turn},
};
use tournament_engine::{MatchId, PhaseId};

use crate::{
    bracket::entry_text,
    competition::{Ctx, Finished},
    courts::{CourtsButton, SendDialog, StartButton, StartFrom, clock_time},
    focus::{focus_later, use_focus},
    i18n::t,
    phases::StartPhaseButton,
    places::{Place, go_to_place},
    play::{
        Focus, MatchLine, MatchList, PairRound, RESULT_ENTRY_OPEN, ResultEntry, ResultEntryToggle,
        headed_divisions, remembered,
    },
    team_name,
};

/// How the floor names the phases and their groups: for each phase its name, and the heading of
/// each of its divisions where it has several.
type Names = HashMap<PhaseId, (String, Vec<Option<String>>)>;

/// How many of the matches to play next are shown, and how many more each time more are asked for:
/// a large round robin has thousands.
const SHOWN_AT_ONCE: usize = 50;

/// The floor of the phase numbered `phase` from 1, or of every phase for `None`, of its division
/// `division` alone if given.
#[component]
pub fn Floor(phase: Option<NonZeroUsize>, division: Option<usize>) -> Element {
    let ctx = use_context::<Ctx>();
    let focus = use_signal(|| None::<Focus>);
    let on_heading_mounted = use_focus(focus, Focus::Heading);
    // whether the entry of results typed in is unfolded where it folds, and what is typed into it
    let typing = use_signal(|| remembered(RESULT_ENTRY_OPEN));
    let entry = use_signal(String::new);
    let mut shown = use_signal(|| SHOWN_AT_ONCE);
    // the match the dialog sending it to a court or table is open for
    let asked = use_signal(|| None);
    let typed = entry.read().clone();
    let session = ctx.session.read();
    let tr = ctx.translator.read();
    let phases = session.phases();
    let names: Names = phases
        .iter()
        .map(|overview| {
            let headings = headed_divisions(&tr, overview)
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
    let floor = session.floor(scope, &typed, shown());
    let winners = session.competition_winners();
    let with_courts = !session.places().is_empty();
    let at_once = session.plays_round_at_once();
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
    let finished = winners.is_some();
    drop(session);
    // the value of the option chosen: the number of the phase, and the index of its division
    let number = phase.map_or(1, NonZeroUsize::get);
    let chosen = match scope {
        Scope::Competition => String::new(),
        Scope::Phase(_) => number.to_string(),
        Scope::Division(division) => format!("{number}/{}", division.division),
    };
    let open = !floor.playing.is_empty() || floor.open_count > 0;
    // those of brackets to come last
    let listed = floor.open_count + floor.to_come_count;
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
    let start = |first: Option<StartButton>, elsewhere: bool| {
        Some(StartFrom {
            first,
            elsewhere,
            asked,
        })
    };
    // a round played at once needs no start; else without courts listed a match is started at none,
    // with them at one that is free
    let start_open = match floor.free.as_slice() {
        _ if at_once => None,
        [] if !with_courts => start(Some(StartButton::Start), false),
        [] => None,
        [first, others @ ..] => start(Some(StartButton::SendTo(first.clone())), !others.is_empty()),
    };
    let by_dialog = with_courts && !at_once;
    // where the focus goes once a result is reported by the buttons of a match
    let after = |next: Option<MatchId>| next.map_or(Focus::Heading, Focus::Report);
    // why a match comes where it comes, or cannot be played yet
    let note = |turn: &Turn| match turn {
        Turn::Ready { left, .. } => left.as_ref().map(|left| matches_left(&tr, left)),
        Turn::OutOfTurn { after } => Some(comes_after(&tr, after)),
        Turn::Blocked(by) => {
            let players: Vec<_> = by
                .iter()
                .map(|(player, number)| {
                    let player = team_name(&tr, std::slice::from_ref(player));
                    t!(tr, "player-in-match", player = player, number = *number)
                })
                .collect();
            Some(t!(
                tr,
                "players-playing",
                count = by.len(),
                players = players.join(", ")
            ))
        }
    };
    rsx! {
        if let Some(winners) = winners {
            Finished { winners }
        }
        section { class: "card floor narrow-page", aria_labelledby: "matches",
            div { class: "card-heading",
                // focused at the start
                h2 { id: "matches", tabindex: "-1", {tr.get("matches")} }
                if !finished {
                    CourtsButton {}
                }
                if open {
                    ResultEntryToggle { open: typing, entry }
                }
            }
            if open {
                ResultEntry {
                    folded: !typing(),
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
            // while a result is typed, those being played are among the matches it fits
            if entered.is_none() && !floor.playing.is_empty() {
                h3 { id: "playing", {t!(tr, "playing-heading", count = floor.playing.len())} }
                MatchList { id: "playing-list",
                    for playing in floor.playing {
                        MatchLine {
                            key: "{playing.listed.row.id:?}",
                            division: None,
                            with_round: true,
                            with_stage: playing.listed.row.stage.is_some(),
                            context: context(playing.listed.row.phase, playing.listed.row.division),
                            note: playing
                                .since
                                .map(|since| t!(tr, "playing-since", time = clock_time(since))),
                            board: playing.listed.board,
                            // by the dialog, which offers the courts, where there are any
                            start: if by_dialog || playing.listed.row.place.is_some() {
                                start(None, true)
                            } else {
                                start(Some(StartButton::TakeBack), false)
                            },
                            focus,
                            after_report: after(playing.listed.next_open),
                            to_report: false,
                            row: playing.listed.row,
                        }
                    }
                }
            }
            // focused once no match shown is left without a result, so that the focus is not lost
            h3 { id: "upcoming", tabindex: "-1", onmounted: on_heading_mounted,
                match &entered {
                    Some(text) => t!(tr, "entry-found", text = text.as_str()),
                    None => t!(
                        tr,
                        "upcoming-heading",
                        count = listed,
                        ready = floor.ready_count
                    ),
                }
            }
            if let Some(text) = &entered {
                if floor.found.is_empty() {
                    p { class: "empty", {t!(tr, "entry-nothing-found", text = text.as_str())} }
                } else {
                    MatchList { id: "match-list",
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
                                board: listed.board,
                                row: listed.row,
                            }
                        }
                    }
                }
            } else if listed == 0 {
                p { class: "empty",
                    if open {
                        {tr.get("nothing-upcoming")}
                    } else {
                        {tr.get("nothing-to-play")}
                    }
                }
            } else {
                MatchList { id: "match-list",
                    for upcoming in floor.upcoming {
                        MatchLine {
                            key: "{upcoming.row.id:?}",
                            division: None,
                            with_round: true,
                            with_stage: upcoming.row.stage.is_some(),
                            context: context(upcoming.row.phase, upcoming.row.division),
                            note: note(&upcoming.turn),
                            board: upcoming.board,
                            start: (!matches!(upcoming.turn, Turn::Blocked(_)))
                                .then(|| start_open.clone())
                                .flatten(),
                            focus,
                            after_report: match upcoming.turn {
                                Turn::Ready { next_ready, .. } => after(next_ready),
                                Turn::OutOfTurn { .. } | Turn::Blocked(_) => Focus::Heading,
                            },
                            to_report: false,
                            turn: upcoming.turn,
                            row: upcoming.row,
                        }
                    }
                    for to_come in floor.to_come {
                        ToComeLine {
                            key: "{to_come.number}",
                            context: context(to_come.phase, to_come.division),
                            // where its sides do not say it
                            note: to_come
                                .sides
                                .iter()
                                .all(|side| matches!(side, BracketEntry::Team(_)))
                                .then(|| comes_after(&tr, &to_come.after)),
                            to_come,
                        }
                    }
                }
                if shown() < listed {
                    button {
                        id: "show-more",
                        r#type: "button",
                        onclick: move |_| {
                            let first_new = shown() + 1;
                            shown += SHOWN_AT_ONCE;
                            let in_first_new = format!(
                                "#match-list > li:nth-child({first_new}) button:enabled",
                            );
                            let to_come = format!("#match-list > .to-come:nth-child({first_new})");
                            focus_later(&[&in_first_new, &to_come, "#upcoming"]);
                        },
                        {tr.get("show-more")}
                    }
                }
            }
            SendDialog { asked }
        }
    }
}

/// Says which matches, those numbered `after`, a match comes after.
fn comes_after(tr: &Translator, after: &[usize]) -> String {
    let numbers: Vec<_> = after.iter().map(ToString::to_string).collect();
    t!(
        tr,
        "waits-for",
        count = after.len(),
        numbers = numbers.join(", ")
    )
}

/// Says how many matches the players of a match have left.
fn matches_left(tr: &Translator, left: &MatchesLeft) -> String {
    // also the rounds not scheduled yet, which not everyone may play
    let at_most = if left.at_most { "yes" } else { "no" };
    match &left.team {
        Some(team) => t!(
            tr,
            "matches-left-for",
            count = left.matches,
            most = at_most,
            team = team_name(tr, team)
        ),
        None => t!(
            tr,
            "matches-left-each",
            count = left.matches,
            most = at_most
        ),
    }
}

/// A match of a bracket still to come: its number, who plays it or where they come from, and its
/// stage, with nothing to report yet.
#[component]
fn ToComeLine(to_come: MatchToCome, context: Vec<String>, note: Option<String>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    // in full, without the columns and lines that explain the short form in the bracket
    let side = |side: &BracketEntry| match side {
        BracketEntry::WinnerOf(number) => t!(tr, "to-come-winner", number = *number),
        BracketEntry::LoserOf(number) => t!(tr, "to-come-loser", number = *number),
        known => entry_text(&tr, known),
    };
    let class = |side: &BracketEntry| match side {
        BracketEntry::Team(_) => "",
        _ => "pending",
    };
    let [a, b] = &to_come.sides;
    rsx! {
        li { class: "match to-come",
            // focused as the first shown by "Show more", without a button to get the focus
            tabindex: "-1",
            div { class: "match-heading",
                div { class: "match-where",
                    span { class: "match-label",
                        {tr.get("match")}
                        " "
                        span { class: "number", "{to_come.number}" }
                    }
                    span { class: "meta",
                        for (index , part) in context.into_iter().enumerate() {
                            span { key: "{index}", class: "context", {part} }
                        }
                        if let Some(stage) = &to_come.stage {
                            span { class: "stage", {tr.stage(stage)} }
                        }
                        if to_come.only_if_needed {
                            span { class: "if-needed", {tr.get("if-needed")} }
                        }
                        if let Some(note) = note {
                            span { class: "note", {note} }
                        }
                    }
                }
            }
            span { class: "side a {class(a)}", {side(a)} }
            span { class: "versus", aria_hidden: "true", "–" }
            span { class: "visually-hidden", {tr.get("versus")} }
            span { class: "side b {class(b)}", {side(b)} }
        }
    }
}
