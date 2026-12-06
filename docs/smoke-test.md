# Manual smoke test

Run on macOS, Linux and Windows before a release, with a throwaway data folder:
`MELDFELT_DATA_DIR=<empty folder> cargo run -p meldfelt` (on Windows PowerShell:
`$env:MELDFELT_DATA_DIR="C:\temp\meldfelt"; cargo run -p meldfelt`).

0. `cargo run -p meldfelt --example live_check` prints `LIVE_CHECK ok`. If it prints
   `LIVE_CHECK FAILED timeout` or the app window is blank, open the webview's devtools
   (right-click → Inspect, in debug builds) and look for Content-Security-Policy errors in
   the console.
1. The window, titled Meldfelt, opens on Home in Midnight felt: green felt, gold accents,
   serif headings. Home says "Meldfelt" and "Score every book. Keep the felt honest & easy."
   No Resume card yet.
2. **New game:** choose Hand, Knee & Foot and "2 teams of 2". Type a new name in a seat and
   press Enter: the player is added and seated. Fill all four seats (reuse a name from the
   chips for one). Leave one team name blank: its placeholder shows the players' names.
   Start game is disabled until every seat is filled. Also try "＋ Add a team" and a team's
   Players stepper (uneven teams), then go back to "2 teams of 2". Typing part of an existing
   name and pressing Enter seats that player instead of creating a new one.
3. **Scoreboard:** both teams at 0, "Score round 1", 5 decks, meld minimum 50.
4. **Score round 1:** the books to add are a fanned row of playing cards, and hovering one
   lifts it. For team 1 add K, 8, Wild, 5 and 7 books; give the 8 two 2s; give the
   Wild book 5 twos and 2 jokers. Each book shows its type and value as you go. Tick
   "Went out" for team 1, then for team 2: only team 2 stays ticked. Untick it. Tick
   "Went out" for team 2 with no books: a message says what it is missing and Save is
   disabled. Untick it and tick it for team 1 again. With 5 decks there are 20 Kings: give
   team 2 two clean King books (21 Kings with team 1's): each King book says "too many
   Kings" and Save is disabled. Remove one of them.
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
    Restore. Stats list finished games only (item 25 covers the tables).
16. **Rules:** every rule set has Edit and Duplicate; only custom ones have Delete….
    Duplicate Hand, Knee & Foot: the copy opens in the editor. Clear the name: "the rule set
    needs a name" appears under Name and Save is disabled. Make round 2 optional: a message
    appears under Rounds. Remove the 5s book type: its special rank and requirement go with
    it. Change a bonus to a negative number by typing "-" first. Cancel asks before
    discarding. Save, then start a New Game: the copy is offered. Delete it from Rules
    ("Delete…" asks first); games played with it still open.
17. **Themes:** Midnight felt (gold), Ocean (blue) and Daylight (light, cream) are listed
    as "Built in", with no Delete. Use Daylight: the whole app turns light, and dropdown lists
    and scrollbars are light too. Then save this as `harbor.css` and upload it with "Upload a
    theme…": `/* @name Harbor */ :root { --bg: #1b1d2a; --bg-elevated: #262a3b; --accent: #e07a5f; }`.
    Its preview shows coral. "Use" switches the whole app at once and survives a restart.
    Upload a file containing `@import url("https://example.com/x.css");`: it is refused with
    a message. "Reset to Midnight felt" switches back. Delete Harbor while it is in use: the
    app returns to Midnight felt. With Ocean in use, "Start a theme file…" (under "Make your
    own theme") opens a save dialog; the saved file lists every token with Ocean's blues, and
    uploading it unchanged adds "My theme", which looks like Ocean.
18. **Settings:** the theme menu switches themes too. "Open data folder" opens the folder in
    the system's file browser, and it holds `games/`, `presets/`, `themes/` and `roster.json`.
    The folder is called `Meldfelt`; on a machine that had the old `HandKneeFoot` folder (and
    no `Meldfelt` one), the first launch without `MELDFELT_DATA_DIR` moves it there, prints
    "meldfelt: moved the data folder …", and the old games are still there.
19. Quit, then run with `--reset-theme`: the app still starts in Midnight felt.
20. **Menus:** macOS shows Meldfelt / File / Edit / Window; Windows and Linux show
    File / Help inside the window. On macOS the first menu has "About Meldfelt" and
    "Quit Meldfelt", and the Window menu lists the open windows. File › Export Game…
    is greyed out on Home and enabled on a game's scoreboard. ⌘, (Ctrl+, elsewhere) opens
    Settings, but does nothing while scoring a round, editing rules, or with the import
    prompt open (menu Import, Export and Settings are ignored then too). Copy and paste work
    in a score field (⌘C/⌘V on macOS, Ctrl+C/Ctrl+V elsewhere). About shows the name and
    version. Linux: Ctrl+Q quits. Windows: File › Exit quits.
21. **Export and import:** on a game's scoreboard, ⌘E saves "Team vs Team – date.meldfelt". On
    another machine (or with another `MELDFELT_DATA_DIR`), File › Import Game… opens it: the
    scoreboard appears, with a toast naming any players added. Import it again: "Already up
    to date". Score a round there, export, and import back on the first machine: the prompt
    compares both copies; "Keep both" is highlighted and Enter chooses it, adding a second
    game in History; "Replace yours" takes theirs; "Cancel" changes nothing. Choosing Import
    while scoring a round or editing rules shows "Finish or cancel what you're editing, then
    import a game." before any file picker opens. A random `.json` file is refused as "isn't
    a Meldfelt game file". An old `.hkf` export renamed to `.meldfelt` imports.
22. **Mac package:** `scripts/package-macos.sh` builds `target/macos/Meldfelt-<version>.dmg`.
    Open it, drag the app to Applications, right-click → Open the first time. The icon shows
    in Finder, the Dock and ⌘-Tab, and the app is called Meldfelt. Double-clicking a
    `.meldfelt` file (also `.MELDFELT`) opens it in the app, whether or not it was already
    running.
23. **Edit a built-in:** Rules › Hand & Foot › Edit: the name can't be changed, there's no
    Delete and no "Reset to default" yet. Set "Going out bonus" to 150 and save: Rules tags it
    "Built in · edited". New Game offers Hand & Foot; score a round where a team goes out:
    "Went out (+150)". Back in the editor, "Reset to default" asks "Reset Hand & Foot to the
    app's rules? Your changes to it are lost."; "Keep my changes" cancels, "Reset" puts the
    bonus back to 100 and Rules shows plain "Built in". The game just played still has +150
    (it keeps its own copy of the rules).
24. **Black 3s and going down first:** start a Hand & Foot game. Score Round shows "Went down
    first (+100)" and "Black 3s melded going out" with None · 3 (+100) · 4 (+200) and the hint
    about card points. Pick 3 for a team that didn't go out: "only the team that goes out can
    meld black 3s" appears under the control (only there) and Save is disabled. Add a clean
    book and tick "Went out" for that team: "needs: Dirty book". Add a dirty book: Save is
    enabled and the column shows "Black 3s +115". Save: the summary card says "Black 3s +115",
    and on the scoreboard hovering that round's cell says "Includes black 3s +115". Duplicate
    Hand & Foot, set both black-3 bonuses and the going-down-first bonus to 0, and start a game
    with the copy: no black-3 control, and "Went down first" with no bonus.
25. **Stats tables:** with finished games of both types (more of one), Players & Stats opens
    on the most-played type. The player table has Total, Avg game, Avg round, Went out, Down
    first and one column per book type (5s and 7s for Hand, Knee & Foot); "Teams" below lists
    each pair once even if they used different team names. "All games" shows a single Books
    column instead. The choice stays while moving around the app and resets on restart.
    Narrow the window: both tables scroll sideways.
