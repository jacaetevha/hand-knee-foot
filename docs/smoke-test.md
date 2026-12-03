# Manual smoke test

Run on macOS, Linux and Windows before a release, with a throwaway data folder:
`HKF_DATA_DIR=<empty folder> cargo run -p hkf-dioxus` (on Windows PowerShell:
`$env:HKF_DATA_DIR="C:\temp\hkf"; cargo run -p hkf-dioxus`).

## Dioxus app

0. `cargo run -p hkf-dioxus --example live_check` prints `LIVE_CHECK ok`. If it hangs or the
   app window is blank, open the webview's devtools (right-click → Inspect, in debug builds)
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
13. Quit, then run with `--reset-theme`: the app still starts in Midnight felt.
