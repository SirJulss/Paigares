<!--
  Menu (ux-design §8.13): role=menu with arrow keys, Home, End and typeahead (vectorlab keyboard).
  Items come from the action registry: icon 20 px, verb-first label, shortcut. Groups are split by
  hairlines (scope groups of ⋮). A checkbox item (Mit dem Finger schreiben) keeps its icon and shows
  its state as a box at the trailing edge, on and off. A group whose items all set `row` sits in one
  row (the editor's zoom: Verkleinern, Seitenbreite, Vergrößern, ux-design §8.13 "Zoom row"): an
  `icon` item shows its icon with a tooltip (name and shortcut) on hover and focus, a `label` item
  its label in the text column of the other rows and its shortcut at its end.
-->
<script lang="ts" module>
  import type { IconName } from '../actions/icons';

  export interface MenuItem {
    id: string;
    label: string;
    icon?: IconName | undefined;
    shortcut?: string | undefined;
    checked?: boolean;
    /** A destructive item: it goes last in its menu. */
    danger?: boolean;
    /** In a row with the rest of its group: show only the icon or only the label. */
    row?: 'icon' | 'label' | undefined;
    run: () => void;
  }
</script>

<script lang="ts">
  import Floating from './Floating.svelte';
  import Icon from './Icon.svelte';
  import Kbd from './Kbd.svelte';
  import type { Placement } from '../lib/position';

  interface Props {
    anchor: HTMLElement | undefined;
    label: string;
    groups: MenuItem[][];
    placement?: Placement | undefined;
    onclose: () => void;
  }

  let { anchor, label, groups, placement, onclose }: Props = $props();

  let panel: HTMLElement | undefined = $state();
  const shown = $derived(groups.filter((g) => g.length > 0));

  function items(): HTMLElement[] {
    return [...(panel?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? [])];
  }

  function keydown(event: KeyboardEvent) {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    let next = -1;
    const inRow = all[at]?.parentElement?.classList.contains('row') === true;
    if (event.key === 'ArrowDown' || (inRow && event.key === 'ArrowRight')) {
      next = (at + 1) % all.length;
    } else if (event.key === 'ArrowUp' || (inRow && event.key === 'ArrowLeft')) {
      next = (at - 1 + all.length) % all.length;
    } else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = all.length - 1;
    else if (event.key === 'Tab') {
      onclose();
      return;
    } else if (event.key.length === 1 && /\S/.test(event.key)) {
      const key = event.key.toLocaleLowerCase();
      next = all.findIndex(
        (el, i) => i > at && el.textContent?.trim().toLocaleLowerCase().startsWith(key),
      );
      if (next < 0) {
        next = all.findIndex((el) => el.textContent?.trim().toLocaleLowerCase().startsWith(key));
      }
    }
    if (next >= 0) {
      event.preventDefault();
      all[next]?.focus();
    }
  }

  function choose(item: MenuItem) {
    onclose();
    item.run();
  }
</script>

<Floating
  {anchor}
  {placement}
  role="menu"
  {label}
  onclose={() => onclose()}
  onkeydown={keydown}
  bind:panel
>
  {#each shown as group, g (g)}
    {#if g > 0}<div class="separator" role="separator"></div>{/if}
    {#if group.every((item) => item.row)}
      <div class="row" role="group">
        {#each group as item (item.id)}
          <button
            type="button"
            class={['item', 'in-row', { 'icon-only': item.row === 'icon' }]}
            role="menuitem"
            aria-label={item.row === 'icon' ? item.label : undefined}
            aria-keyshortcuts={item.shortcut?.replace('Mod', 'Control')}
            data-action={item.id}
            data-place="menu"
            tabindex="-1"
            onclick={() => choose(item)}
          >
            {#if item.row === 'icon'}
              {#if item.icon}<Icon name={item.icon} size="menu" />{/if}
              <span class="tip" aria-hidden="true">
                {item.label}{#if item.shortcut}<Kbd shortcut={item.shortcut} />{/if}
              </span>
            {:else}
              <span class="text">{item.label}</span>
              {#if item.shortcut}<span class="kbd"><Kbd shortcut={item.shortcut} /></span>{/if}
            {/if}
          </button>
        {/each}
      </div>
    {:else}
      {#each group as item (item.id)}
        <button
          type="button"
          class={['item', { danger: item.danger }]}
          role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
          aria-checked={item.checked}
          data-action={item.id}
          data-place="menu"
          tabindex="-1"
          onclick={() => choose(item)}
        >
          <span class="lead">
            {#if item.icon}<Icon name={item.icon} size="menu" />{/if}
          </span>
          <span class="text">{item.label}</span>
          {#if item.shortcut}<span class="kbd"><Kbd shortcut={item.shortcut} /></span>{/if}
          {#if item.checked !== undefined}
            <!-- The state at the trailing edge, on and off alike, so the item reads as a checkbox. -->
            <span class={['check', { on: item.checked }]}><Icon name="check" size="menu" /></span>
          {/if}
        </button>
      {/each}
    {/if}
  {/each}
</Floating>

<style>
  .separator {
    height: 1px;
    margin: var(--space-4) 0;
    background: var(--border);
  }

  /* The icon column: the icon, widened where a row's first icon target (48 on touch) would
     reach past 12 + icon + 12, so a row's label starts where every other row's text starts. */
  .item {
    --menu-lead: max(var(--size-icon-menu), calc(var(--size-target) - var(--space-12) * 2));

    display: flex;
    align-items: center;
    gap: var(--space-12);
    width: 100%;
    min-width: calc(var(--space-64) * 3.5);
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    padding: 0 var(--space-16) 0 var(--space-12);
    background: none;
    color: var(--text);
    font: var(--type-body);
    text-align: start;
    cursor: pointer;
  }

  .item:first-child {
    border-start-start-radius: var(--radius-float);
    border-start-end-radius: var(--radius-float);
  }

  .item:last-child {
    border-end-start-radius: var(--radius-float);
    border-end-end-radius: var(--radius-float);
  }

  .item:focus-visible {
    outline-offset: calc(var(--focus-width) * -1);
  }

  @media (hover: hover) and (pointer: fine) {
    .item:hover {
      background: var(--hover-overlay);
    }
  }

  .item:active {
    background: var(--pressed-overlay);
  }

  .danger {
    color: var(--danger);
  }

  /* A row of items: the icons keep a full target each, the label takes the rest. */
  .row {
    display: flex;
  }

  /* The icons sit where the list's icons and shortcuts sit, the label in the text column. */
  .in-row {
    position: relative;
    width: auto;
    min-width: var(--size-target);
    padding: 0;
    border-radius: var(--radius-control);
  }

  /* The label starts in the list's text column (12 + lead + 12) and shows its shortcut at its
     end, like the other rows; the icons show theirs in their names. */
  .in-row:not(.icon-only) {
    flex: 1;
    gap: var(--space-12);
    padding-inline: max(0px, calc(var(--space-12) * 2 + var(--menu-lead) - var(--size-target)))
      var(--space-8);
  }

  .icon-only:first-child {
    padding-inline-start: var(--space-12);
  }

  .icon-only:last-child {
    justify-content: flex-end;
    padding-inline-end: var(--space-16);
  }

  .icon-only {
    color: var(--text-muted);
  }

  /* The name of an icon in a row: on hover where a pointer can hover, and on keyboard focus. */
  .tip {
    position: absolute;
    bottom: calc(100% + var(--space-4));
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

  @media (hover: hover) and (pointer: fine) {
    .icon-only:hover .tip {
      display: inline-flex;
    }
  }

  .icon-only:focus-visible .tip {
    display: inline-flex;
  }

  .lead {
    display: inline-flex;
    flex: none;
    width: var(--menu-lead);
    color: var(--text-muted);
  }

  .danger .lead {
    color: inherit;
  }

  /* A checkbox: an empty box when off, the accent with a check when on (never colour alone). */
  .check {
    display: inline-flex;
    flex: none;
    box-sizing: border-box;
    width: var(--size-icon-menu);
    height: var(--size-icon-menu);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-paper);
    color: transparent;
  }

  .check.on {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--text-on-accent);
  }

  /* The check fills the box inside its border. */
  .check :global(.icon) {
    width: 100%;
    height: 100%;
  }

  .text {
    flex: 1;
  }

  .kbd {
    color: var(--text-muted);
  }

  /* A shortcut means nothing where the main pointer is a finger or a pen (phones, tablets). */
  @media (pointer: coarse) {
    .kbd {
      display: none;
    }
  }
</style>
