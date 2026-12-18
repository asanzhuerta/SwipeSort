import { describe, expect, it } from "vitest";
import type { Keys } from "./bindings/Keys";
import { actionOf, canBeUsed, directionOf } from "./keys";

const keys: Keys = {
  keep: "ArrowRight",
  out: "ArrowLeft",
  move: "ArrowUp",
  later: "ArrowDown",
  choose: "m",
  undo: "z",
  info: "i",
  open: "o",
  explorer: "e",
  enter: "Enter",
  play: " ",
  rename: "r",
};

describe("keys", () => {
  it("find the action the user gave them", () => {
    expect(actionOf("ArrowLeft", keys)).toBe("out");
    expect(actionOf(" ", keys)).toBe("play");
    expect(actionOf("q", keys)).toBeNull();
  });

  it("are the same with Shift", () => {
    expect(actionOf("Z", keys)).toBe("undo");
    expect(actionOf("M", { ...keys, choose: "M" })).toBe("choose");
  });

  it("that move the focus cannot be taken", () => {
    expect(canBeUsed("Tab")).toBe(false);
    expect(canBeUsed("Escape")).toBe(false);
    expect(canBeUsed("x")).toBe(true);
  });
});

describe("a swipe", () => {
  it("counts only when the card went far enough", () => {
    expect(directionOf(40, -30)).toBeNull();
  });

  it("goes where the card went the most", () => {
    expect(directionOf(120, 30)).toBe("keep");
    expect(directionOf(-120, 30)).toBe("out");
    expect(directionOf(40, -150)).toBe("move");
    expect(directionOf(-40, 150)).toBe("later");
  });

  it("leans before it counts", () => {
    expect(directionOf(-40, 10, 12)).toBe("out");
  });
});
