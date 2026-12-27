//! The screen of the competition open, at the place of it the URL names (see [`places`]): what
//! is set up before the start, what is played after it.
//!
//! One tab at a time changes a competition, the one holding its lock, see
//! [`tournament_browser::lock`]. It saves after each change and then tells the other tabs on the
//! channel [`SAVED`]. Another tab shows it read-only, catches up whenever told, and takes over
//! once the lock is released, e.g. when the tab changing it is closed, unless it cannot catch up
//! then: it would save its older state over what the other tab saved.

use std::{cell::RefCell, collections::HashMap, convert::Infallible, num::NonZeroUsize, rc::Rc};

use dioxus::{core::spawn_forever, prelude::*};
use futures_util::{
    StreamExt as _,
    future::{Either, select},
};
use tournament_app::{
    error::LoadError,
    i18n::{Message, Text, Translator, capitalized},
    session::Session,
    storage::{CompetitionKey, Storage as _},
    view::{Action, Actions, Chart, DivisionRef, EntrantRow, PhaseState, Reported},
};
use tournament_browser::{
    channel::Broadcast,
    indexed_db::IndexedDb,
    lock::{self, Lock},
};
use tournament_engine::{PhaseId, plugin_factory::schema::Level};

#[cfg(doc)]
use crate::places;
use crate::{
    Notices, OpenedAs, Page, PlayedOtherwise, Shown,
    announcement::Announcement,
    bracket::Bracket,
    competitions::export_stored,
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    cross_table::CrossTable,
    download,
    floor::Floor,
    focus::{focus_later, focus_later_if_lost},
    go_to,
    i18n::t,
    icons,
    overview::Overview,
    page_links::PageMenu,
    phase::{PendingPhase, PhaseSummary, SetUp},
    phases::{Ranking, StartPhaseButton},
    places::{DivisionChips, PhaseList, PhaseTabs, Place, Sidebar, TabBar, View},
    play::{Rounds, Standings, divisions_of},
    players::Players,
    setup::{EntrantList, Entrants, Phases},
    winners_text,
};

/// The channel on which a tab tells the others that it saved or deleted a competition, by its key.
pub const SAVED: &str = "tournamo.saved";

/// Tells the other tabs, and what listens in this one, that what is stored of the competition `key`
/// changed.
pub fn tell_saved(key: CompetitionKey) {
    Broadcast::new(SAVED).post(&key.to_string());
}

/// The message telling that the competition is changed in another tab.
const READ_ONLY: &str = "read-only";

/// The message telling that this tab could not catch up with the competition, so that only a
/// reload lets it change it.
const OUT_OF_DATE: &str = "out-of-date";

/// The name of the lock of the competition `key`, held by the tab that changes it.
pub fn lock_name(key: CompetitionKey) -> String {
    format!("tournamo.competition.{key}")
}

/// How long after this tab reported a result the buttons reporting a result take no click of a
/// pointer, and the one reopening it no click at all, in milliseconds: longer than the clicks of a
/// double click or the taps of a double tap are apart, the second of which would land on what
/// moved under the pointer.
const REPORT_DELAY_MS: f64 = 600.0;

/// Whether this tab reported a result less than [`REPORT_DELAY_MS`] ago, as
/// [`Ctx::just_reported`] says, the component rendering anew with every report and once the delay
/// is over. A button reporting a result has the class `just-reported` while it is, which the e2e
/// tests wait out.
pub fn use_just_reported() -> bool {
    (use_context::<Ctx>().reported_at)().is_some()
}

/// Waits `ms` milliseconds.
async fn sleep(ms: f64) {
    _ = document::eval(&format!(
        "await new Promise((done) => setTimeout(done, {}));",
        ms.ceil()
    ))
    .await;
}

/// The state the components of the screen share. Signals are `Copy` handles, so this is too.
#[derive(Clone, Copy)]
pub struct Ctx {
    pub session: Signal<Session>,
    /// The lock that lets this tab change the competition, `None` while another tab holds it and
    /// once this one is [out of date](Self::out_of_date). Each save under way holds it too, so that
    /// it is released only once they are written.
    lock: Signal<Option<Rc<Lock>>>,
    /// Whether this tab could not catch up when it was to take over, and so no longer follows.
    out_of_date: Signal<bool>,
    storage: Signal<Option<IndexedDb>>,
    pub translator: Signal<Translator>,
    error: Signal<Option<Text>>,
    /// What the last action did, shown until the next one.
    announcement: Signal<Option<Announcement>>,
    /// When this tab last reported a result, in milliseconds since the epoch; `None` again once
    /// [`REPORT_DELAY_MS`] are over.
    pub reported_at: Signal<Option<f64>>,
    /// The competition's key, which the URLs of its places start with.
    key: CompetitionKey,
    /// The place shown, as the URL names it; a phase always by its number, that of the phase shown
    /// first as the URL was followed where it names none.
    place: Memo<Place>,
    /// The phase shown; `None` while another place is shown, or the competition does not have it.
    phase: Memo<Option<PhaseId>>,
    /// The view of each phase seen last in this tab, and the division shown alone there, if any,
    /// which a link to the phase shows again.
    seen: Signal<HashMap<PhaseId, (View, Option<usize>)>>,
    /// How many settings of a phase the forms and the setup show: those of the level the
    /// competition opened at, until the operator chooses another.
    pub level: Signal<Level>,
    /// The form of the phases before the start, while it is open.
    pub set_up: SetUp,
}

/// Whether `click` is the second one of a double click, which was meant for what was there before
/// the first, not for a button of a question that came up under the pointer.
pub fn is_repeated(click: &MouseEvent) -> bool {
    click
        .data()
        .downcast::<web_sys::MouseEvent>()
        .is_some_and(|click| click.detail() > 1)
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

    /// The place shown, see [`Self::place`](Ctx#structfield.place).
    pub fn place(&self) -> Place {
        *self.place.read()
    }

    /// The fragment of the URL showing `place` of the competition.
    pub fn fragment(&self, place: Place) -> String {
        let chart = match place {
            Place::Phase { number, .. } => {
                let session = self.session.read();
                phase_numbered(&session, number)
                    .and_then(|phase| session.chart(DivisionRef::first(phase)))
            }
            _ => None,
        };
        place.fragment(self.key, chart)
    }

    /// The fragment of the URL of a link to the phase at `index` from 0: the view of it seen last,
    /// and the division shown alone there.
    pub fn phase_link(&self, index: usize) -> String {
        let phase = self
            .session
            .read()
            .phases()
            .get(index)
            .map(|phase| phase.id);
        let (view, division) = phase
            .and_then(|phase| self.seen.peek().get(&phase).copied())
            .unwrap_or((View::Standings, None));
        self.fragment(Place::Phase {
            number: NonZeroUsize::new(index + 1),
            view: Some(view),
            division,
        })
    }

    /// The view of the phase `phase` a link to it shows: the one seen last in this tab, else its
    /// standings.
    pub fn view_of(&self, phase: PhaseId) -> View {
        self.seen
            .peek()
            .get(&phase)
            .map_or(View::Standings, |(view, _)| *view)
    }

    /// The view of the phase shown: as the URL names it, else as [`Self::view_of`] says; the
    /// standings for a chart the phase does not have, e.g. after it changed to a format without.
    pub fn view(&self) -> Option<View> {
        let Place::Phase { view, .. } = self.place() else {
            return None;
        };
        let phase = self.phase()?;
        let view = view.unwrap_or_else(|| self.view_of(phase));
        let chart = self.session.read().chart(DivisionRef::first(phase));
        Some(match view {
            View::Chart if chart.is_none() => View::Standings,
            view => view,
        })
    }

    /// What the view shown of the phase shown is called, `None` before the phase is started, which
    /// has no views yet.
    fn view_label(&self) -> Option<String> {
        let view = self.view()?;
        let phase = self.phase()?;
        let session = self.session.read();
        session
            .competition()
            .phase(&phase)
            .is_some_and(|phase| phase.is_started())
            .then(|| {
                let chart = session.chart(DivisionRef::first(phase));
                view.label(&self.translator.read(), chart)
            })
    }

    /// The place of the phase shown in its view `view`, the same division shown alone.
    pub fn place_of_view(&self, view: View) -> Place {
        match self.place() {
            Place::Phase {
                number, division, ..
            } => Place::Phase {
                number,
                view: Some(view),
                division,
            },
            place => place,
        }
    }

    /// The place of the phase shown in the same view, only its division `division` shown, or all
    /// of them for `None`.
    pub fn place_of_division(&self, division: Option<usize>) -> Place {
        match (self.place(), self.view()) {
            (Place::Phase { number, .. }, Some(view)) => Place::Phase {
                number,
                view: Some(view),
                division,
            },
            (place, _) => place,
        }
    }

    /// The division of the phase shown that is shown alone, as the URL names it, if the phase,
    /// which has `divisions`, has it; `None` while all of them are shown.
    pub fn division_shown(&self, divisions: usize) -> Option<usize> {
        match self.place() {
            Place::Phase {
                division: Some(division),
                ..
            } if division < divisions && divisions > 1 => Some(division),
            _ => None,
        }
    }

    /// Whether this tab changes the competition, rather than showing what another tab does.
    pub fn changes(&self) -> bool {
        self.lock.read().is_some()
    }

    /// The message telling why this tab does not [change](Self::changes) the competition.
    fn why_read_only(&self) -> &'static str {
        if *self.out_of_date.read() {
            OUT_OF_DATE
        } else {
            READ_ONLY
        }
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
    /// Returns what the error of `action` says, and [`Self::why_read_only`] while this tab does not
    /// change the competition.
    pub fn try_act<T, E: Message>(
        mut self,
        action: impl FnOnce(&mut Session) -> Result<T, E>,
    ) -> Result<T, Text> {
        if self.lock.peek().is_none() {
            return Err(Text::new(self.why_read_only()));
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
        // the next match moves under the pointer after either
        if matches!(
            announcement,
            Announcement::Reported(..) | Announcement::StartedMatch(..)
        ) {
            self.wait_after_report();
        }
        self.announcement.set(Some(announcement));
    }

    /// Notes that this tab reported a result now, until [`REPORT_DELAY_MS`] are over.
    fn wait_after_report(mut self) {
        let at = Some(js_sys::Date::now());
        self.reported_at.set(at);
        // not ended with the button clicked, which goes with the report
        spawn_forever(async move {
            sleep(REPORT_DELAY_MS).await;
            // a later report waits for itself; the screen may be gone, and its signals with it
            if self.reported_at.try_peek().is_ok_and(|now| *now == at) {
                self.reported_at.set(None);
            }
        });
    }

    /// Announces what reporting a result did, see [`Announcement::Reported`].
    pub fn announce_reported(self, reported: Reported) {
        let (division, phase) = {
            let session = self.session.peek();
            let tr = self.translator.peek();
            let division = divisions_of(&session, &tr, reported.row.phase)
                .into_iter()
                .nth(reported.row.division)
                .and_then(|(_, heading)| heading);
            (division, session.name_of_phase(reported.row.phase))
        };
        self.announce(Announcement::Reported(reported, division, phase));
    }

    /// How long ago this tab last reported a result (announced by [`Ctx::announce`]), in
    /// milliseconds; `None` once [`REPORT_DELAY_MS`] are over. Reading it subscribes to nothing.
    pub fn since_report(&self) -> Option<f64> {
        (*self.reported_at.peek()).map(|at| js_sys::Date::now() - at)
    }

    /// Whether this tab reported a result less than [`REPORT_DELAY_MS`] ago. Reading it subscribes
    /// to nothing.
    pub fn just_reported(&self) -> bool {
        self.reported_at.peek().is_some()
    }

    /// Whether a button reporting a result ignores `click`: one of a pointer while this tab
    /// [just reported](Self::just_reported) a result, which would be the second click of a double
    /// click on the match that moved under the pointer. A button pressed by the keyboard, which
    /// the focus moved to, takes it.
    pub fn ignores(&self, click: &MouseEvent) -> bool {
        // a click by the keyboard counts no clicks
        let by_pointer = click
            .data()
            .downcast::<web_sys::MouseEvent>()
            .is_none_or(|click| click.detail() > 0);
        by_pointer && self.just_reported()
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
                    tell_saved(save.listing().key);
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
    // taken whether or not it loads, so that it is not said of another competition opened later
    let opened = use_hook(move || page.opened.take());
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
                if opened.is_some() {
                    focus_later_if_lost(&["main"]);
                }
            }
        }
    });
    let tr = page.translator.read();
    match opening() {
        Opening::Loaded(loaded) => rsx! {
            Screen { competition, loaded, opened }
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

/// `place` with the number of the phase of `session` shown first where it is a phase without one,
/// or the list of the phases while there is none.
fn numbered(place: Place, session: &Session) -> Place {
    let Place::Phase {
        number: None,
        view,
        division,
    } = place
    else {
        return place;
    };
    let first = session.shown_first();
    session
        .phases()
        .iter()
        .position(|phase| Some(phase.id) == first)
        .map_or(Place::Phases, |index| Place::Phase {
            number: NonZeroUsize::new(index + 1),
            view,
            division,
        })
}

/// The phase of `session` numbered `number` from 1.
fn phase_numbered(session: &Session, number: Option<NonZeroUsize>) -> Option<PhaseId> {
    let index = number?.get() - 1;
    session.phases().get(index).map(|phase| phase.id)
}

#[component]
fn Screen(competition: CompetitionKey, loaded: Loaded, opened: Option<OpenedAs>) -> Element {
    let page = use_context::<Page>();
    let ctx = use_context_provider(|| {
        let (session, lock) = loaded
            .0
            .borrow_mut()
            .take()
            .expect("a competition loaded is shown once");
        let level = Signal::new(session.opening_level());
        let session = Signal::new(session);
        let place = Memo::new(move || match *page.screen.read() {
            // the session is only peeked at, so that the page stays on the phase once shown
            crate::Screen::Competition(_, place) => numbered(place, &session.peek()),
            _ => Place::Overview,
        });
        Ctx {
            level,
            session,
            lock: Signal::new(lock.map(Rc::new)),
            out_of_date: Signal::new(false),
            storage: page.storage,
            translator: page.translator,
            error: page.error,
            announcement: Signal::new(None),
            reported_at: Signal::new(None),
            key: competition,
            place,
            phase: Memo::new(move || {
                let Place::Phase { number, .. } = place() else {
                    return None;
                };
                phase_numbered(&session.read(), number)
            }),
            seen: Signal::new(HashMap::new()),
            set_up: SetUp::new(),
        }
    });
    use_hook(move || ctx.save());
    // opened from another screen, whose focus is gone with it
    use_hook(move || {
        let Some(how) = opened else {
            return;
        };
        let name = || ctx.session.peek().name().to_owned();
        match how {
            OpenedAs::Created => ctx.announce(Announcement::Created(name())),
            OpenedAs::Imported => ctx.announce(Announcement::Imported(name())),
            OpenedAs::Entered => {}
        }
        focus_later_if_lost(&["main"]);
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
    // the view of a phase seen last, which a link to it shows again
    use_effect(move || {
        let (Place::Phase { division, .. }, Some(phase), Some(view)) =
            (ctx.place(), ctx.phase(), ctx.view())
        else {
            return;
        };
        let mut seen = ctx.seen;
        if seen.peek().get(&phase) != Some(&(view, division)) {
            seen.write().insert(phase, (view, division));
        }
    });
    let mut shown = page.shown;
    use_effect(move || {
        let session = ctx.session.read();
        let tr = ctx.translator.read();
        let place = ctx.place();
        let (title, up) = match place {
            Place::Overview => (tr.get("overview"), None),
            Place::Matches { .. } => (tr.get("matches"), None),
            Place::Entrants => (tr.get("entrants"), None),
            Place::Phases | Place::Phase { .. } if !session.competition().is_started() => {
                (tr.get("how-it-is-played"), None)
            }
            Place::Phases => (tr.get("phases"), None),
            Place::Ranking => (tr.get("ranking"), Some(ctx.fragment(Place::Phases))),
            Place::Phase { .. } => (
                ctx.phase()
                    .and_then(|phase| session.name_of_phase(phase))
                    .map_or_else(|| tr.get("phases"), |name| tr.phase_name(&name)),
                Some(ctx.fragment(Place::Phases)),
            ),
        };
        let heading = Some(Shown {
            competition: session.name().to_owned(),
            title,
            view: ctx.view_label(),
            up,
        });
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
    // nothing to undo, why, since the history is gone after a reload, for one; both wait while the
    // form of the phases holds changes, which an undo could take the phases from under
    let unsaved = ctx.set_up.unsaved();
    let undo_title = if unsaved {
        tr.get("undo-unsaved")
    } else if changes && !actions.undo {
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
    let place = ctx.place();
    rsx! {
        // in the bar the header starts
        div { class: "bar bar-actions", role: "group", aria_label: tr.get("competition-actions"),
            // focusable while there is nothing to undo or redo, so that the focus stays on the
            // button that undid or redid the last action
            button {
                class: "quiet",
                aria_disabled: (!actions.undo || unsaved).then_some("true"),
                onclick: move |_| {
                    if !actions.undo || unsaved {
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
                aria_disabled: (!actions.redo || unsaved).then_some("true"),
                onclick: move |_| {
                    if !actions.redo || unsaved {
                        return;
                    }
                    if let Some(action) = ctx.act(Session::redo) {
                        ctx.set_up.close();
                        ctx.announce(Announcement::Redone(action));
                    }
                },
                title: if unsaved { tr.get("undo-unsaved") } else { tr.get("redo") },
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
            // where the sidebar does not show the page's links
            PageMenu {}
        }
        Sidebar {}
        // busy until the browser says whether it keeps what is stored, which the warning above
        // everything else may say
        main {
            class: "competition",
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
                p { class: "notice", role: "status", {tr.get(ctx.why_read_only())} }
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
                div {
                    key: "{text}",
                    class: "toast",
                    aria_hidden: "true",
                    // the second click of a double click is not meant for it
                    onclick: move |click| {
                        if !ctx.ignores(&click) {
                            ctx.forget_announcement();
                        }
                    },
                    "{text}"
                }
            }
            match place {
                Place::Overview => rsx! {
                    Overview {}
                },
                Place::Matches { phase, division } if started => rsx! {
                    Floor { phase, division }
                },
                // nothing to play before the start, which the overview leads to
                Place::Matches { .. } => rsx! {
                    Overview {}
                },
                Place::Entrants if started => rsx! {
                    EntrantList {}
                },
                Place::Entrants => rsx! {
                    div { class: "narrow-page", Entrants {} }
                },
                // before the start how the competition is played, set up, all phases together
                Place::Phases | Place::Phase { .. } if !started => rsx! {
                    div { class: "narrow-page", Phases {} }
                },
                Place::Phases => rsx! {
                    div { class: "narrow-page", PhaseList { adding: true } }
                },
                Place::Ranking if started => rsx! {
                    if let Some(winners) = ctx.session.read().competition_winners() {
                        Finished { winners }
                    }
                    Ranking {}
                },
                Place::Ranking => rsx! {
                    div { class: "narrow-page", PhaseList { adding: false } }
                },
                Place::Phase { .. } => rsx! {
                    if let Some(phase) = ctx.phase() {
                        // made anew for another phase, so that what it shows starts out anew
                        PhasePage { key: "{phase:?}", phase }
                    } else {
                        div { class: "narrow-page", PhaseList { adding: true } }
                    }
                },
            }
        }
        TabBar {}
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
                        // what is set up shows in the overview
                        if !ctx.session.peek().competition().is_started() {
                            go_to(&ctx.fragment(Place::Overview));
                        }
                    },
                    {tr.get("undo-start")}
                }
                button { onclick: move |_| undoing_start.set(false), {tr.get("cancel")} }
            }
        }
    }
}

/// Undoes the latest action of the session, and says what it undid. The form of the phases closes,
/// without changes as it is then, so that the phases show as they are now.
fn undo(ctx: Ctx) {
    if let Some(action) = ctx.act(Session::undo) {
        ctx.set_up.close();
        ctx.announce(Announcement::Undone(action));
    }
}

/// The page of the phase `phase`: before its start how it is played and, once the competition
/// is started, the button starting it; after its start its views as tabs, the one the URL names
/// shown, and the chips choosing the division shown alone where it has several.
#[component]
fn PhasePage(phase: PhaseId) -> Element {
    let ctx = use_context::<Ctx>();
    let started = ctx
        .session
        .read()
        .competition()
        .phase(&phase)
        .is_some_and(|phase| phase.is_started());
    if !started {
        return rsx! {
            PendingPhase { phase }
        };
    }
    let Some(view) = ctx.view() else {
        return rsx! {};
    };
    let divisions = divisions_of(&ctx.session.read(), &ctx.translator.read(), phase);
    let chart = ctx.session.read().chart(DivisionRef::first(phase));
    let only = ctx.division_shown(divisions.len());
    let shown: Vec<_> = divisions
        .into_iter()
        .enumerate()
        .filter(|(index, _)| only.is_none_or(|only| only == *index))
        .map(|(_, division)| division)
        .collect();
    let tr = ctx.translator.read();
    rsx! {
        PhaseTabs { phase, shown: view }
        // whichever view is shown, so that the next phase is started from where the last result
        // was reported
        PhaseFinished {}
        if view != View::Settings {
            DivisionChips { phase }
        }
        // a swipe sideways across them shows the division after or before
        div { class: "phase-views",
            // every view on the page, hidden while not shown, so that what it shows stays as it was
            // left, e.g. the round chosen, while another view is looked at
            div { hidden: view != View::Standings,
                Standings { only }
            }
            if let Some(chart) = chart {
                div { hidden: view != View::Chart,
                    for (division , heading) in shown {
                        match chart {
                            Chart::CrossTable => rsx! {
                                CrossTable { key: "{division.division}", division, heading }
                            },
                            Chart::Bracket => rsx! {
                                Bracket { key: "{division.division}", division, heading }
                            },
                        }
                    }
                }
            }
            div { hidden: view != View::Rounds,
                Rounds { only, shown: view == View::Rounds }
            }
            // made anew as shown, since it keeps nothing a look elsewhere should leave as it was
            if view == View::Players {
                Players { only }
            }
        }
        div { class: "narrow-page", hidden: view != View::Settings,
            section { class: "card", aria_labelledby: "phase",
                h2 { id: "phase", {tr.get("phase-heading")} }
                PhaseSummary { phase }
            }
        }
    }
}

/// What the screen of a finished phase says: that the phase is finished and the phases that can
/// start now; once the competition is finished, who won it instead.
#[component]
pub fn PhaseFinished() -> Element {
    let ctx = use_context::<Ctx>();
    let Some(phase) = ctx.phase() else {
        return rsx! {};
    };
    let session = ctx.session.read();
    if let Some(winners) = session.competition_winners() {
        return rsx! {
            Finished { winners }
        };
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
/// takes over once the lock is released, or gives the lock back if it cannot catch up then.
async fn follow(mut ctx: Ctx, key: CompetitionKey) {
    if ctx.lock.peek().is_some() {
        return;
    }
    let channel = Broadcast::new(SAVED);
    let mut saved = channel.messages();
    // what the other tab saved while this one loaded the competition, not listening yet
    catch_up(ctx, key).await;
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
    // what the other tab saved last, which the next save would otherwise overwrite
    if !catch_up(ctx, key).await {
        ctx.out_of_date.set(true);
        return;
    }
    ctx.lock.set(Some(Rc::new(lock)));
    // e.g. what the other tab, of an older version, left out
    ctx.save();
}

/// Takes the name the competition `key` was given in another tab (or in the list of this one).
async fn follow_name(ctx: Ctx, key: CompetitionKey) {
    let channel = Broadcast::new(SAVED);
    let mut saved = channel.messages();
    // the name given while this tab loaded the competition, not listening yet
    take_name(ctx, key).await;
    let key_text = key.to_string();
    while let Some(message) = saved.next().await {
        if message == key_text {
            take_name(ctx, key).await;
        }
    }
}

/// Takes the name stored of the competition `key`, if it can be read.
async fn take_name(mut ctx: Ctx, key: CompetitionKey) {
    let storage = ctx
        .storage
        .peek()
        .clone()
        .expect("a competition is open once the database is");
    // the listing only, not the record, which may be large
    let Ok(listings) = storage.list().await else {
        return;
    };
    if let Some(listing) = listings.into_iter().find(|listing| listing.key == key)
        && listing.name != ctx.session.peek().name()
    {
        ctx.session.write().renamed(listing.name);
    }
}

/// Appends what was stored of the competition `key` since the session loaded or caught up last,
/// without holding the session across the read. Returns whether it could, and shows why if not.
async fn catch_up(mut ctx: Ctx, key: CompetitionKey) -> bool {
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
    match caught_up {
        Ok(_) => true,
        Err(error) => {
            ctx.error.set(Some(error.text()));
            false
        }
    }
}
