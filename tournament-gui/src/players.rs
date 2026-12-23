//! A started phase's players: its absences, marked and changed here, who joined it late, and who
//! plays in it, with what each is in the round to come.

use std::num::NonZeroU32;

use dioxus::prelude::*;
use tournament_app::view::{PlayerRow, PlayerStatus};
use tournament_engine::PhaseId;

use crate::{
    absences::{Absences, kind_name, rounds_text},
    competition::Ctx,
    i18n::t,
    places::Place,
    play::divisions_of,
    team_name,
};

/// The players of the phase shown, those of its division `only` in the list of who plays.
#[component]
pub fn Players(only: Option<usize>) -> Element {
    let ctx = use_context::<Ctx>();
    let Some(phase) = ctx.phase() else {
        return rsx! {};
    };
    let Some(players) = ctx.session.read().players(phase) else {
        return rsx! {};
    };
    let takes_late = ctx.session.read().late_entry(phase).is_some();
    let late: Vec<PlayerRow> = players
        .rows
        .iter()
        .filter(|row| row.joined_late)
        .cloned()
        .collect();
    let rows: Vec<PlayerRow> = players
        .rows
        .into_iter()
        .filter(|row| {
            only.is_none_or(|only| {
                row.division
                    .is_none_or(|division| division.division == only)
            })
        })
        .collect();
    rsx! {
        div { class: "columns players",
            div { class: "stack",
                Absences { phase, finished: players.round.is_none() }
                if takes_late || !late.is_empty() {
                    JoinedLate { phase, late }
                }
            }
            WhoPlays { round: players.round.map(NonZeroU32::get), rows, all: only.is_none() }
        }
    }
}

/// Who joined the phase `phase` late, `late`, with the rounds each missed.
#[component]
fn JoinedLate(phase: PhaseId, late: Vec<PlayerRow>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let headings = divisions_of(&ctx.session.read(), &tr, phase);
    rsx! {
        section { class: "card joined-late", aria_labelledby: "joined-late",
            h2 { id: "joined-late", {tr.get("joined-late")} }
            if late.is_empty() {
                p { class: "empty", {tr.get("nobody-joined-late")} }
            } else {
                ul { id: "late-list", class: "late-list",
                    for (position , row) in late.into_iter().enumerate() {
                        li { key: "{position}",
                            span { class: "name", {team_name(&tr, &row.entrants)} }
                            if let Some(heading) = row
                                .division
                                .and_then(|division| headings.get(division.division))
                                .and_then(|(_, heading)| heading.clone())
                            {
                                " · {heading}"
                            }
                            for (index , missed) in row.missed.iter().enumerate() {
                                span { key: "{index}", class: "hint missed",
                                    " · "
                                    {
                                        t!(
                                            tr,
                                            "missed-rounds",
                                            rounds = rounds_text(& tr, missed),
                                            kind = kind_name(& tr, missed.kind),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
            p { class: "hint how-to",
                {tr.get("late-entrants-under-entrants")}
                " "
                a { href: "#{ctx.fragment(Place::Entrants)}", {tr.get("entrants")} }
            }
        }
    }
}

/// The teams of the phase shown, `rows`, each with what it is in the round `round`, if any is to
/// come; with the group of each where `all` of a phase of several are shown.
#[component]
fn WhoPlays(round: Option<u32>, rows: Vec<PlayerRow>, all: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let rated = rows
        .iter()
        .any(|row| row.entrants.iter().any(|entrant| entrant.rating.is_some()));
    let groups = all && rows.iter().any(|row| row.division.is_some());
    let count = rows.len();
    rsx! {
        section { class: "card fits who-plays", aria_labelledby: "who-plays",
            h2 { id: "who-plays",
                {tr.get("who-plays")}
                " "
                span { class: "count", "({count})" }
            }
            div { class: "scroll",
                table { id: "player-list", class: "player-list",
                    thead {
                        tr {
                            th { scope: "col", {tr.get("name")} }
                            if rated {
                                th { scope: "col", class: "number", {tr.get("rating")} }
                            }
                            if groups {
                                th { scope: "col", {tr.get("group")} }
                            }
                            if let Some(round) = round {
                                th { scope: "col", {t!(tr, "round", round = round)} }
                            }
                        }
                    }
                    tbody {
                        for (position , row) in rows.into_iter().enumerate() {
                            PlayerLine {
                                key: "{position}",
                                row,
                                rated,
                                groups,
                                status: round.is_some(),
                            }
                        }
                    }
                }
            }
            p { class: "hint how-to",
                {tr.get("players-under-entrants")}
                " "
                a { href: "#{ctx.fragment(Place::Entrants)}", {tr.get("entrants")} }
            }
        }
    }
}

/// The line of `row` among who plays, with its rating where any is `rated` and its group where
/// `groups` are shown and what it is in the round to come where the `status` is.
#[component]
fn PlayerLine(row: PlayerRow, rated: bool, groups: bool, status: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let rating = row
        .entrants
        .iter()
        .filter_map(|entrant| entrant.rating)
        .map(|rating| tr.number(rating.get()))
        .collect::<Vec<_>>()
        .join(" / ");
    let group = row.division.map(|division| division.letter());
    let (text, class) = match row.status {
        PlayerStatus::Withdrawn => (tr.get("withdrawn"), "status absent"),
        PlayerStatus::Absent(kind) => (kind_name(&tr, kind), "status absent"),
        PlayerStatus::NoMoreMatches => (tr.get("no-more-matches"), "status"),
        PlayerStatus::Bye => (tr.get("has-bye"), "status"),
        PlayerStatus::Waits => (tr.get("waits"), "status"),
        PlayerStatus::Plays => (tr.get("plays"), "status"),
    };
    rsx! {
        tr {
            th { scope: "row", class: "name", {team_name(&tr, &row.entrants)} }
            if rated {
                td { class: "number", {rating} }
            }
            if groups {
                td { {group} }
            }
            if status {
                td { class, {text} }
            }
        }
    }
}
