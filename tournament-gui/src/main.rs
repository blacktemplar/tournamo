//! The GUI for running a tournament, in the browser, on a
//! [`Session`](tournament_app::session::Session) of `tournament-app`, which does everything but
//! laying out what it hands out.
//!
//! The competitions are stored in the browser's IndexedDB, see [`tournament_browser`]. The page
//! starts with the list of them ([`competitions`]); the one open is named after the `#` of the URL
//! and saved after each change ([`competition`]); `#help` is the [`help`], which the footer links
//! to beside the source code, and `#help-<section>` a section of it. Everything the page says goes
//! through a
//! [`Translator`] of the language chosen, see [`i18n`].
//!
//! The page is an app that works offline and can be installed: `public/` holds its manifest, the
//! service worker `sw.js` that keeps it, and `pwa.js`, which registers the worker and keeps the
//! browser's offer to install it (see [`install`]).

mod absences;
mod announcement;
mod bracket;
mod competition;
mod competitions;
mod components;
mod copy;
mod cross_table;
mod floor;
mod focus;
mod help;
mod i18n;
mod icons;
mod install;
mod late_entrants;
mod level;
mod notices;
mod overview;
mod phase;
mod phases;
mod places;
mod play;
mod players;
mod result;
mod round_menu;
mod setup;
mod theme;
mod toggletip;

use dioxus::prelude::*;
use futures_util::StreamExt as _;
use tournament_app::{
    i18n::{Language, Text, Translator},
    storage::CompetitionKey,
    view::{EntrantRow, MatchRow},
};
use tournament_browser::{channel::Events, indexed_db::IndexedDb, persistence};
use tournament_engine::{MatchResult, uuid::Uuid};

use crate::{
    competition::Competition,
    competitions::Competitions,
    help::Help,
    i18n::t,
    notices::{Notices, PlayedOtherwise},
    places::Place,
    theme::Theme,
};

/// The variables the styles of the [`components`] are built from.
const COMPONENTS_THEME: Asset = asset!("/assets/dx-components-theme.css");
/// The page's own style, by screen (`assets/style/`), in the order of the cascade: where two rules
/// of the same specificity meet, the later one wins.
const STYLES: [Asset; 21] = [
    asset!("/assets/style/tokens.css"),
    asset!("/assets/style/page.css"),
    asset!("/assets/style/controls.css"),
    asset!("/assets/style/bar.css"),
    asset!("/assets/style/shell.css"),
    asset!("/assets/style/help.css"),
    asset!("/assets/style/notices.css"),
    asset!("/assets/style/layout.css"),
    asset!("/assets/style/competitions.css"),
    asset!("/assets/style/setup.css"),
    asset!("/assets/style/overview.css"),
    asset!("/assets/style/toggletip.css"),
    asset!("/assets/style/phase.css"),
    asset!("/assets/style/matches.css"),
    asset!("/assets/style/result.css"),
    asset!("/assets/style/bracket.css"),
    asset!("/assets/style/standings.css"),
    asset!("/assets/style/cross-table.css"),
    asset!("/assets/style/players.css"),
    asset!("/assets/style/phases.css"),
    asset!("/assets/style/print.css"),
];

/// The database of IndexedDB the competitions are stored in.
const DATABASE: &str = "tournamo";

/// Where the source code is.
pub const REPOSITORY: &str = "https://github.com/blacktemplar/tournamo";

/// The fragment of the URL naming the help.
const HELP: &str = "help";

fn main() {
    dioxus::launch(App);
}

/// What the page shows, as the `#` of the URL names it.
#[derive(Clone, Copy, PartialEq)]
enum Screen {
    /// The list of competitions, for an empty fragment.
    List,
    /// The list of competitions, for a fragment naming nothing, which it says.
    Unknown,
    Help,
    /// A competition, `#<key>`, and the place of it shown, `#<key>/<place>` (see
    /// [`Place::in_fragment`]), its overview without a place or with one it does not name.
    Competition(CompetitionKey, Place),
}

/// Whether the URL names a section of the help, e.g. `#help-running`.
fn names_help_section() -> bool {
    web_sys::window()
        .and_then(|window| window.location().hash().ok())
        .is_some_and(|hash| hash.starts_with(&format!("#{HELP}-")))
}

impl Screen {
    /// Whether this is what `other` shows, or another place of it, e.g. another phase of the same
    /// competition.
    fn is_part_of(self, other: Self) -> bool {
        match (self, other) {
            (Self::Competition(key, _), Self::Competition(other, _)) => key == other,
            _ => std::mem::discriminant(&self) == std::mem::discriminant(&other),
        }
    }

    /// The screen the URL names after its `#`.
    fn in_url() -> Self {
        let Some(hash) = web_sys::window().and_then(|window| window.location().hash().ok()) else {
            return Self::List;
        };
        let fragment = hash.strip_prefix('#').unwrap_or(&hash);
        if fragment.is_empty() {
            return Self::List;
        }
        // or a section of it, by the id of its heading
        if fragment == HELP || fragment.starts_with(&format!("{HELP}-")) {
            return Self::Help;
        }
        let (key, place) = fragment.split_once('/').unwrap_or((fragment, ""));
        match Uuid::parse_str(key) {
            // a place it does not have, e.g. phase 0, shows its overview
            Ok(key) => Self::Competition(
                CompetitionKey::new(key),
                Place::in_fragment(place).unwrap_or(Place::Overview),
            ),
            Err(_) => Self::Unknown,
        }
    }
}

/// The state every screen shares. Signals are `Copy` handles, so this is too.
#[derive(Clone, Copy)]
struct Page {
    /// Where the competitions are stored, once the database is open.
    storage: Signal<Option<IndexedDb>>,
    /// What the page says in the language chosen.
    translator: Signal<Translator>,
    /// Whether the page is light or dark.
    theme: Signal<Theme>,
    /// Why the last action was refused, shown until the next one.
    error: Signal<Option<Text>>,
    /// Whether the browser keeps what is stored even when short of space; `None` until asked.
    persisted: Signal<Option<bool>>,
    /// Whether the operator chose not to see the warning that the browser may not keep what is
    /// stored.
    warning_dismissed: Signal<bool>,
    /// Whether the browser offers to install the page as an app.
    installable: Signal<bool>,
    /// The competition shown and the place of it, which the page is headed with.
    shown: Signal<Option<Shown>>,
    /// What the page shows.
    screen: Signal<Screen>,
    /// Whether the competition opened next was just imported, which its screen says.
    imported: Signal<bool>,
}

impl Page {
    /// Says everything in `language` from now on, and remembers it as the one chosen. Why the last
    /// action was refused is gone.
    fn choose_language(mut self, language: Language) {
        // which the alert would say again in the new language, as if just refused
        self.error.set(None);
        self.translator
            .set(Translator::new(language, &[i18n::resources]));
        i18n::remember(language);
    }

    /// Shows the page in the colours of `theme` from now on, and remembers it as the one chosen.
    fn choose_theme(mut self, theme: Theme) {
        self.theme.set(theme);
        theme::remember(theme);
    }

    /// Asks the browser to keep what is stored, unless it was asked already.
    fn ask_to_persist(self) {
        if self.persisted.peek().is_none() {
            self.ask_again_to_persist();
        }
    }

    /// Asks the browser to keep what is stored, e.g. once the page is installed, after which it
    /// usually does.
    fn ask_again_to_persist(mut self) {
        spawn(async move { self.persisted.set(Some(persistence::persist().await)) });
    }
}

#[component]
fn App() -> Element {
    let mut page = use_context_provider(|| Page {
        storage: Signal::new(None),
        translator: Signal::new(Translator::new(
            i18n::initial_language(),
            &[i18n::resources],
        )),
        theme: Signal::new(theme::initial()),
        error: Signal::new(None),
        persisted: Signal::new(None),
        warning_dismissed: Signal::new(notices::warning_dismissed()),
        installable: Signal::new(install::offered()),
        shown: Signal::new(None),
        screen: Signal::new(Screen::in_url()),
        imported: Signal::new(false),
    });
    toggletip::use_toggletips();
    focus::use_result_entry_shortcut();
    places::use_division_swipe();
    // a fragment naming nothing shows the list, saying so; on a change of the URL after the error
    // of the screen before is gone
    use_effect(move || {
        if *page.screen.read() == Screen::Unknown {
            page.error
                .set(Some(Text::new("error-competition-not-found")));
        }
    });
    // runs again whenever the language changes
    use_effect(move || i18n::set_page_language(page.translator.read().language()));
    // and whenever the theme does
    use_effect(move || theme::apply(*page.theme.read()));
    use_future(move || async move {
        match IndexedDb::open(DATABASE).await {
            Ok(storage) => page.storage.set(Some(storage)),
            Err(error) => page.error.set(Some(
                Text::new("error-no-storage").with_detail(error.to_string()),
            )),
        }
    });
    use_future(move || async move {
        let window = web_sys::window().expect("the page runs in a window");
        let mut changes = Events::new(&window, "hashchange");
        while changes.next().await.is_some() {
            page.error.set(None);
            let screen = Screen::in_url();
            let before = *page.screen.peek();
            let other = !screen.is_part_of(before);
            page.screen.set(screen);
            // another place opens at its top, as another page does, rather than as far down as
            // the place before was scrolled; the browser scrolls to a section of the help itself
            if screen != before && !names_help_section() {
                window.scroll_to_with_x_and_y(0.0, 0.0);
            }
            // on the list or the help, the focus starts at its top, rather than on the page's
            // body, as a page loaded does; not where the URL names a section of the help, which
            // the browser scrolls to. A competition moves it on itself once loaded, e.g. into
            // the field of a new entrant. Not where it was moved meanwhile, e.g. into the field
            // naming a new competition.
            if other && !matches!(screen, Screen::Competition(..)) && !names_help_section() {
                focus::focus_later_unless_moved(&["main"]);
            }
        }
    });
    use_future(move || async move {
        let window = web_sys::window().expect("the page runs in a window");
        let mut offers = Events::new(&window, install::OFFERED);
        while offers.next().await.is_some() {
            page.installable.set(true);
        }
    });
    use_future(move || async move {
        let window = web_sys::window().expect("the page runs in a window");
        let mut installed = Events::new(&window, install::INSTALLED);
        while installed.next().await.is_some() {
            page.installable.set(false);
            if page.persisted.peek().is_some() {
                page.ask_again_to_persist();
            }
        }
    });
    let stored = page.storage.read().is_some();
    rsx! {
        // in this order, so that the page's own style comes last
        document::Stylesheet { href: COMPONENTS_THEME }
        for (index, style) in STYLES.into_iter().enumerate() {
            document::Stylesheet { key: "{index}", href: style }
        }
        // the same for every screen, so that its elements stay while the screens change
        Header {}
        // the help also where nothing can be stored
        if *page.screen.read() == Screen::Help {
            Help {}
        } else if !stored {
            // busy until the database opens, or fails to
            main { tabindex: "-1", aria_busy: page.error.read().is_none().then_some("true"),
                Notices {}
            }
        } else if let Screen::Competition(key, _) = *page.screen.read() {
            // made anew for another competition
            Competition { competition: key, key: "{key}" }
        } else {
            Competitions {}
        }
        Footer {}
    }
}

/// What the bar on top says of the competition shown, see [`Header`].
#[derive(Clone, PartialEq)]
struct Shown {
    /// The name of the competition.
    competition: String,
    /// What the place shown is called, e.g. "Entrants" or the name of a phase.
    title: String,
    /// The fragment of the URL of the place above it, which the arrow of the bar leads up to where
    /// the screen is narrow; else all competitions.
    up: Option<String>,
}

/// Opens the competition `key`, or the list of competitions for `None`.
fn open(key: Option<CompetitionKey>) {
    go_to(&key.map(|key| key.to_string()).unwrap_or_default());
}

/// Goes to the screen the fragment `fragment` names, as an entry of the history, so that going
/// back returns; the page follows the change.
fn go_to(fragment: &str) {
    if let Some(window) = web_sys::window() {
        _ = window.location().set_hash(fragment);
    }
}

/// The top of every screen: its heading, the place of the competition shown and the name of the
/// competition, the help's, or else the application's, and while a competition or the help is
/// shown the way back: up to the place above, or to all competitions. The screen of a competition
/// follows it with its actions, in the same bar.
#[component]
fn Header() -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let shown = page.shown.read().clone();
    let help = *page.screen.read() == Screen::Help;
    let (title, heading) = match &shown {
        _ if help => (tr.get("help-title"), tr.get("help")),
        // a title is plain text, where tabs and windows show the marks isolating a variable as
        // boxes
        Some(shown) => (
            t!(
                tr,
                "place-title",
                place = shown.title.as_str(),
                name = shown.competition.as_str()
            )
            .replace(['\u{2068}', '\u{2069}'], ""),
            shown.title.clone(),
        ),
        None => (tr.get("app-title"), tr.get("app-title")),
    };
    let up = shown.as_ref().and_then(|shown| shown.up.clone());
    rsx! {
        document::Title { "{title}" }
        // the first stop of the keyboard, shown only then: past the bars to what the screen shows
        button {
            class: "skip-link past-bars",
            r#type: "button",
            onclick: |_| focus::focus_later(&["main"]),
            {tr.get("skip-to-content")}
        }
        header { class: "bar",
            if let Some(up) = &up {
                a { class: "back up", href: "#{up}",
                    icons::ChevronLeft {}
                    span { class: "bar-label", {tr.get("up-to-phases")} }
                }
            } else if help || shown.is_some() {
                a { class: "back", href: "#",
                    icons::ChevronLeft {}
                    span { class: "bar-label", {tr.get("all-competitions")} }
                }
            }
            div { class: "bar-title",
                // the whole name under the pointer, where the bar cuts it with "…"
                h1 { title: "{heading}", "{heading}" }
                if let Some(shown) = &shown {
                    p { class: "bar-competition competition-name", title: "{shown.competition}",
                        "{shown.competition}"
                    }
                }
            }
        }
    }
}

/// The bottom of every screen: the choice of the language and of the colours, the help, the
/// manual and the source code.
#[component]
fn Footer() -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let language = tr.language();
    rsx! {
        footer {
            a { href: "#{HELP}",
                icons::Help {}
                {tr.get("help")}
            }
            // in a tab of its own, as the help's links to it, see `help::manual`
            a {
                href: help::manual(language, "index.html"),
                target: "_blank",
                rel: "noopener",
                icons::Book {}
                {tr.get("manual")}
            }
            a { href: REPOSITORY,
                icons::GitHub {}
                {tr.get("source-code")}
            }
            label {
                {tr.get("language")}
                " "
                select {
                    id: "language",
                    onchange: move |event| {
                        if let Some(chosen) = Language::from_tag(&event.value()) {
                            page.choose_language(chosen);
                        }
                    },
                    for option in Language::ALL {
                        option {
                            value: option.tag(),
                            lang: option.tag(),
                            selected: option == language,
                            {option.name()}
                        }
                    }
                }
            }
            label {
                {tr.get("theme")}
                " "
                select {
                    id: "theme",
                    onchange: move |event| {
                        if let Some(chosen) = Theme::from_tag(&event.value()) {
                            page.choose_theme(chosen);
                        }
                    },
                    for option in Theme::ALL {
                        option {
                            value: option.tag(),
                            selected: option == *page.theme.read(),
                            {tr.get(option.message())}
                        }
                    }
                }
            }
        }
    }
}

/// What a screen shows for `entrants`, a team or a single entrant.
fn team_name(tr: &Translator, entrants: &[EntrantRow]) -> String {
    named_team(tr, entrants.iter().map(|entrant| entrant.name.as_deref()))
}

/// What a screen shows for a team whose entrants have the names `names`, `None` for one without.
fn named_team<'a>(tr: &Translator, names: impl IntoIterator<Item = Option<&'a str>>) -> String {
    let names: Vec<_> = names
        .into_iter()
        .map(|name| name.map_or_else(|| tr.get("no-name"), str::to_owned))
        .collect();
    names.join(&tr.get("team-separator"))
}

/// `label` with its first letter in upper case, as a label or a sentence on the screen starts.
fn capitalized(label: &str) -> String {
    // a text beginning with a variable begins with the mark isolating it
    let marks = label
        .find(|char| !matches!(char, '\u{2068}' | '\u{2069}'))
        .unwrap_or(label.len());
    let (marks, rest) = label.split_at(marks);
    let mut rest = rest.chars();
    let mut capitalized = marks.to_owned();
    capitalized.extend(rest.next().into_iter().flat_map(char::to_uppercase));
    capitalized.push_str(rest.as_str());
    capitalized
}

/// `phrase`, a lowercase fragment like a plugin's description, as a sentence: capitalized, with a
/// final period unless it ends with a mark of its own.
fn sentence(phrase: &str) -> String {
    let mut sentence = capitalized(phrase);
    let last = sentence
        .trim_end_matches(['\u{2068}', '\u{2069}'])
        .chars()
        .last();
    if last.is_some_and(|last| !matches!(last, '.' | '!' | '?' | '…')) {
        sentence.push('.');
    }
    sentence
}

/// What a screen says of the teams that won a competition, each by the names of its entrants: the
/// winner, or those tied for first.
fn winners_text(tr: &Translator, winners: &[Vec<Option<String>>]) -> String {
    let teams: Vec<_> = winners
        .iter()
        .map(|team| named_team(tr, team.iter().map(Option::as_deref)))
        .collect();
    t!(
        tr,
        "winners",
        count = teams.len(),
        winners = teams.join(&tr.get("list-separator")),
    )
}

/// What a screen shows for the result of the match `row`, e.g. "Alice won" or "Alice won by
/// forfeit"; `None` while it has none.
fn result_text(tr: &Translator, row: &MatchRow) -> Option<String> {
    let won = |team: &[EntrantRow]| {
        let team = team_name(tr, team);
        if row.forfeit {
            t!(tr, "won-by-forfeit", team = team)
        } else {
            t!(tr, "won", team = team)
        }
    };
    Some(match row.result? {
        MatchResult::AWins => won(&row.a),
        MatchResult::BWins => won(&row.b),
        MatchResult::Draw => tr.get("draw"),
        MatchResult::DoubleForfeit => tr.get("double-forfeit"),
    })
}

/// What `row` says of its result, with its scores if it has any, e.g. "Alice won, 2–1 (21–17 19–21
/// 21–15)".
fn result_with_scores(tr: &Translator, row: &MatchRow) -> Option<String> {
    let result = result_text(tr, row)?;
    Some(match scores_text(tr, row) {
        None => result,
        Some(scores) => t!(tr, "result-with-scores", result = result, scores = scores),
    })
}

/// The scores of `row`, after the parts each side won, if it has any, e.g. "2–1 (21–17 19–21
/// 21–15)".
fn scores_text(tr: &Translator, row: &MatchRow) -> Option<String> {
    (!row.scores.is_empty() || row.parts_won.is_some())
        .then(|| tr.match_scores(row.parts_won, &row.scores))
}

/// Has the browser download `file`, a competition's [file](tournament_app::file), named after the
/// competition `name`; shows why if it cannot.
fn download(mut page: Page, name: &str, file: &str) {
    if let Err(error) =
        tournament_browser::file::download(&format!("{name}.json"), "application/json", file)
    {
        page.error.set(Some(
            Text::new("error-not-exported").with_detail(format!("{error:?}")),
        ));
    }
}
