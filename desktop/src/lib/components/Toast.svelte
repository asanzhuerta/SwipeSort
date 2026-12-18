<script lang="ts">
  import { toast } from "../ui.svelte";
</script>

<!-- Read aloud by screen readers too (RF-101). -->
<div
  class="toast"
  class:on={toast.text !== ""}
  role="status"
  aria-live="polite"
>
  {toast.text}
</div>

<style>
  .toast {
    position: fixed;
    left: 50%;
    bottom: 84px;
    translate: -50% 0;
    z-index: 20;
    width: max-content;
    max-width: min(560px, 92vw);
    padding: 11px 18px;
    border-radius: 10px;
    background: var(--s3);
    border: 1px solid var(--line2);
    box-shadow: 0 12px 30px rgb(0 0 0 / 0.5);
    font-size: 15px;
    opacity: 0;
    transition: opacity 0.16s;
    pointer-events: none;
  }

  .on {
    opacity: 1;
  }
</style>
