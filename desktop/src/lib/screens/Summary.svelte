<script lang="ts">
  // The batch before it is applied (RF-70): every decision can still change.
  import { onMount } from "svelte";
  import { api } from "../api";
  import type { BatchRow } from "../bindings/BatchRow";
  import type { BatchSummary } from "../bindings/BatchSummary";
  import type { Revision } from "../bindings/Revision";
  import Choice from "../components/Choice.svelte";
  import Icon from "../components/Icon.svelte";
  import { formatBytes } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { renamedTo } from "../names";
  import { shell } from "../shell.svelte";
  import { asking, complain, why } from "../ui.svelte";

  const t = $derived(i18n.t);
  const REVISIONS: Revision[] = ["keep", "out", "later", "withdraw"];

  let summary = $state<BatchSummary | null>(null);
  let busy = $state(false);

  const ready = $derived(
    summary?.rows.filter((row) => row.blocked === null) ?? [],
  );

  onMount(() => {
    api.batchSummary().then((found) => (summary = found), complain);
  });

  function revisionName(revision: Revision): string {
    return revision === "withdraw" ? t.summary.withdraw : t.choice[revision];
  }

  async function revise(row: BatchRow, event: Event) {
    const select = event.currentTarget as HTMLSelectElement;
    const revision = select.value as Revision;
    select.value = "";
    try {
      summary = await api.revise(row.decision, revision);
    } catch (error) {
      complain(error);
    }
  }

  /** RF-75: what deserves care is shown once more before it happens. */
  async function careIsTaken(): Promise<boolean> {
    const careful = ready.filter((row) => row.cautions.length > 0);
    if (careful.length === 0) return true;
    return asking.ask({
      title: t.summary.careTitle,
      text: t.summary.careText,
      items: careful.map(
        (row) => `${row.name}: ${row.cautions.map(t.caution).join("; ")}`,
      ),
      go: t.summary.careGo,
    });
  }

  async function apply() {
    if (!(await careIsTaken())) return;
    busy = true;
    try {
      const outcome = await api.applyBatch();
      shell.go({ name: "applied", outcome });
    } catch (error) {
      complain(error);
    } finally {
      busy = false;
    }
  }

  function back() {
    if (shell.inSession) void shell.cards().catch(complain);
    else void shell.home().catch(complain);
  }
</script>

<section class="sheet">
  <h1>{t.summary.title}</h1>
  <p class="lead">{t.summary.text}</p>

  {#if summary}
    {#if summary.rows.length === 0}
      <p class="panel">{t.summary.empty}</p>
    {:else}
      <p class="totals">
        <span>{t.summary.toReview(summary.outBytes)}</span>
        <span>{t.summary.toMove(summary.movedBytes)}</span>
      </p>
      <ul class="rows">
        {#each summary.rows as row (row.decision)}
          <li class:blocked={row.blocked !== null}>
            <div class="what">
              <b>{row.name}</b>
              <span class="path">{row.folder}</span>
              {#if row.destination}
                {@const newName = renamedTo(row.folder, row.destination)}
                <span class="path">
                  {newName
                    ? `${t.summary.renamed}: «${newName}»`
                    : `→ ${row.destination}`}
                </span>
              {/if}
              {#each row.cautions as caution, index (index)}
                <span class="care">
                  <Icon name="warn" size={14} />{t.caution(caution)}
                </span>
              {/each}
              {#if row.blocked}
                <span class="care">
                  <Icon name="lock" size={14} />{t.summary.blocked(
                    why(row.blocked),
                  )}
                </span>
              {/if}
            </div>
            <Choice choice={row.choice} />
            <span class="muted small">{formatBytes(row.bytes, t.locale)}</span>
            <label>
              <span class="visually-hidden">
                {t.summary.change}: {row.name}
              </span>
              <select onchange={(event) => revise(row, event)}>
                <option value="" selected>{t.summary.change}</option>
                {#each REVISIONS.filter((revision) => revision !== row.choice) as revision (revision)}
                  <option value={revision}>{revisionName(revision)}</option>
                {/each}
              </select>
            </label>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  <div class="go">
    <button
      type="button"
      class="main"
      disabled={busy || ready.length === 0}
      onclick={apply}
    >
      {busy ? t.working : t.summary.apply(ready.length)}
    </button>
    <button type="button" class="ghost" onclick={back}>
      {shell.inSession ? t.summary.back : t.nav.start}
    </button>
  </div>
</section>

<style>
  .totals {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 28px;
    margin: 0 0 14px;
    font-weight: 500;
  }

  .rows > li {
    /* The same columns in every row, so that they line up. */
    grid-template-columns: 1fr 7.5rem 5rem 9rem;
  }

  .what {
    display: grid;
    gap: 2px;
  }

  .what b {
    overflow-wrap: anywhere;
  }

  .care {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 13px;
    color: var(--later);
  }

  .blocked b {
    color: var(--mut);
  }

  select {
    padding: 6px 8px;
    font-size: 14px;
  }
</style>
