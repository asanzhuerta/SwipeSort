<script lang="ts">
  import { onMount } from "svelte";
  import Confirm from "$lib/components/Confirm.svelte";
  import Header from "$lib/components/Header.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import { i18n } from "$lib/i18n/index.svelte";
  import Applied from "$lib/screens/Applied.svelte";
  import Deck from "$lib/screens/Deck.svelte";
  import Ended from "$lib/screens/Ended.svelte";
  import History from "$lib/screens/History.svelte";
  import Review from "$lib/screens/Review.svelte";
  import Settings from "$lib/screens/Settings.svelte";
  import Start from "$lib/screens/Start.svelte";
  import Summary from "$lib/screens/Summary.svelte";
  import { Refused } from "$lib/api";
  import { shell } from "$lib/shell.svelte";

  const t = $derived(i18n.t);
  const screen = $derived(shell.screen);

  onMount(() => {
    shell.home().catch((error: unknown) => {
      const failure =
        error instanceof Refused
          ? error.failure
          : {
              code: "io",
              detail: String(error),
              lock: null,
              zone: null,
              setting: null,
            };
      shell.go({ name: "broken", failure });
    });
  });
</script>

<div class="app">
  <Header />
  <main>
    {#if screen.name === "opening"}
      <p class="wait muted">{t.opening}</p>
    {:else if screen.name === "broken"}
      <section class="sheet">
        <h1>{t.brokenTitle}</h1>
        <p class="lead">{t.brokenText}</p>
        <p class="path">{screen.failure.detail}</p>
      </section>
    {:else if screen.name === "start" && shell.welcome}
      <Start welcome={shell.welcome} />
    {:else if screen.name === "deck"}
      <Deck />
    {:else if screen.name === "summary"}
      <Summary />
    {:else if screen.name === "applied"}
      <Applied outcome={screen.outcome} />
    {:else if screen.name === "review"}
      <Review />
    {:else if screen.name === "history"}
      <History />
    {:else if screen.name === "settings" && shell.settings}
      <!-- Saved elsewhere (the language buttons): the form starts again. -->
      {#key shell.settings}
        <Settings settings={shell.settings} />
      {/key}
    {:else if screen.name === "ended"}
      <Ended counts={screen.counts} />
    {/if}
  </main>
</div>
<Confirm />
<Toast />

<style>
  .app {
    height: 100dvh;
    display: flex;
    flex-direction: column;
  }

  main {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: auto;
  }

  .wait {
    margin: auto;
  }
</style>
