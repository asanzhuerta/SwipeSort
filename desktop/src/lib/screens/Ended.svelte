<script lang="ts">
  import { onMount } from "svelte";
  import type { Counts } from "../bindings/Counts";
  import Logo from "../components/Logo.svelte";
  import { i18n } from "../i18n/index.svelte";
  import { shell } from "../shell.svelte";
  import { complain } from "../ui.svelte";

  let { counts }: { counts: Counts | null } = $props();

  const t = $derived(i18n.t);
  const pending = $derived((shell.welcome?.batch.decided ?? 0) > 0);

  // What was decided and not applied waits in the batch.
  onMount(() => {
    shell.refresh().catch(complain);
  });
</script>

<section class="sheet ended">
  <Logo size={72} />
  <h1>{t.ended.title}</h1>
  {#if counts}<p class="lead">{t.ended.text(counts)}</p>{/if}
  {#if pending}<p class="muted">{t.ended.pending}</p>{/if}
  <div class="go">
    <button
      type="button"
      class="main"
      onclick={() => void shell.home().catch(complain)}
    >
      {t.ended.home}
    </button>
  </div>
</section>

<style>
  .ended {
    margin: auto;
    text-align: center;
    display: grid;
    justify-items: center;
  }
</style>
