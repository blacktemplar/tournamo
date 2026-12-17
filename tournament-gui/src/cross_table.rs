//! The cross table of a phase whose teams stay the same, e.g. a round robin: a row and a column
//! per team in the order of the standings, each cell the matches of the row's team against the
//! column's, seen from the row, and last, if the phase counts points, the points of the row's
//! byes, where a bye scored any, and its points. It only shows them, and the details of a match on
//! a click; results are reported in the list of matches.

use dioxus::prelude::*;
use tournament_app::view::{CrossMatch, DivisionRef, Outcome};

use crate::{competition::Ctx, i18n::t, play::id_suffix, result::ResultDetails, team_name};

/// The cross table of `division`, if its phase has one, under `heading` if the phase has several
/// divisions.
#[component]
pub fn CrossTable(division: DivisionRef, heading: Option<String>) -> Element {
    let ctx = use_context::<Ctx>();
    let Some(table) = ctx.session.read().cross_table(division) else {
        return rsx! {};
    };
    let suffix = id_suffix(division, &heading);
    let id = format!("cross-table{suffix}");
    let tr = ctx.translator.read();
    let names: Vec<String> = table
        .rows
        .iter()
        .map(|row| team_name(&tr, &row.entrants))
        .collect();
    let byes = table.rows.iter().any(|row| row.byes.is_some());
    let totals = table.rows.iter().any(|row| row.total.is_some());
    let title = heading.clone().unwrap_or_else(|| tr.get("cross-table"));
    rsx! {
        section { class: "card fits", aria_labelledby: "{id}",
            h2 { id: "{id}", "{title}" }
            // scrolls sideways if its columns do not fit, the names staying in sight
            div {
                class: "scroll",
                role: "group",
                tabindex: "0",
                aria_labelledby: "{id}",
                table { id: "cross-table-grid{suffix}", class: "cross-table",
                    // as the tables of standings have, for a screen reader's list of tables
                    caption { class: "visually-hidden", "{title}" }
                    thead {
                        tr {
                            th { class: "name", scope: "col", {tr.get("name")} }
                            // the number of the row, its name said to screen readers
                            for (index , name) in names.iter().enumerate() {
                                th { scope: "col",
                                    span { aria_hidden: "true", "{index + 1}" }
                                    span { class: "visually-hidden", "{name}" }
                                }
                            }
                            if byes {
                                th { class: "total", scope: "col", {tr.get("cross-table-byes")} }
                            }
                            if totals {
                                th { class: "total", scope: "col", {tr.get("cross-table-total")} }
                            }
                        }
                    }
                    tbody {
                        for (i , row) in table.rows.into_iter().enumerate() {
                            tr { key: "{i}",
                                th { class: "name", scope: "row",
                                    span { class: "number", aria_hidden: "true", "{i + 1}" }
                                    " "
                                    "{names[i]}"
                                }
                                for (j , cell) in row.cells.into_iter().enumerate() {
                                    if i == j {
                                        td { key: "{j}", class: "self",
                                            span { class: "visually-hidden",
                                                {tr.get("cross-table-self")}
                                            }
                                        }
                                    } else if cell.is_empty() {
                                        td { key: "{j}",
                                            span { class: "visually-hidden",
                                                {tr.get("cross-table-no-match")}
                                            }
                                        }
                                    } else {
                                        td { key: "{j}",
                                            for played in cell {
                                                Cell { key: "{played.row.id:?}", played }
                                            }
                                        }
                                    }
                                }
                                if let Some(byes) = row.byes {
                                    td { class: "total", {tr.number(byes.get())} }
                                }
                                if let Some(total) = row.total {
                                    td { class: "total", {tr.number(total.get())} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A match in a cell: how it ended for the row's team, nothing while it has no result. It shows
/// the result at its highest level, the row's team first, e.g. the games won of a best of, or else
/// `+` and `−` for a forfeit, or else the points of the result, or else `1`, `½`, `0`, and says how
/// it ended, followed by the score or the points it shows, if any, e.g. "won, 2–1"; a click on a
/// match entered in more detail than who won opens its details.
#[component]
fn Cell(played: CrossMatch) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    // tinted by how it ended, a win also bold, which screen readers are told; a forfeit as chess
    // writes it, whatever its points
    let forfeit = played.row.forfeit;
    let (number, outcome, class) = match played.outcome {
        Some(Outcome::Win) if forfeit => ("+", "outcome-win-forfeit", "win"),
        Some(Outcome::Loss) if forfeit => ("\u{2212}", "outcome-loss-forfeit", "loss"),
        Some(Outcome::Win) => ("1", "outcome-win", "win"),
        Some(Outcome::Draw) => ("½", "outcome-draw", "draw"),
        Some(Outcome::Loss) => ("0", "outcome-loss", "loss"),
        // empty to the eye, which sees that nothing is there yet
        None => {
            return rsx! {
                span { class: "visually-hidden", {tr.get("cross-table-open")} }
            };
        }
    };
    let outcome = tr.get(outcome);
    // a score, underlined, shows that the match opens, as in the list of matches
    let scored = played.score.is_some();
    // a score is said after how the match ended, as an overridden result need not follow from it
    let (shown, said) = match played.score {
        Some(score) => {
            let score = tr.scores(&[score]);
            let said = t!(
                tr,
                "outcome-with-score",
                outcome = outcome,
                score = score.as_str()
            );
            (score, said)
        }
        None => match played.points {
            Some(points) if !forfeit => {
                let said = t!(
                    tr,
                    "outcome-with-points",
                    outcome = outcome.as_str(),
                    points = points.get()
                );
                (tr.number(points.get()), said)
            }
            _ => (number.to_owned(), outcome),
        },
    };
    let row = played.row;
    rsx! {
        span { class: "played",
            span { class: "outcome {class}", class: if scored { "scored" },
                span { aria_hidden: "true", "{shown}" }
                span { class: "visually-hidden", "{said}" }
            }
            if row.details {
                ResultDetails { row }
            }
        }
    }
}
