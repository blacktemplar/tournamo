//! The parts of the manual (`manual/<language>/src/`) generated from the catalog: the settings of
//! every plugin, in each language, and the tables of the chapters on running a competition
//! assembled from the summaries of the pages of the formats. `generated_pages_are_up_to_date`
//! fails while they differ from what is generated; `cargo test -p tournament-app --test manual --
//! --ignored write` writes them anew.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use plugin_factory::{
    catalog::{AnyAxis, PluginEntry},
    config::{PluginConfig, Value},
    schema::{Field, FieldKind, Level, NumberRange},
};
use tournament_app::i18n::{Language, PluginText, Translator};
use tournament_engine::plugins::{
    draw::Draw, match_format::MatchFormat, metrics_calculator::MetricsCalculator,
    phase_format::PhaseFormat, ranker::SliceRanker, seeding::Seeding, teams::Teams,
    template::Template,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The directory of the manual.
fn manual() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../manual")
}

/// The directory of the manual's book in `language`.
fn book(language: Language) -> PathBuf {
    manual().join(language.tag())
}

/// Where the generated pages of a book are, below its `src/`.
const GENERATED: &str = "generated";

/// The plugins the manual describes: every one the catalog offers, of every axis.
fn plugins() -> Vec<&'static PluginEntry> {
    [
        AnyAxis::of::<dyn PhaseFormat>(),
        AnyAxis::of::<dyn Template>(),
        AnyAxis::of::<dyn MatchFormat>(),
        AnyAxis::of::<dyn Teams>(),
        AnyAxis::of::<dyn Draw>(),
        AnyAxis::of::<dyn Seeding>(),
        AnyAxis::of::<dyn SliceRanker>(),
        AnyAxis::of::<dyn MetricsCalculator>(),
    ]
    .iter()
    .flat_map(AnyAxis::entries)
    .collect()
}

/// The anchor of `entry` in the manual, which its settings start with, the same in every
/// language, e.g. `tournament_engine-round_robin`: the GUI's help links to it.
fn anchor(entry: &PluginEntry) -> String {
    entry.unversioned_id().replace("::", "-")
}

/// The file of the settings of `entry`, below `src/`, e.g.
/// `generated/settings/tournament_engine-round_robin.md`.
fn settings_file(entry: &PluginEntry) -> String {
    format!("{GENERATED}/settings/{}.md", anchor(entry))
}

/// The page of the format `entry`, below `src/`, e.g. `reference/formats/round-robin.md`: the
/// last part of its id, `_` as `-`, which the GUI's help links to.
fn format_page(entry: &PluginEntry) -> String {
    let name = entry.unversioned_id().rsplit("::").next().unwrap();
    format!("{FORMATS}/{}.md", name.replace('_', "-"))
}

/// What the generated pages say besides what the catalog says, in `language`.
struct Words {
    no_settings: &'static str,
    setting: &'static str,
    shown_from: &'static str,
    default: &'static str,
    meaning: &'static str,
    levels: [&'static str; 3],
    yes: &'static str,
    no: &'static str,
    nothing: &'static str,
    whole_number: &'static str,
    number: &'static str,
    from: &'static str,
    /// "from" where an upper bound follows.
    from_to: &'static str,
    up_to: &'static str,
    multiple_of: &'static str,
    format: &'static str,
}

impl Words {
    fn of(language: Language) -> Self {
        match language {
            Language::English => Self {
                no_settings: "This has no settings.",
                setting: "Setting",
                shown_from: "Shown from",
                default: "Default",
                meaning: "What it means",
                levels: ["Basic", "Advanced", "Expert"],
                yes: "yes",
                no: "no",
                nothing: "none",
                whole_number: "a whole number",
                number: "a number",
                from: "from",
                from_to: "from",
                up_to: "up to",
                multiple_of: "a multiple of",
                format: "Format",
            },
            Language::German => Self {
                no_settings: "Dafür gibt es keine Einstellungen.",
                setting: "Einstellung",
                shown_from: "Angezeigt ab",
                default: "Vorgabe",
                meaning: "Bedeutung",
                levels: ["Einfach", "Fortgeschritten", "Experte"],
                yes: "ja",
                no: "nein",
                nothing: "keine",
                whole_number: "eine ganze Zahl",
                number: "eine Zahl",
                from: "ab",
                from_to: "von",
                up_to: "bis",
                multiple_of: "ein Vielfaches von",
                format: "Format",
            },
        }
    }

    fn level(&self, level: Level) -> &'static str {
        match level {
            Level::Basic => self.levels[0],
            Level::Advanced => self.levels[1],
            Level::Expert => self.levels[2],
        }
    }
}

/// The table of the settings of `entry` in the language of `tr`, after its anchor.
fn settings(entry: &PluginEntry, tr: &Translator) -> String {
    let words = Words::of(tr.language());
    let schema = entry.schema();
    let anchor = format!("<a id=\"{}\"></a>\n\n", anchor(entry));
    if schema.fields().is_empty() {
        return format!("{anchor}*{}*\n", words.no_settings);
    }
    let mut table = format!(
        "{anchor}| {} | {} | {} | {} |\n|---|---|---|---|\n",
        words.setting, words.shown_from, words.default, words.meaning
    );
    for field in schema.fields() {
        let label = tr.plugin(entry.id(), PluginText::Field(field.name()), field.label());
        let description = field
            .description()
            .map(|english| {
                tr.plugin(
                    entry.id(),
                    PluginText::FieldDescription(field.name()),
                    english,
                )
            })
            .unwrap_or_default();
        let range = field.kind().range().map(|range| self::range(range, tr));
        let meaning = [Some(description), range]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .map(|part| capitalized(&part))
            .collect::<Vec<_>>()
            .join(". ");
        let default = field
            .default_value()
            .map_or_else(String::new, |value| answer(entry, field, value, tr));
        table.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            cell(&capitalized(&label)),
            words.level(field.level()),
            cell(&default),
            cell(&if meaning.is_empty() {
                meaning
            } else {
                format!("{meaning}.")
            }),
        ));
    }
    table
}

/// `value` answering `field` of the plugin `entry`, as the language of `tr` says it: no answer
/// as the field says what that means, if it does.
fn answer(entry: &PluginEntry, field: &Field, value: &Value, tr: &Translator) -> String {
    let words = Words::of(tr.language());
    match value {
        Value::Null => field.none().map_or_else(
            || words.nothing.to_owned(),
            |none| tr.plugin(entry.id(), PluginText::FieldNone(field.name()), none),
        ),
        Value::Bool(true) => words.yes.to_owned(),
        Value::Bool(false) => words.no.to_owned(),
        Value::Number(number) => tr.number(number.as_f64().expect("a finite number")),
        Value::Array(answers) if answers.is_empty() => words.nothing.to_owned(),
        Value::Array(answers) => answers
            .iter()
            .map(|answer| answer_of(field.kind(), answer, tr))
            .collect::<Vec<_>>()
            .join(", "),
        _ => answer_of(field.kind(), value, tr),
    }
}

/// `value`, a plugin answering a field of `kind`, by its label in the language of `tr`.
fn answer_of(kind: &FieldKind, value: &Value, tr: &Translator) -> String {
    let config = PluginConfig::from_answer(value).expect("a plugin answers the field");
    let axis = kind.axis().expect("a field of plugins");
    let entry = axis
        .entry(config.plugin())
        .expect("a plugin of the catalog");
    tr.plugin(entry.id(), PluginText::Label, entry.label())
}

/// What numbers `range` takes, as the language of `tr` says it, e.g. "a whole number from 1".
#[expect(
    clippy::cast_precision_loss,
    reason = "a bound an operator reads is far below 2^52"
)]
fn range(range: NumberRange, tr: &Translator) -> String {
    let words = Words::of(tr.language());
    let (kind, min, max, multiple) = match range {
        NumberRange::Integer(range) => (
            words.whole_number,
            range.stated_min().map(|min| min as f64),
            range.stated_max().map(|max| max as f64),
            Some(range.multiple_of() as f64).filter(|multiple| *multiple != 1.0),
        ),
        NumberRange::Decimal(range) => {
            (words.number, range.min(), range.max(), range.multiple_of())
        }
    };
    let mut said = kind.to_owned();
    if let Some(min) = min {
        let from = if max.is_some() {
            words.from_to
        } else {
            words.from
        };
        said.push_str(&format!(" {from} {}", tr.number(min)));
    }
    if let Some(max) = max {
        said.push_str(&format!(" {} {}", words.up_to, tr.number(max)));
    }
    if let Some(multiple) = multiple {
        said = format!("{said}, {} {}", words.multiple_of, tr.number(multiple));
    }
    said
}

/// `text` with its first letter in upper case.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// `text` fit for a cell of a table: no line breaks, no `|` taken for the next cell, and without
/// the marks isolating the values of variables.
fn cell(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
        .replace('\n', " ")
        .replace('|', "\\|")
}

/// The overviews assembled from the pages of the formats: the file below `src/` and the label of
/// the summary in each language, which a page of a format starts a paragraph with, e.g.
/// `**Late entrants:**`.
const OVERVIEWS: [(&str, [&str; 2]); 3] = [
    ("absences", ["Absences", "Abwesenheiten"]),
    ("withdrawals", ["Withdrawals", "Rückzüge"]),
    ("late-entrants", ["Late entrants", "Nachzügler"]),
];

/// The directory of the pages of the formats, below `src/`.
const FORMATS: &str = "reference/formats";

/// The overview of the summaries labelled `label` of the pages of the formats of the book in
/// `language`, as read from `pages` (by file below `src/`): a table of each format by its title,
/// linked from a page of `running/`, and its summary.
fn overview(label: &str, language: Language, pages: &BTreeMap<String, String>) -> String {
    let words = Words::of(language);
    let marker = format!("**{label}:**");
    let mut rows = Vec::new();
    for (file, page) in pages.range(format!("{FORMATS}/")..) {
        if !file.starts_with(&format!("{FORMATS}/")) {
            break;
        }
        let Some(title) = page.lines().find_map(|line| line.strip_prefix("# ")) else {
            continue;
        };
        let summary = page
            .lines()
            .find_map(|line| line.strip_prefix(&marker))
            .unwrap_or_else(|| panic!("{file} of the {language:?} manual has no {marker}"));
        rows.push((
            title.to_owned(),
            format!("| [{title}](../{file}) | {} |\n", cell(summary.trim())),
        ));
    }
    rows.sort();
    let mut table = format!("| {} | {label} |\n|---|---|\n", words.format);
    for (_, row) in rows {
        table.push_str(&row);
    }
    table
}

/// Every page of the book in `language` that is not generated, by its file below `src/`.
fn pages(language: Language) -> BTreeMap<String, String> {
    let source = book(language).join("src");
    let mut pages = BTreeMap::new();
    let mut directories = vec![source.clone()];
    while let Some(directory) = directories.pop() {
        for item in fs::read_dir(&directory).unwrap() {
            let path = item.unwrap().path();
            let file = path
                .strip_prefix(&source)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if file == GENERATED {
                continue;
            }
            if path.is_dir() {
                directories.push(path);
            } else if file.ends_with(".md") {
                pages.insert(file, fs::read_to_string(&path).unwrap());
            }
        }
    }
    pages
}

/// Every generated page of the book in `language`, by its file below `src/`.
fn generated(language: Language) -> BTreeMap<String, String> {
    let tr = Translator::new(language, &[]);
    let mut generated: BTreeMap<String, String> = plugins()
        .into_iter()
        .map(|entry| (settings_file(entry), settings(entry, &tr)))
        .collect();
    let pages = pages(language);
    let index = Language::ALL.iter().position(|other| *other == language);
    for (file, labels) in OVERVIEWS {
        let label = labels[index.unwrap()];
        generated.insert(
            format!("{GENERATED}/overview/{file}.md"),
            overview(label, language, &pages),
        );
    }
    generated
}

/// The generated pages on disk of the book in `language`, by file below `src/`.
fn on_disk(language: Language) -> BTreeMap<String, String> {
    let source = book(language).join("src");
    let mut found = BTreeMap::new();
    let mut directories = vec![source.join(GENERATED)];
    while let Some(directory) = directories.pop() {
        let Ok(items) = fs::read_dir(&directory) else {
            continue;
        };
        for item in items {
            let path = item.unwrap().path();
            if path.is_dir() {
                directories.push(path);
            } else {
                let file = path
                    .strip_prefix(&source)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                found.insert(file, fs::read_to_string(&path).unwrap());
            }
        }
    }
    found
}

#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "reads the files of the manual")]
fn generated_pages_are_up_to_date() {
    for language in Language::ALL {
        let expected = generated(language);
        let found = on_disk(language);
        let stale: Vec<_> = expected
            .keys()
            .chain(found.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|file| expected.get(*file) != found.get(*file))
            .collect();
        assert!(
            stale.is_empty(),
            "generated pages of the {language:?} manual out of date, write them with `cargo test \
             -p tournament-app --test manual -- --ignored write`: {stale:?}"
        );
    }
}

/// Writes the generated pages of the manual anew, see the module's documentation.
#[test]
#[ignore = "writes the generated pages of the manual"]
fn write() {
    for language in Language::ALL {
        let source = book(language).join("src");
        let directory = source.join(GENERATED);
        if directory.exists() {
            fs::remove_dir_all(&directory).unwrap();
        }
        for (file, content) in generated(language) {
            let path = source.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
    }
}

/// Every plugin the catalog offers is described on a page of each book, which includes its
/// settings.
#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "reads the files of the manual")]
fn every_plugin_has_a_page() {
    for language in Language::ALL {
        let pages = pages(language);
        let missing: Vec<_> = plugins()
            .into_iter()
            .map(settings_file)
            .filter(|file| {
                !pages
                    .values()
                    .any(|page| page.contains(&format!("{file}}}}}")))
            })
            .collect();
        assert!(
            missing.is_empty(),
            "the {language:?} manual includes no settings of {missing:?}"
        );
    }
}

/// The books of every language have the same pages, so that a page added in one is added in
/// every other.
#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "reads the files of the manual")]
fn every_language_has_the_same_pages() {
    let english: BTreeSet<_> = pages(Language::English).into_keys().collect();
    for language in Language::ALL {
        let pages: BTreeSet<_> = pages(language).into_keys().collect();
        assert_eq!(pages, english, "the pages of the {language:?} manual");
    }
}

/// The files every book has a copy of, the same in each.
#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "reads the files of the manual")]
fn every_language_has_the_same_scripts() {
    for file in ["languages.js", "languages.css"] {
        let english = fs::read_to_string(book(Language::English).join(file)).unwrap();
        for language in Language::ALL {
            let copy = fs::read_to_string(book(language).join(file)).unwrap();
            assert_eq!(copy, english, "{file} of the {language:?} manual");
        }
    }
}

/// Every format has a page of its own, where the GUI's help links to.
#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "reads the files of the manual")]
fn every_format_has_a_page_of_its_own() {
    for language in Language::ALL {
        let pages = pages(language);
        for entry in AnyAxis::of::<dyn PhaseFormat>().entries() {
            let page = format_page(entry);
            assert!(
                pages
                    .get(&page)
                    .is_some_and(|content| content.contains(&settings_file(entry))),
                "the {language:?} manual has no {page} with the settings of {}",
                entry.id()
            );
        }
    }
}

/// Every page of the manual the GUI's help and footer link to exists in every language.
#[test]
#[cfg_attr(target_arch = "wasm32", ignore = "reads the files of the manual")]
fn the_pages_the_help_links_to_exist() {
    let help = fs::read_to_string(manual().join("../tournament-gui/src/help.rs")).unwrap();
    let linked: BTreeSet<_> = help
        .split('"')
        .filter(|part| {
            part.ends_with(".html")
                && part
                    .chars()
                    .all(|char| char.is_ascii_lowercase() || "-/.".contains(char))
        })
        .map(|page| page.replace(".html", ".md"))
        .collect();
    assert!(linked.contains("running/late-entrants.md"), "{linked:?}");
    for language in Language::ALL {
        let pages = pages(language);
        for page in &linked {
            let page = if page == "index.md" {
                "introduction.md"
            } else {
                page
            };
            assert!(
                pages.contains_key(page),
                "the help links to {page}, which the {language:?} manual lacks"
            );
        }
    }
}
