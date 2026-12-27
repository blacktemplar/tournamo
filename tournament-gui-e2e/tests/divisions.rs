//! Phases of several divisions: groups shown each on its own, their matches listed together or
//! by group, and the best of the groups going on to a knockout.

use tournament_gui_e2e::{
    Gui, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult},
};

const ELEVEN: [&str; 11] = [
    "Alice", "Bob", "Carol", "Dave", "Erin", "Frank", "Grace", "Heidi", "Ivan", "Judy", "Kim",
];

/// Enters eleven entrants in three groups, played as round robins compared across the groups as
/// suggested, by points per match, then by points, then a knockout of the best eight of the
/// groups.
async fn groups_and_knockout(gui: &Gui) -> WebDriverResult<()> {
    for name in ELEVEN {
        gui.add_entrant(name).await?;
    }
    gui.choose_format("Round robin").await?;
    gui.enter("divisions", "3").await?;
    gui.add_phase().await?;
    gui.open_new_phase("Knockout").await?;
    gui.choose_format("Single elimination").await?;
    gui.choose_level("Expert").await?;
    gui.choose_plugin("seeding", "Groups kept apart").await?;
    gui.enter_place(0, "to", "8").await?;
    gui.expect_source_in_groups(
        0,
        "With 3 groups side by side, places 1–8 are places 1–2 of each group and the best 2 of \
         those in place 3 of their group, those of one place compared across the groups.",
    )
    .await?;
    gui.add_phase().await?;
    gui.expect_announcement("The 2 phases are saved.").await
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn groups_then_a_knockout_of_their_best_are_played_through() {
    run_in_new_competition(async |gui| {
        groups_and_knockout(&gui).await?;
        gui.start().await?;
        gui.show_view("Rounds").await?;
        gui.expect_standings_headings(&["Group A", "Group B", "Group C"])
            .await?;
        // a card for each group with its rounds, those to come folded
        gui.expect_round_cards(&["Group A", "Group B", "Group C"])
            .await?;
        gui.click_labelled("Group B").await?;
        gui.expect_round_cards(&["Group B"]).await?;
        // a swipe sideways shows the group after or before
        gui.swipe(-120).await?;
        gui.expect_round_cards(&["Group C"]).await?;
        gui.swipe(120).await?;
        gui.expect_round_cards(&["Group B"]).await?;
        // a tap is no swipe
        gui.swipe(0).await?;
        gui.expect_round_cards(&["Group B"]).await?;
        gui.expect_rounds_of("Group B", &["Round 1 playing", "Round 2", "Round 3"])
            .await?;
        gui.page
            .expect_texts(By::Css(".current-round"), &["Round 1 of 3"])
            .await?;
        // the menu of a group's card concerns its current round
        gui.expect_round_menu(Some("Group B"), &["Change matches of Group B"])
            .await?;
        gui.choose_in_round_menu(Some("Group B"), "Change matches of Group B")
            .await?;
        gui.click_in_dialog("Cancel").await?;
        gui.expect_no_dialog().await?;
        gui.expect_focus_on("#round-menu-button-b").await?;
        gui.page.check_accessibility().await?;
        gui.click("All").await?;

        // every match drawn, from the list of every group, so that everyone shares the first
        // place of their group: the cut of the knockout takes the firsts and seconds of the
        // groups by the lot of each group, and goes through the thirds
        for number in 1..=15 {
            gui.enter_result(&format!("{number} x")).await?;
        }
        gui.expect_announcement("Match 15: Draw. Every match of the phase has a result.")
            .await?;
        gui.go_to_phase("1 · Round robin").await?;
        gui.expect_compared(&["Place 3 compared across the groups"], 3)
            .await?;
        // two of the thirds by the comparison, in the groups and in the comparison: all score
        // half a point per match, a bye of group A none, so the thirds of the larger groups B and
        // C go on by their points; no longer "as things stand", the phase being finished
        let third = "Place 3 goes on to Knockout, compared across the groups";
        gui.expect_cuts(&[
            "Places 1–2 go on to Knockout",
            "Places 1–2 go on to Knockout",
            third,
            "Places 1–2 go on to Knockout",
            third,
            "Go on to Knockout",
        ])
        .await?;
        // everyone of a group tied, the lot put the rest of the group below its lines
        gui.expect_ties_below_cuts(&[1, 2, 1, 2, 1, 0]).await?;
        gui.page.check_accessibility().await?;

        gui.click("Start Knockout").await?;
        gui.page
            .expect_texts(
                By::Css("[role=dialog] h2"),
                &["Start with a tie decided by lot?"],
            )
            .await?;
        gui.click("Start anyway").await?;
        gui.expect_place("Knockout").await?;
        gui.expect_view("Bracket").await?;
        gui.expect_standings_headings(&["Standings"]).await?;
        // with a match for third place
        for number in 16..=23 {
            gui.enter_result(&format!("{number} 1")).await?;
        }
        gui.page
            .expect_texts(By::Css(".winners-banner h2"), &["Finished"])
            .await?;
        gui.go_to_phase("Ranking").await?;
        gui.page
            .expect_texts(
                By::Css("#ranking-list tbody td:last-child"),
                &[
                    "Knockout",
                    "Knockout",
                    "Knockout",
                    "Knockout",
                    "Knockout",
                    "Knockout",
                    "Knockout",
                    "Knockout",
                    "1 · Round robin",
                    "1 · Round robin",
                    "1 · Round robin",
                ],
            )
            .await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn knockouts_in_blocks_play_for_places_of_their_own() {
    run_in_new_competition(async |gui| {
        for name in &ELEVEN[..8] {
            gui.add_entrant(name).await?;
        }
        gui.choose_format("Single elimination").await?;
        gui.enter("divisions", "2").await?;
        gui.choose_level("Expert").await?;
        gui.choose_plugin("draw", "In blocks").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.expect_standings_headings(&["Single elimination A", "Single elimination B"])
            .await?;
        // each a knockout of four with a match for third place
        for number in 1..=8 {
            gui.enter_result(&format!("{number} 1")).await?;
        }
        gui.page
            .expect_texts(By::Css(".winners-banner h2"), &["Finished"])
            .await?;
        gui.show_view("Bracket").await?;
        gui.page
            .expect_texts(
                By::Css("h2[id^='bracket']"),
                &["Single elimination A", "Single elimination B"],
            )
            .await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// The group tables show what the groups are ranked by and what that is calculated from, the
/// card comparing a place what the groups are compared by; the operator hides and adds a metric
/// for either while the phase is played.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn each_table_shows_what_it_is_ranked_by_and_what_the_operator_ticks() {
    const WDL_IN_GROUPS: &str = "Show win-draw-loss record in the group tables";
    const BUCHHOLZ_IN_GROUPS: &str = "Show Buchholz in the group tables";
    run_in_new_competition(async |gui| {
        groups_and_knockout(&gui).await?;
        gui.start().await?;
        for number in 1..=15 {
            gui.enter_result(&format!("{number} x")).await?;
        }
        gui.go_to_phase("1 · Round robin").await?;

        // not the points per match, which only the comparison is ranked by
        gui.expect_division_standings_headers(
            'a',
            &["Rank", "Name", "Points", "SB", "W-D-L", "Played"],
        )
        .await?;
        gui.expect_compared_headers(&["Name", "Group", "P/M", "Points", "W-D-L", "Played"])
            .await?;

        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.page.check_accessibility().await?;
        gui.toggle_named(WDL_IN_GROUPS).await?;
        gui.expect_named_checkbox(WDL_IN_GROUPS, false, false)
            .await?;
        gui.click("Save changes").await?;
        gui.show_view("Rounds").await?;
        gui.expect_division_standings_headers('a', &["Rank", "Name", "Points", "SB", "Played"])
            .await?;
        gui.expect_compared_headers(&["Name", "Group", "P/M", "Points", "W-D-L", "Played"])
            .await?;
        gui.click("Undo").await?;
        gui.expect_division_standings_headers(
            'a',
            &["Rank", "Name", "Points", "SB", "W-D-L", "Played"],
        )
        .await?;

        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.choose_plugin("metrics", "Buchholz").await?;
        gui.expect_named_checkbox(BUCHHOLZ_IN_GROUPS, true, false)
            .await?;
        gui.click("Save changes").await?;
        gui.show_view("Rounds").await?;
        gui.expect_division_standings_headers(
            'a',
            &["Rank", "Name", "Points", "SB", "W-D-L", "Bh", "Played"],
        )
        .await?;
        gui.show_view("Settings").await?;
        gui.click("Edit phase").await?;
        gui.click_labelled("Remove Buchholz").await?;
        gui.click("Save changes").await?;
        // no longer calculated
        gui.expect_phase(&[
            "Round robin",
            "3",
            "Back and forth",
            "Winner only",
            // at the expert level, the criteria with their settings, each on a line of its own
            "More points",
            "More Sonneborn-Berger",
            "Win-draw-loss record",
            "Points",
            "Sonneborn-Berger",
            "Points per match",
            "More points per match, more points",
        ])
        .await
    })
    .await;
}

/// The standings of a group are copied with its name and a column naming the phase each team goes
/// on to, empty for those going on to none.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn copied_standings_name_the_group_and_where_each_team_goes_on_to() {
    run_in_new_competition(async |gui| {
        let names = ["Alice", "Bob", "Carol", "Dave", "Erin", "Frank"];
        for name in names {
            gui.add_entrant(name).await?;
        }
        gui.type_phase_name("Groups").await?;
        gui.choose_format("Round robin").await?;
        gui.enter("divisions", "2").await?;
        gui.add_phase().await?;
        for (name, from, to) in [("Final", "1", "2"), ("Consolation", "3", "4")] {
            gui.open_new_phase(name).await?;
            gui.choose_format("Single elimination").await?;
            gui.choose_source(0, "Groups").await?;
            gui.enter_place(0, "from", from).await?;
            gui.enter_place(0, "to", to).await?;
            gui.add_phase().await?;
        }
        gui.start().await?;
        gui.win_playable_in_order(&names).await?;
        gui.go_to_phase("Groups").await?;
        gui.show_view("Standings").await?;
        gui.click_labelled("Group B").await?;
        gui.expect_standings_headings(&["Group B"]).await?;

        // the draw decides who is in the group
        let teams = gui
            .page
            .query(By::Css(".standing-list tbody th.name"))
            .and_displayed()
            .all_from_selector_required()
            .await?;
        let (first, second, third) = (
            teams[0].text().await?,
            teams[1].text().await?,
            teams[2].text().await?,
        );
        let text = [
            "Group B",
            "Rank\tName\tPoints\tSB\tW-D-L\tPlayed\tGoes on to",
            &format!("1\t{first}\t2\t1\t2-0-0 +1 bye\t2\tFinal"),
            &format!("2\t{second}\t1\t0\t1-0-1 +1 bye\t2\tConsolation"),
            &format!("3\t{third}\t0\t0\t0-0-2 +1 bye\t2\t"),
        ]
        .join("\n");
        gui.expect_copied("Group B", &text).await
    })
    .await;
}
