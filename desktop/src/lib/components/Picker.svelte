<script lang="ts">
  // Where a card goes when the proposal is not sure or not the right one: the
  // proposal first, the theme folders on 1–9, or a search in the folder of
  // destinations. A file can get another name there too.
  import { onMount } from "svelte";
  import { api } from "../api";
  import type { CardView } from "../bindings/CardView";
  import type { DestinationView } from "../bindings/DestinationView";
  import type { SuggestionView } from "../bindings/SuggestionView";
  import { proposalOf } from "../cardText";
  import { i18n } from "../i18n/index.svelte";
  import { complain } from "../ui.svelte";
  import Icon from "./Icon.svelte";

  let {
    card,
    onpick,
    onclose,
  }: {
    card: CardView;
    /** `folder` null is the proposal; `name` null keeps the name. */
    onpick: (folder: string | null, name: string | null) => void;
    onclose: () => void;
  } = $props();

  const t = $derived(i18n.t);
  const WAIT_MILLIS = 150;

  let dialog: HTMLDialogElement | undefined = $state();
  let words = $state("");
  let found = $state<DestinationView[]>([]);
  let name = $state("");
  /** A group holds many files: they keep their names. */
  const named = $derived(card.kind !== "group");
  const proposal: SuggestionView | null = $derived(
    words === "" ? card.suggestion : null,
  );
  let asked = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => {
    name = card.name;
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

  function pick(folder: string | null) {
    const written = name.trim();
    onpick(folder, named && written !== card.name ? written : null);
  }

  /** Enter picks the first folder of the list. */
  function first(event: KeyboardEvent) {
    if (event.key !== "Enter") return false;
    event.preventDefault();
    if (proposal) pick(null);
    else if (found[0]) pick(found[0].folder);
    return true;
  }

  function key(event: KeyboardEvent) {
    if (first(event)) return;
    // Digits pick a favourite while nothing has been written.
    const favourite =
      words === ""
        ? found.find((folder) => String(folder.key) === event.key)
        : undefined;
    if (favourite) {
      event.preventDefault();
      pick(favourite.folder);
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
  {#if found.length === 0 && !proposal}
    <p class="muted">{t.picker.none}</p>
  {:else}
    <ul>
      {#if proposal}
        <li>
          <button type="button" onclick={() => pick(null)}>
            <Icon name="move" size={16} />
            <span>
              {proposal.folder}
              <small>· {t.picker.proposal}: {proposalOf(card, t)}</small>
            </span>
          </button>
        </li>
      {/if}
      {#each found as folder (folder.full)}
        <li>
          <button type="button" onclick={() => pick(folder.folder)}>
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
  {#if named}
    <label class="name">
      <span>{t.picker.name}</span>
      <input
        type="text"
        bind:value={name}
        onkeydown={first}
        autocomplete="off"
        spellcheck="false"
      />
    </label>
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

  .name {
    display: grid;
    gap: 6px;
    margin: 14px 0 0;
    font-size: 14px;
    color: var(--mut);
  }

  .name input {
    border: 1px solid var(--line2);
    border-radius: 10px;
    padding: 9px 12px;
    background: var(--bg);
    color: var(--ink);
    font: 14px/1.3 var(--mono);
  }
</style>
