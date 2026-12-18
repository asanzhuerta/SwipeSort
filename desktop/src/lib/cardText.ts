// What is always visible on a card (section 4 of the specification): what it
// is, its name, its size, its folder and when it last changed.
import type { CardView } from "./bindings/CardView";
import { formatBytes, formatDate, formatMonth } from "./format";
import type { Words } from "./i18n/en";

export function kindOf(card: CardView, t: Words): string {
  switch (card.kind) {
    case "group":
      return t.card.groupKind;
    case "project":
      return (card.project && t.card.projects[card.project]) ?? t.card.folder;
    case "folder":
      return t.card.folder;
    case "link":
      return t.card.link;
    case "file":
      return t.card.category(card.category);
  }
}

export function titleOf(card: CardView, t: Words): string {
  if (!card.group) return card.name;
  return t.card.group(
    card.group.count,
    formatMonth(card.group.year, card.group.month, t.locale),
  );
}

/** «4,1 MB · 12 de agosto de 2023 · en Fotos». */
export function metaOf(card: CardView, t: Words): string {
  const parts = [formatBytes(card.bytes, t.locale)];
  if (card.kind !== "file") parts.push(t.card.files(card.files));
  if (card.changed > 0) parts.push(formatDate(card.changed, t.locale));
  parts.push(card.location ? t.card.in(card.location) : t.card.top);
  return parts.join(" · ");
}
