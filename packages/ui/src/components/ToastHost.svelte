<!--
  The one toast (plan, Designsystem; ui-ux-passive): a polite live region that exists before the
  text, never takes focus, holds while hovered or focused, and has its action and a close button.
  It sits at the bottom centre on every width and every screen (plan, "Hinweise unten";
  Notices.svelte): a toast at the top covered the first lines of handwriting. Errors stay.
  On a phone a toast with actions gives its text the full width and the actions the row below:
  next to two buttons "12 Seiten zu Vorlesung 8 hinzugefügt" had two or three words a line.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { toasts } from '../lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { shown = true }: { shown?: boolean } = $props();

  const toast = $derived(shown ? toasts.current : undefined);
</script>

<div class="region" role="status" aria-live="polite">
  {#if toast}
    {#key toast.id}
      <div
        class={['toast', { error: toast.error }]}
        role="group"
        onpointerenter={() => toasts.pause(true)}
        onpointerleave={() => toasts.pause(false)}
        onfocusin={() => toasts.pause(true)}
        onfocusout={() => toasts.pause(false)}
      >
        <p>
          {toast.message}
          {#if toast.detail}<span class="detail">{toast.detail}</span>{/if}
        </p>
        {#if toast.secondary}
          <button
            type="button"
            class="action"
            onclick={() => void toasts.act(toast.id, 'secondary')}
          >
            {toast.secondary.label}
          </button>
        {/if}
        {#if toast.action}
          <button type="button" class="action" onclick={() => void toasts.act(toast.id)}>
            {toast.action.label}
          </button>
        {/if}
        <button
          type="button"
          class="close"
          aria-label={m.action_close()}
          onclick={() => toasts.dismiss(toast.id)}
        >
          <Icon name="x" size="menu" />
        </button>
      </div>
    {/key}
  {/if}
</div>

<style>
  /* Notices.svelte places the region: at the bottom centre, above the cards where they share the
     width. */
  .region {
    display: flex;
    justify-content: center;
    width: min(100%, calc(var(--space-64) * 9));
    pointer-events: none;
  }

  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    max-width: 100%;
    border-radius: var(--radius-float);
    padding: var(--space-4) var(--space-4) var(--space-4) var(--space-16);
    background: var(--text);
    color: var(--bg);
    pointer-events: auto;
    box-shadow: var(--shadow-2);
    animation: enter var(--motion-150) var(--ease-out);
  }

  .error {
    background: var(--danger);
    color: var(--text-on-danger);
  }

  p {
    flex: 1;
    padding: var(--space-8) 0;
    font: var(--type-secondary);
  }

  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--size-target);
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: 0 var(--space-8);
    background: none;
    color: inherit;
    font: var(--type-label);
    cursor: pointer;
  }

  .detail {
    display: block;
  }

  /* Phones: the text over the full width, the buttons in the row below, the first one's label on
     the text's edge and Schließen at the end. */
  @media (max-width: 599px) {
    .toast:has(.action) {
      flex-wrap: wrap;
      width: 100%;
      row-gap: 0;
    }

    .toast:has(.action) p {
      flex-basis: 100%;
      padding-block-end: 0;
      padding-inline-end: var(--space-12);
    }

    p + .action {
      margin-inline-start: calc(var(--space-8) * -1);
    }

    .action ~ .close {
      margin-inline-start: auto;
    }
  }

  .action {
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }

  button:focus-visible {
    outline-color: currentColor;
  }

  @keyframes enter {
    from {
      opacity: 0;
    }
  }
</style>
