<!--
  The one toast (plan, Designsystem; ui-ux-passive): a polite live region that exists before the
  text, never takes focus, holds while hovered or focused, and has its action and a close button.
  Compact (by CSS, whatever the host asks): above the bottom bar. Medium and expanded: top
  centre below the editor's bar; on every other screen at the bottom, because their header's
  meta line sits where a top toast would land and is often what the toast is about. Errors
  stay.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { router } from '../lib/router.svelte';
  import { toasts } from '../lib/toast.svelte';
  import Icon from './Icon.svelte';

  let { position = 'top' }: { position?: 'top' | 'bottom' } = $props();
  const toast = $derived(toasts.current);
  const place = $derived(router.route.name === 'editor' ? position : 'bottom');
</script>

<div class={['region', place]} role="status" aria-live="polite">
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
        <p>{toast.message}</p>
        {#if toast.action}
          {@const action = toast.action}
          <button
            type="button"
            class="action"
            onclick={() => {
              toasts.dismiss(toast.id);
              void action.run();
            }}
          >
            {action.label}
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
  .region {
    position: fixed;
    left: 50%;
    z-index: var(--z-toast);
    display: flex;
    justify-content: center;
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-64) * 9));
    pointer-events: none;
    transform: translateX(-50%);
  }

  .top {
    top: calc(var(--bar-top) + var(--space-8));
  }

  .bottom {
    bottom: calc(var(--bar-bottom) + var(--space-8) + env(safe-area-inset-bottom));
  }

  /* Compact widths always take the bottom (ux-design §8.13, Toast: "compact: above the bottom
     bar"), in thumb reach and off the header's title and meta line. */
  @media (max-width: 599px), (max-height: 479px) {
    .top {
      top: auto;
      bottom: calc(var(--bar-bottom) + var(--space-8) + env(safe-area-inset-bottom));
    }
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
