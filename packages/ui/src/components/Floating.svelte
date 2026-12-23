<!--
  A floating panel next to an anchor: the base of Menu, Popover and the selection toolbar's
  sub-panels (ux-design §8.13). Non-modal: the page stays usable, a press outside or Esc closes
  it, and focus returns to the trigger (vectorlab keyboard). It enters with opacity only, 150 ms,
  and with reduced motion at once (vectorlab motion, reduced-motion). A screen may keep it inside
  edges (a bar, the page's margins on a phone) and let it fill the width between them.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { onMount, tick } from 'svelte';
  import { placeNear, type Edges, type Placement, type Rect } from '../lib/position';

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
  /** Whether the focus is inside the panel (plain, not reactive: only the close reads it). */
  let held = false;

  function measure() {
    if (!panel) return;
    const box = rect ?? anchor?.getBoundingClientRect();
    if (!box) return;
    const limits = edges?.() ?? {};
    if (fill) {
      const next = { left: limits.left ?? 4, right: limits.right ?? 4 };
      if (next.left !== span?.left || next.right !== span.right) {
        // The width follows from the edges; its height is measured once it has it.
        span = next;
        x = next.left;
        void tick().then(measure);
        return;
      }
    }
    const size = panel.getBoundingClientRect();
    const at = placeNear(
      { x: box.x, y: box.y, width: box.width, height: box.height },
      { width: size.width, height: size.height },
      { width: innerWidth, height: innerHeight },
      preferred ?? { side: 'below', align: 'end' },
      4,
      limits,
    );
    x = at.x;
    y = at.y;
    placed = true;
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
  onfocusin={() => (held = true)}
  onfocusout={(event) => {
    // A focusout without a new target is the panel leaving the document (or the window losing
    // focus); only a move to another element outside means the focus went elsewhere.
    const to = event.relatedTarget as Node | null;
    if (to && !panel?.contains(to)) held = false;
  }}
>
  {@render children()}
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
    position: fixed;
    z-index: var(--z-menu);
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    background: var(--surface-raised);
    box-shadow: var(--shadow-2);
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
