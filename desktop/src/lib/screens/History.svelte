<script lang="ts">
  // Every decision, the newest first (RF-80): any of them can be taken back.
  import { onMount } from "svelte";
  import { api } from "../api";
  import type { HistoryRow } from "../bindings/HistoryRow";
  import type { UndoOutcome } from "../bindings/UndoOutcome";
  import Choice from "../components/Choice.svelte";
  import { formatMoment } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { renamedTo } from "../names";
  import { asking, complain, toast, why } from "../ui.svelte";

  const t = $derived(i18n.t);
  const PAGE = 100;

  let rows = $state<HistoryRow[] | null>(null);
  let limit = $state(PAGE);

  async function load() {
    try {
      rows = await api.history(limit);
    } catch (error) {
      complain(error);
    }
  }

  onMount(() => void load());

  function more() {
    limit += PAGE;
    void load();
  }

  async function report(work: Promise<UndoOutcome>) {
    try {
      const outcome = await work;
      const problems = outcome.failed.map(why);
      toast.say([t.history.undone(outcome.done), ...problems].join(" "));
      await load();
    } catch (error) {
      complain(error);
    }
  }

  async function undoBatch(batch: number) {
    const yes = await asking.ask({
      title: t.applied.undoTitle,
      text: t.applied.undoText,
      go: t.history.undoBatch,
    });
    if (yes) await report(api.undoBatch(batch));
  }

  async function exportCsv() {
    try {
      if (await api.exportHistory(t.spanish, t.history.exportTitle))
        toast.say(t.history.exported);
    } catch (error) {
      complain(error);
    }
  }
</script>

<section class="sheet">
  <h1>{t.history.title}</h1>
  <p class="lead">{t.history.text}</p>
  <div class="go top">
    <button type="button" class="ghost" onclick={exportCsv}>
      {t.history.export}
    </button>
  </div>

  {#if rows}
    {#if rows.length === 0}
      <p class="panel">{t.history.empty}</p>
    {:else}
      <ul class="rows">
        {#each rows as row (row.id)}
          <li>
            <div>
              <b>{row.name}</b>
              <span class="path">{row.folder}</span>
              {#if row.destination}
                {@const newName = renamedTo(row.folder, row.destination)}
                <span class="path">
                  {newName
                    ? `${t.summary.renamed}: «${newName}»`
                    : t.history.to(row.destination)}
                </span>
              {/if}
              {#if row.reason}<span class="small care">
                  {why(row.reason)}
                </span>{/if}
            </div>
            <Choice choice={row.choice} />
            <span class="small">
              {t.history.status[row.status]}<br />
              <span class="muted">{formatMoment(row.at, t.locale)}</span>
            </span>
            <span class="acts">
              {#if row.canUndo}
                <button
                  type="button"
                  class="quiet"
                  onclick={() => report(api.undoDecision(row.id))}
                >
                  {t.history.undo}
                </button>
              {/if}
              {#if row.batch !== null && row.status === "applied"}
                {@const batch = row.batch}
                <button
                  type="button"
                  class="quiet"
                  onclick={() => undoBatch(batch)}
                >
                  {t.history.undoBatch}
                </button>
              {/if}
            </span>
          </li>
        {/each}
      </ul>
      {#if rows.length >= limit}
        <div class="go">
          <button type="button" class="ghost" onclick={more}>
            {t.history.more}
          </button>
        </div>
      {/if}
    {/if}
  {/if}
</section>

<style>
  .top {
    margin: 0 0 14px;
  }

  .rows > li {
    /* The same columns in every row, so that they line up. */
    grid-template-columns: 1fr 7.5rem 10rem 8rem;
  }

  .rows div {
    display: grid;
  }

  .rows b {
    overflow-wrap: anywhere;
  }

  .care {
    color: var(--later);
  }

  .acts {
    display: grid;
    justify-items: end;
  }
</style>
