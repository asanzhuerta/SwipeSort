<script lang="ts">
  // A new name for a card, in its own folder (key R). Nothing changes on the
  // disk until the batch is applied.
  import { onMount, tick } from "svelte";
  import type { CardView } from "../bindings/CardView";
  import { i18n } from "../i18n/index.svelte";
  import { stemLength } from "../names";

  let {
    card,
    onrename,
    onclose,
  }: {
    card: CardView;
    onrename: (name: string) => void;
    onclose: () => void;
  } = $props();

  const t = $derived(i18n.t);
  let dialog: HTMLDialogElement | undefined = $state();
  let field: HTMLInputElement | undefined = $state();
  let name = $state("");

  onMount(async () => {
    name = card.name;
    dialog?.showModal();
    // The field shows the name only once the page is drawn again.
    await tick();
    field?.focus();
    field?.setSelectionRange(0, stemLength(card.name, card.kind === "file"));
  });

  function rename(event: SubmitEvent) {
    event.preventDefault();
    const written = name.trim();
    if (written === "" || written === card.name) {
      dialog?.close();
      return;
    }
    onrename(written);
  }
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="rename-title">
  <form onsubmit={rename}>
    <h2 id="rename-title">{t.deck.newNameTitle}</h2>
    <label>
      <span>{t.deck.newNameLabel}</span>
      <input
        type="text"
        bind:this={field}
        bind:value={name}
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    <p class="muted small">{t.deck.newNameText}</p>
    <div class="go">
      <button type="submit" class="main">{t.deck.newNameGo}</button>
      <button type="button" class="ghost" onclick={() => dialog?.close()}>
        {t.cancel}
      </button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(520px, 92vw);
    padding: 22px 24px;
    border: 1px solid var(--line2);
    border-radius: 16px;
    background: var(--s1);
    color: var(--ink);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }

  form {
    display: grid;
    gap: 12px;
  }

  h2 {
    margin: 0;
    font-size: 22px;
  }

  label {
    display: grid;
    gap: 6px;
    font-size: 14px;
    color: var(--mut);
  }

  input {
    border: 1px solid var(--line2);
    border-radius: 10px;
    padding: 11px 12px;
    background: var(--bg);
    color: var(--ink);
    font: 15px/1.3 var(--mono);
  }

  p {
    margin: 0;
  }
</style>
