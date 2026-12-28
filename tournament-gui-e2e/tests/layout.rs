use tournament_gui_e2e::{
    Gui, Rect, run, run_in_new_competition, run_in_new_phase,
    thirtyfour::{By, error::WebDriverResult},
};

const LONG_NAME: &str = "Maximilian-Alexander Müller-Lüdenscheidt";

/// Enters `names`, starts a knockout of them in `format`, and shows its bracket.
async fn show_bracket(gui: &Gui, format: &str, names: &[&str]) -> WebDriverResult<()> {
    for name in names {
        gui.add_entrant(name).await?;
    }
    gui.choose_format(format).await?;
    gui.add_phase().await?;
    gui.start().await?;
    gui.show_view("Bracket").await?;
    // shown only after the click, which the measurements that follow must wait for
    gui.expect_view("Bracket").await
}

/// Long names wrap within their pairing, which keeps its column's width, so the lines meet.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_lines_of_the_bracket_meet_whatever_the_names() {
    run_in_new_competition(async |gui| {
        let names = [
            LONG_NAME, "Bo", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ];
        show_bracket(&gui, "Single elimination", &names).await?;
        gui.win_in_bracket("1").await?;

        gui.expect_bracket_lines_meet().await?;
        gui.page.resize(390, 844).await?;
        gui.expect_bracket_lines_meet().await?;
        gui.page.expect_room_for_words(".pairing .side").await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The sides of a final neither turned up for are each noted on their line of the bracket, one as
/// withdrawn, one as absent, also on the narrowest phone in German, where a long name wraps beside
/// the note.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_absent_are_noted_on_their_lines_of_the_bracket_on_a_phone_in_german() {
    run_in_new_competition(async |gui| {
        // rated, so that the first two meet in the final, which both miss from before it is
        // scheduled: a match forfeited already takes no second absence
        gui.paste_entrant_names(&format!("{LONG_NAME};4\nBo;3\nCarol;2\nDave;1\n"))
            .await?;
        show_bracket(&gui, "Single elimination", &[]).await?;
        gui.show_view("Players").await?;
        gui.mark_absent("Bo", "2", Some("2"), "absent").await?;
        gui.enter_result(LONG_NAME).await?;
        gui.go_to("Entrants").await?;
        gui.click_labelled(&format!("Withdraw {LONG_NAME}")).await?;
        gui.go_to("1 · Single elimination").await?;
        gui.enter_result("Bo").await?;
        gui.show_view("Bracket").await?;
        gui.expect_absent_in_bracket(&[(LONG_NAME, "Withdrawn"), ("Bo", "Absent")])
            .await?;

        gui.page.resize(320, 740).await?;
        gui.choose_language("Deutsch").await?;

        gui.expect_absent_in_bracket(&[(LONG_NAME, "Zurückgezogen"), ("Bo", "Abwesend")])
            .await?;
        gui.page.expect_room_for_words(".pairing .side").await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// A knockout's view switch has four buttons on a phone, which fit with the German words.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_views_of_a_knockout_fit_a_phone_in_german() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        gui.choose_language("Deutsch").await?;
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("K.-o.-System").await?;
        gui.click("Speichern").await?;
        gui.click("Starten").await?;

        gui.show_view("Einstellungen").await?;
        gui.expect_view("Einstellungen").await?;

        gui.page.expect_room_for_words(".view-switch a").await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The choice of a round fits the narrowest phone, though a double elimination's rounds have long
/// names in German.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_choice_of_a_round_fits_a_phone_in_german() {
    run_in_new_competition(async |gui| {
        gui.page.resize(320, 740).await?;
        gui.choose_language("Deutsch").await?;
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Doppel-K.-o.-System").await?;
        gui.click("Speichern").await?;
        gui.start().await?;

        gui.show_view("Runden").await?;
        gui.expect_view("Runden").await?;

        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The view switch stays below the bar on a phone, hiding what scrolls under it, and what gets
/// the focus is scrolled clear of both.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_view_switch_hides_what_scrolls_under_it() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        for number in 1..=8 {
            gui.add_entrant(&format!("Player {number}")).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Rounds").await?;

        gui.page.scroll_by(300).await?;

        gui.expect_nothing_shows_around_the_view_switch().await?;
        // the focus moves on to the next match, up to the first if the match was the last
        gui.page.scroll_by(10_000).await?;
        gui.click_labelled("Player 8 wins").await?;
        gui.page.expect_in_view(":focus").await
    })
    .await;
}

/// At 320 px, the narrowest phone, a knockout's views fit, each on one line, in both languages.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_views_of_a_knockout_fit_the_narrowest_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(320, 740).await?;
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.add_phase().await?;
        gui.start().await?;

        for language in ["English", "Deutsch"] {
            gui.choose_language(language).await?;
            gui.page
                .expect_single_lines(".view-switch button:not(.wide-only)")
                .await?;
            gui.page.expect_no_sideways_scroll().await?;
        }
        Ok(())
    })
    .await;
}

/// Finished matches share their columns, so their pairings line up whatever their scores; the
/// scores of the games give way to the games won where the list has no room for them, beside the
/// standings.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn finished_matches_line_up_whatever_their_scores() {
    run_in_new_competition(async |gui| {
        for name in [LONG_NAME, "Bo", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.choose_plugin("match_format", "Best of games").await?;
        gui.enter("match_format.games", "5").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.enter_result("1 21-4 21-3 21-3").await?;
        gui.enter_result("2 21-5 6-21 5-21 21-5 23-21").await?;
        gui.choose_round("Round 1").await?;

        for (width, games_shown) in [(1280, true), (640, false)] {
            gui.page.resize(width, 900).await?;
            let between = gui.page.rects_of("#match-list .versus").await?;
            assert_eq!(between.len(), 2);
            assert_eq!(
                between[0].left, between[1].left,
                "the pairings line up at {width}px"
            );
            let games = gui.page.rects_of("#match-list .game-scores").await?;
            assert!(
                games
                    .iter()
                    .all(|games| (games.right - games.left > 1.0) == games_shown),
                "the scores of the games show at {width}px: {games_shown}"
            );
        }
        Ok(())
    })
    .await;
}

/// The page keeps its width whether it scrolls or not, so the bar does not shift between views.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_page_keeps_its_width_between_views() {
    run_in_new_competition(async |gui| {
        for number in 1..=24 {
            gui.add_entrant(&format!("Player {number}")).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Rounds").await?;
        let (scrolling, matches) = gui.page.scrolling_and_width().await?;
        assert!(scrolling, "the matches of 24 scroll");

        gui.show_view("Settings").await?;
        gui.expect_view("Settings").await?;

        let (scrolling, phase) = gui.page.scrolling_and_width().await?;
        assert!(!scrolling, "the phase does not scroll");
        assert_eq!(matches, phase, "the page must keep its width");
        Ok(())
    })
    .await;
}

/// A cross table of 8 is wider than a phone, so it scrolls inside its card, not the page.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_cross_table_scrolls_inside_its_card_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        for name in [
            LONG_NAME, "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.show_view("Cross table").await?;
        gui.expect_view("Cross table").await?;

        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The matches of eight groups are filtered by buttons that wrap on a phone, rather than widening
/// the page.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_filter_of_eight_groups_fits_a_phone() {
    run_in_new_competition(async |gui| {
        gui.paste_entrant_names(
            "Alice\nBob\nCarol\nDave\nErin\nFrank\nGrace\nHeidi\nIvan\nJudy\nKim\nLeo\nMia\nNed\n\
             Olga\nPaul",
        )
        .await?;
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "8").await?;
        gui.add_phase().await?;
        gui.start().await?;

        gui.page.resize(360, 740).await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// A double elimination of 6 has byes, and a loser bracket whose rounds alternate between
/// dropping losers in and halving.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_lines_of_a_double_elimination_meet() {
    run_in_new_competition(async |gui| {
        let names = ["Alice", "Bob", "Carol", "Dave", "Erin", LONG_NAME];
        show_bracket(&gui, "Double elimination", &names).await?;

        gui.expect_bracket_lines_meet().await
    })
    .await;
}

/// A knockout of 16 has four rounds, which fit next to each other on a tablet held sideways.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_bracket_of_sixteen_fits_on_a_tablet() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=16).map(|number| format!("Player {number}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        gui.page.resize(820, 1180).await?;
        show_bracket(&gui, "Single elimination", &names).await?;

        gui.expect_bracket_lines_meet().await?;
        gui.expect_bracket_fits().await?;
        // every match is numbered from the start, so every side not decided names one
        let waiting: Vec<String> = (1..=14)
            .map(|number| format!("Winner of {number}"))
            .chain(["Loser of 14".to_owned(), "Loser of 13".to_owned()])
            .collect();
        let waiting: Vec<&str> = waiting.iter().map(String::as_str).collect();
        gui.expect_bracket_waiting(&waiting).await
    })
    .await;
}

/// Of twenty entrants, twelve move on by a bye: the round of 32 has all its sixteen pairings, the
/// twelve against a bye too, as a printed bracket has, the lines still meeting.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_bye_is_a_pairing_of_its_own() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=20).map(|number| format!("Player {number}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        show_bracket(&gui, "Single elimination", &names).await?;

        gui.expect_bracket_lines_meet().await?;
        gui.page
            .expect_texts(By::Css(".pairing .side.nobody"), &["Bye"; 12])
            .await?;
        let first_column = ".bracket-column:first-child > .bracket-slots > ol > li";
        assert_eq!(gui.page.rects_of(first_column).await?.len(), 16);
        gui.page.check_accessibility().await
    })
    .await;
}

/// On a phone, the bracket's edge fades out where more of it is out of sight, hinting at the
/// rounds to the right, and at the first round once scrolled to the last.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_edges_of_a_bracket_scrolling_fade_out() {
    run_in_new_competition(async |gui| {
        let names = [
            "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi",
        ];
        gui.page.resize(390, 844).await?;
        show_bracket(&gui, "Single elimination", &names).await?;
        gui.expect_bracket_fades(false, true).await?;

        gui.scroll_bracket_to_the_end().await?;

        gui.expect_bracket_fades(true, false).await
    })
    .await;
}

/// A knockout of 64 is higher than the screen, which the page scrolls, rather than a box of its own
/// trapping the wheel.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_high_bracket_scrolls_with_the_page() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=64).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        show_bracket(&gui, "Single elimination", &[]).await?;

        gui.expect_bracket_scrolls_with_the_page().await?;
        gui.expect_bracket_lines_meet().await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The pairings against byes in the first rounds of a double elimination of five are drawn, two
/// byes against each other too, and the lines still meet: three in the winner bracket's first
/// round, and in the loser bracket a bye against the loser of its one match, two byes, and a bye
/// against a loser dropping in.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_pairing_never_played_keeps_its_place() {
    run_in_new_competition(async |gui| {
        let names = ["Alice", "Bob", "Carol", "Dave", "Erin"];
        show_bracket(&gui, "Double elimination", &names).await?;

        gui.expect_bracket_lines_meet().await?;
        gui.page
            .expect_texts(By::Css(".pairing .side.nobody"), &["Bye"; 7])
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The list of entrants grows with the page, the field adding one below it staying in sight, and
/// the bar with undo stays on top.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_field_of_a_new_entrant_and_the_bar_stay_in_sight_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(390, 844).await?;

        for number in 1..=20 {
            gui.add_entrant(&format!("Player {number}")).await?;
        }

        gui.page.expect_in_view("#entrant-name").await?;
        gui.page.expect_in_view(".bar-actions").await
    })
    .await;
}

/// A match with a result takes one line where there is room, and on a phone keeps the line for its
/// pairing.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_with_a_result_breaks_no_name_within_a_word_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(390, 844).await?;
        for name in ["Player 1", "Player 2", "Player 3", "Player 4"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;

        gui.click("Draw").await?;

        gui.page.expect_room_for_words(".match .side").await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// On the narrowest phone, a match to play stacks its sides, each name on a line of its own
/// beside its button, so that no name breaks within a word, and every button keeps its word, in
/// German too.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_to_play_breaks_no_name_within_a_word_on_the_narrowest_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(320, 740).await?;
        for name in ["Zimmermann", "Hohenzollern-Sigmaringen", "Dieter", "Bo"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;

        gui.page.expect_room_for_words(".match .side").await?;
        gui.page.expect_no_sideways_scroll().await?;
        gui.choose_language("Deutsch").await?;
        gui.page.resize(400, 740).await?;
        gui.page.expect_room_for_words(".match button").await
    })
    .await;
}

/// A match played recedes behind those to play, but stays a card of its own, with a solid border,
/// and its loser recedes behind its winner.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_winner_of_a_match_stands_out_from_its_loser() {
    run_in_new_competition(async |gui| {
        start_round_robin_of(&gui, &["Alice", "Bob"]).await?;

        gui.click_labelled("Alice wins").await?;
        gui.show_view("Rounds").await?;

        gui.expect_finished_card_looks_played().await
    })
    .await;
}

/// A match to play is a line where the list has room for one: its number, then each name beside
/// its button, the buttons between the names. Where it has not, its number is above
/// the names, stacked, each beside its button.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_to_play_is_a_line_where_there_is_room_else_a_card() {
    run_in_new_competition(async |gui| {
        start_round_robin_of(&gui, &["Eve", "Bob"]).await?;

        for width in [1280, 900] {
            gui.page.resize(width, 900).await?;
            let label = gui.page.rects_of("#match-list .match-label").await?[0];
            let sides = gui.page.rects_of("#match-list .side").await?;
            let wins = gui.page.rects_of("#match-list .win").await?;
            assert_eq!(sides.len(), 2);
            for rect in sides.iter().chain(&wins) {
                assert!(
                    rect.top < label.bottom && label.top < rect.bottom,
                    "{rect:?} on the line of the number at {width}px"
                );
            }
            assert!(
                label.right <= sides[0].left,
                "the number first at {width}px"
            );
            assert!(
                sides[0].right <= wins[0].left && wins[1].right <= sides[1].left,
                "each name beside its button at {width}px"
            );
        }

        gui.page.resize(600, 900).await?;
        let label = gui.page.rects_of("#match-list .match-label").await?[0];
        let sides = gui.page.rects_of("#match-list .side").await?;
        let wins = gui.page.rects_of("#match-list .win").await?;
        assert!(label.bottom <= sides[0].top, "the number above");
        assert!(sides[0].bottom <= sides[1].top, "the sides stacked");
        for (side, win) in sides.iter().zip(&wins) {
            assert!(on_one_line(side, win), "{side:?} beside {win:?}");
        }
        Ok(())
    })
    .await;
}

/// Whether a match is a line follows the room its buttons leave the names, not only the width of
/// the list: "Unentschieden" takes more of it than "Draw".
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_match_to_play_is_a_line_where_the_buttons_of_the_language_leave_room() {
    run_in_new_competition(async |gui| {
        start_round_robin_of(&gui, &["Eve", "Bob"]).await?;
        for (language, tag, on_a_line) in [("English", "en", true), ("Deutsch", "de", false)] {
            // the choice of the language is folded away where the screen is narrow
            gui.page.resize(1280, 900).await?;
            gui.choose_language(language).await?;
            gui.expect_page_language(tag).await?;
            gui.page.resize(720, 900).await?;
            let sides = gui.page.rects_of("#match-list .side").await?;
            assert_eq!(on_one_line(&sides[0], &sides[1]), on_a_line, "{language}");
            gui.page.expect_no_sideways_scroll().await?;
        }
        Ok(())
    })
    .await;
}

/// Whether `a` and `b` are beside each other rather than one below the other.
fn on_one_line(a: &Rect, b: &Rect) -> bool {
    a.top < b.bottom && b.top < a.bottom
}

/// The round of a match is below its number, beside the names, so that it takes no further row.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_round_of_a_match_takes_no_further_row() {
    run_in_new_competition(async |gui| {
        start_round_robin_of(&gui, &["Eve", "Bob"]).await?;

        for width in [1280, 900] {
            gui.page.resize(width, 900).await?;
            let round = gui.page.rects_of("#match-list .meta .round").await?[0];
            let win = gui.page.rects_of("#match-list .win").await?[0];
            let card = gui.page.rects_of("#match-list .match").await?[0];
            assert!(on_one_line(&round, &win), "{round:?} beside {win:?}");
            let padding = (card.bottom - card.top) - (win.bottom - win.top);
            assert!(
                padding < 20.0,
                "as high as its buttons, not {padding}px more"
            );
        }

        gui.page.resize(390, 900).await?;
        let label = gui.page.rects_of("#match-list .match-label").await?[0];
        let round = gui.page.rects_of("#match-list .meta .round").await?[0];
        assert!(on_one_line(&label, &round), "{round:?} beside {label:?}");
        Ok(())
    })
    .await;
}

/// Starts a round robin of `Eve` and `Bob` whose matches are played as `match_format`, and shows
/// the floor.
async fn start_match_of(gui: &Gui, match_format: &str) -> WebDriverResult<()> {
    for name in ["Eve", "Bob"] {
        gui.add_entrant(name).await?;
    }
    gui.choose_format("Round robin").await?;
    gui.choose_plugin("match_format", match_format).await?;
    gui.add_phase().await?;
    gui.start().await?;
    gui.show_floor().await
}

/// A score is entered on the line of the names, each value beside its side's; where the list is
/// narrower, each value still is beside its name, the names stacked.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_score_is_entered_on_the_line_of_the_names() {
    run_in_new_competition(async |gui| {
        start_match_of(&gui, "Score").await?;

        for (width, on_a_line) in [(1280, true), (900, true), (600, false), (320, false)] {
            gui.page.resize(width, 900).await?;
            let sides = gui.page.rects_of("#match-list .side").await?;
            let values = gui.page.rects_of("#match-list .quick-value input").await?;
            assert_eq!((sides.len(), values.len()), (2, 2));
            for (side, value) in sides.iter().zip(&values) {
                assert!(
                    on_one_line(side, value),
                    "{value:?} beside {side:?} at {width}px"
                );
            }
            assert_eq!(on_one_line(&sides[0], &sides[1]), on_a_line, "{width}px");
            if on_a_line {
                let report = gui.page.rects_of("#match-list .quick-buttons").await?[0];
                assert!(on_one_line(&sides[0], &report), "{report:?} at {width}px");
                assert!(
                    sides[0].right <= values[0].left && values[1].right <= sides[1].left,
                    "the values between the names at {width}px"
                );
            }
            gui.page.expect_no_sideways_scroll().await?;
        }
        Ok(())
    })
    .await;
}

/// The games of a best of are a scoreboard: each value in the row of its side, a column per game,
/// so that a further game neither makes the card higher nor moves the others.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_games_of_a_match_to_play_are_a_scoreboard() {
    run_in_new_competition(async |gui| {
        start_match_of(&gui, "Best of games").await?;
        let widths = [1280, 900, 600, 390];
        let mut before = Vec::new();
        for width in widths {
            gui.page.resize(width, 900).await?;
            before.push((
                gui.page.rects_of("#match-list .match").await?[0],
                gui.page.rects_of("#match-list .quick-value input").await?,
            ));
        }

        for (game, eve, bob) in [(1, "21", "17"), (2, "17", "21")] {
            gui.enter_in_row(&format!("Score of Eve in Game {game}, match 1"), eve)
                .await?;
            gui.enter_in_row(&format!("Score of Bob in Game {game}, match 1"), bob)
                .await?;
        }
        gui.expect_in_row("Score of Eve in Game 3, match 1", true)
            .await?;

        for (width, (card_before, values_before)) in widths.into_iter().zip(before) {
            gui.page.resize(width, 900).await?;
            let sides = gui.page.rects_of("#match-list .side").await?;
            let values = gui.page.rects_of("#match-list .quick-value input").await?;
            assert_eq!((values_before.len(), values.len()), (4, 6));
            for (index, value) in values.iter().enumerate() {
                let side = sides[index % 2];
                assert!(
                    on_one_line(&side, value),
                    "{value:?} in the row of {side:?} at {width}px"
                );
                assert!(side.right <= value.left, "after the name at {width}px");
                assert_eq!(value.left, values[index - index % 2].left, "{width}px");
            }
            for (value, value_before) in values.iter().zip(&values_before) {
                assert_eq!(value.left, value_before.left, "moved at {width}px");
            }
            let card = gui.page.rects_of("#match-list .match").await?[0];
            // but for what the values say, which may take a line more below the buttons
            let grown = (card.bottom - card.top) - (card_before.bottom - card_before.top);
            assert!(grown < 30.0, "{grown}px higher at {width}px");
            gui.page.expect_no_sideways_scroll().await?;
        }
        Ok(())
    })
    .await;
}

/// Seven games are a scoreboard too where the list has room, else below the names.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn seven_games_are_a_scoreboard_where_there_is_room() {
    run_in_new_competition(async |gui| {
        for name in ["Eve", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.choose_plugin("match_format", "Best of games").await?;
        gui.enter("match_format.games", "7").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;

        for (width, beside) in [(1280, true), (640, true), (390, false)] {
            gui.page.resize(width, 900).await?;
            let sides = gui.page.rects_of("#match-list .side").await?;
            let values = gui.page.rects_of("#match-list .quick-value input").await?;
            assert_eq!(on_one_line(&sides[0], &values[0]), beside, "{width}px");
            assert_eq!(on_one_line(&sides[1], &values[1]), beside, "{width}px");
            gui.page.expect_no_sideways_scroll().await?;
        }
        Ok(())
    })
    .await;
}

/// More games than fit beside the names lie below them, within the card.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_games_of_a_long_match_wrap_below_the_names() {
    run_in_new_competition(async |gui| {
        for name in ["Eve", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Round robin").await?;
        gui.choose_plugin("match_format", "Best of games").await?;
        gui.enter("match_format.games", "33").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;

        for width in [1280, 320] {
            gui.page.resize(width, 900).await?;
            let card = gui.page.rects_of("#match-list .match").await?[0];
            let sides = gui.page.rects_of("#match-list .side").await?;
            let values = gui.page.rects_of("#match-list .quick-value input").await?;
            assert_eq!(values.len(), 34, "the values of the games needed");
            assert!(
                values
                    .iter()
                    .all(|value| value.top >= sides[1].bottom && value.right <= card.right),
                "below the names, within the card at {width}px"
            );
            gui.page.expect_no_sideways_scroll().await?;
        }
        Ok(())
    })
    .await;
}

/// Enters `names` and starts a round robin of them.
async fn start_round_robin_of(gui: &Gui, names: &[&str]) -> WebDriverResult<()> {
    for name in names {
        gui.add_entrant(name).await?;
    }
    gui.add_phase().await?;
    gui.start().await?;
    gui.show_floor().await
}

/// How wide a view is where what it shows needs no more (`--view-width`, 52rem), in pixels.
const VIEW_WIDTH: f64 = 52.0 * 16.0;

/// How wide the cards the page shows are together, from the left edge of the leftmost to the right
/// edge of the rightmost, but for the banner saying who won.
async fn width_of_cards(gui: &Gui) -> WebDriverResult<f64> {
    let rects: Vec<_> = gui
        .page
        .rects_of("main .card:not(.winners-banner)")
        .await?
        .into_iter()
        .filter(|rect| rect.width() > 0.0)
        .collect();
    let left = rects
        .iter()
        .map(|rect| rect.left)
        .fold(f64::INFINITY, f64::min);
    let right = rects
        .iter()
        .map(|rect| rect.right)
        .fold(f64::NEG_INFINITY, f64::max);
    Ok(right - left)
}

/// On a wide screen, every view is as wide as the others where what it shows needs no more: the
/// overview, the matches and each view of a phase, so that the page keeps still as the operator
/// goes from one to another, rather than each filling the screen.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_views_are_as_wide_as_each_other() {
    run_in_new_competition(async |gui| {
        gui.page.resize(1920, 1000).await?;
        start_round_robin_of(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;

        let mut widths = Vec::new();
        for view in ["Standings", "Cross table", "Rounds", "Players", "Settings"] {
            gui.show_view(view).await?;
            widths.push((view, width_of_cards(&gui).await?));
        }
        for place in ["Matches", "Overview"] {
            gui.go_to(place).await?;
            gui.expect_place(place).await?;
            widths.push((place, width_of_cards(&gui).await?));
        }
        for (view, width) in widths {
            assert!((width - VIEW_WIDTH).abs() < 1.0, "{view}: {width}");
        }
        Ok(())
    })
    .await;
}

/// On a wide screen, the standings are only as wide as their table needs, at least as wide as
/// any view, so that a row reads across at a glance, the long name on one line, nothing
/// scrolling.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_standings_are_only_as_wide_as_they_need() {
    run_in_new_competition(async |gui| {
        gui.page.resize(1920, 1000).await?;
        start_round_robin_of(&gui, &[LONG_NAME, "Bob", "Carol", "Dave"]).await?;
        gui.show_view("Standings").await?;

        let card = gui.page.rects_of(".division-standings > .card").await?[0];
        assert!((card.width() - VIEW_WIDTH).abs() < 1.0, "{card:?}");
        let [scroll_width, client_width, name_height, rank_height] = gui
            .driver
            .execute(
                "const scroll = document.querySelector('.division-standings .scroll');
                 const row = scroll.querySelector('tbody tr');
                 return [scroll.scrollWidth, scroll.clientWidth,
                         row.querySelector('.name').offsetHeight,
                         row.querySelector('.rank').offsetHeight];",
                Vec::new(),
            )
            .await?
            .convert::<[f64; 4]>()?;
        assert!(
            scroll_width <= client_width,
            "{scroll_width} > {client_width}"
        );
        assert_eq!(name_height, rank_height, "the name on one line");
        Ok(())
    })
    .await;
}

/// On a phone the standings show what decides the rank right after the names, and what only
/// breaks ties after it, where the table scrolls; before an entrant plays, its metrics recede.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_standings_show_what_ranks_first_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        start_round_robin_of(&gui, &[LONG_NAME, "Bob", "Carol", "Dave"]).await?;
        // from the rounds, so that the pointer leaves the button for the tab of the standings
        gui.show_view("Rounds").await?;
        gui.click_labelled("Bob wins").await?;

        gui.show_view("Standings").await?;

        gui.expect_standings_headers(&["Rank", "Name", "Points", "SB", "W-D-L", "Played"])
            .await?;
        gui.page
            .expect_in_view("#standing-list thead th:nth-child(3)")
            .await?;
        gui.expect_metrics_muted_until_played().await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_standings_scroll_inside_their_card_on_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(360, 740).await?;
        gui.choose_language("Deutsch").await?;
        for name in [LONG_NAME, "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Jeder gegen jeden").await?;
        gui.click("Speichern").await?;
        gui.click("Starten").await?;

        gui.show_view("Tabelle").await?;

        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// A long table of standings scrolls within its card, its header row in sight below the tabs.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_header_of_long_standings_stays_in_sight() {
    run_in_new_competition(async |gui| {
        let names: Vec<_> = (1..=40).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Standings").await?;

        gui.page
            .expect_script(
                r#"
                const box = document.querySelector(".scroll:has(> .standing-list)");
                box.scrollIntoView();
                box.scrollTop = box.scrollHeight;
                if (box.scrollTop === 0) return "the table does not scroll within its card";
                const { top, bottom } = box.getBoundingClientRect();
                const header = box.querySelector("thead th.name").getBoundingClientRect().top;
                const tabs = document.querySelector(".view-switch").getBoundingClientRect().bottom;
                if (Math.abs(header - top) > 1) {
                    return `its header is at ${header}, the table at ${top}`;
                }
                if (top + 1 < tabs || bottom > innerHeight + 1) {
                    return `the table is at ${top} to ${bottom}, the tabs end at ${tabs}, the \
                        window at ${innerHeight}`;
                }
                return null;
                "#,
                vec![],
                "the header of the standings must stay in sight",
            )
            .await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn entrants_break_no_word_before_the_start_on_a_tablet() {
    run_in_new_competition(async |gui| {
        gui.page.resize(768, 1024).await?;

        gui.add_entrant(LONG_NAME).await?;
        gui.add_entrant("Zoë Ångström").await?;

        gui.page
            .expect_room_for_words("#entrant-list .name")
            .await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_bar_keeps_room_for_the_competition_in_german() {
    run(async |gui| {
        gui.new_competition("Stadtmeisterschaft 2026").await?;
        gui.choose_language("Deutsch").await?;

        // a phone's bar leaves too little room for a long word, which ends in "…" there
        for width in [700, 940, 980] {
            gui.page.resize(width, 900).await?;
            gui.page.expect_room_for_words(".bar h1").await?;
            gui.page.expect_no_sideways_scroll().await?;
        }
        gui.page.resize(360, 900).await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The bar shows the labels of its buttons down to a small tablet, and only their icons on a
/// phone, where the competition's name takes two lines rather than being cut off.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_bar_shows_its_labels_until_a_phone() {
    run(async |gui| {
        gui.new_competition("Friday Night Darts").await?;

        gui.page.resize(820, 900).await?;
        let labels = gui.page.rects_of(".bar-actions .bar-label").await?;
        assert!(labels.iter().all(|label| label.width() > 1.0), "{labels:?}");

        gui.page.resize(390, 844).await?;
        let labels = gui.page.rects_of(".bar-actions .bar-label").await?;
        assert!(
            labels.iter().all(|label| label.width() <= 1.0),
            "{labels:?}"
        );
        gui.page.expect_room_for_words(".bar h1").await?;
        let size = gui
            .driver
            .execute(
                "const title = document.querySelector('.bar h1');
                return [title.scrollHeight, title.clientHeight,
                        title.scrollWidth, title.clientWidth];",
                Vec::new(),
            )
            .await?
            .convert::<Vec<f64>>()?;
        // A fractional line height can round these integer heights a pixel apart.
        assert!(
            size[0] <= size[1] + 1.0 && size[2] <= size[3],
            "the name must show whole: {size:?}"
        );
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The bar of actions is a group named by what it holds, and the navigation landmarks shown beside
/// it each have a name of their own, which a screen reader lists them by.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_landmarks_are_told_apart_by_name() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Standings").await?;
        gui.expect_view("Standings").await?;

        // beside the sidebar, and above the tab bar of a phone
        for (width, height) in [(1280, 900), (390, 844)] {
            gui.page.resize(width, height).await?;
            gui.expect_group("Competition actions").await?;
            let mut names = gui
                .driver
                .execute(
                    "return [...document.querySelectorAll('nav')]
                        .filter(nav => nav.checkVisibility())
                        .map(nav => nav.getAttribute('aria-label'));",
                    Vec::new(),
                )
                .await?
                .convert::<Vec<String>>()?;
            names.sort_unstable();
            assert_eq!(
                names,
                ["Competition", "Views of the phase"],
                "at a width of {width}"
            );
        }
        Ok(())
    })
    .await;
}

/// On a wide screen, the bar's content lines up with the page's below it, beside the sidebar.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_bar_lines_up_with_the_page_on_a_wide_screen() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.page.resize(1920, 1000).await?;

        let back = gui.page.rects_of(".bar h1").await?[0];
        let actions = gui.page.rects_of(".bar-actions > button").await?;
        // the page's content within its padding, which the views are no wider than
        let main = gui.page.rects_of("main").await?[0];
        let padding = 16.0;

        assert!(
            (back.left - (main.left + padding)).abs() <= 1.0,
            "{back:?}, {main:?}"
        );
        let last = actions.last().unwrap();
        assert!(
            (last.right - (main.right - padding)).abs() <= 1.0,
            "{last:?}, {main:?}"
        );
        Ok(())
    })
    .await;
}

/// The relative luminance of the CSS colour `color`, e.g. `"rgb(17, 20, 24)"`, as WCAG defines it.
fn luminance(color: &str) -> f64 {
    let channels: Vec<f64> = color
        .trim_start_matches("rgba(")
        .trim_start_matches("rgb(")
        .trim_end_matches(')')
        .split(',')
        .take(3)
        .map(|channel| channel.trim().parse::<f64>().unwrap() / 255.0)
        .map(|channel| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]
}

/// In the dark theme, a card stands out from the page behind it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_cards_stand_out_from_the_page_in_the_dark_theme() {
    run_in_new_competition(async |gui| {
        gui.choose_theme("Dark").await?;

        let card = luminance(&gui.page.style_of(".card", "background-color").await?);
        let page = luminance(&gui.page.style_of("body", "background-color").await?);

        let contrast = (card + 0.05) / (page + 0.05);
        assert!(contrast >= 1.2, "the contrast is {contrast}");
        Ok(())
    })
    .await;
}

/// The names of the sides of a match in the bracket are buttons, in the text's colour, rather
/// than links.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_names_in_the_bracket_look_like_buttons() {
    run_in_new_competition(async |gui| {
        show_bracket(
            &gui,
            "Single elimination",
            &["Alice", "Bob", "Carol", "Dave"],
        )
        .await?;

        let name = ".pairing button.side";
        assert_eq!(
            gui.page.style_of(name, "text-decoration-line").await?,
            "none"
        );
        assert_eq!(
            gui.page.style_of(name, "color").await?,
            gui.page.style_of("body", "color").await?
        );
        Ok(())
    })
    .await;
}

/// Under a finger, a checkbox is big, and its row as high as every control.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_checkbox_is_big_enough_to_tap() {
    run_in_new_phase(async |gui| {
        gui.page.emulate_touch_screen().await?;

        let checkboxes = gui
            .page
            .rects_of("[id$=field-metrics] input[type=checkbox]")
            .await?;
        let rows = gui
            .page
            .rects_of("[id$=field-metrics] > li > label")
            .await?;

        assert!(
            !checkboxes.is_empty() && checkboxes.iter().all(|checkbox| checkbox.width() >= 24.0),
            "{checkboxes:?}"
        );
        assert!(rows.iter().all(|row| row.height() >= 44.0), "{rows:?}");
        Ok(())
    })
    .await;
}

/// The views are tabs, underlined when chosen, unlike the switch of the groups shown, whose buttons
/// are joined; the filter of the floor is a list looking like the choices of the phase.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_views_look_unlike_the_switch_within_a_card() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.enter("divisions", "2").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Rounds").await?;

        let tab = ".view-switch [aria-current=page]";
        let switch = ".segmented.divisions [aria-pressed=true]";
        assert_eq!(gui.page.style_of(tab, "border-top-width").await?, "0px");
        assert_ne!(gui.page.style_of(tab, "border-bottom-width").await?, "0px");
        assert_ne!(gui.page.style_of(switch, "border-top-width").await?, "0px");
        // a choice in a toolbar, the filter of the floor
        gui.show_floor().await?;
        let filter = gui.page.rects_of("#floor-filter").await?[0];
        let filter_radius = gui.page.style_of("#floor-filter", "border-radius").await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.expect_focus_on_choice("format").await?;
        // the button opening the choice of the format
        let choice = gui.page.rects_of("#field-format").await?[0];
        assert_eq!(
            gui.page.style_of("#field-format", "border-radius").await?,
            filter_radius
        );
        assert!(
            (choice.height() - filter.height()).abs() <= 1.0,
            "{choice:?}, {filter:?}"
        );
        Ok(())
    })
    .await;
}

/// On a phone the form of the phase keeps its lists flat within their card, rather than boxes in
/// it, and the buttons of a criterion beside its name.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_form_of_the_phase_is_flat_on_a_phone() {
    run_in_new_phase(async |gui| {
        gui.page.resize(390, 844).await?;

        assert_eq!(
            gui.page.style_of(".field.list", "border-top-width").await?,
            "0px"
        );
        let names = gui
            .page
            .rects_of("[id$=field-ranking] > li > .name")
            .await?;
        let buttons = gui
            .page
            .rects_of("[id$=field-ranking] > li > .item-buttons")
            .await?;
        assert_eq!(names.len(), buttons.len());
        for (name, buttons) in names.iter().zip(&buttons) {
            assert!(
                buttons.top < name.bottom && name.top < buttons.bottom,
                "{name:?}, {buttons:?}"
            );
        }
        Ok(())
    })
    .await;
}

/// Removing an entrant is a quiet button, so that the list is no column of outlines, and deleting
/// a competition is quieter than its other actions.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn removing_and_deleting_are_quiet() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.add_entrant("Alice").await?;

        assert_eq!(
            gui.page
                .style_of("#entrant-list .remove", "border-top-color")
                .await?,
            "rgba(0, 0, 0, 0)"
        );
        gui.follow("All competitions").await?;
        gui.expect_competitions(&["Cup"]).await?;
        // rename, export, delete
        let delete = gui
            .page
            .style_of(".listing-buttons button:last-child", "color")
            .await?;
        let rename = gui
            .page
            .style_of(".listing-buttons button:first-child", "color")
            .await?;
        assert_ne!(delete, rename);
        Ok(())
    })
    .await;
}

/// The field of a new entrant keeps room for a name beside or above the German button's long
/// label.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_field_of_a_new_entrant_keeps_room_in_german() {
    run_in_new_competition(async |gui| {
        gui.choose_language("Deutsch").await?;
        gui.go_to_entrants().await?;

        // where the button leaves the field the least room beside it
        for width in [360, 412, 480] {
            gui.page.resize(width, 900).await?;
            let field = gui.page.rects_of("#entrant-name").await?[0];
            assert!(field.width() >= 192.0, "{width}: {field:?}");
        }
        Ok(())
    })
    .await;
}

/// A list of choices right of its label opens within a phone's width, rather than reaching past
/// its edge.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_list_of_choices_opens_within_a_phone() {
    run_in_new_competition(async |gui| {
        gui.page.resize(390, 844).await?;
        gui.add_entrant("Alice").await?;

        gui.open_choice("teams").await?;

        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}

/// The page prints the view of the competition it shows, e.g. the standings, without the bars and
/// controls operating it, nor the views it does not show.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_page_prints_the_competition_without_its_controls() {
    run_in_new_competition(async |gui| {
        start_round_robin_of(&gui, &["Alice", "Bob", "Carol", "Dave"]).await?;
        gui.show_view("Standings").await?;
        gui.expect_displayed(&["header.bar"], &[".print-heading"])
            .await?;

        gui.page.emulate_print().await?;

        gui.expect_displayed(
            &[".print-heading", ".standing-list"],
            &[
                "header.bar",
                ".sidebar",
                ".tab-bar",
                ".view-switch",
                ".match",
                ".copy",
            ],
        )
        .await
    })
    .await;
}

/// On paper, the entrants are a list of names, with their ratings before the start, without the
/// buttons and fields changing them and the notes on doing so.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn printed_entrants_have_no_controls() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol"] {
            gui.add_entrant(name).await?;
        }
        gui.show_ratings().await?;
        gui.rate_entrant("Alice", "1800").await?;
        gui.page.emulate_print().await?;
        gui.expect_displayed(
            &["#entrant-list .name", "#entrant-list .rating"],
            &["button", ".how-to", ".bar-actions", "#entrant-name"],
        )
        .await?;

        gui.page.emulate_screen().await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.go_to_entrants().await?;
        gui.expect_displayed(&["button.withdraw", ".how-to"], &[])
            .await?;
        gui.page.emulate_print().await?;
        gui.expect_displayed(&["#entrant-list .name"], &["button", ".how-to"])
            .await
    })
    .await;
}

/// On paper, the players, the rounds and the matches show who plays, who is absent and the
/// results, without the buttons and fields changing them and the notes on doing so.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn printed_players_and_matches_have_no_controls() {
    run_in_new_competition(async |gui| {
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_plugin("match_format", "Best of games").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.expect_displayed(&[".match .quick-value"], &[]).await?;

        gui.page.emulate_print().await?;
        gui.expect_displayed(
            &["#match-list .side"],
            &["main button", "main input", "main select"],
        )
        .await?;

        gui.page.emulate_screen().await?;
        gui.enter_result("1 21-4 21-3").await?;
        gui.mark_absent("Alice", "2", Some("2"), "absent").await?;
        gui.show_view("Players").await?;
        gui.expect_displayed(&["#absence-list input", ".how-to"], &[])
            .await?;
        gui.page.emulate_print().await?;
        gui.expect_displayed(
            &["#absence-list .absence", "#player-list .name"],
            &["button", "main input", ".how-to"],
        )
        .await?;

        gui.page.emulate_screen().await?;
        gui.show_view("Rounds").await?;
        gui.page.emulate_print().await?;
        gui.expect_displayed(
            &["#match-list .side", "#match-list .scores", "main h3"],
            &["main button", "main input", "main select"],
        )
        .await
    })
    .await;
}

/// On paper, the dash of a match to play is between its names, whether its result is reported by
/// buttons beside them or entered below them.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn printed_matches_to_play_have_the_dash_between_the_names() {
    for match_format in ["Winner only", "Score", "Best of games"] {
        run_in_new_competition(async |gui| {
            // as wide as a sheet of A4
            gui.page.resize(718, 900).await?;
            for name in ["Alice", "Bob"] {
                gui.add_entrant(name).await?;
            }
            gui.choose_plugin("match_format", match_format).await?;
            gui.add_phase().await?;
            gui.start().await?;
            gui.show_floor().await?;
            gui.page.emulate_print().await?;
            gui.expect_displayed(&[".match .versus"], &["main button"])
                .await?;

            let a = gui.page.rects_of(".match .side.a").await?[0];
            let dash = gui.page.rects_of(".match .versus").await?[0];
            let b = gui.page.rects_of(".match .side.b").await?[0];

            assert!(
                a.right <= dash.left && dash.right <= b.left,
                "{match_format}: {a:?} {dash:?} {b:?}"
            );
            assert!(
                dash.top < a.bottom && a.top < dash.bottom,
                "{match_format}: {a:?} {dash:?}"
            );
            let label = gui.page.rects_of(".match .match-label").await?[0];
            assert!(
                label.right <= a.left && on_one_line(&label, &a),
                "{match_format}: {label:?} {a:?}"
            );
            Ok(())
        })
        .await;
    }
}

/// On paper, the overview shows the phases, without what needs the operator and the links drawn as
/// buttons.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_printed_overview_has_no_controls() {
    run_in_new_competition(async |gui| {
        start_round_robin_of(&gui, &["Alice", "Bob", "Carol"]).await?;
        gui.go_to("Overview").await?;
        gui.expect_displayed(&[".needs a.button"], &[]).await?;

        gui.page.emulate_print().await?;

        gui.expect_displayed(&["#main .card"], &["main button", "a.button", ".needs"])
            .await
    })
    .await;
}

/// On paper, what a button holds of the competition stays: the names of the matches to play in a
/// bracket, whether a click on them reports who won or opens a dialog, and the answers chosen in
/// the form of a phase.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn printed_buttons_keep_the_names_and_answers_they_hold() {
    for (match_format, names) in [
        ("Winner only", ".pairing button.side"),
        ("Best of games", ".pairing button.pairing-entry .side"),
    ] {
        run_in_new_competition(async |gui| {
            for name in ["Alice", "Bob", "Carol", "Dave"] {
                gui.add_entrant(name).await?;
            }
            gui.choose_format("Single elimination").await?;
            gui.choose_plugin("match_format", match_format).await?;
            gui.page.emulate_print().await?;
            gui.expect_displayed(&["main button[aria-haspopup=listbox]"], &[])
                .await?;

            gui.page.emulate_screen().await?;
            gui.add_phase().await?;
            gui.start().await?;
            gui.show_view("Bracket").await?;
            gui.page.emulate_print().await?;
            gui.expect_displayed(&[names], &[".bracket button:not(.side, .pairing-entry)"])
                .await
        })
        .await;
    }
}

/// A printed page is headed with the competition, the phase and the view shown, and the time of
/// printing, in the language of the page.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_printed_page_says_what_it_shows_and_when_it_was_printed() {
    run_in_new_competition(async |gui| {
        show_bracket(
            &gui,
            "Single elimination",
            &["Alice", "Bob", "Carol", "Dave"],
        )
        .await?;
        let name = gui
            .page
            .query(By::Css(".sidebar-name"))
            .first()
            .await?
            .text()
            .await?;

        gui.page.emulate_print().await?;
        gui.expect_print_heading(&name, "1 · Single elimination · Bracket", "As of")
            .await?;

        gui.page.emulate_screen().await?;
        gui.choose_language("Deutsch").await?;
        gui.go_to("Rangliste").await?;
        gui.page.emulate_print().await?;
        gui.expect_print_heading(&name, "Rangliste", "Stand:").await
    })
    .await;
}

/// On paper, the bracket goes without the hint how to report in it, and what is printed starts at
/// the left edge, whether the screen shows the sidebar or the bar at the bottom.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_printed_bracket_has_neither_its_hint_nor_room_for_the_bars() {
    run_in_new_competition(async |gui| {
        show_bracket(
            &gui,
            "Single elimination",
            &["Alice", "Bob", "Carol", "Dave"],
        )
        .await?;
        gui.expect_displayed(&[".how-to"], &[]).await?;

        gui.page.emulate_print().await?;

        gui.expect_displayed(&[".bracket"], &[".how-to"]).await?;
        for width in [1280, 700] {
            gui.page.resize(width, 900).await?;
            gui.page
                .expect_script(
                    r#"
                    const left = document.querySelector("main").getBoundingClientRect().left
                        - document.body.getBoundingClientRect().left;
                    const below = getComputedStyle(document.body).paddingBottom;
                    return left === 0 && below === "0px"
                        ? null : `${left}px are left of it and ${below} below`;
                    "#,
                    vec![],
                    "what is printed must leave no room for the bars",
                )
                .await?;
        }
        Ok(())
    })
    .await;
}

/// On paper, a large bracket is split over sheets, those of upright or of sideways paper: each
/// headed with its rounds and which of them it is, within the paper, its lines leading to no other.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_large_bracket_is_split_over_sheets() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=64).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        show_bracket(&gui, "Single elimination", &[]).await?;

        gui.page.emulate_print().await?;

        // A4 without its margins
        let upright = [
            "Round of 64 to Semifinals · 1 of 2",
            "Round of 64 to Semifinals · 2 of 2",
            "Final",
        ];
        let sideways = [
            "Round of 64 to Quarterfinals · 1 of 4",
            "Round of 64 to Quarterfinals · 2 of 4",
            "Round of 64 to Quarterfinals · 3 of 4",
            "Round of 64 to Quarterfinals · 4 of 4",
            "Semifinals to Final",
        ];
        for (width, height, headings) in [(716, 1046, &upright[..]), (1046, 716, &sideways[..])] {
            gui.page.resize(width, height).await?;
            gui.page
                .expect_script(
                    r#"
                    const sheets = [...document.querySelectorAll(".bracket-sheet")]
                        .filter((sheet) => sheet.checkVisibility());
                    const headings = sheets.map((sheet) => sheet.querySelector(":scope > h3")
                        .textContent.replace(/[\u2068\u2069]/g, ""));
                    const beyond = sheets.filter((sheet) => {
                        const bracket = sheet.querySelector(".bracket").getBoundingClientRect();
                        return bracket.right > innerWidth
                            || sheet.getBoundingClientRect().height > innerHeight;
                    });
                    const off = sheets.filter((sheet) => {
                        const columns = sheet.querySelectorAll(".bracket-column");
                        return columns[0].querySelector(".line-in") || columns[columns.length - 1]
                            .querySelector(".line-straight, .line-down, .line-up");
                    });
                    const whole = document.querySelector(".bracket-frame").checkVisibility();
                    return JSON.stringify(headings) === JSON.stringify(arguments[0])
                        && !beyond.length && !off.length && !whole
                        ? null : JSON.stringify(
                            { headings, beyond: beyond.length, off: off.length, whole });
                    "#,
                    vec![serde_json::json!(headings)],
                    "each sheet must fit the paper, headed, no line leading off it",
                )
                .await?;
            gui.expect_bracket_lines_meet().await?;
        }

        gui.page.emulate_screen().await?;
        gui.expect_displayed(&[".bracket-frame"], &[".bracket-sheet"])
            .await
    })
    .await;
}

/// On paper, a bracket that fits it is on one sheet, as large as on the screen.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_small_bracket_keeps_its_size_on_paper() {
    run_in_new_competition(async |gui| {
        let names = ["Alice", "Bob", "Carol", "Dave"];
        show_bracket(&gui, "Single elimination", &names).await?;
        let widths = async || {
            gui.page
                .driver
                .execute(
                    "return [...document.querySelectorAll('.bracket')]
                        .map((bracket) => bracket.getBoundingClientRect().width)
                        .filter((width) => width > 0);",
                    vec![],
                )
                .await?
                .convert::<Vec<f64>>()
        };
        let on_screen = widths().await?;

        gui.page.emulate_print().await?;
        // A4 upright without its margins: narrower than the card on screen, wider than the bracket
        gui.page.resize(716, 1046).await?;

        gui.expect_displayed(&[".print-heading"], &[]).await?;
        let printed = widths().await?;
        assert!(
            matches!((&on_screen[..], &printed[..]), ([a], [b]) if (a - b).abs() < 1.0),
            "{on_screen:?}px wide on the screen, {printed:?}px on paper"
        );

        // nor does the banner of the winner, which the bracket shows, take of its sheet
        gui.page.emulate_screen().await?;
        for number in ["1", "2", "3", "4"] {
            gui.win_in_bracket(number).await?;
        }
        gui.expect_displayed(&[".winners-banner"], &[]).await?;
        gui.page.emulate_print().await?;
        gui.expect_displayed(&[".bracket-sheet"], &[".winners-banner"])
            .await
    })
    .await;
}

/// Printed standings and entrants of more than a sheet start below the heading on the first, rather
/// than leaving it all but empty.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_long_card_starts_on_the_first_sheet() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=40).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        gui.expect_entrants(&names.iter().map(String::as_str).collect::<Vec<_>>())
            .await?;
        assert_eq!(gui.page.printed_sheets().await?, 2, "the entrants");

        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Standings").await?;
        gui.expect_view("Standings").await?;
        assert_eq!(gui.page.printed_sheets().await?, 2, "the standings");
        Ok(())
    })
    .await;
}

/// Each of several groups is printed whole on a sheet, though they would take fewer if split.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn printed_groups_are_not_split_over_sheets() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=48).map(|number| format!("Player {number}")).collect();
        gui.paste_entrant_names(&names.join("\n")).await?;
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "4").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_view("Standings").await?;
        gui.expect_view("Standings").await?;
        assert_eq!(gui.page.printed_sheets().await?, 4);
        Ok(())
    })
    .await;
}

/// On paper, a table wider than the page is scaled down to it, upright and sideways, so that its
/// last column is not cut off; one that fits is as large as on the screen, also where only the
/// buttons in its headers, which are not printed, make it wider there.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_wide_table_is_scaled_down_to_the_paper() {
    for (entrants, format, view, scaled) in [
        (40, "Round robin", "Cross table", true),
        (4, "Round robin", "Cross table", false),
        (16, "Dutch system", "Standings", false),
    ] {
        run_in_new_competition(async |gui| {
            let names: Vec<String> = (1..=entrants)
                .map(|number| format!("Player {number}"))
                .collect();
            gui.paste_entrant_names(&names.join("\n")).await?;
            gui.choose_format(format).await?;
            gui.add_phase().await?;
            gui.start().await?;
            gui.show_view(view).await?;

            gui.page.emulate_print().await?;

            // A4 without its margins
            for (width, height) in [(716, 1046), (1046, 716)] {
                gui.page.resize(width, height).await?;
                gui.page
                    .expect_script(
                        r##"
                        const table = [...document.querySelectorAll(".scroll > table")]
                            .find((table) => table.offsetWidth > 0);
                        const last = table.querySelector("tbody tr").lastElementChild;
                        const right = last.getBoundingClientRect().right;
                        const card = table.closest(".card").getBoundingClientRect().right;
                        // the padding and the border of the card, less a pixel of rounding, and
                        // the scroll bar, which paper has not
                        const room = card - 16 + innerWidth - document.documentElement.clientWidth;
                        const zoom = Number(getComputedStyle(table).zoom);
                        return right <= room && card <= innerWidth && zoom < 1 === arguments[0]
                            ? null : JSON.stringify({ right, room, card, page: innerWidth, zoom,
                                needed: table.style.getPropertyValue("--needed-width") });
                        "##,
                        vec![serde_json::json!(scaled)],
                        "the table must fit the paper, scaled down only if it is wider",
                    )
                    .await?;
            }
            Ok(())
        })
        .await;
    }
}

/// On a phone held sideways, only the bar stays on top, the view switch scrolling away with the
/// page, so that the page keeps most of the low screen.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn on_a_low_screen_only_the_bar_stays_on_top() {
    run_in_new_competition(async |gui| {
        let names: Vec<String> = (1..=8).map(|number| format!("Player {number}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        gui.page.resize(844, 390).await?;
        show_bracket(&gui, "Single elimination", &names).await?;

        gui.page.scroll_by(300).await?;

        let switch = gui.page.rects_of(".view-switch").await?[0];
        assert!(
            switch.bottom <= 0.0,
            "the view switch must scroll away, but is at {switch:?}"
        );
        Ok(())
    })
    .await;
}

/// Once started, an entrant's controls are below its name on a phone, staying within the list with
/// every name, on few lines, in German too: marking absent breaks between its words beside the
/// button renaming, both big enough to be tapped under a finger.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_entrants_controls_fit_a_phone_once_started() {
    /// Checks the controls of the three entrants in a window of `width`, on at most
    /// `most_lines`.
    async fn expect_controls_fit(gui: &Gui, width: u32, most_lines: usize) -> WebDriverResult<()> {
        gui.page.resize(width, 740).await?;
        gui.page.expect_no_sideways_scroll().await?;
        gui.page
            .expect_room_for_words("#entrant-list .controls > button")
            .await?;
        let [list] = gui.page.rects_of("#entrant-list").await?[..] else {
            panic!("one list of entrants");
        };
        let names = gui.page.rects_of("#entrant-list .name").await?;
        let controls = gui.page.rects_of("#entrant-list .controls > *").await?;
        for rect in names.iter().chain(&controls) {
            assert!(
                list.left <= rect.left && rect.right <= list.right + 0.5,
                "{rect:?} lies within the list {list:?} at {width} px"
            );
        }
        assert_eq!(controls.len(), 3 * 3);
        for controls in controls.chunks(3) {
            let [rename, mark_absent, _withdraw] = controls else {
                panic!("three controls");
            };
            assert!(
                mark_absent.top < rename.bottom && rename.top < mark_absent.bottom,
                "{rename:?} and {mark_absent:?} share a line at {width} px"
            );
            let lines = 1 + controls
                .windows(2)
                .filter(|pair| pair[0].bottom <= pair[1].top)
                .count();
            assert!(
                lines <= most_lines,
                "{lines} lines of controls at {width} px: {controls:?}"
            );
        }
        Ok(())
    }

    run_in_new_competition(async |gui| {
        for name in [LONG_NAME, "Wolfeschlegelsteinhausenbergerdorff", "Bo"] {
            gui.add_entrant(name).await?;
        }
        gui.add_phase().await?;
        gui.start().await?;
        gui.go_to_entrants().await?;

        expect_controls_fit(&gui, 320, 1).await?;
        expect_controls_fit(&gui, 390, 1).await?;
        gui.choose_language("Deutsch").await?;
        expect_controls_fit(&gui, 320, 2).await?;
        expect_controls_fit(&gui, 390, 1).await?;

        // last, since a click never returns under it
        gui.page.emulate_touch_screen().await?;
        for (width, most_lines) in [(320, 2), (390, 1)] {
            expect_controls_fit(&gui, width, most_lines).await?;
            for rect in gui.page.rects_of("#entrant-list .controls > *").await? {
                assert!(rect.bottom - rect.top >= 44.0, "{rect:?} at {width} px");
            }
            for rect in gui.page.rects_of("#entrant-list .rename").await? {
                assert!(rect.right - rect.left >= 44.0, "{rect:?} at {width} px");
            }
        }
        Ok(())
    })
    .await;
}

/// The table of the metrics of a phase whose groups are compared fits the narrowest phone in
/// German, whose words are longer, in the form in place and in its dialog; in place on a phone,
/// whose scroll bar takes no room, `Sonneborn-Berger` breaks only at its hyphen.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_metrics_fit_the_narrowest_phone_in_german() {
    async fn expect_metrics_within(gui: &Gui, around: &str) -> WebDriverResult<()> {
        let table = format!("{around} .metrics-table");
        gui.page.query(By::Css(&table)).first().await?;
        gui.page.expect_no_sideways_scroll().await?;
        let around = gui.page.rects_of(around).await?[0];
        let table = gui.page.rects_of(&table).await?[0];
        assert!(
            around.left <= table.left && table.right <= around.right + 0.5,
            "the metrics {table:?} lie within {around:?}"
        );
        Ok(())
    }

    run_in_new_competition(async |gui| {
        for name in ["Ann", "Bo", "Cy", "Di", "Ed", "Flo"] {
            gui.add_entrant(name).await?;
        }
        gui.choose_language("Deutsch").await?;
        gui.choose_how_played("Gruppen und K.-o.-Phase").await?;
        gui.choose_level("Experte").await?;
        // 320 px beside the scroll bar, which takes 15 px in headless Chrome
        gui.page.resize(335, 740).await?;
        gui.page
            .expect_room_for_words(".metrics-table th:has([id*=sonneborn])")
            .await?;
        gui.page.resize(320, 740).await?;
        expect_metrics_within(&gui, "#phases-form").await?;

        gui.click("Speichern").await?;
        gui.click("Starten").await?;
        gui.show_view("Einstellungen").await?;
        gui.click("Phase bearbeiten").await?;
        gui.expect_dialog("Die Phase bearbeiten").await?;
        expect_metrics_within(&gui, "[role=dialog]").await
    })
    .await;
}

/// Before the start, why a rating was refused shows on the narrowest phone below its entrant's
/// controls, not between them.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_refused_rating_shows_below_the_controls_on_the_narrowest_phone() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Bo").await?;
        gui.page.resize(320, 740).await?;
        gui.show_ratings().await?;
        gui.rate_entrant("Bo", "abc").await?;

        gui.page.expect_no_sideways_scroll().await?;
        let [alert] = gui.page.rects_of("#entrant-list .rating-error").await?[..] else {
            panic!("one alert of a rating");
        };
        let controls = gui
            .page
            .rects_of("#entrant-list .controls > :not(.rating-error)")
            .await?;
        assert!(!controls.is_empty());
        for rect in controls {
            assert!(
                rect.bottom <= alert.top,
                "{rect:?} lies above the alert {alert:?}"
            );
        }
        Ok(())
    })
    .await;
}

/// In the list of phases, how far a phase is goes below its name where both do not fit side by
/// side, rather than breaking the words of the name; in German, whose texts are longer.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_list_of_phases_breaks_no_name_on_a_phone() {
    run_in_new_competition(async |gui| {
        let names: String = (1..=11)
            .map(|number| format!("Entrant {number}\n"))
            .collect();
        gui.paste_entrant_names(&names).await?;
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.choose_language("Deutsch").await?;
        gui.go_to("Übersicht").await?;
        gui.page.resize(390, 844).await?;

        gui.expect_phase_progress(&["Runde 1 von 11 · 0/55 gespielt"])
            .await?;
        gui.page
            .expect_room_for_words(".phase-list .nav-label")
            .await?;
        gui.page.expect_no_sideways_scroll().await
    })
    .await;
}
