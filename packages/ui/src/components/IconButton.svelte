<!--
  IconButton (ux-design §8.13, vectorlab icon-buttons): square, the hit area is --size-target
  (48 px with touch or pen, 40 px with a mouse only). Its accessible name is the registry label;
  a real tooltip shows the same label and the shortcut on hover and keyboard focus (never
  `title`). Toggle buttons set aria-pressed; menu buttons aria-haspopup and aria-expanded.
  A menu button that holds the active tool (the editor's ⋮ with the Lasso on a phone) shows the
  pressed look through `active`, without turning into a toggle; its description says why. The
  pressed look is the accent's tint inside a hairline in the accent, so the active tool stands out
  from the bar by at least 3:1 in every theme (the accent passes 4.5:1 on the bar).
  A toggle whose next press opens its options (the active Stift and Textmarker) shows a small caret
  at its end, pointing where the options open (`caret`); such a button is 48 px wide also with a
  mouse. Where a mark such as the ink dot stands under the caret, the icon moves toward the start
  (`aside`), so both have a column of their own. Its tint stays while its options are open.
  On touch, where nothing hovers, a long press shows the tooltip and the lift does not run the
  action; a tap runs at once (lib/long-press.ts).
  A press puts the tooltip away until the pointer or the focus comes back: who pressed the button
  knows its name, and what the press opened belongs in view.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { IconName } from '../actions/icons';
  import Icon from './Icon.svelte';
  import Kbd from './Kbd.svelte';
  import { longPress } from '../lib/long-press';
  import { toasts } from '../lib/toast.svelte';

  interface Props {
    label: string;
    icon?: IconName | undefined;
    shortcut?: string | undefined;
    /** The registry id, for the beauty metrics and the tests. */
    action?: string;
    /** Where the counting rule puts it (`bar`, `slot`, `header`, `context`, …). */
    place?: string;
    pressed?: boolean | undefined;
    /** The pressed look without aria-pressed: the menu behind this button holds the active tool. */
    active?: boolean | undefined;
    haspopup?: 'menu' | 'dialog' | undefined;
    expanded?: boolean | undefined;
    /** `below-end`: under the button, flush with its end edge, for buttons at a row's end. */
    tooltip?: 'below' | 'below-end' | 'above' | 'none';
    /** Extra text for screen readers, such as the pen's tool and colour. */
    description?: string | undefined;
    /** A caret at the end: the next press opens options above or below. */
    caret?: 'up' | 'down' | undefined;
    /** Room for a caret (48 px wide also with a mouse), kept while the caret is away. */
    roomy?: boolean;
    /** The icon stands toward the start, clear of a column with a mark under the caret. */
    aside?: boolean;
    /** A second, quieter line of the tooltip; screen readers hear it as the description. */
    hint?: string | undefined;
    onclick?: (event: MouseEvent) => void;
    ref?: HTMLButtonElement | undefined;
    children?: Snippet;
  }

  let {
    label,
    icon,
    shortcut,
    action,
    place,
    pressed,
    active,
    haspopup,
    expanded,
    tooltip = 'below',
    description,
    caret,
    roomy = false,
    aside = false,
    hint,
    onclick,
    ref = $bindable(),
    children,
  }: Props = $props();

  const uid = $props.id();
  let held = $state(false);
  /** Pressed, and neither the pointer nor the focus has left since. */
  let used = $state(false);
  const press = longPress({
    penDown: () => toasts.penDown,
    show: () => (held = true),
    hide: () => (held = false),
  });
  /** Nothing on screen changes while the pen writes, not even a class (CLAUDE.md §3). */
  const use = (now: boolean) => {
    if (used !== now && !toasts.penDown) used = now;
  };
</script>

<span class={['wrap', { held, used }]}>
  <button
    bind:this={ref}
    type="button"
    class={['icon-button', { active, roomy, aside }]}
    aria-label={label}
    aria-pressed={pressed}
    aria-haspopup={haspopup}
    aria-expanded={haspopup ? (expanded ?? false) : undefined}
    aria-describedby={description || hint ? `${uid}-desc` : undefined}
    aria-keyshortcuts={shortcut ? shortcut.replace('Mod', 'Control') : undefined}
    data-action={action}
    data-place={place}
    onpointerdown={(event) => {
      if (tooltip !== 'none') press.down(event.pointerType);
    }}
    onpointerup={() => press.up()}
    onpointercancel={() => press.cancel()}
    onpointerleave={() => {
      press.cancel();
      use(false);
    }}
    oncontextmenu={(event) => {
      // A long touch opens no context menu; it shows the name.
      if (held || ('pointerType' in event && event.pointerType === 'touch')) {
        event.preventDefault();
      }
    }}
    onblur={() => use(false)}
    onclick={(event) => {
      if (press.swallowClick()) return;
      use(true);
      onclick?.(event);
    }}
  >
    {#if children}{@render children()}{:else if icon}<Icon name={icon} />{/if}
    {#if caret}
      <span class="caret" aria-hidden="true">
        <Icon name={caret === 'up' ? 'chevron-up' : 'chevron-down'} size="menu" />
      </span>
    {/if}
  </button>
  {#if description || hint}<span id="{uid}-desc" class="visually-hidden">
      {description ?? hint}
    </span>{/if}
  {#if tooltip !== 'none'}
    <span class={['tooltip', tooltip, { two: hint }]} aria-hidden="true">
      {#if hint}
        <span class="first">
          {label}{#if shortcut}<Kbd {shortcut} />{/if}
        </span>
        <span>{hint}</span>
      {:else}
        {label}{#if shortcut}<Kbd {shortcut} />{/if}
      {/if}
    </span>
  {/if}
</span>

<style>
  .wrap {
    position: relative;
    display: inline-flex;
  }

  .icon-button {
    display: inline-flex;
    position: relative;
    align-items: center;
    justify-content: center;
    width: var(--size-target);
    height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: 0;
    background: none;
    color: var(--text);
    cursor: pointer;
    touch-action: manipulation;
    -webkit-tap-highlight-color: transparent;
    -webkit-touch-callout: none;
    user-select: none;
  }

  .roomy {
    width: var(--space-48);
  }

  /* The icon stands 4 px toward the start: the caret and the ink dot at the end have a column of
     their own (round of 23 December 2026: icon, caret and ink dot crowded one box). Without a dot
     the icon stays in the middle; the eraser's upper corner is clear of the caret. */
  .aside {
    padding-inline-end: var(--space-8);
  }

  /* The tint alone is about 1.2:1 on a light bar; the hairline in the accent carries the state
     (bar round of 20 December 2026). Inset, so it never reads as the focus ring outside. */
  .icon-button[aria-pressed='true'],
  .icon-button.active {
    background: var(--accent-soft);
    color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  /* The caret at the button's end, level with the icon's top: the ink dot of the writing tools
     stands under it, in the same column. */
  .caret {
    position: absolute;
    top: calc(50% - var(--space-16));
    inset-inline-end: calc(var(--space-4) / 2);
    display: inline-flex;
    pointer-events: none;
  }

  /* 16 px, drawn with the bar icons' visual stroke (1.75 px at 24 px), so it reads at its size. */
  .caret :global(svg.icon) {
    width: var(--space-16);
    height: var(--space-16);
    stroke-width: calc(var(--icon-stroke) * 1.5);
  }

  .icon-button[aria-expanded='true'] {
    background: var(--pressed-overlay);
  }

  @media (hover: hover) and (pointer: fine) {
    .icon-button:hover {
      background: var(--hover-overlay);
    }

    .icon-button[aria-pressed='true']:hover,
    .icon-button.active:hover {
      background: var(--accent-soft);
    }
  }

  .icon-button:active {
    background: var(--pressed-overlay);
  }

  /* The active tool keeps its tint while it is pressed and while its options are open: the grey
     of an open menu read as a tool that was let go (round of 23 December 2026). */
  .icon-button[aria-pressed='true']:active,
  .icon-button[aria-pressed='true'][aria-expanded='true'] {
    background: var(--accent-soft);
  }

  /* The tooltip: on hover where a pointer can hover, and on keyboard focus. */
  .tooltip {
    position: absolute;
    left: 50%;
    z-index: var(--z-menu);
    display: none;
    align-items: center;
    gap: var(--space-8);
    border-radius: var(--radius-control);
    padding: var(--space-4) var(--space-8);
    background: var(--text);
    color: var(--bg);
    font: var(--type-secondary);
    white-space: nowrap;
    pointer-events: none;
    transform: translateX(-50%);
  }

  .below {
    top: calc(100% + var(--space-4));
  }

  /* A second line under the name: what the button is for (the Reinschrift's "LaTeX aus deiner
     Handschrift"). */
  .two {
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
  }

  .first {
    display: inline-flex;
    align-items: center;
    gap: var(--space-8);
  }

  .above {
    bottom: calc(100% + var(--space-4));
  }

  /* At the end of a row the centred tooltip would run off a phone's screen. */
  .below-end {
    top: calc(100% + var(--space-4));
    left: auto;
    inset-inline-end: 0;
    transform: none;
  }

  @media (hover: hover) and (pointer: fine) {
    .wrap:hover .tooltip {
      display: inline-flex;
    }
  }

  .wrap:has(.icon-button:focus-visible) .tooltip,
  .wrap.held .tooltip {
    display: inline-flex;
  }

  /* A press ends it, and an open menu or popover replaces it. */
  .wrap.used .tooltip,
  .wrap:has(.icon-button[aria-expanded='true']) .tooltip {
    display: none;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
