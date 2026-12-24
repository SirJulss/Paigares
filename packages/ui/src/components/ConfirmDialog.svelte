<!--
  The confirmation for what cannot be undone (plan: "Dialoge gibt es nur für Unumkehrbares";
  vectorlab surfaces): the title names the item, the text says it cannot be undone, Abbrechen
  (or `cancel`) has the first focus, the danger button names the action. A native modal <dialog>
  traps focus and closes on Esc; focus returns to the trigger. An error stays inside the dialog.
  Centred from 600 px up; a bottom sheet below.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import Button from './Button.svelte';

  interface Props {
    title: string;
    body: string;
    confirm: string;
    /** The way back, where Abbrechen does not say what happens. */
    cancel?: string;
    /** The way back loses nothing and is the one to take: the filled button, at the end. */
    stay?: boolean;
    /** Runs the action; a rejection keeps the dialog open with an error. */
    onconfirm: () => Promise<void>;
    onclose: () => void;
  }

  let { title, body, confirm, cancel, stay = false, onconfirm, onclose }: Props = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let back: HTMLButtonElement | undefined = $state();
  let busy = $state(false);
  let failed = $state(false);
  const uid = $props.id();

  onMount(() => {
    const trigger = document.activeElement as HTMLElement | null;
    dialog?.showModal();
    back?.focus();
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
  <div class={['buttons', { stay }]}>
    {#if !stay}{@render wayBack('secondary')}{/if}
    <Button variant="danger" quiet={stay} aria-busy={busy} onclick={run}>{confirm}</Button>
    {#if stay}{@render wayBack('primary')}{/if}
  </div>
</dialog>

{#snippet wayBack(variant: 'primary' | 'secondary')}
  <Button {variant} bind:ref={back} onclick={() => onclose()}>
    {cancel ?? m.action_cancel()}
  </Button>
{/snippet}

<style>
  dialog {
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-64) * 7));
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    padding: var(--space-24);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-3);
  }

  /* The dark themes' top highlight on its own layer: light themes set --edge-highlight to none,
   * dark themes --shadow-3, and none cannot stand in a shadow list. showModal() makes the dialog
   * position: fixed, so it holds this layer without a position of its own. */
  dialog::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  h2 {
    font: var(--type-h3);
    text-wrap: balance;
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

  /* Compact widths: a bottom sheet, so both buttons sit within thumb reach (plan: on compact
   * widths a panel becomes a sheet). The danger action stacks on top, Abbrechen sits lowest,
   * nearest the thumb. */
  @media (max-width: 599px) {
    dialog {
      width: 100%;
      max-width: none;
      margin: auto 0 0;
      border-width: 1px 0 0;
      border-radius: var(--radius-float) var(--radius-float) 0 0;
      padding-bottom: max(var(--space-24), env(safe-area-inset-bottom));
      /* No shadow on the sheet; its top highlight stays on ::after. */
      box-shadow: none;
      animation: rise var(--motion-200) var(--ease-out);
    }

    .buttons {
      flex-direction: column-reverse;
      align-items: stretch;
    }

    .buttons.stay {
      flex-direction: column;
    }
  }

  @keyframes rise {
    from {
      transform: translateY(var(--space-24));
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    dialog {
      animation: none;
    }
  }
</style>
