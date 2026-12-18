// The keys of the deck (RF-03) and the directions of a swipe.
import type { ChoiceName } from "./bindings/ChoiceName";
import type { Keys } from "./bindings/Keys";

export type Action = keyof Keys;

export const ACTIONS: readonly Action[] = [
  "keep",
  "out",
  "move",
  "later",
  "choose",
  "undo",
  "info",
  "open",
  "explorer",
  "enter",
  "play",
  "rename",
];

/** Letters are the same with or without Shift; other keys keep their name. */
function normalized(key: string): string {
  return key.length === 1 ? key.toLowerCase() : key;
}

/** The action of a key, as the user set them. */
export function actionOf(key: string, keys: Keys): Action | null {
  const pressed = normalized(key);
  return ACTIONS.find((action) => normalized(keys[action]) === pressed) ?? null;
}

/** Keys that cannot be given to an action: they move the focus or close dialogs. */
export function canBeUsed(key: string): boolean {
  return ![
    "Tab",
    "Escape",
    "Shift",
    "Control",
    "Alt",
    "Meta",
    "CapsLock",
  ].includes(key);
}

/** How far a card has to be dragged for it to count, in pixels. */
export const SWIPE_DISTANCE = 90;

/**
 * Right keeps, left sets aside, up moves and down leaves for later. A shorter
 * `distance` tells where a card leans before it is let go.
 */
export function directionOf(
  dx: number,
  dy: number,
  distance = SWIPE_DISTANCE,
): ChoiceName | null {
  if (Math.max(Math.abs(dx), Math.abs(dy)) < distance) return null;
  if (Math.abs(dx) > Math.abs(dy)) return dx > 0 ? "keep" : "out";
  return dy < 0 ? "move" : "later";
}
