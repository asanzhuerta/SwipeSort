// Numbers, sizes and dates as people read them in each language.

const UNITS = ["KB", "MB", "GB", "TB"] as const;
const SIGNIFICANT = 3;

/**
 * A size as the Explorer shows it: 1 KB is 1024 bytes, with three significant
 * digits that are cut, not rounded, so «10,9 MB» is never more than the file.
 */
export function formatBytes(bytes: number, locale: string): string {
  const whole = Math.max(0, Math.floor(bytes));
  if (whole < 1024) return `${formatCount(whole, locale)} bytes`;
  let value = whole / 1024;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = Math.max(0, SIGNIFICANT - String(Math.floor(value)).length);
  const scale = 10 ** digits;
  const cut = Math.floor(value * scale) / scale;
  const number = new Intl.NumberFormat(locale, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(cut);
  return `${number} ${UNITS[unit]}`;
}

export function formatCount(count: number, locale: string): string {
  return new Intl.NumberFormat(locale).format(count);
}

/** «0:07», «8:00» or «1:02:03», for what has been played of a song. */
export function formatClock(seconds: number): string {
  const whole = Number.isFinite(seconds) ? Math.max(0, Math.floor(seconds)) : 0;
  const hours = Math.floor(whole / 3600);
  const minutes = Math.floor((whole % 3600) / 60);
  const rest = String(whole % 60).padStart(2, "0");
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}`
    : `${minutes}:${rest}`;
}

/** «12 de agosto de 2023». */
export function formatDate(millis: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(millis);
}

/** The calendar time from one moment to a later one. */
export interface Elapsed {
  years: number;
  /** Months besides the years. */
  months: number;
  /** Calendar days: 0 is the same day, 1 is the day before. */
  days: number;
}

const DAY_MILLIS = 24 * 60 * 60 * 1000;

export function elapsed(from: number, to: number): Elapsed {
  const start = new Date(from);
  const end = new Date(to);
  let months =
    (end.getFullYear() - start.getFullYear()) * 12 +
    end.getMonth() -
    start.getMonth();
  if (end.getDate() < start.getDate()) months -= 1;
  months = Math.max(0, months);
  const midnight = (date: Date) =>
    new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  const days = Math.max(
    0,
    Math.round((midnight(end) - midnight(start)) / DAY_MILLIS),
  );
  return { years: Math.floor(months / 12), months: months % 12, days };
}

/** «12 ago 2023, 20:41». */
export function formatMoment(millis: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(millis);
}

/** «marzo de 2023», from a month counted from 1. */
export function formatMonth(
  year: number,
  month: number,
  locale: string,
): string {
  return new Intl.DateTimeFormat(locale, {
    month: "long",
    year: "numeric",
  }).format(new Date(year, month - 1, 1));
}

/** Megabytes written by the user, as bytes. Empty or invalid: no limit. */
export function megabytes(text: string): number | null {
  const value = Number(text.trim().replace(",", "."));
  return text.trim() === "" || !Number.isFinite(value) || value < 0
    ? null
    : Math.round(value * 1024 * 1024);
}

/** «pdf, .WAV jpg» → ["pdf", "wav", "jpg"]. */
export function extensions(text: string): string[] {
  const found = text
    .split(/[\s,;]+/)
    .map((part) => part.trim().replace(/^\.+/, "").toLowerCase())
    .filter((part) => part !== "");
  return [...new Set(found)];
}
