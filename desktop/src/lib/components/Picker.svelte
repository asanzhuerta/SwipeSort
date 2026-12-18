<script lang="ts">
  // Where a card goes when the proposal is not the right one: the theme
  // folders on 1–9, or a search in the folder of destinations.
  import { onMount } from "svelte";
  import { api } from "../api";
  import type { DestinationView } from "../bindings/DestinationView";
  import { i18n } from "../i18n/index.svelte";
  import { complain } from "../ui.svelte";
  import Icon from "./Icon.svelte";

  let {
    onpick,
    onclose,
  }: { onpick: (folder: string) => void; onclose: () => void } = $props();

  const t = $derived(i18n.t);
  const WAIT_MILLIS = 150;

  let dialog: HTMLDialogElement | undefined = $state();
  let words = $state("");
  let found = $state<DestinationView[]>([]);
  let asked = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => {
    dialog?.showModal();
    search();
    return () => clearTimeout(timer);
  });

  /** Only the answer to the last words counts. */
  function search() {
    clearTimeout(timer);
    const mine = ++asked;
    timer = setTimeout(() => {
      api.destinations(words).then((answer) => {
        if (mine === asked) found = answer;
      }, complain);
    }, WAIT_MILLIS);
  }

  function key(event: KeyboardEvent) {
    if (event.key === "Enter" && found[0]) {
      event.preventDefault();
      onpick(found[0].folder);
      return;
    }
    // Digits pick a favourite while nothing has been written.
    const favourite =
      words === ""
        ? found.find((folder) => String(folder.key) === event.key)
        : undefined;
    if (favourite) {
      event.preventDefault();
      onpick(favourite.folder);
    }
  }
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="picker-title">
  <h2 id="picker-title">{t.picker.title}</h2>
  <label class="search">
    <Icon name="search" />
    <span class="visually-hidden">{t.picker.search}</span>
    <input
      type="text"
      bind:value={words}
      oninput={search}
      onkeydown={key}
      placeholder={t.picker.search}
      autocomplete="off"
    />
  </label>
  <p class="muted small">{t.picker.help}</p>
  {#if found.length === 0}
    <p class="muted">{t.picker.none}</p>
  {:else}
    <ul>
      {#each found as folder (folder.full)}
        <li>
          <button type="button" onclick={() => onpick(folder.folder)}>
            {#if folder.key !== null}<kbd>{folder.key}</kbd>{/if}
            <span>
              {folder.folder}
              {#if !folder.exists}<small>· {t.picker.created}</small>{/if}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="go">
    <button type="button" class="ghost" onclick={() => dialog?.close()}>
      {t.cancel}
    </button>
  </div>
</dialog>

<style>
  dialog {
    width: min(560px, 92vw);
    padding: 22px 24px;
    border: 1px solid var(--line2);
    border-radius: 16px;
    background: var(--s1);
    color: var(--ink);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }

  h2 {
    margin: 0 0 14px;
    font-size: 22px;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    border: 1px solid var(--line2);
    border-radius: 10px;
    padding: 0 12px;
    background: var(--bg);
  }

  .search input {
    flex: 1;
    border: 0;
    background: none;
    padding: 11px 0;
  }

  .search input:focus {
    outline: none;
  }

  .search:has(input:focus-visible) {
    outline: 2px solid var(--acc);
    outline-offset: 2px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 46vh;
    overflow: auto;
  }

  li button {
    display: flex;
    gap: 12px;
    align-items: center;
    width: 100%;
    min-height: 42px;
    border: 0;
    border-radius: 8px;
    background: none;
    text-align: left;
    padding: 0 10px;
  }

  li button:hover,
  li:first-child button {
    background: var(--s2);
  }

  small {
    color: var(--mut);
  }
</style>
