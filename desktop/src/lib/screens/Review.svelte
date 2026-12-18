<script lang="ts">
  // The review folders (RF-73, RF-74): what was set aside waits here until the
  // user sends it to the Recycle Bin, asked twice when it would be for good.
  import { onMount } from "svelte";
  import { api } from "../api";
  import type { EmptyOutcome } from "../bindings/EmptyOutcome";
  import type { ReviewItem } from "../bindings/ReviewItem";
  import type { ReviewView } from "../bindings/ReviewView";
  import { formatBytes } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { asking, complain, toast, why } from "../ui.svelte";

  const t = $derived(i18n.t);

  let view = $state<ReviewView | null>(null);
  let chosen = $state<number[]>([]);
  let failed = $state<[ReviewItem, string][]>([]);
  let busy = $state(false);

  const selected = $derived(
    view?.items.filter((item) => chosen.includes(item.id)) ?? [],
  );
  const selectedBytes = $derived(
    selected.reduce((sum, item) => sum + item.bytes, 0),
  );

  onMount(() => {
    api.review().then((found) => (view = found), complain);
  });

  function took(outcome: EmptyOutcome) {
    view = outcome.review;
    chosen = chosen.filter((id) =>
      outcome.review.items.some((item) => item.id === id),
    );
    failed = [
      ...failed,
      ...outcome.failed.map(([item, problem]): [ReviewItem, string] => [
        item,
        why(problem),
      ]),
    ];
    if (outcome.recycled > 0) toast.say(t.review.recycled(outcome.recycled));
    if (outcome.deleted > 0) toast.say(t.review.deleted(outcome.deleted));
  }

  /** Only what the Recycle Bin refused is asked about a second time. */
  async function forGood(items: ReviewItem[]) {
    const yes = await asking.ask({
      title: t.review.forGoodTitle,
      text: t.review.forGoodText,
      items: items.map(
        (item) => `${item.name} (${formatBytes(item.bytes, t.locale)})`,
      ),
      go: t.review.forGoodGo,
      danger: true,
    });
    if (!yes) {
      toast.say(t.review.stayed(items.length));
      return;
    }
    took(
      await api.emptyReview(
        items.map((item) => item.id),
        true,
      ),
    );
  }

  async function send() {
    const yes = await asking.ask({
      title: t.review.sendTitle,
      text: t.review.sendText(selected.length, selectedBytes),
      go: t.review.sendGo,
    });
    if (!yes) return;
    busy = true;
    failed = [];
    try {
      const outcome = await api.emptyReview(
        selected.map((item) => item.id),
        false,
      );
      took(outcome);
      if (outcome.wouldBeDeleted.length > 0)
        await forGood(outcome.wouldBeDeleted);
    } catch (error) {
      complain(error);
    } finally {
      busy = false;
    }
  }
</script>

<section class="sheet">
  <h1>{t.review.title}</h1>
  <p class="lead">{t.review.text}</p>

  {#if view}
    <p class="totals">
      <span>{t.review.totals(view.totals.items, view.totals.bytes)}</span>
      <span class="muted">{t.review.freed(view.totals.freed)}</span>
    </p>
    {#if view.items.length === 0}
      <p class="panel">{t.review.empty}</p>
    {:else}
      <div class="row">
        <button
          type="button"
          class="quiet"
          onclick={() => (chosen = view?.items.map((item) => item.id) ?? [])}
        >
          {t.review.all}
        </button>
        <button type="button" class="quiet" onclick={() => (chosen = [])}>
          {t.review.none}
        </button>
      </div>
      <ul class="rows">
        {#each view.items as item (item.id)}
          <li>
            <input
              type="checkbox"
              value={item.id}
              bind:group={chosen}
              aria-label={item.name}
            />
            <div>
              <b>{item.name}</b>
              <span class="path">{t.review.from(item.from)}</span>
            </div>
            <span class="muted small">
              {formatBytes(item.bytes, t.locale)}{#if item.kind !== "file"}
                · {t.card.files(item.files)}{/if}
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  {#if failed.length > 0}
    <ul class="rows failed">
      {#each failed as [item, reason] (item.id)}
        <li><b>{item.name}</b><span class="muted small">{reason}</span></li>
      {/each}
    </ul>
  {/if}

  <div class="go">
    <button
      type="button"
      class="main"
      disabled={busy || selected.length === 0}
      onclick={send}
    >
      {busy ? t.working : t.review.send(selected.length)}
    </button>
  </div>
</section>

<style>
  .totals {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 24px;
    margin: 0 0 10px;
    font-weight: 500;
  }

  .row {
    display: flex;
    gap: 12px;
    margin-bottom: 6px;
  }

  .rows > li {
    grid-template-columns: auto 1fr auto;
  }

  .rows div {
    display: grid;
  }

  .rows b {
    overflow-wrap: anywhere;
  }

  .rows input {
    width: 20px;
    height: 20px;
    accent-color: var(--acc);
  }

  .failed {
    margin-top: 16px;
    border-color: rgb(255 131 112 / 0.5);
  }

  .failed > li {
    grid-template-columns: 1fr auto;
  }
</style>
