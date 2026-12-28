//! Leaving the form of the phases before the start with changes that are not saved: it asks, and
//! goes on to where the operator was going, or stays as it was.

use tournament_gui_e2e::{
    Gui, OWN_PHASES, run_in_new_competition,
    thirtyfour::{By, Key, error::WebDriverResult},
};

const TEMPLATE: &str = "Groups and knockout";

/// The template offered right before [`TEMPLATE`], and how its only phase is headed.
const OTHER_TEMPLATE: &str = "Double elimination";
const OTHER_PHASE: &str = "1 · Double elimination";

/// A phone, whose bar at the bottom has the links to the places.
const PHONE: (u32, u32) = (360, 740);

/// Saves the phases of [`TEMPLATE`], their knockout taking 4 places, and opens their form, come to
/// from the overview.
async fn edit(gui: &Gui) -> WebDriverResult<()> {
    gui.choose_how_played(TEMPLATE).await?;
    gui.save_phases().await?;
    gui.go_to("Overview").await?;
    gui.expect_place("Overview").await?;
    gui.edit_phases().await
}

/// Changes the places the knockout takes to `last`.
async fn change(gui: &Gui, last: &str) -> WebDriverResult<()> {
    gui.enter_last_place_in_phase("Knockout", last).await?;
    gui.expect_disabled("Undo").await
}

/// Waits until the form shows the places the knockout takes as `last`, at the URL `fragment`, and
/// asks nothing.
async fn expect_kept(gui: &Gui, last: &str, fragment: &str) -> WebDriverResult<()> {
    gui.expect_no_alert_dialog().await?;
    gui.expect_last_place_in_phase("Knockout", last).await?;
    gui.expect_disabled("Undo").await?;
    gui.expect_place("How it is played").await?;
    assert_eq!(gui.page.fragment().await?, fragment);
    Ok(())
}

/// Leaves the form by `leave`, which goes to the place titled `title`, with each answer: keeping on
/// editing stays, the others go there, the changes saved or not.
async fn leave_with_each_answer(
    gui: &Gui,
    title: &str,
    leave: impl AsyncFn() -> WebDriverResult<()>,
    come_back: impl AsyncFn() -> WebDriverResult<()>,
) -> WebDriverResult<()> {
    let fragment = gui.page.fragment().await?;
    change(gui, "6").await?;
    leave().await?;
    gui.expect_alert_dialog("Save the changes?").await?;
    gui.expect_focus("Keep editing").await?;
    gui.page.check_accessibility().await?;
    gui.answer_leaving("Keep editing").await?;
    expect_kept(gui, "6", &fragment).await?;

    leave().await?;
    gui.answer_leaving("Discard changes").await?;
    gui.expect_place(title).await?;
    come_back().await?;
    gui.edit_phases().await?;
    gui.expect_last_place_in_phase("Knockout", "4").await?;

    change(gui, "6").await?;
    leave().await?;
    gui.answer_leaving("Save").await?;
    gui.expect_place(title).await?;
    come_back().await?;
    gui.edit_phases().await?;
    gui.expect_last_place_in_phase("Knockout", "6").await
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_link_of_the_sidebar_asks_before_it_leaves_changes() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        let to_entrants = async || gui.go_to("Entrants").await;
        leave_with_each_answer(&gui, "Entrants", to_entrants, async || Ok(())).await?;

        // without changes nothing is asked, and the form is not kept
        gui.go_to("Entrants").await?;
        gui.expect_place("Entrants").await?;
        gui.go_to_how_played().await?;
        gui.expect_phase_list(&[
            ("Group phase", "Everyone registered"),
            ("Knockout", "Places 1–6 of Group phase"),
        ])
        .await
    })
    .await;
}

/// The focus returns to the link, which had it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn on_a_phone_the_bar_at_the_bottom_asks_before_it_leaves_changes() {
    run_in_new_competition(async |gui| {
        gui.page.resize(PHONE.0, PHONE.1).await?;
        edit(&gui).await?;
        change(&gui, "8").await?;
        gui.go_to("Entrants").await?;
        gui.answer_leaving("Keep editing").await?;
        gui.expect_focus_on(".tab-bar a[href$='/entrants']").await?;

        let to_entrants = async || gui.go_to("Entrants").await;
        leave_with_each_answer(&gui, "Entrants", to_entrants, async || Ok(())).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_list_of_competitions_is_opened_once_the_changes_are_answered_for() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        leave_with_each_answer(
            &gui,
            "Tournamo",
            async || gui.follow("All competitions").await,
            async || gui.open_competition("Cup").await,
        )
        .await
    })
    .await;
}

/// Going back asks too, however often, and leaves the history as it was: the form is where it was
/// in it, and what came before it is still there.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn going_back_asks_before_it_leaves_changes() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        let form = gui.page.fragment().await?;
        change(&gui, "6").await?;
        let place = gui.page.query(By::Css(".basic-source input"));
        place.first().await?.focus().await?;
        for _ in 0..2 {
            gui.page.back().await?;
            gui.answer_leaving("Keep editing").await?;
            expect_kept(&gui, "6", &form).await?;
            gui.expect_focus_on(".basic-source input").await?;
        }
        // a link followed and answered leaves nothing behind either
        gui.go_to("Entrants").await?;
        gui.answer_leaving("Keep editing").await?;
        expect_kept(&gui, "6", &form).await?;

        gui.page.back().await?;
        gui.answer_leaving("Discard changes").await?;
        gui.expect_place("Overview").await?;
        // the page before that: how it is played, as it was saved
        gui.page.back().await?;
        gui.expect_place("How it is played").await?;
        gui.driver.forward().await?;
        gui.expect_place("Overview").await?;
        gui.driver.forward().await?;
        gui.expect_place("How it is played").await?;

        gui.edit_phases().await?;
        change(&gui, "6").await?;
        gui.page.back().await?;
        gui.answer_leaving("Save").await?;
        gui.expect_place("Overview").await?;
        gui.expect_announcement("The 2 phases are saved.").await
    })
    .await;
}

/// Going back asks once and stays where a browser forgot the number of the entry of the history, as
/// it may when a link to the place shown is followed.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn going_back_asks_without_the_number_of_the_entry() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        let form = gui.page.fragment().await?;
        change(&gui, "6").await?;
        gui.driver
            .execute("history.replaceState(null, '')", Vec::new())
            .await?;
        gui.page.back().await?;
        gui.answer_leaving("Keep editing").await?;
        expect_kept(&gui, "6", &form).await?;
        gui.page.back().await?;
        gui.answer_leaving("Discard changes").await?;
        gui.expect_place("Overview").await
    })
    .await;
}

/// While a setting does not fit, the question offers no saving and says why.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn phases_that_cannot_be_saved_are_only_discarded_or_kept() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        change(&gui, "six").await?;
        gui.go_to("Entrants").await?;
        gui.expect_alert_dialog("Save the changes?").await?;
        gui.page
            .expect_texts(
                By::Css("[role=alertdialog] p"),
                &[
                    "The phases cannot be saved yet, since some of their settings do not fit. \
                     Keep editing to change them, or discard the changes.",
                ],
            )
            .await?;
        gui.page
            .expect_texts(
                By::Css("[role=alertdialog] button"),
                &["Discard changes", "Keep editing"],
            )
            .await?;
        gui.page.check_accessibility().await?;
        gui.press(Key::Escape).await?;
        gui.expect_no_alert_dialog().await?;
        gui.expect_invalid_place("Enter a place: a whole number from 1.")
            .await
    })
    .await;
}

/// The browser asks before it reloads the page while there are changes, and only then; reloaded,
/// the page still knows its way through the history.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_browser_asks_before_it_reloads_the_page_with_changes() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        let form = gui.page.fragment().await?;
        change(&gui, "6").await?;
        assert!(gui.page.leave().await?);
        gui.expect_last_place_in_phase("Knockout", "6").await?;

        gui.save_phases().await?;
        gui.expect_enabled("Undo").await?;
        assert!(!gui.page.leave().await?);

        gui.expect_place("How it is played").await?;
        gui.edit_phases().await?;
        gui.enter_last_place_in_phase("Knockout", "4").await?;
        gui.page.back().await?;
        gui.answer_leaving("Keep editing").await?;
        gui.expect_last_place_in_phase("Knockout", "4").await?;
        assert_eq!(gui.page.fragment().await?, form);
        gui.page.back().await?;
        gui.answer_leaving("Discard changes").await?;
        gui.expect_place("Overview").await
    })
    .await;
}

/// The help opened by its URL is no leaving: it opens over the form, which stays, and going back
/// still leads to what came before the form.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_help_opens_over_the_form_without_a_question() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        let form = gui.page.fragment().await?;
        change(&gui, "6").await?;

        gui.page.go_to_fragment("help-formats").await?;
        gui.expect_dialog("Help").await?;
        gui.click_in_dialog("Close").await?;
        gui.expect_no_dialog().await?;
        expect_kept(&gui, "6", &form).await?;

        gui.page.back().await?;
        gui.answer_leaving("Discard changes").await?;
        gui.expect_place("Overview").await
    })
    .await;
}

/// The second click of a double click answers nothing, wherever it lands.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_double_click_on_cancel_leaves_the_question_open() {
    run_in_new_competition(async |gui| {
        edit(&gui).await?;
        change(&gui, "6").await?;
        gui.double_click("Cancel").await?;
        gui.answer_leaving("Keep editing").await?;
        gui.expect_last_place_in_phase("Knockout", "6").await
    })
    .await;
}

/// A template or own phases just chosen are a change, also in place of another choice; discarded,
/// nothing is chosen on coming back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_choice_just_made_is_asked_about() {
    run_in_new_competition(async |gui| {
        gui.choose_how_played(OWN_PHASES).await?;
        gui.choose_how_played(TEMPLATE).await?;
        gui.expect_basic_phases(&[]).await?;
        gui.go_to("Entrants").await?;
        gui.answer_leaving("Discard changes").await?;
        gui.expect_place("Entrants").await?;

        gui.go_to_how_played().await?;
        gui.expect_how_played(true).await?;
        gui.page
            .expect_texts(By::Css("#phases-form, .how-played input:checked"), &[])
            .await
    })
    .await;
}

/// Waits until the way of playing chosen above the form is the one labelled `label`.
async fn expect_choice(gui: &Gui, label: &str) -> WebDriverResult<()> {
    gui.page
        .expect_texts(By::Css(".how-played label:has(input:checked)"), &[label])
        .await
}

/// Answers the question whether to discard the changes for another choice by the button `answer`.
async fn answer_discarding(gui: &Gui, answer: &str) -> WebDriverResult<()> {
    gui.expect_alert_dialog("Discard the changes?").await?;
    gui.click_in_dialog(answer).await?;
    gui.expect_no_alert_dialog().await
}

/// Another template chosen, by a click or an arrow key, asks before it takes the place of a form
/// with changes: keeping on editing leaves the form and the choice as they were, however often.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn another_choice_asks_before_it_drops_changes() {
    const CHECKED: &str = ".how-played input:checked";
    run_in_new_competition(async |gui| {
        gui.choose_how_played(TEMPLATE).await?;
        gui.enter_last_place_in_phase("Knockout", "6").await?;
        for _ in 0..2 {
            gui.choose_how_played(OTHER_TEMPLATE).await?;
            gui.expect_alert_dialog("Discard the changes?").await?;
            gui.expect_focus("Keep editing").await?;
            expect_choice(&gui, TEMPLATE).await?;
            gui.page.check_accessibility().await?;
            answer_discarding(&gui, "Keep editing").await?;
            expect_choice(&gui, TEMPLATE).await?;
            gui.expect_focus_on(CHECKED).await?;
            gui.expect_last_place_in_phase("Knockout", "6").await?;
        }

        gui.press(Key::Down).await?;
        gui.expect_alert_dialog("Discard the changes?").await?;
        gui.expect_focus("Keep editing").await?;
        gui.press(Key::Escape).await?;
        gui.expect_no_alert_dialog().await?;
        expect_choice(&gui, TEMPLATE).await?;
        gui.expect_focus_on(CHECKED).await?;
        gui.expect_last_place_in_phase("Knockout", "6").await?;
        // the choice shown is no other
        gui.choose_how_played(TEMPLATE).await?;
        gui.expect_no_alert_dialog().await?;

        gui.choose_how_played(OTHER_TEMPLATE).await?;
        answer_discarding(&gui, "Discard changes").await?;
        expect_choice(&gui, OTHER_TEMPLATE).await?;
        gui.expect_focus_on(CHECKED).await?;
        gui.expect_basic_phases(&[OTHER_PHASE]).await?;

        // the other choice is not saved either
        gui.go_to("Entrants").await?;
        gui.answer_leaving("Keep editing").await?;
        gui.expect_basic_phases(&[OTHER_PHASE]).await?;

        // without changes nothing is asked, by an arrow key either
        gui.choose_how_played(TEMPLATE).await?;
        expect_choice(&gui, TEMPLATE).await?;
        gui.expect_last_place_in_phase("Knockout", "4").await?;
        gui.press(Key::Up).await?;
        expect_choice(&gui, OTHER_TEMPLATE).await?;
        gui.expect_basic_phases(&[OTHER_PHASE]).await?;
        gui.expect_no_alert_dialog().await
    })
    .await;
}

/// Phases of one's own are asked about as those of a template; once all are removed, nothing is
/// left to ask about.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn own_phases_are_dropped_for_a_template_once_asked() {
    run_in_new_competition(async |gui| {
        gui.choose_how_played(OWN_PHASES).await?;
        gui.type_phase_name("Pool").await?;
        gui.choose_how_played(TEMPLATE).await?;
        answer_discarding(&gui, "Keep editing").await?;
        expect_choice(&gui, OWN_PHASES).await?;
        gui.expect_phase_forms(&["Pool"]).await?;
        gui.save_phases().await?;

        gui.edit_phases().await?;
        gui.click_labelled("Remove phase: Pool").await?;
        gui.choose_how_played(TEMPLATE).await?;
        expect_choice(&gui, TEMPLATE).await?;
        gui.expect_phase_forms(&["Group phase", "Knockout"]).await?;
        gui.expect_no_alert_dialog().await
    })
    .await;
}
