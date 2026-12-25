//! What only a printed page shows, the heading naming what is printed, and when, and what the page
//! notes as it is printed.

use dioxus::prelude::*;

use crate::{Page, Shown};

/// The heading of a printed page, whose bars are left out: the competition, the place of it and
/// the view `shown`, and the time of printing (see [`use_print_preparation`]). Not shown on screen.
#[component]
pub fn PrintHeading(shown: Shown) -> Element {
    let tr = use_context::<Page>().translator;
    let tr = tr.read();
    rsx! {
        div { class: "print-heading",
            h1 { "{shown.competition}" }
            p {
                "{shown.title}"
                if let Some(view) = &shown.view {
                    " · {view}"
                }
            }
            p { class: "print-time",
                {tr.get("printed-as-of")}
                " "
                // filled in as the page is printed
                span { id: "print-time" }
            }
        }
    }
}

/// Prepares the page as it is printed: its [`PrintHeading`] says when that is, date and time as the
/// page's language writes them, and each table notes the width it needs (`--needed-width`) and
/// that of the lines between its columns (`--lines`), which print.css scales it down by where the
/// paper is narrower.
pub fn use_print_preparation() {
    // written by the listener itself: the browser takes the page as it is right after it, before
    // a change of a signal would be rendered
    use_hook(|| {
        _ = document::eval(
            r#"
            window.addEventListener("beforeprint", () => {
                for (const table of document.querySelectorAll(".scroll > table")) {
                    // as shown it fills its card, however little it needs, and its headers hold
                    // buttons that are not printed
                    const buttons = table.querySelectorAll(".toggletip");
                    for (const button of buttons) button.style.display = "none";
                    table.style.width = "min-content";
                    const width = table.getBoundingClientRect().width;
                    table.style.width = "";
                    for (const button of buttons) button.style.display = "";
                    table.style.setProperty("--needed-width", `${Math.ceil(width)}px`);
                    table.style.setProperty("--lines", `${table.rows[0].cells.length}px`);
                }

                const time = document.getElementById("print-time");
                if (!time) return;
                const language = document.documentElement.lang;
                // the region the operator prefers of the language, e.g. "en-GB"
                const region = navigator.languages.find((tag) => tag.split("-")[0] === language);
                time.textContent = new Intl.DateTimeFormat(
                    region ?? language,
                    { dateStyle: "medium", timeStyle: "short" },
                ).format(new Date());
            });
            "#,
        );
    });
}
