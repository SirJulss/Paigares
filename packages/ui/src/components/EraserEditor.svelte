<!--
  The eraser's settings (plan: "nimmt ganze Striche oder schneidet genau, in 3 Größen"), shown
  when the active eraser is tapped. Both are content choices that apply at once.
-->
<script lang="ts">
  import type { EraserPrefs } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import Segmented from './Segmented.svelte';

  let { eraser, onchange }: { eraser: EraserPrefs; onchange: (eraser: EraserPrefs) => void } =
    $props();
</script>

<div class="editor">
  <Segmented
    label={m.eraser_mode()}
    options={[
      { value: 'stroke', label: m.eraser_stroke() },
      { value: 'precise', label: m.eraser_precise() },
    ]}
    value={eraser.mode}
    onchange={(mode) => onchange({ ...eraser, mode })}
  />
  <Segmented
    label={m.eraser_size()}
    options={[
      { value: 'small', label: m.size_small() },
      { value: 'medium', label: m.size_medium() },
      { value: 'large', label: m.size_large() },
    ]}
    value={eraser.size}
    onchange={(size) => onchange({ ...eraser, size })}
  />
</div>

<style>
  .editor {
    display: grid;
    gap: var(--space-16);
  }
</style>
