# Manual smoke test

Run on macOS, Linux and Windows before a release, for both apps, each with a throwaway
data folder: `HKF_DATA_DIR=<empty folder> cargo run -p hkf-dioxus` for the Dioxus app (on
Windows PowerShell: `$env:HKF_DATA_DIR="C:\temp\hkf"; cargo run -p hkf-dioxus`), and the
command in [Tauri app](#tauri-app) for the Tauri app.

## Dioxus app

0. `cargo run -p hkf-dioxus --example live_check` prints `LIVE_CHECK ok`. If it prints
   `LIVE_CHECK FAILED timeout` or the app window is blank, open the webview's devtools (right-click → Inspect, in debug builds)
   and look for Content-Security-Policy errors in the console.
1. The window opens on Home in Midnight felt: green felt, gold accents, serif headings.
   No Resume card yet.
2. **New game:** choose Hand, Knee & Foot and "2 teams of 2". Type a new name in a seat and
   press Enter: the player is added and seated. Fill all four seats (reuse a name from the
   chips for one). Leave one team name blank: its placeholder shows the players' names.
   Start game is disabled until every seat is filled. Also try "＋ Add a team" and a team's
   Players stepper (uneven teams), then go back to "2 teams of 2". Typing part of an existing
   name and pressing Enter seats that player instead of creating a new one.
3. **Scoreboard:** both teams at 0, "Score round 1", meld minimum 50.
4. **Score round 1:** for team 1 add K, 8, Wild, 5 and 7 books; give the 8 two 2s; give the
   Wild book 5 twos and 2 jokers. Each book shows its type and value as you go. Tick
   "Went out" for team 1, then for team 2: only team 2 stays ticked. Untick it. Tick
   "Went out" for team 2 with no books: a message says what it is missing and Save is
   disabled. Untick it and tick it for team 1 again.
5. Open **Count** next to "Cards left in hand" for team 2: one column per pile (Hand, Knee,
   Foot). Add 2 aces and a joker: the panel shows "Counted 90" and the field is unchanged
   until you press "Use 90". A Wild book has one Jokers stepper; the rest are 2s.
   Change something and press Cancel: it asks before discarding.
6. Save: the round summary animates in, the leader glows gold, "Score round 2" is offered.
7. On the scoreboard, click round 1 in the grid, change something, save: totals update.
8. Play rounds 2 to 4 (empty rounds are fine). After round 4 the summary asks about the
   optional round 5: choose "Finish the game". The winner screen shows the trophy.
   From the winner screen, open the Scoreboard, click round 2 and change it: the totals
   update even though the game is finished.
9. Back on Home there is no Resume card (the game is finished).
9a. Start a game, score one round, then "Finish game" on the scoreboard: the winner screen
   appears with that round's scores.
10. Start a second game, score a round, quit the app, start it again: Home offers Resume for it.
11. **Conflict:** open the same game's Score Round in two app windows (run the app twice), save
    in one, then save in the other: a dialog offers "Reload theirs" or "Overwrite with mine".
    Try both. If you were editing a round, "Reload theirs" keeps what you typed.
12. Resize the window to its minimum width: score columns stack instead of overflowing.
13. **Navigation:** every page's top bar links to History, Players & Stats, Rules, Themes and
    Settings; the current page's link is highlighted. Home also shows them as tiles. While
    scoring a round or editing rules the links are hidden, so only Cancel (which asks) leaves.
14. **History:** the finished game shows "Finished" and the winner with 🏆; the game in
    progress shows its round. "View" / "Resume" open the scoreboard. "Delete…" asks first;
    "Keep" cancels, "Delete" removes it (and Home's Resume card goes too, if it was that game).
15. **Players & Stats:** add a player; adding the same name again (any case) is refused with a
    message. Rename a player: the new name shows on the Scoreboard and History. Archive one:
    they leave the list and New Game's suggestions, and appear under "Archived players" with
    Restore. Stats list finished games only; the rules filter narrows them.
16. **Rules:** built-ins have only Duplicate. Duplicate Hand, Knee & Foot: the copy opens in
    the editor. Clear the name: "the rule set needs a name" appears under Name and Save is
    disabled. Make round 2 optional: a message appears under Rounds. Remove the 5s book type:
    its special rank and requirement go with it. Change a bonus to a negative number by
    typing "-" first. Cancel asks before discarding. Save, then start a New Game: the copy
    is offered. Delete it from Rules ("Delete…" asks first); games played with it still open.
17. **Themes:** save this as `ocean.css` and upload it with "Upload a theme…":
    `/* @name Ocean */ :root { --bg: #0d1b2a; --bg-elevated: #14283b; --accent: #3fa7d6; }`.
    Its preview shows blue; Midnight felt's shows gold. "Use" switches the whole app at once
    and survives a restart. Upload a file containing `@import url("https://example.com/x.css");`:
    it is refused with a message. "Reset to Midnight felt" switches back. Delete Ocean while
    it is in use: the app returns to Midnight felt.
18. **Settings:** the theme menu switches themes too. "Open data folder" opens the folder in
    the system's file browser, and it holds `games/`, `presets/`, `themes/` and `roster.json`.
19. Quit, then run with `--reset-theme`: the app still starts in Midnight felt.

## Tauri app

Build the frontend (`npm run build` in `apps/tauri`), then run
`HKF_DATA_DIR=<empty folder> cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml`.

0. `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check` prints
   `LIVE_CHECK ok … persisted=true`: it clicks through Home, the Scoreboard, Score Round, the
   Round summary and New Game, then opens Themes, checks every preview's colours and fonts
   and switches theme with Use. If it prints `LIVE_CHECK FAILED timeout` or the app window is blank, open
   the webview's devtools (right-click → Inspect, in debug builds) and look for
   Content-Security-Policy errors in the console.
1. The window opens on Home in Midnight felt: green felt, gold accents, serif headings.
   No Resume card yet.
2. **New game:** choose Hand, Knee & Foot and "2 teams of 2". Type a new name in a seat and
   press Enter: the player is added and seated. Fill all four seats (reuse a name from the
   chips for one). Leave one team name blank: its placeholder shows the players' names.
   Start game is disabled until every seat is filled. Also try "＋ Add a team" and a team's
   Players stepper (uneven teams), then go back to "2 teams of 2". Typing part of an existing
   name and pressing Enter seats that player instead of creating a new one.
3. **Scoreboard:** both teams at 0, "Score round 1", meld minimum 50.
4. **Score round 1:** for team 1 add K, 8, Wild, 5 and 7 books; give the 8 two 2s; give the
   Wild book 5 twos and 2 jokers. Each book shows its type and value as you go. Tick
   "Went out" for team 1, then for team 2: only team 2 stays ticked. Untick it. Tick
   "Went out" for team 2 with no books: a message says what it is missing and Save is
   disabled. Untick it and tick it for team 1 again.
5. Open **Count** next to "Cards left in hand" for team 2: one column per pile (Hand, Knee,
   Foot). Add 2 aces and a joker: the panel shows "Counted 90" and the field is unchanged
   until you press "Use 90". A Wild book has one Jokers stepper; the rest are 2s.
   Change something and press Cancel: it asks before discarding.
6. Save: the round summary animates in, the leader glows gold, "Score round 2" is offered.
7. On the scoreboard, click round 1 in the grid, change something, save: totals update.
8. Play rounds 2 to 4 (empty rounds are fine). After round 4 the summary asks about the
   optional round 5: choose "Finish the game". The winner screen shows the trophy.
   From the winner screen, open the Scoreboard, click round 2 and change it: the totals
   update even though the game is finished.
9. Back on Home there is no Resume card (the game is finished).
10. Start a game, score one round, then "Finish game" on the scoreboard: the winner screen
    appears with that round's scores.
11. Start a second game, score a round, quit the app, start it again: Home offers Resume for it.
12. **Conflict:** open the same game's Score Round in two app windows (run the app twice), save
    in one, then save in the other: a dialog offers "Reload theirs" or "Overwrite with mine".
    Try both. If you were editing a round, "Reload theirs" keeps what you typed. Resize the
    window to its minimum width: score columns stack instead of overflowing.
13. **Navigation:** every page's top bar links to History, Players & Stats, Rules, Themes and
    Settings; the current page's link is highlighted. Home also shows them as tiles. While
    scoring a round or editing rules the links are hidden, so only Cancel (which asks) leaves.
14. **History:** the finished game shows "Finished" and the winner with 🏆; the game in
    progress shows its round. "View" / "Resume" open the scoreboard. "Delete…" asks first;
    "Keep" cancels, "Delete" removes it (and Home's Resume card goes too, if it was that game).
15. **Players & Stats:** add a player; adding the same name again (any case) is refused with a
    message. Rename a player: the new name shows on the Scoreboard and History. Archive one:
    they leave the list and New Game's suggestions, and appear under "Archived players" with
    Restore. Stats list finished games only; the rules filter narrows them.
16. **Rules:** built-ins have only Duplicate. Duplicate Hand, Knee & Foot: the copy opens in
    the editor. Clear the name: "the rule set needs a name" appears under Name and Save is
    disabled. Make round 2 optional: a message appears under Rounds. Remove the 5s book type:
    its special rank and requirement go with it. Change a bonus to a negative number by
    typing "-" first. Cancel asks before discarding. Save, then start a New Game: the copy
    is offered. Delete it from Rules ("Delete…" asks first); games played with it still open.
    **Rules conflict:** edit the same custom rules in both apps' editors (or two Tauri
    windows), save in one, then the other: a dialog offers "Reload theirs" or "Overwrite
    with mine". Try both.
17. **Themes:** save this as `ocean.css` and upload it with "Upload a theme…", which opens the
    system file dialog (only `.css` files are offered):
    `/* @name Ocean */ :root { --bg: #0d1b2a; --bg-elevated: #14283b; --accent: #3fa7d6; }`.
    Its preview shows blue; Midnight felt's shows gold. "Use" switches the whole app at once
    and survives a restart. Upload a file containing `@import url("https://example.com/x.css");`:
    it is refused with a message. "Reset to Midnight felt" switches back. Delete Ocean while
    it is in use: the app returns to Midnight felt.
18. **Settings:** the theme menu switches themes too. "Open data folder" opens the folder in
    the system's file browser, and it holds `games/`, `presets/`, `themes/` and `roster.json`.
19. **Both apps on one folder:** start a game in the Tauri app, then run the Dioxus app on the
    same `HKF_DATA_DIR`: Home offers Resume for it, and a round scored there shows in the
    Tauri app after you reopen the game. A theme chosen in either app is the one the other
    starts in: choose one in the Dioxus app's Themes screen and restart the Tauri app, then
    the other way round.
20. Quit, then run with `-- --reset-theme`: the app starts in Midnight felt.
