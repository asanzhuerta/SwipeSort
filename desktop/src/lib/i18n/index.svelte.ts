// The language of the window (RF-100): the one in the settings, or Windows'.
import type { Language } from "../bindings/Language";
import { en, type Words } from "./en";
import { es } from "./es";

export function wordsFor(language: Language, system: string): Words {
  if (language === "es") return es;
  if (language === "en") return en;
  return system.toLowerCase().startsWith("es") ? es : en;
}

let current = $state<Words>(wordsFor("auto", navigator.language));

export const i18n = {
  /** The words in use. */
  get t(): Words {
    return current;
  },
  use(language: Language) {
    current = wordsFor(language, navigator.language);
    document.documentElement.lang = current.spanish ? "es" : "en";
  },
};
