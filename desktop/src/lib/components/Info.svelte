<script lang="ts">
  // Everything known about a card (key I): the hints the card had no room
  // for, the dates and, for a folder, what it holds.
  import { onMount } from "svelte";
  import { api } from "../api";
  import type { CardView } from "../bindings/CardView";
  import type { FolderSummary } from "../bindings/FolderSummary";
  import { kindOf, titleOf } from "../cardText";
  import { formatBytes, formatMoment } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { complain } from "../ui.svelte";

  let { card, onclose }: { card: CardView; onclose: () => void } = $props();

  const t = $derived(i18n.t);
  let dialog: HTMLDialogElement | undefined = $state();
  let summary = $state<FolderSummary | null>(null);

  onMount(() => {
    dialog?.showModal();
    if (card.kind !== "file")
      api.folderSummary(card.id).then((found) => (summary = found), complain);
  });

  const when = (millis: number) =>
    millis > 0 ? formatMoment(millis, t.locale) : "—";
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="info-title">
  <p class="muted small">{kindOf(card, t)}</p>
  <h2 id="info-title">{titleOf(card, t)}</h2>
  <dl>
    <dt>{t.info.where}</dt>
    <dd class="path">{card.folder}</dd>
    <dt>{t.info.size}</dt>
    <dd>
      {formatBytes(card.bytes, t.locale)}
      {#if card.bytes >= 1024}<span class="muted">
          ({t.info.bytes(card.bytes)})
        </span>{/if}
      {#if card.kind !== "file"}· {t.info.holds(card.files, card.folders)}{/if}
    </dd>
    <dt>{t.info.created}</dt>
    <dd>{when(card.created)}</dd>
    <dt>{t.info.modified}</dt>
    <dd>{when(card.modified)}</dd>
    {#if card.kind !== "file"}
      <dt>{t.info.changed}</dt>
      <dd>{when(card.changed)}</dd>
    {/if}
    {#if card.suggestion}
      <dt>{t.info.proposal}</dt>
      <dd>
        <span class="path">{card.suggestion.full}</span><br />
        {t.reason(card.suggestion.reason)} · {t.info.sure(
          t.confidence[card.suggestion.confidence],
        )}
      </dd>
    {/if}
  </dl>

  {#if card.cautions.length + card.hints.length > 0}
    <ul class="why">
      {#each card.cautions as caution, index (index)}<li class="hey">
          {t.caution(caution)}
        </li>{/each}
      {#each card.hints as hint, index (index)}<li>{t.hint(hint)}</li>{/each}
      {#if card.moveLock}<li class="hey">{t.lock(card.moveLock)}</li>{/if}
      {#if card.outLock}<li class="hey">{t.lock(card.outLock)}</li>{/if}
    </ul>
  {/if}

  {#if summary}
    <h3>{t.info.kinds}</h3>
    <ul class="list">
      {#each summary.kinds as kind (kind.category)}
        <li>
          <b>{t.categories[kind.category]}</b>
          <span>
            {t.card.files(kind.files)} · {formatBytes(kind.bytes, t.locale)}
          </span>
        </li>
      {/each}
    </ul>
    <h3>{t.info.biggest}</h3>
    <ul class="list">
      {#each summary.biggest as big (big.name)}
        <li>
          <b>{big.name}</b><span>{formatBytes(big.bytes, t.locale)}</span>
        </li>
      {/each}
    </ul>
    {#if !summary.complete}<p class="muted small">{t.info.partial}</p>{/if}
  {/if}

  <div class="go">
    <button type="button" class="ghost" onclick={() => dialog?.close()}>
      {t.close}
    </button>
  </div>
</dialog>

<style>
  dialog {
    width: min(620px, 92vw);
    max-height: 86vh;
    padding: 22px 26px;
    border: 1px solid var(--line2);
    border-radius: 16px;
    background: var(--s1);
    color: var(--ink);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }

  p {
    margin: 0;
  }

  h2 {
    margin: 2px 0 14px;
    font-size: 22px;
    overflow-wrap: anywhere;
  }

  h3 {
    margin: 18px 0 6px;
    font-size: 16px;
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 18px;
    margin: 0;
  }

  dt {
    color: var(--mut);
  }

  dd {
    margin: 0;
  }

  .why {
    margin: 16px 0 0;
    padding-left: 18px;
    color: var(--mut);
  }

  .why .hey {
    color: var(--ink);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    font: 13px/1.9 var(--mono);
  }

  .list li {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    border-bottom: 1px solid var(--line);
  }

  .list b {
    font-weight: 400;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .list span {
    color: var(--mut);
    white-space: nowrap;
  }
</style>
