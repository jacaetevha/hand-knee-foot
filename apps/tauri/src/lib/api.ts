// One typed wrapper per backend command. Every command rejects with a
// `CommandError` (`{ kind, message, details }`); `errorMessage` reads any
// rejection as the text to show.

import { invoke } from "@tauri-apps/api/core";
import type { ActiveTheme } from "./bindings/ActiveTheme";
import type { CardCounts } from "./bindings/CardCounts";
import type { CardValues } from "./bindings/CardValues";
import type { CommandError } from "./bindings/CommandError";
import type { Game } from "./bindings/Game";
import type { GameChange } from "./bindings/GameChange";
import type { GameId } from "./bindings/GameId";
import type { GameView } from "./bindings/GameView";
import type { HistoryList } from "./bindings/HistoryList";
import type { Home } from "./bindings/Home";
import type { Loaded } from "./bindings/Loaded";
import type { NewTeam } from "./bindings/NewTeam";
import type { PlayerAdded } from "./bindings/PlayerAdded";
import type { PresetId } from "./bindings/PresetId";
import type { Presets } from "./bindings/Presets";
import type { Revision } from "./bindings/Revision";
import type { Roster } from "./bindings/Roster";
import type { RosterChange } from "./bindings/RosterChange";
import type { RoundEntry } from "./bindings/RoundEntry";
import type { RoundPreview } from "./bindings/RoundPreview";
import type { RuleSet } from "./bindings/RuleSet";
import type { RulesList } from "./bindings/RulesList";
import type { RulesProblem } from "./bindings/RulesProblem";
import type { SettingsInfo } from "./bindings/SettingsInfo";
import type { Startup } from "./bindings/Startup";
import type { StatsTable } from "./bindings/StatsTable";
import type { TeamId } from "./bindings/TeamId";
import type { ThemeList } from "./bindings/ThemeList";
import type { ThemeMeta } from "./bindings/ThemeMeta";

export function isCommandError(e: unknown): e is CommandError {
  return (
    typeof e === "object" &&
    e !== null &&
    typeof (e as CommandError).kind === "string" &&
    typeof (e as CommandError).message === "string" &&
    "details" in e
  );
}

/** The text to show for a failed command (or anything else thrown). */
export function errorMessage(e: unknown): string {
  if (isCommandError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}

export const api = {
  startup: () => invoke<Startup>("startup"),
  home: () => invoke<Home>("home"),
  listPresets: () => invoke<Presets>("list_presets"),
  startGame: (rules: RuleSet, teams: NewTeam[]) => invoke<Loaded<Game>>("start_game", { rules, teams }),
  loadGame: (id: GameId) => invoke<Loaded<Game>>("load_game", { id }),
  gameView: (game: Game) => invoke<GameView>("game_view", { game }),
  changeGame: (game: Game, revision: Revision, change: GameChange) =>
    invoke<Loaded<Game>>("change_game", { game, revision, change }),
  overwriteGame: (game: Game) => invoke<Loaded<Game>>("overwrite_game", { game }),
  previewRound: (rules: RuleSet, teams: TeamId[], entries: RoundEntry[]) =>
    invoke<RoundPreview>("preview_round", { rules, teams, entries }),
  countPoints: (values: CardValues, piles: CardCounts[]) => invoke<number>("count_points", { values, piles }),
  roster: () => invoke<Roster>("roster"),
  findOrAddPlayer: (name: string) => invoke<PlayerAdded>("find_or_add_player", { name }),
  history: () => invoke<HistoryList>("history"),
  deleteGame: (id: GameId) => invoke<null>("delete_game", { id }),
  stats: (filter: string | null) => invoke<StatsTable>("stats", { filter }),
  changeRoster: (change: RosterChange) => invoke<Roster>("change_roster", { change }),
  rulesList: () => invoke<RulesList>("rules_list"),
  duplicatePreset: (rules: RuleSet) => invoke<RuleSet>("duplicate_preset", { rules }),
  deletePreset: (id: PresetId) => invoke<null>("delete_preset", { id }),
  loadPreset: (id: PresetId) => invoke<Loaded<RuleSet>>("load_preset", { id }),
  savePreset: (rules: RuleSet, expected: Revision) => invoke<Loaded<RuleSet>>("save_preset", { rules, expected }),
  savePresetOverwrite: (rules: RuleSet) => invoke<Loaded<RuleSet>>("save_preset_overwrite", { rules }),
  checkRules: (rules: RuleSet) => invoke<RulesProblem[]>("check_rules", { rules }),
  themes: () => invoke<ThemeList>("themes"),
  switchTheme: (slug: string) => invoke<ActiveTheme>("switch_theme", { slug }),
  uploadTheme: () => invoke<ThemeMeta | null>("upload_theme"),
  deleteTheme: (slug: string) => invoke<ActiveTheme>("delete_theme", { slug }),
  settings: () => invoke<SettingsInfo>("settings"),
  openDataFolder: () => invoke<null>("open_data_folder"),
};
