//! What every screen offers beside what it shows: the help, the manual, the source code and the
//! choice of the language and of the colours. Where the screen is wide, a row of icons
//! ([`PageLinks`]): at the bottom of a competition's sidebar, else at the right of the bar on top;
//! where it is narrow (a competition's sidebar does not show), a menu at the right of the bar on
//! top ([`PageMenu`]). Both are there, the styles showing one by the width of the screen.

use dioxus::prelude::*;
use futures_util::StreamExt as _;
use tournament_app::i18n::Language;
use tournament_browser::channel::Events;
use wasm_bindgen::JsCast as _;

use crate::{HELP, Page, REPOSITORY, focus::focus_later, help, icons, theme::Theme};

/// The id of the button opening the [`PageMenu`].
const MENU_BUTTON: &str = "page-menu-button";

/// The help, the manual, the source code and the choice of the language and of the colours as a
/// row of icons, each named where the pointer rests on it.
#[component]
pub fn PageLinks() -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let theme = *page.theme.read();
    let (help, manual, source) = (tr.get("help"), tr.get("manual"), tr.get("source-code"));
    // what a choice is about, and what is chosen, where the pointer rests on it
    let chosen = |about: &'static str, chosen: &str| format!("{}: {chosen}", tr.get(about));
    let language = tr.language();
    rsx! {
        div { class: "page-links",
            button {
                r#type: "button",
                class: "icon-link",
                aria_label: "{help}",
                title: "{help}",
                onclick: move |_| page.open_help(HELP),
                icons::Help {}
            }
            a {
                class: "icon-link",
                href: manual_link(language),
                target: "_blank",
                rel: "noopener",
                aria_label: "{manual}",
                title: "{manual}",
                icons::Book {}
            }
            a {
                class: "icon-link",
                href: REPOSITORY,
                aria_label: "{source}",
                title: "{source}",
                icons::GitHub {}
            }
            // a select drawn as its icon, which the browser opens as any other
            span { class: "icon-select",
                LanguageSelect { id: "language", title: chosen("language", language.name()) }
                icons::Globe {}
            }
            span { class: "icon-select",
                ThemeSelect { id: "theme", title: chosen("theme", &tr.get(theme.message())) }
                ThemeIcon { theme }
            }
        }
    }
}

/// The help, the manual, the source code and the choice of the language and of the colours in a
/// menu behind "…", each named. A press outside it closes it.
#[component]
pub fn PageMenu() -> Element {
    let page = use_context::<Page>();
    let mut open = use_signal(|| false);
    use_future(move || async move {
        let window = web_sys::window().expect("the page runs in a window");
        // a pointer pressed rather than a click, which Safari does not send for a tap on text
        let mut presses = Events::new(&window, "pointerdown");
        while let Some(event) = presses.next().await {
            let in_menu = event
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                .and_then(|element| element.closest(".page-menu").ok().flatten())
                .is_some();
            if !in_menu && *open.peek() {
                open.set(false);
            }
        }
    });
    let tr = page.translator.read();
    let theme = *page.theme.read();
    let label = tr.get("page-menu");
    let mut close = move || {
        open.set(false);
        focus_later(&[&format!("#{MENU_BUTTON}")]);
    };
    rsx! {
        div {
            class: "page-menu",
            onkeydown: move |event| {
                if event.key() == Key::Escape && open() {
                    event.stop_propagation();
                    close();
                }
            },
            button {
                id: MENU_BUTTON,
                r#type: "button",
                class: "quiet icon-only",
                aria_label: "{label}",
                title: "{label}",
                aria_expanded: open(),
                aria_controls: "page-menu",
                onclick: move |_| open.toggle(),
                icons::Ellipsis {}
            }
            // following a link closes it, as the screen changes or another tab opens
            ul { id: "page-menu", class: "menu-panel", hidden: !open(),
                li {
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            // the menu closes, so the focus goes back to its button once the help
                            // closes
                            open.set(false);
                            focus_now(MENU_BUTTON);
                            page.open_help(HELP);
                        },
                        icons::Help {}
                        {tr.get("help")}
                    }
                }
                li {
                    a {
                        href: manual_link(tr.language()),
                        target: "_blank",
                        rel: "noopener",
                        onclick: move |_| open.set(false),
                        icons::Book {}
                        {tr.get("manual")}
                    }
                }
                li {
                    a { href: REPOSITORY, onclick: move |_| open.set(false),
                        icons::GitHub {}
                        {tr.get("source-code")}
                    }
                }
                li { class: "menu-choice",
                    label { r#for: "menu-language",
                        icons::Globe {}
                        {tr.get("language")}
                    }
                    LanguageSelect { id: "menu-language" }
                }
                li { class: "menu-choice",
                    label { r#for: "menu-theme",
                        ThemeIcon { theme }
                        {tr.get("theme")}
                    }
                    ThemeSelect { id: "menu-theme" }
                }
            }
        }
    }
}

/// Moves the focus to the element with the id `id` at once.
fn focus_now(id: &str) {
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(id))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(element) = element {
        _ = element.focus();
    }
}

/// The start of the manual in `language`, opened in a tab of its own, as the help's links to it,
/// see [`help::manual`].
fn manual_link(language: Language) -> String {
    help::manual(language, "index.html")
}

/// The choice of the language, each named in itself; named by what it chooses unless a label
/// names it, and `title` where the pointer rests on it.
#[component]
fn LanguageSelect(id: &'static str, #[props(default)] title: Option<String>) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let language = tr.language();
    rsx! {
        select {
            id,
            aria_label: title.is_some().then(|| tr.get("language")),
            title,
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
}

/// The choice of the colours; named by what it chooses unless a label names it, and `title` where
/// the pointer rests on it.
#[component]
fn ThemeSelect(id: &'static str, #[props(default)] title: Option<String>) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let theme = *page.theme.read();
    rsx! {
        select {
            id,
            aria_label: title.is_some().then(|| tr.get("theme")),
            title,
            onchange: move |event| {
                if let Some(chosen) = Theme::from_tag(&event.value()) {
                    page.choose_theme(chosen);
                }
            },
            for option in Theme::ALL {
                option {
                    value: option.tag(),
                    selected: option == theme,
                    {tr.get(option.message())}
                }
            }
        }
    }
}

/// The icon of the colours `theme`: a screen for the system's, a sun or a moon.
#[component]
fn ThemeIcon(theme: Theme) -> Element {
    match theme {
        Theme::System => rsx! {
            icons::Monitor {}
        },
        Theme::Light => rsx! {
            icons::Sun {}
        },
        Theme::Dark => rsx! {
            icons::Moon {}
        },
    }
}
