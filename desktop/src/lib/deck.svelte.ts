// The cards on the table. Requests go to SwipeSort one after another, so that
// an answer never arrives in the middle of another one.
import { api } from "./api";
import type { CardView } from "./bindings/CardView";
import type { Filters } from "./bindings/Filters";
import type { State } from "./bindings/State";
import type { Verdict } from "./bindings/Verdict";

/** How many cards the window keeps ready: the one on top and two behind it. */
export const TABLE = 3;

export type DeckApi = Pick<
  typeof api,
  | "deal"
  | "decide"
  | "undo"
  | "enter"
  | "leave"
  | "setFilters"
  | "reshuffle"
  | "sessionState"
>;

/** `front` first, then those of `back` that are not in it. */
function merge(front: CardView[], back: CardView[]): CardView[] {
  const ids = new Set(front.map((card) => card.id));
  return [...front, ...back.filter((card) => !ids.has(card.id))];
}

export class Deck {
  cards = $state<CardView[]>([]);
  state = $state<State | null>(null);
  #api: DeckApi;
  #queue: Promise<unknown> = Promise.resolve();

  constructor(requests: DeckApi = api) {
    this.#api = requests;
  }

  get top(): CardView | undefined {
    return this.cards[0];
  }

  /** A new session, or one resumed: nothing of the last one stays on the table. */
  start(open: () => Promise<State>): Promise<void> {
    return this.#serial(async () => {
      this.state = await open();
      this.cards = [];
      await this.#fill();
    });
  }

  /** The session is over: the table is cleared. */
  close() {
    this.state = null;
    this.cards = [];
  }

  /** Asks for cards until the table is full, and for how the session goes. */
  refill(): Promise<void> {
    return this.#serial(() => this.#fill());
  }

  /** The table is dealt again: after another screen, the cards may have changed. */
  reopen(): Promise<void> {
    return this.#again(() => this.#api.reshuffle());
  }

  /**
   * The card leaves the table at once, so the next one shows without waiting.
   * If SwipeSort refuses the decision, the card comes back on top.
   */
  decide(card: CardView, verdict: Verdict): Promise<void> {
    this.cards = this.cards.filter((kept) => kept.id !== card.id);
    return this.#serial(async () => {
      try {
        this.state = await this.#api.decide(card.id, verdict);
      } catch (error) {
        this.cards = merge([card], this.cards);
        throw error;
      }
      await this.#fill();
    });
  }

  /** Takes back the last decision. `false` if there was none in this session. */
  undo(): Promise<boolean> {
    return this.#serial(async () => {
      const undone = await this.#api.undo();
      this.state = undone.state;
      if (undone.card) this.cards = merge([undone.card], this.cards);
      return undone.card !== null;
    });
  }

  enter(card: CardView): Promise<void> {
    return this.#again(() => this.#api.enter(card.id));
  }

  leave(): Promise<void> {
    return this.#again(() => this.#api.leave());
  }

  filter(filters: Filters): Promise<void> {
    return this.#again(() => this.#api.setFilters(filters));
  }

  /** Lets go of the cards after `change`, which gives them back to the deck. */
  #again(change: () => Promise<unknown>): Promise<void> {
    return this.#serial(async () => {
      await change();
      this.cards = [];
      await this.#fill();
    });
  }

  async #fill() {
    const missing = TABLE - this.cards.length;
    if (missing > 0)
      this.cards = merge(this.cards, await this.#api.deal(missing));
    this.state = await this.#api.sessionState();
  }

  #serial<T>(work: () => Promise<T>): Promise<T> {
    const next = this.#queue.then(work);
    this.#queue = next.catch(() => undefined);
    return next;
  }
}
