//! Moving the focus once the page shows a change that moved or removed what had it.

use std::rc::Rc;

use dioxus::prelude::*;
use wasm_bindgen::JsCast as _;

/// Moves the focus, once the page shows what was just changed, to the first element that
/// `selectors` find, if any, e.g. to the button of the next item after one removed.
pub fn focus_later(selectors: &[&str]) {
    move_focus_later(selectors, Unless::Never);
}

/// Moves the focus like [`focus_later`], unless it moved meanwhile from where it is now (other
/// than to the page's body, where it falls when what had it is removed), e.g. into a field of the
/// screen just shown, where the operator started typing.
pub fn focus_later_unless_moved(selectors: &[&str]) {
    move_focus_later(selectors, Unless::Moved);
}

/// Moves the focus like [`focus_later`] only if it is then nowhere, on the page's body, e.g. once
/// a screen replaced the one that had it, unless the screen put it somewhere itself.
pub fn focus_later_if_lost(selectors: &[&str]) {
    move_focus_later(selectors, Unless::Placed);
}

/// When [`move_focus_later`] leaves the focus where it is.
#[derive(Clone, Copy)]
enum Unless {
    Never,
    /// It moved from where it was, other than to the page's body.
    Moved,
    /// It is on an element other than the page's body.
    Placed,
}

/// Makes `/` focus the entry of results wherever the page shows one, unless what has the focus
/// takes text or is in a dialog: where the entry is folded, its button opens it, which focuses it.
pub fn use_result_entry_shortcut() {
    use_hook(|| {
        _ = document::eval(
            r#"
            document.addEventListener("keydown", (event) => {
                if (event.key !== "/" || event.ctrlKey || event.metaKey || event.altKey) return;
                const taking = "input, textarea, select, [contenteditable], [role=dialog]";
                if (event.target instanceof Element && event.target.closest(taking)) return;
                const entry = document.getElementById("result-entry");
                if (!entry || entry.disabled) return;
                event.preventDefault();
                if (entry.checkVisibility()) {
                    entry.focus();
                } else {
                    document.getElementById("result-entry-toggle")?.click();
                }
            });
            "#,
        );
    });
}

fn move_focus_later(selectors: &[&str], unless: Unless) {
    // ids and classes of the page, with nothing a JavaScript string would read otherwise than Rust
    let selectors = format!("{selectors:?}");
    let (unless_moved, unless_placed) = match unless {
        Unless::Never => (false, false),
        Unless::Moved => (true, false),
        Unless::Placed => (false, true),
    };
    // the second frame is after the page rendered the change, which it does in the first
    _ = document::eval(&format!(
        r#"
        {{
            const before = document.activeElement;
            requestAnimationFrame(() => requestAnimationFrame(() => {{
                const now = document.activeElement;
                const placed = now !== null && now !== document.body;
                if ({unless_moved} && now !== before && placed) {{
                    return;
                }}
                if ({unless_placed} && placed) {{
                    return;
                }}
                for (const selector of {selectors}) {{
                    const element = document.querySelector(selector);
                    if (element) {{
                        element.focus();
                        break;
                    }}
                }}
            }}));
        }}
        "#
    ));
}

/// Focuses the element mounted with the handler it returns whenever `focus` asks for `target`,
/// and then asks for nothing.
pub fn use_focus<T: Copy + PartialEq + 'static>(
    mut focus: Signal<Option<T>>,
    target: T,
) -> impl FnMut(MountedEvent) {
    let mut element = use_signal(|| None::<Rc<MountedData>>);
    use_effect(move || {
        if focus() == Some(target)
            && let Some(element) = element()
        {
            focus.set(None);
            if let Some(element) = element
                .downcast::<web_sys::Element>()
                .and_then(|element| element.dyn_ref::<web_sys::HtmlElement>())
            {
                focus_in_sight(element);
            }
        }
    });
    move |event: MountedEvent| element.set(Some(event.data()))
}

/// Focuses `element`, scrolling only as far as it takes to show it, in either direction, e.g. not
/// sideways in a bracket whose next match is in sight already.
fn focus_in_sight(element: &web_sys::HtmlElement) {
    let options = web_sys::FocusOptions::new();
    options.set_prevent_scroll(true);
    // fails only if the element cannot take the focus
    _ = element.focus_with_options(&options);
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    options.set_inline(web_sys::ScrollLogicalPosition::Nearest);
    element.scroll_into_view_with_scroll_into_view_options(&options);
}

/// Asks for `target` to get the focus, see [`use_focus`].
pub fn move_focus<T: 'static>(mut focus: Signal<Option<T>>, target: T) {
    focus.set(Some(target));
}
