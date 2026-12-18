<script lang="ts">
  // The cards, one at a time: a swipe, a button or a key decides each one.
  import { onMount } from "svelte";
  import { api, onDeckNews } from "../api";
  import type { CardView } from "../bindings/CardView";
  import type { ChoiceName } from "../bindings/ChoiceName";
  import type { Filters } from "../bindings/Filters";
  import type { Verdict } from "../bindings/Verdict";
  import Card from "../components/Card.svelte";
  import FilterFields from "../components/FilterFields.svelte";
  import Icon from "../components/Icon.svelte";
  import Info from "../components/Info.svelte";
  import Picker from "../components/Picker.svelte";
  import Rename from "../components/Rename.svelte";
  import { kindOf, titleOf } from "../cardText";
  import { TABLE } from "../deck.svelte";
  import { i18n } from "../i18n/index.svelte";
  import { actionOf, directionOf, type Action } from "../keys";
  import { shell } from "../shell.svelte";
  import { asking, complain, refusal, toast } from "../ui.svelte";

  const t = $derived(i18n.t);
  const deck = shell.deck;
  const progress = $derived(deck.state?.progress ?? null);
  const batch = $derived(deck.state?.batch ?? null);
  const keys = $derived(shell.settings?.keys ?? null);

  /** How long a card takes to fly out, as in the style sheet. */
  const FLY_MILLIS = 340;
  const SHAKE_MILLIS = 320;
  /** How far a card is dragged before it shows where it is going. */
  const LEAN_DISTANCE = 12;
  const CHOICES: ChoiceName[] = ["out", "later", "move", "keep"];
  const ICONS = {
    keep: "keep",
    out: "out",
    move: "move",
    later: "later",
  } as const;

  /** Cards flying out, each with its own number: a card can fly twice. */
  let leaving = $state<
    { flight: number; card: CardView; choice: ChoiceName }[]
  >([]);
  let flights = 0;
  let drag = $state<{
    id: number;
    x: number;
    y: number;
    dx: number;
    dy: number;
  } | null>(null);
  let shaking = $state<number | null>(null);
  let playing = $state<number | null>(null);
  let picking = $state<CardView | null>(null);
  let naming = $state<CardView | null>(null);
  let showing = $state<CardView | null>(null);
  let filtering = $state<Filters | null>(null);
  let filterDialog: HTMLDialogElement | undefined = $state();

  const leaning = $derived(
    drag ? directionOf(drag.dx, drag.dy, LEAN_DISTANCE) : null,
  );
  const lean = $derived(
    drag ? Math.min(1, Math.hypot(drag.dx, drag.dy) / 90) : 0,
  );

  onMount(() => {
    const stop = onDeckNews(() => void deck.refill().catch(complain));
    return () => void stop.then((unlisten) => unlisten());
  });

  $effect(() => {
    if (filtering && filterDialog && !filterDialog.open)
      filterDialog.showModal();
  });

  function keyName(key: string): string {
    return t.deck.keyNames[key] ?? key.toUpperCase();
  }

  function shake(card: CardView) {
    shaking = card.id;
    setTimeout(() => (shaking = null), SHAKE_MILLIS);
  }

  function refuse(card: CardView, why: string) {
    shake(card);
    toast.say(why);
  }

  /** The card flies out at once; SwipeSort's answer comes after. */
  async function send(card: CardView, verdict: Verdict) {
    const flight = ++flights;
    const landed = () =>
      (leaving = leaving.filter((one) => one.flight !== flight));
    // A new name is a move to its own folder: it flies up too.
    const choice = verdict.kind === "rename" ? "move" : verdict.kind;
    leaving = [...leaving, { flight, card, choice }];
    setTimeout(landed, FLY_MILLIS);
    try {
      await deck.decide(card, verdict);
    } catch (error) {
      landed();
      await refused(card, verdict, error);
      return;
    }
    if (batch && batch.decided >= batch.size) shell.go({ name: "summary" });
  }

  async function refused(card: CardView, verdict: Verdict, error: unknown) {
    const code = refusal(error);
    if (
      code === "needsConfirmation" &&
      verdict.kind === "move" &&
      !verdict.confirmed
    ) {
      const yes = await asking.ask({
        title: t.deck.renameTitle,
        text: t.deck.renameAny,
        go: t.deck.renameGo,
      });
      if (yes) await send(card, { ...verdict, confirmed: true });
      return;
    }
    if (code === "locked") shake(card);
    complain(error);
  }

  async function act(choice: ChoiceName) {
    const card = deck.top;
    if (!card) return;
    switch (choice) {
      case "keep":
      case "later":
        return send(card, { kind: choice });
      case "out":
        return setAside(card);
      case "move":
        return move(card);
    }
  }

  async function setAside(card: CardView) {
    if (card.outLock) return refuse(card, t.lock(card.outLock));
    if (card.confirmOut) {
      const yes = await asking.ask({
        title: t.deck.outTitle,
        text: t.deck.outText,
        go: t.choice.out,
      });
      if (!yes) return;
    }
    return send(card, { kind: "out", confirmed: card.confirmOut });
  }

  async function move(card: CardView) {
    if (card.moveLock) return refuse(card, t.lock(card.moveLock));
    const suggestion = card.suggestion;
    // A guess is shown first in the picker, not followed blindly.
    if (!suggestion || suggestion.confidence === "low") {
      picking = card;
      return;
    }
    if (suggestion.rename) {
      const yes = await asking.ask({
        title: t.deck.renameTitle,
        text: t.deck.renameText(suggestion.rename),
        go: t.deck.renameGo,
      });
      if (!yes) return;
    }
    return send(card, {
      kind: "move",
      folder: null,
      name: null,
      confirmed: suggestion.rename !== null,
    });
  }

  function choose(card: CardView) {
    if (card.moveLock) return refuse(card, t.lock(card.moveLock));
    picking = card;
  }

  function picked(folder: string | null, name: string | null) {
    const card = picking;
    picking = null;
    if (card) void send(card, { kind: "move", folder, name, confirmed: false });
  }

  function rename(card: CardView) {
    if (card.kind === "group") return refuse(card, t.deck.renameGroup);
    if (card.moveLock) return refuse(card, t.lock(card.moveLock));
    naming = card;
  }

  function renamed(name: string) {
    const card = naming;
    naming = null;
    if (card) void send(card, { kind: "rename", name });
  }

  async function undo() {
    try {
      toast.say((await deck.undo()) ? t.deck.taken : t.deck.nothingToUndo);
    } catch (error) {
      complain(error);
    }
  }

  async function step(card: CardView) {
    if (!card.canEnter) return;
    playing = null;
    await deck.enter(card).catch(complain);
  }

  async function run(action: Action) {
    const card = deck.top;
    if (action === "undo") return undo();
    if (!card) return;
    switch (action) {
      case "keep":
      case "out":
      case "move":
      case "later":
        return act(action);
      case "choose":
        return choose(card);
      case "info":
        showing = card;
        return;
      case "open":
        if (card.canOpen) await api.openCard(card.id).catch(complain);
        return;
      case "explorer":
        await api.showCard(card.id).catch(complain);
        return;
      case "enter":
        return step(card);
      case "play":
        playing = playing === card.id ? null : card.id;
        return;
      case "rename":
        return rename(card);
    }
  }

  function pressed(event: KeyboardEvent) {
    if (
      !keys ||
      event.ctrlKey ||
      event.altKey ||
      event.metaKey ||
      event.defaultPrevented
    )
      return;
    if (document.querySelector("dialog[open]")) return;
    const target = event.target instanceof Element ? event.target : null;
    if (target?.closest("input, textarea, select, [contenteditable]")) return;
    // A focused button answers Enter and Space by itself.
    if (
      (event.key === "Enter" || event.key === " ") &&
      target?.closest("button, a")
    )
      return;
    const action = actionOf(event.key, keys);
    if (!action) return;
    event.preventDefault();
    void run(action);
  }

  function grab(event: PointerEvent, card: CardView) {
    if (event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    drag = { id: card.id, x: event.clientX, y: event.clientY, dx: 0, dy: 0 };
  }

  function pull(event: PointerEvent) {
    if (!drag) return;
    drag.dx = event.clientX - drag.x;
    drag.dy = event.clientY - drag.y;
  }

  function release() {
    if (!drag) return;
    const choice = directionOf(drag.dx, drag.dy);
    drag = null;
    if (choice) void act(choice);
  }

  async function up() {
    playing = null;
    await deck.leave().catch(complain);
  }

  async function end() {
    try {
      const counts = await api.endSession();
      deck.close();
      shell.go({ name: "ended", counts });
    } catch (error) {
      complain(error);
    }
  }

  async function filter(event: SubmitEvent) {
    event.preventDefault();
    const chosen = filtering;
    filterDialog?.close();
    if (chosen) await deck.filter($state.snapshot(chosen)).catch(complain);
  }

  function dragStyle(card: CardView): string | undefined {
    if (!drag || drag.id !== card.id) return undefined;
    return `transform: translate(${drag.dx}px, ${drag.dy}px) rotate(${drag.dx / 22}deg)`;
  }
</script>

<svelte:window onkeydown={pressed} />

<section class="play">
  {#if progress}
    <div class="where">
      {#if progress.inside.length > 0}
        <button type="button" class="ghost" onclick={up}>
          <Icon name="up" />{t.deck.up}
        </button>
      {/if}
      <span class="path">
        {[progress.folder, ...progress.inside].join(" › ")}
      </span>
      <button
        type="button"
        class="quiet"
        onclick={() =>
          (filtering = structuredClone($state.snapshot(progress.filters)))}
      >
        <Icon name="filter" size={16} />{t.deck.filters}
      </button>
    </div>
    {#if progress.goalReached}
      <p class="goal" role="status">
        <Icon name="check" />{t.deck.goalReached}
      </p>
    {/if}
  {/if}

  <!-- RF-101: the card on top is read aloud. -->
  <p class="visually-hidden" aria-live="polite">
    {#if deck.top}{kindOf(deck.top, t)}: {titleOf(deck.top, t)}{/if}
  </p>

  <div class="deck">
    {#each leaving as flying (flying.flight)}
      <article class="card gone {flying.choice}" aria-hidden="true">
        <Card card={flying.card} place={progress?.folder ?? ""} />
      </article>
    {/each}
    {#each deck.cards.slice(0, TABLE) as card, index (card.id)}
      <article
        class="card d{index}"
        class:drag={drag?.id === card.id}
        class:no-way={shaking === card.id}
        style={dragStyle(card)}
        aria-hidden={index > 0}
        onpointerdown={index === 0 ? (event) => grab(event, card) : undefined}
        onpointermove={index === 0 ? pull : undefined}
        onpointerup={index === 0 ? release : undefined}
        onpointercancel={() => (drag = null)}
        ondblclick={index === 0 ? () => step(card) : undefined}
      >
        <Card
          {card}
          place={progress?.folder ?? ""}
          playing={playing === card.id}
          ontoggle={index === 0 ? () => void run("play") : undefined}
        />
        {#if index === 0 && leaning}
          <div class="stamp {leaning}" style:opacity={lean}>
            <Icon name={ICONS[leaning]} />{t.choice[leaning]}
          </div>
        {/if}
      </article>
    {/each}
    {#if deck.cards.length === 0 && leaving.length === 0 && progress}
      <div class="empty">
        {#if progress.scanning}
          <p>{t.deck.waitingText}</p>
        {:else}
          <h2>{t.deck.emptyTitle}</h2>
          <p class="muted">{t.deck.emptyText}</p>
          {#if progress.hidden > 0}<p class="muted small">
              {t.deck.hidden(progress.hidden)}
            </p>{/if}
          <div class="go">
            {#if progress.inside.length > 0}
              <button type="button" class="ghost" onclick={up}>
                {t.deck.up}
              </button>
            {/if}
            {#if batch && batch.decided > 0}
              <button
                type="button"
                class="main"
                onclick={() => shell.go({ name: "summary" })}
              >
                {t.deck.applyNow(batch.decided)}
              </button>
            {/if}
            <button type="button" class="ghost" onclick={end}>
              {t.deck.end}
            </button>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <div class="acts">
    {#each CHOICES as choice (choice)}
      <button
        type="button"
        class={choice}
        disabled={!deck.top}
        aria-describedby="means-{choice}"
        onclick={() => act(choice)}
      >
        <Icon name={ICONS[choice]} />
        {t.choice[choice]}
        {#if keys}<small><kbd>{keyName(keys[choice])}</kbd></small>{/if}
        <span id="means-{choice}" class="visually-hidden">
          {t.choiceMeans[choice]}
        </span>
      </button>
    {/each}
  </div>

  <div class="more">
    <button type="button" disabled={!progress?.canUndo} onclick={undo}>
      {#if keys}<kbd>{keyName(keys.undo)}</kbd>{/if}{t.deck.undo}
    </button>
    {#if deck.top}
      {@const card = deck.top}
      <button type="button" onclick={() => choose(card)}>
        {#if keys}<kbd>{keyName(keys.choose)}</kbd>{/if}{t.deck.choose}
      </button>
      <button type="button" onclick={() => (showing = card)}>
        {#if keys}<kbd>{keyName(keys.info)}</kbd>{/if}{t.deck.info}
      </button>
      {#if card.canOpen}
        <button type="button" onclick={() => run("open")}>
          {#if keys}<kbd>{keyName(keys.open)}</kbd>{/if}{t.deck.open}
        </button>
      {/if}
      <button type="button" onclick={() => run("explorer")}>
        {#if keys}<kbd>{keyName(keys.explorer)}</kbd>{/if}{t.deck.explorer}
      </button>
      {#if card.canEnter}
        <button type="button" onclick={() => step(card)}>
          {#if keys}<kbd>{keyName(keys.enter)}</kbd>{/if}{t.deck.enter}
        </button>
      {/if}
      {#if card.kind !== "group"}
        <button type="button" onclick={() => rename(card)}>
          {#if keys}<kbd>{keyName(keys.rename)}</kbd>{/if}{t.deck.rename}
        </button>
      {/if}
      {#if card.preview === "audio" || card.preview === "video"}
        <button
          type="button"
          aria-pressed={playing === card.id}
          onclick={() => run("play")}
        >
          {#if keys}<kbd>{keyName(keys.play)}</kbd>{/if}{t.deck.play}
        </button>
      {/if}
    {/if}
  </div>
</section>

<footer>
  {#if progress}
    <div class="prog">
      <p>
        <span>{t.deck.cards}</span>
        <b>{progress.done} / {progress.done + progress.left}</b>
      </p>
      <div>
        <i
          style:width="{(progress.done /
            Math.max(1, progress.done + progress.left)) *
            100}%"
        ></i>
      </div>
    </div>
    {#if progress.scanning}<span>{t.deck.scanning}</span>{/if}
  {/if}
  {#if batch}
    <span>{t.deck.batch} <b>{batch.decided} / {batch.size}</b></span>
    <button
      type="button"
      class="ghost"
      disabled={batch.decided === 0}
      onclick={() => shell.go({ name: "summary" })}
    >
      {t.deck.applyNow(batch.decided)}
    </button>
  {/if}
  <button type="button" class="quiet" onclick={end}>{t.deck.end}</button>
</footer>

{#if picking}
  <Picker card={picking} onpick={picked} onclose={() => (picking = null)} />
{/if}
{#if naming}
  <Rename card={naming} onrename={renamed} onclose={() => (naming = null)} />
{/if}
{#if showing}
  <Info card={showing} onclose={() => (showing = null)} />
{/if}
{#if filtering}
  <dialog
    bind:this={filterDialog}
    class="filters"
    onclose={() => (filtering = null)}
  >
    <form onsubmit={filter}>
      <h2>{t.deck.filters}</h2>
      <FilterFields bind:filters={filtering} />
      <div class="go">
        <button type="submit" class="main">{t.deck.applyFilters}</button>
        <button
          type="button"
          class="ghost"
          onclick={() => filterDialog?.close()}
        >
          {t.cancel}
        </button>
      </div>
    </form>
  </dialog>
{/if}

<style>
  .play {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 14px 16px;
    min-height: 0;
  }

  .where {
    display: flex;
    align-items: center;
    gap: 12px;
    width: min(560px, 100%);
  }

  .where .path {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .where button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .goal {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 0;
    padding: 8px 14px;
    border-radius: 10px;
    background: rgb(61 219 176 / 0.12);
    color: var(--acc);
  }

  .deck {
    position: relative;
    width: min(560px, 100%);
    height: clamp(380px, calc(100dvh - 330px), 560px);
  }

  .card {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    background: var(--s1);
    border: 1px solid var(--line2);
    border-radius: 20px;
    overflow: hidden;
    box-shadow: 0 22px 55px rgb(0 0 0 / 0.5);
    transition:
      transform 0.26s cubic-bezier(0.2, 0.8, 0.2, 1),
      opacity 0.26s;
    touch-action: none;
    user-select: none;
  }

  .card.d0 {
    cursor: grab;
    z-index: 3;
  }

  .card.d1 {
    transform-origin: 50% 100%;
    transform: translateY(11px) scale(0.96);
    z-index: 2;
  }

  .card.d2 {
    transform-origin: 50% 100%;
    transform: translateY(22px) scale(0.92);
    z-index: 1;
  }

  .d1 > :global(*),
  .d2 > :global(*) {
    opacity: 0.22;
  }

  .drag {
    transition: none;
    cursor: grabbing;
  }

  .gone {
    z-index: 4;
    opacity: 0;
    transition-duration: 0.34s;
    pointer-events: none;
    animation: fly 0.34s forwards;
  }

  .gone.keep {
    --to: translate(120%, 4%) rotate(16deg);
  }

  .gone.out {
    --to: translate(-120%, 4%) rotate(-16deg);
  }

  .gone.move {
    --to: translateY(-115%) scale(0.85);
  }

  .gone.later {
    --to: translateY(110%) scale(0.9);
  }

  @keyframes fly {
    from {
      opacity: 1;
      transform: none;
    }
    to {
      opacity: 0;
      transform: var(--to);
    }
  }

  .no-way {
    animation: shake 0.32s;
  }

  @keyframes shake {
    25% {
      transform: translateX(-9px);
    }
    50% {
      transform: translateX(8px);
    }
    75% {
      transform: translateX(-4px);
    }
  }

  .stamp {
    position: absolute;
    z-index: 5;
    top: 26px;
    left: 50%;
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    border: 3px solid;
    border-radius: 10px;
    background: rgb(12 11 10 / 0.85);
    font: 700 20px/1.1 var(--disp);
    white-space: nowrap;
    pointer-events: none;
  }

  .stamp.keep,
  .acts .keep {
    --c: var(--keep);
  }

  .stamp.out,
  .acts .out {
    --c: var(--out);
  }

  .stamp.move,
  .acts .move {
    --c: var(--move);
  }

  .stamp.later,
  .acts .later {
    --c: var(--later);
  }

  .stamp {
    color: var(--c);
  }

  .empty {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    text-align: center;
    gap: 4px;
    border: 1px dashed var(--line2);
    border-radius: 20px;
    padding: 24px;
  }

  .empty h2,
  .empty p {
    margin: 0;
  }

  .acts {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
    width: min(560px, 100%);
    margin-top: 12px;
  }

  .acts button {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 3px;
    min-height: 62px;
    padding: 8px 4px;
    border-radius: 14px;
    font-size: 15px;
    font-weight: 500;
    line-height: 1.2;
    color: var(--c);
    border: 1px solid color-mix(in srgb, var(--c) 45%, transparent);
    background: color-mix(in srgb, var(--c) 8%, transparent);
  }

  .acts button:hover:not(:disabled) {
    background: color-mix(in srgb, var(--c) 20%, transparent);
  }

  .more {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0 18px;
  }

  .more button {
    border: 0;
    background: none;
    min-height: 40px;
    font-size: 14px;
    color: var(--mut);
  }

  .more button:hover:not(:disabled),
  .more [aria-pressed="true"] {
    color: var(--ink);
  }

  .more kbd {
    margin-right: 6px;
  }

  footer {
    display: flex;
    align-items: center;
    gap: 12px 28px;
    padding: 10px 24px;
    border-top: 1px solid var(--line);
    font-size: 14px;
    color: var(--mut);
  }

  footer b {
    color: var(--ink);
    font-weight: 500;
  }

  .prog {
    flex: 1;
    max-width: 400px;
  }

  .prog p {
    display: flex;
    justify-content: space-between;
    margin: 0 0 6px;
  }

  .prog div {
    height: 5px;
    border-radius: 3px;
    background: var(--s3);
    overflow: hidden;
  }

  .prog i {
    display: block;
    height: 100%;
    background: var(--acc);
    transition: width 0.26s;
  }

  footer > span:first-of-type {
    margin-left: auto;
  }

  .filters {
    width: min(620px, 92vw);
    padding: 22px 24px;
    border: 1px solid var(--line2);
    border-radius: 16px;
    background: var(--s1);
    color: var(--ink);
  }

  .filters::backdrop {
    background: rgb(0 0 0 / 0.6);
  }

  .filters h2 {
    margin: 0 0 14px;
    font-size: 22px;
  }
</style>
