<script lang="ts">
  // What a card shows of itself. Files are shown, never run (RF-34): media
  // comes through the swipesort protocol, PDFs are drawn by pdf.js and text is
  // read by SwipeSort, not by the page.
  import { api, cardUrl } from "../api";
  import type { CardView } from "../bindings/CardView";
  import type { FolderSummary } from "../bindings/FolderSummary";
  import { formatBytes, formatClock } from "../format";
  import { i18n } from "../i18n/index.svelte";
  import { drawFirstPage } from "../pdf";
  import Icon from "./Icon.svelte";

  let {
    card,
    playing = false,
    ontoggle,
  }: {
    card: CardView;
    playing?: boolean;
    /** Plays or pauses the card; only the card on top has it. */
    ontoggle?: (() => void) | undefined;
  } = $props();

  const t = $derived(i18n.t);
  const MOSAIC = 12;
  const COLOURS = [
    "#3ddbb0",
    "#8ab0ff",
    "#f3c65b",
    "#ff8370",
    "#c9a6ff",
    "#8a7f70",
  ];

  let media: HTMLMediaElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let text = $state<string | null>(null);
  let summary = $state<FolderSummary | null>(null);
  let broken = $state(false);
  let played = $state(0);
  let length = $state(0);
  const sounding = $derived(
    card.category === "audio" || card.category === "video",
  );

  /** The card is dragged from anywhere but its controls. */
  function keep(event: PointerEvent) {
    event.stopPropagation();
  }

  /** Jumps to where the bar was touched. */
  function seek(event: PointerEvent) {
    event.stopPropagation();
    const track = event.currentTarget as HTMLElement;
    const box = track.getBoundingClientRect();
    if (!media || !Number.isFinite(length) || length <= 0 || box.width <= 0)
      return;
    const share = Math.min(
      1,
      Math.max(0, (event.clientX - box.left) / box.width),
    );
    media.currentTime = share * length;
  }

  // Cards come out silent (section 2): the sound starts only when asked.
  $effect(() => {
    if (!media) return;
    media.muted = !playing;
    if (playing) media.play().catch(() => (broken = true));
    else media.pause();
  });

  $effect(() => {
    const id = card.id;
    if (card.preview === "text") {
      api.cardText(id).then(
        (found) => (text = found),
        () => (broken = true),
      );
    }
    if (card.preview === "folder") {
      api.folderSummary(id).then(
        (found) => (summary = found),
        () => (broken = true),
      );
    }
  });

  $effect(() => {
    if (card.preview !== "pdf" || !canvas) return;
    const target = canvas;
    api
      .cardPdf(card.id)
      .then((data) => drawFirstPage(data, target, roomOf(target)))
      .catch(() => (broken = true));
  });

  /** The numbers of the pictures to show: 0, 1, 2… */
  const pictures = $derived.by(() => {
    const shown =
      card.preview === "mosaic"
        ? Math.min(card.group?.count ?? 0, MOSAIC)
        : Math.min(summary?.pictures ?? 0, 8);
    return Array.from({ length: shown }, (_, index) => index);
  });
  /** The room of the picture: the card without a small margin. */
  function roomOf(canvas: HTMLCanvasElement) {
    const box = canvas.parentElement?.getBoundingClientRect();
    const MARGIN = 16;
    return {
      width: Math.max(1, (box?.width ?? 400) - MARGIN),
      height: Math.max(1, (box?.height ?? 300) - MARGIN),
    };
  }

  /** «37 %», or «<1 %» for what is there but takes almost nothing. */
  function share(bytes: number): string {
    const percent = (bytes / totalBytes) * 100;
    return percent > 0 && percent < 1 ? "<1 %" : `${Math.round(percent)} %`;
  }

  const totalBytes = $derived(
    summary?.kinds.reduce((sum, kind) => sum + kind.bytes, 0) ?? 0,
  );
</script>

{#snippet clock()}
  <div class="clock">
    <span>{formatClock(played)} / {formatClock(length)}</span>
    {#if ontoggle}
      <div class="track" aria-hidden="true" onpointerdown={seek}>
        <i style:width="{length > 0 ? (played / length) * 100 : 0}%"></i>
      </div>
    {/if}
  </div>
{/snippet}

{#snippet toggle(size: number)}
  {#if ontoggle}
    <button
      type="button"
      class="toggle"
      aria-label={t.deck.play}
      aria-pressed={playing}
      onpointerdown={keep}
      onclick={ontoggle}
    >
      <Icon name={playing ? "pause" : "play"} {size} />
    </button>
  {:else}
    <Icon name="play" {size} />
  {/if}
{/snippet}

{#if broken || card.preview === "none"}
  <div class="plain">
    <Icon
      name={card.kind === "file"
        ? "file"
        : card.kind === "link"
          ? "link"
          : "folder"}
      size={64}
    />
    {#if card.extension}<span class="ext">.{card.extension}</span>{/if}
    {#if sounding && card.kind === "file"}
      <p class="why">{t.deck.cannotPlay(t.deck.open)}</p>
    {/if}
  </div>
{:else if card.preview === "image"}
  <img
    class="whole"
    src={cardUrl(card.id)}
    alt=""
    draggable="false"
    onerror={() => (broken = true)}
  />
{:else if card.preview === "video"}
  <video
    class="whole"
    bind:this={media}
    bind:currentTime={played}
    bind:duration={length}
    src={cardUrl(card.id)}
    muted
    playsinline
    preload="metadata"
    onerror={() => (broken = true)}
  ></video>
  {#if ontoggle}
    <div class="controls">
      {@render toggle(22)}
      {@render clock()}
    </div>
  {/if}
{:else if card.preview === "audio"}
  <div class="plain">
    {@render toggle(56)}
    <span class="ext">.{card.extension}</span>
    {@render clock()}
    <audio
      bind:this={media}
      bind:currentTime={played}
      bind:duration={length}
      src={cardUrl(card.id)}
      preload="metadata"
      onerror={() => (broken = true)}
    ></audio>
  </div>
{:else if card.preview === "pdf"}
  <canvas bind:this={canvas} class="page"></canvas>
{:else if card.preview === "text"}
  <pre>{text ?? ""}</pre>
{:else if card.preview === "mosaic"}
  <div class="mosaic">
    {#each pictures as index (index)}
      <img
        src={cardUrl(card.id, index)}
        alt=""
        draggable="false"
        loading="lazy"
      />
    {/each}
  </div>
{:else if card.preview === "folder"}
  <div class="folder">
    {#if summary}
      {#if pictures.length > 0}
        <div class="mosaic small">
          {#each pictures as index (index)}
            <img
              src={cardUrl(card.id, index)}
              alt=""
              draggable="false"
              loading="lazy"
            />
          {/each}
        </div>
      {/if}
      {#if totalBytes > 0}
        <div class="bar" aria-hidden="true">
          {#each summary.kinds.slice(0, COLOURS.length) as kind, index (kind.category)}
            <i
              style:width="{(kind.bytes / totalBytes) * 100}%"
              style:background={COLOURS[index]}
            ></i>
          {/each}
        </div>
        <ul class="key">
          {#each summary.kinds.slice(0, COLOURS.length) as kind, index (kind.category)}
            <li>
              <i style:background={COLOURS[index]}></i>{t.categories[
                kind.category
              ]}
              {share(kind.bytes)}
            </li>
          {/each}
        </ul>
      {/if}
      <ul class="list">
        {#each summary.biggest as big (big.name)}
          <li>
            <b>{big.name}</b><span>{formatBytes(big.bytes, t.locale)}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <Icon name="folder" size={64} />
    {/if}
  </div>
{/if}

<style>
  img {
    display: block;
    user-select: none;
  }

  /* The whole picture fits in the card, however tall it is. */
  .whole {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .page {
    display: block;
    background: #fff;
  }

  .plain {
    display: grid;
    justify-items: center;
    gap: 10px;
    color: var(--mut);
  }

  .ext {
    font: 600 28px/1 var(--disp);
    color: var(--ink);
  }

  .why {
    max-width: 30ch;
    margin: 0;
    text-align: center;
    font-size: 14px;
    line-height: 1.4;
  }

  .toggle {
    display: grid;
    place-items: center;
    padding: 10px;
    border: 1px solid var(--line2);
    border-radius: 50%;
    background: rgb(255 255 255 / 0.04);
    color: var(--ink);
    cursor: pointer;
  }

  .toggle:hover,
  .toggle[aria-pressed="true"] {
    border-color: var(--keep);
    color: var(--keep);
  }

  .clock {
    display: grid;
    justify-items: center;
    gap: 8px;
    font: 13px/1 var(--mono);
    font-variant-numeric: tabular-nums;
  }

  /* Tall enough to be touched; the line in it is thin. */
  .track {
    width: min(260px, 60vw);
    padding: 7px 0;
    cursor: pointer;
    background: linear-gradient(var(--line2), var(--line2)) center / 100% 4px
      no-repeat;
  }

  .track i {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--keep);
  }

  .controls {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 12px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 12px 6px 6px;
    border-radius: 999px;
    background: rgb(12 11 10 / 0.82);
    color: var(--mut);
  }

  .controls .toggle {
    padding: 6px;
  }

  .controls .clock {
    flex: 1;
    grid-template-columns: auto 1fr;
    align-items: center;
  }

  .controls .track {
    width: 100%;
  }

  pre {
    align-self: start;
    width: 100%;
    height: 100%;
    margin: 0;
    padding: 46px 20px 16px;
    overflow: hidden;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font: 13px/1.5 var(--mono);
    color: var(--mut);
  }

  .mosaic {
    width: 100%;
    height: 100%;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    grid-auto-rows: 1fr;
    gap: 4px;
    padding: 4px;
  }

  .mosaic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: 4px;
    background: var(--s2);
  }

  .mosaic.small {
    height: 90px;
    grid-template-columns: repeat(8, 1fr);
    padding: 0;
  }

  .folder {
    width: min(440px, 88%);
    display: grid;
    gap: 12px;
    padding-top: 30px;
  }

  .bar {
    display: flex;
    gap: 2px;
    height: 14px;
    border-radius: 7px;
    overflow: hidden;
  }

  .key {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 16px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
    color: var(--mut);
  }

  .key i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 2px;
    margin-right: 6px;
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    font: 13px/1.9 var(--mono);
    color: var(--mut);
  }

  .list li {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    border-bottom: 1px solid var(--line);
  }

  .list b {
    font-weight: 400;
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
