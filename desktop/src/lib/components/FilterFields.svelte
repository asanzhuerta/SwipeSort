<script lang="ts">
  // What a session shows (RF-06): kinds of file, formats and a minimum size.
  import type { Category } from "../bindings/Category";
  import type { Filters } from "../bindings/Filters";
  import { extensions, megabytes } from "../format";
  import { i18n } from "../i18n/index.svelte";

  let { filters = $bindable() }: { filters: Filters } = $props();

  const t = $derived(i18n.t);
  const MIB = 1024 * 1024;
  const CATEGORIES: Category[] = [
    "image",
    "video",
    "audio",
    "document",
    "text",
    "archive",
    "installer",
    "code",
    "tab",
    "other",
  ];

  // The fields keep what was written; the filters get what it means.
  let formats = $state(filters.extensions.join(", "));
  let minimum = $state(
    filters.minBytes === null ? "" : String(filters.minBytes / MIB),
  );

  function written() {
    filters.extensions = extensions(formats);
    filters.minBytes = megabytes(minimum);
  }
</script>

<div class="chips" role="group" aria-label={t.start.show}>
  {#each CATEGORIES as category (category)}
    <label class="chip">
      <input type="checkbox" value={category} bind:group={filters.categories} />
      {t.categories[category]}
    </label>
  {/each}
  <label class="chip">
    <input type="checkbox" bind:checked={filters.folders} />
    {t.start.folders}
  </label>
</div>
<div class="inline">
  <label class="field">
    {t.start.formats}
    <input
      type="text"
      bind:value={formats}
      oninput={written}
      placeholder={t.start.formatsHint}
    />
  </label>
  <label class="field">
    {t.start.minSize}
    <input
      type="text"
      inputmode="decimal"
      bind:value={minimum}
      oninput={written}
    />
  </label>
</div>

<style>
  .inline {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    margin-top: 14px;
  }
</style>
