<!--
  An anchored popover (vectorlab surfaces: a task under 10 s stays next to where it started):
  role=dialog without a trap, Esc or a press outside closes it, focus returns to the trigger.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Edges, Placement, Rect } from '../lib/position';
  import Floating from './Floating.svelte';

  interface Props {
    anchor: HTMLElement | undefined;
    rect?: Rect | undefined;
    label: string;
    placement?: Placement | undefined;
    edges?: (() => Partial<Edges>) | undefined;
    fill?: boolean;
    autofocus?: boolean;
    onclose: () => void;
    children: Snippet;
  }

  let {
    anchor,
    rect,
    label,
    placement,
    edges,
    fill = false,
    autofocus = true,
    onclose,
    children,
  }: Props = $props();
</script>

<Floating
  {anchor}
  {rect}
  {placement}
  {edges}
  {fill}
  {autofocus}
  role="dialog"
  {label}
  onclose={() => onclose()}
>
  <div class="body">{@render children()}</div>
</Floating>

<style>
  .body {
    padding: var(--space-16);
  }
</style>
