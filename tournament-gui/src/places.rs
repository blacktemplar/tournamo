//! The places of a competition and the ways between them.
//!
//! A competition has the same places before and after its start ([`Place`], named by the URL
//! after its key): its overview, its entrants, its phases (each a page of its own, with its views
//! as tabs once it is started), and once started its matches (the floor) and its ranking. Where
//! the screen has room a sidebar ([`Sidebar`]) leads to each; on a tablet or phone a bar at the
//! bottom ([`TabBar`]) leads to the overview, the matches, the phases and the entrants, and a
//! phase's page goes back up to the list of phases by the arrow of the bar on top.

use std::num::NonZeroUsize;

use dioxus::prelude::*;
use tournament_app::{
    i18n::Translator,
    storage::CompetitionKey,
    view::{
        Chart, DivisionRef, MatchesOf, OpeningView, PhaseOverview, PhaseState, division_letter,
    },
};
use tournament_engine::PhaseId;

use crate::{
    competition::Ctx,
    focus::focus_later,
    go_to,
    i18n::t,
    icons,
    page_links::PageLinks,
    phase::AddPhaseDialog,
    phases::{StartPhaseButton, sources_text},
    play::{divisions_of, headed_divisions, round_of},
};

/// What of a competition the URL names after its key and a `/`, see [`Place::in_fragment`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// What the competition stands at, and before its start how it is set up; the key alone.
    Overview,
    /// The matches to play of every running phase, or of one, or of a division of one.
    Matches {
        /// The number from 1 of the phase shown alone, if any.
        phase: Option<NonZeroUsize>,
        /// The division of that phase shown alone, by its index, if any.
        division: Option<usize>,
    },
    Entrants,
    /// The list of its phases, the top of the phone's tab of the phases.
    Phases,
    Ranking,
    /// A phase.
    Phase {
        /// Its number from 1; `None` only where the URL names none, which [`Ctx::place`] resolves
        /// to the phase shown first.
        number: Option<NonZeroUsize>,
        /// Its view, or else the one seen last of it (see [`Ctx::view_of`]).
        view: Option<View>,
        /// The division shown alone, by its index, or else all of them.
        division: Option<usize>,
    },
}

/// What the URL names the places by, see [`Place::in_fragment`].
const MATCHES: &str = "matches";
const ENTRANTS: &str = "entrants";
const PHASES: &str = "phases";
const RANKING: &str = "ranking";

impl Place {
    /// The place `fragment`, what the URL holds after the key and a `/`, names: nothing for the
    /// overview, `matches` (followed by the number of the phase shown alone and the letter of its
    /// division shown alone, if any, e.g. `matches/2/c`), `entrants`, `phases`, `ranking`, or a
    /// phase by its number, its view and the letter of the division shown alone, the latter two
    /// left out from the end, e.g. `2/standings/c`, `2/rounds` or `2`. A view without a number is
    /// of the phase shown first, as the URLs of older versions name it.
    pub fn in_fragment(fragment: &str) -> Option<Self> {
        match fragment {
            "" => return Some(Self::Overview),
            ENTRANTS => return Some(Self::Entrants),
            PHASES => return Some(Self::Phases),
            RANKING => return Some(Self::Ranking),
            _ => {}
        }
        if let Some(rest) = fragment
            .strip_prefix(MATCHES)
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        {
            let mut parts = rest.split('/').skip(1).filter(|part| !part.is_empty());
            let phase = parts.next().map(str::parse).transpose().ok()?;
            let division = parts.next().map(division_of_letters);
            if parts.next().is_some() || division.is_some_and(|division| division.is_none()) {
                return None;
            }
            return Some(Self::Matches {
                phase,
                division: division.flatten(),
            });
        }
        let mut parts = fragment.split('/').peekable();
        let number = match parts.peek().map(|part| part.parse::<NonZeroUsize>()) {
            Some(Ok(number)) => {
                parts.next();
                Some(number)
            }
            _ => None,
        };
        let view = match parts.next() {
            None | Some("") => None,
            Some(view) => Some(View::in_fragment(view)?),
        };
        let division = match parts.next() {
            None | Some("") => None,
            Some(letters) => Some(division_of_letters(letters)?),
        };
        Some(Self::Phase {
            number,
            view,
            division,
        })
    }

    /// The fragment of the URL showing this place of the competition `key`, `chart` being the
    /// chart of the phase shown, which names its view.
    pub fn fragment(self, key: CompetitionKey, chart: Option<Chart>) -> String {
        let place = match self {
            Self::Overview => return key.to_string(),
            Self::Matches { phase, division } => {
                let mut place = MATCHES.to_owned();
                if let Some(phase) = phase {
                    place.push_str(&format!("/{phase}"));
                    if let Some(division) = division {
                        place.push('/');
                        place.push_str(&division_letter(division).to_lowercase());
                    }
                }
                place
            }
            Self::Entrants => ENTRANTS.to_owned(),
            Self::Phases => PHASES.to_owned(),
            Self::Ranking => RANKING.to_owned(),
            Self::Phase {
                number,
                view,
                division,
            } => {
                let mut parts = Vec::new();
                parts.extend(number.map(|number| number.to_string()));
                if let Some(view) = view {
                    parts.push(view.fragment_of(chart).to_owned());
                    parts.extend(division.map(|index| division_letter(index).to_lowercase()));
                }
                parts.join("/")
            }
        };
        format!("{key}/{place}")
    }

    /// Whether this is a place of the phases: their list, the ranking or a phase, which the
    /// phone's tab of the phases leads to.
    fn of_phases(self) -> bool {
        matches!(self, Self::Phases | Self::Ranking | Self::Phase { .. })
    }

    /// The matches of every running phase.
    pub const MATCHES: Self = Self::Matches {
        phase: None,
        division: None,
    };
}

/// The index of the division known by `letters`, see
/// [`division_letter`], in either case.
fn division_of_letters(letters: &str) -> Option<usize> {
    let mut number = 0usize;
    for letter in letters.chars() {
        let letter = letter.to_ascii_uppercase();
        if !letter.is_ascii_uppercase() {
            return None;
        }
        number = number
            .checked_mul(26)?
            .checked_add(usize::from(letter as u8 - b'A') + 1)?;
    }
    number.checked_sub(1)
}

/// A view of a started phase, a tab of its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Standings,
    /// Its bracket or its cross table, as its format has one.
    Chart,
    /// Its matches, round by round, and those that can be played now.
    Rounds,
    /// Who plays in it: its absences, who joined it late, its teams.
    Players,
    /// How it is played.
    Settings,
}

impl View {
    /// The view `fragment` names, see [`Self::fragment_of`]; `phase` too, the settings' name in
    /// the URLs of older versions.
    fn in_fragment(fragment: &str) -> Option<Self> {
        match fragment {
            "standings" => Some(Self::Standings),
            "bracket" | "cross-table" => Some(Self::Chart),
            "rounds" => Some(Self::Rounds),
            "players" => Some(Self::Players),
            "settings" | "phase" => Some(Self::Settings),
            _ => None,
        }
    }

    /// What the URL names it by. The chart is named by what it is, which `chart` says.
    fn fragment_of(self, chart: Option<Chart>) -> &'static str {
        match self {
            Self::Standings => "standings",
            Self::Chart => match chart {
                Some(Chart::CrossTable) => "cross-table",
                _ => "bracket",
            },
            Self::Rounds => "rounds",
            Self::Players => "players",
            Self::Settings => "settings",
        }
    }

    /// What it is called. The chart is called by what it is, which `chart` says.
    pub fn label(self, tr: &Translator, chart: Option<Chart>) -> String {
        tr.get(match self {
            Self::Standings => "standings",
            Self::Chart => match chart {
                Some(Chart::CrossTable) => "cross-table",
                _ => "bracket",
            },
            Self::Rounds => "rounds",
            Self::Players => "players",
            Self::Settings => "settings",
        })
    }
}

impl From<OpeningView> for View {
    fn from(opening: OpeningView) -> Self {
        match opening {
            OpeningView::Bracket | OpeningView::CrossTable => Self::Chart,
            OpeningView::Rounds => Self::Rounds,
        }
    }
}

/// Goes to what a start opens: the page of the phase it started alone at `opening`, its view that
/// shows what was drawn, see
/// [`Session::opening_view`](tournament_app::session::Session::opening_view); the overview for
/// `None`, where it started several phases, which it shows side by side. The focus goes to the
/// page, the button starting being gone.
pub fn go_to_opening(ctx: Ctx, opening: Option<(PhaseId, OpeningView)>) {
    let place = opening
        .and_then(|(phase, view)| {
            let index = ctx
                .session
                .peek()
                .phases()
                .iter()
                .position(|overview| overview.id == phase)?;
            Some(Place::Phase {
                number: NonZeroUsize::new(index + 1),
                view: Some(view.into()),
                division: None,
            })
        })
        .unwrap_or(Place::Overview);
    go_to_place(ctx, place);
    focus_later(&["main"]);
}

/// Goes to `place` of the competition open, as an entry of the history; what the last action did
/// is no longer said, since it would read as being about what is shown there.
pub fn go_to_place(ctx: Ctx, place: Place) {
    ctx.forget_announcement();
    go_to(&ctx.fragment(place));
}

/// The places of the competition where the screen has room: the way back to all competitions,
/// the name of the competition, its overview, its entrants, its phases, each with how far it is,
/// adding one, and its ranking once started; at its bottom the page's links.
#[component]
pub fn Sidebar() -> Element {
    let ctx = use_context::<Ctx>();
    let place = ctx.place();
    let session = ctx.session.read();
    let name = session.name().to_owned();
    let started = session.competition().is_started();
    let entrants = session.entrants().len();
    let phases = session.phases();
    let ready = session.ready_count();
    drop(session);
    let shown = ctx.phase();
    let tr = ctx.translator.read();
    let current = |here: bool| here.then_some("page");
    rsx! {
        nav { class: "sidebar", aria_label: tr.get("competition-places"),
            a { class: "back", href: "#",
                icons::ChevronLeft {}
                {tr.get("all-competitions")}
            }
            p { class: "sidebar-name competition-name", "{name}" }
            p { class: "sidebar-state",
                {t!(tr, "entrants-count", count = entrants)}
                " · "
                if started {
                    {tr.get("competition-running")}
                } else {
                    {tr.get("competition-setting-up")}
                }
            }
            ul { class: "nav-list",
                li {
                    a {
                        href: "#{ctx.fragment(Place::Overview)}",
                        onclick: move |_| ctx.forget_announcement(),
                        aria_current: current(place == Place::Overview),
                        icons::Home {}
                        span { class: "nav-label", {tr.get("overview")} }
                    }
                }
                if started {
                    li {
                        a {
                            href: "#{ctx.fragment(Place::MATCHES)}",
                            onclick: move |_| ctx.forget_announcement(),
                            aria_current: current(matches!(place, Place::Matches { .. })),
                            icons::List {}
                            span { class: "nav-label", {tr.get("matches")} }
                            span { class: "nav-count", {t!(tr, "ready-count", count = ready)} }
                        }
                    }
                }
                li {
                    a {
                        href: "#{ctx.fragment(Place::Entrants)}",
                        onclick: move |_| ctx.forget_announcement(),
                        aria_current: current(place == Place::Entrants),
                        icons::Users {}
                        span { class: "nav-label", {tr.get("entrants")} }
                        span { class: "nav-count", "{entrants}" }
                    }
                }
                // before the start how it is played is set up on a page of its own
                if !started {
                    li {
                        a {
                            href: "#{ctx.fragment(Place::Phases)}",
                            onclick: move |_| ctx.forget_announcement(),
                            aria_current: current(place == Place::Phases),
                            icons::Layers {}
                            span { class: "nav-label", {tr.get("how-it-is-played")} }
                        }
                    }
                }
            }
            if !phases.is_empty() || started {
                p { id: "sidebar-phases", class: "nav-heading", {tr.get("phases")} }
                ul { class: "nav-list", aria_labelledby: "sidebar-phases",
                    for (index , phase) in phases.iter().enumerate() {
                        li { key: "{index}",
                            a {
                                class: "phase-link",
                                href: "#{ctx.phase_link(index)}",
                                onclick: move |_| ctx.forget_announcement(),
                                aria_current: current(
                                    matches!(place, Place::Phase { .. }) && shown == Some(phase.id),
                                ),
                                StateIcon { state: phase.state.clone() }
                                span { class: "nav-label", {tr.phase_name(&phase.name)} }
                                if let Some(progress) = progress(phase) {
                                    span { class: "nav-count", {progress} }
                                }
                            }
                        }
                    }
                    if started && ctx.actions().add_phase {
                        li { AddPhaseDialog {} }
                    }
                }
            }
            if started {
                ul { class: "nav-list",
                    li {
                        a {
                            class: "phase-link",
                            href: "#{ctx.fragment(Place::Ranking)}",
                            onclick: move |_| ctx.forget_announcement(),
                            aria_current: current(place == Place::Ranking),
                            icons::Trophy {}
                            span { class: "nav-label", {tr.get("ranking")} }
                        }
                    }
                }
            }
            PageLinks {}
        }
    }
}

/// How far `phase` is, as a list of the phases shows it beside its name: the matches with a
/// result of all its matches, once it has any.
fn progress(phase: &PhaseOverview) -> Option<String> {
    let (played, matches) = played_of(phase);
    (matches > 0).then(|| format!("{played}/{matches}"))
}

/// The matches of `phase` with a result, and all its matches.
fn played_of(phase: &PhaseOverview) -> (usize, usize) {
    phase
        .divisions
        .iter()
        .fold((0, 0), |(played, matches), division| {
            (played + division.played, matches + division.matches)
        })
}

/// The places of the competition where the screen is narrow, a bar at its bottom: the overview,
/// once started the matches, the phases (the only one straight away), and the entrants.
#[component]
pub fn TabBar() -> Element {
    let ctx = use_context::<Ctx>();
    let place = ctx.place();
    let phases = ctx.session.read().phases().len();
    let started = ctx.session.read().competition().is_started();
    let ready = ctx.session.read().ready_count();
    let tr = ctx.translator.read();
    let ready_text = t!(tr, "ready-count", count = ready);
    let current = |here: bool| here.then_some("page");
    // where the tab of the phases leads: before the start how the competition is played, then the
    // only phase, else their list
    let to_phases = if !started {
        ctx.fragment(Place::Phases)
    } else if phases == 1 {
        ctx.phase_link(0)
    } else {
        ctx.fragment(Place::Phases)
    };
    rsx! {
        nav { class: "tab-bar", aria_label: tr.get("competition-places"),
            a {
                href: "#{ctx.fragment(Place::Overview)}",
                onclick: move |_| ctx.forget_announcement(),
                aria_current: current(place == Place::Overview),
                icons::Home {}
                span { class: "nav-label", {tr.get("overview")} }
            }
            if started {
                a {
                    href: "#{ctx.fragment(Place::MATCHES)}",
                    onclick: move |_| ctx.forget_announcement(),
                    aria_current: current(matches!(place, Place::Matches { .. })),
                    icons::List {}
                    span { class: "nav-label",
                        {tr.get("matches")}
                        if ready > 0 {
                            " "
                            span { class: "badge",
                                span { aria_hidden: "true", "{ready}" }
                                span { class: "visually-hidden", {ready_text} }
                            }
                        }
                    }
                }
            }
            a {
                href: "#{to_phases}",
                onclick: move |_| ctx.forget_announcement(),
                aria_current: current(place.of_phases()),
                icons::Layers {}
                span { class: "nav-label", {tr.get("phases")} }
            }
            a {
                href: "#{ctx.fragment(Place::Entrants)}",
                onclick: move |_| ctx.forget_announcement(),
                aria_current: current(place == Place::Entrants),
                icons::Users {}
                span { class: "nav-label", {tr.get("entrants")} }
            }
        }
    }
}

/// The state of a phase as an icon, named for screen readers.
#[component]
pub fn StateIcon(state: PhaseState) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let (icon, class, text) = match state {
        PhaseState::NotStarted { .. } => {
            (rsx! { icons::Circle {} }, "waiting", "phase-not-started")
        }
        PhaseState::Running => (rsx! { icons::HalfCircle {} }, "live", "phase-running"),
        PhaseState::Finished { .. } => (rsx! { icons::Check {} }, "done", "phase-done"),
    };
    rsx! {
        span { class: "phase-state {class}",
            {icon}
            span { class: "visually-hidden", {tr.get(text)} " " }
        }
    }
}

/// The phases of the competition, each a link to it with its state, how far it is and where its
/// entrants come from, how far each of its groups is while it runs, and the buttons starting
/// those that can start now; then, once started, the ranking, and where `adding`, the button
/// adding a phase.
#[component]
pub fn PhaseList(adding: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let session = ctx.session.read();
    let phases = session.phases();
    let started = session.competition().is_started();
    let tr = ctx.translator.read();
    // what the link of each phase says beside its name, and its groups while it runs
    let shown: Vec<_> = phases
        .iter()
        .map(|phase| {
            let meta = match &phase.state {
                PhaseState::Running => {
                    let played = progress(phase)
                        .map(|played| t!(tr, "matches-played", played = played.as_str()));
                    let round =
                        session
                            .current_round(phase.id)
                            .map(|summary| match &summary.stage {
                                Some(stage) => tr.stage(stage),
                                None => {
                                    let last = session.last_round(MatchesOf::phase(phase.id));
                                    round_of(&tr, summary.round, last)
                                }
                            });
                    match (round, played) {
                        (Some(round), Some(played)) => {
                            Some(t!(tr, "phase-round-played", round = round, played = played))
                        }
                        (round, played) => round.or(played),
                    }
                }
                PhaseState::NotStarted { waiting_for } if !waiting_for.is_empty() => {
                    let names = waiting_for
                        .iter()
                        .filter_map(|source| session.name_of_phase(source.phase))
                        .map(|name| tr.phase_name(&name))
                        .collect::<Vec<_>>()
                        .join(&tr.get("list-separator"));
                    Some(t!(tr, "phase-after", phases = names))
                }
                PhaseState::NotStarted { .. } => None,
                PhaseState::Finished { .. } => Some(tr.get("finished")),
            };
            let groups: Vec<_> = if phase.state == PhaseState::Running && phase.divisions.len() > 1
            {
                headed_divisions(&tr, phase)
                    .into_iter()
                    .zip(&phase.divisions)
                    .map(|((division, heading), overview)| {
                        (
                            division.letter(),
                            heading.unwrap_or_default(),
                            (overview.matches > 0)
                                .then(|| format!("{}/{}", overview.played, overview.matches)),
                            overview.finished,
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
            (meta, groups)
        })
        .collect();
    drop(session);
    rsx! {
        section { class: "card", aria_labelledby: "phase-list-heading",
            h2 { id: "phase-list-heading", tabindex: "-1", {tr.get("phases")} }
            if phases.is_empty() {
                p { class: "empty", {tr.get("no-phases")} }
            }
            ul { class: "phase-list",
                for (index , (phase , (meta , groups))) in phases.iter().zip(shown).enumerate() {
                    li { key: "{index}",
                        a {
                            href: "#{ctx.phase_link(index)}",
                            onclick: move |_| ctx.forget_announcement(),
                            StateIcon { state: phase.state.clone() }
                            span { class: "phase-line",
                                span { class: "nav-label", {tr.phase_name(&phase.name)} }
                                if let Some(meta) = meta {
                                    span { class: "nav-count", {meta} }
                                }
                            }
                            icons::ChevronRight {}
                        }
                        // what the link says in numbers, drawn
                        if !phase.divisions.is_empty() {
                            progress {
                                class: "phase-progress",
                                aria_hidden: "true",
                                max: "{played_of(phase).1.max(1)}",
                                value: "{played_of(phase).0}",
                            }
                        }
                        if phases.len() > 1 {
                            p { class: "sources", {sources_text(&tr, &phases, &phase.sources)} }
                        }
                        if !groups.is_empty() {
                            ul {
                                class: "group-progress",
                                aria_label: tr.get("groups-progress"),
                                for (letter , heading , played , done) in groups {
                                    li { key: "{letter}", class: if done { "done" },
                                        span { aria_hidden: "true", "{letter}" }
                                        span { class: "visually-hidden", "{heading}:" }
                                        if let Some(played) = played {
                                            " {played}"
                                        }
                                    }
                                }
                            }
                        }
                        if started && can_start(&phase.state) && ctx.changes() {
                            div { class: "start-buttons",
                                StartPhaseButton { phase: phase.id, primary: true }
                            }
                        }
                    }
                }
                if started {
                    li {
                        a {
                            href: "#{ctx.fragment(Place::Ranking)}",
                            onclick: move |_| ctx.forget_announcement(),
                            icons::Trophy {}
                            span { class: "nav-label", {tr.get("ranking")} }
                            icons::ChevronRight {}
                        }
                    }
                }
            }
            if adding && started && ctx.actions().add_phase {
                AddPhaseDialog {}
            }
        }
    }
}

/// Whether a phase in `state` can start now: not started, waiting for no phase.
fn can_start(state: &PhaseState) -> bool {
    matches!(state, PhaseState::NotStarted { waiting_for } if waiting_for.is_empty())
}

/// The views of the started phase `phase`, a tab each: its standings, its chart where it has one,
/// its rounds, its players and how it is played; `shown` is the one shown.
#[component]
pub fn PhaseTabs(phase: PhaseId, shown: View) -> Element {
    let ctx = use_context::<Ctx>();
    let chart = ctx.session.read().chart(DivisionRef::first(phase));
    let tr = ctx.translator.read();
    let views = [
        View::Standings,
        View::Chart,
        View::Rounds,
        View::Players,
        View::Settings,
    ]
    .into_iter()
    .filter(|view| *view != View::Chart || chart.is_some());
    rsx! {
        nav { class: "view-switch", aria_label: tr.get("views-of-phase"),
            for view in views {
                a {
                    key: "{view:?}",
                    href: "#{ctx.fragment(ctx.place_of_view(view))}",
                    onclick: move |_| ctx.forget_announcement(),
                    aria_current: (view == shown).then_some("page"),
                    {view.label(&tr, chart)}
                }
            }
        }
    }
}

/// Makes a swipe sideways across the views of a phase (`.phase-views`) show the division after
/// or before the one shown, as its chip would, e.g. on a phone, where one is shown at a time: a
/// quick stroke, mostly sideways, not starting in what scrolls sideways itself, e.g. a table, nor
/// in a field.
pub fn use_division_swipe() {
    use_hook(|| {
        _ = document::eval(
            r#"
            let start = null;
            // whether `element`, within `views`, or anything around it there scrolls sideways
            const scrollsSideways = (element, views) => {
                for (; element && element !== views; element = element.parentElement) {
                    const overflow = getComputedStyle(element).overflowX;
                    if ((overflow === "auto" || overflow === "scroll")
                        && element.scrollWidth > element.clientWidth) {
                        return true;
                    }
                }
                return false;
            };
            document.addEventListener("touchstart", (event) => {
                start = null;
                const target = event.target;
                if (event.touches.length !== 1 || !(target instanceof Element)) return;
                const views = target.closest(".phase-views");
                if (!views || target.closest("input, textarea, select, [role=dialog]")) return;
                if (scrollsSideways(target, views)) return;
                const touch = event.touches[0];
                start = { x: touch.clientX, y: touch.clientY, time: event.timeStamp };
            }, { passive: true });
            document.addEventListener("touchcancel", () => { start = null; }, { passive: true });
            document.addEventListener("touchend", (event) => {
                if (!start) return;
                const touch = event.changedTouches[0];
                const [dx, dy] = [touch.clientX - start.x, touch.clientY - start.y];
                const quick = event.timeStamp - start.time < 800;
                start = null;
                if (!quick || Math.abs(dx) < 60 || Math.abs(dx) < 2 * Math.abs(dy)) return;
                const chips = [...document.querySelectorAll(".segmented.divisions button")];
                const at = chips.findIndex((chip) => chip.ariaPressed === "true");
                // a stroke to the left brings in the next one, from the right
                chips[at + (dx < 0 ? 1 : -1)]?.click();
            }, { passive: true });
            "#,
        );
    });
}

/// The divisions of the phase shown, a chip each to show it alone, and one to show them all;
/// nothing where the phase has one. A swipe sideways goes to the chip after or before, see
/// [`use_division_swipe`].
#[component]
pub fn DivisionChips(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let divisions = divisions_of(&ctx.session.read(), &ctx.translator.read(), phase);
    if divisions.len() < 2 {
        return rsx! {};
    }
    let shown = ctx.division_shown(divisions.len());
    let tr = ctx.translator.read();
    rsx! {
        div {
            class: "segmented divisions",
            role: "group",
            aria_label: tr.get("divisions-shown"),
            button {
                aria_pressed: shown.is_none(),
                onclick: move |_| go_to_place(ctx, ctx.place_of_division(None)),
                {tr.get("all-divisions")}
            }
            for (index , (division , heading)) in divisions.into_iter().enumerate() {
                button {
                    key: "{index}",
                    aria_pressed: shown == Some(index),
                    aria_label: heading,
                    onclick: move |_| go_to_place(ctx, ctx.place_of_division(Some(index))),
                    {division.letter()}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    #[test]
    fn a_fragment_names_its_place() {
        assert_eq!(Place::in_fragment(""), Some(Place::Overview));
        assert_eq!(Place::in_fragment("entrants"), Some(Place::Entrants));
        assert_eq!(Place::in_fragment("phases"), Some(Place::Phases));
        assert_eq!(Place::in_fragment("ranking"), Some(Place::Ranking));
        assert_eq!(
            Place::in_fragment("2/standings/c"),
            Some(Place::Phase {
                number: NonZeroUsize::new(2),
                view: Some(View::Standings),
                division: Some(2),
            })
        );
        assert_eq!(
            Place::in_fragment("1"),
            Some(Place::Phase {
                number: NonZeroUsize::new(1),
                view: None,
                division: None,
            })
        );
        assert_eq!(
            Place::in_fragment("2/players/b"),
            Some(Place::Phase {
                number: NonZeroUsize::new(2),
                view: Some(View::Players),
                division: Some(1),
            })
        );
        // as older versions named the settings, without a number where there was one phase
        assert_eq!(
            Place::in_fragment("phase"),
            Some(Place::Phase {
                number: None,
                view: Some(View::Settings),
                division: None,
            })
        );
        assert_eq!(Place::in_fragment("matches"), Some(Place::MATCHES));
        assert_eq!(
            Place::in_fragment("matches/2/c"),
            Some(Place::Matches {
                phase: NonZeroUsize::new(2),
                division: Some(2),
            })
        );
        assert_eq!(
            Place::in_fragment("matches/2"),
            Some(Place::Matches {
                phase: NonZeroUsize::new(2),
                division: None,
            })
        );
        assert_eq!(Place::in_fragment("matches/x"), None);
        assert_eq!(Place::in_fragment("matches/2/c/d"), None);
        assert_eq!(Place::in_fragment("matchesx"), None);
        assert_eq!(Place::in_fragment("2/nothing"), None);
        assert_eq!(Place::in_fragment("2/rounds/3"), None);
    }

    #[test]
    fn a_phase_is_written_as_it_is_read() {
        let key = CompetitionKey::new(tournament_engine::uuid::Uuid::nil());
        for (read, written) in [
            ("2", "2"),
            ("2/rounds", "2/rounds"),
            ("2/standings/c", "2/standings/c"),
            // of the phase shown first, not of phase 1
            ("standings/c", "standings/c"),
            ("phase", "settings"),
        ] {
            let place = Place::in_fragment(read).unwrap();
            assert_eq!(place.fragment(key, None), format!("{key}/{written}"));
        }
    }

    #[test]
    fn letters_name_a_division_as_shown() {
        for index in [0, 1, 25, 26, 27, 701, 702] {
            let letters = division_letter(index);
            assert_eq!(division_of_letters(&letters), Some(index), "{letters}");
            assert_eq!(
                division_of_letters(&letters.to_lowercase()),
                Some(index),
                "{letters}"
            );
        }
    }
}
