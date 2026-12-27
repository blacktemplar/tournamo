//! End-to-end tests of `tournament-gui`: [`run`] opens the page in headless Chrome, and the test
//! uses it through a [`Gui`], the way an operator does, by typing and clicking; a test about a
//! single competition starts in a new one with [`run_in_new_competition`]. A [`Gui`] compares
//! texts without the [`ISOLATION_MARKS`] the translation puts around names and numbers.
//!
//! The page is served from where dx builds it with the profile `wasm-e2e` into `target/e2e` (as
//! the hook `gui-e2e` does): the page as it is hosted, but without the optimizations that only
//! make it smaller. Everything else, from the chromedriver to what a failing test leaves and the
//! environment variables that show a test in a window, is that of [`e2e_harness`].

use std::path::Path;

use e2e_harness::{
    ISOLATION_MARKS, Page, Site,
    thirtyfour::{
        By, WebDriver, WebElement, components::SelectElement, error::WebDriverResult,
        prelude::ElementWaitable, stringmatch::StringMatch,
    },
};
pub use e2e_harness::{Rect, failures, thirtyfour, thirtyfour::Key};

/// The name of the competition [`run_in_new_competition`] creates.
pub const COMPETITION: &str = "Cup";

/// Runs `test` on a new competition named [`COMPETITION`], open on the page freshly opened, with
/// the form of its first own phase ([`OWN_PHASES`]) open, not saved yet, see [`run`].
///
/// # Panics
/// Panics as [`run`] does.
pub async fn run_in_new_phase(test: impl AsyncFnOnce(Gui) -> WebDriverResult<()>) {
    run(async move |gui| {
        gui.new_competition(COMPETITION).await?;
        gui.choose_how_played(OWN_PHASES).await?;
        // back at the top, where a new competition opens
        gui.driver
            .execute("window.scrollTo(0, 0);", Vec::new())
            .await?;
        test(gui).await
    })
    .await;
}

/// Runs `test` on a new competition named [`COMPETITION`], open on the page freshly opened, which
/// offers how it is played, none chosen yet; what edits the form of a phase chooses
/// [`OWN_PHASES`] first, see [`run`].
///
/// # Panics
/// Panics as [`run`] does.
pub async fn run_in_new_competition(test: impl AsyncFnOnce(Gui) -> WebDriverResult<()>) {
    run(async move |gui| {
        gui.new_competition(COMPETITION).await?;
        test(gui).await
    })
    .await;
}

/// How [`Gui::choose_how_played`] chooses phases set up one by one rather than a template.
pub const OWN_PHASES: &str = "Own phases, one by one (advanced)";

/// The class of a button reporting a result while it takes no click of a pointer, right after a
/// report: what would be the second click of a double click.
const JUST_REPORTED: &str = "just-reported";

/// The screen once it is loaded, see `aria-busy` in the GUI.
const NOT_BUSY: &str = "main:not([aria-busy])";

/// Runs `test` on the page freshly opened, which lists the competitions stored, none yet, see
/// [`e2e_harness::run`].
///
/// # Panics
/// Panics if `test` fails, if the page logs an error, or if it is not accessible at the end.
pub async fn run(test: impl AsyncFnOnce(Gui) -> WebDriverResult<()>) {
    let site = Site {
        // where dx builds the page with the profile `wasm-e2e`
        dist: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/e2e/dx/tournament-gui/debug/web/public"),
        build: "CARGO_TARGET_DIR=\"$PWD/target/e2e\" dx build -p tournament-gui --profile wasm-e2e \
                --debug-symbols false",
        // rendered by the WebAssembly, once what the screen shows is loaded: what it adds later
        // moves what is below it, e.g. the footer, under a click
        ready: By::Css(NOT_BUSY),
    };
    e2e_harness::run(site, async |page| {
        test(Gui {
            driver: page.driver.clone(),
            page,
        })
        .await
    })
    .await;
}

/// The screen of the page.
///
/// After each of its actions (typing, clicking, choosing), a test pauses as long as `E2E_PAUSE`
/// says.
#[derive(Clone)]
pub struct Gui {
    pub driver: WebDriver,
    pub page: Page,
}

impl Gui {
    /// Creates the competition `name` from the list of competitions, and waits until it is open.
    pub async fn new_competition(&self, name: &str) -> WebDriverResult<()> {
        // by its id: right after leaving a competition, its screen and the inputs of its forms may
        // still show
        let input = self.page.query(By::Id("competition-name")).first().await?;
        input.send_keys(name).await?;
        Page::pause().await;
        self.click("Create").await?;
        self.expect_open(name).await
    }

    /// Opens the competition `name` from the list of competitions, and waits until it is open.
    pub async fn open_competition(&self, name: &str) -> WebDriverResult<()> {
        self.follow(name).await?;
        self.expect_open(name).await
    }

    /// Imports the competition of the file at `path` from the list of competitions, which opens it.
    pub async fn import(&self, path: &Path) -> WebDriverResult<()> {
        let input = self.page.query(By::Id("import")).first().await?;
        input
            .send_keys(path.to_str().expect("the path is a text"))
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Follows the link whose text is `text`, e.g. `"All competitions"`.
    pub async fn follow(&self, text: &str) -> WebDriverResult<()> {
        // e.g. the way back to all competitions in the bar on top, or in the sidebar
        self.page
            .query(By::LinkText(text))
            .and_displayed()
            .first()
            .await?
            .click()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Follows the page's link named `name`, `"Help"` (a button opening it as a dialog),
    /// `"Manual"` or `"Source code"`: its icon where the screen is wide (in the bar on top, or at
    /// the bottom of a competition's sidebar), else in the menu of the bar.
    pub async fn follow_page_link(&self, name: &str) -> WebDriverResult<()> {
        let icon = By::Css(format!(".page-links [aria-label='{name}']"));
        if self.shown(icon.clone()).await? {
            self.page
                .query(icon)
                .and_displayed()
                .first()
                .await?
                .click()
                .await?;
            Page::pause().await;
            Ok(())
        } else {
            self.open_page_menu().await?;
            self.page
                .query(By::XPath(format!(
                    "//ul[@id='page-menu']//*[self::a or self::button][normalize-space()='{name}']"
                )))
                .and_displayed()
                .first()
                .await?
                .click()
                .await?;
            Page::pause().await;
            Ok(())
        }
    }

    /// Opens the menu of the bar on top holding the page's links and choices, where the screen is
    /// too narrow for their icons, unless it is open.
    pub async fn open_page_menu(&self) -> WebDriverResult<()> {
        let button = self
            .page
            .query(By::Id("page-menu-button"))
            .and_displayed()
            .first()
            .await?;
        if button.attr("aria-expanded").await?.as_deref() != Some("true") {
            button.click().await?;
            Page::pause().await;
        }
        self.page
            .query(By::Id("page-menu"))
            .and_displayed()
            .first()
            .await?;
        Ok(())
    }

    /// Waits until the competitions listed are `names`, in this order.
    ///
    /// # Panics
    /// Panics if they are not in time, with those listed instead.
    pub async fn expect_competitions(&self, names: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#competition-list a"), names)
            .await
    }

    /// Waits until the list of competitions says how far each is as `progress`, in the order of
    /// the list, e.g. `"Round 2 · one match to play"`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_progress(&self, progress: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#competition-list .progress"), progress)
            .await
    }

    /// Renames the competition `name` of the list of competitions `new_name`, in the dialog its
    /// button opens.
    pub async fn rename_competition(&self, name: &str, new_name: &str) -> WebDriverResult<()> {
        self.click_labelled(&format!("Rename {name}")).await?;
        self.type_new_name(new_name).await?;
        self.click("Rename").await
    }

    /// Types `name` over the name in the dialog renaming a competition, without renaming it.
    pub async fn type_new_name(&self, name: &str) -> WebDriverResult<()> {
        let input = self.page.query(By::Id("new-name")).first().await?;
        input.clear().await?;
        input.send_keys(name).await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `name` into the field of a new competition's name, without creating it.
    pub async fn type_competition_name(&self, name: &str) -> WebDriverResult<()> {
        let input = self.page.query(By::Id("competition-name")).first().await?;
        input.send_keys(name).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the field of a competition's name shown, that of a new one or of renaming one,
    /// says that another competition is named as typed, `Some` of what it says, or says nothing
    /// for `None`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_name_taken(&self, text: Option<&str>) -> WebDriverResult<()> {
        let texts: Vec<&str> = text.into_iter().collect();
        self.page
            .expect_texts(By::Css(".name-taken:not(:empty)"), &texts)
            .await
    }

    /// Asks to delete the competition `name` of the list of competitions, and confirms it in the
    /// dialog asking.
    pub async fn delete_competition(&self, name: &str) -> WebDriverResult<()> {
        self.click_labelled(&format!("Delete {name}")).await?;
        self.click("Delete").await
    }

    /// Types `name` into the field of a new entrant, without adding it.
    pub async fn type_entrant_name(&self, name: &str) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        let input = self.page.query(By::Id("entrant-name")).first().await?;
        input.send_keys(name).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the field of a new entrant says that what is typed looks like the name of an
    /// entrant, `Some` of what it says, or says nothing for `None`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_entrant_like(&self, text: Option<&str>) -> WebDriverResult<()> {
        let texts: Vec<&str> = text.into_iter().collect();
        self.page
            .expect_texts(By::Css("#entrant-like:not(:empty)"), &texts)
            .await
    }

    /// Waits until the competition `name` is open.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_open(&self, name: &str) -> WebDriverResult<()> {
        // in the sidebar, or below the place in the bar where the screen is narrow
        self.page
            .query(By::Css(".competition-name"))
            .and_displayed()
            .with_text(name.to_owned())
            .first()
            .await?;
        // the screen of the competition rather than that of opening it
        self.page.query(By::Css("main.competition")).first().await?;
        self.page.query(By::Css(NOT_BUSY)).first().await?;
        Ok(())
    }

    /// Waits until the competition open is shown only, since another tab changes it, if
    /// `read_only`, or else until it can be changed here.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_read_only(&self, read_only: bool) -> WebDriverResult<()> {
        let notices: &[&str] = if read_only {
            &[
                "This competition is open in another tab, so it is only shown here. It follows \
               what is done there, and can be changed here once that tab leaves it.",
            ]
        } else {
            &[]
        };
        self.page.expect_texts(By::Css(".notice"), notices).await
    }

    /// Waits until the competition open is shown only, since it could not be brought up to date
    /// with what another tab saved.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_out_of_date(&self) -> WebDriverResult<()> {
        let notice = "This competition could not be brought up to date with another tab, so it is \
                      only shown here. Reload the page to change it.";
        self.page.expect_texts(By::Css(".notice"), &[notice]).await
    }

    /// Pastes `text` into the field of a new entrant's name, as from the clipboard.
    pub async fn paste_entrant_names(&self, text: &str) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        let input = self.page.query(By::Id("entrant-name")).first().await?;
        // headless Chrome has no clipboard to paste from
        self.driver
            .execute(
                "const data = new DataTransfer();
                data.setData('text/plain', arguments[1]);
                arguments[0].focus();
                arguments[0].dispatchEvent(new ClipboardEvent('paste', {
                    clipboardData: data, bubbles: true, cancelable: true,
                }));",
                vec![input.to_json()?, serde_json::Value::from(text)],
            )
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Renames the entrant `name` in place: opens its field by its button, and types `new_name`
    /// over the name there, then presses `key`, Enter to rename it or Escape to leave it.
    pub async fn rename_entrant(
        &self,
        name: &str,
        new_name: &str,
        key: Key,
    ) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        self.click_labelled(&format!("Rename {name}")).await?;
        let input = self
            .page
            .query(By::Css("#entrant-list input"))
            .first()
            .await?;
        input.send_keys(Key::Control + "a").await?;
        input.send_keys(new_name).await?;
        Page::pause().await;
        input.send_keys(key).await?;
        Page::pause().await;
        Ok(())
    }

    /// Adds the entrant `name`, and waits until it is listed.
    pub async fn add_entrant(&self, name: &str) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        let input = self.page.query(By::Id("entrant-name")).first().await?;
        input.send_keys(name).await?;
        Page::pause().await;
        input.send_keys(Key::Enter).await?;
        self.page
            .expect_text(By::Css("#entrant-list .name"), name.to_owned())
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Chooses the format labelled `label` in the form of the phase shown, which may be that of a
    /// dialog.
    pub async fn choose_format(&self, label: &str) -> WebDriverResult<()> {
        self.choose_plugin("format", label).await
    }

    /// Chooses the plugin labelled `label` for the field at `path` of the form of the phase, e.g.
    /// `"format"`, or adds it to the list at `path` if it is one whose order matters, e.g.
    /// `"ranking"`, or adds the metric labelled `label` to the metrics (`"metrics"`).
    pub async fn choose_plugin(&self, path: &str, label: &str) -> WebDriverResult<()> {
        self.open_choice(path).await?;
        self.choose_option(label).await
    }

    /// Chooses the option labelled `label` of the list of plugins open, by a click on its label
    /// (one on its ⓘ shows its description instead).
    pub async fn choose_option(&self, label: &str) -> WebDriverResult<()> {
        self.option(label)
            .first()
            .await?
            .find(By::Css(".option-label"))
            .await?
            .click()
            .await?;
        // the list leaves the page only after it faded out, and the page, which it may have made
        // longer, gets shorter then: at its bottom, what is in sight moves down, away from under a
        // click aimed at it before
        self.page
            .query(By::Css("[role='listbox']"))
            .wait_until_gone()
            .await?;
        // the pointer, left where the option was, may now be on the trigger of another select,
        // whose description then shows below it, over what a click aims at next: moved onto the
        // bar's empty corner, where it shows nothing
        self.driver.action_chain().move_to(4, 4).perform().await?;
        Page::pause().await;
        Ok(())
    }

    /// Opens the list of the plugins the field at `path` of the form of the phase can take, or
    /// those that can be added to the list at `path`, as [`Self::choose_plugin`] does.
    pub async fn open_choice(&self, path: &str) -> WebDriverResult<()> {
        self.to_form().await?;
        let field = field_id(path);
        let id = in_form(&field);
        let add = in_form(&format!("{field}-add"));
        let add_metric = in_form(&format!("{field}-add-metric"));
        let trigger = match self.driver.find(By::Css(add)).await {
            Ok(add) => add,
            Err(_) => match self.driver.find(By::Css(add_metric)).await {
                Ok(add) => add,
                Err(_) => self.page.query(By::Css(id)).first().await?,
            },
        };
        // in sight, as below a long list of entrants it may be under the bar
        self.click_in_sight(&trigger).await?;
        // the list takes the focus a frame after it opens, which scrolls it into sight: until
        // then an option may still move away from under the pointer
        self.page
            .query(By::Css("[role='listbox'][data-state='open']:focus"))
            .first()
            .await?;
        Ok(())
    }

    /// Moves the pointer onto the option labelled `label` of the list of plugins open.
    pub async fn hover_option(&self, label: &str) -> WebDriverResult<()> {
        let option = self.option(label).first().await?;
        self.driver
            .action_chain()
            .move_to_element_center(&option)
            .perform()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Taps the ⓘ of the option labelled `label` of the list of plugins open, as on a touch screen,
    /// which shows its description in it, or hides it again, rather than choosing it.
    pub async fn tap_option_info(&self, label: &str) -> WebDriverResult<()> {
        self.option(label)
            .first()
            .await?
            .find(By::Css(".option-info"))
            .await?
            .click()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until an option of the list of plugins open shows its description `text` in it,
    /// tapped open by [`Self::tap_option_info`].
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_option_description_tapped_open(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(".option-description[data-tapped]"),
                |query| query.and_displayed().with_text(text.to_owned()),
                &format!("an option's description tapped open saying {text:?}"),
            )
            .await
    }

    /// Waits until the description shown of an option of the list of plugins open is `text`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_option_description(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(".option-description"),
                |query| query.and_displayed().with_text(text.to_owned()),
                &format!("an option's description shown saying {text:?}"),
            )
            .await
    }

    /// Enters `text` into the number field at `path` of the form of the phase, e.g.
    /// `"format.rounds"`, and leaves the field, which takes it.
    pub async fn enter(&self, path: &str, text: &str) -> WebDriverResult<()> {
        self.to_form().await?;
        let input = self.page.query(By::Css(in_field(path))).first().await?;
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        input.send_keys(Key::Tab).await?;
        Page::pause().await;
        Ok(())
    }

    /// Scrolls the field at `path` of the form of the phase into the middle of the window, as an
    /// operator looks at the field they type into.
    pub async fn scroll_to_field(&self, path: &str) -> WebDriverResult<()> {
        let input = self.page.query(By::Css(in_field(path))).first().await?;
        self.bring_in_sight(&input).await
    }

    /// Types `text` into the field at `path` of the form of the phase in place of what it shows,
    /// and stays there, e.g. to press Enter next.
    pub async fn type_into(&self, path: &str, text: &str) -> WebDriverResult<()> {
        self.to_form().await?;
        let input = self.page.query(By::Css(in_field(path))).first().await?;
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Checks or unchecks the checkbox labelled `label`, e.g. a plugin of the metrics.
    pub async fn toggle(&self, label: &str) -> WebDriverResult<()> {
        let checkbox = self
            .page
            .query(By::XPath(format!(
                "//label[{}='{label}']/input[@type='checkbox']",
                without_isolation_marks("normalize-space()")
            )))
            .and_enabled()
            .first()
            .await?;
        // in sight, as it may be under the bar
        self.click_in_sight(&checkbox).await
    }

    /// Waits until the checkbox labelled `label` is checked, if `ticked`, or else unchecked, as the
    /// browser shows it.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_ticked(&self, label: &str, ticked: bool) -> WebDriverResult<()> {
        let state = if ticked { ":checked" } else { ":not(:checked)" };
        self.page
            .expect(
                By::Css(format!("label:has(> input[type=checkbox]{state})")),
                |query| query.with_text(label.to_owned()),
                &format!("the checkbox {label:?} ticked: {ticked}"),
            )
            .await
    }

    /// Waits until the list of the choice of the field at `path` of the form of the phase is
    /// open, if `open`, or else closed, as its button says.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_choice_open(&self, path: &str, open: bool) -> WebDriverResult<()> {
        let field = in_field(path);
        self.page
            .expect(
                By::Css(format!("{field}[aria-expanded={open}]")),
                |query| query,
                &format!("the list of the choice {path} open: {open}"),
            )
            .await
    }

    /// Checks that the option of the list of plugins open with the focus, or else the one under the
    /// pointer, stands out from the list 3:1 (WCAG 1.4.11), by its outline, its shadow or its
    /// background.
    ///
    /// # Panics
    /// Panics if no option is highlighted, or it does not stand out enough, with the contrast.
    pub async fn expect_highlighted_option_stands_out(&self) -> WebDriverResult<()> {
        let contrast = self
            .driver
            .execute(
                r#"
                const option = document.querySelector("[role=option]:focus")
                    ?? document.querySelector("[role=option]:hover");
                if (!option) return null;
                const list = option.closest("[role=listbox]");
                // the channels of an opaque colour, nothing for a transparent one
                const rgb = (colour) => {
                    const [r, g, b, a = 1] = (colour?.match(/[\d.]+/g) ?? []).map(Number);
                    return a > 0 && b !== undefined ? [r, g, b] : null;
                };
                const luminance = (colour) => colour
                    .map((channel) => channel / 255)
                    .map((c) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
                    .reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
                const ratio = (a, b) => {
                    const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
                    return (light + 0.05) / (dark + 0.05);
                };
                const style = getComputedStyle(option);
                const background = rgb(getComputedStyle(list).backgroundColor);
                const outline = style.outlineStyle !== "none" && parseFloat(style.outlineWidth) > 0
                    ? style.outlineColor : null;
                const shadow = style.boxShadow.match(/rgba?\([^)]*\)/)?.[0];
                return Math.max(...[outline, shadow, style.backgroundColor]
                    .map(rgb).filter(Boolean).map((colour) => ratio(colour, background)), 1);
                "#,
                Vec::new(),
            )
            .await?
            .convert::<Option<f64>>()?;
        let contrast = contrast.expect("an option must be highlighted");
        assert!(
            contrast >= 3.0,
            "the option highlighted must stand out 3:1 from the list, but does {contrast:.2}:1"
        );
        Ok(())
    }

    /// Waits until what is wrong with the answers of the form of the phase is `issues`, those of
    /// every field in the order of the fields.
    ///
    /// # Panics
    /// Panics if it is not in time, with what is shown instead.
    pub async fn expect_issues(&self, issues: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(":is(.phase-form, .phases.basic, .competition-settings) .issues li"),
                issues,
            )
            .await
    }

    /// Waits until the page links to errors in settings it hides with `texts`, a sentence
    /// for each form that says so.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_hidden_issues(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".hidden-issues"), texts)
            .await
    }

    /// Waits until what the answers of the form of the phase lead to that the operator may not
    /// want is `warnings`, in the order of the fields.
    ///
    /// # Panics
    /// Panics if it is not in time, with what is shown instead.
    pub async fn expect_warnings(&self, warnings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".phase-form .warnings li"), warnings)
            .await
    }

    /// Waits until the plugins of the list at `path` of the form of the phase whose order matters
    /// are `labels`, in this order, e.g. `"ranking"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with those shown instead.
    pub async fn expect_list(&self, path: &str, labels: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(format!("{} > li > .name", in_field(path))), labels)
            .await
    }

    /// Waits until the plugins checked in the set of plugins at `path` of the form of the phase,
    /// e.g. `"metrics"`, are `labels`, in the order shown, those it implies included. What is
    /// checked is what the browser shows, not what the page last rendered.
    ///
    /// # Panics
    /// Panics if they are not in time, with those checked instead.
    pub async fn expect_checked(&self, path: &str, labels: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(format!(
                    "{} > li > label:has(> input:checked)",
                    in_field(path)
                )),
                labels,
            )
            .await
    }

    /// Waits until the field at `path` of the form of the phase, which takes a number, shows
    /// `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_entered(&self, path: &str, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(in_field(path)),
                |query| query.with_value(text.to_owned()),
                &format!("the value {text:?}"),
            )
            .await
    }

    /// Checks or unchecks the checkbox named `name` without a label of its own, e.g. that of a
    /// metric in a column of the table of metrics: `"Show points in the comparison"`.
    pub async fn toggle_named(&self, name: &str) -> WebDriverResult<()> {
        let checkbox = self
            .page
            .query(By::XPath(format!(
                "//input[@type='checkbox'][{}='{name}']",
                without_isolation_marks("@aria-label")
            )))
            .and_enabled()
            .first()
            .await?;
        self.click_in_sight(&checkbox).await
    }

    /// Waits until the checkbox named `name` without a label of its own, see
    /// [`Self::toggle_named`], has the focus and is checked if `checked`, by the rule if `by_rule`:
    /// with the look of a box checked by rule, and saying why.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_named_checkbox(
        &self,
        name: &str,
        checked: bool,
        by_rule: bool,
    ) -> WebDriverResult<()> {
        let state = if checked {
            ":checked"
        } else {
            ":not(:checked)"
        };
        let rule = if by_rule {
            ".by-rule[aria-describedby]"
        } else {
            ":not(.by-rule)"
        };
        // the name translated isolates the metric in it, which a CSS selector cannot ignore: each
        // of its words is in it
        let named: String = name
            .split_whitespace()
            .map(|word| format!("[aria-label*=\"{word}\"]"))
            .collect();
        self.page
            .expect(
                By::Css(format!("input[type=checkbox]{named}{state}{rule}:focus")),
                |query| query,
                &format!("the checkbox {name:?} focused, checked: {checked}, by rule: {by_rule}"),
            )
            .await
    }

    /// Waits until the metric of the metrics labelled `metric` says it is `needed`, e.g.
    /// `"needed by more points"`, in the list of metrics or, for a phase comparing its groups, in
    /// the table of them.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_metric_needed(&self, metric: &str, needed: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::XPath(format!(
                    "//*[{list}]//*[self::li[label[{text}='{metric}']] or \
                     self::th[span[@class='name'][{text}='{metric}']]]\
                     /span[@class='needed'][{text}='{needed}']",
                    list = id_ends_in(&field_id("metrics")),
                    text = without_isolation_marks("normalize-space()"),
                )),
                |query| query,
                &format!("{metric} {needed}"),
            )
            .await
    }

    /// Waits until the metric labelled `metric`, as a text goes on, can be removed from the
    /// metrics, if `removable`, or else has no button for it.
    ///
    /// # Panics
    /// Panics if it is not so in time.
    pub async fn expect_metric_removable(
        &self,
        metric: &str,
        removable: bool,
    ) -> WebDriverResult<()> {
        let name = format!("Remove {metric}");
        let names: &[&str] = if removable { &[&name] } else { &[] };
        self.page
            .expect_accessible_names(
                By::XPath(format!(
                    "//*[{list}]//button[{label}='{name}']",
                    list = id_ends_in(&field_id("metrics")),
                    label = without_isolation_marks("@aria-label"),
                )),
                names,
            )
            .await
    }

    /// Waits until the focus is on the checkbox labelled `label`, e.g. a plugin of the metrics.
    ///
    /// # Panics
    /// Panics if it is not in time, with the label of the checkbox it is on instead, if any.
    pub async fn expect_focus_on_checkbox(&self, label: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("label:has(> input[type=checkbox]:focus)"), &[label])
            .await
    }

    /// Waits until the focus is on the field at `path` of the form of the phase, marked as invalid
    /// (`aria-invalid`).
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on_invalid(&self, path: &str) -> WebDriverResult<()> {
        let field = in_field(path);
        self.page
            .expect(
                By::Css(format!("{field}:focus[aria-invalid=true]")),
                |query| query,
                &format!("the focus on the field {path} marked as invalid"),
            )
            .await
    }

    /// Waits until the focus is in the item labelled `label` of the list at `path` of the form of
    /// the phase whose order matters, e.g. on a button moving it.
    ///
    /// # Panics
    /// Panics if it is not in time, with the item it is in instead, if any.
    pub async fn expect_focus_in_list(&self, path: &str, label: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(format!("{} > li:has(:focus) > .name", in_field(path))),
                &[label],
            )
            .await
    }

    /// Waits until the focus is on the button choosing the plugin of the field at `path` of the
    /// form of the phase, or adding one to the list at `path`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on_choice(&self, path: &str) -> WebDriverResult<()> {
        let field = in_field(path);
        let add = in_form(&format!("{}-add", field_id(path)));
        self.page
            .query(By::Css(format!("{field}:focus, {add}:focus")))
            .first()
            .await?;
        Ok(())
    }

    /// Waits until how the phase, or the phases one after the other, are played reads `answers`,
    /// what is said once for all of them at the basic level, then the answers of their fields in
    /// order, e.g. `"round robin"`, with the plugins of a list joined by commas, or each an answer
    /// of its own if any of them has fields.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it reads instead.
    pub async fn expect_phase(&self, answers: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(
                    "[aria-labelledby=phase] > .competition-settings > dl > dd > .answer, \
                     [aria-labelledby=phase] > .competition-settings > p > .answer, \
                     [aria-labelledby=phase] > dl > dd > .answer, \
                     [aria-labelledby=phase] > dl > dd > ul > li > .answer, \
                     #phases > li > dl > dd > .answer, \
                     #phases > li > dl > dd > ul > li > .answer",
                ),
                answers,
            )
            .await
    }

    /// Waits until the dialog open shows why what was done in it was refused, `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_dialog_error(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("[role=dialog] [role=alert], [role=alertdialog] [role=alert]"),
                &[text],
            )
            .await
    }

    /// Clicks beside the dialog open, on what dims the page behind it, near the window's top
    /// left corner.
    pub async fn click_beside_dialog(&self) -> WebDriverResult<()> {
        self.page
            .query(By::Css("[role=dialog]"))
            .and_displayed()
            .first()
            .await?;
        self.driver
            .action_chain()
            .move_to(4, 4)
            .click()
            .perform()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Clicks the title of the dialog open, inside the dialog but on nothing it lets one do.
    pub async fn click_dialog_title(&self) -> WebDriverResult<()> {
        let title = self
            .page
            .query(By::Css("[role=dialog] h2"))
            .and_displayed()
            .first()
            .await?;
        self.click_in_sight(&title).await
    }

    /// Waits until no dialog is open, nor one asking to confirm (`alertdialog`).
    ///
    /// # Panics
    /// Panics if one still is in time.
    pub async fn expect_no_dialog(&self) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=dialog], [role=alertdialog]"), &[])
            .await
    }

    /// Waits until a dialog (not one asking to confirm) is open, titled `title`, also beneath one
    /// asking to confirm.
    ///
    /// # Panics
    /// Panics if none is in time, with the titles of those open instead.
    pub async fn expect_dialog(&self, title: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=dialog] h2"), &[title])
            .await
    }

    /// Waits until the dialog open lies over a part of the element `beneath` (a CSS selector) and
    /// nothing of the page covers the dialog.
    ///
    /// # Panics
    /// Panics if it does not in time, with what covers it.
    pub async fn expect_dialog_above(&self, beneath: &str) -> WebDriverResult<()> {
        self.page
            .expect_script(
                r"
                const dialog = document.querySelector('[role=dialog]');
                const below = document.querySelector(arguments[0]);
                if (!dialog || !below) return `there is no ${dialog ? 'such element' : 'dialog'}`;
                const box = dialog.getBoundingClientRect();
                const other = below.getBoundingClientRect();
                if (box.left >= other.right || other.left >= box.right
                    || box.top >= other.bottom || other.top >= box.bottom) {
                    return `it is beside it: ${JSON.stringify([box, other])}`;
                }
                // a grid over the dialog up to its edges, without its corners, which are rounded
                const steps = 40, inset = 1;
                for (let i = 0; i <= steps; i++) {
                    for (let j = 0; j <= steps; j++) {
                        if (i % steps === 0 && j % steps === 0) continue;
                        const x = box.left + inset + (box.width - 2 * inset) * i / steps;
                        const y = box.top + inset + (box.height - 2 * inset) * j / steps;
                        const top = document.elementFromPoint(x, y);
                        if (!dialog.contains(top)) {
                            return `at ${x}, ${y} is ${top?.outerHTML.slice(0, 80)}`;
                        }
                    }
                }
                return null;
                ",
                vec![beneath.into()],
                &format!("the dialog must lie above {beneath} and the rest of the page"),
            )
            .await
    }

    /// Waits until no dialog asking to confirm (`alertdialog`) is open, whether or not another
    /// dialog is.
    ///
    /// # Panics
    /// Panics if one still is in time.
    pub async fn expect_no_alert_dialog(&self) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=alertdialog]"), &[])
            .await
    }

    /// Waits until a dialog asking to confirm what may not be undone (`alertdialog`) is open,
    /// titled `title`.
    ///
    /// # Panics
    /// Panics if none is in time, with the titles of those open instead.
    pub async fn expect_alert_dialog(&self, title: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=alertdialog] h2"), &[title])
            .await
    }

    /// Chooses the language named `name` in itself, e.g. `"Deutsch"`.
    pub async fn choose_language(&self, name: &str) -> WebDriverResult<()> {
        self.choose("language", name).await
    }

    /// Chooses the colours named `name`, e.g. `"Dark"`.
    pub async fn choose_theme(&self, name: &str) -> WebDriverResult<()> {
        self.choose("theme", name).await
    }

    /// Waits until the colours chosen, `<html data-theme>`, are `tag` (`"light"` or `"dark"`), or
    /// the system's for `None`.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_theme(&self, tag: Option<&str>) -> WebDriverResult<()> {
        let selector = match tag {
            Some(tag) => format!("html[data-theme='{tag}']"),
            None => "html:not([data-theme])".to_owned(),
        };
        self.page
            .expect(
                By::Css(selector),
                |query| query,
                &format!("the theme {tag:?}"),
            )
            .await
    }

    /// Waits until the language of the page, its `<html lang>`, is `tag`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_page_language(&self, tag: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css("html"),
                |query| query.with_attribute("lang", tag.to_owned()),
                &format!("the language {tag:?}"),
            )
            .await
    }

    /// Clicks the button whose text is `text`, once it is enabled.
    pub async fn click(&self, text: &str) -> WebDriverResult<()> {
        let button = self.button(text).and_enabled().first().await?;
        self.click_in_sight(&button).await
    }

    /// Clicks the button saying `text` in the dialog open, once it is enabled, where a button of
    /// the page behind it says the same, e.g. `"Undo the start"`.
    pub async fn click_in_dialog(&self, text: &str) -> WebDriverResult<()> {
        let button = self
            .page
            .query(By::XPath(format!(
                "//*[@role='dialog' or @role='alertdialog']//button[{}='{text}']",
                without_isolation_marks("normalize-space()")
            )))
            .and_displayed()
            .and_enabled()
            .first()
            .await?;
        self.click_in_sight(&button).await
    }

    /// Clicks the button or link whose accessible name, its `aria-label`, is `label`, once it is
    /// enabled, e.g. `"Alice wins"`.
    pub async fn click_labelled(&self, label: &str) -> WebDriverResult<()> {
        // e.g. a result button of the matches and one of the bracket, only one of them shown
        let button = self
            .labelled(label)
            .and_displayed()
            .and_enabled()
            .first()
            .await?;
        self.click_in_sight(&button).await
    }

    /// Clicks the button labelled `label`, e.g. `"Edit result of match"` (a prefix of the label),
    /// of the match between `a` and `b`, either way round, while the matches are shown by round:
    /// in the first round that has it, chosen in turn, whichever round, sides and number the draw
    /// gave it.
    ///
    /// # Panics
    /// Panics if no round has such a match.
    pub async fn click_in_match_between(
        &self,
        a: &str,
        b: &str,
        label: &str,
    ) -> WebDriverResult<()> {
        let side = |name: &str| {
            format!(
                "span[contains(@class, 'side')]/span[@class = 'team-name'][{}='{name}']",
                without_isolation_marks("normalize-space()")
            )
        };
        let button = By::XPath(format!(
            "//*[@id='match-list']/li[contains(@class, 'match')][{}][{}]//button[starts-with({}, \
             '{label}')]",
            side(a),
            side(b),
            without_isolation_marks("@aria-label")
        ));
        // ready on the floor, else in the rounds of its phase
        if self.floor_shown().await?
            && let Some(found) = self
                .driver
                .find_all(button.clone())
                .await?
                .into_iter()
                .next()
        {
            return self.click_in_sight(&found).await;
        }
        self.show_rounds().await?;
        let rounds = self
            .driver
            .find_all(By::Css("select#round option"))
            .await?
            .len();
        for round in 1..=rounds {
            self.driver
                .find(By::Css(format!("select#round option:nth-child({round})")))
                .await?
                .click()
                .await?;
            Page::pause().await;
            if let Some(found) = self
                .driver
                .find_all(button.clone())
                .await?
                .into_iter()
                .next()
            {
                return self.click_in_sight(&found).await;
            }
        }
        panic!("no round has a match between {a} and {b} with a button labelled {label:?}");
    }

    /// Clicks "Keep the matches" in the dialog of a result whose edit was asked about or refused.
    pub async fn keep_matches_in_dialog(&self) -> WebDriverResult<()> {
        self.click_in_dialog_button("Keep the matches").await
    }

    /// Clicks "Pair again" in the dialog of a result whose edit was asked about.
    pub async fn pair_again_in_dialog(&self) -> WebDriverResult<()> {
        self.click_in_dialog_button("Pair again").await
    }

    /// Clicks "Start again" in the dialog of an edit that was asked about.
    pub async fn start_again_in_dialog(&self) -> WebDriverResult<()> {
        self.click_in_dialog_button("Start again").await
    }

    /// Shows the matches ready to play and reports each, as it comes up, won by whichever of its
    /// sides `order` names first, until none is ready: results decided by who plays, whatever
    /// pairings, sides and numbers the draw gave the matches.
    ///
    /// # Panics
    /// Panics if `order` names neither side of a match.
    pub async fn win_playable_in_order(&self, order: &[&str]) -> WebDriverResult<()> {
        self.show_floor().await?;
        // those that can be played now, which have the buttons of a win
        let open = By::Css("#match-list li.match:not(.finished, .out-of-turn, .blocked)");
        while let Some(r#match) = self.driver.find_all(open.clone()).await?.into_iter().next() {
            let number = r#match.find(By::Css(".number")).await?.text().await?;
            let mut sides = Vec::new();
            for side in r#match.find_all(By::Css(".side .team-name")).await? {
                sides.push(side.text().await?.replace(ISOLATION_MARKS, ""));
            }
            let winner = order
                .iter()
                .find(|name| sides.iter().any(|side| side == *name))
                .unwrap_or_else(|| panic!("{order:?} names neither of {sides:?}"));
            let button = r#match
                .find(By::XPath(format!(
                    ".//button[{}='{winner} wins']",
                    without_isolation_marks("@aria-label")
                )))
                .await?;
            self.click_in_sight(&button).await?;
            self.page
                .query(By::XPath(format!(
                    "//*[@id='match-list']/li[contains(@class, 'match') and not(contains(@class, \
                     'finished'))][.//*[@class='number']='{number}']"
                )))
                .wait_until_gone()
                .await?;
        }
        Ok(())
    }

    /// Clicks `element` once it is scrolled into the middle of the window, as an operator looks
    /// at what they click: WebDriver would click it where it is if it is in the window at all, even
    /// under the bar staying on top. A button reporting a result is clicked once it takes clicks
    /// again after the last report, see [`JUST_REPORTED`].
    async fn click_in_sight(&self, element: &WebElement) -> WebDriverResult<()> {
        element.wait_until().lacks_class(JUST_REPORTED).await?;
        self.bring_in_sight(element).await?;
        element.click().await?;
        Page::pause().await;
        Ok(())
    }

    /// Scrolls `element` into the middle of the window, clear of the bar staying on top and of the
    /// toast.
    async fn bring_in_sight(&self, element: &WebElement) -> WebDriverResult<()> {
        self.driver
            .execute(
                "arguments[0].scrollIntoView({ block: 'center', inline: 'nearest' });",
                vec![element.to_json()?],
            )
            .await?;
        self.uncover(element).await
    }

    /// Dismisses the toast if it lies over the middle of `element`, where it would take a click or
    /// the pointer, once `element` is scrolled into the window if it is not in it, as WebDriver
    /// does before it moves the pointer. A toast still rising into place is put there first, since
    /// it may cover `element` only by the time of the click.
    async fn uncover(&self, element: &WebElement) -> WebDriverResult<()> {
        let dismissed = self
            .driver
            .execute(
                "arguments[0].scrollIntoView({ block: 'nearest', inline: 'nearest' });
                for (const animation of document.querySelector('.toast')?.getAnimations() ?? []) {
                    animation.currentTime = Math.max(animation.currentTime, 1000);
                }
                const { left, top, width, height } = arguments[0].getBoundingClientRect();
                const above = document.elementFromPoint(left + width / 2, top + height / 2);
                const toast = above?.closest('.toast');
                toast?.click();
                return Boolean(toast);",
                vec![element.to_json()?],
            )
            .await?
            .convert::<bool>()?;
        if dismissed {
            self.page.expect_texts(By::Css(".toast"), &[]).await?;
        }
        Ok(())
    }

    /// Double-clicks the button whose text is `text`, once it is enabled and takes clicks, both
    /// clicks before the page shows what the first did.
    pub async fn double_click(&self, text: &str) -> WebDriverResult<()> {
        let button = self
            .button(text)
            .and_displayed()
            .and_enabled()
            .without_class(JUST_REPORTED)
            .first()
            .await?;
        self.driver
            .action_chain()
            .move_to_element_center(&button)
            .double_click()
            .perform()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Taps twice, 250 ms apart as in a double tap, at the middle of the button whose text is
    /// `text`, once it is enabled and takes taps: the second tap lands on whatever is there after
    /// the first.
    pub async fn double_tap(&self, text: &str) -> WebDriverResult<()> {
        self.double_tap_first(self.button(text)).await
    }

    /// Taps twice as [`Self::double_tap`] does, at the button labelled `label`, e.g.
    /// `"Report match 1"`.
    pub async fn double_tap_labelled(&self, label: &str) -> WebDriverResult<()> {
        self.double_tap_first(self.labelled(label)).await
    }

    /// Where the middle of the first `button` is once it is enabled and takes taps, scrolled into
    /// the middle of the window: clear of the bars on top and at the bottom, which would take the
    /// taps.
    async fn place_to_tap(
        &self,
        button: e2e_harness::thirtyfour::extensions::query::ElementQuery,
    ) -> WebDriverResult<(i64, i64)> {
        let button = button
            .and_displayed()
            .and_enabled()
            .without_class(JUST_REPORTED)
            .first()
            .await?;
        self.bring_in_sight(&button).await?;
        self.middle_of(&button).await
    }

    async fn double_tap_first(
        &self,
        button: e2e_harness::thirtyfour::extensions::query::ElementQuery,
    ) -> WebDriverResult<()> {
        let middle = self.place_to_tap(button).await?;
        self.tap_in_turn(&[middle, middle]).await
    }

    /// Taps the button whose text is `text` as [`Self::double_tap`] does, but with the second tap
    /// at `place` in the window (see [`Self::place_of`]).
    pub async fn double_tap_ending_at(&self, text: &str, place: (i64, i64)) -> WebDriverResult<()> {
        let middle = self.place_to_tap(self.button(text)).await?;
        self.tap_in_turn(&[middle, place]).await
    }

    /// Taps at `place` in the window (see [`Self::place_of`]), whatever is there.
    pub async fn tap_at(&self, place: (i64, i64)) -> WebDriverResult<()> {
        self.tap_in_turn(&[place]).await
    }

    /// Taps at each of the `places` in the window, 250 ms apart, whatever is there by then.
    async fn tap_in_turn(&self, places: &[(i64, i64)]) -> WebDriverResult<()> {
        let mut taps = self.driver.action_chain();
        for &(x, y) in places {
            // The gap between the taps: a move takes 250 ms, even one that stays in place. The
            // driver times it, so that a busy machine does not delay the next tap by a round trip
            // of a command.
            taps = taps.move_to(x, y).click();
        }
        taps.perform().await?;
        Page::pause().await;
        Ok(())
    }

    /// Where the middle of the button labelled `label` is in the window as it is scrolled, once it
    /// shows and is enabled.
    pub async fn place_of(&self, label: &str) -> WebDriverResult<(i64, i64)> {
        let button = self
            .labelled(label)
            .and_displayed()
            .and_enabled()
            .first()
            .await?;
        self.middle_of(&button).await
    }

    async fn middle_of(&self, element: &WebElement) -> WebDriverResult<(i64, i64)> {
        self.driver
            .execute(
                "const { left, top, width, height } = arguments[0].getBoundingClientRect();
                return [Math.round(left + width / 2), Math.round(top + height / 2)];",
                vec![element.to_json()?],
            )
            .await?
            .convert()
    }

    /// Taps the middle of the scores of the finished match numbered `number` in the list, once
    /// they are in the middle of the window: what lies on top of them takes the tap, e.g. the
    /// button opening the match's details, which covers the match.
    pub async fn tap_scores_of(&self, number: usize) -> WebDriverResult<()> {
        let scores = self
            .page
            .query(By::XPath(format!(
                "//ol[@id = 'match-list']/li[.//span[@class = 'number'] = '{number}']\
                 //span[contains(concat(' ', @class, ' '), ' scores ')]"
            )))
            .and_displayed()
            .first()
            .await?;
        self.bring_in_sight(&scores).await?;
        self.driver
            .action_chain()
            .move_to_element_center(&scores)
            .click()
            .perform()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Moves the pointer onto the button whose accessible name, its `aria-label`, is `label`, e.g.
    /// `"About points"`.
    pub async fn hover_labelled(&self, label: &str) -> WebDriverResult<()> {
        let button = self.labelled(label).first().await?;
        self.uncover(&button).await?;
        self.driver
            .action_chain()
            .move_to_element_center(&button)
            .perform()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Moves the pointer onto the choice of the field at `path` of the form of the phase, with the
    /// list closed.
    pub async fn hover_choice(&self, path: &str) -> WebDriverResult<()> {
        let trigger = self.page.query(By::Css(in_field(path))).first().await?;
        self.bring_in_sight(&trigger).await?;
        self.driver
            .action_chain()
            .move_to_element_center(&trigger)
            .perform()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the choice of the field at `path` of the form of the phase shows what the
    /// plugin chosen does, `text`, or shows it not for `None`; it is said to a screen reader
    /// either way.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_chosen_description(
        &self,
        path: &str,
        text: Option<&str>,
    ) -> WebDriverResult<()> {
        let chosen = in_form(&format!("{}-chosen", field_id(path)));
        match text {
            Some(text) => {
                self.page
                    .expect(
                        By::Css(chosen),
                        |query| query.with_text(text.to_owned()).and_displayed(),
                        &format!("what the plugin chosen does shown: {text:?}"),
                    )
                    .await
            }
            None => {
                self.page
                    .expect(
                        By::Css(chosen),
                        |query| query.and_not_displayed(),
                        "what the plugin chosen does not shown",
                    )
                    .await
            }
        }
    }

    /// Waits until the forms shown mark what differs from what is expected of it, `subjects`, in
    /// order, each the name of a mark's button, e.g. `"Changed: Points for a win"`.
    ///
    /// # Panics
    /// Panics if they do not in time, with the marks they show instead.
    pub async fn expect_marks(&self, subjects: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_accessible_names(By::Css(".toggletip > button.mark"), subjects)
            .await
    }

    /// Waits until the list of plugins open shows what the option chosen does.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_chosen_option_described(&self) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css("[role='option'][aria-selected='true'] .option-description"),
                |query| query.and_displayed(),
                "what the option chosen does, in the list open",
            )
            .await
    }

    /// Waits until the toggletip shown says `text`, ignoring [`ISOLATION_MARKS`], or until none is
    /// shown for `None`.
    ///
    /// # Panics
    /// Panics if it does not in time, or if what it says is cut off or out of the window.
    pub async fn expect_toggletip(&self, text: Option<&str>) -> WebDriverResult<()> {
        let shown = By::Css(".toggletip-text");
        match text {
            Some(text) => {
                let saying = || {
                    let text = text.to_owned();
                    move |found: &str| found.replace(ISOLATION_MARKS, "") == text
                };
                self.page
                    .expect(
                        shown.clone(),
                        |query| query.and_displayed().with_text(saying()),
                        &format!("a toggletip shown saying {text:?}"),
                    )
                    .await?;
                // the middle of each edge (its corners are round) shows the text, not something
                // in front of it or nothing, as where an element scrolling cuts it off or out of
                // the window; waited for, as it shows on the pointer before it is placed
                self.page
                    .expect_script(
                        r#"
                        const [saying] = arguments;
                        const text = [...document.querySelectorAll(".toggletip-text")].find(
                            (text) => text.checkVisibility()
                                && text.innerText.replace(/[\u2068\u2069]/g, "") === saying);
                        if (!text) return "it is not shown";
                        const box = text.getBoundingClientRect();
                        const [x, y] = [(box.left + box.right) / 2, (box.top + box.bottom) / 2];
                        const whole = [[box.left + 1, y], [box.right - 1, y],
                                       [x, box.top + 1], [x, box.bottom - 1]]
                            .every(([x, y]) => text.contains(document.elementFromPoint(x, y)));
                        return whole ? null : `it shows at ${JSON.stringify(box)}`;
                        "#,
                        vec![serde_json::json!(text)],
                        &format!("the toggletip saying {text:?} must show whole"),
                    )
                    .await
            }
            None => {
                let gone = self.page.query(shown).and_displayed();
                assert!(
                    gone.wait_until_gone().await.is_ok(),
                    "a toggletip must not be shown"
                );
                Ok(())
            }
        }
    }

    /// Waits until a toggletip shows, covering none of the issues of the form of the phase.
    ///
    /// # Panics
    /// Panics if it does not in time, with the issues it covers.
    pub async fn expect_toggletip_clear_of_issues(&self) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const shown = [...document.querySelectorAll('.toggletip-text')]
                    .find((text) => text.checkVisibility());
                if (!shown) return 'none shows';
                const text = shown.getBoundingClientRect();
                const covered = [...document.querySelectorAll('.phase-form .issues li')]
                    .map(issue => [issue, issue.getBoundingClientRect()])
                    .filter(([, box]) => box.left < text.right && text.left < box.right
                        && box.top < text.bottom && text.top < box.bottom)
                    .map(([issue]) => issue.textContent);
                return covered.length ? `it covers ${JSON.stringify(covered)}` : null;",
                Vec::new(),
                "the toggletip shown must cover no issue",
            )
            .await
    }

    /// Waits until the button labelled `label` shows and takes a click.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_enabled(&self, label: &str) -> WebDriverResult<()> {
        self.labelled(label)
            .and_displayed()
            .and_enabled()
            .first()
            .await?;
        Ok(())
    }

    /// Waits until the button labelled `label` shows, and expects it to take a click at once.
    ///
    /// # Panics
    /// Panics if it does not show in time, or takes no click when it shows.
    pub async fn expect_enabled_at_once(&self, label: &str) -> WebDriverResult<()> {
        let button = self.labelled(label).and_displayed().first().await?;
        assert!(
            button.is_enabled().await?,
            "{label} takes no click as it shows"
        );
        Ok(())
    }

    /// Waits until the button whose text is `text` is disabled, or says it is unavailable while
    /// staying focusable (`aria-disabled`).
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_disabled(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .query(By::XPath(format!(
                "//button[{}='{text}'][@disabled or @aria-disabled='true']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        Ok(())
    }

    /// Waits until the screen shows why the last action was refused, `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_error(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=alert]:not(:empty)"), &[text])
            .await
    }

    /// Waits until the field whose id is `field` shows why the last action was refused, `text`, as
    /// the only refusal on the screen, and is marked invalid and described by it.
    ///
    /// # Panics
    /// Panics if it does not in time, with what the screen shows instead.
    pub async fn expect_field_error(&self, field: &str, text: &str) -> WebDriverResult<()> {
        self.expect_error(text).await?;
        self.page
            .expect_texts(
                By::Css(format!(
                    "#{field}[aria-invalid=true] ~ [role=alert]#{field}-error"
                )),
                &[text],
            )
            .await?;
        self.page
            .query(By::Css(format!(
                "#{field}[aria-describedby~={field}-error]"
            )))
            .first()
            .await?;
        Ok(())
    }

    /// Copies the table `table`, e.g. `"Group A"`, by its button, and waits until the text put in
    /// the clipboard is `text`.
    pub async fn expect_copied(&self, table: &str, text: &str) -> WebDriverResult<()> {
        // headless Chrome has no clipboard to read back
        self.driver
            .execute(
                "window.copied = null;
                navigator.clipboard.writeText = async (text) => { window.copied = text; };",
                vec![],
            )
            .await?;
        self.click_labelled(&format!("Copy {table} as text"))
            .await?;
        self.page
            .expect_script(
                "return window.copied === arguments[0]
                    ? null : JSON.stringify([window.copied, arguments[0]]);",
                vec![text.into()],
                "the table must be copied as the text it shows",
            )
            .await
    }

    /// Waits until the page laid out for print is headed with `competition`, `place`, e.g.
    /// `"Knockout · Bracket"`, and the time, `as_of` before it, with the year and the minutes.
    pub async fn expect_print_heading(
        &self,
        competition: &str,
        place: &str,
        as_of: &str,
    ) -> WebDriverResult<()> {
        self.page
            .expect_script(
                r#"
                const [competition, place, asOf] = arguments;
                const heading = document.querySelector(".print-heading");
                const lines = heading.innerText.replace(/[\u2068\u2069]/g, "")
                    .split("\n").filter((line) => line.trim());
                const [first, second, time] = lines;
                return lines.length === 3 && first === competition && second === place
                    && time.startsWith(`${asOf} `) && /\b20\d\d\b.*\d:\d\d/.test(time)
                    ? null : lines.join(" / ");
                "#,
                vec![competition.into(), place.into(), as_of.into()],
                "the printed page must be headed with what it shows and the time",
            )
            .await
    }

    /// Waits until the elements `shown` find are displayed and those `hidden` find are not, e.g.
    /// as the page is printed.
    pub async fn expect_displayed(&self, shown: &[&str], hidden: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_script(
                r#"
                const [shown, hidden] = arguments;
                const displayed = (selector) => [...document.querySelectorAll(selector)]
                    .some((element) => element.checkVisibility());
                const missing = shown.filter((selector) => !displayed(selector));
                const extra = hidden.filter(displayed);
                return missing.length || extra.length
                    ? `not displayed: ${missing}; displayed: ${extra}`
                    : null;
                "#,
                vec![serde_json::json!(shown), serde_json::json!(hidden)],
                "the page must display what it shows and nothing it hides",
            )
            .await
    }

    /// Waits until the lines of a list of entrants pasted that were not added are `lines`, each a
    /// sentence of its number, the line and why, at the field of the entrant's name.
    pub async fn expect_lines_refused(&self, lines: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#entrant-name[aria-invalid=true] ~ [role=alert]#entrant-name-error li"),
                lines,
            )
            .await
    }

    /// Unfolds the detail of the refusal shown, and waits until it contains `part`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_error_detail(&self, part: &str) -> WebDriverResult<()> {
        self.page
            .query(By::Css(".error-detail summary"))
            .first()
            .await?
            .click()
            .await?;
        self.page
            .expect(
                By::Css(".error-detail p"),
                |query| query.with_text(StringMatch::new(part).partial()),
                &format!("the detail of the refusal containing {part:?}"),
            )
            .await
    }

    /// Waits until the screen shows no refusal.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_no_error(&self) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=alert]:not(:empty)"), &[])
            .await
    }

    /// Waits until the entry of results shows why what was typed in was not reported, `text`,
    /// below its field.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_result_entry_error(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".result-entry [role=alert]"), &[text])
            .await
    }

    /// Waits until the start says why the competition cannot start, `text`, or says nothing for
    /// `None`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_start_refusal(&self, text: Option<&str>) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Id("start-refusal"), text.as_slice())
            .await
    }

    /// Chooses how a competition without phases is played: the template labelled `label`, or
    /// [`OWN_PHASES`].
    pub async fn choose_how_played(&self, label: &str) -> WebDriverResult<()> {
        self.to_phases().await?;
        let radio = self
            .page
            .query(By::XPath(format!(
                "//fieldset[contains(@class, 'how-played')]//label[{}='{label}']\
                 /input[@type='radio']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        self.click_in_sight(&radio).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the field at `path` of the form of a phase shows the plugin labelled `label`
    /// as chosen.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_chosen(&self, path: &str, label: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(format!("{} > span:first-child", in_field(path))),
                &[label],
            )
            .await
    }

    /// Shows the settings of the level labelled `label` ("Advanced", "Expert") in every form of a
    /// phase from now on, by the choice of the first form shown.
    pub async fn choose_level(&self, label: &str) -> WebDriverResult<()> {
        self.to_phases().await?;
        let radio = self
            .page
            .query(By::XPath(format!(
                "//fieldset[contains(@class, 'levels')]//label[normalize-space()='{label}']\
                 /input[@type='radio']"
            )))
            .first()
            .await?;
        self.click_in_sight(&radio).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the headings of the sections of the form of the phase read `headings`, as shown.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they read instead.
    pub async fn expect_form_sections(&self, headings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".form-section > h3"), headings)
            .await
    }

    /// Waits until the form of the phase says how many settings the level hides that differ from
    /// the defaults, `text`, or says nothing about them for `None`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_hidden_settings(&self, text: Option<&str>) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#hidden-settings, #phases-form .hidden-settings"),
                text.as_slice(),
            )
            .await
    }

    /// Waits until the phases of the basic view say how many settings they hide that differ from
    /// the template or the defaults, `texts`, in order, each a phase that says so.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_basic_hidden_settings(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#phases-form .hidden-settings"), texts)
            .await
    }

    /// Waits until the setup says which template the phases were added by, and which were added
    /// to it or removed from it, `texts`, in order; nothing for no template.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_based_on(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#based-on, #added-to-template, #removed-from-template"),
                texts,
            )
            .await
    }

    /// Waits until the form of the phases before the start shows the phases named `names`, in
    /// order, in the basic view.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_basic_phases(&self, names: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#phases-form ol.basic > li > h3"), names)
            .await
    }

    /// The input of the basic view of the phase named `phase` whose id ends in `id`.
    fn basic_input(phase: &str, id: &str) -> By {
        By::XPath(format!(
            "//ol[contains(@class, 'basic')]/li[h3[{}='{phase}']]\
                 //input[substring(@id, \
                 string-length(@id) - string-length('{id}') + 1) = '{id}']",
            without_isolation_marks("normalize-space()")
        ))
    }

    /// The input of the last place the phase named `phase` takes of its first source in the basic
    /// view.
    fn last_place(phase: &str) -> By {
        By::XPath(format!(
            "//ol[contains(@class, 'basic')]/li[h3[{}='{phase}']]\
             //p[contains(@class, 'basic-source')]//input",
            without_isolation_marks("normalize-space()")
        ))
    }

    /// Waits until the number field at `path` of the phase named `phase` in the basic view shows
    /// `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_in_phase(
        &self,
        phase: &str,
        path: &str,
        text: &str,
    ) -> WebDriverResult<()> {
        self.expect_input(
            Self::basic_input(phase, &format!("-{}", field_id(path))),
            text,
        )
        .await
    }

    /// Waits until the phase named `phase` takes the places up to `text` of its first source in
    /// the basic view.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_last_place_in_phase(&self, phase: &str, text: &str) -> WebDriverResult<()> {
        self.expect_input(Self::last_place(phase), text).await
    }

    /// Waits until the input `by` shows `text`.
    async fn expect_input(&self, by: By, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                by,
                |query| query.with_value(text.to_owned()),
                &format!("the value {text:?}"),
            )
            .await
    }

    /// Enters `text` into the field at `path` of the phase named `phase` in the basic view, as
    /// [`Self::enter`] does in the form of a phase.
    pub async fn enter_in_phase(&self, phase: &str, path: &str, text: &str) -> WebDriverResult<()> {
        let input = self
            .page
            .query(Self::basic_input(phase, &format!("-{}", field_id(path))))
            .first()
            .await?;
        // replaced at once, since clearing it first would be a change of its own, made at once
        input.send_keys(Key::Control + "a").await?;
        input.send_keys(text).await?;
        Page::pause().await;
        input.send_keys(Key::Tab).await?;
        Page::pause().await;
        Ok(())
    }

    /// Chooses the plugin labelled `label` for the field at `path` of the phase named `phase` in
    /// the form of all phases, as [`Self::choose_plugin`] does in the form of a phase.
    pub async fn choose_in_phase(
        &self,
        phase: &str,
        path: &str,
        label: &str,
    ) -> WebDriverResult<()> {
        let id = format!("-{}", field_id(path));
        let trigger = self
            .page
            .query(By::XPath(format!(
                "//ol[contains(@class, 'phases')]/li[h3[{}='{phase}']]\
                 //*[substring(@id, string-length(@id) - string-length('{id}') + 1) = '{id}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        self.click_in_sight(&trigger).await?;
        self.page
            .query(By::Css("[role='listbox'][data-state='open']:focus"))
            .first()
            .await?;
        self.choose_option(label).await
    }

    /// Waits until the forms shown say what followed the last change of each, `texts`, in order,
    /// a sentence each.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_followed(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page.expect_texts(By::Css(".followed p"), texts).await
    }

    /// Enters `text` as the last place the phase named `phase` takes of its first source in the
    /// basic view, e.g. the best 6.
    pub async fn enter_last_place_in_phase(&self, phase: &str, text: &str) -> WebDriverResult<()> {
        let input = self.page.query(Self::last_place(phase)).first().await?;
        // replaced at once, since clearing it first would be a change of its own, made at once
        input.send_keys(Key::Control + "a").await?;
        input.send_keys(text).await?;
        Page::pause().await;
        input.send_keys(Key::Tab).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the only place marked as invalid (`aria-invalid`) in the basic view is described
    /// by `issue`, what is wrong with it.
    ///
    /// # Panics
    /// Panics if it is not in time, with what describes it instead.
    pub async fn expect_invalid_place(&self, issue: &str) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const places = [...document.querySelectorAll(
                    '.basic-source input[aria-invalid=true]')];
                if (places.length !== 1) return `${places.length} places are marked`;
                const description = document.getElementById(
                    places[0].getAttribute('aria-describedby'))?.textContent.trim();
                return description === arguments[0] ? null : `it is described by ${description}`;",
                vec![issue.into()],
                "the only place marked as invalid must be described by its issue",
            )
            .await
    }

    /// Waits until the focus is on a place marked as invalid in the basic view.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on_invalid_place(&self) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(".basic-source input:focus[aria-invalid=true]"),
                |query| query,
                "the focus on the place marked as invalid",
            )
            .await
    }

    /// Names the phase named `phase`, one of several forms shown at once, `name` instead.
    pub async fn rename_in_phase(&self, phase: &str, name: &str) -> WebDriverResult<()> {
        self.enter_in_form(phase, "field-name", name).await
    }

    /// Enters `text` as the place `end`, `"from"` or `"to"`, of the first source of the phase named
    /// `phase`, one of several forms shown at once, as [`Self::enter_place`] does in a single one.
    pub async fn enter_place_in_phase(
        &self,
        phase: &str,
        end: &str,
        text: &str,
    ) -> WebDriverResult<()> {
        self.enter_in_form(phase, &format!("source-0-{end}"), text)
            .await
    }

    /// Enters `text` into the input whose id ends in `id` after a dash, of the form of the phase
    /// named `phase`, one of several shown at once.
    async fn enter_in_form(&self, phase: &str, id: &str, text: &str) -> WebDriverResult<()> {
        let input = self
            .page
            .query(By::XPath(format!(
                "//ol/li[h3[{}='{phase}']]\
                 //input[substring(@id, string-length(@id) - string-length('-{id}') + 1) \
                 = '-{id}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        self.bring_in_sight(&input).await?;
        input.send_keys(Key::Control + "a").await?;
        input.send_keys(text).await?;
        Page::pause().await;
        input.send_keys(Key::Tab).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the choice of how a competition without phases is played is shown, if
    /// `shown`, or else gone.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_how_played(&self, shown: bool) -> WebDriverResult<()> {
        let selector = By::Css("fieldset.how-played");
        if shown {
            self.page
                .expect(selector, |query| query, "the choice of how it is played")
                .await
        } else {
            self.page.expect_texts(selector, &[]).await
        }
    }

    /// Waits until the choice of how a competition without phases is played offers the choices
    /// labelled `labels`, in this order.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it offers instead.
    pub async fn expect_ways_to_play(&self, labels: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("fieldset.how-played label"), labels)
            .await
    }

    /// Waits until the form of the phases before the start shows the forms of the phases named
    /// `names`, in order, above the basic level.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they show instead.
    pub async fn expect_phase_forms(&self, names: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#phases-form ol.phases > li > h3"), names)
            .await?;
        self.page
            .expect(
                By::Css("#phases-form ol.phases > li > .phase-form"),
                |query| query,
                "the forms of the phases",
            )
            .await
    }

    /// Waits until the field at `path` of the form of the phase named `phase`, one of several
    /// shown at once, shows the plugin labelled `label` as chosen, as [`Self::expect_chosen`]
    /// does in the form of a phase.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_chosen_in_phase(
        &self,
        phase: &str,
        path: &str,
        label: &str,
    ) -> WebDriverResult<()> {
        let id = format!("-{}", field_id(path));
        self.page
            .expect_texts(
                By::XPath(format!(
                    "//ol/li[h3[{}='{phase}']]\
                     //*[substring(@id, string-length(@id) - string-length('{id}') + 1) = \
                     '{id}']/span[1]",
                    without_isolation_marks("normalize-space()")
                )),
                &[label],
            )
            .await
    }

    /// Waits until the summary of the phases before the start shows the phases `phases`, each its
    /// name and where its entrants come from.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_phase_list(&self, phases: &[(&str, &str)]) -> WebDriverResult<()> {
        let texts: Vec<_> = phases
            .iter()
            .flat_map(|(name, from)| [*name, *from])
            .collect();
        self.page
            .expect_texts(
                By::Css("#phases > li > h3, #phases > li > p.sources > .from"),
                &texts,
            )
            .await
    }

    /// Adds a further phase, to the form of all phases before the start, which this opens, else in
    /// a dialog, and names it `name`; it starts out at every place of the phase before.
    pub async fn open_new_phase(&self, name: &str) -> WebDriverResult<()> {
        self.to_phases().await?;
        if self.shown(By::Id("edit-phases")).await? {
            self.edit_phases().await?;
        }
        let button = self
            .page
            .query(By::Css("#add-phase, button.add-phase"))
            .and_displayed()
            .first()
            .await?;
        self.click_in_sight(&button).await?;
        // until then the last phase of the form is another one
        self.page
            .expect(
                By::Css(
                    "[role=dialog] #field-name, \
                     #phases-form ol.phases > li:last-child [id$='-field-name']:focus",
                ),
                |query| query,
                "the name of the new phase to enter",
            )
            .await?;
        self.type_phase_name(name).await
    }

    /// Opens the form of all phases, before the start, once they are saved.
    pub async fn edit_phases(&self) -> WebDriverResult<()> {
        self.to_phases().await?;
        self.click("Edit").await?;
        self.page
            .expect(
                By::Id("phases-form"),
                |query| query,
                "the form of the phases",
            )
            .await
    }

    /// Saves the form of all phases, before the start.
    pub async fn save_phases(&self) -> WebDriverResult<()> {
        self.to_phases().await?;
        self.click("Save").await
    }

    /// Answers the question whether to save the changes of the form of all phases, asked as it is
    /// left, by the button `answer`: `"Save"`, `"Discard changes"` or `"Keep editing"`.
    ///
    /// # Panics
    /// Panics if it is not asked in time.
    pub async fn answer_leaving(&self, answer: &str) -> WebDriverResult<()> {
        self.expect_alert_dialog("Save the changes?").await?;
        self.click_in_dialog(answer).await?;
        self.expect_no_alert_dialog().await
    }

    /// Types `name` as the name of the phase of the form shown.
    pub async fn type_phase_name(&self, name: &str) -> WebDriverResult<()> {
        self.to_form().await?;
        let input = self
            .page
            .query(By::Css(in_form("field-name")))
            .and_displayed()
            .first()
            .await?;
        input.send_keys(name).await?;
        Page::pause().await;
        Ok(())
    }

    /// Enters `text` as the place `end`, `"from"` or `"to"`, of the source at `index` of the form
    /// of the phase shown, and leaves the field, which takes it.
    pub async fn enter_place(&self, index: usize, end: &str, text: &str) -> WebDriverResult<()> {
        self.to_form().await?;
        let input = self
            .page
            .query(By::Css(in_form(&format!("source-{index}-{end}"))))
            .and_displayed()
            .first()
            .await?;
        input.clear().await?;
        input.send_keys(format!("{text}\t")).await?;
        Page::pause().await;
        Ok(())
    }

    /// Takes the places of the source at `index` of the form of the phase shown from what the
    /// option `text` of its choice says, e.g. `"the registration"`.
    pub async fn choose_source(&self, index: usize, text: &str) -> WebDriverResult<()> {
        self.to_form().await?;
        let select = self
            .page
            .query(By::Css(in_form(&format!("source-{index}"))))
            .first()
            .await?;
        SelectElement::new(&select)
            .await?
            .select_by_visible_text(text)
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Adds a source to those of the form of the phase shown.
    pub async fn add_source(&self) -> WebDriverResult<()> {
        let add = self
            .page
            .query(By::Css(in_form("add-source")))
            .first()
            .await?;
        self.click_in_sight(&add).await
    }

    /// Waits until the form of the phase shown says `text` of where the places of its source at
    /// `index` lie in the groups of their phase.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_source_in_groups(&self, index: usize, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(in_form(&format!("source-{index}-groups"))), &[text])
            .await
    }

    /// Waits until the form of the phase shown warns of `warnings` about where it takes its
    /// entrants from, in this order.
    ///
    /// # Panics
    /// Panics if it does not in time, with the warnings shown instead.
    pub async fn expect_source_warnings(&self, warnings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(format!("{} li", in_form("source-warnings"))),
                warnings,
            )
            .await
    }

    /// Starts the competition from its overview, going there unless its start is shown, e.g. below
    /// how it is played, and waits until what it opens is shown.
    pub async fn start(&self) -> WebDriverResult<()> {
        if !self.shown(By::Id("start")).await? {
            // the first link of the sidebar and of the bar at the bottom, in any language
            self.click_link(By::Css(
                ".sidebar .nav-list li:first-child > a, .tab-bar > a:first-child",
            ))
            .await?;
        }
        let start = self
            .page
            .query(By::Id("start"))
            .and_displayed()
            .first()
            .await?;
        self.click_in_sight(&start).await?;
        self.expect_place_of_url().await
    }

    /// Saves the phases of the form shown before the start, else adds the phase of the form in the
    /// dialog.
    pub async fn add_phase(&self) -> WebDriverResult<()> {
        self.to_form().await?;
        if self.shown(By::Id("save-phases")).await? {
            self.save_phases().await
        } else {
            self.click("Add phase").await
        }
    }

    /// Goes to how the competition is played, before its start: through the sidebar where the
    /// screen has room for it, else through the tab of the phases in the bar at the bottom.
    pub async fn go_to_how_played(&self) -> WebDriverResult<()> {
        self.follow_place("phases").await
    }

    /// Follows the link of the sidebar, or else of the bar at the bottom, to the place whose
    /// fragment ends in `/<place>`, in any language.
    async fn follow_place(&self, place: &str) -> WebDriverResult<()> {
        self.click_link(By::Css(format!(
            ".sidebar a[href$='/{place}'], .tab-bar a[href$='/{place}']"
        )))
        .await
    }

    /// Goes to the entrants unless the field adding one or their list is shown, in any language.
    pub async fn go_to_entrants(&self) -> WebDriverResult<()> {
        if !self.shown(By::Css("#entrant-name, #entrant-list")).await? {
            self.follow_place("entrants").await?;
        }
        Ok(())
    }

    /// Before the start, goes to how the competition is played from the overview or the entrants,
    /// where no form of a phase is.
    async fn to_phases(&self) -> WebDriverResult<()> {
        if self.shown(By::Css(".checklist, #entrant-name")).await? {
            self.go_to_how_played().await?;
        }
        Ok(())
    }

    /// Goes to the form of the phases as [`Self::to_phases`] does, choosing [`OWN_PHASES`] where
    /// nothing is chosen yet.
    async fn to_form(&self) -> WebDriverResult<()> {
        self.to_phases().await?;
        let choosing = By::Css("fieldset.how-played:not(:has(input:checked))");
        if self.shown(choosing).await? {
            // by its id, in any language
            let radio = self.page.query(By::Id("own-phases")).first().await?;
            self.click_in_sight(&radio).await?;
            self.page
                .expect(
                    By::Id("phases-form"),
                    |query| query,
                    "the form of the phases",
                )
                .await?;
        }
        Ok(())
    }

    /// Whether an element `by` finds is displayed now.
    async fn shown(&self, by: By) -> WebDriverResult<bool> {
        // what is found may be drawn anew before it is asked, e.g. right after a change of language
        let mut attempts = 3;
        'found: loop {
            for element in self.driver.find_all(by.clone()).await? {
                match element.is_displayed().await {
                    Ok(true) => return Ok(true),
                    Ok(false) => {}
                    Err(error) if attempts > 1 && error.to_string().contains("stale") => {
                        attempts -= 1;
                        continue 'found;
                    }
                    Err(error) => return Err(error),
                }
            }
            return Ok(false);
        }
    }

    /// Waits until the steps of the checklist before the start that are done are those titled
    /// `titles`, in this order.
    ///
    /// # Panics
    /// Panics if they are not in time, with those done instead.
    pub async fn expect_steps_done(&self, titles: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const done = [...document.querySelectorAll('.checklist .step.done h3')]
                    .map((title) => title.firstChild.textContent);
                return JSON.stringify(done) === JSON.stringify(arguments[0])
                    ? null : `the steps done are ${JSON.stringify(done)}`;",
                vec![serde_json::json!(titles)],
                &format!("the steps done must be {titles:?}"),
            )
            .await
    }

    /// Waits until what needs the operator now, as the overview of a started competition says it,
    /// is `texts`: the buttons of what the phases need, then how many matches are ready, or that
    /// nothing needs them.
    ///
    /// # Panics
    /// Panics if it is not in time, with what it says instead.
    pub async fn expect_needs(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(
                    ".needs .due > li > button, .needs .due .pair-round > button, \
                     .needs-ready p, .needs .empty",
                ),
                texts,
            )
            .await
    }

    /// Waits until the list of the phases says `texts` beside them, in this order: how far each
    /// is, e.g. `"Round 2 of 3 · 3/6 played"`, or what it waits for.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_phase_progress(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".phase-list .nav-count"), texts)
            .await
    }

    /// Waits until the podium of the overview of a finished competition names `names`, best
    /// first.
    ///
    /// # Panics
    /// Panics if it does not in time, with the names it shows instead.
    pub async fn expect_overview_podium(&self, names: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".podium-list .name"), names)
            .await
    }

    /// Goes to the place of the competition whose link says `text`: a phase, the ranking,
    /// `"Overview"`, `"Entrants"` or `"Phases"` (their list); through the sidebar where the
    /// screen has room for it, else through the bar at the bottom and, for a phase or the
    /// ranking, the list of phases (the bar leads to the only phase where there is one).
    pub async fn go_to(&self, text: &str) -> WebDriverResult<()> {
        let label = without_isolation_marks("normalize-space(span[contains(@class,'nav-label')])");
        let in_sidebar = By::XPath(format!(
            "//nav[contains(@class,'sidebar')]//a[{label}='{text}']"
        ));
        if self
            .driver
            .find(By::Css(".sidebar"))
            .await?
            .is_displayed()
            .await?
        {
            return self.click_link(in_sidebar).await;
        }
        let in_tab_bar = By::XPath(format!(
            "//nav[contains(@class,'tab-bar')]//a[{label}='{text}']"
        ));
        if !self.driver.find_all(in_tab_bar.clone()).await?.is_empty() {
            return self.click_link(in_tab_bar).await;
        }
        self.click_link(By::XPath(format!(
            "//nav[contains(@class,'tab-bar')]//a[{label}='Phases']"
        )))
        .await?;
        // the tab leads to the only phase where there is one, else to the list of phases
        if !self.shown(By::Css("ul.phase-list")).await? {
            return Ok(());
        }
        self.click_link(By::XPath(format!(
            "//ul[contains(@class,'phase-list')]//a[{label}='{text}']"
        )))
        .await
    }

    /// Clicks the link `by` finds to a place of the competition, once it is displayed, and waits
    /// until that place is shown.
    async fn click_link(&self, by: By) -> WebDriverResult<()> {
        // the links are drawn anew as the phases change, e.g. right after a start, which may leave
        // the link found stale before the click
        let mut attempts = 3;
        loop {
            let link = self.page.query(by.clone()).and_displayed().first().await?;
            match self.click_in_sight(&link).await {
                Err(error) if attempts > 1 && error.to_string().contains("stale") => attempts -= 1,
                Err(error) => return Err(error),
                Ok(()) => return self.expect_place_of_url().await,
            }
        }
    }

    /// Waits until the page shows the place of the competition its URL names: a link, or a start,
    /// changes only the URL, which the page follows a moment later. The sidebar, there if hidden on
    /// a phone too, marks the place shown, a phase whatever its view, and nothing on the list of
    /// phases, to which it has no link once started.
    async fn expect_place_of_url(&self) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const placeOf = (url) => url.hash.split('/')[1] ?? 'overview';
                const links = [...document.querySelectorAll('.sidebar .nav-list a')];
                const named = placeOf(location);
                const current = links.find((link) => link.ariaCurrent === 'page');
                const shown = current ? placeOf(current) : links.length > 0 ? 'phases' : 'none';
                // a view named without its phase is of the one shown
                const view = named !== 'phases' && !links.some((link) => placeOf(link) === named);
                return shown === named || (view && shown.match(/^[0-9]+$/))
                    ? null : `the place shown is ${shown}, not ${named}`;",
                Vec::new(),
                "at the place its URL names",
            )
            .await
    }

    /// Goes to the phase or the ranking whose link says `text`, see [`Self::go_to`].
    pub async fn go_to_phase(&self, text: &str) -> WebDriverResult<()> {
        self.go_to(text).await
    }

    /// Shows the view `label` of the phase shown, e.g. `"Standings"` or `"Bracket"`, by its tab,
    /// unless it is shown already.
    pub async fn show_view(&self, label: &str) -> WebDriverResult<()> {
        self.leave_floor().await?;
        let tab = self
            .page
            .query(By::XPath(format!(
                "//nav[contains(@class,'view-switch')]//a[normalize-space()='{label}']"
            )))
            .and_displayed()
            .first()
            .await?;
        if tab.attr("aria-current").await?.is_none() {
            self.click_in_sight(&tab).await?;
        }
        self.expect_view(label).await
    }

    /// Runs `look` with the view of the phase shown whose URL ends in `view`, e.g.
    /// `"standings"`, shown by its tab in whatever language, as an operator looks at it, then
    /// shows the view shown before again; from the floor, that of the phase under way (see
    /// [`leave_floor`](Self::leave_floor)), then the floor again; runs it on what is shown where
    /// no phase with views is.
    async fn in_view<T>(
        &self,
        view: &str,
        look: impl AsyncFnOnce() -> WebDriverResult<T>,
    ) -> WebDriverResult<T> {
        if !self.floor_shown().await? {
            return self.in_phase_view(view, look).await;
        }
        let floor = self
            .driver
            .execute("return location.hash;", Vec::new())
            .await?
            .convert::<String>()?;
        self.leave_floor().await?;
        let looked = self.in_phase_view(view, look).await?;
        // back to the floor as it was filtered, as the browser's back would go
        self.driver
            .execute("location.hash = arguments[0];", vec![floor.into()])
            .await?;
        self.page
            .query(By::Css("section.floor"))
            .and_displayed()
            .first()
            .await?;
        Ok(looked)
    }

    /// Runs `look` as [`in_view`](Self::in_view) does where the floor is not shown.
    async fn in_phase_view<T>(
        &self,
        view: &str,
        look: impl AsyncFnOnce() -> WebDriverResult<T>,
    ) -> WebDriverResult<T> {
        let current = By::Css(".view-switch a[aria-current=page]");
        let before = match self.driver.find_all(current).await?.first() {
            Some(tab) => tab.attr("href").await?.unwrap_or_default(),
            None => return look().await,
        };
        if before.ends_with(&format!("/{view}")) || before.contains(&format!("/{view}/")) {
            return look().await;
        }
        self.click_tab(&format!(".view-switch a[href*='/{view}']"))
            .await?;
        let looked = look().await?;
        self.click_tab(&format!(".view-switch a[href='{before}']"))
            .await?;
        Ok(looked)
    }

    /// Shows the rounds of the phase shown by their tab, where they are not shown, to act on its
    /// matches; on the floor, those of the phase under way.
    async fn show_rounds(&self) -> WebDriverResult<()> {
        self.leave_floor().await?;
        let current = By::Css(".view-switch a[aria-current=page]");
        if let Some(tab) = self.driver.find_all(current).await?.first()
            && !tab
                .attr("href")
                .await?
                .unwrap_or_default()
                .contains("/rounds")
        {
            self.click_tab(".view-switch a[href*='/rounds']").await?;
        }
        Ok(())
    }

    /// Whether the floor, the competition's matches, is shown, once the page shows the place its
    /// URL names.
    async fn floor_shown(&self) -> WebDriverResult<bool> {
        self.expect_place_of_url().await?;
        Ok(!self
            .driver
            .find_all(By::Css("section.floor"))
            .await?
            .is_empty())
    }

    /// Shows the floor, the competition's matches, where it is not shown, by its link in the
    /// sidebar or in the bar at the bottom, in any language, whatever its badge says.
    pub async fn show_floor(&self) -> WebDriverResult<()> {
        if !self.floor_shown().await? {
            self.click_link(By::Css(
                ".sidebar a[href$='/matches'], .tab-bar a[href$='/matches']",
            ))
            .await?;
        }
        Ok(())
    }

    /// Shows on the floor the matches of the phase or group whose option of *Phase* reads
    /// `label`, e.g. `"1 · Round robin · Group A"`, or `"All phases"`.
    pub async fn show_matches_of(&self, label: &str) -> WebDriverResult<()> {
        self.show_floor().await?;
        self.page
            .query(By::XPath(format!(
                "//select[@id='floor-filter']/option[{}='{label}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?
            .click()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the floor's matches ready say where each is played, e.g. `"Group A"`, one text
    /// per match, most urgent first.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_ready_places(&self, places: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#match-list .match:not(.out-of-turn, .blocked) .context"),
                places,
            )
            .await
    }

    /// Waits until the floor's heading of the matches played, if any are, and that of those to play
    /// next read `headings`, e.g. `["Playing (1)", "Upcoming (9) · 3 ready"]`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they read instead.
    pub async fn expect_floor_headings(&self, headings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#playing, #upcoming"), headings)
            .await
    }

    /// Lists the courts named `name` and a number, as many as `count` says, or one named `name` if
    /// it is empty, in the dialog of the floor, which it closes again.
    pub async fn list_courts(&self, name: &str, count: &str) -> WebDriverResult<()> {
        self.show_floor().await?;
        self.click("Courts and tables").await?;
        self.type_court(name, count).await?;
        self.click_in_dialog("Add").await?;
        self.click_in_dialog("Close").await?;
        self.expect_no_dialog().await
    }

    /// Plays a round at once, by board, as chosen in the dialog of the courts, which it closes
    /// again.
    pub async fn play_round_at_once(&self) -> WebDriverResult<()> {
        self.show_floor().await?;
        self.click("Courts and tables").await?;
        let choice = self.page.query(By::Id("round-at-once")).first().await?;
        self.click_in_sight(&choice).await?;
        self.expect_announcement("A round is played at once, by board.")
            .await?;
        self.click_in_dialog("Close").await?;
        self.expect_no_dialog().await
    }

    /// Waits until the matches listed are played at `boards`, in order.
    ///
    /// # Panics
    /// Panics if they are not in time, with their boards instead.
    pub async fn expect_boards(&self, boards: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".match-list .board"), boards)
            .await
    }

    /// Types `name` and `count` into the dialog of the courts open, without adding them.
    pub async fn type_court(&self, name: &str, count: &str) -> WebDriverResult<()> {
        for (field, text) in [("court-name", name), ("court-count", count)] {
            let input = self.page.query(By::Id(field)).first().await?;
            input.clear().await?;
            input.send_keys(text).await?;
        }
        Page::pause().await;
        Ok(())
    }

    /// Waits until the courts listed in the dialog open are `names`, in order.
    ///
    /// # Panics
    /// Panics if they are not in time, with those listed instead.
    pub async fn expect_courts(&self, names: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#court-list .court-name"), names)
            .await
    }

    /// Waits until the floor lists a match being played on each of `courts`, in order.
    ///
    /// # Panics
    /// Panics if it does not in time, with the courts of those listed instead.
    pub async fn expect_playing(&self, courts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#playing-list .court"), courts)
            .await
    }

    /// Waits until the floor's matches ready offer to be sent to `courts`, a button each, in order.
    ///
    /// # Panics
    /// Panics if they do not in time, with those they offer instead.
    pub async fn expect_send_buttons(&self, courts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#match-list .match:not(.out-of-turn) .send"),
                courts,
            )
            .await
    }

    /// Reports the first match played on a court as won by its first side, whoever the draw put
    /// there.
    pub async fn win_first_playing(&self) -> WebDriverResult<()> {
        self.win_first_in("#playing-list").await
    }

    /// Reports the first match ready as won by its first side, whoever the draw put there.
    pub async fn win_first_ready(&self) -> WebDriverResult<()> {
        self.win_first_in("#match-list").await
    }

    async fn win_first_in(&self, list: &str) -> WebDriverResult<()> {
        let button = self
            .page
            .query(By::Css(format!("{list} .win.a")))
            .and_displayed()
            .first()
            .await?;
        self.click_in_sight(&button).await
    }

    /// Waits until the floor's matches ready say why they come first, e.g. `"3 matches left
    /// each"`, those that say it, in order.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_ready_notes(&self, notes: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#match-list .match:not(.out-of-turn, .blocked) .note"),
                notes,
            )
            .await
    }

    /// Waits until the numbers of the matches to play next are `numbers`, in order.
    ///
    /// # Panics
    /// Panics if they are not in time, with those listed instead.
    pub async fn expect_upcoming(&self, numbers: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#match-list .match-label .number"), numbers)
            .await
    }

    /// Waits until the floor's matches that another match of a player comes before say so, e.g.
    /// `"after match 1"`, in order.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_out_of_turn(&self, notes: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#match-list .out-of-turn .note"), notes)
            .await
    }

    /// Waits until the sides not known yet of the floor's matches of a bracket still to come say
    /// where they come from, e.g. `"Winner of match 1"`, by match.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_sides_to_come(&self, sides: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#match-list .to-come .side.pending"), sides)
            .await
    }

    /// Waits until the only match of the floor that cannot start is one a player of which, any of
    /// `players`, plays the match numbered `number`, as it says without offering to start.
    ///
    /// # Panics
    /// Panics if it is not in time, with what is said instead.
    pub async fn expect_blocked_by(&self, players: &[&str], number: usize) -> WebDriverResult<()> {
        let notes: Vec<_> = players
            .iter()
            .map(|player| [format!("playing now: {player} (match {number})")])
            .collect();
        let notes: Vec<_> = notes.iter().map(|[note]| [note.as_str()]).collect();
        let notes: Vec<&[&str]> = notes.iter().map(<[_; 1]>::as_slice).collect();
        self.page
            .expect_texts_of(By::Css("#match-list .blocked .note"), &notes)
            .await?;
        self.page
            .expect_texts(By::Css("#match-list .blocked .send-buttons"), &[])
            .await
    }

    /// Goes from the floor to the phase under way, the first where several are, else the last
    /// phase, as an operator looks at the phase whose matches they play; nothing elsewhere.
    async fn leave_floor(&self) -> WebDriverResult<()> {
        if !self.floor_shown().await? {
            return Ok(());
        }
        // the link to the phase in the sidebar, which is there, if hidden, on a phone too; the
        // phone's bar leads to it through the list of phases, named in the language chosen
        self.driver
            .execute(
                "const links = [...document.querySelectorAll('.sidebar a.phase-link')]
                    .filter((link) => !link.href.endsWith('/ranking'));
                 const link = links.find((link) => link.querySelector('.phase-state.live'))
                    ?? links[links.length - 1];
                 link.click();",
                Vec::new(),
            )
            .await?;
        self.page
            .query(By::Css(".view-switch"))
            .and_displayed()
            .first()
            .await?;
        Ok(())
    }

    /// Clicks the tab `css` finds, and waits until it is the one shown.
    async fn click_tab(&self, css: &str) -> WebDriverResult<()> {
        let tab = self
            .page
            .query(By::Css(css))
            .and_displayed()
            .first()
            .await?;
        self.click_in_sight(&tab).await?;
        self.page
            .query(By::Css(format!("{css}[aria-current=page]")))
            .first()
            .await?;
        Ok(())
    }

    /// Waits until the sidebar links to `names`, the phases and last the ranking, the one shown
    /// being `current`, if any.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_phase_links(&self, names: &[&str], current: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".sidebar a.phase-link > .nav-label"), names)
            .await?;
        let current: &[&str] = if current.is_empty() { &[] } else { &[current] };
        self.page
            .expect_texts(
                By::Css(".sidebar a.phase-link[aria-current=page] > .nav-label"),
                current,
            )
            .await
    }

    /// Waits until the sidebar counts `counts` beside its phases, in this order: the matches
    /// played of all, e.g. `"1/6"`, for each phase that has any.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_phase_counts(&self, counts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".sidebar a.phase-link > .nav-count"), counts)
            .await
    }

    /// Waits until the bar on top is headed `title`, the place shown, e.g. a phase or
    /// `"Ranking"`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_place(&self, title: &str) -> WebDriverResult<()> {
        self.page.expect_texts(By::Css(".bar h1"), &[title]).await
    }

    /// Waits until the lines below the rows of the standings going on say `texts`, best first,
    /// e.g. `"Places 1–2 go on to Final"`; those of the comparison across the groups too, after
    /// those of the groups.
    ///
    /// # Panics
    /// Panics if they do not in time.
    pub async fn expect_cuts(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(By::Css(".standing-list tr.cut .cut-where"), texts)
                .await
        })
        .await
    }

    /// Waits until the lines below the rows of the standings going on name as many teams the lot
    /// put below them, tied with the last row above, as `teams` says, each line in the order of
    /// [`Self::expect_cuts`].
    ///
    /// # Panics
    /// Panics if they do not in time.
    pub async fn expect_ties_below_cuts(&self, teams: &[usize]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            let script = "const found = [...document.querySelectorAll('.standing-list tr.cut')]
                    .map(cut => Number(cut.querySelector('.cut-lot')?.dataset.teams ?? 0));
                return JSON.stringify(found) === JSON.stringify(arguments[0])
                    ? null
                    : `they name ${JSON.stringify(found)}`;";
            self.page
                .expect_script(
                    script,
                    vec![serde_json::json!(teams)],
                    &format!(
                        "the lines below the rows going on must name {teams:?} teams below by lot"
                    ),
                )
                .await
        })
        .await
    }

    /// Waits until the rounds show a card per division under the headings `headings`, as they do
    /// where the phase has several divisions.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_round_cards(&self, headings: &[&str]) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_texts(By::Css(".division-rounds .card-heading h3"), headings)
                .await
        })
        .await
    }

    /// Waits until the card of the division headed `heading` among the rounds shows the rounds
    /// `rounds`, in order, each by its name and its state, e.g. "Round 1 finished", a round folded
    /// by its name alone.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_rounds_of(&self, heading: &str, rounds: &[&str]) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_script(
                    r#"
                    const [heading, rounds] = arguments;
                    // as it reads, without the marks isolating a variable
                    const text = (element) => element.textContent
                        .replace(/[\u2068\u2069]/g, "")
                        .replace(/\s+/g, " ")
                        .trim();
                    const card = [...document.querySelectorAll(".division-rounds > section")]
                        .find((card) => text(card.querySelector("h3")) === heading);
                    const found = card
                        ? [...card.querySelectorAll(".round-name")].map(text)
                        : [];
                    return JSON.stringify(found) === JSON.stringify(rounds)
                        ? null
                        : JSON.stringify(found);
                    "#,
                    vec![heading.into(), rounds.into()],
                    &format!("the card {heading} must show the rounds {rounds:?}"),
                )
                .await
        })
        .await
    }

    /// Waits until the standings shown are under the headings `headings`, one card per
    /// division, e.g. `"Group A"`, or `"Standings"` for a phase of one division.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_standings_headings(&self, headings: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(By::Css("h2[id^='standings']"), headings)
                .await
        })
        .await
    }

    /// Waits until the headers of the columns of the standings of the division of the letter
    /// `letter` are `headers`, in order, e.g. `"Rank"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the headers shown instead.
    pub async fn expect_division_standings_headers(
        &self,
        letter: char,
        headers: &[&str],
    ) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            let letter = letter.to_ascii_lowercase();
            self.page
                .expect_texts(
                    By::Css(format!("#standing-list-{letter} thead th")),
                    headers,
                )
                .await
        })
        .await
    }

    /// Waits until the standings of the division of the letter `letter`, e.g. `Some('A')`, or
    /// those of the only division for `None`, list the entrants `names`, in any order.
    ///
    /// # Panics
    /// Panics if they do not in time, with the entrants listed instead.
    pub async fn expect_standings_entrants(
        &self,
        letter: Option<char>,
        names: &[&str],
    ) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            let suffix = letter.map_or_else(String::new, |letter| {
                format!("-{}", letter.to_ascii_lowercase())
            });
            self.page
                .expect_script(
                    &format!(
                        "const marks = /[{}]/g;
                        const shown = [...document.querySelectorAll(
                            '#standing-list{suffix} tbody th.name')]
                            .map((name) => name.textContent.replace(marks, '').trim())
                            .sort();
                        return JSON.stringify(shown) === JSON.stringify([...arguments[0]].sort())
                            ? null : `it lists ${{shown.join(', ')}}`;",
                        ISOLATION_MARKS.iter().collect::<String>()
                    ),
                    vec![serde_json::json!(names)],
                    &format!("the standings {suffix} must list {names:?}"),
                )
                .await
        })
        .await
    }

    /// Waits until the headers of the columns of the cards comparing a place across the groups
    /// are `headers`, in order, those of each card after those of the one before.
    ///
    /// # Panics
    /// Panics if they are not in time, with the headers shown instead.
    pub async fn expect_compared_headers(&self, headers: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(By::Css(".compared-list thead th"), headers)
                .await
        })
        .await
    }

    /// Waits until the cards comparing a place across the groups are those under `headings`,
    /// each listing as many rows as `rows` says.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_compared(&self, headings: &[&str], rows: usize) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(By::Css(".compared h2"), headings)
                .await?;
            // the lines below the rows going on are rows too
            let compared = By::Css(".compared-list tbody tr:not(.cut)");
            self.page
                .expect(
                    compared.clone(),
                    |query| query.and_displayed(),
                    "the rows compared",
                )
                .await?;
            let found = self.driver.find_all(compared).await?;
            assert_eq!(found.len(), rows, "the rows compared");
            Ok(())
        })
        .await
    }

    /// Waits until the ranking of the competition lists `rows`, best first, each its place, names
    /// and the phase reached, e.g. `"1 Alice Final"`.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_ranking(&self, rows: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#ranking-list tbody tr"), rows)
            .await
    }

    /// Shows the ratings of the entrants, by the switch above them.
    pub async fn show_ratings(&self) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        self.toggle("Ratings").await
    }

    /// Rates the entrant `name` by typing `rating` into its field, which the ratings shown have,
    /// and leaving it, as the field takes the rating.
    pub async fn rate_entrant(&self, name: &str, rating: &str) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        let input = self
            .page
            .query(By::XPath(format!(
                "//input[{}='Rating of {name}']",
                without_isolation_marks("@aria-label")
            )))
            .and_enabled()
            .first()
            .await?;
        self.bring_in_sight(&input).await?;
        input.clear().await?;
        input.send_keys(rating).await?;
        Page::pause().await;
        input.send_keys(Key::Enter).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the seeds of the entrants listed, in this order, are `seeds`, e.g. `"#1"`,
    /// empty for an entrant without a rating.
    ///
    /// # Panics
    /// Panics if they are not in time, with the seeds shown instead.
    pub async fn expect_seeds(&self, seeds: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const shown = [...document.querySelectorAll('#entrant-list .seed')]
                    .map((seed) => seed.querySelector('[aria-hidden]')?.textContent ?? '');
                return JSON.stringify(shown) === JSON.stringify(arguments[0])
                    ? null : `the seeds are ${JSON.stringify(shown)}`;",
                vec![serde_json::json!(seeds)],
                &format!("the seeds must be {seeds:?}"),
            )
            .await
    }

    /// Waits until the ratings in the fields of the entrants listed, in this order, are `ratings`,
    /// empty for an entrant without one.
    ///
    /// # Panics
    /// Panics if they are not in time, with the ratings shown instead.
    pub async fn expect_ratings(&self, ratings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const shown = [...document.querySelectorAll('#entrant-list input.rating')]
                    .map((input) => input.value);
                return JSON.stringify(shown) === JSON.stringify(arguments[0])
                    ? null : `the ratings are ${JSON.stringify(shown)}`;",
                vec![serde_json::json!(ratings)],
                &format!("the ratings must be {ratings:?}"),
            )
            .await
    }

    /// Waits until the matches listed pair the entrants of `pairings`, each pair either way round
    /// and in any order: a test must not depend on the sides.
    ///
    /// # Panics
    /// Panics if they do not in time, with the pairings listed instead.
    pub async fn expect_pairings(&self, pairings: &[(&str, &str)]) -> WebDriverResult<()> {
        let expected: Vec<[&str; 2]> = pairings.iter().map(|&(a, b)| [a, b]).collect();
        self.page
            .expect_script(
                &format!(
                    "const marks = /[{}]/g;
                    const normal = (pairs) => pairs
                        .map((pair) => JSON.stringify([...pair].sort()))
                        .sort();
                    const shown = normal([...document.querySelectorAll('#match-list li.match')]
                        .map((match) => [...match.querySelectorAll('.side .team-name')]
                            .map((side) => side.textContent.replace(marks, '').trim())));
                    return JSON.stringify(shown) === JSON.stringify(normal(arguments[0]))
                        ? null : `the pairings are ${{shown.join(', ')}}`;",
                    ISOLATION_MARKS.iter().collect::<String>()
                ),
                vec![serde_json::json!(expected)],
                &format!("the matches must pair {pairings:?}"),
            )
            .await
    }

    /// Waits until the rows of the standings name teams of `sizes` members, in this order, the
    /// members of a team joined by `&`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the sizes shown instead.
    pub async fn expect_standings_team_sizes(&self, sizes: &[usize]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_script(
                    "const shown = [...document.querySelectorAll('#standing-list tbody th.name')]
                        .map((name) => name.textContent.split(' & ').length);
                    return JSON.stringify(shown) === JSON.stringify(arguments[0])
                        ? null : `the teams have ${shown.join(', ')} members`;",
                    vec![serde_json::json!(sizes)],
                    &format!("the standings must list teams of {sizes:?} members"),
                )
                .await
        })
        .await
    }

    /// The number of the first match listed and the name of the last member of its first side,
    /// which names the side as well as any other member.
    ///
    /// # Panics
    /// Panics if no match is listed.
    pub async fn last_member_of_first_side(&self) -> WebDriverResult<(String, String)> {
        let found = self
            .driver
            .execute(
                &format!(
                    "const marks = /[{}]/g;
                    const match = document.querySelector('#match-list li.match');
                    const side = match.querySelector('.side .team-name').textContent
                        .replace(marks, '');
                    return [match.querySelector('.number').textContent.trim(),
                        side.split(' & ').pop().trim()];",
                    ISOLATION_MARKS.iter().collect::<String>()
                ),
                Vec::new(),
            )
            .await?
            .json()
            .clone();
        let [number, name]: [String; 2] =
            serde_json::from_value(found).expect("a match with a side is listed");
        Ok((number, name))
    }

    /// Waits until the entrants listed are `names`, in this order.
    ///
    /// # Panics
    /// Panics if they are not in time, with those listed instead.
    pub async fn expect_entrants(&self, names: &[&str]) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        self.page
            .expect_texts(By::Css("#entrant-list .name"), names)
            .await
    }

    /// Waits until the matches of the round shown are those numbered `numbers`, in this order.
    ///
    /// # Panics
    /// Panics if they are not in time, with the numbers shown instead.
    pub async fn expect_matches(&self, numbers: &[&str]) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_texts(By::Css("#match-list .number"), numbers)
                .await
        })
        .await
    }

    /// Shows the rounds of the phase, and waits until the rounds to choose from show.
    ///
    /// # Panics
    /// Panics if they do not in time.
    pub async fn show_by_round(&self) -> WebDriverResult<()> {
        self.show_rounds().await?;
        self.page
            .expect(
                By::Css("select#round"),
                |query| query.and_displayed(),
                "the rounds to choose from",
            )
            .await
    }

    /// Shows the matches of the round whose option reads `text`, e.g. `"Round 2 (2 open)"`, while
    /// the matches are shown by round.
    pub async fn choose_round(&self, text: &str) -> WebDriverResult<()> {
        self.show_rounds().await?;
        self.page
            .query(By::XPath(format!(
                "//select[@id='round']/option[{}='{text}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?
            .click()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the rounds to choose from, while the matches are shown by round, read `texts`,
    /// e.g. `"Round 2 (2 open)"`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they read instead.
    pub async fn expect_round_options(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_texts(By::Css("select#round option"), texts)
                .await
        })
        .await
    }

    /// Waits until the cells of the column of the standings whose header starts with `header` are
    /// `cells`, best first.
    ///
    /// # Panics
    /// Panics if there is no such column, or its cells are not `cells` in time, with what they are
    /// instead.
    pub async fn expect_standings_cells(
        &self,
        header: &str,
        cells: &[&str],
    ) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            let headers = self
                .page
                .query(By::Css("#standing-list thead th"))
                .all_from_selector_required()
                .await?;
            let mut column = None;
            for (index, th) in headers.iter().enumerate() {
                if th.text().await?.starts_with(header) {
                    column = Some(index + 1);
                    break;
                }
            }
            let column =
                column.unwrap_or_else(|| panic!("the standings have no column {header:?}"));
            self.page
                .expect_texts(
                    By::Css(format!("#standing-list tbody tr > :nth-child({column})")),
                    cells,
                )
                .await
        })
        .await
    }

    /// Waits until the results of the matches of the round shown that have one are `results`, in
    /// the order of the matches, e.g. `"Alice won"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the results shown instead.
    pub async fn expect_results(&self, results: &[&str]) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_texts(By::Css("#match-list .result"), results)
                .await
        })
        .await
    }

    /// Waits until the match of the round shown that has a result has the scores `scores`, read
    /// from either side, e.g. `"21–17 19–21"` or `"17–21 21–19"`, or `"2–1 (21–17 19–21 21–15)"`
    /// with the games won: a test must not depend on the sides.
    ///
    /// # Panics
    /// Panics if it does not in time, with the results shown instead.
    pub async fn expect_scores_either_way(&self, scores: &str) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_texts_of(
                    By::Css("#match-list .result"),
                    &[&[scores], &[&mirrored(scores)]],
                )
                .await
        })
        .await
    }

    /// Waits until the bracket shows the scores `scores` of its one finished match, read from
    /// either side, as [`Self::expect_scores_either_way`] does in the list of matches.
    ///
    /// # Panics
    /// Panics if it does not in time, with the scores shown instead.
    pub async fn expect_bracket_scores_either_way(&self, scores: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts_of(
                By::Css(".bracket .scores"),
                &[&[scores], &[&mirrored(scores)]],
            )
            .await
    }

    /// Waits until the matches of the list shown that have a result are those numbered `numbers`,
    /// in this order, whoever won them.
    ///
    /// # Panics
    /// Panics if they are not in time, with the numbers shown instead.
    pub async fn expect_finished(&self, numbers: &[&str]) -> WebDriverResult<()> {
        self.in_view("rounds", async || {
            self.page
                .expect_texts(By::Css("#match-list > li:has(.result) .number"), numbers)
                .await
        })
        .await
    }

    /// Waits until `count` matches listed mark the roles of their sides, side A by a light square
    /// and side B by a dark one, each on the first line of the name after it, and no other match
    /// marks any.
    ///
    /// # Panics
    /// Panics if they do not in time, with what is wrong instead.
    pub async fn expect_role_marks(&self, count: usize) -> WebDriverResult<()> {
        self.page
            .expect_script(
                r##"
                const marks = [...document.querySelectorAll("#match-list .side .role-mark")];
                if (marks.length !== 2 * arguments[0]) return `there are ${marks.length} marks`;
                for (const mark of marks) {
                    const side = mark.closest(".side");
                    const kind = side.classList.contains("a") ? "first" : "second";
                    if (!mark.classList.contains(kind)) return `${side.className} is not ${kind}`;
                    const box = mark.getBoundingClientRect();
                    const line = side.querySelector(".team-name").getClientRects()[0];
                    if (box.width === 0) return "a mark is not shown";
                    if (box.right > line.left || box.bottom <= line.top || box.top >= line.bottom)
                        return `a mark is not before ${side.textContent}`;
                }
                return null;
                "##,
                vec![serde_json::json!(count)],
                &format!("{count} matches must mark the roles of their sides"),
            )
            .await
    }

    /// Waits until the points before the round that the sides of the matches listed show are
    /// `points`, e.g. `"(1)"`, sorted: a test must not depend on the sides.
    ///
    /// # Panics
    /// Panics if they are not in time, with those shown instead.
    pub async fn expect_points_before(&self, points: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const shown = [...document.querySelectorAll(
                        '#match-list .side .points-before [aria-hidden]')]
                    .map((points) => points.textContent).sort();
                return JSON.stringify(shown) === JSON.stringify(arguments[0])
                    ? null : `they are ${shown.join(' ')}`;",
                vec![serde_json::json!(points)],
                &format!("the points before the round must be {points:?}"),
            )
            .await
    }

    /// Waits until the first match shown with a winner looks played rather than like a
    /// placeholder, with a solid border, and its loser's name recedes behind the winner's: another
    /// colour, and no bolder.
    ///
    /// # Panics
    /// Panics if it does not in time, with how it looks instead.
    pub async fn expect_finished_card_looks_played(&self) -> WebDriverResult<()> {
        self.page
            .expect_script(
                r##"
                const card = document.querySelector("#match-list > li:has(.winner)");
                if (!card) return "there is none";
                const style = (selector) => getComputedStyle(card.querySelector(selector));
                const [winner, loser] = [style(".side.winner"), style(".side:not(.winner)")];
                const border = getComputedStyle(card).borderTopStyle;
                const played = border === "solid" && winner.color !== loser.color
                    && Number(loser.fontWeight) <= Number(winner.fontWeight);
                return played ? null : JSON.stringify({
                    border,
                    winner: [winner.color, winner.fontWeight],
                    loser: [loser.color, loser.fontWeight],
                });
                "##,
                Vec::new(),
                "a match played must have a solid border and a loser receding",
            )
            .await
    }

    /// Waits until the stages of the matches of the round shown are `stages`, in the order of the
    /// matches, e.g. `"Semifinals"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the stages shown instead.
    pub async fn expect_stages(&self, stages: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#match-list .stage"), stages)
            .await
    }

    /// Waits until the stages the bracket shows are `stages`, in order, e.g. `"Final"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the stages shown instead.
    pub async fn expect_bracket_stages(&self, stages: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".bracket-stage"), stages)
            .await
    }

    /// Checks that the lines of the bracket shown meet its pairings: each pairing is as wide as its
    /// slot, whose edges the lines start and end at; the slots of a column are equally high; and a
    /// line goes straight on to the middle of the pairing it leads to, or meets the line of its
    /// neighbour at that middle.
    ///
    /// # Panics
    /// Panics with what is off, by section, column and slot, each counted from 0.
    pub async fn expect_bracket_lines_meet(&self) -> WebDriverResult<()> {
        let problems = self
            .driver
            .execute(
                r#"
                const problems = [];
                const middle = (slot) => {
                    const box = slot.querySelector(".pairing").getBoundingClientRect();
                    return (box.top + box.bottom) / 2;
                };
                const off = (a, b) => Math.abs(a - b) > 1;
                document.querySelectorAll(".bracket").forEach((bracket, section) => {
                    const columns = [...bracket.querySelectorAll(":scope > .bracket-column")]
                        .map((column) =>
                            [...column.querySelectorAll(":scope > .bracket-slots > ol > li")]);
                    columns.forEach((rows, c) => rows.forEach((row, r) => {
                        const at = `section ${section}, column ${c}, row ${r}`;
                        if (off(row.getBoundingClientRect().height,
                            rows[0].getBoundingClientRect().height)) {
                            problems.push(`${at}: the row is not as high as the column's first`);
                        }
                        const next = columns[c + 1];
                        // a column of as many pairings as the next leads to the pairing of the
                        // same row, else to that of the two rows meeting
                        const to = () =>
                            next[rows.length === next.length ? r : Math.floor(r / 2)];
                        const box = row.getBoundingClientRect();
                        const pairing = row.querySelector(".pairing").getBoundingClientRect();
                        if (off(pairing.left, box.left) || off(pairing.right, box.right)) {
                            problems.push(`${at}: the pairing is narrower than its slot`);
                        }
                        if (row.classList.contains("line-straight")
                            && off(middle(row), middle(to()))) {
                            problems.push(`${at}: the line misses the pairing it leads to`);
                        }
                        if (row.classList.contains("line-down")
                            && off((middle(row) + middle(rows[r + 1])) / 2, middle(to()))) {
                            problems.push(`${at}: the lines miss the pairing they lead to`);
                        }
                    }));
                });
                return problems;
                "#,
                Vec::new(),
            )
            .await?
            .json()
            .clone();
        assert!(
            problems.as_array().is_some_and(Vec::is_empty),
            "the lines of the bracket must meet its pairings, but {problems:#}"
        );
        Ok(())
    }

    /// Waits until the view chosen after the start is `label`, e.g. "Bracket", as the buttons
    /// choosing it say: the one pressed of those shown.
    ///
    /// # Panics
    /// Panics if it is not in time, with the view chosen instead.
    pub async fn expect_view(&self, label: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(".view-switch a[aria-current=page]"),
                |query| query.and_displayed().with_text(label.to_owned()),
                &format!("the view chosen {label:?}"),
            )
            .await
    }

    /// Checks that nothing of the page shows between the bar on top and the bottom of the view
    /// switch below it, which stays on top as well: every point there is the bar's, the switch's or
    /// the bare background's beside it, and the switch is opaque.
    ///
    /// # Panics
    /// Panics if something else shows there, with where and what.
    pub async fn expect_nothing_shows_around_the_view_switch(&self) -> WebDriverResult<()> {
        let through = self
            .driver
            .execute(
                r#"
                const bar = document.querySelector(".bar").getBoundingClientRect();
                const view = document.querySelector(".view-switch");
                const box = view.getBoundingClientRect();
                const found = [];
                const background = getComputedStyle(view).backgroundColor;
                if (!/^rgb\(/.test(background)) {
                    found.push(`the switch is not opaque: ${background}`);
                }
                const width = document.documentElement.clientWidth;
                for (let y = Math.ceil(bar.bottom); y < box.bottom; y += 2) {
                    for (const x of [2, width / 2, width - 2]) {
                        const element = document.elementFromPoint(x, y);
                        const bare = ["HTML", "BODY", "MAIN"].includes(element?.tagName)
                            || element?.id === "main";
                        if (!bare && !element?.closest(".bar, .view-switch")) {
                            found.push(`at ${x}, ${y}: ${element?.outerHTML.slice(0, 80)}`);
                        }
                    }
                }
                return found.slice(0, 5);
                "#,
                Vec::new(),
            )
            .await?
            .convert::<Vec<String>>()?;
        assert!(
            through.is_empty(),
            "nothing must show between the bar and the view switch, but {through:#?}"
        );
        Ok(())
    }

    /// Checks that the bracket fits into its card, so that it does not scroll sideways.
    ///
    /// # Panics
    /// Panics if it does not, with how much wider it is.
    /// Scrolls the bracket sideways to its last column.
    pub async fn scroll_bracket_to_the_end(&self) -> WebDriverResult<()> {
        self.driver
            .execute(
                "const box = document.querySelector('[aria-labelledby=bracket] .scroll');
                box.scrollLeft = box.scrollWidth;",
                Vec::new(),
            )
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the bracket's left edge fades out if `left`, as where more of it is out of
    /// sight there, and its right edge if `right`, and the others do not.
    ///
    /// # Panics
    /// Panics if they do not in time.
    pub async fn expect_bracket_fades(&self, left: bool, right: bool) -> WebDriverResult<()> {
        let edge = |fades, side| {
            let attribute = format!("[data-more-{side}]");
            if fades {
                attribute
            } else {
                format!(":not({attribute})")
            }
        };
        let by = format!(
            ".bracket-frame{}{}",
            edge(left, "left"),
            edge(right, "right")
        );
        self.page
            .expect(
                By::Css(by),
                |query| query,
                &format!("the left edge fading out: {left}, the right one: {right}"),
            )
            .await
    }

    /// Expects the bracket to be as high as it is, scrolling only sideways within its card, so
    /// that the page scrolls it down rather than a box of its own.
    ///
    /// # Panics
    /// Panics if its box scrolls down within the page.
    pub async fn expect_bracket_scrolls_with_the_page(&self) -> WebDriverResult<()> {
        let [content, shown] = self
            .driver
            .execute(
                r#"
                const box = document.querySelector("[aria-labelledby=bracket] .scroll");
                return [box.scrollHeight, box.clientHeight];
                "#,
                Vec::new(),
            )
            .await?
            .convert::<[u32; 2]>()?;
        assert!(
            content <= shown + 1,
            "the bracket must not scroll down within its box, but is {content}px high in {shown}px"
        );
        Ok(())
    }

    pub async fn expect_bracket_fits(&self) -> WebDriverResult<()> {
        let [content, shown] = self
            .driver
            .execute(
                r#"
                const scroll = document.querySelector("[aria-labelledby=bracket] .scroll");
                return [scroll.scrollWidth, scroll.clientWidth];
                "#,
                Vec::new(),
            )
            .await?
            .convert::<[u32; 2]>()?;
        assert!(
            content <= shown,
            "the bracket must fit into its card, but is {content}px wide in {shown}px"
        );
        Ok(())
    }

    /// Waits until the sides of the bracket not decided yet are `sides`, in the order of the
    /// bracket, e.g. `"Winner of 1"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the sides shown instead.
    pub async fn expect_bracket_waiting(&self, sides: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".bracket .side.pending"), sides)
            .await
    }

    /// Waits until the cells of the row of the cross table numbered `row`, from 1, are `cells`,
    /// each as shown followed by what only a screen reader gets on a line of its own, e.g.
    /// `"1\nwon"`, `""` for a match without a result and against itself.
    ///
    /// # Panics
    /// Panics if they are not in time, with the cells shown instead.
    pub async fn expect_cross_table_row(&self, row: usize, cells: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(format!("#cross-table-grid tbody tr:nth-child({row}) td")),
                cells,
            )
            .await
    }

    /// Waits until a screen reader says `cells` of the cells of the row of the cross table numbered
    /// `row`, from 1, as [`Page::expect_accessible_names`] has them, e.g. `"won"`, or `"won, 2–1
    /// Details of the result of match 1"` with the button opening its details, `""` for a match
    /// without a result and against itself.
    ///
    /// # Panics
    /// Panics if they are not in time, with what it says instead.
    pub async fn expect_cross_table_row_said(
        &self,
        row: usize,
        cells: &[&str],
    ) -> WebDriverResult<()> {
        self.page
            .expect_accessible_names(
                By::Css(format!("#cross-table-grid tbody tr:nth-child({row}) td")),
                cells,
            )
            .await
    }

    /// Waits until the numbers of the bracket's pairings are `numbers`, in the order of the
    /// bracket, scheduled or not, e.g. `"3"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the numbers shown instead.
    pub async fn expect_bracket_numbers(&self, numbers: &[&str]) -> WebDriverResult<()> {
        // each after the hidden word "Match", which is a block of its own
        let texts: Vec<_> = numbers
            .iter()
            .map(|number| format!("Match\n{number}"))
            .collect();
        let texts: Vec<_> = texts.iter().map(String::as_str).collect();
        self.page
            .expect_texts(By::Css(".bracket .pairing > .number:not(:empty)"), &texts)
            .await
    }

    /// Reports that the side drawn on top of the match numbered `number` in the bracket won, by a
    /// click on its name.
    pub async fn win_in_bracket(&self, number: &str) -> WebDriverResult<()> {
        self.click_in_pairing(number).await
    }

    /// Opens the dialog entering the result of the match numbered `number` in the bracket, whose
    /// match format enters more than who won, by a click on its pairing.
    pub async fn open_result_in_bracket(&self, number: &str) -> WebDriverResult<()> {
        self.click_in_pairing(number).await
    }

    /// Clicks the first button of the pairing of the match numbered `number` in the bracket.
    async fn click_in_pairing(&self, number: &str) -> WebDriverResult<()> {
        let button = self.button_in_pairing(number).await?;
        self.click_in_sight(&button).await
    }

    /// The first button of the pairing of the match numbered `number` in the bracket.
    async fn button_in_pairing(&self, number: &str) -> WebDriverResult<WebElement> {
        // the number's own text, after the hidden word "Match"
        let number = format!("span[@class = 'number'][normalize-space(text()) = '{number}']");
        let pairing = format!("//div[contains(@class, 'pairing')][{number}]");
        self.page
            .query(By::XPath(format!("({pairing}//button)[1]")))
            .and_displayed()
            .first()
            .await
    }

    /// Waits until the focus is on the pairing of the match numbered `number` in the bracket, or
    /// on a side of it.
    ///
    /// # Panics
    /// Panics if it is not in time, with the number of the match it is on instead, if any.
    pub async fn expect_focus_in_bracket(&self, number: &str) -> WebDriverResult<()> {
        // the number follows the hidden word "Match", which is a block of its own
        self.page
            .expect_texts(
                By::Css(".pairing:is(:focus, :has(:focus)) > .number"),
                &[&format!("Match\n{number}")],
            )
            .await
    }

    /// Reports the result `entry` says by typing it, e.g. `"3 1"` or `"ali"`, in place of what was
    /// typed before, and pressing Enter; opens the entry of results first if it is closed.
    pub async fn enter_result(&self, entry: &str) -> WebDriverResult<()> {
        self.type_result(entry).await?;
        self.page
            .query(By::Id("result-entry"))
            .first()
            .await?
            .send_keys(Key::Enter)
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `entry` into the entry of results, in place of what was typed before, without
    /// reporting it; unfolds the entry first where it is folded, on a phone.
    pub async fn type_result(&self, entry: &str) -> WebDriverResult<()> {
        self.show_rounds().await?;
        let shown = self.page.query(By::Id("result-entry")).first().await?;
        if !shown.is_displayed().await? {
            self.toggle_result_entry().await?;
        }
        let input = self.page.query(By::Id("result-entry")).first().await?;
        // selected, so that typing replaces it, as an operator would
        input.send_keys(Key::Control + "a").await?;
        input.send_keys(entry).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the entry of results says what it would report, or why nothing, `text`, e.g.
    /// "Reports match 1: Alice won.", or says nothing for `None`, as while nothing is typed.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_result_preview(&self, text: Option<&str>) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css("#result-entry-preview:not(:empty)"),
                &Vec::from_iter(text),
            )
            .await
    }

    /// Waits until the focus is in the field of the entry of results.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on_result_entry(&self) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css("#result-entry:focus"),
                |query| query,
                "the focus in the entry of results",
            )
            .await
    }

    /// Waits until the entry of results warns of `warnings` with what it would report, their
    /// scores read from either side, as [`Self::expect_scores_either_way`] reads them.
    ///
    /// # Panics
    /// Panics if it does not in time, with the warnings it shows instead.
    pub async fn expect_result_warnings_either_way(
        &self,
        warnings: &[&str],
    ) -> WebDriverResult<()> {
        let mirrored: Vec<String> = warnings.iter().map(|warning| mirrored(warning)).collect();
        let mirrored: Vec<&str> = mirrored.iter().map(String::as_str).collect();
        self.page
            .expect_texts_of(
                By::Css("#result-entry-preview .warnings"),
                &[warnings, &mirrored],
            )
            .await
    }

    /// Unfolds the entry of results typed in if it is folded, or else folds it, as on a phone,
    /// where it folds.
    pub async fn toggle_result_entry(&self) -> WebDriverResult<()> {
        self.show_rounds().await?;
        let toggle = self
            .page
            .query(By::Id("result-entry-toggle"))
            .first()
            .await?;
        self.click_in_sight(&toggle).await
    }

    /// Waits until the entry of results typed in is shown, if `open`, or else folded; where it
    /// folds, on a phone, until the button unfolding it says so too.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_result_entry_open(&self, open: bool) -> WebDriverResult<()> {
        let toggle = self
            .page
            .query(By::Id("result-entry-toggle"))
            .first()
            .await?;
        if toggle.is_displayed().await? {
            self.page
                .expect(
                    By::Css(format!("#result-entry-toggle[aria-expanded={open}]")),
                    |query| query,
                    &format!("the button showing the entry of results expanded: {open}"),
                )
                .await?;
        }
        let input = By::Id("result-entry");
        if open {
            return self
                .page
                .expect(
                    input,
                    |query| query.and_displayed(),
                    "the entry of results open",
                )
                .await;
        }
        let shown = self.page.query(input).and_displayed();
        assert!(
            shown.wait_until_gone().await.is_ok(),
            "the entry of results must be closed"
        );
        Ok(())
    }

    /// Waits until the hint of the open entry of results is folded behind a toggletip, if
    /// `folded`, or else shows below the entry.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_result_entry_hint_folded(&self, folded: bool) -> WebDriverResult<()> {
        let (by, expected) = if folded {
            (
                ".result-entry .toggletip-text#result-entry-hint",
                "the hint folded behind a toggletip",
            )
        } else {
            ("p#result-entry-hint", "the hint shown")
        };
        self.page.expect(By::Css(by), |query| query, expected).await
    }

    /// Waits until neither the entry of results nor the button showing it is on the page, as
    /// once every match has a result.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_no_result_entry(&self) -> WebDriverResult<()> {
        let entry = self
            .page
            .query(By::Css("#result-entry, #result-entry-toggle"));
        assert!(
            entry.wait_until_gone().await.is_ok(),
            "the entry of results must be gone"
        );
        Ok(())
    }

    /// Waits until the form of the phase shows the field labelled `label`, if `shown`, or else
    /// until it does not.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_field_shown(&self, label: &str, shown: bool) -> WebDriverResult<()> {
        // in the form of a phase or the basic view: a field taking a number or yes or no is
        // labelled by a label, one choosing a plugin by a span labelling its choice
        let field = By::XPath(format!(
            "//*[contains(concat(' ', @class, ' '), ' field ')]\
             //*[self::label or self::span[contains(@class, 'label')]][{}='{label}']",
            without_isolation_marks("normalize-space()")
        ));
        if shown {
            return self
                .page
                .expect(field, |query| query.and_displayed(), "the field shown")
                .await;
        }
        let gone = self.page.query(field).and_displayed();
        assert!(
            gone.wait_until_gone().await.is_ok(),
            "the field {label:?} must not be shown"
        );
        Ok(())
    }

    /// Waits until the phase says how many rounds and matches it takes, `text`, ignoring
    /// [`ISOLATION_MARKS`], or says nothing for `None`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_phase_scale(&self, text: Option<&str>) -> WebDriverResult<()> {
        self.expect_phase_scales(&Vec::from_iter(text)).await
    }

    /// Waits until the phases say how many rounds and matches they take, `texts` in order, as
    /// [`Self::expect_phase_scale`] does for one.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_phase_scales(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".phase-scale[role=status]:not(:empty)"), texts)
            .await
    }

    /// Records from now on which of the lines of [`Self::expect_phase_scales`] change, and so are
    /// said by a screen reader, for [`Self::expect_changed_phase_scales`].
    pub async fn watch_phase_scales(&self) -> WebDriverResult<()> {
        self.driver
            .execute(
                "window.changedScales = new Set();
                 document.querySelectorAll('.phase-scale').forEach((line, index) =>
                     new MutationObserver(() => window.changedScales.add(index)).observe(
                         line, { childList: true, characterData: true, subtree: true }));",
                Vec::new(),
            )
            .await?;
        Ok(())
    }

    /// Waits until the lines at `indices` alone changed since [`Self::watch_phase_scales`].
    ///
    /// # Panics
    /// Panics if they do not in time, with those that did instead.
    pub async fn expect_changed_phase_scales(&self, indices: &[usize]) -> WebDriverResult<()> {
        self.page
            .expect_script(
                "const changed = JSON.stringify([...window.changedScales].sort());
                 return changed === JSON.stringify(arguments[0]) ? null : changed;",
                vec![serde_json::json!(indices)],
                &format!("only the lines {indices:?} must have changed"),
            )
            .await
    }

    /// Waits until the help explains the plugin labelled `label` as `description`.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_explained(&self, label: &str, description: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::XPath(format!(
                    "//dl[@class='glossary']/dt[.='{label}']\
                     /following-sibling::dd[1][.='{description}']"
                )),
                |query| query,
                &format!("{label:?} explained as {description:?}"),
            )
            .await
    }

    /// Presses `key` where the focus is, e.g. [`Key::Enter`] on a button.
    pub async fn press(&self, key: Key) -> WebDriverResult<()> {
        self.driver.active_element().await?.send_keys(key).await?;
        Page::pause().await;
        Ok(())
    }

    /// Swipes a finger `dx` pixels sideways (to the left where negative) across the views of the
    /// phase shown, starting at the heading of the view, by touch events of the page itself, since
    /// WebDriver's touch emulation leaves later pointer actions hanging.
    pub async fn swipe(&self, dx: i32) -> WebDriverResult<()> {
        self.driver
            .execute(
                r#"
                const target = [...document.querySelectorAll(".phase-views h2")]
                    .find((heading) => heading.checkVisibility());
                const { left, top, width, height } = target.getBoundingClientRect();
                const [x, y] = [left + width / 2, top + height / 2];
                const touch = (clientX) =>
                    new Touch({ identifier: 1, target, clientX, clientY: y });
                const fire = (type, at, touches) => target.dispatchEvent(new TouchEvent(type, {
                    bubbles: true,
                    touches: touches ? [touch(at)] : [],
                    changedTouches: [touch(at)],
                }));
                fire("touchstart", x, true);
                fire("touchmove", x + arguments[0], true);
                fire("touchend", x + arguments[0], false);
                "#,
                vec![dx.into()],
            )
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `/`, as on a keyboard, wherever the focus is.
    pub async fn press_slash(&self) -> WebDriverResult<()> {
        self.driver.action_chain().send_keys("/").perform().await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `text` where the focus is, e.g. into a value whose text is selected, replacing it.
    pub async fn type_text(&self, text: &str) -> WebDriverResult<()> {
        self.driver.active_element().await?.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the field with the focus has the value `text`, e.g. the value of a result.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_focus_value(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(":focus"),
                |query| query.with_value(text.to_owned()),
                &format!("the focus on the value {text:?}"),
            )
            .await
    }

    /// Presses Tab until the element with the focus shows `text`, e.g. a button shown only then.
    ///
    /// # Panics
    /// Panics if the focus does not reach it within 20 presses.
    pub async fn tab_to(&self, text: &str) -> WebDriverResult<()> {
        for _ in 0..20 {
            self.press(Key::Tab).await?;
            if self.driver.active_element().await?.text().await? == text {
                return Ok(());
            }
        }
        panic!("the focus must reach {text:?} within 20 presses of Tab");
    }

    /// Waits until the focus is on the element the CSS selector `selector` finds, e.g. `main`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on(&self, selector: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(format!("{selector}:focus")),
                |query| query,
                &format!("the focus on {selector}"),
            )
            .await
    }

    /// Waits until the element with the focus shows `text`, e.g. a button.
    ///
    /// # Panics
    /// Panics if it does not in time, with what the element with the focus shows instead.
    pub async fn expect_focus(&self, text: &str) -> WebDriverResult<()> {
        self.page.expect_texts(By::Css(":focus"), &[text]).await
    }

    /// Waits until the focus is on the content of the page, its `main`, e.g. after the start of a
    /// phase showed its draw.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on_content(&self) -> WebDriverResult<()> {
        self.page
            .expect(By::Css("main:focus"), |query| query, "the focus on `main`")
            .await
    }

    /// Waits until the focus is on the element whose accessible name, its `aria-label`, is
    /// `label`, e.g. the button `"Remove Carol"`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_labelled(&self, label: &str) -> WebDriverResult<()> {
        let expected = label.to_owned();
        self.page
            .expect(
                By::Css(":focus"),
                |query| {
                    query.with_attribute("aria-label", move |found: &str| {
                        found.replace(ISOLATION_MARKS, "") == expected
                    })
                },
                &format!("the label {label:?}"),
            )
            .await
    }

    /// Waits until the focus is in the field of a new entrant's name.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_on_entrant_name(&self) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css("#entrant-name:focus"),
                |query| query,
                "the focus in the field of a new entrant's name",
            )
            .await
    }

    /// Waits until the focus is in the line of the match numbered `number` of the list shown, e.g.
    /// on a button reporting its result.
    ///
    /// # Panics
    /// Panics if it is not in time, with the number of the match it is in instead, if any.
    pub async fn expect_focus_in_match(&self, number: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#match-list > li:has(:focus) .number"), &[number])
            .await
    }

    /// Waits until the page shows what the last action did, `text`, in a toast at the bottom of
    /// the window, which takes no room of the page.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_toast(&self, text: &str) -> WebDriverResult<()> {
        self.page.expect_texts(By::Css(".toast"), &[text]).await
    }

    /// Clicks the toast where it lies over the first button of the pairing of the match numbered
    /// `number` in the bracket, to which the page is scrolled, once that button takes clicks. The
    /// toast is kept from going by itself before.
    ///
    /// # Panics
    /// Panics if the page cannot be scrolled so that the button is below the toast.
    pub async fn click_toast_over_pairing(&self, number: &str) -> WebDriverResult<()> {
        let button = self.button_in_pairing(number).await?;
        button.wait_until().lacks_class(JUST_REPORTED).await?;
        let covered = self
            .driver
            .execute(
                "const [button, toast] = [arguments[0], document.querySelector('.toast')];
                for (const animation of toast.getAnimations()) {
                    animation.pause();
                    animation.currentTime = 1000;
                }
                const middle = (element) => {
                    const { left, top, width, height } = element.getBoundingClientRect();
                    return [left + width / 2, top + height / 2];
                };
                const [x, y] = middle(toast);
                window.scrollBy({ top: middle(button)[1] - y, behavior: 'instant' });
                return document.elementsFromPoint(x, y).some((below) => button.contains(below));",
                vec![button.to_json()?],
            )
            .await?
            .convert::<bool>()?;
        assert!(
            covered,
            "the toast must cover the pairing of match {number}"
        );
        self.page
            .query(By::Css(".toast"))
            .first()
            .await?
            .click()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Unfolds the warning that the browser may not keep the competitions, which is folded to its
    /// first line until the operator unfolds it.
    pub async fn unfold_storage_warning(&self) -> WebDriverResult<()> {
        self.page
            .query(By::Css(".warning details:not([open]) summary"))
            .first()
            .await?
            .click()
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the page announces that the last action did `text`, or nothing for `""`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it announces instead.
    pub async fn expect_announcement(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".announcement"), &[text])
            .await
    }

    /// Waits until what the page announces of the last action includes each of `sentences`, e.g.
    /// `"Alice moves on: Final."`, where the rest depends on the sides drawn.
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_announcement_saying(&self, sentences: &[&str]) -> WebDriverResult<()> {
        for sentence in sentences {
            let part = (*sentence).to_owned();
            self.page
                .expect(
                    By::Css(".announcement"),
                    |query| {
                        query.with_text(move |found: &str| {
                            found.replace(ISOLATION_MARKS, "").contains(&part)
                        })
                    },
                    &format!("an announcement saying {sentence:?}"),
                )
                .await?;
        }
        Ok(())
    }

    /// Waits until the standings name `names`, best first.
    ///
    /// # Panics
    /// Panics if they do not in time, with those they name instead.
    pub async fn expect_standings(&self, names: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            // the headers of the rows
            self.page
                .expect_texts(By::Css("#standing-list tbody th[scope=row]"), names)
                .await
        })
        .await
    }

    /// Waits until the headers of the columns of the standings are `headers`, in order, e.g.
    /// `"Rank"`.
    ///
    /// # Panics
    /// Panics if they are not in time, with the headers shown instead.
    pub async fn expect_standings_headers(&self, headers: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(By::Css("#standing-list thead th"), headers)
                .await
        })
        .await
    }

    /// Checks that the metrics of each row of the standings without a match played recede behind
    /// its name, in another colour, and that those of a row with one do not.
    ///
    /// # Panics
    /// Panics if a row is not so, with its name.
    pub async fn expect_metrics_muted_until_played(&self) -> WebDriverResult<()> {
        let wrong = self
            .driver
            .execute(
                r##"
                return [...document.querySelectorAll("#standing-list tbody tr")].flatMap((row) => {
                    const name = row.querySelector("th");
                    const played = row.querySelector("td.played").textContent.trim() !== "0";
                    const colour = getComputedStyle(name).color;
                    const muted = [...row.querySelectorAll("td.metric")]
                        .some((cell) => getComputedStyle(cell).color !== colour);
                    return muted === played ? [name.textContent] : [];
                });
                "##,
                Vec::new(),
            )
            .await?
            .convert::<Vec<String>>()?;
        assert!(
            wrong.is_empty(),
            "the metrics must be muted until a match is played, but are not so for {wrong:?}"
        );
        Ok(())
    }

    /// Waits until the table of the standings is captioned `text` for screen readers.
    ///
    /// # Panics
    /// Panics if it is not in time, with its caption instead.
    pub async fn expect_standings_caption(&self, text: &str) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(By::Css("#standing-list > caption"), &[text])
                .await
        })
        .await
    }

    /// Waits until a group of controls is named `label` (`role=group`, `aria-label`), e.g. a
    /// switch of what is shown.
    ///
    /// # Panics
    /// Panics if none is in time.
    pub async fn expect_group(&self, label: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(format!("[role=group][aria-label='{label}']")),
                |query| query,
                &format!("a group named {label:?}"),
            )
            .await
    }

    /// Waits until the button reporting a draw of the match of `a` and `b` is named by them, e.g.
    /// "Alice – Bob: draw", in the order the match has them, whichever it is.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_draw_named(&self, a: &str, b: &str) -> WebDriverResult<()> {
        let names = [format!("{a} – {b}: draw"), format!("{b} – {a}: draw")];
        self.page
            .expect(
                By::Css("button.draw"),
                |query| {
                    query.with_attribute("aria-label", move |found: &str| {
                        names.contains(&found.replace(ISOLATION_MARKS, ""))
                    })
                },
                "a draw named by its match",
            )
            .await
    }

    /// Waits until a button shows `label` under the pointer (`title`), as one showing only its icon
    /// does, e.g. `"Rename Cup"`.
    ///
    /// # Panics
    /// Panics if none is in time.
    pub async fn expect_titled(&self, label: &str) -> WebDriverResult<()> {
        self.page
            .query(By::XPath(format!(
                "//button[{}='{label}']",
                without_isolation_marks("@title")
            )))
            .first()
            .await?;
        Ok(())
    }

    /// Waits until what the entry of results says it would report is a live region
    /// (`role=status`), there before anything is typed, so that a screen reader says it as it
    /// changes.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_result_preview_live(&self) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css("#result-entry-preview[role=status]"),
                |query| query,
                "the preview of the entry of results as a live region",
            )
            .await
    }

    /// Waits until the hint of the bracket on reporting a result says `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_bracket_hint(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[aria-labelledby=bracket] > .hint"), &[text])
            .await
    }

    /// Waits until the places of the standings that stand out once every match is played, the
    /// first three, name `names`, best first; none while a match has no result.
    ///
    /// # Panics
    /// Panics if they do not in time, with those they name instead.
    pub async fn expect_podium(&self, names: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(
                    By::Css("#standing-list tbody tr.podium th[scope=row]"),
                    names,
                )
                .await
        })
        .await
    }

    /// Waits until the medals of the standings are `medals`, best first, as a screen reader says
    /// them, e.g. "Gold medal,"; none while a match has no result.
    ///
    /// # Panics
    /// Panics if they are not in time, with the medals shown instead.
    pub async fn expect_medals(&self, medals: &[&str]) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            self.page
                .expect_texts(
                    By::Css("#standing-list td.rank .medal .visually-hidden"),
                    medals,
                )
                .await
        })
        .await
    }

    /// Waits until the screen says who won, `text`, e.g. "Winner: Alice", or says nothing of it for
    /// `None`, while a match has no result.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_winners(&self, text: Option<&str>) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".winners-banner p"), &Vec::from_iter(text))
            .await
    }

    /// Waits until the warning that the browser may not keep the competitions says `texts`: its
    /// first line, and one per paragraph unfolded, or until it is not shown for none.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_storage_warning(&self, texts: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".warning summary, .warning details[open] p"), texts)
            .await
    }

    /// Chooses the option with the text `text` of the select whose id is `id`.
    /// Chooses `text` in the page's choice `id`, `"language"` or `"theme"`: its icon where the
    /// screen is wide, else in the menu of the bar on top, which it closes again.
    async fn choose(&self, id: &str, text: &str) -> WebDriverResult<()> {
        self.to_phases().await?;
        let in_menu = !self.shown(By::Id(id)).await?;
        let id = if in_menu {
            self.open_page_menu().await?;
            format!("menu-{id}")
        } else {
            id.to_owned()
        };
        let select = self.page.query(By::Id(id)).first().await?;
        SelectElement::new(&select)
            .await?
            .select_by_visible_text(text)
            .await?;
        Page::pause().await;
        if in_menu {
            // by its button, as the menu was opened, though named in the language chosen
            self.page
                .query(By::Id("page-menu-button"))
                .and_displayed()
                .first()
                .await?
                .click()
                .await?;
            Page::pause().await;
        }
        Ok(())
    }

    fn button(&self, text: &str) -> e2e_harness::thirtyfour::extensions::query::ElementQuery {
        self.page.query(By::XPath(format!(
            "//button[{}='{text}']",
            without_isolation_marks("normalize-space()")
        )))
    }

    /// The option labelled `label` of the list of plugins open.
    fn option(&self, label: &str) -> e2e_harness::thirtyfour::extensions::query::ElementQuery {
        self.page
            .query(By::XPath(format!(
                "//*[@role='option'][.//*[@class='option-label'][normalize-space()='{label}']]"
            )))
            .and_displayed()
    }

    /// The button whose accessible name, its `aria-label`, is `label`.
    /// Types `text` into the value of a result in the dialog open labelled `label`, e.g.
    /// `"Score of Alice"`, in place of what it shows.
    pub async fn enter_value(&self, label: &str, text: &str) -> WebDriverResult<()> {
        let input = self
            .page
            .query(By::XPath(format!(
                "//*[@role='dialog']//input[{}='{label}']",
                without_isolation_marks("@aria-label")
            )))
            .first()
            .await?;
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the value of a result labelled `label` in the dialog open, e.g.
    /// `"Score of Bob in Game 3"`, shows `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_value(&self, label: &str, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::XPath(format!(
                    "//*[@role='dialog']//input[{}='{label}']",
                    without_isolation_marks("@aria-label")
                )),
                |query| query.with_value(text.to_owned()),
                &format!("the value {text:?}"),
            )
            .await
    }

    /// Reports the result entered in the dialog open, by its button, rather than by that of the
    /// row of the match below it.
    pub async fn report_in_dialog(&self) -> WebDriverResult<()> {
        self.click_in_dialog_button("Report").await
    }

    /// Saves the result edited in the dialog open, in place of the one reported.
    pub async fn save_in_dialog(&self) -> WebDriverResult<()> {
        self.click_in_dialog_button("Save").await
    }

    /// Clicks the enabled button of the dialog open whose text is `text`.
    async fn click_in_dialog_button(&self, text: &str) -> WebDriverResult<()> {
        let button = self
            .page
            .query(By::XPath(format!(
                "//*[@role='dialog']//button[{}='{text}']",
                without_isolation_marks("normalize-space()")
            )))
            .and_enabled()
            .first()
            .await?;
        self.click_in_sight(&button).await
    }

    /// Types `text` into the value of a result in the row of its match labelled `label`, e.g.
    /// `"Score of Alice, match 1"`, in place of what it shows.
    pub async fn enter_in_row(&self, label: &str, text: &str) -> WebDriverResult<()> {
        let input = self.value_in_row(label).first().await?;
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `text` into the first value of the result of the match `number` in its row, whichever
    /// side it is of, in place of what it shows, and stays there, e.g. to press Tab next.
    pub async fn enter_first_in_row(&self, number: usize, text: &str) -> WebDriverResult<()> {
        let input = self
            .values_in_row_ending(&format!(", match {number}"))
            .first()
            .await?;
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `text` into the value of the side `side` (0 the first shown, 1 the second) of `part`
    /// in the row of its match, e.g. `"Game 2, match 1"`, in place of what it shows, and stays
    /// there, e.g. to press Tab next.
    pub async fn enter_in_part_in_row(
        &self,
        part: &str,
        side: usize,
        text: &str,
    ) -> WebDriverResult<()> {
        let values = self.values_of_part_in_row(part).all_from_selector().await?;
        let input = values.get(side).expect("a value of each side of the part");
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Types `text` into the first value of a result in the dialog open, whichever side it is
    /// of, in place of what it shows, and stays there, e.g. to press Tab next.
    pub async fn enter_first_value(&self, text: &str) -> WebDriverResult<()> {
        let input = self
            .page
            .query(By::Css("[role=dialog] input[type=number]"))
            .first()
            .await?;
        input.clear().await?;
        input.send_keys(text).await?;
        Page::pause().await;
        Ok(())
    }

    /// Presses Enter in the value of a result in the row of its match labelled `label`, which
    /// reports what the row shows.
    pub async fn press_enter_in_row(&self, label: &str) -> WebDriverResult<()> {
        self.value_in_row(label)
            .first()
            .await?
            .send_keys(Key::Enter)
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the rows of results entered say the results their values suggest,
    /// `outcomes`, e.g. `"Alice wins"`; none where nothing is entered.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_row_outcomes(&self, outcomes: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".quick-result output:not(:empty)"), outcomes)
            .await
    }

    /// Waits until the rows of results entered say `outcomes`, as [`Self::expect_row_outcomes`]
    /// does, with each score in them read from either side, e.g. `"Alice wins (2–1)"` or
    /// `"Alice wins (1–2)"`: a test must not depend on the sides.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_row_outcomes_either_way(&self, outcomes: &[&str]) -> WebDriverResult<()> {
        let mirrored: Vec<String> = outcomes.iter().map(|outcome| mirrored(outcome)).collect();
        let mirrored: Vec<&str> = mirrored.iter().map(String::as_str).collect();
        self.page
            .expect_texts_of(
                By::Css(".quick-result output:not(:empty)"),
                &[outcomes, &mirrored],
            )
            .await
    }

    /// Waits until the value of a result labelled `label` is in the row of its match, e.g. a game
    /// of a best of once the match needs it, or is not there, as `shown` says.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_in_row(&self, label: &str, shown: bool) -> WebDriverResult<()> {
        if shown {
            return self
                .page
                .expect(
                    By::XPath(format!(
                        "//*[contains(@class, 'quick-result')]//input[{}='{label}']",
                        without_isolation_marks("@aria-label")
                    )),
                    |query| query.and_displayed(),
                    &format!("the value {label:?} in its row"),
                )
                .await;
        }
        assert!(
            self.value_in_row(label).wait_until_gone().await.is_ok(),
            "the value {label:?} must not be in its row"
        );
        Ok(())
    }

    /// Waits until the value of a result labelled `label` in the row of its match, e.g.
    /// `"Score of Alice, match 1"`, shows `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_in_row_value(&self, label: &str, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::XPath(format!(
                    "//*[contains(@class, 'quick-result')]//input[{}='{label}']",
                    without_isolation_marks("@aria-label")
                )),
                |query| query.with_value(text.to_owned()),
                &format!("the value {text:?}"),
            )
            .await
    }

    /// Presses Tab in the last value of `part` in the row of its match, e.g. `"Game 2, match 1"`,
    /// whichever side it is of.
    pub async fn tab_out_of_part_in_row(&self, part: &str) -> WebDriverResult<()> {
        let values = self.values_of_part_in_row(part).all_from_selector().await?;
        values
            .last()
            .expect("a value of the part")
            .send_keys(Key::Tab)
            .await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the focus is on a value of `part` in the row of its match, e.g.
    /// `"Game 3, match 1"`.
    ///
    /// # Panics
    /// Panics if it is not in time.
    pub async fn expect_focus_in_part_in_row(&self, part: &str) -> WebDriverResult<()> {
        let suffix = format!(" in {part}");
        self.page
            .expect(
                By::Css(":focus"),
                |query| {
                    query.with_attribute("aria-label", move |found: &str| {
                        found.replace(ISOLATION_MARKS, "").ends_with(&suffix)
                    })
                },
                &format!("a value of {part:?}"),
            )
            .await
    }

    /// Waits until the rows of results entered point out `warnings`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they point out instead.
    pub async fn expect_row_warnings(&self, warnings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".quick-result .warnings"), warnings)
            .await
    }

    /// Waits until the rows of results entered say why values typed into them are not taken,
    /// `issues`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they say instead.
    pub async fn expect_row_issues(&self, issues: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css(".quick-result .issues p"), issues)
            .await
    }

    /// Waits until a value of a result marked as invalid (`aria-invalid`), in the row of its match
    /// or in the dialog open, shows `text`, e.g. a count too large typed there.
    ///
    /// # Panics
    /// Panics if none does in time.
    pub async fn expect_marked_invalid(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                By::Css(
                    ".quick-value input[aria-invalid=true], \
                     [role=dialog] input[aria-invalid=true]",
                ),
                |query| query.with_value(text.to_owned()),
                &format!("a value {text:?} marked as invalid"),
            )
            .await
    }

    /// Waits until the row of a result says why it was not reported, `text`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_row_error(&self, text: &str) -> WebDriverResult<()> {
        self.page
            .expect_texts(
                By::Css(".quick-result .error[role=alert]:not(:empty)"),
                &[text],
            )
            .await
    }

    /// The value of a result in the row of its match labelled `label`.
    fn value_in_row(
        &self,
        label: &str,
    ) -> e2e_harness::thirtyfour::extensions::query::ElementQuery {
        self.page.query(By::XPath(format!(
            "//*[contains(@class, 'quick-result')]//input[{}='{label}']",
            without_isolation_marks("@aria-label")
        )))
    }

    /// The values of `part` in the row of its match, e.g. `"Game 2, match 1"`, in the order shown.
    fn values_of_part_in_row(
        &self,
        part: &str,
    ) -> e2e_harness::thirtyfour::extensions::query::ElementQuery {
        self.values_in_row_ending(&format!(" in {part}"))
    }

    /// The values of results in the rows of their matches whose labels end with `suffix`, in the
    /// order shown.
    fn values_in_row_ending(
        &self,
        suffix: &str,
    ) -> e2e_harness::thirtyfour::extensions::query::ElementQuery {
        // XPath 1.0 has no ends-with
        let label = without_isolation_marks("@aria-label");
        let length = suffix.chars().count();
        self.page.query(By::XPath(format!(
            "//*[contains(@class, 'quick-result')]//input[substring({label}, \
             string-length({label}) - {length} + 1) = '{suffix}']"
        )))
    }

    /// Chooses `option` in the choice labelled `label` of the result in the dialog open, e.g.
    /// `"Alice wins"` for `"Result: Match"`.
    pub async fn choose_result(&self, label: &str, option: &str) -> WebDriverResult<()> {
        let select = self
            .page
            .query(By::XPath(format!(
                "//*[@role='dialog']//div[@class='result-choice'][label[{}='{label}']]/select",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        let option = select
            .find(By::XPath(format!(
                "option[{}='{option}']",
                without_isolation_marks("normalize-space()")
            )))
            .await?;
        option.click().await?;
        Page::pause().await;
        Ok(())
    }

    /// Marks the entrant `name` absent from the phase's players, in the dialog it opens there,
    /// which closes once it is marked: from the round `from` until `until`, or to the end if
    /// `None`, as the kind `kind` says, e.g. `"absent"` or `"half-point bye"`; then shows the view
    /// shown before again.
    pub async fn mark_absent(
        &self,
        name: &str,
        from: &str,
        until: Option<&str>,
        kind: &str,
    ) -> WebDriverResult<()> {
        self.in_view("players", async || {
            self.click("Mark absent").await?;
            self.fill_absence(name, from, until, kind).await?;
            self.click_in_dialog("Mark absent").await?;
            self.expect_no_dialog().await
        })
        .await
    }

    /// Marks the entrant `name` absent from the entrants, by the button at their name, in the
    /// phase `phase` where the dialog asks for one, as [`Self::mark_absent`] does.
    pub async fn mark_absent_from_entrants(
        &self,
        name: &str,
        phase: Option<&str>,
        from: &str,
        until: Option<&str>,
        kind: &str,
    ) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        self.click_labelled(&format!("Mark absent: {name}")).await?;
        if let Some(phase) = phase {
            self.choose_in_dialog("absent-phase", phase).await?;
        }
        self.fill_absence(name, from, until, kind).await?;
        self.click_in_dialog("Mark absent").await?;
        self.expect_no_dialog().await
    }

    /// Fills the dialog marking an entrant absent, see [`Self::mark_absent`].
    async fn fill_absence(
        &self,
        name: &str,
        from: &str,
        until: Option<&str>,
        kind: &str,
    ) -> WebDriverResult<()> {
        self.choose_in_dialog("absent-team", name).await?;
        self.choose_in_dialog("absent-kind", kind).await?;
        for (field, text) in [("absent-from", from), ("absent-until", until.unwrap_or(""))] {
            let input = self.page.query(By::Id(field)).first().await?;
            input.clear().await?;
            input.send_keys(text).await?;
        }
        Page::pause().await;
        Ok(())
    }

    /// Chooses the option saying `option` of the select `select`, by its id, in the dialog open.
    async fn choose_in_dialog(&self, select: &str, option: &str) -> WebDriverResult<()> {
        self.page
            .query(By::XPath(format!(
                "//*[@role='dialog']//select[@id='{select}']/option[{}='{option}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?
            .click()
            .await
    }

    /// Waits until the phase's players list `absences`, e.g. `"Alice: from round 1 on, absent"`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they list instead.
    pub async fn expect_absences(&self, absences: &[&str]) -> WebDriverResult<()> {
        self.in_view("players", async || {
            self.page
                .expect_texts(By::Css("#absence-list .absence"), absences)
                .await
        })
        .await
    }

    /// Changes the last round of the absence of `name` in the phase's players to `until` as typed
    /// (`""` for to the end).
    pub async fn change_absence(&self, name: &str, until: &str) -> WebDriverResult<()> {
        self.in_view("players", async || {
            let input = self.page.query(last_round_of(name)).first().await?;
            input.clear().await?;
            input.send_keys(until).await?;
            self.click_labelled(&format!("Change last round of the absence of {name}"))
                .await
        })
        .await
    }

    /// Waits until the field of the last round of the absence of `name`, in the phase's players
    /// shown, holds `until` (`""` for to the end).
    ///
    /// # Panics
    /// Panics if it does not in time.
    pub async fn expect_last_round(&self, name: &str, until: &str) -> WebDriverResult<()> {
        self.page
            .expect(
                last_round_of(name),
                |query| query.with_value(until.to_owned()),
                &format!("the last round {until:?} of the absence of {name}"),
            )
            .await
    }

    /// Takes back the absence of `name` in the phase's players.
    pub async fn take_back_absence(&self, name: &str) -> WebDriverResult<()> {
        self.in_view("players", async || {
            self.click_labelled(&format!("Take back the absence of {name}"))
                .await
        })
        .await
    }

    /// Adds the entrant `name` arriving late, rated `rating` as typed (`""` for none), in the
    /// dialog of late entrants, which it opens from the entrants and leaves open, the rounds
    /// drawn before counting for them as the kind `missed` says, e.g. `"absent"` or
    /// `"half-point bye"`, if the dialog asks for it.
    pub async fn add_late_entrant(
        &self,
        name: &str,
        rating: &str,
        missed: Option<&str>,
    ) -> WebDriverResult<()> {
        let open = self
            .page
            .query(By::Id("late-entrant-form"))
            .and_displayed()
            .nowait()
            .exists()
            .await?;
        if !open {
            self.go_to_entrants().await?;
            self.click_labelled("Add a late entrant").await?;
        }
        if let Some(missed) = missed {
            self.choose_in_dialog("late-missed", missed).await?;
        }
        for (field, text) in [("late-name", name), ("late-rating", rating)] {
            let input = self.page.query(By::Id(field)).first().await?;
            input.clear().await?;
            input.send_keys(text).await?;
        }
        Page::pause().await;
        self.click_in_dialog("Add").await
    }

    /// Waits until the phase's players list `names` as having joined late, each with the rounds
    /// they missed, e.g. `"Eve · missed round 1 as half-point bye"`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they list instead.
    pub async fn expect_joined_late(&self, names: &[&str]) -> WebDriverResult<()> {
        self.in_view("players", async || {
            self.page
                .expect_texts(By::Css("#late-list > li"), names)
                .await
        })
        .await
    }

    /// Waits until the phase's players list who plays as `rows` say, each its name and what it is
    /// in the round to come, e.g. `"Alice: plays"` or `"Bob: absent"`, in any order (the seeding
    /// orders them, which the draw may decide).
    ///
    /// # Panics
    /// Panics if they do not in time, with what they list instead.
    pub async fn expect_who_plays(&self, rows: &[&str]) -> WebDriverResult<()> {
        self.in_view("players", async || {
            self.page
                .expect_script(
                    &format!(
                        "const marks = /[{}]/g;
                        const text = (cell) => cell.textContent.replace(marks, '').trim();
                        const shown = [...document.querySelectorAll('#player-list tbody tr')]
                            .map((row) => `${{text(row.querySelector('.name'))}}: \
                                ${{text(row.querySelector('.status'))}}`)
                            .sort();
                        return JSON.stringify(shown) === JSON.stringify([...arguments[0]].sort())
                            ? null : `it lists ${{shown.join(', ')}}`;",
                        ISOLATION_MARKS.iter().collect::<String>()
                    ),
                    vec![serde_json::json!(rows)],
                    &format!("who plays must be {rows:?}"),
                )
                .await
        })
        .await
    }

    /// Waits until the entrants tag `name` as absent as `tags` say, e.g.
    /// `"absent in Round robin: from round 2 on, absent"`.
    ///
    /// # Panics
    /// Panics if they do not in time, with what they tag instead.
    pub async fn expect_absent_tags(&self, name: &str, tags: &[&str]) -> WebDriverResult<()> {
        self.go_to_entrants().await?;
        self.page
            .expect_texts(
                By::XPath(format!(
                    "//ol[@id='entrant-list']/li[span[@class='name' and {}='{name}']]\
                     //a[contains(@class,'absent-tag')]",
                    without_isolation_marks("normalize-space()")
                )),
                tags,
            )
            .await
    }

    /// The button opening the menu of the round shown in the phase's rounds, or, where the phase
    /// has several divisions, of the current round of the division headed `division`.
    fn round_menu_button(division: Option<&str>) -> By {
        match division {
            None => By::Id("round-menu-button"),
            Some(division) => By::XPath(format!(
                "//*[contains(@class, 'division-rounds')]/section[{}='{division}']\
                 //button[starts-with(@id, 'round-menu-button')]",
                without_isolation_marks("normalize-space(.//h3)")
            )),
        }
    }

    /// Opens the menu of [`Self::round_menu_button`], unless it is open, and returns its button.
    async fn open_round_menu(&self, division: Option<&str>) -> WebDriverResult<WebElement> {
        self.show_rounds().await?;
        let button = self
            .page
            .query(Self::round_menu_button(division))
            .and_displayed()
            .first()
            .await?;
        if button.attr("aria-expanded").await?.as_deref() != Some("true") {
            self.click_in_sight(&button).await?;
        }
        Ok(button)
    }

    /// Waits until the menu of the round shown offers `items`, e.g. `"Unpair round 1"`, in
    /// order, or where the phase has several divisions, the menu of the card of the division
    /// headed `division`, then closes it again.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it offers instead.
    pub async fn expect_round_menu(
        &self,
        division: Option<&str>,
        items: &[&str],
    ) -> WebDriverResult<()> {
        let button = self.open_round_menu(division).await?;
        let panel = button.attr("aria-controls").await?.unwrap_or_default();
        self.page
            .expect_texts(By::Css(format!("#{panel} button")), items)
            .await?;
        self.click_in_sight(&button).await
    }

    /// Chooses `item` of the menu of the round shown, e.g. `"Unpair round 2"`, or where the phase
    /// has several divisions, of the card of the division headed `division`.
    pub async fn choose_in_round_menu(
        &self,
        division: Option<&str>,
        item: &str,
    ) -> WebDriverResult<()> {
        self.open_round_menu(division).await?;
        self.click(item).await
    }

    /// Changes the matches of the round shown, or of the current round of the division headed
    /// `division` where the phase has several: swaps each pair of teams of `swaps`, by their
    /// names, in turn, then changes the round to the matches swapped.
    pub async fn change_matches(
        &self,
        division: Option<&str>,
        swaps: &[(&str, &str)],
    ) -> WebDriverResult<()> {
        let item = match division {
            Some(division) => format!("Change matches of {division}"),
            None => "Change matches".to_owned(),
        };
        self.choose_in_round_menu(division, &item).await?;
        for (a, b) in swaps {
            self.swap_in_dialog(a, b).await?;
        }
        self.click_in_dialog("Change matches").await?;
        self.expect_no_dialog().await
    }

    /// Swaps the teams named `a` and `b` in the dialog changing the matches of a round.
    pub async fn swap_in_dialog(&self, a: &str, b: &str) -> WebDriverResult<()> {
        self.choose_in_dialog("swap-first", a).await?;
        self.choose_in_dialog("swap-second", b).await?;
        Page::pause().await;
        self.click_in_dialog("Swap").await
    }

    /// The matches the dialog changing the matches of a round lists, each by the names of its
    /// teams, side A first.
    pub async fn matches_in_dialog(&self) -> WebDriverResult<Vec<[String; 2]>> {
        let mut matches = Vec::new();
        for item in self
            .page
            .query(By::Css("#changed-matches > li"))
            .all_from_selector_required()
            .await?
        {
            // not its `text`, which is empty until the dialog has begun to fade in
            let text = item.prop("textContent").await?.expect("an element");
            let text = text.replace(ISOLATION_MARKS, "");
            let (a, b) = text.split_once(" – ").expect("two teams");
            matches.push([a.to_owned(), b.to_owned()]);
        }
        Ok(matches)
    }

    /// Waits until the dialog changing the matches of a round warns that each of `pairs` also
    /// meets in one of the rounds `rounds`, the same for all, in order, and of nothing else.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it warns instead.
    pub async fn expect_rematches(
        &self,
        pairs: &[[&str; 2]],
        rounds: &[u32],
    ) -> WebDriverResult<()> {
        let alternatives: Vec<Vec<String>> = rounds
            .iter()
            .map(|round| {
                pairs
                    .iter()
                    .map(|[a, b]| format!("{a} and {b} also meet in round {round}."))
                    .collect()
            })
            .collect();
        let alternatives: Vec<Vec<&str>> = alternatives
            .iter()
            .map(|texts| texts.iter().map(String::as_str).collect())
            .collect();
        let alternatives: Vec<&[&str]> = alternatives.iter().map(Vec::as_slice).collect();
        self.page
            .expect_texts_of(
                By::Css(".change-matches [role='status'] .warnings"),
                &alternatives,
            )
            .await
    }

    /// Waits until the dialog changing the matches of a round lists `matches`, e.g.
    /// `"Alice – Bob"`, in order.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it lists instead.
    pub async fn expect_changed_matches(&self, matches: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#changed-matches > li"), matches)
            .await
    }

    /// Waits until the standings mark `count` teams as withdrawn.
    ///
    /// # Panics
    /// Panics if they do not in time.
    pub async fn expect_withdrawn_in_standings(&self, count: usize) -> WebDriverResult<()> {
        self.in_view("standings", async || {
            let withdrawn = vec!["withdrawn"; count];
            self.page
                .expect_texts(By::Css("#standing-list .withdrawn-tag"), &withdrawn)
                .await
        })
        .await
    }

    /// Waits until the matches of the round shown lost by forfeit since a side is absent or
    /// withdrew say `notes` in place of their buttons, e.g. `["Absent"]`.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_decided_by_absence(&self, notes: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("#match-list .by-absence"), notes)
            .await
    }

    /// Waits until the sides of the bracket that lost by their absence or withdrawal are `sides`,
    /// in any order: each its name and what is noted after it, at the right edge of its line, e.g.
    /// `("Alice", "Absent")`.
    ///
    /// # Panics
    /// Panics if they are not in time.
    pub async fn expect_absent_in_bracket(&self, sides: &[(&str, &str)]) -> WebDriverResult<()> {
        let expected: Vec<_> = sides
            .iter()
            .map(|(name, note)| format!("{name}, {note}"))
            .collect();
        self.page
            .expect_script(
                r#"
                const notes = [...document.querySelectorAll(".bracket .by-absence")];
                const said = notes.map((note) => note.parentElement.textContent).sort();
                const expected = arguments[0].sort();
                if (JSON.stringify(said) !== JSON.stringify(expected)) {
                    return `they are ${JSON.stringify(said)}`;
                }
                const off = notes.filter((note) => {
                    const range = document.createRange();
                    range.setStartBefore(note.parentElement.firstChild);
                    range.setEndBefore(note);
                    const name = range.getBoundingClientRect();
                    const side = note.parentElement.getBoundingClientRect();
                    const shown = note.getBoundingClientRect();
                    return shown.top >= name.bottom || shown.bottom <= name.top
                        || shown.left < name.right || Math.abs(shown.right - side.right) > 1;
                });
                return off.length > 0 ? `${off.length} are not at the edge of the line` : null;
                "#,
                vec![expected.into()],
                &format!("the sides absent in the bracket must be {sides:?}"),
            )
            .await
    }

    /// Chooses `option` in the choice of the result in the dialog open whether a side forfeited
    /// the match, e.g. `"Alice did not turn up"`.
    pub async fn choose_forfeit(&self, option: &str) -> WebDriverResult<()> {
        let option = self
            .page
            .query(By::XPath(format!(
                "//*[@role='dialog']//select[@id='result-forfeit']/option[{}='{option}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        option.click().await?;
        Page::pause().await;
        Ok(())
    }

    /// Chooses the result `value` in the choice labelled `label` of the result in the dialog open:
    /// `"a"` for a win of the side shown first, `"b"` for one of the other, or `"draw"`, so that a
    /// test need not know which side an entrant was drawn on.
    pub async fn choose_result_of_side(&self, label: &str, value: &str) -> WebDriverResult<()> {
        let option = self
            .page
            .query(By::XPath(format!(
                "//*[@role='dialog']//div[@class='result-choice'][label[{}='{label}']]/select/\
                 option[@value='{value}']",
                without_isolation_marks("normalize-space()")
            )))
            .first()
            .await?;
        option.click().await?;
        Page::pause().await;
        Ok(())
    }

    /// Waits until the dialog of a result open shows the results of its parts not overridden as
    /// `outcomes`, e.g. `"Match: Bob wins"`, the parts in order and the match last.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_result_outcomes(&self, outcomes: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=dialog] .result-outcome output"), outcomes)
            .await
    }

    /// Waits until the dialog of a result open shows `outcomes`, as
    /// [`Self::expect_result_outcomes`] does, with each score in them read from either side, e.g.
    /// `"Match: Alice wins (2–1)"` or `"Match: Alice wins (1–2)"`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_result_outcomes_either_way(
        &self,
        outcomes: &[&str],
    ) -> WebDriverResult<()> {
        let mirrored: Vec<String> = outcomes.iter().map(|outcome| mirrored(outcome)).collect();
        let mirrored: Vec<&str> = mirrored.iter().map(String::as_str).collect();
        self.page
            .expect_texts_of(
                By::Css("[role=dialog] .result-outcome output"),
                &[outcomes, &mirrored],
            )
            .await
    }

    /// Waits until the dialog of a finished match, opened by its details, shows the values of its
    /// parts as one of `alternatives`, those of each part in turn, each side's in the order of the
    /// sides, e.g. `["21", "17", "19", "21"]` of two games; those of the winner of each part
    /// marked as `winners`, in the same order; and its result `outcome`, e.g. `"Match: Alice wins
    /// (2–1)"`, with each score in it read from either side. Take one alternative for each side
    /// Alice may be on.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it shows instead.
    pub async fn expect_reported_result(
        &self,
        alternatives: &[&[&str]],
        winners: &[&str],
        outcome: &str,
    ) -> WebDriverResult<()> {
        self.page
            .expect_texts_of(By::Css("#result-details tbody td"), alternatives)
            .await?;
        self.page
            .expect_texts(By::Css("#result-details tbody td.won"), winners)
            .await?;
        self.page
            .expect_texts_of(
                By::Css("#result-details .reported-outcome"),
                &[&[outcome], &[&mirrored(outcome)]],
            )
            .await
    }

    /// Waits until the dialog of a result open offers to choose the results labelled `labels`,
    /// e.g. `"Result: Match"`, as while overriding them; none if not overriding.
    ///
    /// # Panics
    /// Panics if it does not in time, with the choices offered instead.
    pub async fn expect_result_choices(&self, labels: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=dialog] .result-choice label"), labels)
            .await
    }

    /// Waits until the choice of the result labelled `label` in the dialog open offers one of
    /// `alternatives`, the texts of its options in order, e.g. the sides of a match either way.
    ///
    /// # Panics
    /// Panics if it does not in time, with the options offered instead.
    pub async fn expect_results_offered(
        &self,
        label: &str,
        alternatives: &[&[&str]],
    ) -> WebDriverResult<()> {
        self.page
            .expect_texts_of(
                By::XPath(format!(
                    "//*[@role='dialog']//div[@class='result-choice'][label[{}='{label}']]/select/\
                     option",
                    without_isolation_marks("normalize-space()")
                )),
                alternatives,
            )
            .await
    }

    /// Waits until the dialog of a result open points out `warnings`, in the order of its fields.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it points out instead.
    pub async fn expect_result_warnings(&self, warnings: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=dialog] .warnings"), warnings)
            .await
    }

    /// Waits until the dialog open says why values typed into it are not taken, `issues`.
    ///
    /// # Panics
    /// Panics if it does not in time, with what it says instead.
    pub async fn expect_result_issues(&self, issues: &[&str]) -> WebDriverResult<()> {
        self.page
            .expect_texts(By::Css("[role=dialog] .issues p"), issues)
            .await
    }

    fn labelled(&self, label: &str) -> e2e_harness::thirtyfour::extensions::query::ElementQuery {
        // a link too, e.g. one of the steps of the checklist
        self.page.query(By::XPath(format!(
            "//*[self::button or self::a][{}='{label}']",
            without_isolation_marks("@aria-label")
        )))
    }
}

/// `text` with each score in it read from the other side, e.g. `"17–21 21–19"` of `"21–17 19–21"`,
/// `"1–2 (17–21 21–19 15–21)"` of `"2–1 (21–17 19–21 21–15)"`, or `"Alice wins (1–2)"` of
/// `"Alice wins (2–1)"`; words without an en dash stay.
fn mirrored(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let score = word.trim_start_matches('(').trim_end_matches(')');
            match score.split_once('–') {
                Some((a, b)) => word.replacen(score, &format!("{b}–{a}"), 1),
                None => word.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The field of the last round of the absence of `name` in a phase's players.
fn last_round_of(name: &str) -> By {
    By::Css(format!(
        "#absence-list input[aria-label^='Last round of the absence of'][aria-label*='{name}']"
    ))
}

/// The id of the element of the field at `path` of the form of a phase, as the GUI makes it, e.g.
/// `field-metrics-1-points_for_win` for `metrics[1].points_for_win`.
fn field_id(path: &str) -> String {
    let path = path.replace(['.', '[', ']'], "-").replace("--", "-");
    format!("field-{}", path.trim_end_matches('-'))
}

/// The selector of the element with the id `id` of the form of a phase: that of the dialog open, or
/// of the last phase of the form of all phases, whose ids start with that of the phase, or of its
/// settings of the whole competition.
fn in_form(id: &str) -> String {
    format!(
        ":is([role=dialog] [id='{id}'], #phases-form [id='{id}'], \
         #phases-form ol.phases > li:last-child [id$='-{id}'])"
    )
}

/// The selector of the element of the field at `path` of the form of a phase, see [`in_form`].
fn in_field(path: &str) -> String {
    in_form(&field_id(path))
}

/// The XPath condition of an element whose id ends in `id`.
fn id_ends_in(id: &str) -> String {
    format!("substring(@id, string-length(@id) - string-length('{id}') + 1) = '{id}'")
}

/// The XPath of the string `expression` without the [`ISOLATION_MARKS`] in it.
fn without_isolation_marks(expression: &str) -> String {
    let marks: String = ISOLATION_MARKS.iter().collect();
    format!("translate({expression}, '{marks}', '')")
}
