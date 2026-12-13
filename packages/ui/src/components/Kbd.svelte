<!--
  A shortcut as people read it (Strg+Umschalt+Z, ⌘⇧Z), in the tooltip or a menu row. It takes the
  colour of its row (text-muted in menus) at full opacity: at 12 px it needs 4.5:1.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { describe } from '../lib/shortcut';

  let { shortcut }: { shortcut: string } = $props();

  const text = $derived(
    describe(shortcut, {
      mod: m.kbd_mod(),
      shift: m.kbd_shift(),
      alt: m.kbd_alt(),
      delete: m.kbd_delete(),
      escape: m.kbd_escape(),
    }),
  );
</script>

<kbd>{text}</kbd>

<style>
  kbd {
    font: var(--type-meta);
    font-variant-numeric: tabular-nums;
  }
</style>
