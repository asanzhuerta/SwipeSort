<script lang="ts">
  // A decision, with its colour and its icon: colour is never the only clue.
  import type { ChoiceName } from "../bindings/ChoiceName";
  import { i18n } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { choice }: { choice: ChoiceName } = $props();
</script>

<span class="choice {choice}">
  <Icon name={choice} size={16} />{i18n.t.choice[choice]}
</span>

<style>
  .choice {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 14px;
    font-weight: 500;
    white-space: nowrap;
  }

  .keep {
    color: var(--keep);
  }

  .out {
    color: var(--out);
  }

  .move {
    color: var(--move);
  }

  .later {
    color: var(--later);
  }
</style>
