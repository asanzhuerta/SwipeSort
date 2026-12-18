<script lang="ts">
  import type { CardView } from "../bindings/CardView";
  import { kindOf, metaOf, proposalOf, titleOf } from "../cardText";
  import { i18n } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import Preview from "./Preview.svelte";

  let {
    card,
    place = "",
    playing = false,
    ontoggle,
  }: {
    card: CardView;
    /** The name of the folder of the session, to say where the card is. */
    place?: string;
    playing?: boolean;
    ontoggle?: (() => void) | undefined;
  } = $props();

  const t = $derived(i18n.t);
  /** The card has room for a few hints; the information panel has them all. */
  const SHOWN_HINTS = 3;
</script>

<div class="pv">
  <span class="kind">{kindOf(card, t)}</span>
  <Preview {card} {playing} {ontoggle} />
</div>
<div class="txt">
  <div>
    <h2 class="name">{titleOf(card, t)}</h2>
    <p class="meta">{metaOf(card, t, place)}</p>
  </div>
  {#if card.cautions.length > 0 || card.hints.length > 0}
    <ul class="why">
      {#each card.cautions as caution, index (index)}
        <li class="hey">{t.caution(caution)}</li>
      {/each}
      {#each card.hints.slice(0, SHOWN_HINTS) as hint, index (index)}
        <li>{t.hint(hint)}</li>
      {/each}
    </ul>
  {/if}
  {#if card.moveLock}
    <div class="to stop">
      <Icon name="lock" /><span>{t.lock(card.moveLock)}</span>
    </div>
  {:else if card.suggestion}
    <div class="to">
      <Icon name="move" />
      <span>
        {card.suggestion.folder}
        <small>{proposalOf(card, t)}</small>
        {#if card.suggestion.rename}
          <small>{t.deck.willBeCalled(card.suggestion.rename)}</small>
        {/if}
      </span>
    </div>
  {:else}
    <div class="to stop">
      <Icon name="move" /><span>{t.deck.noProposal}</span>
    </div>
  {/if}
</div>

<style>
  .pv {
    position: relative;
    display: grid;
    place-items: center;
    background: #0f0d0a;
    border-bottom: 1px solid var(--line);
    overflow: hidden;
  }

  .kind {
    position: absolute;
    top: 12px;
    left: 12px;
    z-index: 2;
    background: rgb(12 11 10 / 0.82);
    border: 1px solid var(--line2);
    border-radius: 6px;
    padding: 4px 10px;
    font-size: 13px;
  }

  .txt {
    padding: 14px 20px 16px;
    display: grid;
    gap: 9px;
  }

  .name {
    margin: 0;
    font-size: 19px;
    font-weight: 600;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }

  .meta {
    margin: 2px 0 0;
    font-size: 14px;
    color: var(--mut);
  }

  .why {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 14px;
    line-height: 1.45;
    color: var(--mut);
  }

  .why li {
    position: relative;
    padding-left: 15px;
  }

  .why li::before {
    content: "";
    position: absolute;
    left: 0;
    top: 7px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--mut);
  }

  .why .hey {
    color: var(--ink);
  }

  .why .hey::before {
    background: var(--later);
  }

  .to {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 14px;
    line-height: 1.35;
    border-radius: 10px;
    padding: 8px 12px;
    border: 1px solid rgb(138 176 255 / 0.45);
    background: rgb(138 176 255 / 0.09);
    overflow-wrap: anywhere;
  }

  .to :global(.icon) {
    color: var(--move);
  }

  .to small {
    display: block;
    color: var(--mut);
  }

  .to.stop {
    border-color: var(--line2);
    background: none;
  }

  .to.stop :global(.icon) {
    color: var(--later);
  }
</style>
