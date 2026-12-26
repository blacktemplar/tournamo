//! The courts and tables matches are played at (the places of
//! [`Session::set_places`](tournament_app::session::Session::set_places)): listing them in a
//! dialog, and starting a match at one or at none, moving it and taking its start back; or, chosen
//! there as well, a round played at once, each match at its board.

use std::convert::Infallible;

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Text, Translator},
    view::{Board, MatchRow},
};
use tournament_engine::Timestamp;

use crate::{
    announcement::Announcement,
    competition::{Ctx, use_just_reported},
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    focus::focus_later,
    i18n::t,
    icons, team_name,
};

/// The button opening the dialog that lists the courts and tables.
#[component]
pub fn CourtsButton() -> Element {
    let ctx = use_context::<Ctx>();
    let mut open = use_signal(|| false);
    let tr = ctx.translator.read();
    rsx! {
        button {
            id: "courts-button",
            class: "quiet small",
            r#type: "button",
            disabled: !ctx.changes(),
            onclick: move |_| open.set(true),
            {tr.get("courts")}
        }
        Dialog {
            open: Some(open()),
            on_open_change: move |is_open: bool| {
                open.set(is_open);
                if !is_open {
                    focus_later(&["#courts-button"]);
                }
            },
            DialogTitle { {tr.get("courts")} }
            DialogDescription { {tr.get("courts-description")} }
            // made anew each time it opens, so that it starts out empty
            if open() {
                CourtsForm {
                    close: move |()| {
                        open.set(false);
                        focus_later(&["#courts-button"]);
                    },
                }
            }
        }
    }
}

/// The name of `board` as a list of matches shows it, e.g. "Board 3".
pub fn board_name(tr: &Translator, board: &Board) -> String {
    match board {
        Board::Place(name) => name.clone(),
        Board::Number(number) => t!(tr, "board", number = *number),
    }
}

/// The choice whether one match is played after another or a round at once.
#[component]
fn HowMatchesArePlayed() -> Element {
    let ctx = use_context::<Ctx>();
    let chosen = ctx.session.read().plays_round_at_once();
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    let choices = [
        (false, "one-after-another", "one-after-another-hint"),
        (true, "round-at-once", "round-at-once-hint"),
    ];
    rsx! {
        fieldset { class: "how-played",
            legend { {tr.get("how-matches-are-played")} }
            for (at_once , name , hint) in choices {
                div { key: "{name}", class: "choice",
                    label {
                        input {
                            r#type: "radio",
                            name: "how-matches-are-played",
                            id: "{name}",
                            checked: at_once == chosen,
                            disabled,
                            aria_describedby: "{hint}",
                            onchange: move |_| {
                                let done = ctx.act(move |session| {
                                    Ok::<_, Infallible>(session.set_round_at_once(at_once))
                                });
                                if done.is_some() {
                                    ctx.announce(Announcement::PlaysRoundAtOnce(at_once));
                                }
                            },
                        }
                        " "
                        {tr.get(name)}
                    }
                    p { id: "{hint}", class: "hint", {tr.get(hint)} }
                }
            }
        }
    }
}

/// What the dialog holds: how the matches are played, the courts and tables open, each with the
/// button removing it, and the fields adding more by a word and how many.
#[component]
fn CourtsForm(close: EventHandler<()>) -> Element {
    let ctx = use_context::<Ctx>();
    let mut name = use_signal(String::new);
    let mut count = use_signal(String::new);
    let mut error = use_signal(|| None::<Text>);
    let places = ctx.session.read().places();
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    let mut remove = move |place: &str| match ctx.try_act(|session| session.remove_place(place)) {
        Ok(_) => {
            error.set(None);
            ctx.announce(Announcement::RemovedPlace(place.to_owned()));
            focus_later(&["#court-name"]);
        }
        Err(why) => error.set(Some(why)),
    };
    rsx! {
        form {
            id: "courts-form",
            class: "dialog-form",
            onmounted: move |_| focus_later(&["#court-name"]),
            onsubmit: move |event| {
                event.prevent_default();
                match ctx.try_act(|session| session.add_places(&name.peek(), &count.peek())) {
                    Ok(added) => {
                        name.set(String::new());
                        count.set(String::new());
                        error.set(None);
                        ctx.announce(Announcement::AddedPlaces(added));
                        focus_later(&["#court-name"]);
                    }
                    Err(why) => error.set(Some(why)),
                }
            },
            HowMatchesArePlayed {}
            if !places.is_empty() {
                ul { id: "court-list", class: "court-list",
                    for place in places {
                        li { key: "{place}",
                            span { class: "court-name", "{place}" }
                            button {
                                r#type: "button",
                                class: "small quiet icon-only",
                                disabled,
                                aria_label: t!(tr, "remove-court", place = place.as_str()),
                                title: t!(tr, "remove-court", place = place.as_str()),
                                onclick: move |_| remove(&place),
                                icons::Trash {}
                            }
                        }
                    }
                }
            }
            div { class: "field number-field",
                label { r#for: "court-name", {tr.get("court-name")} }
                input {
                    id: "court-name",
                    r#type: "text",
                    autocomplete: "off",
                    aria_describedby: "court-hint",
                    disabled,
                    value: "{name}",
                    oninput: move |event| name.set(event.value()),
                }
            }
            div { class: "field number-field",
                label { r#for: "court-count", {tr.get("court-count")} }
                input {
                    id: "court-count",
                    class: "number",
                    r#type: "text",
                    inputmode: "numeric",
                    autocomplete: "off",
                    aria_describedby: "court-hint",
                    disabled,
                    value: "{count}",
                    oninput: move |event| count.set(event.value()),
                }
            }
            p { id: "court-hint", class: "hint", {tr.get("court-hint")} }
            div { class: "dialog-buttons",
                p { class: "error", role: "alert",
                    if let Some(why) = error() {
                        {tr.sentence(&why)}
                    }
                }
                button { r#type: "submit", class: "primary", disabled, {tr.get("add-courts")} }
                button { r#type: "button", onclick: move |_| close.call(()), {tr.get("close")} }
            }
        }
    }
}

/// Where the focus goes once a match was started: to starting the first one ready, while a court or
/// table is free.
const NEXT_TO_START: [&str; 2] = ["#match-list .match:not(.out-of-turn) .send", "#upcoming"];

/// How the row of a match starts it, see [`StartButtons`].
#[derive(Clone, PartialEq)]
pub struct StartFrom {
    /// What a click of the first button does; `None` for no such button.
    pub first: Option<StartButton>,
    /// Whether there is a button opening [`SendDialog`], for the other courts and tables or for
    /// taking the start back.
    pub elsewhere: bool,
    /// The match that dialog is open for.
    pub asked: Signal<Option<MatchRow>>,
}

/// What a button in the row of a match does at once.
#[derive(Clone, PartialEq)]
pub enum StartButton {
    /// Starts it at this court or table.
    SendTo(String),
    /// Starts it, at none.
    Start,
    /// Takes its start back.
    TakeBack,
}

/// Where the match of `row` is played now: its court or table, or only that it is played; `None`
/// if it is not.
pub fn where_played(tr: &Translator, row: &MatchRow) -> Option<String> {
    let played = || row.playing.then(|| tr.get("playing-now"));
    row.place.clone().or_else(played)
}

/// The buttons starting the match `row`, moving it or taking its start back, as `from` says.
#[component]
pub fn StartButtons(row: MatchRow, from: StartFrom) -> Element {
    let ctx = use_context::<Ctx>();
    let (phase, id, number) = (row.phase, row.id, row.number);
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    let mut asked = from.asked;
    // see `Ctx::ignores`
    let waiting = use_just_reported();
    let beside_first = from.first.is_some();
    let elsewhere = match &row.place {
        Some(place) => t!(tr, "move-match", number = number, place = place.as_str()),
        None => t!(tr, "send-match-elsewhere", number = number),
    };
    let to_take_back = row.clone();
    let start = move |click: &MouseEvent, place: Option<String>| {
        // the next match moved under the pointer of a double click
        if ctx.ignores(click) {
            return;
        }
        let started = ctx.act(|session| session.start_match(phase, id, place.as_deref()));
        if started.is_some() {
            ctx.announce(Announcement::StartedMatch(number, place));
            focus_later(&NEXT_TO_START);
        }
    };
    rsx! {
        span { class: "send-buttons",
            match from.first {
                Some(StartButton::SendTo(place)) => rsx! {
                    button {
                        id: "send-{number}",
                        class: "small send",
                        class: if waiting { "just-reported" },
                        r#type: "button",
                        disabled,
                        aria_label: t!(tr, "send-match", number = number, place = place.as_str()),
                        onclick: {
                            let place = place.clone();
                            move |click| start(&click, Some(place.clone()))
                        },
                        icons::ArrowRight {}
                        span { class: "court-name", "{place}" }
                    }
                },
                Some(StartButton::Start) => rsx! {
                    button {
                        id: "send-{number}",
                        class: "small quiet send",
                        class: if waiting { "just-reported" },
                        r#type: "button",
                        disabled,
                        aria_label: t!(tr, "start-match", number = number),
                        onclick: move |click| start(&click, None),
                        {tr.get("start-match-short")}
                    }
                },
                Some(StartButton::TakeBack) => rsx! {
                    button {
                        id: "elsewhere-{number}",
                        class: "small quiet",
                        class: if waiting { "just-reported" },
                        r#type: "button",
                        disabled,
                        aria_label: t!(tr, "take-back-start-of", number = number),
                        onclick: move |click| {
                            if !ctx.ignores(&click) {
                                take_back(ctx, &to_take_back);
                            }
                        },
                        {tr.get("take-back-start-short")}
                    }
                },
                None => rsx! {},
            }
            if from.elsewhere {
                button {
                    id: "elsewhere-{number}",
                    class: if beside_first { "small quiet icon-only" } else { "small quiet" },
                    r#type: "button",
                    disabled,
                    aria_label: elsewhere.clone(),
                    title: elsewhere,
                    onclick: move |_| asked.set(Some(row.clone())),
                    // in words where it stands alone: the ellipsis is that of any other result
                    if beside_first {
                        icons::ChevronDown {}
                    } else {
                        {tr.get("move-short")}
                    }
                }
            }
        }
    }
}

/// Takes back the start of the match `row`, and returns whether that was done.
fn take_back(ctx: Ctx, row: &MatchRow) -> bool {
    let done = ctx.act(|session| Ok::<_, Infallible>(session.take_back_start(row.phase, row.id)));
    if done.is_some() {
        ctx.announce(Announcement::TookBackStart(row.number));
        focus_match(row.number);
    }
    done.is_some()
}

/// The dialog sending the match `asked` to any court or table free, or taking its start back, while
/// there is one.
#[component]
pub fn SendDialog(asked: Signal<Option<MatchRow>>) -> Element {
    let row = asked();
    rsx! {
        Dialog {
            open: Some(row.is_some()),
            on_open_change: move |is_open: bool| {
                let row = asked.peek().clone();
                if let Some(row) = row.filter(|_| !is_open) {
                    asked.set(None);
                    focus_match(row.number);
                }
            },
            if let Some(row) = row {
                SendChoice { row, close: move |()| asked.set(None) }
            }
        }
    }
}

/// What [`SendDialog`] holds for the match `row`, calling `close` once done or cancelled.
#[component]
fn SendChoice(row: MatchRow, close: EventHandler<()>) -> Element {
    let ctx = use_context::<Ctx>();
    let mut error = use_signal(|| None::<Text>);
    let free = ctx.session.read().free_places();
    let disabled = !ctx.changes();
    let tr = ctx.translator.read();
    let (phase, id, number) = (row.phase, row.id, row.number);
    let moved = row.playing;
    let title = match &row.place {
        Some(place) => t!(tr, "move-match", number = number, place = place.as_str()),
        // also one played already, at none
        None => t!(tr, "send-match-title", number = number),
    };
    let mut send = move |place: String| match ctx
        .try_act(|session| session.start_match(phase, id, Some(&place)))
    {
        Ok(_) => {
            close.call(());
            ctx.announce(Announcement::StartedMatch(number, Some(place)));
            if moved {
                focus_match(number);
            } else {
                focus_later(&NEXT_TO_START);
            }
        }
        Err(why) => error.set(Some(why)),
    };
    rsx! {
        DialogTitle { {title} }
        DialogDescription { "{team_name(&tr, &row.a)} – {team_name(&tr, &row.b)}" }
        if free.is_empty() {
            p { {tr.get("no-court-free")} }
        }
        ul { id: "free-courts", class: "court-list",
            for place in free {
                li { key: "{place}",
                    button {
                        r#type: "button",
                        disabled,
                        onclick: {
                            let place = place.clone();
                            move |_| send(place.clone())
                        },
                        "{place}"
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
            if moved {
                button {
                    r#type: "button",
                    disabled,
                    onclick: move |_| {
                        if take_back(ctx, &row) {
                            close.call(());
                        }
                    },
                    {tr.get("take-back-start")}
                }
            }
            button {
                r#type: "button",
                onclick: move |_| {
                    close.call(());
                    focus_match(number);
                },
                {tr.get("cancel")}
            }
        }
    }
}

/// Moves the focus to the buttons starting the match numbered `number`, wherever it is listed now.
fn focus_match(number: usize) {
    focus_later(&[
        &format!("#elsewhere-{number}"),
        &format!("#send-{number}"),
        "#upcoming",
    ]);
}

/// `time` as a clock where the browser is shows it, e.g. "14:05".
pub fn clock_time(time: Timestamp) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "milliseconds of a date fit an f64"
    )]
    let date = js_sys::Date::new(&(time.unix_millis() as f64).into());
    format!("{}:{:02}", date.get_hours(), date.get_minutes())
}
