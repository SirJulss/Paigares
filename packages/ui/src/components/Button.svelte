<!--
  Button (ux-design §8.13): primary, secondary, or link. One primary per area; labels are verb and
  object. The hit area is --size-target: 48 px with touch or pen, 40 px with a mouse only. State
  changes are instant: only transform and opacity may animate, and nothing here needs to.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  interface Props extends HTMLButtonAttributes {
    variant?: 'primary' | 'secondary' | 'link';
    children: Snippet;
  }

  let { variant = 'secondary', type = 'button', children, ...rest }: Props = $props();
</script>

<button {...rest} {type} class={['button', variant]}>{@render children()}</button>

<style>
  .button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: var(--size-target);
    margin: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-control);
    padding: 0 var(--space-16);
    background: none;
    font: var(--type-label);
    text-align: center;
    cursor: pointer;
    touch-action: manipulation;
    -webkit-tap-highlight-color: transparent;
  }

  .primary {
    background: var(--accent);
    color: var(--text-on-accent);
  }

  .secondary {
    border-color: var(--border-strong);
    color: var(--text);
  }

  /* A text action: the link colour, always underlined. The hit area keeps the target height;
     the text lines up with the text above it. */
  .link {
    justify-content: flex-start;
    padding: 0;
    color: var(--link);
    text-align: start;
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }

  /* Hover only where a pointer can hover (ux-design §8.13). */
  @media (hover: hover) and (pointer: fine) {
    .primary:hover {
      background: var(--accent-hover);
    }

    .secondary:hover {
      background: var(--hover-overlay);
    }

    .link:hover {
      color: var(--accent-hover);
    }
  }

  /* Pressed comes last, so it also shows under a hovering mouse. */
  .primary:active {
    background: var(--accent-pressed);
  }

  .secondary:active {
    background: var(--pressed-overlay);
  }

  .link:active {
    color: var(--accent-pressed);
  }
</style>
