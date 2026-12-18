<script lang="ts">
  import { i18n } from "../i18n/index.svelte";
  import { asking } from "../ui.svelte";

  let dialog: HTMLDialogElement | undefined = $state();

  $effect(() => {
    const question = asking.question;
    if (!dialog) return;
    if (question && !dialog.open) {
      dialog.showModal();
      // What cannot be taken back starts on "Cancel".
      dialog
        .querySelector<HTMLButtonElement>(question.danger ? ".no" : ".yes")
        ?.focus();
    }
    if (!question && dialog.open) dialog.close();
  });
</script>

<!-- A modal dialog keeps the focus inside, and Escape answers no. -->
<dialog
  bind:this={dialog}
  onclose={() => asking.answer(false)}
  aria-labelledby="ask-title"
>
  {#if asking.question}
    {@const question = asking.question}
    <h2 id="ask-title">{question.title}</h2>
    <p>{question.text}</p>
    {#if question.items?.length}
      <ul>
        {#each question.items as item, index (index)}
          <li>{item}</li>
        {/each}
      </ul>
    {/if}
    <div class="go">
      <button
        type="button"
        class="main yes"
        class:danger={question.danger}
        onclick={() => asking.answer(true)}
      >
        {question.go}
      </button>
      <button
        type="button"
        class="ghost no"
        onclick={() => asking.answer(false)}
      >
        {i18n.t.cancel}
      </button>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(520px, 92vw);
    padding: 24px 26px;
    border: 1px solid var(--line2);
    border-radius: 16px;
    background: var(--s1);
    color: var(--ink);
    box-shadow: 0 24px 60px rgb(0 0 0 / 0.6);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.6);
  }

  h2 {
    margin: 0 0 10px;
    font-size: 22px;
  }

  p {
    margin: 0;
    color: var(--mut);
  }

  ul {
    margin: 14px 0 0;
    padding-left: 20px;
    max-height: 40vh;
    overflow: auto;
  }
</style>
