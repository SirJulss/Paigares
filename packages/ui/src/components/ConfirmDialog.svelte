<!--
  The confirmation for what cannot be undone (plan: "Dialoge gibt es nur für Unumkehrbares";
  vectorlab surfaces): the title names the item, the text says it cannot be undone, Abbrechen
  has the first focus, the danger button names the action. A native modal <dialog> traps focus
  and closes on Esc; focus returns to the trigger. An error stays inside the dialog.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import Button from './Button.svelte';

  interface Props {
    title: string;
    body: string;
    confirm: string;
    /** Runs the action; a rejection keeps the dialog open with an error. */
    onconfirm: () => Promise<void>;
    onclose: () => void;
  }

  let { title, body, confirm, onconfirm, onclose }: Props = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let cancel: HTMLButtonElement | undefined = $state();
  let busy = $state(false);
  let failed = $state(false);
  const uid = $props.id();

  onMount(() => {
    const trigger = document.activeElement as HTMLElement | null;
    dialog?.showModal();
    cancel?.focus();
    return () => trigger?.focus();
  });

  async function run() {
    if (busy) return;
    busy = true;
    failed = false;
    try {
      await onconfirm();
      dialog?.close();
      onclose();
    } catch {
      failed = true;
    } finally {
      busy = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  role="alertdialog"
  aria-labelledby="{uid}-title"
  aria-describedby="{uid}-body"
  oncancel={(event) => {
    event.preventDefault();
    if (!busy) onclose();
  }}
>
  <h2 id="{uid}-title">{title}</h2>
  <p id="{uid}-body">{body}</p>
  {#if failed}<p class="error" role="alert">{m.error_generic()}</p>{/if}
  <div class="buttons">
    <Button variant="secondary" bind:ref={cancel} onclick={() => onclose()}>
      {m.action_cancel()}
    </Button>
    <Button variant="danger" aria-busy={busy} onclick={run}>{confirm}</Button>
  </div>
</dialog>

<style>
  dialog {
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-64) * 7));
    border: 1px solid var(--border);
    border-radius: var(--radius-float);
    padding: var(--space-24);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-3), var(--edge-highlight);
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  h2 {
    font: var(--type-h3);
  }

  p {
    margin-top: var(--space-8);
    color: var(--text-muted);
  }

  .error {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-12);
    margin-top: var(--space-24);
  }

  @media (max-width: 599px) {
    .buttons {
      flex-direction: column-reverse;
      align-items: stretch;
    }
  }
</style>
