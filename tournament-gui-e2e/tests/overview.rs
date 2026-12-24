//! The overview of a started competition: what needs the operator now, how far each phase is,
//! and once finished the podium. Before the start it is a checklist, see `setup.rs`.

use tournament_gui_e2e::{
    Gui, run_in_competition_to_set_up, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult, stringmatch::StringMatch},
};

/// Enters `names` and a phase of the format `format`, and starts.
async fn start(gui: &Gui, names: &[&str], format: &str) -> WebDriverResult<()> {
    for name in names {
        gui.add_entrant(name).await?;
    }
    gui.choose_format(format).await?;
    gui.add_phase().await?;
    gui.start().await
}

/// Seven entrants in two groups: the overview says how many matches are ready, and how far the
/// phase is.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_overview_says_what_is_ready_and_how_far_each_phase_is() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.go_to("Overview").await?;

        gui.expect_needs(&["3 matches are ready to play."]).await?;
        gui.expect_phase_progress(&["Round 1 of 3 · 0/9 played"])
            .await?;
        gui.page.check_accessibility().await?;
        gui.show_floor().await?;
        gui.enter_result("1 1").await?;
        gui.go_to("Overview").await?;
        gui.expect_phase_progress(&["Round 1 of 3 · 1/9 played"])
            .await
    })
    .await;
}

/// The start of a Swiss says to pair its first round, and the lists count the matches of all its
/// rounds from then on.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_start_of_a_swiss_says_to_pair_its_first_round() {
    run_in_new_competition(async |gui| {
        start(&gui, &["Alice", "Bob", "Carol", "Dave"], "Dutch system").await?;
        gui.click_in_dialog("Start anyway").await?;

        gui.expect_announcement("Started. Pair round 1 to get the first matches.")
            .await?;
        gui.expect_phase_counts(&["0/6"]).await?;
        gui.go_to("Overview").await?;
        gui.expect_needs(&["Pair round 1"]).await?;
        gui.expect_phase_progress(&["0/6 played"]).await?;

        gui.click("Pair round 1").await?;

        gui.expect_phase_counts(&["0/6"]).await?;
        gui.expect_phase_progress(&["Round 1 of 3 · 0/6 played"])
            .await
    })
    .await;
}

/// Of two phases starting with the competition, the start names the Swiss that may end early, and
/// a later phase is asked about at its own start, which leads to its settings.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn each_swiss_that_may_end_early_is_asked_about_at_its_start() {
    let asked = |phase| {
        format!(
            "{phase}: So many rounds for so few entrants: there may be no pairing left before the \
             last round, and the phase then ends early. The number of rounds can still be changed \
             while the phase runs."
        )
    };
    let question = || By::Css("[role=dialog] h2 + *");
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"] {
            gui.add_entrant(name).await?;
        }
        gui.type_phase_name("Opening").await?;
        gui.choose_format("Round robin").await?;
        gui.click("Only some places").await?;
        gui.enter_place(0, "to", "2").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Swiss").await?;
        gui.choose_format("Dutch system").await?;
        gui.choose_source(0, "the registration").await?;
        gui.enter_place(0, "from", "3").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Rest").await?;
        gui.choose_format("Dutch system").await?;
        gui.choose_source(0, "Opening").await?;
        gui.add_phase().await?;

        gui.start().await?;
        gui.page
            .expect_texts(question(), &[&asked("Swiss")])
            .await?;
        gui.click_in_dialog("Start anyway").await?;
        // who plays the round robin is drawn by lot
        gui.win_playable_in_order(&["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"])
            .await?;
        gui.go_to("Overview").await?;
        gui.click("Start Rest").await?;
        gui.page.expect_texts(question(), &[&asked("Rest")]).await?;
        gui.click_in_dialog("Change rounds or format").await?;
        gui.expect_place("Rest").await?;
        gui.click("Start Rest").await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.click("Pair round 1").await
    })
    .await;
}

/// A round to pair is paired from the overview, which then says the matches are ready, the focus
/// on its heading.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_round_is_paired_from_the_overview() {
    run_in_new_competition(async |gui| {
        start(&gui, &["Alice", "Bob", "Carol", "Dave"], "Dutch system").await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.go_to("Overview").await?;
        gui.expect_needs(&["Pair round 1"]).await?;

        gui.click("Pair round 1").await?;

        gui.expect_announcement("Round 1 is paired: 2 matches to play.")
            .await?;
        // the button pairing it is gone
        gui.expect_focus_on("#needs").await?;
        gui.expect_needs(&["2 matches are ready to play."]).await
    })
    .await;
}

/// The next phase starts from the overview, which says first that the lot decides a tie at its
/// cut.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_next_phase_starts_from_the_overview() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Final").await?;
        gui.choose_format("Single elimination").await?;
        gui.enter_place(0, "to", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        for number in 1..=6 {
            gui.enter_result(&format!("{number} x")).await?;
        }
        gui.go_to("Overview").await?;
        gui.expect_phase_progress(&["Finished"]).await?;
        gui.expect_needs(&["Start Final"]).await?;
        gui.page
            .expect(
                By::Css(".needs .warnings"),
                |query| query.with_text(StringMatch::new("than go on: the lot takes").partial()),
                "the tie at the cut, decided by lot",
            )
            .await?;
        gui.page.check_accessibility().await?;

        gui.click("Start Final").await?;
        gui.click("Start anyway").await?;

        gui.expect_place("Final").await
    })
    .await;
}

/// Once finished, the overview says who won, and shows the podium.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_finished_competition_shows_its_podium() {
    run_in_new_competition(async |gui| {
        start(&gui, &["Alice", "Bob"], "Round robin").await?;
        gui.show_floor().await?;
        gui.click_labelled("Alice wins").await?;

        gui.go_to("Overview").await?;

        gui.expect_winners(Some("Winner: Alice")).await?;
        gui.expect_overview_podium(&["Alice", "Bob"]).await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The checklist fits the narrowest phone, in German, whose words are longer.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_checklist_fits_the_narrowest_phone_in_german() {
    run_in_competition_to_set_up(async |gui| {
        gui.page.resize(320, 640).await?;
        gui.choose_language("Deutsch").await?;

        gui.page
            .expect_room_for_words(".checklist h3, .checklist .button, .checklist button")
            .await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}
