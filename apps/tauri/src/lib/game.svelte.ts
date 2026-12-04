// A game screen's state (Dioxus `screens/mod.rs` `GameHandle` and
// `ConflictResolver`): the loaded game, its revision and view (or why it
// couldn't load), and a save waiting on the conflict dialog.

import { api, errorMessage, isCommandError } from "./api";
import type { Game } from "./bindings/Game";
import type { GameChange } from "./bindings/GameChange";
import type { GameId } from "./bindings/GameId";
import type { GameView } from "./bindings/GameView";
import type { Loaded } from "./bindings/Loaded";
import type { Revision } from "./bindings/Revision";
import { navigate } from "./router.svelte";
import { error, info } from "./toasts.svelte";

export type Pending = { kind: "changed" | "deleted"; game: Game };

export class GameHandle {
  readonly id: GameId;
  game = $state<Game | null>(null);
  revision = $state<Revision>(null);
  view = $state<GameView | null>(null);
  /** Why it couldn't load. */
  error = $state<string | null>(null);
  /** A save waiting on the dialog. */
  pending = $state<Pending | null>(null);

  constructor(id: GameId) {
    this.id = id;
  }

  /** Fetch the view, then set game, revision and view together. */
  async #take(loaded: Loaded<Game>): Promise<void> {
    const view = await api.gameView(loaded.value);
    this.game = loaded.value;
    this.revision = loaded.revision;
    this.view = view;
  }

  async load(): Promise<void> {
    try {
      await this.#take(await api.loadGame(this.id));
      this.error = null;
    } catch (e) {
      this.error = errorMessage(e);
    }
  }

  /** true if saved; otherwise a toast or `pending` explains why. */
  async apply(change: GameChange): Promise<boolean> {
    if (this.game === null) return false;
    try {
      const loaded = await api.changeGame($state.snapshot(this.game), this.revision, $state.snapshot(change));
      await this.#take(loaded);
      return true;
    } catch (e) {
      if (isCommandError(e) && (e.kind === "conflict" || e.kind === "deleted")) {
        const details = e.details;
        if (details !== null && "pending" in details) {
          this.pending = { kind: e.kind === "conflict" ? "changed" : "deleted", game: details.pending };
          return false;
        }
      }
      error(errorMessage(e));
      return false;
    }
  }

  /** "Reload theirs" (changed) or "Discard" (deleted: navigates Home). */
  async theirs(): Promise<void> {
    const pending = this.pending;
    this.pending = null;
    if (pending === null) return;
    if (pending.kind === "deleted") {
      navigate({ name: "home" });
      return;
    }
    try {
      await this.#take(await api.loadGame(this.id));
      info("Reloaded the saved version.");
    } catch (e) {
      error(errorMessage(e));
    }
  }

  /** "Overwrite with mine" / "Keep it"; true if our version was saved. */
  async mine(): Promise<boolean> {
    const pending = this.pending;
    this.pending = null;
    if (pending === null) return false;
    try {
      await this.#take(await api.overwriteGame($state.snapshot(pending.game)));
      return true;
    } catch (e) {
      error(errorMessage(e));
      return false;
    }
  }
}
