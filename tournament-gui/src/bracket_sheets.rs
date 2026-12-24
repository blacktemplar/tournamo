//! The sheets a bracket is printed on, split by [`tournament_app::bracket_sheets`].
//!
//! They are made as the page is about to be printed, of copies of the bracket shown, and removed
//! again after. The paper is chosen only after that, so there are those of upright and of sideways
//! paper, of which print.css shows one.

use dioxus::prelude::*;
use tournament_app::{
    bracket_sheets::{Column, Paper, Part, Piece, split},
    i18n::Translator,
};
use wasm_bindgen::{JsCast as _, JsValue, closure::Closure};
use web_sys::{Document, Element, NodeList};

use crate::i18n::t;

/// The room on A4 within the margins browsers leave, in CSS pixels, below the heading of the page
/// (print.rs), upright and sideways; a sheet of smaller paper is scaled down to it (print.css).
const PAPERS: [(&str, Paper); 2] = [
    ("upright", paper(716.0, 1046.0)),
    ("sideways", paper(1046.0, 716.0)),
];

/// The height of the heading of a sheet (bracket.css).
const SHEET_HEADING: f64 = 44.0;

/// From three quarters down a column to what is drawn below it (`.below` in bracket.css).
const TO_BELOW: f64 = 36.0;

const fn paper(width: f64, height: f64) -> Paper {
    Paper {
        width,
        height,
        heading: 120.0,
    }
}

/// Prints the brackets shown split over sheets, headed in the language of `translator`.
pub fn use_bracket_sheets(translator: Signal<Translator>) {
    use_hook(|| {
        // by the listener itself: the browser takes the page as it is right after it
        listen("beforeprint", move |document| {
            remove_sheets(document)?;
            lay_out(document, &translator.peek())
        });
        listen("afterprint", remove_sheets);
    });
}

/// Calls `listener` on every `event` of the window from now on.
fn listen(event: &str, listener: impl Fn(&Document) -> Result<(), JsValue> + 'static) {
    let window = web_sys::window().expect("the page runs in a window");
    let document = window.document().expect("the window shows a page");
    // what it throws the browser logs, and prints the bracket as on screen
    let listener = Closure::<dyn Fn() -> Result<(), JsValue>>::new(move || listener(&document))
        .into_js_value();
    window
        .add_event_listener_with_callback(event, listener.unchecked_ref())
        .expect("a window takes listeners");
}

fn remove_sheets(document: &Document) -> Result<(), JsValue> {
    for sheets in elements(&document.query_selector_all(".bracket-sheets")?) {
        sheets.set_text_content(None);
    }
    Ok(())
}

/// A part of a bracket shown, to be split over sheets.
struct Drawn {
    /// What the sheets are headed with before their rounds, e.g. the group and "Losers bracket".
    names: Vec<String>,
    columns: Vec<Element>,
}

fn lay_out(document: &Document, translator: &Translator) -> Result<(), JsValue> {
    // of each bracket where its sheets go and its parts, and their sizes
    let mut brackets = Vec::new();
    let mut sizes = Vec::new();
    for sheets in elements(&document.query_selector_all(".bracket-sheets")?) {
        let Some(bracket) = sheets.previous_element_sibling() else {
            continue;
        };
        // another view is shown
        if bracket.client_width() > 0 {
            let (parts, size) = measure(&bracket, &sheets)?;
            brackets.push((sheets, parts));
            sizes.push(size);
        }
    }
    for (class, paper) in PAPERS {
        let plan = split(&sizes, paper);
        for (index, (sheets, parts)) in brackets.iter().enumerate() {
            let laid_out = element(document, "div", class)?;
            let style = format!("--scale: {}; --heading: {}px", plan.scale, paper.heading);
            laid_out.set_attribute("style", &style)?;
            for piece in plan.pieces.iter().filter(|piece| piece.bracket == index) {
                let sheet = parts[piece.part].sheet(document, piece, translator)?;
                laid_out.append_child(&sheet)?;
            }
            sheets.append_child(&laid_out)?;
        }
    }
    for (sheets, _) in &brackets {
        if let Some(measured) = sheets.query_selector(".measured")? {
            measured.remove();
        }
    }
    Ok(())
}

/// The parts of `bracket` and their sizes, measured on a copy in `sheets` without what is not
/// printed.
fn measure(bracket: &Element, sheets: &Element) -> Result<(Vec<Drawn>, Vec<Part>), JsValue> {
    let copy: Element = bracket.clone_node_with_deep(true)?.unchecked_into();
    copy.set_class_name("measured");
    for button in elements(&copy.query_selector_all("button:not(.side, .pairing-entry)")?) {
        button.remove();
    }
    for named in elements(&copy.query_selector_all("[id]")?) {
        named.remove_attribute("id")?;
    }
    sheets.append_child(&copy)?;

    let mut parts = Vec::new();
    let mut sizes = Vec::new();
    for section in elements(&copy.query_selector_all(".bracket-section")?) {
        let heading = section.query_selector(":scope > h3")?;
        let names: Vec<_> = sheets
            .get_attribute("data-heading")
            .into_iter()
            .chain(heading.and_then(|heading| heading.text_content()))
            .collect();
        let columns = elements(&section.query_selector_all(".bracket-column")?);
        let mut size = Part {
            above: SHEET_HEADING,
            gap: 0.0,
            columns: Vec::new(),
        };
        if let Some(stage) = section.query_selector(".bracket-stage")? {
            size.above += stage.get_bounding_client_rect().height();
        }
        if let [first, second, ..] = &columns[..] {
            size.gap =
                second.get_bounding_client_rect().left() - first.get_bounding_client_rect().right();
        }
        for column in &columns {
            size.columns.push(measure_column(column)?);
        }
        parts.push(Drawn { names, columns });
        sizes.push(size);
    }
    Ok((parts, sizes))
}

fn measure_column(column: &Element) -> Result<Column, JsValue> {
    let slots = elements(&column.query_selector_all(SLOTS)?);
    let mut row = 0.0_f64;
    for slot in &slots {
        // its height without the room its column gives it, which is that of a later round
        let mut height = 0.0;
        if let Some(pairing) = slot.query_selector(".pairing")? {
            height = pairing.get_bounding_client_rect().height();
        }
        row = row.max(height + SLOT_PADDING);
    }
    let below = column.query_selector(".below")?;
    Ok(Column {
        pairings: slots.len(),
        width: column.get_bounding_client_rect().width(),
        row,
        below: below.map_or(0.0, |below| {
            TO_BELOW + below.get_bounding_client_rect().height()
        }),
    })
}

/// The pairings of a column, without those of the stage below it.
const SLOTS: &str = ":scope > .bracket-slots > ol > li";

/// The padding of `.slot` above and below its pairing (bracket.css).
const SLOT_PADDING: f64 = 8.0;

impl Drawn {
    /// The sheet showing `piece`, or its share of one.
    fn sheet(
        &self,
        document: &Document,
        piece: &Piece,
        translator: &Translator,
    ) -> Result<Element, JsValue> {
        let sheet = element(document, "div", "bracket-sheet")?;
        if piece.new_sheet {
            sheet.class_list().add_1("new-sheet")?;
        }
        let style = format!("--width: {}px; --height: {}px", piece.width, piece.height);
        sheet.set_attribute("style", &style)?;

        let heading = self.heading(piece, translator)?;
        if !heading.is_empty() {
            let element = element(document, "h3", "")?;
            element.set_text_content(Some(&heading));
            sheet.append_child(&element)?;
        }

        let bracket = element(document, "div", "bracket")?;
        bracket.set_attribute("style", &format!("padding-bottom: {}px", piece.below))?;
        let last = piece.rows.len() - 1;
        for (index, rows) in piece.rows.iter().enumerate() {
            let column = &self.columns[piece.first_column + index];
            let column: Element = column.clone_node_with_deep(true)?.unchecked_into();
            for (row, slot) in elements(&column.query_selector_all(SLOTS)?)
                .iter()
                .enumerate()
            {
                if !rows.contains(&row) {
                    slot.remove();
                    continue;
                }
                // no line leads to another sheet
                let lines = slot.class_list();
                if index == 0 {
                    lines.remove_1("line-in")?;
                }
                if index == last {
                    lines.remove_3("line-straight", "line-down", "line-up")?;
                }
            }
            bracket.append_child(&column)?;
        }
        sheet.append_child(&bracket)?;
        Ok(sheet)
    }

    /// What `piece` is headed with: its names, and, where its part is split, its rounds and which
    /// of the sheets with these it is.
    fn heading(&self, piece: &Piece, translator: &Translator) -> Result<String, JsValue> {
        let mut texts = self.names.clone();
        if piece.rows.len() < self.columns.len() || piece.of > 1 {
            let stage = |column: usize| -> Result<_, JsValue> {
                let stage = self.columns[column].query_selector(".bracket-stage")?;
                Ok(stage
                    .and_then(|stage| stage.text_content())
                    .filter(|stage| !stage.is_empty()))
            };
            let first = stage(piece.first_column)?;
            let last = stage(piece.first_column + piece.rows.len() - 1)?;
            match (first, last) {
                (Some(first), Some(last)) if first != last => texts.push(t!(
                    translator,
                    "bracket-sheet-rounds",
                    first = first,
                    last = last,
                )),
                (stage, _) => texts.extend(stage),
            }
        }
        if piece.of > 1 {
            texts.push(t!(
                translator,
                "bracket-sheet-number",
                number = piece.number,
                count = piece.of,
            ));
        }
        Ok(texts.join(" · "))
    }
}

fn element(document: &Document, tag: &str, class: &str) -> Result<Element, JsValue> {
    let element = document.create_element(tag)?;
    element.set_class_name(class);
    Ok(element)
}

/// The elements in `list`, as `query_selector_all` finds them.
fn elements(list: &NodeList) -> Vec<Element> {
    (0..list.length())
        .filter_map(|index| list.item(index)?.dyn_into().ok())
        .collect()
}
