<!--
  Menu (ux-design §8.13): role=menu with arrow keys, Home, End and typeahead (vectorlab keyboard).
  Items come from the action registry: icon 20 px, verb-first label, shortcut. Groups are split by
  hairlines (scope groups of ⋮). A checkbox item (Mit dem Finger schreiben) keeps its icon and shows
  its state as a box at the trailing edge, on and off.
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
    if (event.key === 'ArrowDown') next = (at + 1) % all.length;
    else if (event.key === 'ArrowUp') next = (at - 1 + all.length) % all.length;
    else if (event.key === 'Home') next = 0;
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
  {/each}
</Floating>

<style>
  .separator {
    height: 1px;
    margin: var(--space-4) 0;
    background: var(--border);
  }

  .item {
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

  .lead {
    display: inline-flex;
    width: var(--size-icon-menu);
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
