//! What concerns the round shown of a phase's rounds, in a menu in the heading of the matches:
//! unpairing it and changing its matches by hand, in a dialog swapping two teams at a time.

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Text, Translator},
    view::{EntrantRow, RoundOf, RoundPairing},
};
use tournament_engine::{EntrantId, Sides, vec1::Vec1};

use crate::{
    announcement::Announcement,
    competition::Ctx,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::{focus_later, move_focus},
    i18n::t,
    icons,
    play::Focus,
    team_name,
};

/// The menu of the round shown: unpairing it, of each division of `to_unpair`, and changing its
/// matches, of each division of `to_change`, each named by the heading of its division in
/// `headings` where the phase has several. Nothing where there is nothing to do. The menu of one
/// division's card, of its round `of`, an icon beside the round, is named by the round and the
/// division, and its ids end in `suffix`.
#[component]
pub fn RoundMenu(
    to_unpair: Vec<RoundOf>,
    to_change: Vec<RoundOf>,
    headings: Vec<Option<String>>,
    focus: Signal<Option<Focus>>,
    #[props(default)] of: Option<(u32, String)>,
    #[props(default)] suffix: String,
) -> Element {
    let ctx = use_context::<Ctx>();
    let mut open = use_signal(|| false);
    // the round whose matches the dialog changes, with the heading of its division, while open
    let mut changing = use_signal(|| None::<(RoundOf, Option<String>)>);
    let mut dialog_open = use_signal(|| false);
    if to_unpair.is_empty() && to_change.is_empty() {
        return rsx! {};
    }
    let tr = ctx.translator.read();
    let heading_of = |of: &RoundOf| headings.get(of.division.division).cloned().flatten();
    let button = format!("round-menu-button{suffix}");
    let panel = format!("round-menu{suffix}");
    let label = match &of {
        Some((round, division)) => t!(
            tr,
            "round-menu-label-in",
            round = *round,
            division = division.as_str()
        ),
        None => tr.get("round-menu-label"),
    };
    let mut close_menu = {
        let button = button.clone();
        move || {
            open.set(false);
            focus_later(&[&format!("#{button}")]);
        }
    };
    rsx! {
        div {
            class: "round-menu",
            onkeydown: move |event| {
                if event.key() == Key::Escape && open() {
                    event.stop_propagation();
                    close_menu();
                }
            },
            button {
                id: button,
                r#type: "button",
                class: if of.is_some() { "small quiet icon-only" } else { "small" },
                aria_label: label.clone(),
                title: of.is_some().then_some(label),
                aria_expanded: open(),
                aria_controls: panel.clone(),
                onclick: move |_| open.toggle(),
                if of.is_some() {
                    icons::Ellipsis {}
                } else {
                    {tr.get("round-menu")}
                    icons::ChevronDown {}
                }
            }
            ul { id: panel, class: "menu-panel", hidden: !open(),
                for of in to_unpair {
                    li { key: "unpair-{of.division.division}",
                        UnpairRound {
                            heading: heading_of(&of),
                            to_unpair: of,
                            focus,
                            done: move |()| open.set(false),
                        }
                    }
                }
                for of in to_change {
                    li { key: "change-{of.division.division}",
                        button {
                            r#type: "button",
                            class: "quiet",
                            disabled: !ctx.changes(),
                            onclick: {
                                let heading = heading_of(&of);
                                move |_| {
                                    open.set(false);
                                    changing.set(Some((of, heading.clone())));
                                    dialog_open.set(true);
                                }
                            },
                            {change_label(&tr, heading_of(&of))}
                        }
                    }
                }
            }
        }
        ChangeMatchesDialog { open: dialog_open, changing, suffix }
    }
}

/// The button undoing the pairing of the round `to_unpair`, of the division headed `heading` where
/// the phase has several, e.g. to mark someone absent from it first; `done` once clicked.
#[component]
fn UnpairRound(
    to_unpair: RoundOf,
    heading: Option<String>,
    focus: Signal<Option<Focus>>,
    done: EventHandler<()>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let division = to_unpair.division;
    let round = to_unpair.round.get();
    let label = match &heading {
        Some(heading) => t!(
            tr,
            "unpair-round-in",
            round = round,
            division = heading.as_str()
        ),
        None => t!(tr, "unpair-round", round = round),
    };
    let unpair = move |_| {
        done.call(());
        if let Some(unpaired) = ctx.act(move |session| session.unpair_round(division)) {
            ctx.announce(Announcement::UnpairedRound(unpaired, heading.clone()));
            move_focus(focus, Focus::Heading);
        }
    };
    rsx! {
        button {
            r#type: "button",
            class: "quiet",
            disabled: !ctx.changes(),
            onclick: unpair,
            {label}
        }
    }
}

/// The dialog changing the matches of the round `changing` names while `open`, of the menu whose
/// ids end in `suffix`.
#[component]
fn ChangeMatchesDialog(
    open: Signal<bool>,
    changing: Signal<Option<(RoundOf, Option<String>)>>,
    suffix: String,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let close = use_callback(move |()| {
        open.set(false);
        changing.set(None);
        focus_later(&[
            &format!("#round-menu-button{suffix}"),
            &format!("#matches{suffix}"),
        ]);
    });
    let round = changing().map(|(of, _)| of.round.get());
    rsx! {
        Dialog {
            open: Some(open()),
            on_open_change: move |is_open: bool| {
                if !is_open {
                    close(());
                }
            },
            DialogTitle {
                if let Some(round) = round {
                    {t!(tr, "change-matches-title", round = round)}
                }
            }
            DialogDescription { {tr.get("change-matches-description")} }
            if let Some((of, heading)) = changing().filter(|_| open()) {
                ChangeMatchesForm { of, heading, close: move |()| close(()) }
            }
        }
    }
}

/// The form of [`ChangeMatchesDialog`] of the round `of`, of the division headed `heading`, calling
/// `close` once changed or cancelled.
#[component]
fn ChangeMatchesForm(of: RoundOf, heading: Option<String>, close: EventHandler<()>) -> Element {
    let ctx = use_context::<Ctx>();
    // the matches as changed so far, the round's to begin with
    let mut pairing = use_signal(|| ctx.session.peek().round_pairing(of));
    let mut error = use_signal(|| None::<Text>);
    // what the last swap did, said to screen readers too
    let mut swapped = use_signal(|| None::<String>);
    // the two teams to swap, by their index among `teams`
    let mut first = use_signal(|| 0_usize);
    let mut second = use_signal(|| 1_usize);
    let Some(shown) = pairing() else {
        return rsx! {};
    };
    let teams = teams_in(&ctx.session.read().phase_teams(of.division.phase), &shown);
    let tr = ctx.translator.read();
    let names: Vec<String> = teams.iter().map(|team| team_name(&tr, team)).collect();
    let rows: Vec<EntrantRow> = teams.iter().flatten().cloned().collect();
    let side = |entrants: &Vec1<EntrantId>| {
        let team: Vec<EntrantRow> = entrants
            .iter()
            .filter_map(|id| rows.iter().find(|row| row.id == *id).cloned())
            .collect();
        team_name(&tr, &team)
    };
    let match_text =
        |sides: &Sides<Vec1<EntrantId>>| format!("{} – {}", side(&sides.a), side(&sides.b));
    let matches: Vec<String> = shown.matches.iter().map(match_text).collect();
    let catch_ups: Vec<String> = shown
        .catch_ups
        .iter()
        .map(|sides| t!(tr, "catch-up-of", r#match = match_text(sides)))
        .collect();
    let byes: Vec<String> = shown
        .byes
        .iter()
        .map(|bye| t!(tr, "bye", team = side(&Vec1::new(*bye))))
        .collect();
    let rematches: Vec<String> = ctx
        .session
        .read()
        .rematches(of, &shown)
        .iter()
        .map(|rematch| {
            let rounds: Vec<String> = rematch.rounds.iter().map(ToString::to_string).collect();
            t!(
                tr,
                "rematch",
                a = team_name(&tr, &rematch.a),
                b = team_name(&tr, &rematch.b),
                count = rounds.len(),
                rounds = rounds.join(", ")
            )
        })
        .collect();
    let disabled = !ctx.changes();
    let swap = {
        let teams = teams.clone();
        let names = names.clone();
        move |_| {
            let (a, b) = (first(), second());
            let (Some(team_a), Some(team_b)) = (teams.get(a), teams.get(b)) else {
                return;
            };
            if a == b {
                error.set(Some(Text::new("swap-same")));
                return;
            }
            let ids = |team: &Vec<EntrantRow>| team.iter().map(|row| row.id).collect::<Vec<_>>();
            let done = pairing.with_mut(|pairing| {
                pairing
                    .as_mut()
                    .is_some_and(|pairing| pairing.swap(&ids(team_a), &ids(team_b)))
            });
            if done {
                error.set(None);
                let tr = ctx.translator.read();
                swapped.set(Some(t!(
                    tr,
                    "swapped",
                    a = names[a].as_str(),
                    b = names[b].as_str()
                )));
            } else {
                error.set(Some(Text::new("swap-not-taken")));
            }
        }
    };
    let save = move |_| {
        let Some(changed) = pairing() else {
            return;
        };
        match ctx.try_act(|session| session.change_round(of, &changed)) {
            Ok(()) => {
                ctx.announce(Announcement::ChangedRound(of, heading.clone()));
                close.call(());
            }
            Err(why) => error.set(Some(why)),
        }
    };
    rsx! {
        div { class: "dialog-form change-matches",
            ol { id: "changed-matches", class: "changed-matches",
                for (index , text) in matches.into_iter().chain(catch_ups).enumerate() {
                    li { key: "{index}", "{text}" }
                }
            }
            for (index , text) in byes.into_iter().enumerate() {
                p { key: "{index}", class: "bye", "{text}" }
            }
            form {
                class: "row swap",
                onsubmit: move |event| event.prevent_default(),
                div { class: "field",
                    label { r#for: "swap-first", {tr.get("swap-team")} }
                    select {
                        id: "swap-first",
                        disabled,
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse() {
                                first.set(index);
                            }
                        },
                        for (index , name) in names.iter().enumerate() {
                            option {
                                key: "{index}",
                                value: "{index}",
                                selected: index == first(),
                                "{name}"
                            }
                        }
                    }
                }
                div { class: "field",
                    label { r#for: "swap-second", {tr.get("swap-with")} }
                    select {
                        id: "swap-second",
                        disabled,
                        onchange: move |event| {
                            if let Ok(index) = event.value().parse() {
                                second.set(index);
                            }
                        },
                        for (index , name) in names.iter().enumerate() {
                            option {
                                key: "{index}",
                                value: "{index}",
                                selected: index == second(),
                                "{name}"
                            }
                        }
                    }
                }
                button { r#type: "button", disabled, onclick: swap, {tr.get("swap")} }
            }
            div { role: "status",
                p { class: "hint",
                    if let Some(text) = swapped() {
                        "{text}"
                    }
                }
                for (index , text) in rematches.into_iter().enumerate() {
                    p { key: "{index}", class: "warnings", "{text}" }
                }
            }
            div { class: "dialog-buttons",
                p { class: "error", role: "alert",
                    if let Some(why) = error() {
                        {tr.sentence(&why)}
                    }
                }
                button {
                    r#type: "button",
                    class: "primary",
                    disabled,
                    onclick: save,
                    {tr.get("change-matches")}
                }
                button { r#type: "button", onclick: move |_| close.call(()), {tr.get("cancel")} }
            }
        }
    }
}

/// The teams of `teams` that have a place in `pairing`, in their order.
fn teams_in(teams: &[Vec<EntrantRow>], pairing: &RoundPairing) -> Vec<Vec<EntrantRow>> {
    let placed: Vec<EntrantId> = pairing
        .matches
        .iter()
        .chain(&pairing.catch_ups)
        .flat_map(|sides| sides.a.iter().chain(sides.b.iter()))
        .chain(&pairing.byes)
        .copied()
        .collect();
    teams
        .iter()
        .filter(|team| team.iter().any(|row| placed.contains(&row.id)))
        .cloned()
        .collect()
}

/// What the button changing the matches of a round says, of the division headed `heading` where
/// the phase has several.
fn change_label(tr: &Translator, heading: Option<String>) -> String {
    match heading {
        Some(heading) => t!(tr, "change-matches-in", division = heading.as_str()),
        None => tr.get("change-matches"),
    }
}
