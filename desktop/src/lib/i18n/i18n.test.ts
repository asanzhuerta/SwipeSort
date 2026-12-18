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
  expect(en.applied.text(1, 1024, 0)).toBe("1 thing to review (1.00 KB).");
  expect(es.applied.text(0, 0, 0)).toBe(
    "No hacía falta cambiar nada en el disco.",
  );
});

it("writes sizes as each language does", () => {
  expect(es.summary.toReview(4.5 * 1024 * 1024)).toBe("A revisión: 4,50 MB");
  expect(en.summary.toReview(4.5 * 1024 * 1024)).toBe("To review: 4.50 MB");
});

describe("dates in the hints", () => {
  const now = new Date(2026, 11, 18, 19, 0).getTime();
  const at = (year: number, month: number, day: number) =>
    new Date(year, month - 1, day, 10, 0).getTime();

  it("say how long ago, in whole days, months and years", () => {
    expect(es.hint({ kind: "recent", since: at(2026, 12, 18) }, now)).toBe(
      "Editado hoy",
    );
    expect(es.hint({ kind: "recent", since: at(2026, 12, 15) }, now)).toBe(
      "Editado hace 3 días",
    );
    expect(es.hint({ kind: "untouched", since: at(2025, 10, 2) }, now)).toBe(
      "Sin cambios desde hace 1 año y 2 meses",
    );
    expect(en.hint({ kind: "untouched", since: at(2024, 12, 1) }, now)).toBe(
      "Not changed since 2 years ago",
    );
  });

  it("say when a file arrived, and from where", () => {
    const downloaded = {
      kind: "downloaded" as const,
      from: "example.org",
      at: at(2026, 3, 3),
    };
    expect(es.hint(downloaded, now)).toBe(
      "Descargado de example.org el 3 de marzo de 2026 (hace 9 meses)",
    );
    expect(en.hint({ ...downloaded, from: null, at: now }, now)).toBe(
      "Downloaded from the internet today",
    );
    expect(es.hint({ kind: "arrived", at: at(2026, 12, 17) }, now)).toBe(
      "Está en este PC desde ayer",
    );
    expect(en.hint({ kind: "arrived", at: at(2026, 3, 3) }, now)).toBe(
      "On this computer since 3 March 2026 (9 months ago)",
    );
  });

  it("count the files around by their kind", () => {
    const neighbours = {
      kind: "neighbours" as const,
      count: 7,
      category: "audio" as const,
    };
    expect(es.hint(neighbours)).toBe("En esta carpeta hay 7 audios más");
    expect(en.hint(neighbours)).toBe("7 more audio files in this folder");
  });
});
