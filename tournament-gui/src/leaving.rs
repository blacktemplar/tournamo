//! Leaving a screen that holds changes not saved: the page goes back to it and has it ask, and once
//! that is answered goes on to where the operator was going.
//!
//! A screen is left by a change of the URL, which the page notices only once it happened. So the
//! entries of the history are numbered in their state, which says how many steps away the entry
//! the URL is at now is, whether by a link, which adds one, or by going back: as many steps the
//! other way are the way back, and the same steps again the way on, which leaves the history as
//! it was.

use dioxus::prelude::*;
use wasm_bindgen::JsValue;

/// The number the entry of the history the page is loaded at has, read before anything else writes
/// its state, as dioxus does.
#[derive(Clone, Copy)]
pub struct LoadedAt(i32);

impl LoadedAt {
    /// The number of the entry the browser is at: 0 for one without, e.g. a new tab's.
    pub fn now() -> Self {
        Self(number().unwrap_or_default())
    }
}

/// How the operator leaves what holds the changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// By closing it, on the same screen.
    Closing,
    /// By this many steps through the history, back if negative.
    Steps(i32),
}

/// Whether the screen shown holds changes that are not saved, and the question whether to leave
/// it.
#[derive(Clone, Copy)]
pub struct Leaving {
    unsaved: Signal<bool>,
    asked: Signal<Option<Way>>,
    /// The number of the entry of the history whose screen the page shows.
    entry: Signal<i32>,
    /// Whether the page is on its way back to that entry.
    returning: Signal<bool>,
}

impl Leaving {
    /// Of a page loaded at the entry `loaded`; kept as long as the scope this is made in.
    pub fn new(loaded: LoadedAt) -> Self {
        set_number(loaded.0);
        Self {
            unsaved: Signal::new(false),
            asked: Signal::new(None),
            entry: Signal::new(loaded.0),
            returning: Signal::new(false),
        }
    }

    /// Whether the screen shown holds changes that are not saved.
    pub fn unsaved(&self) -> bool {
        *self.unsaved.read()
    }

    /// Notes whether the screen shown holds changes that are not saved; while it does, the browser
    /// asks before it closes or reloads the page.
    pub fn set_unsaved(mut self, unsaved: bool) {
        if *self.unsaved.peek() == unsaved {
            return;
        }
        self.unsaved.set(unsaved);
        if let Some(window) = web_sys::window() {
            let ask =
                unsaved.then(|| js_sys::Function::new_with_args("event", "event.preventDefault()"));
            window.set_onbeforeunload(ask.as_ref());
        }
    }

    /// How the operator was leaving when asked, while the question is open.
    pub fn asked(&self) -> Option<Way> {
        *self.asked.read()
    }

    /// Asks whether to leave by `way`, unless it asks already.
    pub fn ask(mut self, way: Way) {
        if self.asked.peek().is_none() {
            self.asked.set(Some(way));
        }
    }

    /// Stays: the question closes.
    pub fn stay(mut self) {
        if self.asked.peek().is_some() {
            self.asked.set(None);
        }
    }

    /// Leaves by the way asked about, the changes saved or discarded by now, and returns it.
    pub fn leave(mut self) -> Option<Way> {
        let way = self.asked.take();
        self.set_unsaved(false);
        if let Some(Way::Steps(steps)) = way {
            go(steps);
        }
        way
    }

    /// How many steps the URL is from the entry whose screen is shown, once it changed: 0 where
    /// the page [went back](Self::go_back) to it.
    pub fn steps(mut self) -> i32 {
        let shown = *self.entry.peek();
        let now = number().unwrap_or_else(|| {
            // a new entry, by a link, unless the page went back: a browser may forget the number of
            // the entry shown when a link to it is followed
            let now = if *self.returning.peek() {
                shown
            } else {
                shown + 1
            };
            set_number(now);
            now
        });
        if now == shown {
            self.returning.set(false);
        }
        now - shown
    }

    /// Goes back to the entry whose screen is shown, which the URL is `steps` from.
    pub fn go_back(mut self, steps: i32) {
        self.returning.set(true);
        go(-steps);
    }

    /// Notes that the page shows the screen of the entry the URL is at, `steps` from that shown
    /// before.
    pub fn follow(mut self, steps: i32) {
        self.entry += steps;
    }
}

fn history() -> Option<web_sys::History> {
    web_sys::window()?.history().ok()
}

/// The number of the entry of the history the browser is at, if it has one.
fn number() -> Option<i32> {
    // the state is a number only where `set_number` wrote it
    Some(history()?.state().ok()?.as_f64()? as i32)
}

/// Numbers the entry of the history the browser is at.
fn set_number(number: i32) {
    if let Some(history) = history() {
        _ = history.replace_state(&JsValue::from(number), "");
    }
}

/// Goes `steps` through the history, which the page follows as any change of the URL.
fn go(steps: i32) {
    if let Some(history) = history() {
        _ = history.go_with_delta(steps);
    }
}
