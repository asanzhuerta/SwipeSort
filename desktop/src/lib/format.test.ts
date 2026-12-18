import { describe, expect, it } from "vitest";
import { extensions, formatBytes, formatMonth, megabytes } from "./format";

describe("sizes", () => {
  it("use the units of the Explorer", () => {
    expect(formatBytes(0, "en-GB")).toBe("0 B");
    expect(formatBytes(1023, "en-GB")).toBe("1,023 B");
    expect(formatBytes(1536, "en-GB")).toBe("1.5 KB");
    expect(formatBytes(64 * 1024 * 1024, "en-GB")).toBe("64 MB");
  });

  it("write decimals as each language does", () => {
    expect(formatBytes(4.3 * 1024 * 1024, "es-ES")).toBe("4,3 MB");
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
