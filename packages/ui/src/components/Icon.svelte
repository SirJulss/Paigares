<!--
  A Lucide icon (ISC) drawn from the build's icon set: 24 px in bars, 20 px in menus, stroke 1.75,
  currentColor (ux-design §8.11). Decorative: the control around it carries the name.
-->
<script lang="ts">
  import icons from 'virtual:paigares/icons';
  import type { IconName } from '../actions/icons';

  let { name, size = 'bar' }: { name: IconName; size?: 'bar' | 'menu' } = $props();

  const shapes = $derived(icons[name] ?? []);
</script>

<svg
  class={['icon', size]}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#each shapes as [tag, attributes], i (i)}
    <svelte:element this={tag} xmlns="http://www.w3.org/2000/svg" {...attributes} />
  {/each}
</svg>

<style>
  .icon {
    flex: none;
    stroke-width: var(--icon-stroke);
  }

  .bar {
    width: var(--size-icon);
    height: var(--size-icon);
  }

  .menu {
    width: var(--size-icon-menu);
    height: var(--size-icon-menu);
  }
</style>
