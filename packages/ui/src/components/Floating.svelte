<!--
  A floating panel next to an anchor: the base of Menu, Popover and the selection toolbar's
  sub-panels (ux-design §8.13). Non-modal: the page stays usable, a press outside or Esc closes
  it, and focus returns to the trigger (vectorlab keyboard). It enters with opacity only, 150 ms,
  and with reduced motion at once (vectorlab motion, reduced-motion). A screen may keep it inside
  edges (a bar, the page's margins on a phone) and let it fill the width between them.
  It is never taller than the room between its trigger and the window's edge, safe areas included:
  what does not fit scrolls inside it, and the page behind stays where it is (23 December 2026: on
  a phone held sideways the last entries of ⋮ were out of the window). A trigger in a toolbar
  counts as tall as its bar, so the panel starts beside the bar, not on it.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onMount, tick } from 'svelte';
  import { placeNear, roomNear, type Edges, type Placement, type Rect } from '../lib/position';
  import Icon from './Icon.svelte';

  interface Props {
    /** The trigger; focus returns to it. */
    anchor: HTMLElement | undefined;
    /** The rectangle to place against, when it is not the trigger's (a selection). */
    rect?: Rect | undefined;
    placement?: Placement | undefined;
    /** How close it may come to each window edge, read at every placement (bars move). */
    edges?: (() => Partial<Edges>) | undefined;
    /** Fill the width between the left and right edges (a phone's popovers). */
    fill?: boolean;
    role: 'menu' | 'dialog' | 'toolbar';
    label: string;
    onclose: (reason: 'escape' | 'outside' | 'select') => void;
    /** Focus the first focusable element on open. */
    autofocus?: boolean;
    /** Return focus to the anchor on close. */
    restoreFocus?: boolean;
    onkeydown?: (event: KeyboardEvent) => void;
    panel?: HTMLElement | undefined;
    children: Snippet;
  }

  let {
    anchor,
    rect,
    placement: preferred,
    edges,
    fill = false,
    role,
    label,
    onclose,
    autofocus = true,
    restoreFocus = true,
    onkeydown,
    panel = $bindable(),
    children,
  }: Props = $props();

  let x = $state(0);
  let y = $state(0);
  let placed = $state(false);
  /** The left and right edges a filling panel spans between. */
  let span: { left: number; right: number } | undefined = $state();
  /** The panel's content, and its height in px while it is taller than the room it has. */
  let content: HTMLElement | undefined = $state();
  let height: number | undefined = $state();
  /** Whether a panel that scrolls has more above and below what shows. */
  let more = $state({ above: false, below: false });
  /** Whether the focus is inside the panel (plain, not reactive: only the close reads it). */
  let held = false;

  /** The gap to the trigger, and to a window edge the screen says nothing about. */
  const GAP = 4;

  /** The box the panel opens beside: the trigger, as tall as the toolbar it stands in. */
  function triggerBox(): Rect | undefined {
    const own = anchor?.getBoundingClientRect();
    const bar = anchor?.closest('[role="toolbar"]')?.getBoundingClientRect();
    return own && bar ? { x: own.x, y: bar.y, width: own.width, height: bar.height } : own;
  }

  /** How close the panel may come to each edge: the screen's edges, and never a safe area. */
  function limitsOf(panel: HTMLElement): Edges {
    const own = edges?.() ?? {};
    const style = getComputedStyle(panel);
    const edge = (side: keyof Edges) =>
      Math.max(
        own[side] ?? GAP,
        (Number.parseFloat(style.getPropertyValue(`--safe-${side}`)) || 0) + GAP,
      );
    return { top: edge('top'), right: edge('right'), bottom: edge('bottom'), left: edge('left') };
  }

  function measure() {
    if (!panel || !content) return;
    const box = rect ?? triggerBox();
    if (!box) return;
    const limits = limitsOf(panel);
    if (fill) {
      const next = { left: limits.left, right: limits.right };
      if (next.left !== span?.left || next.right !== span.right) {
        // The width follows from the edges; its height is measured once it has it.
        span = next;
        x = next.left;
        void tick().then(measure);
        return;
      }
    }
    const size = panel.getBoundingClientRect();
    const view = { width: innerWidth, height: innerHeight };
    const want = preferred ?? { side: 'below', align: 'end' };
    const border = panel.offsetHeight - content.offsetHeight;
    const full = height === undefined ? size.height : content.scrollHeight + border;
    const { side, room } = roomNear(box, full, view, want.side, GAP, limits);
    const at = placeNear(
      box,
      { width: size.width, height: Math.min(full, room) },
      view,
      { ...want, side },
      GAP,
      limits,
    );
    x = at.x;
    y = at.y;
    placed = true;
    // `scrollHeight` is rounded: one pixel of play keeps a panel at the limit from flickering
    // between the two.
    const next = full > room + (height === undefined ? 1 : 0) ? room - border : undefined;
    if ((next === undefined) !== (height === undefined)) {
      // A scroll bar can change the width; and what has the focus stays in view.
      void tick().then(() => {
        measure();
        const active = document.activeElement;
        if (panel?.contains(active)) active?.scrollIntoView({ block: 'nearest' });
      });
    }
    height = next;
    void tick().then(look);
  }

  /** What is left to scroll at each end; a pixel of play, because heights are rounded. */
  function look() {
    if (!content) return;
    const { scrollTop, scrollHeight, clientHeight } = content;
    const above = height !== undefined && scrollTop > 1;
    const below = height !== undefined && scrollTop + clientHeight < scrollHeight - 1;
    if (above !== more.above || below !== more.below) more = { above, below };
  }

  $effect(() => {
    void rect;
    measure();
  });

  onMount(() => {
    const trigger = anchor;
    const outside = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (panel?.contains(target) || trigger?.contains(target)) return;
      onclose('outside');
    };
    // Tab leaves a panel that does not trap the focus, and Esc still belongs to it: it closes, and
    // the focus goes back to the trigger as from inside.
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      if (restoreFocus) trigger?.focus();
      onclose('escape');
    };
    document.addEventListener('pointerdown', outside, true);
    document.addEventListener('keydown', escape);
    addEventListener('resize', measure);
    void tick().then(() => {
      measure();
      if (autofocus) {
        panel
          ?.querySelector<HTMLElement>(
            '[role="menuitem"], [role="menuitemcheckbox"], button, input, select, [tabindex="0"]',
          )
          ?.focus();
      }
    });
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      document.removeEventListener('keydown', escape);
      removeEventListener('resize', measure);
      // By the time this runs the panel may already be out of the document, and the focus it
      // held has fallen to the body: give it back to the trigger in that case too.
      const active = document.activeElement;
      const lost = held && (active === null || active === document.body);
      if (restoreFocus && (lost || panel?.contains(active))) trigger?.focus();
    };
  });

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      onclose('escape');
      return;
    }
    onkeydown?.(event);
  }

  /** The wheel over a panel that has nothing to scroll does not move the page behind it. */
  function wheel(event: WheelEvent) {
    if (height === undefined && !event.ctrlKey) event.preventDefault();
  }
</script>

<div
  bind:this={panel}
  class={['floating', { placed }]}
  {role}
  aria-label={label}
  tabindex="-1"
  style:left="{x}px"
  style:right={span ? `${span.right}px` : undefined}
  style:top="{y}px"
  onkeydown={keydown}
  onwheel={wheel}
  onfocusin={() => (held = true)}
  onfocusout={(event) => {
    // A focusout without a new target is the panel leaving the document (or the window losing
    // focus); only a move to another element outside means the focus went elsewhere.
    const to = event.relatedTarget as Node | null;
    if (to && !panel?.contains(to)) held = false;
  }}
>
  <div
    bind:this={content}
    class={['content', { scrolls: height !== undefined }]}
    style:max-height={height === undefined ? undefined : `${height}px`}
    onscroll={look}
  >
    {@render children()}
  </div>
  {#if more.above}<span class="more above"><Icon name="chevron-up" size="menu" /></span>{/if}
  {#if more.below}<span class="more below"><Icon name="chevron-down" size="menu" /></span>{/if}
</div>

<style>
  /* Elevation (ux-design §8.10): the edge of everything that floats and a soft shadow on a light
     theme. A dark theme has no shadow, and its hairline (1.25:1 on the paper) was fainter than the
     paper's grid, so popovers, sheets and menus sank into the page (bar round 2 of 20 December
     2026); the strong border instead was the loudest line on the screen (design round of
     23 December 2026). --float-edge lies between, one edge for menus, cards, dialogs and sheets.
     The shadow and the dark themes' top highlight are two declarations: one list of both was
     invalid wherever either token is `none` (every theme), so neither ever showed. */
  .floating {
    --safe-top: env(safe-area-inset-top);
    --safe-right: env(safe-area-inset-right);
    --safe-bottom: env(safe-area-inset-bottom);
    --safe-left: env(safe-area-inset-left);

    position: fixed;
    z-index: var(--z-menu);
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    background: var(--surface-raised);
    box-shadow: var(--shadow-2);
    touch-action: none;
    opacity: 0;
  }

  .floating::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  .floating:focus {
    outline: none;
  }

  /* Only a panel taller than its room scrolls: a menu's tooltips reach over the edge of one that
     fits. The padding keeps the entry next to the focused one in view. */
  .scrolls {
    overflow-y: auto;
    touch-action: pan-y;
    overscroll-behavior: contain;
    border-radius: inherit;
    scroll-padding-block: var(--space-48);
  }

  /* An edge with more behind it says so with an arrow, as native menus do, because a touch screen
     shows no scroll bar. A press goes through it to the entry below. */
  .more {
    position: absolute;
    inset-inline: 0;
    display: flex;
    justify-content: center;
    background: var(--surface-raised);
    color: var(--text-muted);
    pointer-events: none;
  }

  .above {
    top: 0;
    border-start-start-radius: inherit;
    border-start-end-radius: inherit;
  }

  .below {
    bottom: 0;
    border-end-start-radius: inherit;
    border-end-end-radius: inherit;
  }

  .placed {
    opacity: 1;
    transition: opacity var(--motion-150) var(--ease-out);
  }

  @starting-style {
    .placed {
      opacity: 0;
    }
  }
</style>
