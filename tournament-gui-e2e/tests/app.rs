//! The page as an app: offline, installed, and what it says while the browser may not keep what is
//! stored, which headless Chrome refuses to.

use tournament_gui_e2e::{
    COMPETITION, Gui, OWN_PHASES, run, run_in_competition_to_set_up, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// The warning, in English, while the browser offers to install the page, as headless Chrome does.
const NOT_PERSISTED: [&str; 3] = [
    "This browser may not keep the competitions stored here.",
    "For example in a private window, or when it runs short of space. Export them to keep a copy.",
    "Installed as an app, the page is usually allowed to keep them.",
];

/// At a venue without a network, a page opened before still opens, with what is stored.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_page_opened_before_opens_offline() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.page.expect_kept_offline().await?;

        gui.page.go_offline().await;
        gui.page.reload().await?;

        gui.expect_open(COMPETITION).await?;
        gui.expect_entrants(&["Alice"]).await?;
        gui.add_entrant("Bob").await?;
        gui.expect_entrants(&["Alice", "Bob"]).await
    })
    .await;
}

/// The page asks for all its stylesheets as it starts: a part of it that asked for its own once
/// shown would show without it first, then move from under the pointer, and would stay without it
/// on a page kept for offline use before.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_list_of_choices_needs_no_stylesheet_the_page_did_not_start_with() {
    run(async |gui| {
        let at_the_start = stylesheets(&gui).await?;

        gui.new_competition(COMPETITION).await?;
        gui.choose_how_played(OWN_PHASES).await?;
        gui.open_choice("ranking").await?;

        assert_eq!(stylesheets(&gui).await?, at_the_start);
        Ok(())
    })
    .await;
}

/// The URLs of the stylesheets the page has asked for so far.
async fn stylesheets(gui: &Gui) -> WebDriverResult<Vec<String>> {
    gui.driver
        .execute(
            "const links = document.querySelectorAll('link[rel=stylesheet]');
            return [...links].map((link) => link.href);",
            Vec::new(),
        )
        .await?
        .convert()
}

/// The tab names the place and the competition shown, in plain text without the marks isolating
/// them. On the list, the focus starts at the top of what it shows, rather than on the page's
/// body; in the help, on the button closing it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_tab_is_titled_by_the_place_and_the_competition() {
    run_in_competition_to_set_up(async |gui| {
        gui.page.expect_title("Overview · Cup – Tournamo").await?;
        gui.go_to("Entrants").await?;
        gui.page.expect_title("Entrants · Cup – Tournamo").await?;

        gui.follow("All competitions").await?;

        gui.page.expect_title("Tournamo").await?;
        gui.expect_focus_on("main").await?;
        gui.follow_page_link("Help").await?;
        gui.expect_focus("Close").await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_page_can_be_installed() {
    run_in_new_competition(async |gui| gui.page.expect_installable().await).await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_warning_that_the_browser_may_not_keep_competitions_offers_to_export() {
    run_in_new_competition(async |gui| {
        gui.unfold_storage_warning().await?;
        gui.expect_storage_warning(&NOT_PERSISTED).await?;

        gui.click("Export this competition").await?;

        gui.page.expect_download("Cup.json").await?;
        Ok(())
    })
    .await;
}

/// The offer to install the page is shown once, so its button goes, and the focus moves on.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn installing_the_page_from_the_warning_moves_the_focus_on() {
    run_in_new_competition(async |gui| {
        gui.unfold_storage_warning().await?;
        gui.expect_storage_warning(&NOT_PERSISTED).await?;
        // in place of the browser's own dialog, which no test can answer
        gui.page
            .expect_script(
                "window.tournamoInstallPrompt = { prompt() { window.prompted = true; } };
                return null;",
                Vec::new(),
                "the offer to install replaced",
            )
            .await?;

        gui.click("Install the app").await?;

        gui.expect_storage_warning(&NOT_PERSISTED[..2]).await?;
        gui.expect_focus_on_content().await?;
        gui.page
            .expect_script(
                "return window.prompted ? null : 'not asked';",
                Vec::new(),
                "the browser must be asked to install the page",
            )
            .await
    })
    .await;
}

/// The warning takes one line, which unfolds it, so that it leaves a phone's screen to the
/// competition; unfolded, it stays so on the next visit, until folded again.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_warning_that_the_browser_may_not_keep_competitions_takes_one_line() {
    run_in_new_competition(async |gui| {
        let first_line = || async {
            gui.page
                .query(By::Css(".warning summary"))
                .first()
                .await?
                .click()
                .await
        };
        gui.expect_storage_warning(&NOT_PERSISTED[..1]).await?;

        first_line().await?;

        gui.expect_storage_warning(&NOT_PERSISTED).await?;
        gui.page.reload().await?;
        gui.expect_open(COMPETITION).await?;
        gui.expect_storage_warning(&NOT_PERSISTED).await?;
        first_line().await?;
        gui.expect_storage_warning(&NOT_PERSISTED[..1]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_warning_that_the_browser_may_not_keep_competitions_can_be_dismissed_for_good() {
    run_in_new_competition(async |gui| {
        gui.unfold_storage_warning().await?;

        gui.click("Don’t show again").await?;

        gui.expect_storage_warning(&[]).await?;
        gui.expect_focus_on_content().await?;
        gui.page.reload().await?;
        gui.expect_open(COMPETITION).await?;
        gui.expect_storage_warning(&[]).await
    })
    .await;
}
