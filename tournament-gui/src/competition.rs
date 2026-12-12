//! The screen of the competition open: entering it before the start, playing it after.
//!
//! One tab at a time changes a competition, the one holding its lock, see
//! [`tournament_browser::lock`]. It saves after each change and then tells the other tabs on the
//! channel [`SAVED`]. Another tab shows it read-only, catches up whenever told, and takes over
//! once the lock is released, e.g. when the tab changing it is closed.

use std::{cell::RefCell, convert::Infallible, num::NonZeroUsize, rc::Rc};

use dioxus::{core::spawn_forever, prelude::*};
use futures_util::{
    StreamExt as _,
    future::{Either, select},
};
use tournament_app::{
    error::LoadError,
    i18n::{Message, Text, Translator},
    session::Session,
    storage::{CompetitionKey, Storage as _},
    view::{Action, Actions, Chart, DivisionRef, EntrantRow, PhaseState},
};
use tournament_browser::{
    channel::Broadcast,
    indexed_db::IndexedDb,
    lock::{self, Lock},
};
use tournament_engine::{PhaseId, plugin_factory::schema::Level};

use crate::{
    Notices, Page, PlayedOtherwise,
    announcement::Announcement,
    bracket::Bracket,
    capitalized,
    competitions::export_stored,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    cross_table::CrossTable,
    download,
    focus::focus_later,
    go_to,
    i18n::t,
    icons,
    phase::{PendingPhase, PhaseSummary},
    phases::{PhaseLinks, Ranking, StartPhaseButton},
    play::{Rounds, Standings, divisions_of},
    setup::{Entrants, Phases},
    winners_text,
};

/// The channel on which a tab tells the others that it saved, with the key of the competition.
pub const SAVED: &str = "tournamo.saved";

/// The message telling that the competition is changed in another tab.
const READ_ONLY: &str = "read-only";

/// The name of the lock of the competition `key`, held by the tab that changes it.
pub fn lock_name(key: CompetitionKey) -> String {
    format!("tournamo.competition.{key}")
}

/// The state the components of the screen share. Signals are `Copy` handles, so this is too.
#[derive(Clone, Copy)]
pub struct Ctx {
    pub session: Signal<Session>,
    /// The lock that lets this tab change the competition, `None` while another tab holds it. Each
    /// save under way holds it too, so that it is released only once they are written.
    lock: Signal<Option<Rc<Lock>>>,
    storage: Signal<Option<IndexedDb>>,
    pub translator: Signal<Translator>,
    error: Signal<Option<Text>>,
    /// What the last action did, shown until the next one.
    announcement: Signal<Option<Announcement>>,
    /// When this tab last reported a result, in milliseconds since the epoch.
    reported_at: Signal<Option<f64>>,
    /// The phase shown, as the URL names it, or else the one shown first; `None` while there is
    /// none.
    phase: Memo<Option<PhaseId>>,
    /// How many settings of a phase the forms and the setup show: those of the level the
    /// competition opened at, until the operator chooses another.
    pub level: Signal<Level>,
}

impl Ctx {
    /// Shows the settings of `level` in every form of the competition from now on.
    pub fn choose_level(&self, level: Level) {
        let mut chosen = self.level;
        chosen.set(level);
    }

    /// The phase shown, see [`Self::phase`](Ctx#structfield.phase).
    pub fn phase(&self) -> Option<PhaseId> {
        *self.phase.read()
    }

    /// The first division of the phase shown, the only one of most phases: every division of a
    /// phase has the same chart.
    pub fn division(&self) -> Option<DivisionRef> {
        self.phase().map(DivisionRef::first)
    }

    /// Whether this tab changes the competition, rather than showing what another tab does.
    pub fn changes(&self) -> bool {
        self.lock.read().is_some()
    }

    /// What the operator can do now in this tab: nothing while another tab changes the competition.
    pub fn actions(&self) -> Actions {
        if self.changes() {
            self.session.read().actions()
        } else {
            Actions::default()
        }
    }

    /// Runs `action` on the session and saves what it changed; shows why if it is refused. Returns
    /// what it returned if it was done, and `None` as well while another tab changes the
    /// competition. Either way the announcement of the action before is gone.
    pub fn act<T, E: Message>(
        mut self,
        action: impl FnOnce(&mut Session) -> Result<T, E>,
    ) -> Option<T> {
        if self.lock.peek().is_none() {
            return None;
        }
        match self.try_act(action) {
            Ok(done) => Some(done),
            Err(error) => {
                self.announcement.set(None);
                self.error.set(Some(error));
                None
            }
        }
    }

    /// Runs `action` on the session and saves what it changed, as [`Self::act`] does, but returns
    /// why it was refused rather than showing it, e.g. for a dialog to show it. If it was done,
    /// the announcement of the action before is gone, and so is why one before was refused.
    ///
    /// # Errors
    /// Returns what the error of `action` says, and [`READ_ONLY`] while another tab changes the
    /// competition.
    pub fn try_act<T, E: Message>(
        mut self,
        action: impl FnOnce(&mut Session) -> Result<T, E>,
    ) -> Result<T, Text> {
        if self.lock.peek().is_none() {
            return Err(Text::new(READ_ONLY));
        }
        let mut session = self.session;
        let done = action(&mut session.write()).map_err(|error| error.text())?;
        self.announcement.set(None);
        self.error.set(None);
        self.save();
        Ok(done)
    }

    /// Forgets what the action before did, as once the operator moves on to another view, where
    /// it would read as being about what is shown.
    pub fn forget_announcement(mut self) {
        self.announcement.set(None);
    }

    /// Tells the operator what the action just done did, until the next action or view.
    pub fn announce(mut self, announcement: Announcement) {
        if matches!(announcement, Announcement::Reported(_)) {
            self.reported_at.set(Some(js_sys::Date::now()));
        }
        self.announcement.set(Some(announcement));
    }

    /// How long ago this tab last reported a result (announced by [`Ctx::announce`]), in
    /// milliseconds; `None` if it has reported none. Reading it subscribes to nothing.
    pub fn since_report(&self) -> Option<f64> {
        (*self.reported_at.peek()).map(|at| js_sys::Date::now() - at)
    }

    /// Writes the competition if anything changed since the last save, without holding the session
    /// across the write, and tells the other tabs once it is written; nothing while another tab
    /// changes the competition. Right after opening it, that is what an older version left out.
    fn save(mut self) {
        if self.lock.peek().is_none() || !self.session.peek().has_unsaved_changes() {
            return;
        }
        let save = self.session.peek().to_save();
        let storage = self
            .storage
            .peek()
            .clone()
            .expect("a competition is open once the database is");
        let lock = self.lock.peek().clone();
        // started now, so that saves are stored in the order they are made
        let written = storage.write(&save);
        // not ended with the screen, so that leaving it right after a change still saves the change
        spawn_forever(async move {
            match written.await {
                Ok(()) => {
                    // the screen may be gone, and its session with it
                    if let Ok(mut session) = self.session.try_write() {
                        session.mark_saved(&save);
                    }
                    Broadcast::new(SAVED).post(&save.listing().key.to_string());
                }
                Err(error) => self.error.set(Some(
                    Text::new("error-not-saved").with_detail(error.to_string()),
                )),
            }
            drop(lock);
        });
    }
}

/// A competition loaded, and the lock if this tab took it.
type Opened = (Session, Option<Lock>);

/// A competition loaded, handed over to its screen once.
#[derive(Clone)]
struct Loaded(Rc<RefCell<Option<Opened>>>);

impl PartialEq for Loaded {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq)]
enum Opening {
    Loading,
    /// Not opened; whether something is stored, which can still be exported.
    Failed {
        stored: bool,
    },
    Loaded(Loaded),
}

/// Opens the competition `competition`: shows it once loaded, or else why not.
#[component]
pub fn Competition(competition: CompetitionKey) -> Element {
    let mut page = use_context::<Page>();
    let mut opening = use_signal(|| Opening::Loading);
    use_hook(move || page.ask_to_persist());
    use_future(move || async move {
        let storage = page
            .storage
            .peek()
            .clone()
            .expect("a competition is opened once the database is open");
        let lock = lock::try_lock(&lock_name(competition)).await;
        match Session::load(&storage, competition).await {
            Ok(session) => opening.set(Opening::Loaded(Loaded(Rc::new(RefCell::new(Some((
                session, lock,
            ))))))),
            Err(error) => {
                page.error.set(Some(error.text()));
                let stored = !matches!(error, LoadError::NotFound | LoadError::Storage(_));
                opening.set(Opening::Failed { stored });
            }
        }
    });
    let tr = page.translator.read();
    match opening() {
        Opening::Loaded(loaded) => rsx! {
            Screen { competition, loaded }
        },
        opening => rsx! {
            main { tabindex: "-1",
                aria_busy: (opening == Opening::Loading || page.persisted.read().is_none())
                    .then_some("true"),
                Notices {}
                if opening == Opening::Loading {
                    p { {tr.get("opening")} }
                }
                if opening == (Opening::Failed { stored: true }) {
                    p { {tr.get("not-opened-export")} }
                    p {
                        button { onclick: move |_| export_stored(page, competition),
                            {tr.get("export-this-competition")}
                        }
                    }
                }
                p {
                    a { href: "#", {tr.get("all-competitions")} }
                }
            }
        },
    }
}

#[component]
fn Screen(competition: CompetitionKey, loaded: Loaded) -> Element {
    let page = use_context::<Page>();
    let ctx = use_context_provider(|| {
        let (session, lock) = loaded
            .0
            .borrow_mut()
            .take()
            .expect("a competition loaded is shown once");
        let level = Signal::new(session.opening_level());
        let session = Signal::new(session);
        Ctx {
            level,
            session,
            lock: Signal::new(lock.map(Rc::new)),
            storage: page.storage,
            translator: page.translator,
            error: page.error,
            announcement: Signal::new(None),
            reported_at: Signal::new(None),
            phase: Memo::new(move || {
                let number = match *page.screen.read() {
                    crate::Screen::Competition(_, Place::Phase(number, _)) => number,
                    _ => None,
                };
                let session = session.read();
                number
                    .and_then(|number| session.phases().get(number.get() - 1).map(|phase| phase.id))
                    .or_else(|| session.shown_first())
            }),
        }
    });
    use_hook(move || ctx.save());
    use_hook(move || {
        let mut imported = page.imported;
        if *imported.peek() {
            imported.set(false);
            let name = ctx.session.peek().name().to_owned();
            ctx.announce(Announcement::Imported(name));
        }
    });
    // numbers are typed as the language of the page writes them
    use_effect(move || {
        let language = ctx.translator.read().language();
        let mut session = ctx.session;
        if session.peek().language() != language {
            session.write().set_language(language);
        }
    });
    use_future(move || follow(ctx, competition));
    use_future(move || follow_name(ctx, competition));
    let mut shown = page.shown;
    use_effect(move || {
        let session = ctx.session.read();
        let phase = if session.competition().is_started() && session.phases().len() > 1 {
            match *page.screen.read() {
                crate::Screen::Competition(_, Place::Ranking) => Some(ShownPhase::Ranking),
                _ => ctx
                    .phase()
                    .and_then(|phase| session.name_of_phase(phase))
                    .map(ShownPhase::Phase),
            }
        } else {
            None
        };
        let heading = Some((session.name().to_owned(), phase));
        if *shown.peek() != heading {
            shown.set(heading);
        }
    });
    use_drop(move || shown.set(None));
    let changes = ctx.changes();
    let actions = ctx.actions();
    let started = ctx.session.read().competition().is_started();
    // e.g. of a file whose people were cut out by hand
    let unnamed = ctx.session.read().unnamed();
    // whether the operator is asked to confirm undoing the start
    let mut undoing_start = use_signal(|| false);
    let tr = ctx.translator.read();
    // the label of Undo under the pointer as well, where only its icon shows; while there is
    // nothing to undo, why, since the history is gone after a reload, for one
    let undo_title = if changes && !actions.undo {
        tr.get("undo-since-opened")
    } else {
        tr.get("undo")
    };
    let export = move || {
        let session = ctx.session.peek();
        download(page, session.name(), &session.export());
    };
    let played_otherwise = ctx.session.read().played_otherwise().map(|phases| {
        phases
            .iter()
            .map(|phase| tr.phase_name(phase))
            .collect::<Vec<_>>()
            .join(", ")
    });
    rsx! {
        // in the bar the header starts
        nav { class: "bar bar-actions", aria_label: tr.get("competition-actions"),
            // focusable while there is nothing to undo or redo, so that the focus stays on the
            // button that undid or redid the last action
            button {
                class: "quiet",
                aria_disabled: (!actions.undo).then_some("true"),
                onclick: move |_| {
                    if !actions.undo {
                        return;
                    }
                    // leaving play, which is asked about first; the start of a phase is not, since
                    // the page stays on the phase
                    if ctx.session.peek().next_undo() == Some(Action::Start) {
                        undoing_start.set(true);
                    } else {
                        undo(ctx);
                    }
                },
                aria_label: tr.get("undo"),
                title: undo_title,
                icons::Undo {}
                span { class: "bar-label", {tr.get("undo")} }
            }
            button {
                class: "quiet",
                aria_disabled: (!actions.redo).then_some("true"),
                onclick: move |_| {
                    if !actions.redo {
                        return;
                    }
                    if let Some(action) = ctx.act(Session::redo) {
                        ctx.announce(Announcement::Redone(action));
                    }
                },
                title: tr.get("redo"),
                icons::Redo {}
                span { class: "bar-label", {tr.get("redo")} }
            }
            button {
                class: "quiet",
                title: tr.get("export"),
                onclick: move |_| export(),
                icons::Export {}
                span { class: "bar-label", {tr.get("export")} }
            }
        }
        // busy until the browser says whether it keeps what is stored, which the warning above
        // everything else may say
        // once started, as wide as the screen, so that an organizer sees as much of it as fits
        main {
            class: if started { "full" },
            tabindex: "-1",
            aria_busy: page.persisted.read().is_none().then_some("true"),
            Notices { export: move |()| export() }
            if let Some(phases) = played_otherwise {
                PlayedOtherwise {
                    phases,
                    export: move |()| export(),
                    can_forget: changes,
                    forget: move |()| {
                        ctx.act(|session| {
                            session.forget_played();
                            Ok::<_, Infallible>(())
                        });
                        // the button is gone with the notice
                        focus_later(&["main"]);
                    },
                }
            }
            if !changes {
                p { class: "notice", role: "status", {tr.get(READ_ONLY)} }
            }
            if unnamed > 0 {
                p { class: "notice", role: "status", {t!(tr, "entrants-unnamed", count = unnamed)} }
            }
            // always on the page, so that a screen reader notices when its text changes, and
            // hidden, so that it takes no room; the eye gets it from the toast, which the screen
            // reader does not hear a second time
            p { class: "announcement visually-hidden", role: "status",
                if let Some(announcement) = ctx.announcement.read().as_ref() {
                    {announcement.text(&tr)}
                }
            }
            // made anew for each announcement, so that it shows again
            for text in ctx.announcement.read().iter().map(|announcement| announcement.text(&tr)) {
                div { key: "{text}", class: "toast", aria_hidden: "true", "{text}" }
            }
            if started {
                Started { competition }
            } else {
                div { class: "columns setup",
                    Entrants {}
                    Phases {}
                }
            }
        }
        Dialog {
            open: Some(undoing_start()),
            on_open_change: move |open: bool| undoing_start.set(open),
            DialogTitle { {tr.get("undo-start-title")} }
            DialogDescription { {tr.get("undo-start-description")} }
            div { class: "dialog-buttons",
                button {
                    class: "primary",
                    onclick: move |_| {
                        undoing_start.set(false);
                        undo(ctx);
                    },
                    {tr.get("undo-start")}
                }
                button { onclick: move |_| undoing_start.set(false), {tr.get("cancel")} }
            }
        }
    }
}

/// Undoes the latest action of the session, and says what it undid.
fn undo(ctx: Ctx) {
    if let Some(action) = ctx.act(Session::undo) {
        ctx.announce(Announcement::Undone(action));
    }
}

/// What of the competition the URL names after its key, see [`Screen`](crate::Screen).
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    /// A phase, by its number from 1, or else the one shown first, and the view of it.
    Phase(Option<NonZeroUsize>, View),
    /// The ranking of the competition.
    Ranking,
}

impl Place {
    /// The place `fragment`, what the URL holds after the key and a `/`, names: `ranking`, or the
    /// number of a phase and its view, either left out, e.g. `2/standings`, `2` or `standings`.
    pub fn in_fragment(fragment: &str) -> Option<Self> {
        if fragment == RANKING {
            return Some(Self::Ranking);
        }
        let (number, view) = match fragment.split_once('/') {
            Some((number, view)) => (Some(number.parse().ok()?), view),
            None => match fragment.parse() {
                Ok(number) => (Some(number), ""),
                Err(_) => (None, fragment),
            },
        };
        let view = if view.is_empty() {
            View::Matches
        } else {
            View::in_fragment(view)?
        };
        Some(Self::Phase(number, view))
    }
}

/// What the URL names the ranking of the competition by.
const RANKING: &str = "ranking";

/// The fragment of the URL showing `view` of the phase `number`, from 1, of the competition `key`,
/// which has `phases` phases: the number is left out where it has one.
pub fn phase_fragment(
    key: CompetitionKey,
    number: usize,
    phases: usize,
    view: Option<&str>,
) -> String {
    let mut fragment = key.to_string();
    if phases > 1 {
        fragment.push_str(&format!("/{number}"));
    }
    if let Some(view) = view {
        fragment.push_str(&format!("/{view}"));
    }
    fragment
}

/// The fragment of the URL showing the ranking of the competition `key`.
pub fn ranking_fragment(key: CompetitionKey) -> String {
    format!("{key}/{RANKING}")
}

/// What the bar says is shown after the name of the competition, see [`Page`].
#[derive(Clone, PartialEq)]
pub enum ShownPhase {
    Phase(tournament_app::view::PhaseName),
    Ranking,
}

/// The screen after the start: the links to the phases where there are several, then the phase
/// shown, or the ranking.
#[component]
fn Started(competition: CompetitionKey) -> Element {
    let ctx = use_context::<Ctx>();
    let page = use_context::<Page>();
    let ranking = matches!(
        *page.screen.read(),
        crate::Screen::Competition(_, Place::Ranking)
    );
    let phase = ctx.phase();
    let state = phase.and_then(|phase| {
        let phases = ctx.session.read().phases();
        phases
            .into_iter()
            .find(|overview| overview.id == phase)
            .map(|overview| overview.state)
    });
    let winners = ctx.session.read().competition_winners();
    rsx! {
        // above the phases: the winners are the competition's, not those of the phase shown
        if let Some(winners) = winners {
            Finished { winners }
        }
        PhaseLinks { competition, ranking }
        if ranking {
            Ranking {}
        } else if let Some(phase) = phase {
            if matches!(state, Some(PhaseState::NotStarted { .. })) {
                PendingPhase { key: "{phase:?}", phase }
            } else {
                // made anew for another phase, so that what it shows starts out anew
                Play { key: "{phase:?}" }
            }
        }
    }
}

/// What the screen of a phase after its start shows: the matches or the standings, both side by
/// side where there is room for two columns, the chart of the phase, or how the phase is played.
/// The URL names it, see [`Screen`](crate::Screen).
#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Matches,
    Standings,
    Chart,
    Phase,
}

impl View {
    /// The view `fragment` names, see [`Self::fragment_of`].
    pub fn in_fragment(fragment: &str) -> Option<Self> {
        match fragment {
            "standings" => Some(Self::Standings),
            "bracket" | "cross-table" => Some(Self::Chart),
            "phase" => Some(Self::Phase),
            _ => None,
        }
    }

    /// What the URL names it by after the competition's key, `None` for the matches, which the
    /// key alone shows. The chart is named by what it is, which `chart` says.
    fn fragment_of(self, chart: Option<Chart>) -> Option<&'static str> {
        match self {
            Self::Matches => None,
            Self::Standings => Some("standings"),
            Self::Chart => Some(match chart {
                Some(Chart::CrossTable) => "cross-table",
                _ => "bracket",
            }),
            Self::Phase => Some("phase"),
        }
    }
}

/// The screen after the start: the matches and next to them the standings, or in their place the
/// chart of the phase (its bracket or its cross table) or how the phase is played, on the full
/// width. Buttons on top choose what is shown: the matches, the standings, the chart or the phase
/// where there is room for one column only, else the two columns, the chart or the phase.
/// Everything stays on the page, hidden while not shown.
#[component]
fn Play() -> Element {
    let ctx = use_context::<Ctx>();
    let page = use_context::<Page>();
    // as the URL names it, so that a reload and going back and forth keep it
    let (key, shown) = match *page.screen.read() {
        crate::Screen::Competition(key, Place::Phase(_, view)) => (key, view),
        _ => return rsx! {},
    };
    let Some(division) = ctx.division() else {
        return rsx! {};
    };
    let (number, phases) = {
        let phases = ctx.session.read().phases();
        let number = phases
            .iter()
            .position(|phase| phase.id == division.phase)
            .map_or(1, |index| index + 1);
        (number, phases.len())
    };
    let chart = ctx.session.read().chart(division);
    let divisions = divisions_of(&ctx.session.read(), &ctx.translator.read(), division.phase);
    // a phase without a chart shows the matches, e.g. after the phase changed to one without
    let current = match shown {
        View::Chart if chart.is_none() => View::Matches,
        view => view,
    };
    let show = move |view: View| {
        ctx.forget_announcement();
        go_to(&phase_fragment(
            key,
            number,
            phases,
            view.fragment_of(chart),
        ))
    };
    let tr = ctx.translator.read();
    let column = |column| {
        if current == column {
            "column"
        } else {
            "column hidden-narrow"
        }
    };
    let columns_shown = matches!(current, View::Matches | View::Standings);
    rsx! {
        div {
            class: "segmented view-switch",
            role: "group",
            aria_label: tr.get("view"),
            button {
                class: "narrow-only",
                aria_pressed: current == View::Matches,
                onclick: move |_| show(View::Matches),
                {tr.get("matches")}
            }
            button {
                class: "narrow-only",
                aria_pressed: current == View::Standings,
                onclick: move |_| show(View::Standings),
                {tr.get("standings")}
            }
            button {
                class: "wide-only",
                aria_pressed: columns_shown,
                onclick: move |_| show(View::Matches),
                {tr.get("matches-and-standings")}
            }
            if let Some(chart) = chart {
                button {
                    aria_pressed: current == View::Chart,
                    onclick: move |_| show(View::Chart),
                    match chart {
                        Chart::Bracket => tr.get("bracket"),
                        Chart::CrossTable => tr.get("cross-table"),
                    }
                }
            }
            button {
                aria_pressed: current == View::Phase,
                onclick: move |_| show(View::Phase),
                {tr.get("phase-heading")}
            }
        }
        div { class: "columns play",
            div { class: column(View::Matches), hidden: !columns_shown, Rounds {} }
            div { class: column(View::Standings), hidden: !columns_shown, Standings {} }
            if let Some(chart) = chart {
                div { class: "column wide", hidden: current != View::Chart,
                    for (division , heading) in divisions {
                        match chart {
                            Chart::Bracket => rsx! {
                                Bracket { key: "{division.division}", division, heading }
                            },
                            Chart::CrossTable => rsx! {
                                CrossTable { key: "{division.division}", division, heading }
                            },
                        }
                    }
                }
            }
            div { class: "column wide", hidden: current != View::Phase,
                section { class: "card", aria_labelledby: "phase",
                    h2 { id: "phase", {tr.get("phase-heading")} }
                    PhaseSummary { phase: division.phase }
                }
            }
        }
    }
}

/// What the screen of a finished phase says: that the phase is finished and the phases that can
/// start now; nothing once the competition is finished, whose winners [`Finished`] shows.
#[component]
pub fn PhaseFinished() -> Element {
    let ctx = use_context::<Ctx>();
    let Some(phase) = ctx.phase() else {
        return rsx! {};
    };
    let session = ctx.session.read();
    // the winners are shown above the phases, see `Started`
    if session.competition_winners().is_some() {
        return rsx! {};
    }
    let phases = session.phases();
    let Some(PhaseState::Finished { can_start }) = phases
        .iter()
        .find(|overview| overview.id == phase)
        .map(|overview| overview.state.clone())
    else {
        return rsx! {};
    };
    let name = session.name_of_phase(phase);
    drop(session);
    let tr = ctx.translator.read();
    rsx! {
        section { class: "card winners-banner phase-finished", aria_labelledby: "finished",
            icons::Check {}
            div {
                h2 { id: "finished", tabindex: "-1",
                    if let Some(name) = &name {
                        {t!(tr, "phase-finished", phase = tr.phase_name(name))}
                    }
                }
                if ctx.changes() {
                    div { class: "start-buttons",
                        for next in can_start {
                            StartPhaseButton { key: "{next:?}", phase: next, primary: true }
                        }
                    }
                }
            }
        }
    }
}

/// The banner of a finished competition: who won, or who is tied for first.
#[component]
pub fn Finished(winners: Vec<Vec<EntrantRow>>) -> Element {
    let ctx = use_context::<Ctx>();
    let tr = ctx.translator.read();
    let names: Vec<Vec<Option<String>>> = winners
        .into_iter()
        .map(|team| team.into_iter().map(|entrant| entrant.name).collect())
        .collect();
    rsx! {
        section { class: "card winners-banner", aria_labelledby: "finished",
            icons::Trophy {}
            div {
                h2 { id: "finished", {tr.get("finished")} }
                p { {capitalized(&winners_text(&tr, &names))} }
            }
        }
    }
}

/// While another tab changes the competition `key`, catches up whenever that tab saved it, and
/// takes over once the lock is released.
async fn follow(mut ctx: Ctx, key: CompetitionKey) {
    if ctx.lock.peek().is_some() {
        return;
    }
    let channel = Broadcast::new(SAVED);
    let mut saved = channel.messages();
    let name = lock_name(key);
    let mut taken = Box::pin(lock::lock(&name));
    let lock = loop {
        match select(saved.next(), taken).await {
            Either::Left((message, waiting)) => {
                taken = waiting;
                if message.as_deref() == Some(&*key.to_string()) {
                    catch_up(ctx, key).await;
                }
            }
            Either::Right((lock, _)) => break lock,
        }
    };
    // what the other tab saved last
    catch_up(ctx, key).await;
    ctx.lock.set(Some(Rc::new(lock)));
    // e.g. what the other tab, of an older version, left out
    ctx.save();
}

/// Takes the name the competition `key` was given in another tab (or in the list of this one).
async fn follow_name(mut ctx: Ctx, key: CompetitionKey) {
    let channel = Broadcast::new(SAVED);
    let mut saved = channel.messages();
    let key_text = key.to_string();
    while let Some(message) = saved.next().await {
        if message != key_text {
            continue;
        }
        let storage = ctx
            .storage
            .peek()
            .clone()
            .expect("a competition is open once the database is");
        // the listing only, not the record, which may be large
        let Ok(listings) = storage.list().await else {
            continue;
        };
        if let Some(listing) = listings.into_iter().find(|listing| listing.key == key)
            && listing.name != ctx.session.peek().name()
        {
            ctx.session.write().renamed(listing.name);
        }
    }
}

/// Appends what was stored of the competition `key` since the session loaded or caught up last,
/// without holding the session across the read.
async fn catch_up(mut ctx: Ctx, key: CompetitionKey) {
    let storage = ctx
        .storage
        .peek()
        .clone()
        .expect("a competition is open once the database is");
    let caught_up = match storage.read(key).await {
        Ok(Some(stored)) => ctx.session.write().catch_up_with(&stored),
        Ok(None) => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Storage(error)),
    };
    if let Err(error) = caught_up {
        ctx.error.set(Some(error.text()));
    }
}
