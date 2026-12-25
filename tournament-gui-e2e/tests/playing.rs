use tournament_gui_e2e::{
    COMPETITION, Gui, Key, OWN_PHASES, run, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

/// Enters `names`, starts a round robin of them and shows its rounds.
async fn start_round_robin(gui: &Gui, names: &[&str]) -> WebDriverResult<()> {
    for name in names {
        gui.add_entrant(name).await?;
    }
    gui.choose_format("Round robin").await?;
    gui.add_phase().await?;
    gui.start().await?;
    gui.show_view("Rounds").await
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_reported_result_shows_in_the_match_and_the_standings() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.click_labelled("Bob wins").await?;

        gui.expect_results(&["Bob won"]).await?;
        gui.expect_standings(&["Bob", "Alice"]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_is_reopened() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.click_labelled("Bob wins").await?;

        gui.click_labelled("Reopen match 1").await?;

        gui.expect_results(&[]).await?;
        gui.click_labelled("Alice wins").await?;
        gui.expect_results(&["Alice won"]).await
    })
    .await;
}

/// The button reopening a match may show near where the result was reported, so it takes no tap at
/// first: a double tap reports the draw rather than reopening the match at once. The second tap
/// goes where the button showed after an earlier report, so that it meets it in any layout.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_double_tap_reporting_a_result_does_not_reopen_it() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        // a second match makes the page long enough to scroll the first clear of the toast
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;

        gui.click("Draw").await?;
        let reopen = gui.place_of("Reopen match 1").await?;
        gui.click_labelled("Reopen match 1").await?;

        gui.double_tap_ending_at("Draw", reopen).await?;

        gui.expect_results(&["Draw"]).await?;
        gui.expect_enabled("Reopen match 1").await?;
        // the place tapped was the button's
        gui.tap_at(reopen).await?;
        gui.expect_results(&[]).await
    })
    .await;
}

/// Where a match is reported, the next one takes its place, so its buttons take no tap at first: a
/// double tap reports one match, not the next one too.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_double_tap_reporting_a_result_reports_no_other_match() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"]).await?;
        gui.show_floor().await?;

        gui.double_tap("Draw").await?;

        gui.show_view("Rounds").await?;
        gui.expect_results(&["Draw"]).await?;
        gui.click("Draw").await?;
        gui.expect_results(&["Draw", "Draw"]).await
    })
    .await;
}

/// The button reporting a result typed in takes no tap right after a report either: the second of a
/// double tap does not ask for a result in the field just emptied.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_double_tap_reporting_a_result_typed_in_shows_no_error() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;
        // the first result typed in folds the hint, which moves the button
        gui.enter_result("1 x").await?;
        gui.expect_results(&["Draw"]).await?;
        gui.type_result("2 x").await?;

        gui.double_tap("Report").await?;

        gui.expect_results(&["Draw", "Draw"]).await?;
        gui.expect_no_error().await
    })
    .await;
}

/// The button reopening a match takes no click only right after a report: shown again later, as on
/// coming back to its round, it takes one at once.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_shown_again_is_reopened_at_once() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol"]).await?;
        gui.show_by_round().await?;
        gui.click("Draw").await?;
        gui.expect_enabled("Reopen match 1").await?;

        gui.click_labelled("Next round").await?;
        gui.click_labelled("Previous round").await?;

        gui.expect_enabled_at_once("Reopen match 1").await
    })
    .await;
}

/// A screen reader hears what each control is about: a draw by its match, the preview of a result
/// typed in as it changes, the standings by their caption and each row by its name; the bar's
/// buttons show their names under the pointer where only their icons show.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_controls_are_named_for_screen_readers() {
    run_in_new_competition(async |gui| {
        gui.page.resize(500, 900).await?;
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.expect_draw_named("Alice", "Bob").await?;
        gui.expect_titled("Undo").await?;
        gui.toggle_result_entry().await?;
        gui.expect_result_preview_live().await?;
        gui.click_labelled("Alice wins").await?;
        gui.show_view("Standings").await?;
        gui.expect_standings_caption("Standings").await?;
        gui.expect_standings(&["Alice", "Bob"]).await
    })
    .await;
}

/// Undo covers what was done since the competition was opened, which it says under the pointer
/// once there is nothing to undo, as after a reload.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undo_says_what_it_covers() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.click_labelled("Alice wins").await?;
        gui.expect_titled("Undo").await?;

        gui.page.reload().await?;

        gui.expect_titled(
            "Undo covers what was done here since this competition was opened. To change a \
             result reported before, edit it by its match.",
        )
        .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// Where the system asks for less motion, the toast still shows, without fading.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_toast_shows_without_motion() {
    run_in_new_competition(async |gui| {
        gui.page.emulate_reduced_motion().await?;
        start_round_robin(&gui, &["Alice", "Bob", "Carol"]).await?;

        gui.click("Draw").await?;

        gui.expect_toast("Match 1: Draw. Round 1 is finished.")
            .await
    })
    .await;
}

/// A click on the toast dismisses it, and reports nothing for the match it covers.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_click_on_the_toast_only_dismisses_it() {
    run_in_new_competition(async |gui| {
        let names = [
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ];
        for name in names {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Bracket").await?;
        // the first round in the middle, where the toast is
        gui.page.resize(390, 600).await?;
        gui.win_in_bracket("1").await?;

        gui.click_toast_over_pairing("3").await?;

        gui.page.expect_texts(By::Css(".toast"), &[]).await?;
        gui.show_view("Rounds").await?;
        assert_eq!(gui.page.rects_of("#match-list .result").await?.len(), 1);
        Ok(())
    })
    .await;
}

/// What a result did shows in a toast, and it does not move the matches, so that the next tap lands
/// where it was aimed. The finish may: it happens once, and the winners are the competition's, so
/// they are shown above everything of a phase.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_moves_nothing() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol"]).await?;
        gui.show_by_round().await?;
        let top = gui.page.top_of("#match-list").await?;

        gui.click("Draw").await?;

        gui.expect_toast("Match 1: Draw. Round 1 is finished.")
            .await?;
        assert_eq!(gui.page.top_of("#match-list").await?, top);
        gui.click_labelled("Next round").await?;
        gui.click("Draw").await?;
        assert_eq!(gui.page.top_of("#match-list").await?, top);
        gui.click_labelled("Next round").await?;
        gui.click("Draw").await?;
        gui.expect_winners(Some("Tied for first: Alice, Bob, Carol"))
            .await?;
        assert!(gui.page.top_of(".winners-banner").await? < gui.page.top_of("#matches").await?);
        Ok(())
    })
    .await;
}

/// A double click does once what one click does, without a refusal saying it is done already.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_double_click_is_no_refused_repeat() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;

        gui.double_click("Start").await?;
        gui.show_floor().await?;

        gui.expect_results(&[]).await?;
        gui.expect_no_error().await?;
        gui.double_click("Draw").await?;
        gui.expect_results(&["Draw"]).await?;
        gui.expect_no_error().await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undo_takes_back_a_result_and_redo_brings_it_back() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.click_labelled("Alice wins").await?;

        gui.click("Undo").await?;
        gui.expect_results(&[]).await?;
        gui.click("Redo").await?;
        gui.expect_results(&["Alice won"]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_are_shown_one_round_at_a_time() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;
        gui.expect_matches(&["1", "2"]).await?;
        gui.page.check_accessibility().await?;

        gui.choose_round("Round 2 (2 open)").await?;

        gui.expect_matches(&["3", "4"]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_is_typed_in_by_the_number_of_its_match() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.enter_result("2 1").await?;
        gui.expect_result_entry_error("There is no match 2.")
            .await?;
        gui.enter_result("1 x").await?;

        gui.expect_no_error().await?;
        gui.expect_results(&["Draw"]).await?;
        gui.expect_announcement(
            "Match 1: Draw. Every match has a result. Tied for first: Alice, Bob.",
        )
        .await
    })
    .await;
}

/// Part of the winner's name reports the win of the one side it fits, part of a name and X a draw;
/// while typed, the list shows the matches it fits, and the entry says what Enter does, or why it
/// reports nothing.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_is_typed_in_by_part_of_a_name() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Anna"]).await?;

        gui.type_result("a").await?;
        gui.expect_result_preview(Some(
            "“a” fits both sides of match 1; enter more of the name.",
        ))
        .await?;
        gui.page
            .expect_texts(
                By::Css("[aria-labelledby=matches] > h3"),
                &["Matches fitting “a”"],
            )
            .await?;
        gui.expect_matches(&["1"]).await?;
        gui.type_result("a x").await?;
        gui.expect_result_preview(Some("Reports match 1: Draw."))
            .await?;
        gui.type_result("ali").await?;
        gui.expect_result_preview(Some("Reports match 1: Alice won."))
            .await?;
        gui.page
            .expect_texts(By::Css("#match-list .to-report .number"), &["1"])
            .await?;
        gui.page.check_accessibility().await?;
        gui.enter_result("ali").await?;

        gui.expect_results(&["Alice won"]).await?;
        gui.expect_result_preview(None).await?;
        gui.page
            .expect_texts(By::Css("[aria-labelledby=matches] > h3"), &["Round 1 of 1"])
            .await
    })
    .await;
}

/// The number of a match alone shows it and asks for its result; a name nobody plays is said so.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn what_is_typed_in_shows_the_match_it_fits() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.type_result("1").await?;
        gui.expect_matches(&["1"]).await?;
        gui.expect_result_preview(Some("Enter the result of match 1 as well: 1, X or 2."))
            .await?;
        gui.type_result("carol").await?;
        gui.expect_matches(&[]).await?;
        gui.page
            .expect_texts(By::Css(".empty"), &["No match fits “carol”."])
            .await?;
        gui.enter_result("carol").await?;
        gui.expect_result_entry_error("No open match has an entrant whose name contains “carol”.")
            .await
    })
    .await;
}

/// A column of the standings says what its metric is, by its whole name where its header
/// abbreviates it, and how its calculator is set, in German as well.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_column_of_the_standings_says_what_it_shows() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.show_view("Standings").await?;

        gui.click_labelled("About SB").await?;

        gui.expect_toggletip(Some(
            "Sonneborn-Berger: the points of the opponents that were beaten or played to a draw \
             (weight of a beaten opponent: 1, weight of an opponent played to a draw: 0.5).",
        ))
        .await?;
        gui.page.check_accessibility().await?;
        gui.click_labelled("About Points").await?;
        gui.expect_toggletip(Some(
            "Scored for every win, every draw and every bye (points for a win: 1, points for a \
             draw: 0.5, points for a bye: 0).",
        ))
        .await?;
        gui.choose_language("Deutsch").await?;
        gui.click_labelled("Über Punkte").await?;
        gui.expect_toggletip(Some(
            "Für jeden Sieg, jedes Unentschieden und jedes Freilos (Punkte für einen Sieg: 1, \
             Punkte für ein Unentschieden: 0,5, Punkte für ein Freilos: 0).",
        ))
        .await
    })
    .await;
}

/// Where there is room, the entry of results typed in is always shown, and `/` focuses it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_entry_of_results_is_shown_where_there_is_room_and_focused_by_slash() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.expect_result_entry_open(true).await?;

        gui.press_slash().await?;

        gui.expect_focus_on_result_entry().await?;
        gui.type_text("ali").await?;
        gui.expect_result_preview(Some("Reports match 1: Alice won."))
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// On a phone the entry of results typed in is folded until unfolded, and stays as the operator
/// left it; `/` unfolds it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_entry_of_results_stays_as_it_was_left_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(390, 844).await?;
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.expect_result_entry_open(false).await?;

        gui.toggle_result_entry().await?;

        gui.expect_result_entry_open(true).await?;
        gui.page.check_accessibility().await?;
        gui.page.reload().await?;
        gui.expect_result_entry_open(true).await?;
        gui.toggle_result_entry().await?;
        gui.page.reload().await?;
        gui.expect_result_entry_open(false).await?;
        gui.press_slash().await?;
        gui.expect_result_entry_open(true).await?;
        gui.expect_focus_on_result_entry().await
    })
    .await;
}

/// Unfolding the entry of results on a phone moves the focus into it, so that what is typed next
/// goes there.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn opening_the_entry_of_results_focuses_it() {
    run_in_new_competition(async |gui| {
        gui.page.resize(390, 844).await?;
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.toggle_result_entry().await?;

        gui.expect_focus_on_result_entry().await?;
        gui.type_text("ali").await?;

        gui.expect_result_preview(Some("Reports match 1: Alice won."))
            .await
    })
    .await;
}

/// The hint of the entry of results reads as a sentence.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_hint_of_the_entry_of_results_is_a_sentence() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.page
            .expect_texts(
                By::Id("result-entry-hint"),
                &[
                    "Type the number of the match, then 1 if the side on the left won, X for a \
                   draw, or 2 if the side on the right won, e.g. “3 1”. Or type part of the \
                   winner’s name, with the number of the match if it fits several and X for a \
                   draw, e.g. “ali”, “ali 5” or “ali X”. Where every round is scheduled at once, \
                   as in a round robin, a name fits several matches; those ready are listed \
                   first.",
                ],
            )
            .await
    })
    .await;
}

/// Once a result typed in is reported, the hint of the entry folds behind a toggletip, also after a
/// reload. Once every match has a result, the entry is gone, the focus on the heading of the round,
/// until a match is reopened.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_entry_of_results_folds_its_hint_and_goes_once_finished() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol"]).await?;
        gui.expect_result_entry_hint_folded(false).await?;

        gui.enter_result("1 1").await?;

        gui.expect_result_entry_hint_folded(true).await?;
        gui.click_labelled("About typing in results").await?;
        gui.expect_toggletip(Some(
            "Type the number of the match, then 1 if the side on the left won, X for a draw, or 2 \
             if the side on the right won, e.g. “3 1”. Or type part of the winner’s name, with \
             the number of the match if it fits several and X for a draw, e.g. “ali”, “ali 5” or \
             “ali X”. Where every round is scheduled at once, as in a round robin, a name fits \
             several matches; those ready are listed first.",
        ))
        .await?;
        gui.page.check_accessibility().await?;
        gui.page.reload().await?;
        gui.expect_result_entry_hint_folded(true).await?;
        gui.enter_result("2 1").await?;
        gui.enter_result("3 1").await?;
        gui.expect_no_result_entry().await?;
        gui.expect_focus("Round 3 of 3").await?;
        gui.click_labelled("Reopen match 3").await?;
        gui.expect_result_entry_open(true).await
    })
    .await;
}

/// After a result is reported by its button, the focus moves on to the next match without one,
/// and to the heading of the round once there is none, the round staying shown.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn results_are_reported_by_keyboard_one_match_after_the_other() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;

        gui.click("Draw").await?;
        gui.expect_focus_in_match("2").await?;
        gui.press(Key::Enter).await?;

        gui.expect_focus("Round 1 of 3").await?;
        gui.expect_finished(&["1", "2"]).await?;
        gui.click_labelled("Next round").await?;
        gui.expect_matches(&["3", "4"]).await?;
        gui.press(Key::Tab).await?;
        gui.press(Key::Enter).await?;
        gui.expect_finished(&["3"]).await?;
        gui.expect_focus_in_match("4").await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_reopened_match_has_the_focus_and_is_announced() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.click("Draw").await?;

        gui.click_labelled("Reopen match 1").await?;

        gui.expect_announcement("Match 1 is open again.").await?;
        gui.expect_focus_in_match("1").await
    })
    .await;
}

/// A round robin's cross table shows the result of every two entrants' match, nothing while it
/// is open, in the order of the standings: Bob, who was entered last, first once he won. A result
/// shows its points, each row ends with its points, and a win and a loss are tinted apart.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_cross_table_shows_the_results_by_rank() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.show_view("Cross table").await?;
        gui.expect_view("Cross table").await?;
        gui.expect_cross_table_row(1, &["same", "to be played", "0"])
            .await?;
        gui.page.check_accessibility().await?;
        gui.show_view("Rounds").await?;

        gui.click_labelled("Bob wins").await?;
        gui.show_view("Cross table").await?;

        gui.expect_cross_table_row(1, &["same", "1\nwon, 1 point", "1"])
            .await?;
        gui.expect_cross_table_row(2, &["0\nlost, 0 points", "same", "0"])
            .await?;
        gui.page
            .expect_texts(By::Css("#cross-table-grid tbody th"), &["1 Bob", "2 Alice"])
            .await?;
        let win = gui
            .page
            .style_of(".outcome.win", "background-color")
            .await?;
        let loss = gui
            .page
            .style_of(".outcome.loss", "background-color")
            .await?;
        assert_ne!(win, loss);
        gui.page.check_accessibility().await
    })
    .await;
}

/// The final and the match for third place wait for the semifinals in the bracket, and take
/// their entrants as those are decided; they show the numbers they are named by before that.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_bracket_shows_who_meets_whom() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.show_view("Bracket").await?;
        gui.expect_bracket_stages(&["Semifinals", "Final", "Third place"])
            .await?;
        gui.expect_bracket_waiting(&["Winner of 1", "Winner of 2", "Loser of 2", "Loser of 1"])
            .await?;
        gui.expect_bracket_numbers(&["1", "2", "3", "4"]).await?;
        gui.page.check_accessibility().await?;

        gui.show_view("Rounds").await?;
        gui.enter_result("1 1").await?;

        gui.show_view("Bracket").await?;
        gui.expect_bracket_waiting(&["Winner of 2", "Loser of 2"])
            .await
    })
    .await;
}

/// A result in a bracket says where its sides go: the winner of a semifinal to the final, its
/// loser to the match for third place (whoever that is, by the sides drawn).
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_in_a_bracket_says_where_its_sides_go() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.enter_result("ali").await?;

        gui.expect_announcement_saying(&["Alice moves on: Final.", "plays next: Third place."])
            .await
    })
    .await;
}

/// The matches deciding places say them, rather than that the loser is out: the match for third
/// place both of its places, the final the second.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_last_matches_of_a_bracket_say_the_places_they_decide() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.enter_result("1 1").await?;
        gui.enter_result("2 1").await?;

        gui.enter_result("4 1").await?;
        gui.expect_announcement_saying(&["Match 4: ", " is third. ", " is fourth."])
            .await?;

        gui.enter_result("3 1").await?;
        gui.expect_announcement_saying(&["Match 3: ", " is second. Every match has a result."])
            .await
    })
    .await;
}

/// Where the competition has several phases, a place is said to be one of its phase.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_place_decided_in_one_of_several_phases_names_the_phase() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.type_phase_name("Knockout").await?;
        gui.add_phase().await?;
        gui.open_new_phase("Rematch").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.enter_result("1 1").await?;
        gui.expect_announcement_saying(&["Match 1: ", " is second in Knockout."])
            .await
    })
    .await;
}

/// A click on a side's name in the bracket reports that it won, and the focus stays on its
/// pairing, rather than moving to a side of the next match, where one more Enter would report it.
/// What was reported is said until the view changes. The button at a finished match's number
/// reopens it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn results_are_reported_and_reopened_in_the_bracket() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Bracket").await?;
        gui.expect_bracket_hint("Choosing the name of the side that won reports the result.")
            .await?;

        gui.win_in_bracket("1").await?;

        gui.expect_bracket_waiting(&["Winner of 2", "Loser of 2"])
            .await?;
        gui.expect_focus_in_bracket("1").await?;
        gui.press(Key::Enter).await?;
        gui.expect_bracket_waiting(&["Winner of 2", "Loser of 2"])
            .await?;

        gui.win_in_bracket("2").await?;

        gui.expect_bracket_waiting(&[]).await?;
        gui.expect_focus_in_bracket("2").await?;
        gui.page.check_accessibility().await?;

        // reopened in the bracket too, in the place of its number
        gui.click_labelled("Reopen match 2").await?;

        gui.expect_bracket_waiting(&["Winner of 2", "Loser of 2"])
            .await?;
        gui.expect_focus_in_bracket("2").await?;
        gui.show_view("Rounds").await?;
        gui.expect_announcement("").await
    })
    .await;
}

/// A semifinal whose winner played the final is reopened only after the final, which the refusal
/// names.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn reopening_a_result_a_later_one_depends_on_names_that_one() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.toggle("Match for third place").await?;
        gui.add_phase().await?;
        gui.start().await?;
        for entry in ["1 1", "2 1", "3 1"] {
            gui.enter_result(entry).await?;
        }
        gui.choose_round("Semifinals").await?;

        gui.click_labelled("Reopen match 1").await?;

        gui.expect_error("The result of match 3 depends on this one; reopen that match first.")
            .await
    })
    .await;
}

/// A semifinal whose winner played the final cannot be edited to another winner, which the
/// refusal says in the dialog, naming the final.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn editing_a_result_later_ones_no_longer_fit_names_them() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.toggle("Match for third place").await?;
        gui.add_phase().await?;
        gui.start().await?;
        for entry in ["1 1", "2 1", "3 1"] {
            gui.enter_result(entry).await?;
        }
        gui.choose_round("Semifinals").await?;

        gui.click_labelled("Edit result of match 1").await?;
        gui.choose_result_of_side("Result: Match", "b").await?;
        gui.save_in_dialog().await?;

        gui.expect_dialog_error(
            "Changed this way, the result of match 3 no longer fits; reopen that match first.",
        )
        .await
    })
    .await;
}

/// A round of a knockout is named by its stage, in the list of rounds, above its matches and in the
/// standings, rather than by its number as well; the round of the final too, though the match for
/// third place is played in it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_rounds_of_a_knockout_are_named_by_their_stages() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        // with the match for third place, which shares its round with the final
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Rounds").await?;

        gui.page
            .expect_texts(By::Css("[aria-labelledby=matches] > h3"), &["Semifinals"])
            .await?;
        gui.expect_round_options(&["Semifinals (2 open)"]).await?;
        gui.enter_result("1 1").await?;
        gui.enter_result("2 1").await?;
        gui.expect_round_options(&["Semifinals", "Final (2 open)"])
            .await?;
        gui.enter_result("4 1").await?;
        gui.enter_result("3 1").await?;
        gui.expect_standings_cells("Lost in", &["-", "Final", "Semifinals", "Semifinals"])
            .await
    })
    .await;
}

/// The view chosen is in the URL, so that a reload keeps it and going back returns to the one
/// before; another competition's phase opens where its start leads, whatever was chosen in the
/// first.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_view_chosen_is_in_the_url() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_how_played(OWN_PHASES).await?;
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        // the start shows the draw
        gui.expect_view("Bracket").await?;
        let key = gui.page.fragment().await?;
        let key = key.split('/').next().unwrap();

        gui.show_view("Standings").await?;

        assert_eq!(gui.page.fragment().await?, format!("{key}/1/standings"));
        gui.page.reload().await?;
        gui.expect_view("Standings").await?;
        gui.show_view("Settings").await?;
        gui.expect_view("Settings").await?;
        gui.page.back().await?;
        gui.expect_view("Standings").await?;
        gui.follow("All competitions").await?;
        gui.new_competition("League").await?;
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_how_played(OWN_PHASES).await?;
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.expect_place("1 · Round robin").await?;
        gui.expect_view("Cross table").await
    })
    .await;
}

/// A URL naming no competition shows the list, saying so.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_url_naming_nothing_says_so() {
    run(async |gui| {
        gui.page.open_at("nonexistent").await?;

        gui.expect_error("There is no such competition.").await?;
        gui.page
            .expect_text(By::Id("new-competition"), "New competition")
            .await
    })
    .await;
}

/// A URL naming a competition and a place it does not have shows the competition, as without the
/// place.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_url_naming_a_place_a_competition_lacks_shows_the_competition() {
    run_in_new_competition(async |gui| {
        let key = gui.page.fragment().await?;

        gui.page.open_at(&format!("{key}/0")).await?;

        gui.expect_open(COMPETITION).await?;
        gui.expect_no_error().await
    })
    .await;
}

/// Once every match is played, the screen says who won, the first places stand out with their
/// medals, the phase folds away, and the list of competitions names the winner too; undoing the
/// last result takes it all back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_winner_is_shown_once_every_match_is_played() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.expect_winners(None).await?;
        gui.expect_podium(&[]).await?;

        gui.click_labelled("Alice wins").await?;

        gui.expect_winners(Some("Winner: Alice")).await?;
        gui.expect_podium(&["Alice", "Bob"]).await?;
        gui.expect_medals(&["Gold medal,", "Silver medal,"]).await?;
        gui.page.check_accessibility().await?;
        gui.click("Undo").await?;
        gui.expect_winners(None).await?;
        gui.expect_medals(&[]).await?;
        gui.click("Redo").await?;
        gui.follow("All competitions").await?;
        gui.expect_progress(&["Finished · winner: Alice"]).await
    })
    .await;
}

/// Teams tied for first are all named, in German as well, and both win gold, so no one silver.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn teams_tied_for_first_are_named_together() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.click("Draw").await?;

        gui.expect_winners(Some("Tied for first: Alice, Bob"))
            .await?;
        gui.expect_medals(&["Gold medal,", "Gold medal,"]).await?;
        gui.choose_language("Deutsch").await?;
        gui.expect_winners(Some("Geteilter erster Platz: Alice, Bob"))
            .await
    })
    .await;
}

/// Undoing the start leaves play, back to the setup, so the operator is asked first.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undoing_the_start_is_asked_about_first() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.click("Undo").await?;
        gui.page.check_accessibility().await?;
        gui.click("Cancel").await?;

        gui.expect_no_dialog().await?;
        gui.expect_matches(&["1"]).await?;
        gui.click("Undo").await?;
        gui.click_in_dialog("Undo the start").await?;
        gui.expect_no_dialog().await?;
        gui.expect_announcement("Undone: the start.").await?;
        gui.expect_steps_done(&["Entrants", "How it is played"])
            .await?;
        gui.expect_entrants(&["Alice", "Bob"]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn undo_and_redo_announce_what_they_did() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.click("Draw").await?;

        gui.click("Undo").await?;
        gui.expect_announcement("Undone: the result of match 1 (Draw).")
            .await?;
        gui.click("Redo").await?;
        gui.expect_announcement("Redone: the result of match 1 (Draw).")
            .await
    })
    .await;
}

/// A match decided by its winner alone takes any other result in a dialog, such as a forfeit,
/// which the list and the cross table show as one, as chess writes it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_forfeit_is_entered_as_another_result() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.click_labelled("Other result of match 1").await?;
        gui.choose_forfeit("Alice did not turn up").await?;
        gui.page.check_accessibility().await?;
        gui.report_in_dialog().await?;

        gui.expect_results(&["Bob won by forfeit"]).await?;
        gui.show_view("Cross table").await?;
        gui.expect_cross_table_row(1, &["same", "+\nwon by forfeit", "1"])
            .await?;
        gui.expect_cross_table_row(2, &["\u{2212}\nlost by forfeit", "same", "0"])
            .await
    })
    .await;
}

/// Where neither side turned up, both lose the match, without playing it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_neither_side_turned_up_for_is_lost_by_both() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.click_labelled("Other result of match 1").await?;
        gui.choose_forfeit("Neither turned up").await?;
        gui.report_in_dialog().await?;

        gui.expect_results(&["Both forfeited"]).await?;
        gui.show_view("Cross table").await?;
        gui.expect_cross_table_row_said(1, &["same", "lost by forfeit", "0"])
            .await?;
        gui.expect_cross_table_row_said(2, &["lost by forfeit", "same", "0"])
            .await
    })
    .await;
}

/// A result reported as won is edited into a forfeit, which then decides the match alone.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_result_is_edited_into_a_forfeit() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.click_labelled("Alice wins").await?;

        gui.click_labelled("Edit result of match 1").await?;
        gui.choose_forfeit("Bob did not turn up").await?;
        gui.save_in_dialog().await?;

        gui.expect_results(&["Alice won by forfeit"]).await
    })
    .await;
}

/// An entrant marked absent loses their open matches of those rounds by forfeit, which goes with
/// the absence, also once its last round changed: taking it back opens them again.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_absent_entrant_loses_by_forfeit_until_the_absence_is_taken_back() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.show_view("Players").await?;
        gui.mark_absent("Alice", "1", None, "absent").await?;
        gui.expect_announcement("Marked absent: Alice: from round 1 on, absent.")
            .await?;
        gui.expect_absences(&["Alice: from round 1 on, absent"])
            .await?;
        gui.page
            .expect_texts(
                By::Css("#absence-list :is(label, .hint)"),
                &["Last round", "empty: to the end"],
            )
            .await?;
        gui.page.check_accessibility().await?;
        gui.change_absence("Alice", "1").await?;
        gui.expect_announcement("Changed absence: Alice: round 1, absent.")
            .await?;
        gui.expect_absences(&["Alice: round 1, absent"]).await?;
        gui.show_view("Rounds").await?;
        gui.expect_results(&["Bob won by forfeit"]).await?;
        gui.expect_decided_by_absence(&["Absent"]).await?;

        gui.show_view("Players").await?;
        gui.take_back_absence("Alice").await?;
        gui.expect_announcement("The absence of Alice is taken back.")
            .await?;
        gui.expect_absences(&[]).await?;
        gui.show_view("Rounds").await?;
        gui.expect_results(&[]).await?;
        gui.expect_decided_by_absence(&[]).await
    })
    .await;
}

/// The final of a knockout won by the absence of the opponent is edited to neither turned up, as
/// one action, and marking the winner absent as well does the same.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_final_won_by_an_absence_is_lost_by_both() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Players").await?;
        gui.mark_absent("Alice", "1", None, "absent").await?;

        gui.show_view("Rounds").await?;
        gui.expect_results(&["Bob won by forfeit"]).await?;
        gui.expect_decided_by_absence(&["Absent"]).await?;
        gui.page.check_accessibility().await?;
        gui.click_labelled("Edit result of match 1").await?;
        gui.choose_forfeit("Neither turned up").await?;
        gui.save_in_dialog().await?;
        gui.expect_no_dialog().await?;
        gui.expect_results(&["Both forfeited"]).await?;
        gui.expect_decided_by_absence(&[]).await?;

        gui.click("Undo").await?;
        gui.expect_decided_by_absence(&["Absent"]).await?;
        gui.show_view("Players").await?;
        gui.mark_absent("Bob", "1", None, "absent").await?;
        gui.show_view("Rounds").await?;
        gui.expect_results(&["Both forfeited"]).await?;
        gui.expect_decided_by_absence(&[]).await
    })
    .await;
}

/// A match of a knockout decided by an absence says so in the bracket on the line of each side
/// absent, and is not offered to be reopened, until the absence is taken back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_decided_by_an_absence_is_not_reopened_in_the_bracket() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Players").await?;
        gui.mark_absent("Alice", "1", Some("1"), "absent").await?;

        gui.show_view("Bracket").await?;

        gui.expect_absent_in_bracket(&[("Alice", "Absent")]).await?;
        gui.page
            .expect_texts(By::Css(".bracket .reopen-icon"), &[])
            .await?;
        gui.page.check_accessibility().await?;

        gui.show_view("Players").await?;
        gui.take_back_absence("Alice").await?;
        gui.show_view("Bracket").await?;
        gui.expect_absent_in_bracket(&[]).await?;
        gui.win_in_bracket("1").await?;
        gui.page
            .query(By::Css(".bracket .reopen-icon"))
            .first()
            .await?;
        Ok(())
    })
    .await;
}

/// A Swiss system pairs each round once asked, round 1 too, without who is absent from it, and
/// undo unpairs it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_swiss_round_is_paired_when_asked() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave", "Eve"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Dutch system").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.show_view("Rounds").await?;
        gui.expect_matches(&[]).await?;
        gui.expect_displayed(&[], &["select#round"]).await?;

        gui.mark_absent("Eve", "1", Some("1"), "absent").await?;
        gui.page
            .expect_texts(
                By::Css(".pair-round p"),
                &["Paired without the absent: Eve."],
            )
            .await?;
        gui.page.check_accessibility().await?;
        gui.click("Pair round 1").await?;
        gui.expect_announcement("Round 1 is paired: 2 matches to play.")
            .await?;
        gui.expect_matches(&["1", "2"]).await?;
        gui.expect_displayed(&["select#round"], &[]).await?;

        gui.win_playable_in_order(&["Alice", "Bob", "Carol", "Dave"])
            .await?;
        gui.click("Pair round 2").await?;
        gui.expect_matches(&["3", "4"]).await?;
        gui.click("Undo").await?;
        gui.expect_announcement("Undone: pairing round 2.").await?;
        gui.page
            .expect_texts(By::Css(".pair-round button"), &["Pair round 2"])
            .await
    })
    .await;
}

/// Where the sides of a match have roles, a light square stands before side A and a dark one before
/// side B, each on the line of the name, in the rounds and among the matches to play; elsewhere no
/// match is marked.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_sides_of_a_match_are_marked_where_they_have_roles() {
    run_in_new_competition(async |gui| {
        for name in ["Alice Archer", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Dutch system").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.show_view("Rounds").await?;
        gui.click("Pair round 1").await?;
        gui.expect_matches(&["1"]).await?;
        gui.expect_role_marks(1).await?;
        gui.page.check_accessibility().await?;

        gui.show_floor().await?;
        gui.expect_role_marks(1).await?;
        gui.page.resize(320, 740).await?;
        gui.expect_role_marks(1).await
    })
    .await;
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;
        gui.expect_matches(&["1"]).await?;
        gui.expect_role_marks(0).await
    })
    .await;
}

/// From round 2 on, each side of a match of a Swiss says its points before the round after its
/// name, in the rounds and among the matches to play, the same once the round is played.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_of_a_swiss_say_the_points_before_the_round() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Dutch system").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.show_view("Rounds").await?;
        gui.click("Pair round 1").await?;
        gui.expect_matches(&["1", "2"]).await?;
        gui.expect_points_before(&[]).await?;
        gui.win_playable_in_order(&["Alice", "Bob", "Carol", "Dave"])
            .await?;
        gui.show_view("Rounds").await?;
        gui.click("Pair round 2").await?;
        gui.expect_matches(&["3", "4"]).await?;

        // the winners meet, and the losers
        let points = ["(0)", "(0)", "(1)", "(1)"];
        gui.expect_points_before(&points).await?;
        gui.page.check_accessibility().await?;
        gui.show_floor().await?;
        gui.expect_points_before(&points).await?;
        gui.win_playable_in_order(&["Alice", "Bob", "Carol", "Dave"])
            .await?;
        gui.show_view("Rounds").await?;
        gui.choose_round("Round 2").await?;
        gui.expect_points_before(&points).await
    })
    .await;
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol"]).await?;
        gui.choose_round("Round 2 (1 open)").await?;
        gui.expect_points_before(&[]).await
    })
    .await;
}

/// A result of the round before a round paired is reopened only once that round is unpaired,
/// which its menu does while none of its matches has a result.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_round_is_unpaired_to_reopen_a_match_before_it() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Dutch system").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.show_view("Rounds").await?;
        gui.click("Pair round 1").await?;
        gui.expect_matches(&["1", "2"]).await?;
        gui.expect_round_menu(None, &["Unpair round 1", "Change matches"])
            .await?;
        gui.win_playable_in_order(&["Alice", "Bob", "Carol", "Dave"])
            .await?;
        gui.click("Pair round 2").await?;
        gui.expect_matches(&["3", "4"]).await?;

        gui.choose_round("Round 1").await?;
        gui.click_labelled("Reopen match 1").await?;
        gui.expect_error("Round 2 is paired after this; unpair it first.")
            .await?;
        gui.choose_round("Round 2 (2 open)").await?;
        gui.choose_in_round_menu(None, "Unpair round 2").await?;
        gui.expect_announcement("Round 2 is unpaired, to pair again.")
            .await?;
        gui.page.check_accessibility().await?;
        gui.click_labelled("Reopen match 1").await?;
        gui.expect_announcement("Match 1 is open again.").await
    })
    .await;
}

/// Once no pairing is left, the rounds and the settings keep saying so, and the round is unpaired
/// from the last one, after which fewer rounds are set.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_swiss_without_a_pairing_left_says_so_until_the_round_is_unpaired() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;
        gui.choose_format("Dutch system").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click_in_dialog("Start anyway").await?;
        gui.click("Pair round 1").await?;
        gui.win_playable_in_order(&["Alice", "Bob"]).await?;
        gui.click("Pair round 2").await?;

        let none = "No pairing fits round 2, so no more rounds are played.";
        let in_rounds = By::Css(".phase-views .warnings");
        let in_settings = || By::Css("section[aria-labelledby=phase] .warnings");
        gui.expect_announcement(none).await?;
        gui.go_to_phase("1 · Dutch system").await?;
        gui.show_view("Rounds").await?;
        gui.page.expect_texts(in_rounds, &[none]).await?;
        gui.page.check_accessibility().await?;
        gui.show_view("Settings").await?;
        gui.page.expect_texts(in_settings(), &[none]).await?;

        gui.show_view("Rounds").await?;
        gui.choose_in_round_menu(None, "Unpair round 2").await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.enter("format.rounds", "1").await?;
        gui.click("Save changes").await?;
        gui.page.expect_texts(in_settings(), &[]).await
    })
    .await;
}

/// A result that would have paired the next round otherwise is asked about: the round is kept as it
/// is, or, the result edited once more, paired again.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_edited_result_keeps_the_round_paired_after_it_or_pairs_it_again() {
    run_in_new_competition(async |gui| {
        // rated, so that it is known who meets
        let ratings = [
            ("Alice", "2000"),
            ("Bob", "1900"),
            ("Carol", "1800"),
            ("Dave", "1700"),
        ];
        for (name, _) in ratings {
            gui.add_entrant(name).await?;
        }
        gui.show_ratings().await?;
        for (name, rating) in ratings {
            gui.rate_entrant(name, rating).await?;
        }
        gui.choose_format("Dutch system").await?;
        gui.enter("format.rounds", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click("Pair round 1").await?;
        gui.win_playable_in_order(&["Alice", "Bob"]).await?;
        gui.click("Pair round 2").await?;
        let second = [("Alice", "Bob"), ("Carol", "Dave")];
        gui.expect_pairings(&second).await?;
        let edit = async || {
            gui.go_to_phase("1 · Dutch system").await?;
            gui.click_in_match_between("Alice", "Carol", "Edit result of match")
                .await?;
            gui.choose_result("Result: Match", "Carol wins").await?;
            gui.save_in_dialog().await?;
            gui.expect_dialog_error("Changed this way, round 2 would be paired differently.")
                .await
        };

        edit().await?;
        gui.page.check_accessibility().await?;
        gui.keep_matches_in_dialog().await?;
        gui.expect_no_dialog().await?;
        gui.show_floor().await?;
        gui.expect_pairings(&second).await?;

        gui.click("Undo").await?;
        edit().await?;
        gui.pair_again_in_dialog().await?;
        gui.expect_no_dialog().await?;
        gui.show_floor().await?;
        gui.expect_pairings(&[("Bob", "Carol"), ("Alice", "Dave")])
            .await
    })
    .await;
}

/// The matches of a round are changed by swapping two teams in the round's menu, and undo
/// changes them back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_matches_of_a_round_are_changed_by_swapping_teams() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;

        gui.choose_in_round_menu(None, "Change matches").await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Cancel").await?;
        gui.expect_no_dialog().await?;
        gui.expect_focus_on("#round-menu-button").await?;

        gui.change_matches(None, &[("Alice", "Bob")]).await?;
        gui.expect_announcement("The matches of round 1 are changed.")
            .await?;
        gui.page.check_accessibility().await?;

        gui.click("Undo").await?;
        gui.expect_announcement("Undone: changing the matches of round 1.")
            .await
    })
    .await;
}

/// Swapping two teams of a round warns of those that also meet in another round, until they are
/// swapped back; the matches can be changed all the same.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn changing_matches_warns_of_teams_that_meet_in_another_round() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;
        gui.choose_in_round_menu(None, "Change matches").await?;
        let matches = gui.matches_in_dialog().await?;
        let [[a, b], [c, d]] = [&matches[0], &matches[1]];

        gui.swap_in_dialog(a, c).await?;
        // both pairs meet in the same later round, drawn by lot
        gui.expect_rematches(&[[c, b], [a, d]], &[2, 3]).await?;
        gui.page.check_accessibility().await?;

        gui.swap_in_dialog(a, c).await?;
        gui.expect_rematches(&[], &[1]).await?;

        gui.swap_in_dialog(a, c).await?;
        gui.click_in_dialog("Change matches").await?;
        gui.expect_announcement("The matches of round 1 are changed.")
            .await
    })
    .await;
}

/// An entrant who leaves is withdrawn under the entrants: they lose their matches left by
/// forfeit, and the matches and standings say so, until the withdrawal is taken back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_withdrawn_entrant_loses_by_forfeit_until_the_withdrawal_is_taken_back() {
    run_in_new_competition(async |gui| {
        start_round_robin(&gui, &["Alice", "Bob"]).await?;

        gui.go_to("Entrants").await?;
        gui.click_labelled("Withdraw Alice").await?;
        gui.expect_announcement("Alice is withdrawn.").await?;
        gui.page.check_accessibility().await?;
        gui.go_to("1 · Round robin").await?;
        gui.expect_results(&["Bob won by forfeit"]).await?;
        gui.expect_decided_by_absence(&["Withdrawn"]).await?;
        gui.expect_withdrawn_in_standings(1).await?;

        gui.go_to("Entrants").await?;
        gui.click_labelled("Take back the withdrawal of Alice")
            .await?;
        gui.go_to("1 · Round robin").await?;
        gui.expect_results(&[]).await?;
        gui.expect_withdrawn_in_standings(0).await
    })
    .await;
}

/// Someone arriving after the start joins a Monster DYP drawn by points under the entrants, the
/// phase's players saying so, and undo takes them back.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_late_entrant_joins_a_phase_drawn_round_by_round() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Monster DYP").await?;
        gui.toggle("Opponents by points").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.click("Pair round 1").await?;

        gui.add_late_entrant("Eve", "1500", Some("half-point bye"))
            .await?;
        gui.expect_announcement("Eve joins late.").await?;
        gui.page.check_accessibility().await?;
        gui.click_in_dialog("Close").await?;
        gui.expect_no_dialog().await?;
        gui.show_floor().await?;
        gui.expect_joined_late(&["Eve · missed round 1 as half-point bye"])
            .await?;
        gui.expect_standings_entrants(None, &["Alice", "Bob", "Carol", "Dave", "Eve"])
            .await?;

        gui.click("Undo").await?;
        gui.expect_announcement("Undone: adding Eve late.").await?;
        gui.expect_standings_entrants(None, &["Alice", "Bob", "Carol", "Dave"])
            .await
    })
    .await;
}

/// Someone arriving after the start joins a round robin, fitted into its rounds.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_late_entrant_joins_a_round_robin() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;

        gui.add_late_entrant("Eve", "", None).await?;
        gui.expect_announcement("Eve joins late.").await?;
        gui.click_in_dialog("Close").await?;
        gui.show_floor().await?;
        gui.expect_standings_entrants(None, &["Alice", "Bob", "Carol", "Dave", "Eve"])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}
