//! The help, a dialog which every screen opens beside the links to the manual and the source code.

use tournament_gui_e2e::{
    run, run_in_new_competition,
    thirtyfour::{By, Key},
};

const REPOSITORY: &str = "https://github.com/blacktemplar/tournamo";

/// The help says that the competitions stay in the browser, names the version, leads to the
/// source code and names the media owner (the one the gui-e2e hook builds the page with); it is a
/// dialog over the screen, which closing it leaves as it was, the focus back on the button that
/// opened it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_help_says_where_the_competitions_are_kept() {
    run_in_new_competition(async |gui| {
        gui.go_to("Entrants").await?;
        let fragment = gui.page.fragment().await?;

        gui.follow_page_link("Help").await?;

        gui.expect_dialog("Help").await?;
        gui.page
            .expect_texts(
                By::Css(".help h3"),
                &[
                    "Running a competition",
                    "When something goes wrong",
                    "Formats and standings",
                    "Seeding",
                    "Your data stays on your device",
                    "Offline use and installation",
                    "Open source",
                ],
            )
            .await?;
        // this crate has the version of the workspace, as the page has
        let version = format!("This is version {}.", env!("CARGO_PKG_VERSION"));
        gui.page
            .expect_texts(
                By::Css(".help section:last-child p:nth-of-type(2)"),
                &[&version],
            )
            .await?;
        let source = gui
            .page
            .query(By::Css(".help section:last-child a"))
            .first()
            .await?;
        assert_eq!(source.attr("href").await?.as_deref(), Some(REPOSITORY));
        gui.page
            .expect_texts(
                By::Css(".help section:last-child p:last-child"),
                &["Media owner (disclosure under § 25 MedienG): Jane Doe, Vienna, Austria."],
            )
            .await?;
        assert_eq!(gui.page.fragment().await?, fragment);
        gui.page.check_accessibility().await?;

        gui.click_in_dialog("Close").await?;

        gui.expect_no_dialog().await?;
        gui.page.expect_title("Entrants · Cup – Tournamo").await?;
        gui.expect_focus_labelled("Help").await
    })
    .await;
}

/// The list of competitions says what the page is for and opens the help at how a competition is
/// run; the help explains every format, criterion and metric by its label and description. A URL
/// naming a section of it opens it there, over what the URL named before, which it names again;
/// also as the page loads, over the list of competitions.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_help_explains_how_a_competition_is_run() {
    run(async |gui| {
        gui.click("How it works").await?;

        gui.expect_dialog("Help").await?;
        gui.page.expect_in_view("#help-running").await?;
        gui.expect_explained("Round robin", "Everyone plays everyone.")
            .await?;
        gui.expect_explained(
            "More Sonneborn-Berger",
            "A tie break favouring those who beat or drew stronger opponents.",
        )
        .await?;
        gui.expect_explained(
            "Win-draw-loss record",
            "How many matches were won, drawn and lost, and the byes.",
        )
        .await?;
        gui.page.check_accessibility().await?;
        gui.page.go_to_fragment("help-formats").await?;
        gui.page.expect_in_view("#help-formats").await?;
        // the section may be in view before the page puts the URL back
        gui.page
            .expect_script(
                "return location.hash || null;",
                Vec::new(),
                "at the URL it was opened over",
            )
            .await?;
        gui.press(Key::Escape).await?;
        gui.expect_no_dialog().await?;

        gui.page.open_at("help-seeding").await?;

        gui.expect_dialog("Help").await?;
        gui.page.expect_in_view("#help-seeding").await?;
        assert_eq!(gui.page.fragment().await?, "");
        gui.click_in_dialog("Close").await?;
        gui.expect_no_dialog().await?;
        gui.expect_competitions(&[]).await
    })
    .await;
}

/// Where the screen is narrow, the menu of the bar opens the help; closing it puts the focus back
/// on the menu's button, the menu being closed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn on_a_phone_the_menu_opens_the_help() {
    run_in_new_competition(async |gui| {
        gui.page.resize(390, 844).await?;

        gui.follow_page_link("Help").await?;

        gui.expect_dialog("Help").await?;
        gui.page.check_accessibility().await?;
        gui.press(Key::Escape).await?;
        gui.expect_no_dialog().await?;
        gui.expect_focus_on("#page-menu-button").await
    })
    .await;
}

/// Every screen and the help link to the manual, deployed next to the page in the language shown:
/// the help below each section, and each entry of its glossary to where the manual describes it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_help_links_to_the_manual() {
    run(async |gui| {
        let manual = gui
            .page
            .query(By::Css(".page-links a[aria-label='Manual']"))
            .first()
            .await?;
        assert_eq!(
            manual.attr("href").await?.as_deref(),
            Some("manual/en/index.html")
        );
        gui.follow_page_link("Help").await?;

        let linked = async |xpath: &str| {
            let link = gui.page.query(By::XPath(xpath)).first().await?;
            link.attr("href").await
        };
        assert_eq!(
            linked("//dl[@class='glossary']/dt/a[.='Round robin']")
                .await?
                .as_deref(),
            Some("manual/en/reference/formats/round-robin.html")
        );
        assert_eq!(
            linked("//dl[@class='glossary']/dt/a[.='More points']")
                .await?
                .as_deref(),
            Some("manual/en/reference/criteria.html#tournament_engine-more_points")
        );
        assert_eq!(
            linked("//ul[@class='in-manual']//a[.='Late entrants']")
                .await?
                .as_deref(),
            Some("manual/en/running/late-entrants.html")
        );
        Ok(())
    })
    .await;
}

/// Every screen links to the source code: where the screen is wide by an icon at the end of the
/// bar on top or, on a competition, at the bottom of its sidebar; where it is narrow in the menu of
/// the bar, which a press outside closes.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn every_screen_links_to_the_source_code() {
    run(async |gui| {
        let icon = async || {
            let source = gui
                .page
                .query(By::Css(".page-links a[aria-label='Source code']"))
                .and_displayed()
                .first()
                .await?;
            source.attr("href").await
        };
        assert_eq!(icon().await?.as_deref(), Some(REPOSITORY));
        gui.new_competition("Cup").await?;
        assert_eq!(icon().await?.as_deref(), Some(REPOSITORY));

        gui.page.resize(390, 844).await?;
        gui.open_page_menu().await?;
        let source = gui.page.query(By::LinkText("Source code")).first().await?;
        assert_eq!(source.attr("href").await?.as_deref(), Some(REPOSITORY));
        gui.page
            .query(By::Css(".bar h1"))
            .first()
            .await?
            .click()
            .await?;
        gui.page
            .query(By::Id("page-menu"))
            .and_not_displayed()
            .first()
            .await
            .map(drop)
    })
    .await;
}
