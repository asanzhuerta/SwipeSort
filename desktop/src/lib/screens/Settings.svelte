<script lang="ts">
  // The settings of config.toml (RF-03, RF-50, RF-60, RF-100).
  import { api } from "../api";
  import type { Language } from "../bindings/Language";
  import type { Settings } from "../bindings/Settings";
  import type { Themes } from "../bindings/Themes";
  import { i18n, wordsFor } from "../i18n/index.svelte";
  import { ACTIONS, actionOf, canBeUsed, type Action } from "../keys";
  import { shell } from "../shell.svelte";
  import { complain, toast } from "../ui.svelte";

  let { settings }: { settings: Settings } = $props();

  const t = $derived(i18n.t);
  const LANGUAGES: Language[] = ["auto", "es", "en"];
  const MIN_BATCH = 10;
  const MAX_BATCH = 1000;

  // A copy: nothing changes until it is saved. The screen opens anew each
  // time, so the copy is taken once.
  // svelte-ignore state_referenced_locally
  let draft = $state<Settings>($state.snapshot(settings));
  let listening = $state<Action | null>(null);
  let busy = $state(false);

  const themeNames = $derived(Object.keys(draft.themes) as (keyof Themes)[]);

  function keyName(key: string): string {
    return t.deck.keyNames[key] ?? key.toUpperCase();
  }

  function pressed(event: KeyboardEvent) {
    const action = listening;
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") {
      listening = null;
      return;
    }
    if (!canBeUsed(event.key)) return;
    const owner = actionOf(event.key, draft.keys);
    if (owner && owner !== action) {
      toast.say(t.settings.keyTaken(t.settings.actions[owner]));
      return;
    }
    draft.keys[action] = event.key;
    listening = null;
  }

  async function pickRoot() {
    try {
      const folder = await api.pickFolder(t.settings.chooseRoot);
      if (folder) draft.destinationRoot = folder;
    } catch (error) {
      complain(error);
    }
  }

  async function protect() {
    try {
      const folder = await api.pickFolder(t.settings.chooseProtected);
      if (folder && !draft.protected.includes(folder))
        draft.protected = [...draft.protected, folder];
    } catch (error) {
      complain(error);
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    try {
      const spanish = wordsFor(draft.language, navigator.language).spanish;
      await api.saveSettings($state.snapshot(draft), spanish);
      await shell.refresh();
      toast.say(i18n.t.settings.saved);
    } catch (error) {
      complain(error);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={pressed} />

<form class="sheet" onsubmit={save}>
  <h1>{t.settings.title}</h1>
  <p class="lead">{t.settings.text}</p>

  <div class="grid">
    <label class="field">
      {t.settings.language}
      <select bind:value={draft.language}>
        {#each LANGUAGES as language (language)}
          <option value={language}>{t.languages[language]}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      {t.settings.batchSize}
      <input
        type="number"
        min={MIN_BATCH}
        max={MAX_BATCH}
        bind:value={draft.batchSize}
        required
      />
      <small>{t.settings.batchSizeHelp}</small>
    </label>
  </div>

  <h2>{t.settings.root}</h2>
  <p class="muted small">{t.settings.rootHelp}</p>
  <div class="panel line">
    <span class="path">{draft.destinationRoot ?? t.settings.documents}</span>
    <button type="button" class="ghost" onclick={pickRoot}>
      {t.settings.change}
    </button>
    {#if draft.destinationRoot !== null}
      <button
        type="button"
        class="quiet"
        onclick={() => (draft.destinationRoot = null)}
      >
        {t.settings.useDocuments}
      </button>
    {/if}
  </div>

  <h2>{t.settings.protected}</h2>
  <p class="muted small">{t.settings.protectedHelp}</p>
  <ul class="rows">
    {#each draft.protected as folder (folder)}
      <li>
        <span class="path">{folder}</span>
        <button
          type="button"
          class="quiet"
          onclick={() =>
            (draft.protected = draft.protected.filter(
              (kept) => kept !== folder,
            ))}
        >
          {t.settings.remove}
        </button>
      </li>
    {:else}
      <li class="muted">{t.settings.nothingProtected}</li>
    {/each}
  </ul>
  <div class="go">
    <button type="button" class="ghost" onclick={protect}>
      {t.settings.add}
    </button>
  </div>

  <h2>{t.settings.keys}</h2>
  <ul class="rows keys">
    {#each ACTIONS as action (action)}
      <li>
        <span>{t.settings.actions[action]}</span>
        <button
          type="button"
          class="ghost"
          aria-pressed={listening === action}
          onclick={() => (listening = listening === action ? null : action)}
        >
          {#if listening === action}{t.settings.pressKey}{:else}<kbd>
              {keyName(draft.keys[action])}
            </kbd>{/if}
        </button>
      </li>
    {/each}
  </ul>

  <h2>{t.settings.themes}</h2>
  <div class="grid">
    {#each themeNames as theme (theme)}
      <label class="field">
        {t.settings.themeNames[theme]}
        <input type="text" bind:value={draft.themes[theme]} required />
      </label>
    {/each}
  </div>

  <div class="go">
    <button type="submit" class="main" disabled={busy}>
      {busy ? t.working : t.settings.save}
    </button>
  </div>
</form>

<style>
  h2 {
    margin: 30px 0 4px;
    font-size: 20px;
  }

  h2 + p {
    margin: 0 0 10px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .line .path {
    flex: 1;
  }

  .rows > li {
    grid-template-columns: 1fr auto;
  }

  .keys button {
    min-width: 9rem;
  }
</style>
