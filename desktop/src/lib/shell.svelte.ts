// Which screen is shown, and what the start screen knows.
import { api } from "./api";
import type { ApplyOutcome } from "./bindings/ApplyOutcome";
import type { Counts } from "./bindings/Counts";
import type { Failure } from "./bindings/Failure";
import type { Settings } from "./bindings/Settings";
import type { Welcome } from "./bindings/Welcome";
import { Deck } from "./deck.svelte";
import { i18n } from "./i18n/index.svelte";

export type Screen =
  | { name: "opening" }
  | { name: "broken"; failure: Failure }
  | { name: "start" }
  | { name: "deck" }
  | { name: "summary" }
  | { name: "applied"; outcome: ApplyOutcome }
  | { name: "review" }
  | { name: "history" }
  | { name: "settings" }
  | { name: "ended"; counts: Counts | null };

class Shell {
  screen = $state<Screen>({ name: "opening" });
  welcome = $state<Welcome | null>(null);
  readonly deck = new Deck();

  /** Whether a session is open, to offer going back to its cards. */
  get inSession(): boolean {
    return this.deck.state?.progress != null;
  }

  get settings(): Settings | null {
    return this.welcome?.settings ?? null;
  }

  go(screen: Screen) {
    this.screen = screen;
    window.scrollTo(0, 0);
  }

  /** Looks at the places, the review and the batch again, and shows the start. */
  async home() {
    await this.refresh();
    this.go({ name: "start" });
  }

  async refresh() {
    this.welcome = await api.welcome();
    i18n.use(this.welcome.settings.language);
  }

  /** Back to the cards of the session, dealt again. */
  async cards() {
    this.go({ name: "deck" });
    await this.deck.reopen();
  }
}

export const shell = new Shell();
