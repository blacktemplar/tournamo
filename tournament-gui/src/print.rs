//! What only a printed page shows: the heading naming what is printed, and when.

use dioxus::prelude::*;

use crate::{Page, Shown};

/// The heading of a printed page, whose bars are left out: the competition, the place of it and
/// the view `shown`, and the time of printing (see [`use_time_of_printing`]). Not shown on screen.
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

/// Makes a printed page say in its [`PrintHeading`] when it is printed, date and time as the
/// page's language writes them.
pub fn use_time_of_printing() {
    // written by the listener itself: the browser takes the page as it is right after it, before
    // a change of a signal would be rendered
    use_hook(|| {
        _ = document::eval(
            r#"
            window.addEventListener("beforeprint", () => {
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
