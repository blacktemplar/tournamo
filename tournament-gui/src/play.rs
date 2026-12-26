//! What is done after the start: reporting the results of the matches of a phase, round by
//! round, and following the standings. The floor ([`crate::floor`]) lists those to play now.
//!
//! A result can be typed in by the number of its match. After one is reported or reopened by its
//! buttons, which are gone then, the focus moves on to where the next one is reported, so that the
//! results of a round can be entered by keyboard alone.

use std::{num::NonZeroU32, rc::Rc};

use dioxus::prelude::*;
use tournament_app::{
    form::FormView,
    i18n::{Message as _, MetricText, PluginText, Text, Translator, capitalized},
    session::Session,
    view::{
        Advancing, Board, ByeRow, Compared, Cut, DivisionRef, DivisionRounds, ListedMatch, LostBy,
        MatchRow, MatchesOf, Medal, PhaseOverview, PhaseState, RecordedRound, RoundSummary,
        RoundToPair, RoundsView, Scope, StandingCell, Turn, TypedEntry, division_letter,
    },
};
use tournament_engine::{AbsenceKind, MatchId, MatchResult, PhaseId, plugins::draw::DivisionOrder};

use crate::{
    absences::kind_name,
    announcement::Announcement,
    competition::{Ctx, use_just_reported},
    copy::CopyTable,
    courts::{StartButtons, StartFrom, board_name, where_played},
    focus::{focus_later, move_focus, use_focus},
    i18n::t,
    icons, lost_by_text,
    phase::answer,
    result::{EnterResult, ResultDetails, ResultOf},
    result_text, result_with_scores,
    round_menu::RoundMenu,
    team_name,
    toggletip::Toggletip,
};

/// What gets the focus once the page shows a result reported or reopened by its buttons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Focus {
    /// The first button reporting a result of the match, or the first value of its result entered
    /// in its row.
    Report(MatchId),
    /// The button editing the result of the match.
    Edit(MatchId),
    /// The heading of the matches shown, once none of them is left without a result.
    Heading,
    /// The pairing of the match in a bracket.
    Pairing(MatchId),
}

/// The matches of the phase shown, or of its division `only`, round by round, and what concerns a
/// round (pairing it, and in its menu unpairing it and changing its matches); `shown` while the
/// view is.
#[component]
pub fn Rounds(only: Option<usize>, shown: bool) -> Element {
    let ctx = use_context::<Ctx>();
    // the round shown: the current one as the view is shown, unless the operator chose one,
    // kept as results come in, so that the last result of a round stays where it was reported,
    // to be reopened at once, rather than the next round taking its place
    let mut chosen = use_signal(|| None::<NonZeroU32>);
    // the matches whose current round was shown last, and that round
    let mut followed = use_signal(|| None::<(MatchesOf, Option<NonZeroU32>)>);
    let phase_shown = ctx.phase();
    use_effect(use_reactive!(|(shown, phase_shown, only)| {
        let Some(phase) = phase_shown.filter(|_| shown) else {
            return;
        };
        let of = MatchesOf {
            phase,
            division: only,
        };
        let operator_chose = followed
            .peek()
            .is_some_and(|(at, round)| at == of && round != *chosen.peek());
        if !operator_chose {
            let current = ctx.session.peek().rounds_view(of, None, "");
            let current = current.map(|view| view.shown);
            chosen.set(current);
            followed.set(Some((of, current)));
        }
    }));
    let focus = use_signal(|| None::<Focus>);
    // whether the entry of results typed in is unfolded where it folds, on a phone
    let typing = use_signal(|| remembered(RESULT_ENTRY_OPEN));
    // what is typed into it, which while there is any shows the matches it fits instead
    let entry = use_signal(String::new);
    let typed = entry.read().clone();
    let Some(phase) = ctx.phase() else {
        return rsx! {};
    };
    let divisions = divisions_of(&ctx.session.read(), &ctx.translator.read(), phase);
    // a division no longer there, e.g. after the phase was changed, shows them all
    let division = only.filter(|index| *index < divisions.len());
    let of = MatchesOf { phase, division };
    let Some(view) = ctx.session.read().rounds_view(of, chosen(), &typed) else {
        return rsx! {};
    };
    // the heading of each division, by which a match is tagged where there are several
    let headings: Vec<Option<String>> = divisions
        .iter()
        .map(|(_, heading)| heading.clone())
        .collect();
    let heading_round = view.shown_round().cloned();
    let last_round = ctx.session.read().last_round(of);
    let RoundsView {
        rounds,
        to_pair,
        to_unpair,
        to_change,
        shown,
        previous,
        next,
        draws,
        scores,
        finished,
        entry: typed,
        matches,
        byes,
        with_round,
        with_stage,
        ..
    } = view;
    let (entered, preview, warnings) = match typed {
        Some(TypedEntry {
            text,
            report,
            warnings,
        }) => (Some(text), Some(report.map_err(|why| why.text())), warnings),
        None => (None, None, Vec::new()),
    };
    // the match whose result Enter in the entry reports
    let to_report = preview
        .as_ref()
        .and_then(|report| report.as_ref().ok())
        .map(|row| row.id);
    // with several divisions, a card for each with its own rounds, as their rounds mean nothing
    // side by side; the matches an entry fits in one list
    let cards = headings.len() > 1 && entered.is_none();
    let shown_divisions: Vec<_> = divisions
        .iter()
        .filter(|(of, _)| division.is_none_or(|division| division == of.division))
        .cloned()
        .collect();
    let tr = ctx.translator.read();
    rsx! {
        // the same element either way, so that the entry keeps the focus as what it fits shows
        section {
            class: if cards { "rounds-head narrow-page" } else { "card narrow-page" },
            aria_labelledby: "matches",
            div { class: "card-heading",
                // focused at the start
                h2 { id: "matches", tabindex: "-1", {tr.get("matches")} }
                if !finished {
                    ResultEntryToggle { open: typing, entry }
                }
                // in the heading rather than after the stepper, so that the next stop after it
                // is the round's first match; of the round shown, so not while the entry shows
                // the matches it fits
                if !cards && entered.is_none() {
                    RoundMenu {
                        to_unpair,
                        to_change,
                        headings: headings.clone(),
                        focus,
                    }
                }
            }
            if !finished {
                ResultEntry {
                    folded: !typing(),
                    scope: of.into(),
                    draws,
                    scores,
                    entry,
                    preview: preview.clone(),
                    warnings,
                    focus,
                    chosen: Some(chosen),
                }
            }
            if !cards {
                RoundsOfPhase {
                    rounds,
                    shown,
                    previous,
                    next,
                    chosen,
                    entered,
                    heading_round,
                    last_round,
                    matches,
                    byes,
                    to_pair,
                    headings: headings.clone(),
                    with_round,
                    with_stage,
                    to_report,
                    focus,
                }
            }
        }
        if cards {
            div { class: "division-rounds",
                for (division , heading) in shown_divisions {
                    DivisionRoundsCard {
                        key: "{division.division}",
                        division,
                        heading,
                        headings: headings.clone(),
                    }
                }
            }
        }
    }
}

/// The matches of a phase of one division, or those an entry fits, below the entry: the round
/// `shown` of `rounds` with the stepper choosing it, or the matches the text `entered` fits; the
/// byes of the round, and the rounds to pair.
#[component]
fn RoundsOfPhase(
    rounds: Vec<RoundSummary>,
    shown: NonZeroU32,
    previous: Option<NonZeroU32>,
    next: Option<NonZeroU32>,
    chosen: Signal<Option<NonZeroU32>>,
    entered: Option<String>,
    heading_round: Option<RoundSummary>,
    last_round: Option<NonZeroU32>,
    matches: Vec<ListedMatch>,
    byes: Vec<ByeRow>,
    to_pair: Vec<RoundToPair>,
    headings: Vec<Option<String>>,
    with_round: bool,
    with_stage: bool,
    to_report: Option<MatchId>,
    focus: Signal<Option<Focus>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let on_heading_mounted = use_focus(focus, Focus::Heading);
    let no_rounds = rounds.is_empty();
    let tr = ctx.translator.read();
    rsx! {
            // out of the way while the matches shown are those the entry fits, which they would not
            // change
            nav {
                class: "toolbar",
                aria_label: tr.get("rounds"),
                // nothing to choose from before the first round is paired
                hidden: entered.is_some() || no_rounds,
                RoundStepper {
                    rounds,
                    shown,
                    previous,
                    next,
                    chosen,
                }
            }
            // focused once no match shown is left without a result, so that the focus is not lost
            h3 { tabindex: "-1", onmounted: on_heading_mounted,
                match (&entered, &heading_round) {
                    (Some(text), _) => t!(tr, "entry-found", text = text.as_str()),
                    (None, Some(summary)) => round_name(&tr, summary, last_round),
                    (None, None) => round_of(&tr, shown, last_round),
                }
            }
            if matches.is_empty() && byes.is_empty() {
                if let Some(text) = &entered {
                    p { class: "empty", {t!(tr, "entry-nothing-found", text = text.as_str())} }
                }
            }
            if !matches.is_empty() {
                MatchList { id: "match-list",
                    for ListedMatch { row, next_open, board } in matches {
                        MatchLine {
                            key: "{row.id:?}",
                            division: headings.get(row.division).cloned().flatten(),
                            with_round,
                            with_stage,
                            focus,
                            after_report: next_open.map_or(Focus::Heading, Focus::Report),
                            to_report: to_report == Some(row.id),
                            board,
                            row,
                        }
                    }
                }
            }
            for bye in byes {
                ByeLine { bye }
            }
            for to_pair in to_pair {
                PairRound {
                    key: "{to_pair.division.division}",
                    heading: headings.get(to_pair.division.division).cloned().flatten(),
                    to_pair,
                    chosen: Some(chosen),
                    focus,
                }
            }
            if let Some(phase) = ctx.phase() {
                NoPairing { phase }
            }
    }
}

/// That a round found no pairing, after which no more are played, of each division of the phase
/// `phase` where one did, named where there are several, or of the division `only`.
#[component]
pub fn NoPairing(phase: PhaseId, only: Option<usize>) -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let tr = ctx.translator.read();
    let divisions = divisions_of(&session, &tr, phase);
    let texts: Vec<_> = session
        .rounds_without_pairing(phase)
        .into_iter()
        .filter(|of| only.is_none_or(|only| only == of.division.division))
        .map(|of| {
            let text = t!(tr, "no-pairing", round = of.round);
            let heading = divisions
                .iter()
                .find(|(division, _)| *division == of.division)
                .and_then(|(_, heading)| heading.as_ref());
            match heading {
                Some(heading) if only.is_none() => format!("{heading}: {text}"),
                _ => text,
            }
        })
        .collect();
    rsx! {
        for text in texts {
            p { class: "warnings", {text} }
        }
    }
}

/// A bye of a round, saying why where an absence gave it.
#[component]
fn ByeLine(bye: ByeRow) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let team = team_name(&tr, &bye.entrants);
    let text = match (bye.absence, bye.stage) {
        _ if bye.withdrawn => t!(tr, "bye-withdrawn", team = team),
        (Some(AbsenceKind::Absent), _) => t!(tr, "bye-absent", team = team),
        (Some(kind), _) => t!(
            tr,
            "bye-asked-for",
            team = team,
            kind = kind_name(&tr, kind)
        ),
        (None, Some(stage)) => t!(tr, "bye-in-stage", team = team, stage = tr.stage(&stage)),
        (None, None) => t!(tr, "bye", team = team),
    };
    rsx! {
        p { class: "bye", {text} }
    }
}

/// The card of `division`, headed `heading`, of a phase of several (`headings`): its rounds one
/// below the other, those after the current one folded to a line of their pairings until a match
/// of them has a result, then the round to pair; its menu concerns its current round.
#[component]
fn DivisionRoundsCard(
    division: DivisionRef,
    heading: Option<String>,
    headings: Vec<Option<String>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let focus = use_signal(|| None::<Focus>);
    let on_heading_mounted = use_focus(focus, Focus::Heading);
    let suffix = id_suffix(division, &heading);
    let Some(record) = ctx.session.read().division_rounds(division) else {
        return rsx! {};
    };
    let last_round = ctx.session.read().last_round(division.into());
    let DivisionRounds {
        rounds,
        current,
        to_pair,
        to_unpair,
        to_change,
        with_stage,
    } = record;
    let tr = ctx.translator.read();
    let heading_id = format!("matches{suffix}");
    rsx! {
        section { class: "card", aria_labelledby: "{heading_id}",
            div { class: "card-heading",
                h3 {
                    id: "{heading_id}",
                    tabindex: "-1",
                    onmounted: on_heading_mounted,
                    {heading.clone()}
                }
                span { class: "current-round", {round_of(&tr, current, last_round)} }
                RoundMenu {
                    to_unpair: to_unpair.into_iter().collect::<Vec<_>>(),
                    to_change: to_change.into_iter().collect::<Vec<_>>(),
                    headings,
                    focus,
                    of: heading.clone().map(|heading| (current.get(), heading)),
                    suffix: suffix.clone(),
                }
            }
            for round in rounds {
                RecordedRoundLines {
                    key: "{round.summary.round}",
                    current: round.summary.round == current,
                    round,
                    with_stage,
                    focus,
                }
            }
            if let Some(to_pair) = to_pair {
                PairRound { heading, to_pair, focus }
            }
            NoPairing { phase: division.phase, only: division.division }
        }
    }
}

/// A round of a division's card, `round`, the `current` one or not: its name and whether it is
/// finished or playing, then its matches and byes, or, folded, a line of its pairings that opens
/// to them.
#[component]
fn RecordedRoundLines(
    round: RecordedRound,
    current: bool,
    with_stage: bool,
    focus: Signal<Option<Focus>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let RecordedRound {
        summary,
        folded,
        matches,
        byes,
    } = round;
    let name = round_name(&tr, &summary, None);
    let state = if summary.open == 0 {
        Some(tr.get("round-finished"))
    } else {
        current.then(|| tr.get("round-playing"))
    };
    let lines = rsx! {
        if !matches.is_empty() {
            MatchList {
                for ListedMatch { row, next_open, board } in matches.iter().cloned() {
                    MatchLine {
                        key: "{row.id:?}",
                        with_round: false,
                        with_stage,
                        focus,
                        after_report: next_open.map_or(Focus::Heading, Focus::Report),
                        to_report: false,
                        board,
                        row,
                    }
                }
            }
        }
        for bye in byes {
            ByeLine { bye }
        }
    };
    if folded {
        let pairings: Vec<String> = matches
            .iter()
            .map(|listed| {
                format!(
                    "{} – {}",
                    team_name(&tr, &listed.row.a),
                    team_name(&tr, &listed.row.b)
                )
            })
            .collect();
        return rsx! {
            details { class: "round folded",
                summary {
                    span { class: "round-name", {name} }
                    span { class: "pairings", {pairings.join(" · ")} }
                }
                {lines}
            }
        };
    }
    rsx! {
        div { class: "round",
            h4 { class: "round-name",
                {name}
                if let Some(state) = state {
                    " "
                    span { class: "round-state", {state} }
                }
            }
            {lines}
        }
    }
}

/// The button pairing the round `to_pair`, of the division headed `heading` where the phase has
/// several, saying who the round is paired without. Once paired, the round is `chosen`, if given.
#[component]
pub fn PairRound(
    to_pair: RoundToPair,
    heading: Option<String>,
    chosen: Option<Signal<Option<NonZeroU32>>>,
    focus: Signal<Option<Focus>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let division = to_pair.division;
    let round = to_pair.round.get();
    let label = match &heading {
        Some(heading) => t!(
            tr,
            "pair-round-in",
            round = round,
            division = heading.as_str()
        ),
        None => t!(tr, "pair-round", round = round),
    };
    let names = |teams: &[Vec<_>]| -> Vec<String> {
        teams.iter().map(|team| team_name(&tr, team)).collect()
    };
    let absent = names(&to_pair.absent);
    let withdrawn = names(&to_pair.withdrawn);
    let pair = move |_| {
        if let Some(paired) = ctx.act(move |session| session.pair_round(division)) {
            ctx.announce(Announcement::PairedRound(paired, heading.clone()));
            if let Some(mut chosen) = chosen {
                chosen.set(Some(paired.round));
            }
            move_focus(focus, Focus::Heading);
        }
    };
    rsx! {
        div { class: "pair-round",
            button {
                class: "primary",
                disabled: !ctx.changes(),
                onclick: pair,
                {label}
            }
            if !absent.is_empty() {
                p { {t!(tr, "pair-round-without", teams = absent.join(", "))} }
            }
            if !withdrawn.is_empty() {
                p { {t!(tr, "pair-round-without-withdrawn", teams = withdrawn.join(", "))} }
            }
        }
    }
}

/// The round shown of `rounds`, with the buttons showing the one before and after it and the
/// choice of any; choosing one sets `chosen`.
#[component]
fn RoundStepper(
    rounds: Vec<RoundSummary>,
    shown: NonZeroU32,
    previous: Option<NonZeroU32>,
    next: Option<NonZeroU32>,
    chosen: Signal<Option<NonZeroU32>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        div { class: "stepper",
            button {
                class: "small",
                aria_label: tr.get("previous-round"),
                // focusable at the first round as well, so that the focus stays
                aria_disabled: previous.is_none().then_some("true"),
                onclick: move |_| {
                    if let Some(previous) = previous {
                        chosen.set(Some(previous));
                    }
                },
                icons::ChevronLeft {}
            }
            label { r#for: "round", class: "visually-hidden", {tr.get("rounds")} }
            select {
                id: "round",
                onchange: move |event| {
                    if let Ok(round) = event.value().parse() {
                        chosen.set(Some(round));
                    }
                },
                for summary in rounds.iter() {
                    option {
                        key: "{summary.round}",
                        value: "{summary.round}",
                        selected: summary.round == shown,
                        if summary.open > 0 {
                            {
                                t!(
                                    tr,
                                    "round-with-open",
                                    round = round_name(&tr, summary, None),
                                    open = summary.open,
                                )
                            }
                        } else {
                            {round_name(&tr, summary, None)}
                        }
                    }
                }
            }
            button {
                class: "small",
                aria_label: tr.get("next-round"),
                aria_disabled: next.is_none().then_some("true"),
                onclick: move |_| {
                    if let Some(next) = next {
                        chosen.set(Some(next));
                    }
                },
                icons::ChevronRight {}
            }
        }
    }
}

/// The name of the round of `summary`: the stage it is of, if one, else the stages it plays where
/// it plays several, e.g. "Winners semifinals, Losers round 1", else its number, see [`round_of`].
fn round_name(tr: &Translator, summary: &RoundSummary, last: Option<NonZeroU32>) -> String {
    match &summary.stage {
        Some(stage) => capitalized(&tr.stage(stage)),
        None if !summary.stages.is_empty() => {
            let stages: Vec<_> = summary.stages.iter().map(|stage| tr.stage(stage)).collect();
            capitalized(&stages.join(", "))
        }
        None => round_of(tr, summary.round, last),
    }
}

/// The round `round` by its number, and of how many where the `last` one is known, e.g. "Round 2 of
/// 5".
pub fn round_of(tr: &Translator, round: NonZeroU32, last: Option<NonZeroU32>) -> String {
    match last {
        Some(last) => t!(tr, "round-of", round = round, last = last),
        None => t!(tr, "round", round = round),
    }
}

/// The button in the heading of the matches unfolding the entry of results typed in, `entry`, or
/// folding it again, which shows whether it is open; the browser remembers what the operator left
/// it at. Opening it moves the focus into its field, folding it empties it. Only on a phone: where
/// there is room, the entry is always shown.
#[component]
pub fn ResultEntryToggle(open: Signal<bool>, entry: Signal<String>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        button {
            id: "result-entry-toggle",
            class: "quiet small",
            r#type: "button",
            aria_expanded: open(),
            onclick: move |_| {
                let opened = !open();
                open.set(opened);
                remember(RESULT_ENTRY_OPEN, opened);
                // opened to type into, unless this tab only reads the competition
                if opened {
                    focus_later(&["#result-entry:enabled"]);
                } else {
                    entry.set(String::new());
                }
            },
            {tr.get("type-results")}
            icons::ChevronDown {}
        }
    }
}

/// Reports a result typed in as `entry`, the number of its match and the result, e.g. "3 1", or
/// part of the winner's name, saying while it is typed what it would report, or why nothing. Its
/// hint folds behind a toggletip once a result typed in was reported in this browser. On a phone
/// it is hidden while `folded`; `/` focuses it.
#[component]
pub fn ResultEntry(
    folded: bool,
    /// The matches a result typed in is looked for among.
    scope: Scope,
    draws: bool,
    scores: bool,
    entry: Signal<String>,
    /// The match and result reported if submitted now, or why none; nothing while nothing is
    /// typed.
    preview: Option<Result<MatchRow, Text>>,
    /// What looks wrong about the result reported if submitted now, said with it.
    warnings: Vec<Text>,
    focus: Signal<Option<Focus>>,
    /// The round shown, which goes to the round of the match reported, so that it stays in sight.
    #[props(default)]
    chosen: Option<Signal<Option<NonZeroU32>>>,
) -> Element {
    let ctx = use_context::<Ctx>();
    // why what was entered last was not reported, until it is changed
    let mut error = use_signal(|| None::<Text>);
    let mut used = use_signal(|| remembered(RESULT_ENTRY_USED));
    // only reported by the tab that changes the competition
    let disabled = !ctx.changes();
    // the second click of a double click would submit the field just emptied
    let waiting = use_just_reported();
    let tr = ctx.translator.read();
    let preview = preview.map(|report| match report {
        Ok(row) => (
            "preview",
            t!(
                tr,
                "result-entry-preview",
                number = row.number,
                result = result_with_scores(&tr, &row).unwrap_or_default(),
            ),
        ),
        Err(why) => ("preview hint", tr.sentence(&why)),
    });
    let mut hint = t!(
        tr,
        "enter-result-hint",
        draws = if draws { "yes" } else { "no" }
    );
    if scores {
        hint.push(' ');
        hint.push_str(&tr.get("enter-scores-hint"));
    }
    rsx! {
        form {
            class: if folded { "result-entry folded" } else { "result-entry" },
            onsubmit: move |event| {
                event.prevent_default();
                let entered = entry.peek().clone();
                match ctx.try_act(|session| session.report_entered(scope, &entered)) {
                    Ok(reported) => {
                        if let Some(mut chosen) = chosen {
                            chosen.set(Some(reported.row.round));
                        }
                        ctx.announce_reported(reported);
                        entry.set(String::new());
                        error.set(None);
                        if !used() {
                            used.set(true);
                            remember(RESULT_ENTRY_USED, true);
                        }
                        // the entry is gone with the last result, and the focus with it
                        let floor = ctx.session.peek().floor(scope, "", 0);
                        if floor.playing.is_empty() && floor.open_count == 0 {
                            focus.set(Some(Focus::Heading));
                        }
                    }
                    Err(refused) => error.set(Some(refused)),
                }
            },
            label { r#for: "result-entry", class: "visually-hidden", {tr.get("enter-result")} }
            // the field with the key focusing it at its right
            span { class: "entry-field",
                input {
                    id: "result-entry",
                    value: "{entry}",
                    autocomplete: "off",
                    placeholder: tr.get("type-a-result"),
                    aria_keyshortcuts: "/",
                    aria_invalid: error.read().is_some(),
                    aria_describedby: "result-entry-error result-entry-preview result-entry-hint",
                    disabled,
                    oninput: move |event| {
                        entry.set(event.value());
                        error.set(None);
                    },
                }
                // where a keyboard is likely, the key that brings the focus here
                kbd {
                    class: "shortcut",
                    title: tr.get("result-entry-shortcut"),
                    aria_hidden: "true",
                    "/"
                }
            }
            " "
            button {
                r#type: "submit",
                disabled,
                class: if waiting { "just-reported" },
                // Enter in the field clicks it too, not as a pointer does, and reports at once
                onclick: move |click| {
                    if ctx.ignores(&click) {
                        click.prevent_default();
                    }
                },
                {tr.get("report")}
            }
            if used() {
                Toggletip {
                    id: "result-entry-hint",
                    subject: tr.get("typing-results"),
                    text: hint.clone(),
                }
            }
            p { id: "result-entry-error", class: "error", role: "alert",
                if let Some(error) = error() {
                    {tr.sentence(&error)}
                }
            }
            // said by the alert above instead once Enter was refused; a live region there before
            // anything is typed, so that a screen reader says it as it changes
            {
                let (class, text) = preview
                    .filter(|_| error.read().is_none())
                    .map_or(("preview", None), |(class, text)| (class, Some(text)));
                let said = text.is_some();
                rsx! {
                    p { id: "result-entry-preview", class, role: "status",
                        {text}
                        if said {
                            for warning in &warnings {
                                " "
                                span { class: "warnings", {tr.sentence(warning)} }
                            }
                        }
                    }
                }
            }
            if !used() {
                p { id: "result-entry-hint", class: "hint", {hint} }
            }
        }
    }
}

/// Where the browser remembers that the operator opened the entry of results.
pub const RESULT_ENTRY_OPEN: &str = "tournamo.result-entry-open";

/// Where the browser remembers that a result typed in was reported, after which the hint of the
/// entry is folded.
const RESULT_ENTRY_USED: &str = "tournamo.result-entry-used";

/// Whether this browser remembers `key`, see [`remember`].
pub fn remembered(key: &str) -> bool {
    local_storage()
        .and_then(|storage| storage.get_item(key).ok().flatten())
        .is_some()
}

/// Makes this browser remember `key` if `set`, or else forget it.
fn remember(key: &str, set: bool) {
    // without local storage, it is forgotten on the next visit
    if let Some(storage) = local_storage() {
        _ = if set {
            storage.set_item(key, "true")
        } else {
            storage.remove_item(key)
        };
    }
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// A list of matches, its `children` [`MatchLine`]s, laid out by the room their buttons, as wide as
/// the language makes them, leave the names.
#[component]
pub fn MatchList(id: Option<&'static str>, children: Element) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    rsx! {
        div { class: "match-lines",
            div { class: "match-lines-width",
                // what a line holds besides the names, never seen: matches.css measures it
                div { class: "line-measure", aria_hidden: "true",
                    span { class: "measured-heading", {tr.get("match")} " 99" }
                    span { class: "button win", {tr.get("wins-short")} }
                    span { class: "button draw", {tr.get("draw")} }
                    span { class: "button win", {tr.get("wins-short")} }
                    span { class: "button small", "…" }
                }
                div { class: "names-room",
                    ol { id, class: "match-list", {children} }
                }
            }
        }
    }
}

/// A match of a list, `row`: its number, its sides and its result, or the buttons reporting one.
#[component]
pub fn MatchLine(
    row: MatchRow,
    /// The heading of the division of the match, which tags it, where the phase has several.
    division: Option<String>,
    with_round: bool,
    with_stage: bool,
    /// Where the match is played, named before its round, e.g. its phase and group, if anything.
    #[props(default)]
    context: Vec<String>,
    /// What else is said of the match after its round, e.g. why it comes where it comes.
    #[props(default)]
    note: Option<String>,
    /// The board it is played at, where a round is played at once.
    #[props(default)]
    board: Option<Board>,
    /// How the row starts the match, if it does.
    #[props(default)]
    start: Option<StartFrom>,
    /// Whether it can be played now, where the list tells: where it cannot, it recedes, and its
    /// result is entered in the dialog alone.
    #[props(default)]
    turn: Option<Turn>,
    focus: Signal<Option<Focus>>,
    /// What gets the focus once a result of the match is reported by its buttons.
    after_report: Focus,
    /// Whether Enter in the entry of results reports its result, which marks it.
    to_report: bool,
) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let draws = row.draws;
    let out_of_turn = matches!(turn, Some(Turn::OutOfTurn { .. }));
    let blocked = matches!(turn, Some(Turn::Blocked(_)));
    let with_meta =
        with_round || with_stage || !context.is_empty() || note.is_some() || row.playing;
    // a result this tab just reported settles into its line; only the match whose row changed
    // renders anew then
    let settling =
        row.result.is_some() && ctx.since_report().is_some_and(|since| since < SETTLING_MS);
    let winner = |side| {
        let won = match side {
            Side::A => MatchResult::AWins,
            Side::B => MatchResult::BWins,
        };
        if row.result == Some(won) {
            "winner"
        } else {
            ""
        }
    };
    // its number with where it is played and what starts it, its sides, then what reports its
    // result or what there is of one; matches.css and courts.css lay them out by the room of the
    // list
    rsx! {
        li {
            class: "match",
            class: if row.result.is_some() { "finished" },
            class: if to_report { "to-report" },
            class: if settling { "settling" },
            class: if out_of_turn { "out-of-turn" },
            class: if blocked { "blocked" },
            div { class: "match-heading",
                div { class: "match-where",
                    span { class: "match-label",
                        // before the number, which it is told apart from by its look and its name
                        if let Some(board) = &board {
                            span { class: "board", {board_name(&tr, board)} }
                            span { class: "visually-hidden", ", " }
                        }
                        {tr.get("match")}
                        " "
                        span { class: "number", "{row.number}" }
                        if let Some(division) = division {
                            span { class: "division-tag",
                                span { aria_hidden: "true", {division_letter(row.division)} }
                                span { class: "visually-hidden", "{division}" }
                            }
                        }
                        if row.catch_up {
                            span { class: "catch-up", {tr.get("catch-up")} }
                        }
                    }
                    if with_meta {
                        span { class: "meta",
                            if let Some(place) = where_played(&tr, &row) {
                                span { class: "court", "{place}" }
                            }
                            for (index , part) in context.into_iter().enumerate() {
                                span { key: "{index}", class: "context", {part} }
                            }
                            // a stage names the round already
                            if with_round && row.stage.is_none() {
                                span { class: "round", {t!(tr, "round", round = row.round)} }
                            }
                            if with_stage {
                                span { class: "stage",
                                    {row.stage.as_ref().map(|stage| tr.stage(stage))}
                                }
                            }
                            if let Some(note) = note {
                                span { class: "note", {note} }
                            }
                        }
                    }
                }
                if let Some(from) = start {
                    StartButtons { row: row.clone(), from }
                }
            }
            span { class: "side a {winner(Side::A)}", {side_of(&tr, &row, Side::A)} }
            span { class: "versus", aria_hidden: "true", "–" }
            span { class: "visually-hidden", {tr.get("versus")} }
            span { class: "side b {winner(Side::B)}", {side_of(&tr, &row, Side::B)} }
            div { class: "report",
                if row.result.is_some() {
                    ReportedResult { row: row.clone(), draws, focus }
                } else if out_of_turn || blocked {
                    EnterResult {
                        row: row.clone(),
                        focus,
                        after_report,
                        other: t!(tr, "open-result-of", number = row.number),
                    }
                } else if row.details {
                    ResultOf { row: row.clone(), focus, after_report }
                } else {
                    ReportButtons {
                        row: row.clone(),
                        draws,
                        focus,
                        after_report,
                    }
                }
            }
        }
    }
}

/// How long after this tab reported a result a match shown with a result settles into its line, in
/// milliseconds: long enough for the page to show it.
const SETTLING_MS: f64 = 250.0;

/// The side of a match shown on the left, A, or on the right, B.
#[derive(Clone, Copy)]
enum Side {
    A,
    B,
}

/// What a list of matches says of the side `side` of the match `row`: its name, after the mark of
/// its role where the sides have roles, and before the points it was paired by.
fn side_of(tr: &Translator, row: &MatchRow, side: Side) -> Element {
    let (first, team) = match side {
        Side::A => (true, &row.a),
        Side::B => (false, &row.b),
    };
    let points = row.points_before.map(|points| match side {
        Side::A => points.a.get(),
        Side::B => points.b.get(),
    });
    rsx! {
        if row.sides_have_roles {
            // keeps the mark on the line of the name's first word
            span { class: "role",
                icons::RoleOfSide { first }
                "\u{a0}"
            }
        }
        span { class: "team-name", {team_name(tr, team)} }
        if let Some(points) = points {
            // on the line of the name's last word
            span { class: "points-before",
                "\u{a0}"
                span { aria_hidden: "true", "({tr.number(points)})" }
                span { class: "visually-hidden", {t!(tr, "points-before", points = points)} }
            }
        }
    }
}

/// The buttons reporting a result of the match `row`, which has none yet: who won, a draw where
/// the round has one, and any other result in a dialog.
#[component]
fn ReportButtons(
    row: MatchRow,
    draws: bool,
    focus: Signal<Option<Focus>>,
    after_report: Focus,
) -> Element {
    let ctx = use_context::<Ctx>();
    let (phase, id, number) = (row.phase, row.id, row.number);
    let on_mounted = use_focus(focus, Focus::Report(id));
    // only reported by the tab that changes the competition
    let disabled = !ctx.changes();
    // right after a report this match may have moved under the pointer, see `Ctx::ignores`
    let waiting = use_just_reported();
    let tr = ctx.translator.read();
    let (a, b) = (team_name(&tr, &row.a), team_name(&tr, &row.b));
    let report = move |result| {
        move |click: MouseEvent| {
            if ctx.ignores(&click) {
                return;
            }
            if let Some(reported) = ctx.act(move |session| session.report(phase, id, result)) {
                ctx.announce_reported(reported);
                move_focus(focus, after_report);
            }
        }
    };
    // each beside its side's name, so that it names the side only for screen readers
    rsx! {
        button {
            class: "win a",
            disabled,
            class: if waiting { "just-reported" },
            aria_label: t!(tr, "wins", team = a.as_str()),
            onmounted: on_mounted,
            onclick: report(MatchResult::AWins),
            {tr.get("wins-short")}
        }
        if draws {
            button {
                class: "draw",
                disabled,
                class: if waiting { "just-reported" },
                aria_label: t!(tr, "draw-of", a = a.as_str(), b = b.as_str()),
                onclick: report(MatchResult::Draw),
                {tr.get("draw")}
            }
        }
        button {
            class: "win b",
            disabled,
            class: if waiting { "just-reported" },
            aria_label: t!(tr, "wins", team = b.as_str()),
            onclick: report(MatchResult::BWins),
            {tr.get("wins-short")}
        }
        // e.g. a forfeit, which the dialog enters
        EnterResult {
            row,
            focus,
            after_report,
            other: t!(tr, "other-result-of", number = number),
        }
    }
}

/// The result of the match `row`, of a round where a match may end in a draw if `draws`, the button
/// editing it in a dialog, and the button reopening it, which takes no click right after
/// this tab reported the result.
#[component]
fn ReportedResult(row: MatchRow, draws: bool, focus: Signal<Option<Focus>>) -> Element {
    let ctx = use_context::<Ctx>();
    let (phase, id) = (row.phase, row.id);
    // the button may show near where the result was reported, so right after a report it takes no
    // click, which would be the second of a double tap; shown later (another round, a reload), it
    // takes one at once
    let report = use_hook(|| *ctx.reported_at.peek());
    let waiting = use_memo(move || report.is_some() && (ctx.reported_at)() == report);
    // only reopened by the tab that changes the competition
    let disabled = !ctx.changes() || waiting();
    let tr = ctx.translator.read();
    // a win is shown by the mark at the winner's name, so said only to screen readers, which may
    // not read the mark; a draw has no such mark
    let shown = row.result == Some(MatchResult::Draw);
    let scored = row.parts_won.is_some() || !row.scores.is_empty();
    let decided_by = row.lost_by_either();
    // the games won, then the scores of the games, as `Translator::match_scores` writes them, the
    // latter giving way where the list is narrow
    let (won, games) = match row.parts_won {
        Some(won) => (
            Some(tr.score(won)),
            (!row.scores.is_empty()).then(|| format!("({})", tr.scores(&row.scores))),
        ),
        None => (None, Some(tr.scores(&row.scores))),
    };
    rsx! {
        if scored {
            // the scores say how it ended; who won is said to screen readers as well
            span { class: "visually-hidden", {result_text(&tr, &row)} }
            span { class: "result scores",
                if let Some(won) = won.clone() {
                    span { class: "parts-won", {won} }
                }
                if won.is_some() && games.is_some() {
                    " "
                }
                if let Some(games) = games {
                    span { class: if won.is_some() { "game-scores" }, {games} }
                }
            }
        } else {
            span { class: if shown { "result" } else { "result visually-hidden" },
                {result_text(&tr, &row)}
            }
        }
        // where a match may end in a draw, a win keeps the draw's room, so that the pairings of
        // every finished match line up
        if draws && !shown && !scored {
            span { class: "result-room", aria_hidden: "true", {tr.get("draw")} }
        }
        if row.details {
            ResultDetails { row: row.clone() }
        }
        // decided by an absence or a withdrawal, nothing was reported: the result goes with it, and
        // the one is taken back in the phase's players, the other under the entrants
        if let Some(lost_by) = decided_by {
            span { class: "by-absence", {lost_by_text(&tr, lost_by)} }
        }
        if decided_by != Some(LostBy::Withdrawal) {
            div { class: "finished-actions",
                // a result entered for a match an absence decided replaces what that decided
                EnterResult {
                    row: row.clone(),
                    focus,
                    after_report: Focus::Edit(id),
                    edit: true,
                }
                if decided_by.is_none() {
                    button {
                        class: "small quiet icon-only reopen",
                        disabled,
                        aria_label: t!(tr, "reopen-match", number = row.number),
                        title: t!(tr, "reopen-match", number = row.number),
                        onclick: move |_| {
                            if let Some(reopened) = ctx
                                .act(move |session| session.undo_report(phase, id))
                            {
                                ctx.announce(Announcement::Reopened(reopened));
                                move_focus(focus, Focus::Report(id));
                            }
                        },
                        // as in the bracket
                        icons::Undo {}
                    }
                }
            }
        }
    }
}

/// The rank of a place with a medal, on a disc in the medal's colour, said to screen readers by the
/// medal's name before it.
#[component]
pub fn MedalOf(medal: Medal, rank: u32) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let (class, name) = match medal {
        Medal::Gold => ("gold", "medal-gold"),
        Medal::Silver => ("silver", "medal-silver"),
        Medal::Bronze => ("bronze", "medal-bronze"),
    };
    rsx! {
        span { class: "place medal {class}",
            span { class: "visually-hidden", {tr.get(name)} }
            "{rank}"
        }
    }
}

/// The divisions of the phase `phase` with their headings, see [`headed_divisions`].
pub fn divisions_of(
    session: &Session,
    tr: &Translator,
    phase: PhaseId,
) -> Vec<(DivisionRef, Option<String>)> {
    session
        .phases()
        .iter()
        .find(|overview| overview.id == phase)
        .map(|overview| headed_divisions(tr, overview))
        .unwrap_or_default()
}

/// The divisions of the phase of `overview` with the heading each is shown under, `None` while it
/// has one: "Group A" where they are parallel, the format and the letter where they are levels,
/// e.g. "Single elimination A". None before its start.
pub fn headed_divisions(
    tr: &Translator,
    overview: &PhaseOverview,
) -> Vec<(DivisionRef, Option<String>)> {
    let several = overview.divisions.len() > 1;
    overview
        .divisions
        .iter()
        .map(|division| {
            let letter = division.division.letter();
            let heading = several.then(|| match overview.order {
                DivisionOrder::Parallel => t!(tr, "division-group", letter = letter.as_str()),
                DivisionOrder::Levels => t!(
                    tr,
                    "division-of-format",
                    format = capitalized(&tr.plugin(
                        overview.name.format.id,
                        PluginText::Label,
                        overview.name.format.label
                    )),
                    letter = letter.as_str()
                ),
            });
            (division.division, heading)
        })
        .collect()
}

/// What an id of an element of the division `division` ends in, so that the elements of several
/// divisions differ: nothing for the only division of a phase, else `-` and its letter.
pub fn id_suffix(division: DivisionRef, heading: &Option<String>) -> String {
    match heading {
        Some(_) => format!("-{}", division.letter().to_lowercase()),
        None => String::new(),
    }
}

/// What the tables of standings of a phase share, worked out once for all of them.
#[derive(PartialEq)]
struct SharedByTables {
    phases: Vec<PhaseOverview>,
    /// Whether the phase of the tables is finished.
    finished: bool,
    /// How the phase is configured, as far as the level of the settings shows it or it differs
    /// from what is expected.
    form: Option<FormView>,
}

impl SharedByTables {
    fn name_of(&self, tr: &Translator, phase: PhaseId) -> String {
        self.phases
            .iter()
            .find(|overview| overview.id == phase)
            .map(|overview| tr.phase_name(&overview.name))
            .unwrap_or_default()
    }
}

/// The standings of each division of the phase shown, or of the division `only` alone, then,
/// while all are shown, for each rank of parallel divisions a cut goes through, its rows compared
/// across the divisions.
#[component]
pub fn Standings(only: Option<usize>) -> Element {
    let ctx = use_context::<Ctx>();
    let Some(phase) = ctx.phase() else {
        return rsx! {};
    };
    let session = ctx.session.read();
    let phases = session.phases();
    let Some(overview) = phases.iter().find(|overview| overview.id == phase) else {
        return rsx! {};
    };
    let compared = if only.is_none() {
        session.compared(phase)
    } else {
        Vec::new()
    };
    let divisions: Vec<_> = headed_divisions(&ctx.translator.read(), overview)
        .into_iter()
        .filter(|(division, _)| only.is_none_or(|only| only == division.division))
        .collect();
    let groups = divisions.len();
    let several = groups > 1;
    let shared = Rc::new(SharedByTables {
        finished: matches!(overview.state, PhaseState::Finished { .. }),
        form: session
            .phase_form_to_edit(phase)
            .ok()
            .map(|form| form.view_told(*ctx.level.read())),
        phases,
    });
    rsx! {
        // side by side where there is room for several, so that the groups are seen at once
        div {
            class: if several { "division-standings side-by-side" } else { "division-standings" },
            style: "--groups: {groups}",
            for (division , heading) in divisions {
                DivisionStandings {
                    key: "{division.division}",
                    division,
                    heading,
                    shared: shared.clone(),
                }
            }
        }
        for compared in compared {
            ComparedStandings {
                key: "{compared.rank}",
                compared,
                shared: shared.clone(),
            }
        }
    }
}

/// The standings of `division`, under `heading` if the phase has several, with a line below the
/// rows going on alike.
#[component]
fn DivisionStandings(
    division: DivisionRef,
    heading: Option<String>,
    shared: Rc<SharedByTables>,
) -> Element {
    let ctx = use_context::<Ctx>();
    let suffix = id_suffix(division, &heading);
    let Some(standings) = ctx.session.read().standings(division) else {
        return rsx! {};
    };
    let tr = ctx.translator.read();
    let headers: Vec<_> = standings
        .columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let header = capitalized(&tr.column_header(column));
            let label = capitalized(&tr.column_label(column));
            let description = column
                .description
                .map(|english| tr.metric(column.metric, MetricText::Description, english));
            // the metric's whole name where the header abbreviates it, e.g. "SB"
            let about = match description {
                Some(description) if label != header => Some(format!("{label}: {description}")),
                Some(description) => Some(description),
                None => (label != header).then_some(label),
            };
            // of the calculator, e.g. the points for a win
            let settings: Vec<_> = shared
                .form
                .as_ref()
                .and_then(|form| form.fields_of(column.calculator))
                .unwrap_or_default()
                .iter()
                .map(|field| format!("{}: {}", tr.field_label(field), answer(&tr, field)))
                .collect();
            let about = match about {
                _ if settings.is_empty() => about,
                Some(about) => Some(format!("{about} ({})", settings.join(", "))),
                None => Some(settings.join(", ")),
            };
            // ids of metrics are namespaced by `::`; a metric may show in several columns
            let id = format!(
                "standings-about-{}-{index}{suffix}",
                column.metric.replace("::", "-")
            );
            (header, about, id)
        })
        .collect();
    // rank, name, metrics, matches played
    let span = standings.columns.len() + 3;
    let heading_id = format!("standings{suffix}");
    let title = heading.clone().unwrap_or_else(|| tr.get("standings"));
    // the table as text to copy, below the name of its division where the phase has several; who
    // goes on is a column, which a spreadsheet can use, rather than the line of a cut
    let goes_on = standings.rows.iter().any(|row| row.advances.is_some());
    let header = [tr.get("rank"), tr.get("name")]
        .into_iter()
        .chain(headers.iter().map(|(header, ..)| header.clone()))
        .chain([tr.get("played")])
        .chain(goes_on.then(|| tr.get("goes-on-to")))
        .collect();
    let copied: Vec<Vec<String>> = heading
        .map(|heading| vec![heading])
        .into_iter()
        .chain([header])
        .chain(standings.rows.iter().map(|row| {
            [row.rank.to_string(), team_name(&tr, &row.entrants)]
                .into_iter()
                .chain(
                    standings
                        .columns
                        .iter()
                        .zip(&row.cells)
                        .map(|(column, cell)| {
                            cell_text(&tr, column.metric, cell.as_ref()).unwrap_or_default()
                        }),
                )
                .chain([row.played.to_string()])
                .chain(goes_on.then(|| {
                    row.advances
                        .map(|advance| shared.name_of(&tr, advance.to))
                        .unwrap_or_default()
                }))
                .collect()
        }))
        .collect();
    let copy_label = t!(tr, "copy-table", table = title.as_str());
    rsx! {
        section { class: "card fits", aria_labelledby: "{heading_id}",
            h2 { id: "{heading_id}", {title.clone()} }
            // scrolls sideways if its columns do not fit, the names staying in sight
            div {
                class: "scroll",
                role: "group",
                tabindex: "0",
                aria_labelledby: "{heading_id}",
                table { id: "standing-list{suffix}", class: "standing-list",
                    // the heading of the card shows it
                    caption { class: "visually-hidden", {title} }
                    thead {
                        tr {
                            th { class: "rank", scope: "col", {tr.get("rank")} }
                            th { class: "name", scope: "col", {tr.get("name")} }
                            // named by the header alone, which the cells are read with, rather
                            // than with the toggletip's button too; what ranks first right after
                            // the names, the matches played last
                            for (header, about, id) in headers {
                                th { scope: "col", aria_label: "{header}",
                                    "{header}"
                                    if let Some(text) = about {
                                        " "
                                        Toggletip { id, subject: header.clone(), text }
                                    }
                                }
                            }
                            th { scope: "col", {tr.get("played")} }
                        }
                    }
                    tbody {
                        for row in standings.rows {
                            // the places with a medal, once every match is played, stand out
                            // the metrics of an entrant yet to play recede, all alike
                            tr {
                                class: if row.medal.is_some() { "podium" },
                                class: if row.played == 0 { "unplayed" },
                                "data-rank": row.medal.map(|_| row.rank.get()),
                                td { class: "rank",
                                    if let Some(medal) = row.medal {
                                        MedalOf { medal, rank: row.rank.get() }
                                    } else {
                                        span { class: "place", "{row.rank}" }
                                    }
                                }
                                th { class: "name", scope: "row",
                                    {team_name(&tr, &row.entrants)}
                                    if row.withdrawn {
                                        " "
                                        span { class: "withdrawn-tag", {tr.get("withdrawn")} }
                                    }
                                }
                                for (column, cell) in standings.columns.iter().zip(row.cells) {
                                    td { class: metric_class(&cell),
                                        {cell_text(&tr, column.metric, cell.as_ref())}
                                    }
                                }
                                td { class: "played", "{row.played}" }
                            }
                            if let Some(cut) = row.cut {
                                CutLine {
                                    phase: shared.name_of(&tr, cut.to),
                                    cut,
                                    span,
                                    comparison: false,
                                    finished: shared.finished,
                                }
                            }
                        }
                    }
                }
            }
            CopyTable { label: copy_label, rows: copied }
        }
    }
}

/// The rows of one place in parallel divisions a cut goes through, compared across the
/// divisions: their division and the metrics compared by, with a line below those going on.
#[component]
fn ComparedStandings(compared: Compared, shared: Rc<SharedByTables>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let id = format!("compared-{}", compared.rank);
    // name, division, metrics, matches played
    let span = compared.columns.len() + 3;
    let headers: Vec<_> = compared
        .columns
        .iter()
        .map(|column| capitalized(&tr.column_header(column)))
        .collect();
    rsx! {
        section { class: "card fits compared", aria_labelledby: "{id}",
            h2 { id: "{id}", {t!(tr, "compared-heading", rank = compared.rank.get())} }
            p { class: "hint", {tr.get("compared-hint")} }
            div {
                class: "scroll",
                role: "group",
                tabindex: "0",
                aria_labelledby: "{id}",
                table { class: "standing-list compared-list",
                    thead {
                        tr {
                            th { class: "name", scope: "col", {tr.get("name")} }
                            th { scope: "col", {tr.get("division")} }
                            for header in headers {
                                th { scope: "col", "{header}" }
                            }
                            th { scope: "col", {tr.get("played")} }
                        }
                    }
                    tbody {
                        for row in compared.rows {
                            tr {
                                th { class: "name", scope: "row",
                                    {team_name(&tr, &row.entrants)}
                                    if row.withdrawn {
                                        " "
                                        span { class: "withdrawn-tag", {tr.get("withdrawn")} }
                                    }
                                }
                                td { class: "division", {division_letter(row.division)} }
                                for (column , cell) in compared.columns.iter().zip(row.cells) {
                                    td { class: metric_class(&cell),
                                        {cell_text(&tr, column.metric, cell.as_ref())}
                                    }
                                }
                                td { class: "played", "{row.played}" }
                            }
                            if let Some(cut) = row.cut {
                                CutLine {
                                    phase: shared.name_of(&tr, cut.to),
                                    cut,
                                    span,
                                    comparison: true,
                                    finished: shared.finished,
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The line below the rows of a table of standings going on alike to the phase named `phase`,
/// across `span` columns, saying where they go and how: solid for places going on by their place,
/// dashed for those compared across the divisions, in the `comparison` itself too, as things stand
/// unless the phase is `finished`; and who of a tie the lot put below it.
#[component]
fn CutLine(cut: Cut, phase: String, span: usize, comparison: bool, finished: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let phase = phase.as_str();
    let text = match cut.how {
        _ if comparison && finished => t!(tr, "cut-comparison-final", phase = phase),
        _ if comparison => t!(tr, "cut-comparison", phase = phase),
        Advancing::ByPlace => t!(
            tr,
            "cut-by-place",
            from = cut.from.get(),
            through = cut.through.get(),
            count = cut.through.get() - cut.from.get() + 1,
            phase = phase,
        ),
        Advancing::Compared if finished => t!(
            tr,
            "cut-compared-final",
            place = cut.from.get(),
            phase = phase,
        ),
        Advancing::Compared => t!(tr, "cut-compared", place = cut.from.get(), phase = phase),
    };
    // a row below the line tied with the last above it would read as a mistake
    let by_lot = (!cut.below_by_lot.is_empty()).then(|| {
        let names: Vec<_> = cut
            .below_by_lot
            .iter()
            .map(|team| team_name(&tr, team))
            .collect();
        t!(tr, "cut-below-by-lot", names = names.join(", "))
    });
    rsx! {
        tr { class: if cut.how == Advancing::ByPlace { "cut" } else { "cut compared" },
            td { colspan: "{span}",
                // in sight while the table scrolls sideways
                span { class: "cut-text",
                    icons::ArrowUp {}
                    span {
                        span { class: "cut-where", "{text}" }
                        if let Some(by_lot) = by_lot {
                            span {
                                class: "cut-lot",
                                "data-teams": cut.below_by_lot.len(),
                                " · {by_lot}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The class of the cell of a metric showing `cell`: one that reads as words, e.g. a stage, may
/// wrap.
fn metric_class(cell: &Option<StandingCell>) -> &'static str {
    match cell {
        Some(StandingCell::Stage(_)) => "metric words",
        _ => "metric",
    }
}

/// What `cell` of a column of the metric `metric` shows, nothing if it is empty.
fn cell_text(tr: &Translator, metric: &str, cell: Option<&StandingCell>) -> Option<String> {
    cell.map(|cell| match cell {
        StandingCell::Metric(cell) => capitalized(&tr.cell(metric, cell)),
        StandingCell::Stage(stage) => capitalized(&tr.stage(stage)),
    })
}
