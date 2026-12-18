<script lang="ts" module>
  // Line icons drawn on a 24-pixel grid.
  const PATHS = {
    keep: "M5 12h14M13 6l6 6-6 6",
    out: "M19 12H5M11 6l-6 6 6 6",
    move: "M12 19V5M6 11l6-6 6 6",
    later: "M12 5v14M6 13l6 6 6-6",
    lock: "M7 11V8a5 5 0 0 1 10 0v3M6 11h12v9H6z",
    undo: "M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
    info: "M12 11v6M12 7.5v.5M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0",
    open: "M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5",
    explorer:
      "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    enter: "M9 18l6-6-6-6",
    up: "M15 18l-6-6 6-6",
    play: "M7 5v14l12-7z",
    pause: "M8 5v14M16 5v14",
    search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5",
    warn: "M12 9v4M12 16.5v.5M10.3 4.2 2.6 18a2 2 0 0 0 1.7 3h15.4a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z",
    check: "M5 13l4 4L19 7",
    trash: "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3",
    filter: "M4 5h16l-6 8v6l-4-2v-4z",
    close: "M6 6l12 12M18 6 6 18",
    file: "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5",
    folder:
      "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    link: "M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1",
    disk: "M3 6h18v12H3zM7 14h.01M3 10h18",
  } as const;

  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  aria-hidden="true"
  fill={name === "play" ? "currentColor" : "none"}
>
  <path d={PATHS[name]} />
</svg>

<style>
  .icon {
    flex: none;
    stroke: currentColor;
    stroke-width: 2.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
