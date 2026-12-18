// Every request the page makes to SwipeSort. The page names cards by their
// number and never sends a path: dialogs and the Explorer open from Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ApplyOutcome } from "./bindings/ApplyOutcome";
import type { BatchSummary } from "./bindings/BatchSummary";
import type { CardId } from "./bindings/CardId";
import type { CardView } from "./bindings/CardView";
import type { Counts } from "./bindings/Counts";
import type { DestinationView } from "./bindings/DestinationView";
import type { EmptyOutcome } from "./bindings/EmptyOutcome";
import type { Failure } from "./bindings/Failure";
import type { Filters } from "./bindings/Filters";
import type { FolderSummary } from "./bindings/FolderSummary";
import type { HistoryRow } from "./bindings/HistoryRow";
import type { Place } from "./bindings/Place";
import type { ReviewView } from "./bindings/ReviewView";
import type { Revision } from "./bindings/Revision";
import type { SessionRequest } from "./bindings/SessionRequest";
import type { Settings } from "./bindings/Settings";
import type { State } from "./bindings/State";
import type { UndoOutcome } from "./bindings/UndoOutcome";
import type { Undone } from "./bindings/Undone";
import type { Verdict } from "./bindings/Verdict";
import type { Welcome } from "./bindings/Welcome";

/** A request that SwipeSort refused, with its reason. */
export class Refused extends Error {
  constructor(readonly failure: Failure) {
    super(failure.detail);
    this.name = "Refused";
  }
}

function isFailure(value: unknown): value is Failure {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    "detail" in value
  );
}

async function ask<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    const failure: Failure = isFailure(error)
      ? error
      : {
          code: "io",
          detail: String(error),
          lock: null,
          zone: null,
          setting: null,
        };
    throw new Refused(failure);
  }
}

export const api = {
  welcome: () => ask<Welcome>("welcome"),
  addFolder: (title: string) => ask<Place | null>("add_folder", { title }),
  pickFolder: (title: string) => ask<string | null>("pick_folder", { title }),

  startSession: (request: SessionRequest) =>
    ask<State>("start_session", { request }),
  resumeSession: () => ask<State>("resume_session"),
  endSession: () => ask<Counts | null>("end_session"),
  sessionState: () => ask<State>("session_state"),

  deal: (count: number) => ask<CardView[]>("deal", { count }),
  decide: (card: CardId, verdict: Verdict) =>
    ask<State>("decide", { card, verdict }),
  undo: () => ask<Undone>("undo"),
  enter: (card: CardId) => ask<State>("enter", { card }),
  leave: () => ask<State>("leave"),
  setFilters: (filters: Filters) => ask<State>("set_filters", { filters }),
  reshuffle: () => ask<null>("reshuffle"),

  folderSummary: (card: CardId) =>
    ask<FolderSummary>("folder_summary", { card }),
  cardText: (card: CardId) => ask<string | null>("card_text", { card }),
  cardPdf: (card: CardId) => ask<ArrayBuffer>("card_pdf", { card }),
  openCard: (card: CardId) => ask<null>("open_card", { card }),
  showCard: (card: CardId) => ask<null>("show_card", { card }),
  destinations: (words: string) =>
    ask<DestinationView[]>("destinations", { words }),

  batchSummary: () => ask<BatchSummary>("batch_summary"),
  revise: (decision: number, revision: Revision) =>
    ask<BatchSummary>("revise", { decision, revision }),
  applyBatch: () => ask<ApplyOutcome>("apply_batch"),
  saveFailedList: (spanish: boolean, title: string) =>
    ask<boolean>("save_failed_list", { spanish, title }),

  review: () => ask<ReviewView>("review"),
  emptyReview: (items: number[], forGood: boolean) =>
    ask<EmptyOutcome>("empty_review", { items, forGood }),

  history: (limit: number) => ask<HistoryRow[]>("history", { limit }),
  undoDecision: (decision: number) =>
    ask<UndoOutcome>("undo_decision", { decision }),
  undoBatch: (batch: number) => ask<UndoOutcome>("undo_batch", { batch }),
  finishBatch: (batch: number) => ask<UndoOutcome>("finish_batch", { batch }),
  exportHistory: (spanish: boolean, title: string) =>
    ask<boolean>("export_history", { spanish, title }),

  saveSettings: (settings: Settings, spanish: boolean) =>
    ask<null>("save_settings", { settings, spanish }),
};

/** The address of the file of a card, or of one of its pictures. */
export function cardUrl(card: CardId, picture?: number): string {
  // WebView2 reaches custom protocols through http://<name>.localhost.
  const base = navigator.userAgent.includes("Windows")
    ? "http://swipesort.localhost"
    : "swipesort://localhost";
  return picture === undefined
    ? `${base}/card/${card}`
    : `${base}/card/${card}/${picture}`;
}

/** Calls `react` when the deck has found something new. */
export function onDeckNews(react: () => void): Promise<UnlistenFn> {
  return listen("deck-news", react);
}
