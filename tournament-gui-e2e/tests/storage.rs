use std::time::Duration;

use tournament_gui_e2e::{
    COMPETITION, Gui, Key, run, run_in_new_competition,
    thirtyfour::{By, error::WebDriverResult, stringmatch::StringMatch},
};

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_is_kept_in_the_browser() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;

        gui.page.reload().await?;

        gui.expect_open(COMPETITION).await?;
        gui.expect_entrants(&["Alice"]).await
    })
    .await;
}

/// The list, which had the focus, is gone once the competition is created.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_created_is_announced_with_the_focus_on_it() {
    run(async |gui| {
        gui.new_competition("Cup").await?;

        gui.expect_announcement("Created the competition “Cup”.")
            .await?;
        gui.expect_focus_on_content().await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_competitions_stored_are_listed_to_open() {
    run(async |gui| {
        gui.expect_competitions(&[]).await?;
        gui.new_competition("Cup").await?;
        gui.add_entrant("Alice").await?;
        gui.follow("All competitions").await?;
        gui.new_competition("League").await?;
        gui.follow("All competitions").await?;

        // the latest first
        gui.expect_competitions(&["League", "Cup"]).await?;
        gui.expect_progress(&["Not started · 0 entrants", "Not started · one entrant"])
            .await?;
        gui.open_competition("Cup").await?;
        // rather than on the page's body, where it fell with the link
        gui.expect_focus_on_content().await?;
        gui.expect_entrants(&["Alice"]).await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_is_renamed_and_deleted_from_the_list() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.add_entrant("Alice").await?;
        gui.follow("All competitions").await?;
        gui.new_competition("League").await?;
        gui.follow("All competitions").await?;

        // buttons of an icon only, which shows what they do under the pointer
        for action in ["Rename", "Export", "Delete"] {
            gui.expect_titled(&format!("{action} Cup")).await?;
        }
        gui.rename_competition("Cup", "Cup 2026").await?;

        gui.expect_no_dialog().await?;
        gui.expect_competitions(&["League", "Cup 2026"]).await?;
        gui.delete_competition("League").await?;
        gui.expect_competitions(&["Cup 2026"]).await?;
        gui.page.check_accessibility().await?;
        gui.open_competition("Cup 2026").await?;
        gui.expect_entrants(&["Alice"]).await
    })
    .await;
}

/// A tap beside a dialog closes it, and nothing below takes the tap, e.g. a link leaving the page.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_tap_beside_a_dialog_only_closes_it() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.follow("All competitions").await?;
        gui.click_labelled("Delete Cup").await?;
        gui.expect_alert_dialog("Delete Cup?").await?;

        // held as long as a finger rests, longer than the backdrop takes to fade
        gui.page
            .tap(
                ".bar .page-links [aria-label='Help']",
                Duration::from_millis(300),
            )
            .await?;

        // closed by the click, so the click is over
        gui.expect_no_dialog().await?;
        assert_eq!(gui.page.fragment().await?, "");
        gui.expect_competitions(&["Cup"]).await
    })
    .await;
}

/// A name another competition has is pointed out while typed, when creating one and when renaming
/// one, though not the one's own name; it is taken all the same.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_name_another_competition_has_is_pointed_out() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.follow("All competitions").await?;

        gui.type_competition_name("Cup").await?;

        gui.expect_name_taken(Some("Another competition is named “Cup” already."))
            .await?;
        gui.page.check_accessibility().await?;
        gui.click("Create").await?;
        gui.expect_open("Cup").await?;
        gui.follow("All competitions").await?;
        gui.expect_name_taken(None).await?;
        gui.click_labelled("Rename Cup").await?;
        gui.expect_name_taken(Some("Another competition is named “Cup” already."))
            .await?;
        gui.type_new_name("League").await?;
        gui.expect_name_taken(None).await
    })
    .await;
}

/// Deleting cannot be undone, so the dialog asking opens at Cancel, and a double Enter on the
/// button opening it deletes nothing.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_question_whether_to_delete_opens_at_cancel() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.follow("All competitions").await?;

        gui.click_labelled("Delete Cup").await?;

        gui.expect_alert_dialog("Delete Cup?").await?;
        gui.expect_focus("Cancel").await?;
        gui.press(Key::Enter).await?;
        gui.expect_no_dialog().await?;
        gui.expect_competitions(&["Cup"]).await
    })
    .await;
}

/// The button deleting a competition goes with it, so the focus moves to that of the next one, else
/// of the one before, else to the name of a new competition.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn deleting_a_competition_moves_the_focus_on() {
    run(async |gui| {
        for name in ["Cup", "League", "Open"] {
            gui.new_competition(name).await?;
            gui.follow("All competitions").await?;
        }
        gui.expect_competitions(&["Open", "League", "Cup"]).await?;

        gui.delete_competition("League").await?;
        gui.expect_competitions(&["Open", "Cup"]).await?;
        gui.expect_focus_labelled("Delete Cup").await?;

        gui.delete_competition("Cup").await?;
        gui.expect_competitions(&["Open"]).await?;
        gui.expect_focus_labelled("Delete Open").await?;

        gui.delete_competition("Open").await?;
        gui.expect_competitions(&[]).await?;
        gui.expect_focus_on("#competition-name").await
    })
    .await;
}

/// The question whether to delete offers to export the competition first, as it advises.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_question_whether_to_delete_offers_an_export() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.follow("All competitions").await?;
        gui.click_labelled("Delete Cup").await?;

        gui.click("Export").await?;

        gui.page.expect_download("Cup.json").await?;
        gui.expect_alert_dialog("Delete Cup?").await?;
        gui.page.check_accessibility().await?;
        gui.click("Delete").await?;
        gui.expect_competitions(&[]).await
    })
    .await;
}

/// A competition is created only with a name, which the field says.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_without_a_name_is_refused_at_its_field() {
    run(async |gui| {
        gui.click("Create").await?;

        gui.expect_field_error("competition-name", "A competition needs a name.")
            .await?;
        gui.expect_focus_on("#competition-name").await?;
        gui.page.check_accessibility().await
    })
    .await;
}

/// A tab showing a competition would go on saving it, so it is not deleted meanwhile.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_open_in_another_tab_is_not_deleted() {
    run_in_new_competition(async |gui| {
        let showing = gui.page.tab().await?;
        gui.page.open_tab().await?;
        gui.follow("All competitions").await?;

        gui.delete_competition(COMPETITION).await?;

        gui.expect_dialog_error("The competition is open in another tab; close it there first.")
            .await?;
        gui.click("Cancel").await?;
        gui.expect_competitions(&[COMPETITION]).await?;
        gui.page.close_tab(&showing).await?;
        gui.expect_open(COMPETITION).await
    })
    .await;
}

/// The tab changing a competition shows the name another tab gave it, and keeps it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_renamed_in_another_tab_is_shown_by_its_new_name() {
    run_in_new_competition(async |gui| {
        let showing = gui.page.tab().await?;
        gui.page.open_tab().await?;
        gui.follow("All competitions").await?;

        gui.rename_competition(COMPETITION, "Final").await?;

        gui.page.switch_to(&showing).await?;
        gui.expect_open("Final").await?;
        gui.add_entrant("Alice").await?;
        gui.follow("All competitions").await?;
        gui.expect_competitions(&["Final"]).await
    })
    .await;
}

/// The list shows what another tab made of the competitions, without a reload.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn the_list_follows_what_another_tab_creates_imports_and_deletes() {
    run(async |gui| {
        let listing = gui.page.tab().await?;
        let changing = gui.page.open_tab().await?;

        gui.new_competition("Cup").await?;

        gui.page.switch_to(&listing).await?;
        gui.expect_competitions(&["Cup"]).await?;

        gui.page.switch_to(&changing).await?;
        gui.click("Export").await?;
        let file = gui.page.expect_download("Cup.json").await?;
        gui.follow("All competitions").await?;
        gui.import(&file).await?;
        gui.expect_open("Cup (2)").await?;

        gui.page.switch_to(&listing).await?;
        gui.expect_competitions(&["Cup (2)", "Cup"]).await?;

        gui.page.switch_to(&changing).await?;
        gui.follow("All competitions").await?;
        gui.delete_competition("Cup").await?;
        gui.expect_competitions(&["Cup (2)"]).await?;

        gui.page.switch_to(&listing).await?;
        gui.expect_competitions(&["Cup (2)"]).await
    })
    .await;
}

/// Two tabs changing a competition would fork its log, so only one of them does.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_open_in_another_tab_is_only_shown_and_followed() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        let first = gui.page.tab().await?;

        let second = gui.page.open_tab().await?;

        gui.expect_read_only(true).await?;
        gui.expect_entrants(&["Alice"]).await?;
        gui.expect_disabled("Add entrant").await?;
        gui.page.switch_to(&first).await?;
        gui.expect_read_only(false).await?;
        gui.add_entrant("Bob").await?;
        gui.page.switch_to(&second).await?;
        gui.expect_entrants(&["Alice", "Bob"]).await?;
        gui.page.check_accessibility().await?;

        gui.page.switch_to(&first).await?;
        gui.page.close_tab(&second).await?;

        gui.expect_read_only(false).await?;
        gui.add_entrant("Carol").await?;
        gui.expect_entrants(&["Alice", "Bob", "Carol"]).await
    })
    .await;
}

/// A tab that cannot read what the tab changing the competition saved last, e.g. one of a newer
/// version, would save its older state over it, so it does not take over.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_tab_that_cannot_catch_up_does_not_take_over() {
    run_in_new_competition(async |gui| {
        let changing = gui.page.tab().await?;
        let following = gui.page.open_tab().await?;
        gui.expect_read_only(true).await?;
        gui.page.switch_to(&changing).await?;
        let newer = change_stored(&gui, "file.format = 9999;").await?;

        gui.page.close_tab(&following).await?;

        gui.expect_out_of_date().await?;
        gui.expect_error(
            "The competition was saved by a newer version of Tournamo, which this one cannot \
             open; reload the page for the newest.",
        )
        .await?;
        gui.go_to_entrants().await?;
        gui.expect_disabled("Add entrant").await?;
        assert_eq!(change_stored(&gui, "").await?, newer);
        Ok(())
    })
    .await;
}

/// What is saved while another tab still loads the competition, not listening yet, is shown there
/// without the next save.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_change_saved_while_another_tab_opens_the_competition_is_shown_there() {
    run_in_new_competition(async |gui| {
        let changing = gui.page.tab().await?;
        let opening = gui.page.open_tab().await?;
        gui.follow("All competitions").await?;
        open_held(&gui).await?;

        gui.page.switch_to(&changing).await?;
        gui.expect_read_only(false).await?;
        gui.add_entrant("Alice").await?;
        gui.page.switch_to(&opening).await?;
        release_opening(&gui).await?;

        gui.expect_open(COMPETITION).await?;
        gui.expect_read_only(true).await?;
        gui.expect_entrants(&["Alice"]).await
    })
    .await;
}

/// The same of a name, which the tab changing the competition may miss too.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_name_given_while_another_tab_opens_the_competition_is_shown_there() {
    run_in_new_competition(async |gui| {
        gui.follow("All competitions").await?;
        let listing = gui.page.tab().await?;
        let opening = gui.page.open_tab().await?;
        open_held(&gui).await?;

        gui.page.switch_to(&listing).await?;
        gui.rename_competition(COMPETITION, "Final").await?;
        gui.page.switch_to(&opening).await?;
        release_opening(&gui).await?;

        gui.expect_open("Final").await
    })
    .await;
}

#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn an_exported_competition_is_imported_as_another_one() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.click("Export").await?;
        let file = gui.page.expect_download("Cup.json").await?;
        gui.follow("All competitions").await?;

        gui.import(&file).await?;

        gui.expect_open("Cup (2)").await?;
        gui.expect_announcement("Imported as a new competition, “Cup (2)”.")
            .await?;
        gui.expect_focus_on_content().await?;
        gui.expect_entrants(&["Alice"]).await?;
        gui.follow("All competitions").await?;
        // the copy told apart from it, and listed first, as the latest
        gui.expect_competitions(&["Cup (2)", COMPETITION]).await
    })
    .await;
}

/// A file that is no competition is refused in the operator's language, with where reading it
/// stopped folded away below.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_file_that_is_no_competition_is_refused_with_its_detail_apart() {
    run(async |gui| {
        let file =
            std::env::temp_dir().join(format!("not-a-competition-{}.json", std::process::id()));
        std::fs::write(&file, "<html>").unwrap();

        gui.import(&file).await?;

        gui.expect_error("The file is no competition of Tournamo.")
            .await?;
        gui.expect_error_detail("line 1 column 1").await?;
        gui.page.check_accessibility().await?;
        std::fs::remove_file(file).unwrap();
        Ok(())
    })
    .await;
}

/// A file of a newer version, and one whose log does not load, are told apart from a file that is
/// no competition.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_newer_or_damaged_competition_is_refused_for_that() {
    run(async |gui| {
        let newer = std::env::temp_dir().join(format!("newer-{}.json", std::process::id()));
        std::fs::write(&newer, r#"{"format": 9999, "log": {}, "people": []}"#).unwrap();
        gui.import(&newer).await?;
        gui.expect_error(
            "The file is of a newer version of Tournamo, which this one cannot open; reload the \
             page for the newest.",
        )
        .await?;
        // another file, since choosing the same one again changes nothing
        let damaged = std::env::temp_dir().join(format!("damaged-{}.json", std::process::id()));
        std::fs::write(&damaged, r#"{"format": 1, "log": [{}], "people": []}"#).unwrap();

        gui.import(&damaged).await?;

        gui.expect_error("The file is a competition of Tournamo, but damaged.")
            .await?;
        std::fs::remove_file(newer).unwrap();
        std::fs::remove_file(damaged).unwrap();
        Ok(())
    })
    .await;
}

/// Why an action was refused shows until the next one is done, not past it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_refusal_is_gone_once_the_next_action_is_done() {
    run(async |gui| {
        gui.new_competition("Cup").await?;
        gui.follow("All competitions").await?;
        let file = std::env::temp_dir().join(format!("refused-{}.json", std::process::id()));
        std::fs::write(&file, "<html>").unwrap();
        gui.import(&file).await?;
        gui.expect_error("The file is no competition of Tournamo.")
            .await?;

        gui.rename_competition("Cup", "Cup 2026").await?;

        gui.expect_no_dialog().await?;
        gui.expect_no_error().await?;
        std::fs::remove_file(file).unwrap();
        Ok(())
    })
    .await;
}

/// Choosing another language does not say again why the last action was refused.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_refusal_is_gone_once_the_language_changes() {
    run(async |gui| {
        gui.click("Create").await?;
        gui.expect_field_error("competition-name", "A competition needs a name.")
            .await?;

        gui.choose_language("Deutsch").await?;

        gui.expect_no_error().await
    })
    .await;
}

/// After an update, say, a log may hold what the page no longer knows; the operator can still keep
/// a copy of it.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_that_no_longer_loads_is_still_exported() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.follow("All competitions").await?;
        append_unknown_entry(&gui).await?;

        gui.follow(COMPETITION).await?;

        gui.page
            .expect(
                By::Css("[role=alert]"),
                |query| query.with_text(StringMatch::new("is stored damaged").partial()),
                "why the competition does not load",
            )
            .await?;
        gui.expect_focus_on_content().await?;
        gui.click("Export this competition").await?;
        let file = gui.page.expect_download("Cup.json").await?;
        let file = std::fs::read_to_string(file).unwrap();
        assert!(file.contains("Alice") && file.contains("unknown"));
        gui.page.check_accessibility().await?;
        gui.follow("All competitions").await?;
        gui.click_labelled("Export Cup").await?;
        let file = gui.page.expect_download("Cup.json").await?;
        let file = std::fs::read_to_string(file).unwrap();
        assert!(file.contains("Alice") && file.contains("unknown"));
        Ok(())
    })
    .await;
}

/// After an update, say, a log may replay into other ranks than it was played with: the operator
/// is told, and what was stored is kept until they say otherwise.
#[tokio::test]
#[ignore = "needs Chrome and the page built by dx; run by the gui-e2e hook"]
async fn a_competition_replaying_otherwise_than_it_was_played_says_so() {
    run_in_new_competition(async |gui| {
        gui.add_entrant("Alice").await?;
        gui.add_entrant("Bob").await?;
        gui.choose_format("Round robin").await?;
        gui.add_phase().await?;
        gui.start().await?;
        gui.show_floor().await?;
        gui.click_labelled("Bob wins").await?;
        gui.expect_results(&["Bob won"]).await?;
        gui.follow("All competitions").await?;
        change_stored(
            &gui,
            "file.competition.phases[0].divisions[0].data.ranking_ids_ordered_by_unique_rank\
             .reverse();",
        )
        .await?;

        gui.open_competition(COMPETITION).await?;

        let notice = By::Css(".played-otherwise p");
        gui.page
            .expect_texts(
                notice.clone(),
                &[
                    "This competition may have been played otherwise than it now shows.",
                    "This version of Tournamo replays what was done into other matches, results \
                     or ranks than were stored, in 1 · Round robin. What was stored is kept with \
                     the competition; export it to keep a copy.",
                    "This should never happen. Please report it on GitHub, with the exported file \
                     attached if you can share it: it holds the names entered. Report it on \
                     GitHub",
                ],
            )
            .await?;
        let report = gui
            .page
            .query(By::LinkText("Report it on GitHub"))
            .first()
            .await?
            .attr("href")
            .await?
            .unwrap();
        assert!(
            report.starts_with("https://github.com/blacktemplar/tournamo/issues/new?title="),
            "{report}"
        );
        gui.page.check_accessibility().await?;
        gui.page
            .query(By::Css(".played-otherwise button"))
            .first()
            .await?
            .click()
            .await?;
        let file = gui.page.expect_download("Cup.json").await?;
        assert!(
            std::fs::read_to_string(file)
                .unwrap()
                .contains("\"played\"")
        );
        gui.click("Keep only what it now shows").await?;
        gui.page.expect_texts(notice.clone(), &[]).await?;
        gui.page.reload().await?;
        gui.expect_open(COMPETITION).await?;
        gui.go_to("1 · Round robin").await?;
        gui.expect_results(&["Bob won"]).await?;
        gui.page.expect_texts(notice, &[]).await
    })
    .await;
}

/// Appends an entry no page knows to the log of the only competition stored.
async fn append_unknown_entry(gui: &Gui) -> WebDriverResult<()> {
    change_stored(gui, "file.log.push({ unknown: true });").await?;
    Ok(())
}

/// Changes the file of the only competition stored by `script`, JavaScript changing `file`, and
/// returns what is stored then.
async fn change_stored(gui: &Gui, script: &str) -> WebDriverResult<String> {
    gui.driver
        .execute_async(
            r#"
            const done = arguments[arguments.length - 1];
            const change = new Function("file", arguments[0]);
            const request = indexedDB.open("tournamo");
            request.onsuccess = () => {
                const database = request.result;
                const transaction = database.transaction("saves", "readwrite");
                const saves = transaction.objectStore("saves");
                let stored;
                saves.openCursor().onsuccess = (event) => {
                    const cursor = event.target.result;
                    const file = JSON.parse(cursor.value);
                    change(file);
                    stored = JSON.stringify(file);
                    cursor.update(stored);
                };
                transaction.oncomplete = () => {
                    database.close();
                    done(stored);
                };
            };
            "#,
            vec![serde_json::Value::from(script)],
        )
        .await?
        .convert()
}

/// Opens [`COMPETITION`] from the list, and waits until it was read from the storage, but keeps
/// what was read from the page until [`release_opening`], as if loading took that long.
async fn open_held(gui: &Gui) -> WebDriverResult<()> {
    gui.expect_competitions(&[COMPETITION]).await?;
    gui.driver
        .execute(
            r#"
            const get = IDBObjectStore.prototype.get;
            IDBObjectStore.prototype.get = function (...key) {
                const request = get.apply(this, key);
                if (this.name === "saves") {
                    IDBObjectStore.prototype.get = get;
                    request.addEventListener("success", (event) => {
                        event.stopImmediatePropagation();
                        window.heldRead = request;
                    }, { once: true });
                }
                return request;
            };
            window.saves = new BroadcastChannel("tournamo.saved");
            window.saves.onmessage = () => { window.savedElsewhere = true; };
            "#,
            Vec::new(),
        )
        .await?;
    gui.follow(COMPETITION).await?;
    gui.driver
        .execute_async(
            r#"
            const done = arguments[arguments.length - 1];
            const poll = () => window.heldRead ? done() : setTimeout(poll, 10);
            poll();
            "#,
            Vec::new(),
        )
        .await?;
    Ok(())
}

/// Hands the page what [`open_held`] kept from it, once another tab told of a save meanwhile.
async fn release_opening(gui: &Gui) -> WebDriverResult<()> {
    gui.driver
        .execute_async(
            r#"
            const done = arguments[arguments.length - 1];
            const poll = () => {
                if (!window.savedElsewhere) return setTimeout(poll, 10);
                window.heldRead.dispatchEvent(new Event("success"));
                done();
            };
            poll();
            "#,
            Vec::new(),
        )
        .await?;
    Ok(())
}
