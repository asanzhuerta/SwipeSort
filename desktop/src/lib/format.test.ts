import { describe, expect, it } from "vitest";
import {
  elapsed,
  extensions,
  formatClock,
  formatBytes,
  formatMonth,
  megabytes,
} from "./format";

describe("sizes", () => {
  it("are written as the Explorer writes them", () => {
    expect(formatBytes(0, "en-GB")).toBe("0 bytes");
    expect(formatBytes(1023, "en-GB")).toBe("1,023 bytes");
    expect(formatBytes(1536, "en-GB")).toBe("1.50 KB");
    expect(formatBytes(37241, "en-GB")).toBe("36.3 KB");
    expect(formatBytes(64 * 1024 * 1024, "en-GB")).toBe("64.0 MB");
    expect(formatBytes(1.5 * 1024 ** 3, "en-GB")).toBe("1.50 GB");
  });

  it("never show more than there is", () => {
    // 10.99 MB is shown as 10.9, as the Explorer does.
    expect(formatBytes(11521297, "es-ES")).toBe("10,9 MB");
    expect(formatBytes(1024 * 1024 - 1, "es-ES")).toBe("1023 KB");
  });

  it("write decimals as each language does", () => {
    expect(formatBytes(4.5 * 1024 * 1024, "es-ES")).toBe("4,50 MB");
  });
});

it("tells how much of a song has played", () => {
  expect(formatClock(7.9)).toBe("0:07");
  expect(formatClock(480)).toBe("8:00");
  expect(formatClock(3723)).toBe("1:02:03");
  expect(formatClock(Number.NaN)).toBe("0:00");
});

describe("time between two moments", () => {
  const at = (year: number, month: number, day: number, hour = 12) =>
    new Date(year, month - 1, day, hour).getTime();

  it("counts calendar days, so last night is yesterday", () => {
    expect(elapsed(at(2026, 12, 18, 9), at(2026, 12, 18, 20)).days).toBe(0);
    expect(elapsed(at(2026, 12, 17, 23), at(2026, 12, 18, 1)).days).toBe(1);
  });

  it("counts whole months and years", () => {
    expect(elapsed(at(2025, 10, 31), at(2026, 12, 18))).toEqual({
      years: 1,
      months: 1,
      days: 413,
    });
    expect(elapsed(at(2026, 11, 18), at(2026, 12, 18)).months).toBe(1);
    expect(elapsed(at(2026, 11, 19), at(2026, 12, 18)).months).toBe(0);
  });
});

describe("what the user writes", () => {
  it("turns megabytes into bytes, and nothing into no limit", () => {
    expect(megabytes("1,5")).toBe(1572864);
    expect(megabytes(" ")).toBeNull();
    expect(megabytes("abc")).toBeNull();
    expect(megabytes("-3")).toBeNull();
  });

  it("reads extensions however they are written", () => {
    expect(extensions(" .PDF, wav;;jpg pdf ")).toEqual(["pdf", "wav", "jpg"]);
    expect(extensions("")).toEqual([]);
  });
});

it("names a month in each language", () => {
  expect(formatMonth(2023, 3, "es-ES")).toBe("marzo de 2023");
  expect(formatMonth(2023, 3, "en-GB")).toBe("March 2023");
});
