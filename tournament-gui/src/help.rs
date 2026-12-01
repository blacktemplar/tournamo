//! The help, at `#help`: the short version of the manual, which works offline. How a competition
//! is run, what to do when something goes wrong, what each template, format, criterion of the
//! standings and metric is, how entrants are seeded, that the competitions are kept in the browser
//! and nowhere else, what follows from that, the version, where the source code is, and who owns
//! the page. Each section links to the pages of the manual on it (see [`manual`]), each glossary
//! entry to its entry there. `#help-<section>` opens it at the section whose heading has that id,
//! e.g. [`RUNNING`].

use dioxus::prelude::*;
use tournament_app::{
    i18n::{Language, PluginText, Translator},
    session::Session,
    view::Plugin,
};

use crate::{
    Page, REPOSITORY, capitalized,
    i18n::{collation_key, t},
    icons, sentence,
};

/// The media owner the help names, name and town (e.g. `Jane Doe, Vienna`), from the environment
/// variable `TOURNAMO_MEDIA_OWNER` at build time; without it (or with it empty) the help names
/// none.
const MEDIA_OWNER: Option<&str> = option_env!("TOURNAMO_MEDIA_OWNER");

/// The version of Tournamo, the workspace's in `Cargo.toml`.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The fragment of the URL of the section on running a competition.
pub const RUNNING: &str = "help-running";

/// The fragment of the URL of the section on what to do when something goes wrong.
pub const TROUBLE: &str = "help-trouble";

/// The fragment of the URL of the section on the formats and the standings.
pub const FORMATS: &str = "help-formats";

/// The fragment of the URL of the section on templates.
pub const TEMPLATES: &str = "help-templates";

/// The fragment of the URL of the section on seeding: ratings, draw and seeding.
pub const SEEDING: &str = "help-seeding";

#[component]
pub fn Help() -> Element {
    let page = use_context::<Page>();
    // at the section the URL names, once it is shown and styled, without which it would be
    // elsewhere
    use_effect(|| {
        document::eval(
            "const id = decodeURIComponent(location.hash.slice(1));
            const styles = [...document.querySelectorAll('link[rel=stylesheet]')]
                .filter((link) => !link.sheet)
                .map((link) => new Promise((loaded) => {
                    link.addEventListener('load', loaded, { once: true });
                    link.addEventListener('error', loaded, { once: true });
                }));
            await Promise.all(styles);
            requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView());",
        );
    });
    let tr = page.translator.read();
    let glossary = Session::glossary();
    // a version reads left to right in any language, so it needs no isolating marks, which a
    // screen reader may say
    let version = t!(tr, "help-version", version = VERSION).replace(['\u{2068}', '\u{2069}'], "");
    rsx! {
        main { class: "narrow help", tabindex: "-1",
            section { class: "card", aria_labelledby: RUNNING,
                h2 { id: RUNNING, {tr.get("help-running")} }
                p { {tr.get("help-running-steps")} }
                ol {
                    li { {tr.get("help-running-entrants")} }
                    li { {tr.get("help-running-phase")} }
                    li { {tr.get("help-running-start")} }
                    li { {tr.get("help-running-results")} }
                }
                p { {tr.get("help-manual")} }
                InManual {
                    pages: vec![
                        ("index.html", "manual"),
                        ("running/entrants.html", "manual-running"),
                    ],
                }
            }
            section { class: "card", aria_labelledby: TROUBLE,
                h2 { id: TROUBLE, {tr.get("help-trouble")} }
                p { {tr.get("help-trouble-mistakes")} }
                p { {tr.get("help-trouble-undo")} }
                p { {tr.get("help-trouble-people")} }
                InManual {
                    pages: vec![
                        ("running/mistakes.html", "manual-mistakes"),
                        ("running/absences.html", "manual-absences"),
                        ("running/withdrawals.html", "manual-withdrawals"),
                        ("running/late-entrants.html", "manual-late-entrants"),
                    ],
                }
            }
            section { class: "card", aria_labelledby: FORMATS,
                h2 { id: FORMATS, {tr.get("help-formats")} }
                p { {tr.get("help-formats-text")} }
                Glossary { plugins: glossary.formats, entries: Entries::Formats }
                h3 { id: TEMPLATES, {tr.get("help-templates")} }
                Glossary {
                    plugins: Session::templates(),
                    entries: Entries::On("reference/templates.html"),
                }
                h3 { {tr.get("help-criteria")} }
                Glossary {
                    plugins: glossary.criteria,
                    entries: Entries::On("reference/criteria.html"),
                }
                h3 { {tr.get("help-metrics")} }
                Glossary {
                    plugins: glossary.metrics,
                    entries: Entries::On("reference/metrics.html"),
                }
                InManual {
                    pages: vec![
                        ("reference/formats.html", "manual-formats"),
                        ("reference/standings.html", "manual-standings"),
                        ("reference/teams.html", "manual-teams"),
                    ],
                }
            }
            section { class: "card", aria_labelledby: SEEDING,
                h2 { id: SEEDING, {tr.get("help-seeding")} }
                p { {tr.get("help-seeding-text")} }
                InManual { pages: vec![("reference/groups.html", "manual-groups")] }
            }
            section { class: "card", aria_labelledby: "help-stored",
                h2 { id: "help-stored", {tr.get("help-stored")} }
                p { {tr.get("help-stored-here")} }
                p { {tr.get("help-stored-hosting")} }
                p { {tr.get("help-stored-lost")} }
                p { {tr.get("help-stored-export")} }
                InManual { pages: vec![("running/data.html", "manual-data")] }
            }
            section { class: "card", aria_labelledby: "help-offline",
                h2 { id: "help-offline", {tr.get("help-offline")} }
                p { {tr.get("help-offline-text")} }
                p { {tr.get("help-tabs")} }
            }
            section { class: "card", aria_labelledby: "help-open-source",
                h2 { id: "help-open-source", {tr.get("help-open-source")} }
                p { {tr.get("help-open-source-text")} }
                p { {version} }
                p {
                    a { href: REPOSITORY,
                        icons::GitHub {}
                        {tr.get("source-code")}
                    }
                }
                if let Some(owner) = MEDIA_OWNER.filter(|owner| !owner.is_empty()) {
                    p { {t!(tr, "help-media-owner", owner = owner)} }
                }
            }
        }
    }
}

/// The address of `page` of the manual in `language`, e.g. `running/absences.html`: the manual
/// is deployed next to the page, in `manual/<language>/` (see `manual/build.sh`).
pub fn manual(language: Language, page: &str) -> String {
    format!("manual/{}/{page}", language.tag())
}

/// Links to `pages` of the manual, each by its file and the key of its text, below a section of
/// the help. They open in a tab of their own, which keeps the competition open, and, for the page
/// installed as an app, opens the browser, since the manual is no part of it.
#[component]
fn InManual(pages: Vec<(&'static str, &'static str)>) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let language = tr.language();
    rsx! {
        ul { class: "in-manual", aria_label: tr.get("in-manual"),
            for (file , text) in pages {
                li { key: "{file}",
                    a {
                        href: manual(language, file),
                        target: "_blank",
                        rel: "noopener",
                        icons::Book {}
                        {tr.get(text)}
                    }
                }
            }
        }
    }
}

/// Where the manual describes the plugins of a glossary: each format on a page of its own, the
/// other plugins on this page, each at the anchor of its id, as `tournament-app/tests/manual.rs`
/// generates and checks them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entries {
    Formats,
    On(&'static str),
}

impl Entries {
    /// The page of the manual describing `plugin`, in `language`.
    fn of(self, plugin: &Plugin, language: Language) -> String {
        let id = plugin.id.split('@').next().unwrap_or(plugin.id);
        match self {
            Self::Formats => {
                let name = id.rsplit("::").next().unwrap_or(id).replace('_', "-");
                manual(language, &format!("reference/formats/{name}.html"))
            }
            Self::On(page) => format!("{}#{}", manual(language, page), id.replace("::", "-")),
        }
    }
}

/// `plugins`, each by its label, linked to where the manual describes it (see [`Entries`]), and
/// what is said about it, in the order of their labels in the language shown.
#[component]
fn Glossary(plugins: Vec<Plugin>, entries: Entries) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let language = tr.language();
    let mut listed: Vec<_> = plugins
        .iter()
        .map(|plugin| {
            let (label, description) = entry(&tr, plugin);
            (label, description, entries.of(plugin, language))
        })
        .collect();
    listed.sort_by_cached_key(|(label, _, _)| collation_key(label));
    rsx! {
        dl { class: "glossary",
            for (label , description , href) in listed {
                dt { key: "{label}",
                    a { href, target: "_blank", rel: "noopener", {label} }
                }
                dd { {description} }
            }
        }
    }
}

/// The label of `plugin` and what is said about it, in the language of `tr`.
fn entry(tr: &Translator, plugin: &Plugin) -> (String, String) {
    let label = capitalized(&tr.plugin(plugin.id, PluginText::Label, plugin.label));
    let description = plugin
        .description
        .map(|english| sentence(&tr.plugin(plugin.id, PluginText::Description, english)))
        .unwrap_or_default();
    (label, description)
}
