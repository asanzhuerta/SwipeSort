<script lang="ts">
  import { api } from "../api";
  import type { Language } from "../bindings/Language";
  import { i18n } from "../i18n/index.svelte";
  import { shell, type Screen } from "../shell.svelte";
  import { complain } from "../ui.svelte";
  import Logo from "./Logo.svelte";

  type Place = Screen["name"];

  const t = $derived(i18n.t);
  const here = $derived(shell.screen.name);
  const links = $derived<{ to: Place; label: string }[]>([
    { to: "start", label: t.nav.start },
    { to: "review", label: t.nav.review },
    { to: "history", label: t.nav.history },
    { to: "settings", label: t.nav.settings },
  ]);

  function visit(to: Place) {
    if (to === "start") void shell.home().catch(complain);
    else if (to === "review" || to === "history" || to === "settings")
      shell.go({ name: to });
  }

  /** The two buttons save the language, as the settings screen would. */
  async function speak(language: Language) {
    const settings = shell.settings;
    if (!settings || settings.language === language) return;
    const changed = { ...settings, language };
    try {
      await api.saveSettings(changed, language === "es");
      await shell.refresh();
    } catch (error) {
      complain(error);
    }
  }

  const speaking = $derived(t.spanish ? "es" : "en");
</script>

<header>
  <div class="brand"><Logo size={36} />SwipeSort</div>
  {#if shell.settings}
    <nav aria-label="SwipeSort">
      {#if shell.inSession}
        <button
          type="button"
          class="link"
          aria-current={here === "deck" ? "page" : undefined}
          onclick={() => void shell.cards().catch(complain)}
        >
          {t.deck.cards}
        </button>
      {/if}
      {#each links as link (link.to)}
        <button
          type="button"
          class="link"
          aria-current={here === link.to ? "page" : undefined}
          onclick={() => visit(link.to)}
        >
          {link.label}
        </button>
      {/each}
    </nav>
    <div class="lang" role="group" aria-label={t.settings.language}>
      <button
        type="button"
        aria-pressed={speaking === "es"}
        aria-label="Español"
        onclick={() => speak("es")}
      >
        ES
      </button>
      <button
        type="button"
        aria-pressed={speaking === "en"}
        aria-label="English"
        onclick={() => speak("en")}
      >
        EN
      </button>
    </div>
  {/if}
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 10px 22px;
    padding: 10px 24px;
    border-bottom: 1px solid var(--line);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 11px;
    font: 700 20px/1 var(--disp);
    font-stretch: 112.5%;
    letter-spacing: -0.02em;
  }

  nav {
    display: flex;
    gap: 4px;
    margin-left: auto;
  }

  .link {
    border: 0;
    background: none;
    border-radius: 8px;
    min-height: 38px;
    padding: 0 12px;
    font-size: 14px;
    color: var(--mut);
  }

  .link:hover {
    color: var(--ink);
    background: var(--s2);
  }

  .link[aria-current="page"] {
    color: var(--ink);
    background: var(--s3);
  }

  .lang {
    display: flex;
    border: 1px solid var(--line);
    border-radius: 8px;
    overflow: hidden;
  }

  .lang button {
    border: 0;
    background: none;
    min-width: 42px;
    min-height: 36px;
    font-size: 13px;
    color: var(--mut);
  }

  .lang [aria-pressed="true"] {
    background: var(--s3);
    color: var(--ink);
  }
</style>
