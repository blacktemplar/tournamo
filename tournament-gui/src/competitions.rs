//! The list of the competitions stored in the browser, to open one, export it, or start another:
//! a new one or one imported from a file.

use dioxus::{html::FileData, prelude::*};
use futures_util::StreamExt as _;
use tournament_app::{
    i18n::{Message as _, Text, Translator},
    session::{MAX_NAME, Session},
    storage::{CompetitionKey, Listing, Progress, Storage as _},
};
use tournament_browser::{channel::Broadcast, lock};

use crate::{
    Notices, OpenedAs, Page,
    competition::{SAVED, lock_name, tell_saved},
    components::dialog::{Dialog, DialogDescription, DialogTitle},
    download,
    focus::focus_later,
    help,
    i18n::t,
    icons,
    notices::{Detail, use_cleared_on_language_change},
    open, winners_text,
};

#[component]
pub fn Competitions() -> Element {
    let page = use_context::<Page>();
    let mut name = use_signal(String::new);
    // why the name of a new competition was refused, shown at its field until it is changed
    let mut name_error = use_signal(|| None::<Text>);
    use_cleared_on_language_change(page.translator, name_error);
    // counts what other tabs saved, which may be a competition the list does not have yet
    let mut saved_elsewhere = use_signal(|| 0_u32);
    // counts the competitions renamed or deleted here
    let changed = use_signal(|| 0_u32);
    let mut asked = use_signal(|| None::<Ask>);
    // a click asking `what` in the dialog
    let ask = move |what: Ask| move |_| asked.set(Some(what.clone()));
    use_future(move || async move {
        let channel = Broadcast::new(SAVED);
        let mut saved = channel.messages();
        while saved.next().await.is_some() {
            saved_elsewhere += 1;
        }
    });
    let listings = use_resource(move || async move {
        saved_elsewhere();
        changed();
        let storage = page
            .storage
            .peek()
            .clone()
            .expect("the list is shown once the database is open");
        storage.list().await.map_err(|error| {
            Text::new("error-competitions-unreadable").with_detail(error.to_string())
        })
    });
    let tr = page.translator.read();
    let loading = listings.read().is_none();
    let (listings, unreadable) = match &*listings.read() {
        Some(Ok(listings)) => (listings.clone(), None),
        Some(Err(why)) => (Vec::new(), Some(why.clone())),
        None => (Vec::new(), None),
    };
    let taken = Listing::is_taken(&listings, &name.read(), None).then(|| name.read().clone());
    rsx! {
        // busy until the competitions are read, whose list moves what is below it
        main { class: "narrow", tabindex: "-1", aria_busy: loading.then_some("true"),
            Notices {}
            section { class: "card", aria_labelledby: "new-competition",
                h2 { id: "new-competition", {tr.get("new-competition")} }
                p { class: "intro",
                    {tr.get("intro")}
                    " "
                    help::HelpButton { section: help::RUNNING, text: tr.get("how-it-works") }
                }
                form {
                    class: "row",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let chosen = name.peek().trim().to_owned();
                        let mut page_error = page.error;
                        page_error.set(None);
                        if chosen.is_empty() {
                            name_error.set(Some(Text::new("error-empty-competition-name")));
                            // where the name is missing, rather than on Create
                            focus_later(&["#competition-name"]);
                        } else {
                            store(page, Session::new(chosen), OpenedAs::Created);
                        }
                    },
                    label { r#for: "competition-name", class: "visually-hidden", {tr.get("name")} }
                    input {
                        id: "competition-name",
                        value: "{name}",
                        maxlength: MAX_NAME as i64,
                        autocomplete: "off",
                        placeholder: tr.get("name"),
                        aria_invalid: name_error.read().is_some().then_some("true"),
                        aria_describedby: "competition-name-error competition-name-taken",
                        oninput: move |event| {
                            name_error.set(None);
                            name.set(event.value());
                        },
                    }
                    button { class: "primary", r#type: "submit", {tr.get("create")} }
                    p { id: "competition-name-error", class: "error", role: "alert",
                        if let Some(error) = name_error() {
                            {tr.sentence(&error)}
                        }
                    }
                    NameTaken { id: "competition-name-taken", name: taken }
                }
                // looks like a button; the input in it takes the focus and the file
                label { class: "button file-button",
                    {tr.get("import")}
                    input {
                        id: "import",
                        class: "visually-hidden",
                        r#type: "file",
                        accept: ".json,application/json",
                        onchange: move |event| {
                            if let Some(file) = event.files().into_iter().next() {
                                spawn(async move { import(page, file).await });
                            }
                        },
                    }
                }
            }
            section { class: "card", aria_labelledby: "competitions",
                h2 { id: "competitions", {tr.get("competitions")} }
                if let Some(why) = unreadable {
                    p { class: "error", {tr.sentence(&why)} }
                    if let Some(detail) = why.detail() {
                        Detail { detail }
                    }
                } else if listings.is_empty() {
                    p { class: "empty", {tr.get("no-competitions")} }
                }
                // the latest first, which is the one most likely to be played
                ul { id: "competition-list",
                    for listing in listings.iter().rev().cloned() {
                        li { key: "{listing.key}",
                            div { class: "listing",
                                a { class: "name", href: "#{listing.key}", "{listing.name}" }
                                if let Some(progress) = &listing.progress {
                                    span { class: "progress", {progress_text(&tr, progress)} }
                                }
                            }
                            div { class: "listing-buttons",
                                button {
                                    class: "small icon-only",
                                    aria_label: t!(tr, "rename-competition", name = &*listing.name),
                                    // what the icon does, under the pointer
                                    title: t!(tr, "rename-competition", name = &*listing.name),
                                    onclick: ask(Ask::Rename {
                                        key: listing.key,
                                        name: listing.name.clone(),
                                    }),
                                    icons::Pencil {}
                                }
                                button {
                                    class: "small icon-only",
                                    aria_label: t!(tr, "export-competition", name = &*listing.name),
                                    title: t!(tr, "export-competition", name = &*listing.name),
                                    onclick: {
                                        let key = listing.key;
                                        move |_| export_stored(page, key)
                                    },
                                    icons::Export {}
                                }
                                // quieter than the others, being what is done the least
                                button {
                                    id: delete_button(listing.key),
                                    class: "small icon-only quiet muted",
                                    aria_label: t!(tr, "delete-competition", name = &*listing.name),
                                    title: t!(tr, "delete-competition", name = &*listing.name),
                                    onclick: ask(Ask::Delete {
                                        key: listing.key,
                                        name: listing.name.clone(),
                                    }),
                                    icons::Trash {}
                                }
                            }
                        }
                    }
                }
            }
            AskDialog { asked, changed, listings }
        }
    }
}

/// Says, as it is typed, that another competition is named `name` already, if `Some`; it is taken
/// all the same, as an import numbers it instead. `id` is that of the element saying it.
#[component]
fn NameTaken(id: String, name: Option<String>) -> Element {
    let page = use_context::<Page>();
    let tr = page.translator.read();
    rsx! {
        p { id, class: "warnings name-taken", role: "status",
            if let Some(name) = name {
                {t!(tr, "competition-name-taken", name = name.trim())}
            }
        }
    }
}

/// What a dialog asks the operator about a competition of the list.
#[derive(Clone, PartialEq)]
enum Ask {
    /// Its new name, in place of `name`.
    Rename { key: CompetitionKey, name: String },
    /// Whether to delete it.
    Delete { key: CompetitionKey, name: String },
}

/// The dialog asking what `asked` asks, if anything, about a competition of `listings`; once done,
/// `changed` counts on, which reads the list anew.
#[component]
fn AskDialog(asked: Signal<Option<Ask>>, changed: Signal<u32>, listings: Vec<Listing>) -> Element {
    let page = use_context::<Page>();
    let mut error = use_signal(|| None::<Text>);
    let mut name = use_signal(String::new);
    // the name shown, from the competition asked about until the operator types
    use_effect(move || {
        match asked() {
            Some(Ask::Rename { name: current, .. }) => name.set(current),
            // what cannot be undone is not what a second Enter does
            Some(Ask::Delete { .. }) => focus_later(&["#delete-cancel"]),
            None => {}
        }
        error.set(None);
    });
    let tr = page.translator.read();
    let open = asked.read().is_some();
    let confirming = matches!(*asked.read(), Some(Ask::Delete { .. }));
    let mut close = move || asked.set(None);
    rsx! {
        Dialog {
            role: if confirming { "alertdialog" } else { "dialog" },
            open: Some(open),
            on_open_change: move |open: bool| {
                if !open {
                    asked.set(None);
                }
            },
            match asked() {
                Some(Ask::Rename { key, name: current }) => rsx! {
                    DialogTitle { {t!(tr, "rename-title", name = current.as_str())} }
                    form {
                        class: "dialog-form",
                        onsubmit: move |event| {
                            event.prevent_default();
                            let chosen = name.peek().trim().to_owned();
                            if chosen.is_empty() {
                                error.set(Some(Text::new("error-empty-competition-name")));
                                focus_later(&["#new-name"]);
                                return;
                            }
                            spawn(rename(page, key, chosen, asked, changed, error));
                        },
                        label { r#for: "new-name", {tr.get("name")} }
                        input {
                            id: "new-name",
                            value: "{name}",
                            maxlength: MAX_NAME as i64,
                            autocomplete: "off",
                            aria_describedby: "new-name-taken",
                            oninput: move |event| name.set(event.value()),
                        }
                        NameTaken {
                            id: "new-name-taken",
                            name: Listing::is_taken(&listings, &name.read(), Some(key))
                                .then(|| name.read().clone()),
                        }
                        p { class: "error", role: "alert",
                            if let Some(error) = error() {
                                {tr.sentence(&error)}
                            }
                        }
                        div { class: "dialog-buttons",
                            button { class: "primary", r#type: "submit", {tr.get("rename")} }
                            button { r#type: "button", onclick: move |_| close(),
                                {tr.get("cancel")}
                            }
                        }
                    }
                },
                Some(Ask::Delete { key, name: current }) => rsx! {
                    DialogTitle { {t!(tr, "delete-title", name = current.as_str())} }
                    DialogDescription { {tr.get("delete-description")} }
                    p { class: "error", role: "alert",
                        if let Some(error) = error() {
                            {tr.sentence(&error)}
                        }
                    }
                    div { class: "dialog-buttons",
                        button {
                            class: "primary danger",
                            onclick: move |_| {
                                let listings = listings.clone();
                                _ = spawn(delete(page, key, listings, asked, changed, error));
                            },
                            {tr.get("delete")}
                        }
                        // what the description advises, without leaving the dialog
                        button {
                            r#type: "button",
                            onclick: move |_| export_stored(page, key),
                            {tr.get("export")}
                        }
                        button {
                            id: "delete-cancel",
                            r#type: "button",
                            onclick: move |_| close(),
                            {tr.get("cancel")}
                        }
                    }
                },
                None => rsx! {},
            }
        }
    }
}

/// The id of the button deleting the competition `key`.
fn delete_button(key: CompetitionKey) -> String {
    format!("delete-{key}")
}

/// Where the focus goes once `key` of `listings` is deleted: to the button deleting the
/// competition below it in the list, else the one above it, else to the name of a new one. By key,
/// as the list may still show the one deleted.
fn after_deletion(listings: &[Listing], key: CompetitionKey) -> Vec<String> {
    let position = listings.iter().position(|listing| listing.key == key);
    // shown the latest first
    let below = position.and_then(|position| position.checked_sub(1));
    let above = position.map(|position| position + 1);
    [below, above]
        .into_iter()
        .flatten()
        .filter_map(|neighbour| listings.get(neighbour))
        .map(|listing| format!("#{}", delete_button(listing.key)))
        .chain(["#competition-name".to_owned()])
        .collect()
}

/// Names the competition `key` `name`, and closes the dialog, or shows in it why not. Either way,
/// why the action before was refused is gone.
async fn rename(
    mut page: Page,
    key: CompetitionKey,
    name: String,
    mut asked: Signal<Option<Ask>>,
    mut changed: Signal<u32>,
    mut error: Signal<Option<Text>>,
) {
    page.error.set(None);
    let Some(storage) = page.storage.peek().clone() else {
        return;
    };
    match storage.rename(key, &name).await {
        Ok(()) => {
            asked.set(None);
            changed += 1;
            // a tab that has it open shows the new name
            tell_saved(key);
        }
        Err(why) => error.set(Some(
            Text::new("error-not-saved").with_detail(why.to_string()),
        )),
    }
}

/// Deletes the competition `key` of `listings`, unless another tab has it open, and closes the
/// dialog, or shows in it why not. Either way, why the action before was refused is gone.
async fn delete(
    mut page: Page,
    key: CompetitionKey,
    listings: Vec<Listing>,
    mut asked: Signal<Option<Ask>>,
    mut changed: Signal<u32>,
    mut error: Signal<Option<Text>>,
) {
    page.error.set(None);
    let Some(storage) = page.storage.peek().clone() else {
        return;
    };
    // held while deleting, so that no tab opens it meanwhile
    let Some(lock) = lock::try_lock(&lock_name(key)).await else {
        error.set(Some(Text::new("error-competition-open-elsewhere")));
        return;
    };
    let deleted = storage.delete(key).await;
    drop(lock);
    match deleted {
        Ok(()) => {
            asked.set(None);
            changed += 1;
            // the button deleting it goes with it
            let after = after_deletion(&listings, key);
            focus_later(&after.iter().map(String::as_str).collect::<Vec<_>>());
            tell_saved(key);
        }
        Err(why) => error.set(Some(
            Text::new("error-not-deleted").with_detail(why.to_string()),
        )),
    }
}

/// What the list says of how far a competition is, e.g. "Round 3 · 2 matches open".
fn progress_text(tr: &Translator, progress: &Progress) -> String {
    match progress {
        Progress::Setup { entrants } => t!(tr, "progress-setup", entrants = *entrants),
        Progress::Playing { round, open: 0 } => t!(tr, "progress-to-pair", round = round.get()),
        Progress::Playing { round, open } => {
            t!(tr, "progress-playing", round = round.get(), open = *open)
        }
        Progress::Finished => tr.get("progress-finished"),
        Progress::Won { winners } => t!(
            tr,
            "progress-won",
            winners = winners_text(tr, winners).as_str()
        ),
    }
}

/// Imports the competition of `file`, named after the file unless it says its name, and opens it;
/// why the action before was refused is gone.
async fn import(mut page: Page, file: FileData) {
    page.error.set(None);
    let text = match file.read_string().await {
        Ok(text) => text,
        Err(error) => {
            page.error.set(Some(
                Text::new("error-file-not-read").with_detail(error.to_string()),
            ));
            return;
        }
    };
    let name = file.name();
    let name = name.strip_suffix(".json").unwrap_or(&name);
    let Some(storage) = page.storage.peek().clone() else {
        return;
    };
    // so that a copy of one stored is told apart from it
    let stored = match storage.list().await {
        Ok(stored) => stored,
        Err(error) => {
            page.error.set(Some(
                Text::new("error-competitions-unreadable").with_detail(error.to_string()),
            ));
            return;
        }
    };
    match Session::import(&text, name, &stored) {
        Ok(session) => store(page, session, OpenedAs::Imported),
        Err(error) => page.error.set(Some(error.text())),
    }
}

/// Stores the competition of `session`, which has nothing saved yet, and opens it as `opened`.
fn store(mut page: Page, mut session: Session, opened: OpenedAs) {
    let Some(storage) = page.storage.peek().clone() else {
        return;
    };
    spawn(async move {
        match session.save(&storage).await {
            Ok(()) => {
                tell_saved(session.key());
                page.opened.set(Some(opened));
                open(Some(session.key()));
            }
            Err(error) => page.error.set(Some(
                Text::new("error-not-saved").with_detail(error.to_string()),
            )),
        }
    });
}

/// Has the browser download the file of the competition `key` as it is stored, whether or not it
/// still loads.
pub fn export_stored(mut page: Page, key: CompetitionKey) {
    page.error.set(None);
    let Some(storage) = page.storage.peek().clone() else {
        return;
    };
    spawn(async move {
        match storage.read(key).await {
            Ok(Some(stored)) => download(page, &stored.name, &stored.export()),
            Ok(None) => page
                .error
                .set(Some(Text::new("error-competition-not-found"))),
            Err(error) => page.error.set(Some(
                Text::new("error-competition-unreadable").with_detail(error.to_string()),
            )),
        }
    });
}
