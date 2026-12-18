import { describe, expect, it } from "vitest";
import type { ZoneName } from "../bindings/ZoneName";
import { PLAIN, parseProblem } from "../problems";
import { en } from "./en";
import { es } from "./es";

const ZONES: ZoneName[] = [
  "windows",
  "programs",
  "programData",
  "programDocuments",
  "cloud",
  "userFolder",
  "diskSystem",
  "review",
  "userChoice",
];

describe.each([
  ["es", es],
  ["en", en],
])("%s", (_, words) => {
  it("explains every reason the engine gives", () => {
    for (const name of PLAIN) {
      expect(words.problem(parseProblem(name))).not.toBe(name);
    }
    for (const zone of ZONES) {
      expect(words.zone(zone)).not.toBe("");
    }
  });
});

it("says one and many differently", () => {
  expect(es.review.recycled(1)).toBe("1 cosa enviada a la Papelera.");
  expect(es.review.recycled(2)).toBe("2 cosas enviadas a la Papelera.");
  expect(en.review.recycled(1)).toBe("1 thing sent to the Recycle Bin.");
});

it("tells only what a batch did", () => {
  expect(es.applied.text(0, 0, 7)).toBe("7 cosas movidas.");
  expect(en.applied.text(1, 1024, 0)).toBe("1 thing to review (1 KB).");
  expect(es.applied.text(0, 0, 0)).toBe(
    "No hacía falta cambiar nada en el disco.",
  );
});

it("writes sizes as each language does", () => {
  expect(es.summary.toReview(4.5 * 1024 * 1024)).toBe("A revisión: 4,5 MB");
  expect(en.summary.toReview(4.5 * 1024 * 1024)).toBe("To review: 4.5 MB");
});
