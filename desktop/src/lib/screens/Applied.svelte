<script lang="ts">
  // What applying the batch did, and what it could not do (RF-71, RF-72).
  import { api } from "../api";
  import type { ApplyOutcome } from "../bindings/ApplyOutcome";
  import Choice from "../components/Choice.svelte";
  import { i18n } from "../i18n/index.svelte";
  import { shell } from "../shell.svelte";
  import { asking, complain, toast, why } from "../ui.svelte";

  let { outcome }: { outcome: ApplyOutcome } = $props();

  const t = $derived(i18n.t);
  let undone = $state(false);

  async function save() {
    try {
      if (await api.saveFailedList(t.spanish, t.applied.saveTitle))
        toast.say(t.applied.saved);
    } catch (error) {
      complain(error);
    }
  }

  async function undo(batch: number) {
    const yes = await asking.ask({
      title: t.applied.undoTitle,
      text: t.applied.undoText,
      go: t.applied.undo,
    });
    if (!yes) return;
    try {
      const result = await api.undoBatch(batch);
      undone = true;
      toast.say(t.history.undone(result.done));
    } catch (error) {
      complain(error);
    }
  }

  function carryOn() {
    if (shell.inSession) void shell.cards().catch(complain);
    else void shell.home().catch(complain);
  }
</script>

<section class="sheet">
  <h1>{t.applied.title}</h1>
  <p class="lead">
    {t.applied.text(outcome.out, outcome.outBytes, outcome.moved)}
  </p>
  {#if outcome.out > 0}<p class="muted">{t.applied.review}</p>{/if}
  {#if outcome.inventory}
    <p class="panel">{t.applied.inventory(why(outcome.inventory))}</p>
  {/if}

  {#if outcome.failed.length > 0}
    <h2>{t.applied.failedTitle}</h2>
    <p class="muted">{t.applied.failedText}</p>
    <ul class="rows">
      {#each outcome.failed as row, index (index)}
        <li>
          <div>
            <b>{row.name}</b>
            <span class="path">{row.folder}</span>
          </div>
          <Choice choice={row.choice} />
          <span class="muted small">{why(row.reason)}</span>
        </li>
      {/each}
    </ul>
    <div class="go">
      <button type="button" class="ghost" onclick={save}>
        {t.applied.save}
      </button>
    </div>
  {/if}

  <div class="go">
    <button type="button" class="main" onclick={carryOn}>
      {t.applied.carryOn}
    </button>
    {#if outcome.batch !== null && !undone}
      {@const batch = outcome.batch}
      <button type="button" class="ghost" onclick={() => undo(batch)}>
        {t.applied.undo}
      </button>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 28px 0 4px;
    font-size: 22px;
  }

  .rows {
    margin-top: 12px;
  }

  .rows > li {
    grid-template-columns: 1fr auto minmax(0, 14rem);
  }

  .rows div {
    display: grid;
  }
</style>
