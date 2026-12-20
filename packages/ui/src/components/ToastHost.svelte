<!--
  The one toast (plan, Designsystem; ui-ux-passive): a polite live region that exists before the
  text, never takes focus, holds while hovered or focused, and has its action and a close button.
  It sits at the bottom centre on every width and every screen (plan, "Hinweise unten"): above
  the bottom bar where a phone screen has one (the editor's bar, the course's Mitschreiben and
  the library's main action carry `data-bottom-bar`), else above the window's bottom edge and
  its safe area. A toast at the top covered the first lines of handwriting. The region is
  fixed, so nothing moves when a toast appears. Errors stay.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { toasts } from '../lib/toast.svelte';
  import Icon from './Icon.svelte';

  const toast = $derived(toasts.current);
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
  .region {
    position: fixed;
    bottom: calc(var(--space-16) + env(safe-area-inset-bottom));
    left: 50%;
    z-index: var(--z-toast);
    display: flex;
    justify-content: center;
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-64) * 9));
    pointer-events: none;
    transform: translateX(-50%);
  }

  /* Phones, where a screen pins a bar or its main action to the foot: just above it, in thumb
     reach, so the toast covers neither. Wider screens have nothing pinned there. */
  @media (max-width: 599px), (max-height: 479px) {
    :global(body:has([data-bottom-bar])) .region {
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

  .detail {
    display: block;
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
