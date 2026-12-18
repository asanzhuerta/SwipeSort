import { describe, expect, it } from "vitest";
import { Refused } from "./api";
import type { CardView } from "./bindings/CardView";
import type { State } from "./bindings/State";
import { Deck, type DeckApi } from "./deck.svelte";

function card(id: number): CardView {
  return {
    id,
    kind: "file",
    project: null,
    group: null,
    name: `card-${id}.txt`,
    extension: "txt",
    category: "text",
    location: "",
    folder: "D:\\Ejemplo",
    bytes: 1,
    files: 1,
    folders: 0,
    modified: 0,
    created: 0,
    changed: 0,
    preview: "text",
    hints: [],
    cautions: [],
    suggestion: null,
    moveLock: null,
    outLock: null,
    confirmOut: false,
    canEnter: false,
    canOpen: true,
  };
}

const state: State = { progress: null, batch: { decided: 0, size: 100 } };

/** A deck of `total` cards that deals them in order. */
function fakeApi(
  total: number,
  refuse = false,
): DeckApi & { decided: number[] } {
  let next = 1;
  const decided: number[] = [];
  const deal = async (count: number) => {
    const dealt: CardView[] = [];
    while (dealt.length < count && next <= total) dealt.push(card(next++));
    return dealt;
  };
  return {
    decided,
    deal,
    decide: async (id) => {
      if (refuse) {
        throw new Refused({
          code: "needsConfirmation",
          detail: "",
          lock: null,
          zone: null,
          setting: null,
        });
      }
      decided.push(id);
      return state;
    },
    undo: async () => ({ card: card(decided.pop() ?? 0), state }),
    enter: async () => state,
    leave: async () => state,
    setFilters: async () => state,
    reshuffle: async () => null,
    sessionState: async () => state,
  };
}

const ids = (deck: Deck) => deck.cards.map((card) => card.id);

describe("the deck", () => {
  it("keeps three cards ready", async () => {
    const deck = new Deck(fakeApi(10));
    await deck.refill();
    expect(ids(deck)).toEqual([1, 2, 3]);
  });

  it("shows the next card at once and deals one more behind", async () => {
    const requests = fakeApi(10);
    const deck = new Deck(requests);
    await deck.refill();
    const decision = deck.decide(card(1), { kind: "keep" });
    expect(ids(deck)).toEqual([2, 3]);
    await decision;
    expect(ids(deck)).toEqual([2, 3, 4]);
    expect(requests.decided).toEqual([1]);
  });

  it("puts a refused card back on top", async () => {
    const deck = new Deck(fakeApi(10, true));
    await deck.refill();
    await expect(deck.decide(card(1), { kind: "keep" })).rejects.toBeInstanceOf(
      Refused,
    );
    expect(ids(deck)).toEqual([1, 2, 3]);
  });

  it("brings back an undone card first", async () => {
    const deck = new Deck(fakeApi(10));
    await deck.refill();
    await deck.decide(card(1), { kind: "later" });
    expect(await deck.undo()).toBe(true);
    expect(ids(deck)).toEqual([1, 2, 3, 4]);
  });

  it("deals again after entering a folder", async () => {
    const deck = new Deck(fakeApi(10));
    await deck.refill();
    await deck.enter(card(1));
    expect(ids(deck)).toEqual([4, 5, 6]);
  });
});
