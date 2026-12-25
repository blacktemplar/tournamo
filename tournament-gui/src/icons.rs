//! The icons of the buttons and links, drawn in the colour of their text unless they say
//! otherwise. They are hidden from screen readers: the button's or link's text names what it does.

use dioxus::prelude::*;

/// Forward, to what comes next, e.g. the phase a row of the standings goes on to.
#[component]
pub fn ArrowRight() -> Element {
    rsx! {
        Icon {
            path { d: "M5 12h14" }
            path { d: "m12 5 7 7-7 7" }
        }
    }
}

/// Not started yet: an empty circle.
#[component]
pub fn Circle() -> Element {
    rsx! {
        Icon { circle { cx: "12", cy: "12", r: "9" } }
    }
}

/// Under way: a circle half filled.
#[component]
pub fn HalfCircle() -> Element {
    rsx! {
        Icon {
            circle { cx: "12", cy: "12", r: "9" }
            path { d: "M12 3a9 9 0 0 1 0 18z", fill: "currentColor" }
        }
    }
}

/// Done: a check mark.
#[component]
pub fn Check() -> Element {
    rsx! {
        Icon { path { d: "M20 6 9 17l-5-5" } }
    }
}

/// To copy, e.g. a table as text: two sheets, one over the other.
#[component]
pub fn Copy() -> Element {
    rsx! {
        Icon {
            rect {
                width: "14",
                height: "14",
                x: "8",
                y: "8",
                rx: "2",
                ry: "2",
            }
            path { d: "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" }
        }
    }
}

/// Something to add, e.g. a phase.
#[component]
pub fn Plus() -> Element {
    rsx! {
        Icon {
            path { d: "M5 12h14" }
            path { d: "M12 5v14" }
        }
    }
}

/// Back, or the one before.
#[component]
pub fn ChevronLeft() -> Element {
    rsx! {
        Icon { path { d: "m15 18-6-6 6-6" } }
    }
}

/// What opens below, or closes again.
#[component]
pub fn ChevronDown() -> Element {
    rsx! {
        Icon { path { d: "m6 9 6 6 6-6" } }
    }
}

/// Moving up, to before the one above.
#[component]
pub fn ArrowUp() -> Element {
    rsx! {
        Icon {
            path { d: "m5 12 7-7 7 7" }
            path { d: "M12 19V5" }
        }
    }
}

/// Moving down, to after the one below.
#[component]
pub fn ArrowDown() -> Element {
    rsx! {
        Icon {
            path { d: "M12 5v14" }
            path { d: "m19 12-7 7-7-7" }
        }
    }
}

/// The one after.
#[component]
pub fn ChevronRight() -> Element {
    rsx! {
        Icon { path { d: "m9 18 6-6-6-6" } }
    }
}

#[component]
pub fn Undo() -> Element {
    rsx! {
        Icon {
            path { d: "M9 14 4 9l5-5" }
            path { d: "M4 9h10.5a5.5 5.5 0 0 1 0 11H11" }
        }
    }
}

#[component]
pub fn Redo() -> Element {
    rsx! {
        Icon {
            path { d: "m15 14 5-5-5-5" }
            path { d: "M20 9H9.5a5.5 5.5 0 0 0 0 11H13" }
        }
    }
}

#[component]
pub fn Export() -> Element {
    rsx! {
        Icon {
            path { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" }
            path { d: "m7 10 5 5 5-5" }
            path { d: "M12 15V3" }
        }
    }
}

/// Renaming.
#[component]
pub fn Pencil() -> Element {
    rsx! {
        Icon {
            path { d: "M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z" }
            path { d: "m15 5 4 4" }
        }
    }
}

/// More actions, in a menu.
#[component]
pub fn Ellipsis() -> Element {
    rsx! {
        Icon {
            circle { cx: "5", cy: "12", r: "1" }
            circle { cx: "12", cy: "12", r: "1" }
            circle { cx: "19", cy: "12", r: "1" }
        }
    }
}

/// Deleting.
#[component]
pub fn Trash() -> Element {
    rsx! {
        Icon {
            path { d: "M3 6h18" }
            path { d: "M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" }
            path { d: "M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" }
        }
    }
}

/// A competition won.
#[component]
pub fn Trophy() -> Element {
    rsx! {
        Icon {
            path { d: "M10 14.66v1.626a2 2 0 0 1-.976 1.696A5 5 0 0 0 7 21.978" }
            path { d: "M14 14.66v1.626a2 2 0 0 0 .976 1.696A5 5 0 0 1 17 21.978" }
            path { d: "M18 9h1.5a1 1 0 0 0 0-5H18" }
            path { d: "M4 22h16" }
            path { d: "M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z" }
            path { d: "M6 9H4.5a1 1 0 0 1 0-5H6" }
        }
    }
}

/// What is said about something.
#[component]
pub fn Info() -> Element {
    rsx! {
        Icon {
            circle { cx: "12", cy: "12", r: "10" }
            path { d: "M12 16v-4" }
            path { d: "M12 8h.01" }
        }
    }
}

/// The help.
#[component]
pub fn Help() -> Element {
    rsx! {
        Icon {
            circle { cx: "12", cy: "12", r: "10" }
            path { d: "M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3" }
            path { d: "M12 17h.01" }
        }
    }
}

/// The manual.
#[component]
pub fn Book() -> Element {
    rsx! {
        Icon {
            path { d: "M12 7v14" }
            path {
                d: concat!(
                    "M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5",
                    "a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
                ),
            }
        }
    }
}

/// GitHub, where the source code is.
#[component]
pub fn GitHub() -> Element {
    rsx! {
        Icon {
            path {
                d: concat!(
                    "M15 22v-4a4.8 4.8 0 0 0-1-3.5c3 0 6-2 6-5.5.08-1.25-.27-2.48-1-3.5",
                    ".28-1.15.28-2.35 0-3.5 0 0-1 0-3 1.5-2.64-.5-5.36-.5-8 0C6 2 5 2 5 2",
                    "c-.3 1.15-.3 2.35 0 3.5A5.403 5.403 0 0 0 4 9c0 3.5 3 5.5 6 5.5",
                    "-.39.49-.68 1.05-.85 1.65-.17.6-.22 1.23-.15 1.85v4",
                ),
            }
            path { d: "M9 18c-4.51 2-5-2-7-2" }
        }
    }
}

/// The language: a globe.
#[component]
pub fn Globe() -> Element {
    rsx! {
        Icon {
            circle { cx: "12", cy: "12", r: "10" }
            path { d: "M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" }
            path { d: "M2 12h20" }
        }
    }
}

/// Light colours: a sun.
#[component]
pub fn Sun() -> Element {
    rsx! {
        Icon {
            circle { cx: "12", cy: "12", r: "4" }
            path { d: "M12 2v2" }
            path { d: "M12 20v2" }
            path { d: "m4.93 4.93 1.41 1.41" }
            path { d: "m17.66 17.66 1.41 1.41" }
            path { d: "M2 12h2" }
            path { d: "M20 12h2" }
            path { d: "m6.34 17.66-1.41 1.41" }
            path { d: "m19.07 4.93-1.41 1.41" }
        }
    }
}

/// Dark colours: a moon.
#[component]
pub fn Moon() -> Element {
    rsx! {
        Icon {
            path { d: "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" }
        }
    }
}

/// The colours of the system: a screen.
#[component]
pub fn Monitor() -> Element {
    rsx! {
        Icon {
            rect {
                x: "2",
                y: "3",
                width: "20",
                height: "14",
                rx: "2",
            }
            path { d: "M8 21h8" }
            path { d: "M12 17v4" }
        }
    }
}

/// The overview of a competition: a house.
#[component]
pub fn Home() -> Element {
    rsx! {
        Icon {
            path { d: "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" }
            path {
                d: concat!(
                    "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999",
                    "A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
                ),
            }
        }
    }
}

/// The entrants: people.
#[component]
pub fn Users() -> Element {
    rsx! {
        Icon {
            path { d: "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" }
            circle { cx: "9", cy: "7", r: "4" }
            path { d: "M22 21v-2a4 4 0 0 0-3-3.87" }
            path { d: "M16 3.13a4 4 0 0 1 0 7.75" }
        }
    }
}

/// The phases: layers one on the other.
#[component]
pub fn Layers() -> Element {
    rsx! {
        Icon {
            path {
                d: concat!(
                    "m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91",
                    "a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z",
                ),
            }
            path { d: "m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65" }
            path { d: "m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65" }
        }
    }
}

/// The matches: a list.
#[component]
pub fn List() -> Element {
    rsx! {
        Icon {
            path { d: "M8 6h13" }
            path { d: "M8 12h13" }
            path { d: "M8 18h13" }
            path { d: "M3 6h.01" }
            path { d: "M3 12h.01" }
            path { d: "M3 18h.01" }
        }
    }
}

/// The side of a match that has a role of its own, e.g. white in chess, if `first`, or else the
/// other one: a light square and a dark one, in these colours whatever that of the text.
#[component]
pub fn RoleOfSide(first: bool) -> Element {
    rsx! {
        svg {
            class: "role-mark",
            class: if first { "first" } else { "second" },
            view_box: "0 0 12 12",
            "aria-hidden": "true",
            rect {
                x: "1",
                y: "1",
                width: "10",
                height: "10",
                rx: "1.5",
            }
        }
    }
}

/// A square icon of 24 units drawn by the strokes of `children`.
#[component]
fn Icon(children: Element) -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            {children}
        }
    }
}
