// Numbers, sizes and dates as people read them in each language.

const UNITS = ["B", "KB", "MB", "GB", "TB"] as const;

/** A size as the Explorer shows it: 1 KB is 1024 bytes. */
export function formatBytes(bytes: number, locale: string): string {
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit > 0 && value < 10 ? 1 : 0;
  const number = new Intl.NumberFormat(locale, {
    maximumFractionDigits: digits,
  }).format(value);
  return `${number} ${UNITS[unit] ?? "B"}`;
}

export function formatCount(count: number, locale: string): string {
  return new Intl.NumberFormat(locale).format(count);
}

/** «12 de agosto de 2023». */
export function formatDate(millis: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(millis);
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
