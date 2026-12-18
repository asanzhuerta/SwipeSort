<script lang="ts">
  import { api } from "../api";
  import type { Goal } from "../bindings/Goal";
  import type { Mode } from "../bindings/Mode";
  import type { Filters } from "../bindings/Filters";
  import type { Place } from "../bindings/Place";
  import type { Welcome } from "../bindings/Welcome";
  import FilterFields from "../components/FilterFields.svelte";
  import Icon, { type IconName } from "../components/Icon.svelte";
  import { i18n } from "../i18n/index.svelte";
  import { shell } from "../shell.svelte";
  import { asking, complain, toast } from "../ui.svelte";

  let { welcome }: { welcome: Welcome } = $props();

  const t = $derived(i18n.t);
  const GIB = 1024 * 1024 * 1024;
  const GOALS: Goal[] = [
    { kind: "none" },
    { kind: "minutes", minutes: 15 },
    { kind: "minutes", minutes: 30 },
    { kind: "cards", cards: 100 },
    { kind: "space", bytes: GIB },
    { kind: "space", bytes: 5 * GIB },
  ];
  const ICONS: Record<Place["kind"], IconName> = {
    downloads: "later",
    desktop: "file",
    documents: "file",
    pictures: "file",
    music: "file",
    videos: "file",
    disk: "disk",
    folder: "folder",
  };

  /** Folders added with the dialog during this visit. */
  let added = $state<Place[]>([]);
  const places = $derived([
    ...welcome.places,
    ...added.filter(
      (place) => !welcome.places.some((known) => known.id === place.id),
    ),
  ]);
  let chosen = $state<number | null>(null);
  let filters = $state<Filters>({
    categories: [],
    extensions: [],
    folders: true,
    minBytes: null,
    maxBytes: null,
    changedAfter: null,
    changedBefore: null,
  });
  let goal = $state(0);
  let mode = $state<Mode>("sort");
  let busy = $state(false);

  function goalName(goal: Goal): string {
    switch (goal.kind) {
      case "none":
        return t.start.goals.none;
      case "minutes":
        return t.start.goals.minutes(goal.minutes);
      case "cards":
        return t.start.goals.cards(goal.cards);
      case "space":
        return t.start.goals.space(goal.bytes);
    }
  }

  function placeName(place: Place): string {
    if (place.kind === "folder" || place.kind === "disk")
      return place.name || t.start.places[place.kind];
    return t.start.places[place.kind];
  }

  async function addFolder() {
    try {
      const place = await api.addFolder(t.start.chooseFolder);
      if (!place) return;
      added = [...added, place];
      chosen = place.id;
    } catch (error) {
      complain(error);
    }
  }

  /** RF-11: a whole disk is offered, but the main folders are suggested first. */
  async function wholeDiskIsWanted(place: Place): Promise<boolean> {
    if (!place.diskRoot) return true;
    const main = places.filter(
      (known) => known.kind !== "disk" && known.kind !== "folder",
    );
    return asking.ask({
      title: t.start.diskTitle,
      text: t.start.diskText,
      items: main.map(placeName),
      go: t.start.diskGo,
    });
  }

  async function begin() {
    const place = places.find((known) => known.id === chosen);
    if (!place || !(await wholeDiskIsWanted(place))) return;
    busy = true;
    try {
      const request = {
        place: place.id,
        filters: $state.snapshot(filters),
        goal: GOALS[goal] ?? { kind: "none" as const },
        mode,
      };
      await shell.deck.start(() => api.startSession(request));
      shell.go({ name: "deck" });
    } catch (error) {
      complain(error);
    } finally {
      busy = false;
    }
  }

  async function resume() {
    try {
      await shell.deck.start(() => api.resumeSession());
      shell.go({ name: "deck" });
    } catch (error) {
      complain(error);
    }
  }

  async function finishCut(batch: number) {
    try {
      const outcome = await api.finishBatch(batch);
      toast.say(t.history.undone(outcome.done));
      await shell.home();
    } catch (error) {
      complain(error);
    }
  }

  async function undoCut(batch: number) {
    const yes = await asking.ask({
      title: t.applied.undoTitle,
      text: t.applied.undoText,
      go: t.applied.undo,
    });
    if (!yes) return;
    try {
      const outcome = await api.undoBatch(batch);
      toast.say(t.history.undone(outcome.done));
      await shell.home();
    } catch (error) {
      complain(error);
    }
  }
</script>

<section class="sheet">
  <h1>{t.start.title}</h1>
  <p class="lead">{t.start.text}</p>

  {#each welcome.interrupted as cut (cut.batch)}
    <div class="panel notice warn">
      <Icon name="warn" />
      <div>
        <h2>{t.start.cutTitle}</h2>
        <p>{t.start.cutText(cut.waiting, cut.unreachable)}</p>
        <div class="row">
          <button
            type="button"
            class="ghost"
            onclick={() => finishCut(cut.batch)}
          >
            {t.start.finish}
          </button>
          <button
            type="button"
            class="ghost"
            onclick={() => undoCut(cut.batch)}
          >
            {t.start.undoIt}
          </button>
        </div>
      </div>
    </div>
  {/each}

  {#if shell.inSession}
    <div class="panel notice">
      <Icon name="enter" />
      <div>
        <h2>{t.start.resumeTitle}</h2>
        <button
          type="button"
          class="main"
          onclick={() => void shell.cards().catch(complain)}
        >
          {t.start.resume}
        </button>
      </div>
    </div>
  {:else if welcome.resume}
    <div class="panel notice">
      <Icon name="enter" />
      <div>
        <h2>{t.start.resumeTitle}</h2>
        <p>
          {t.start.resumeText(
            welcome.resume.folder,
            welcome.resume.counts.kept +
              welcome.resume.counts.out +
              welcome.resume.counts.moved +
              welcome.resume.counts.later,
          )}
        </p>
        <button type="button" class="main" onclick={resume}>
          {t.start.resume}
        </button>
      </div>
    </div>
  {/if}

  {#if welcome.batch.decided > 0}
    <div class="panel notice">
      <Icon name="check" />
      <div>
        <p>{t.start.pending(welcome.batch.decided)}</p>
        <button
          type="button"
          class="ghost"
          onclick={() => shell.go({ name: "summary" })}
        >
          {t.start.seeBatch}
        </button>
      </div>
    </div>
  {/if}

  {#if welcome.review.items > 0}
    <div class="panel notice" class:warn={welcome.review.remind}>
      <Icon name="trash" />
      <div>
        <p>
          {t.start.inReview(welcome.review.bytes)}
          {t.start.freed(welcome.review.freed)}
        </p>
        {#if welcome.review.remind}<p>{t.start.remind}</p>{/if}
        <button
          type="button"
          class="ghost"
          onclick={() => shell.go({ name: "review" })}
        >
          {t.start.openReview}
        </button>
      </div>
    </div>
  {/if}

  {#if welcome.warnings.length > 0}
    <div class="panel notice warn">
      <Icon name="warn" />
      <div>
        <p>{t.start.warnings}</p>
        <ul>
          {#each welcome.warnings as warning (warning.key)}
            <li><code>{warning.key}</code>: «{warning.found}»</li>
          {/each}
        </ul>
      </div>
    </div>
  {/if}

  <fieldset>
    <legend>{t.start.place}</legend>
    <div class="places">
      {#each places as place (place.id)}
        <label class="place" class:chosen={chosen === place.id}>
          <input
            type="radio"
            name="place"
            value={place.id}
            bind:group={chosen}
          />
          <Icon name={ICONS[place.kind]} />
          <span>
            <strong>{placeName(place)}</strong>
            <span class="path">{place.path}</span>
          </span>
        </label>
      {/each}
      <button type="button" class="place other" onclick={addFolder}>
        <Icon name="folder" />
        <strong>{t.start.otherFolder}</strong>
      </button>
    </div>
  </fieldset>

  <fieldset>
    <legend>{t.start.show}</legend>
    <FilterFields bind:filters />
  </fieldset>

  <fieldset>
    <legend>{t.start.goal}</legend>
    <div class="chips">
      {#each GOALS as option, index (index)}
        <label class="chip">
          <input type="radio" name="goal" value={index} bind:group={goal} />
          {goalName(option)}
        </label>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend>{t.start.mode}</legend>
    <div class="chips">
      <label class="chip">
        <input type="radio" name="mode" value="sort" bind:group={mode} />
        {t.start.modes.sort}
      </label>
      <label class="chip">
        <input type="radio" name="mode" value="revisit" bind:group={mode} />
        {t.start.modes.revisit}
      </label>
    </div>
  </fieldset>

  <div class="go">
    <button
      type="button"
      class="main"
      disabled={chosen === null || busy}
      onclick={begin}
    >
      {busy ? t.working : t.start.go}
    </button>
  </div>
</section>

<style>
  .notice {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    margin-bottom: 14px;
  }

  .notice :global(.icon) {
    margin-top: 3px;
    color: var(--acc);
  }

  .notice.warn {
    border-color: rgb(243 198 91 / 0.5);
  }

  .notice.warn :global(.icon) {
    color: var(--later);
  }

  .notice h2 {
    margin: 0 0 4px;
    font-size: 18px;
  }

  .notice p {
    margin: 0 0 10px;
  }

  .notice ul {
    margin: 0;
    padding-left: 18px;
  }

  .row {
    display: flex;
    gap: 10px;
  }

  fieldset {
    border: 0;
    margin: 26px 0 0;
    padding: 0;
  }

  legend {
    padding: 0;
    margin-bottom: 10px;
    font-weight: 500;
    font-size: 17px;
  }

  .places {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 10px;
  }

  .place {
    position: relative;
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 12px 14px;
    border: 1px solid var(--line2);
    border-radius: 12px;
    background: var(--s1);
    cursor: pointer;
    text-align: left;
  }

  .place:hover {
    background: var(--s2);
  }

  .place input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    cursor: pointer;
  }

  .place:has(:focus-visible) {
    outline: 2px solid var(--acc);
    outline-offset: 3px;
  }

  .place.chosen {
    border-color: var(--acc);
    background: rgb(61 219 176 / 0.1);
  }

  .place > span {
    display: grid;
  }

  .place .path {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .place.other {
    border-style: dashed;
    color: var(--mut);
  }
</style>
