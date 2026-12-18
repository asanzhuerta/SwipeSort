// What is always visible on a card (section 4 of the specification): what it
// is, its name, its size, its folder, when it last changed and why it would
// go where it is proposed.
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

/**
 * «4,09 MB · modificado el 12 de agosto de 2023 · en Descargas\Fotos». The
 * folder is named from `place`, the folder of the session.
 */
export function metaOf(card: CardView, t: Words, place = ""): string {
  const parts = [formatBytes(card.bytes, t.locale)];
  if (card.kind !== "file") parts.push(t.card.files(card.files));
  if (card.changed > 0) {
    const date = formatDate(card.changed, t.locale);
    parts.push(
      card.kind === "file" ? t.card.modified(date) : t.card.changed(date),
    );
  }
  const where = [place, card.location].filter((part) => part !== "");
  parts.push(where.length > 0 ? t.card.in(where.join("\\")) : t.card.top);
  return parts.join(" · ");
}

/** Why a folder is proposed, and how sure it is. */
export function proposalOf(card: CardView, t: Words): string | null {
  const proposal = card.suggestion;
  if (!proposal) return null;
  return `${t.reason(proposal.reason)} · ${t.confidence[proposal.confidence]}`;
}
