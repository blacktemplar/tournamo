//! What every screen tells first: why the last action was refused, and that the browser may not
//! keep what is stored.

use dioxus::prelude::*;
use tournament_app::i18n::{Text, Translator};

use crate::{Page, REPOSITORY, focus::focus_later, i18n::t, install};

/// Where the browser remembers that the operator does not want to see the warning again.
const WARNING_DISMISSED: &str = "tournamo.storage-warning-dismissed";

/// Why the last action was refused, and the [warning](StorageWarning) while the browser may not
/// keep what is stored. `export` exports the competition shown, for the warning to offer.
#[component]
pub fn Notices(export: Option<EventHandler>) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    let error = page.error.read();
    let detail = error.as_ref().and_then(Text::detail).map(str::to_owned);
    rsx! {
        if *page.persisted.read() == Some(false) && !*page.warning_dismissed.read() {
            StorageWarning { export }
        }
        p { class: "error", role: "alert",
            if let Some(error) = error.as_ref() {
                {tr.sentence(error)}
            }
        }
        if let Some(detail) = detail {
            Detail { detail }
        }
    }
}

/// Clears `error`, why an action was refused at a field, when another language is chosen in
/// `translator`, which the alert would say again as if just refused, as the page does with its
/// own.
pub fn use_cleared_on_language_change(
    translator: Signal<Translator>,
    mut error: Signal<Option<Text>>,
) {
    use_effect(move || {
        // runs again whenever the language changes
        let _language = translator.read().language();
        if error.peek().is_some() {
            error.set(None);
        }
    });
}

/// That the log of the competition replays otherwise than the competition stored with it was
/// played, in `phases`, see [`Session::played_otherwise`]: what was stored is kept, which `export`
/// exports, and which `forget` forgets where `can_forget`, i.e. in the tab changing the
/// competition.
///
/// [`Session::played_otherwise`]: tournament_app::session::Session::played_otherwise
#[component]
pub fn PlayedOtherwise(
    phases: String,
    export: EventHandler,
    forget: EventHandler,
    can_forget: bool,
) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    rsx! {
        div { class: "warning played-otherwise", role: "status",
            p { strong { {tr.get("played-otherwise-summary")} } }
            p { {t!(tr, "played-otherwise", phases = phases)} }
            p {
                {tr.get("played-otherwise-report")}
                " "
                // in a tab of its own, so that the notice stays
                a { href: report_url(), target: "_blank", rel: "noopener",
                    {tr.get("played-otherwise-report-link")}
                }
            }
            div { class: "warning-buttons",
                button { onclick: move |_| export(()), {tr.get("export-this-competition")} }
                if can_forget {
                    button { onclick: move |_| forget(()), {tr.get("played-otherwise-forget")} }
                }
            }
        }
    }
}

/// Where an operator reports a competition played otherwise: a new issue of the repository, its
/// title and the version filled in, nothing of the competition.
fn report_url() -> String {
    let encoded = |text: &str| String::from(js_sys::encode_uri_component(text));
    format!(
        "{REPOSITORY}/issues/new?title={}&body={}",
        encoded("A competition replays otherwise than it was played"),
        encoded(&format!(
            "Version: {}\n\nWhat happened before (e.g. an update), and the exported file if \
             you can share it:\n",
            env!("CARGO_PKG_VERSION")
        )),
    )
}

/// The [detail](Text::detail) of an error, folded away, for whoever looks into it. It is not part
/// of the alert, so it is not announced with the error.
#[component]
pub fn Detail(detail: String) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    rsx! {
        details { class: "error-detail",
            summary { {tr.get("error-detail")} }
            // as a library or the browser says it
            p { lang: "en", "{detail}" }
        }
    }
}

/// The browser refused to keep what is stored even when short of space, or it is a private window,
/// whose storage goes with it (which the page cannot tell apart). Nothing on the page changes the
/// browser's answer, so the warning offers what helps: exporting, installing the page as an app
/// (after which Chromium usually keeps it), and not showing it again.
///
/// It is folded to its first line, so that it takes little room on every screen, a phone's too,
/// which unfolds it, and folds it again; the browser remembers which.
#[component]
fn StorageWarning(export: Option<EventHandler>) -> Element {
    let mut page = use_context::<Page>();
    let mut folded = use_signal(warning_folded);
    let tr = page.translator.read();
    rsx! {
        div { class: "warning", role: "status",
            details { open: !folded(),
                summary {
                    onclick: move |event| {
                        // folded or unfolded by the page, which renders it so
                        event.prevent_default();
                        let fold = !folded();
                        folded.set(fold);
                        remember_folded(fold);
                    },
                    {tr.get("not-persisted-summary")}
                }
                p { {tr.get("not-persisted")} }
                if *page.installable.read() {
                    p { {tr.get("not-persisted-install")} }
                }
                div { class: "warning-buttons",
                    if let Some(export) = export {
                        button { onclick: move |_| export(()), {tr.get("export-this-competition")} }
                    }
                    if *page.installable.read() {
                        button {
                            onclick: move |_| {
                                // the offer is shown once; another one is announced
                                page.installable.set(false);
                                install::install();
                                // the button is gone with the offer
                                focus_later(&["main"]);
                            },
                            {tr.get("install")}
                        }
                    }
                    button {
                        onclick: move |_| {
                            remember_dismissed();
                            page.warning_dismissed.set(true);
                            // the button is gone with the warning
                            focus_later(&["main"]);
                        },
                        {tr.get("dont-show-again")}
                    }
                }
            }
        }
    }
}

/// Where the browser remembers that the operator unfolded the warning.
const WARNING_UNFOLDED: &str = "tournamo.storage-warning-unfolded";

fn warning_folded() -> bool {
    local_storage()
        .and_then(|storage| storage.get_item(WARNING_UNFOLDED).ok().flatten())
        .is_none()
}

fn remember_folded(folded: bool) {
    // without local storage, the warning is folded on the next screen
    if let Some(storage) = local_storage() {
        _ = if folded {
            storage.remove_item(WARNING_UNFOLDED)
        } else {
            storage.set_item(WARNING_UNFOLDED, "true")
        };
    }
}

/// Whether the operator chose not to see the warning again in this browser.
pub fn warning_dismissed() -> bool {
    local_storage()
        .and_then(|storage| storage.get_item(WARNING_DISMISSED).ok().flatten())
        .is_some()
}

fn remember_dismissed() {
    // without local storage, the warning is shown again on the next visit
    if let Some(storage) = local_storage() {
        _ = storage.set_item(WARNING_DISMISSED, "true");
    }
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
