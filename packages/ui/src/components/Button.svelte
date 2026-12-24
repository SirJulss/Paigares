<!--
  Button (ux-design §8.13): primary, secondary, danger, ghost or link. One primary per area;
  `quiet` takes the fill from a danger button that stands beside a safer way (as in a menu);
  labels are verb and object. The hit area is --size-target: 48 px with touch or pen, 40 px with
  a mouse only. State changes are instant: only transform and opacity may animate, and nothing
  here needs to.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  interface Props extends HTMLButtonAttributes {
    variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'link';
    /** A danger button without its fill, where the way back is the stronger one. */
    quiet?: boolean;
    ref?: HTMLButtonElement | undefined;
    children: Snippet;
  }

  let {
    variant = 'secondary',
    type = 'button',
    quiet = false,
    ref = $bindable(),
    children,
    ...rest
  }: Props = $props();
</script>

<button bind:this={ref} {...rest} {type} class={['button', variant, { quiet }, rest.class]}>
  {@render children()}
</button>

<style>
  .button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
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

  .danger {
    background: var(--danger);
    color: var(--text-on-danger);
  }

  .danger.quiet {
    border-color: var(--border-strong);
    background: none;
    color: var(--danger);
  }

  .ghost {
    color: var(--link);
  }

  /* A button whose call runs or whose data is still coming: it stays in its place, says so in
     its label where it can, keeps its focus, and a press does nothing. */
  .button[aria-disabled='true'] {
    cursor: progress;
  }

  /* Waiting for its data (not running a call): a quiet fill, so it does not look pressable. */
  .primary[aria-disabled='true']:not([aria-busy='true']) {
    background: var(--accent-soft);
    color: var(--text-muted);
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
    .primary:not([aria-disabled='true']):hover {
      background: var(--accent-hover);
    }

    .secondary:hover,
    .danger.quiet:hover,
    .ghost:hover {
      background: var(--hover-overlay);
    }

    .link:hover {
      color: var(--accent-hover);
    }
  }

  /* Pressed comes last, so it also shows under a hovering mouse. */
  .primary:not([aria-disabled='true']):active {
    background: var(--accent-pressed);
  }

  .secondary:active,
  .danger.quiet:active,
  .ghost:active {
    background: var(--pressed-overlay);
  }

  .link:active {
    color: var(--accent-pressed);
  }
</style>
