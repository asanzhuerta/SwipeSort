// What any screen can show over itself: a short message, and a question that
// has to be answered before going on.
import { Refused } from "./api";
import type { Problem } from "./bindings/Problem";
import { i18n } from "./i18n/index.svelte";
import { parseProblem } from "./problems";

const TOAST_MILLIS = 4000;

class Toast {
  text = $state("");
  #timer: ReturnType<typeof setTimeout> | undefined;

  say(text: string) {
    this.text = text;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => (this.text = ""), TOAST_MILLIS);
  }
}

export const toast = new Toast();

export interface Question {
  title: string;
  text: string;
  /** What it is about, when it is a list. */
  items?: string[];
  /** The words of the button that says yes. */
  go: string;
  /** A yes that cannot be taken back. */
  danger?: boolean;
}

class Asking {
  question = $state<Question | null>(null);
  #answer: ((yes: boolean) => void) | null = null;

  /** Resolves `true` only if the user says yes. */
  ask(question: Question): Promise<boolean> {
    this.#answer?.(false);
    this.question = question;
    return new Promise((resolve) => (this.#answer = resolve));
  }

  answer(yes: boolean) {
    const answer = this.#answer;
    this.#answer = null;
    this.question = null;
    answer?.(yes);
  }
}

export const asking = new Asking();

/** What went wrong, in the user's language. */
export function explain(error: unknown): string {
  return error instanceof Refused
    ? i18n.t.failure(error.failure)
    : String(error);
}

export function complain(error: unknown) {
  toast.say(explain(error));
}

/** The code of a refusal, to react to it. */
export function refusal(error: unknown): string | null {
  return error instanceof Refused ? error.failure.code : null;
}

/** Why the engine could not do something, in the user's language. */
export function why(problem: Problem): string {
  return i18n.t.problem(parseProblem(problem));
}
