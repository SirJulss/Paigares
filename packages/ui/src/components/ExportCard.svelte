<!--
  The export's card at the bottom end of the window (export.md, "Progress"; StatusCard, the same
  as the PDF import's): the section, "Seite 4 von 12", a 4 px bar and Abbrechen while the file is
  written; in its place, when the export failed, what happened, what is safe and one way out,
  until it is closed. The card changes only with the pen up (lib/export.svelte.ts holds what
  arrives under the pen).
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { exports } from '../lib/export.svelte';
  import type { Locale } from '../lib/locale';
  import Button from './Button.svelte';
  import StatusCard from './StatusCard.svelte';

  let { locale }: { locale: Locale } = $props();

  const phase = $derived(exports.phase);
  /** Screen readers hear the progress every 10 pages, not every page (pdf-import.md, 10). */
  const spoken = $derived(
    phase?.kind === 'running'
      ? m.export_progress({ done: phase.done - (phase.done % 10), total: phase.total })
      : '',
  );

  function failure(): { title: string; way: string; action: string } {
    if (phase?.kind === 'failed' && phase.reason === 'write') {
      return {
        title: m.error_export_write(),
        way: m.error_export_write_way(),
        action: 'export.retry',
      };
    }
    if (phase?.kind === 'failed' && phase.reason === 'typeset') {
      return {
        title:
          phase.request.format === 'tex_zip'
            ? m.error_export_typeset_latex()
            : m.error_export_typeset(),
        way: m.error_export_typeset_way(),
        action: 'export.inkInstead',
      };
    }
    return {
      title: m.error_export_other(),
      way: m.error_export_other_way(),
      action: 'export.retry',
    };
  }

  async function act(id: string) {
    if (id === 'export.inkInstead') await exports.inkInstead();
    else await exports.retry();
  }
</script>

{#if phase?.kind === 'running'}
  {@const title = m.export_progress_title({ section: phase.request.section_name })}
  <StatusCard
    label={title}
    {title}
    lines={[m.export_progress({ done: phase.done, total: phase.total })]}
    progress={{ part: phase.total > 0 ? phase.done / phase.total : 0, spoken }}
    onescape={() => void exports.cancel()}
  >
    {#snippet buttons()}
      <Button
        variant="ghost"
        data-action="export.cancel"
        data-place="context"
        onclick={() => void exports.cancel()}
      >
        {labelOf(actionById('export.cancel'), locale)}
      </Button>
    {/snippet}
  </StatusCard>
{:else if phase?.kind === 'failed'}
  {@const f = failure()}
  {@const action = actionById(f.action)}
  <StatusCard
    label={m.export_progress_title({ section: phase.request.section_name })}
    title={f.title}
    lines={[f.way]}
    close={{ action: 'export.close', run: () => exports.dismiss() }}
    onescape={() => exports.dismiss()}
  >
    {#snippet buttons()}
      <Button
        variant="secondary"
        data-action={action.id}
        data-place="context"
        onclick={() => void act(action.id)}
      >
        {labelOf(action, locale)}
      </Button>
    {/snippet}
  </StatusCard>
{/if}
