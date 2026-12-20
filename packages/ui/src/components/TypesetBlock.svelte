<!--
  One block of the Reinschrift panel (docs/screens/latex-panel.md): its reading typeset with KaTeX,
  or its handwriting where there is no reading to show (unread, being read, unparsable,
  unreadable), with the dotted underline under uncertain tokens and the solid one under a
  reading KaTeX rejects. Tapping it expands it in place with a 2 px accent outline: up to three
  alternatives as 48 dp chips, then at most three actions (Übernehmen, LaTeX bearbeiten, Lesen
  als…). LaTeX bearbeiten turns the reading into a monospace field in the same box, with the live
  preview under it: Enter saves, Shift+Enter adds a line, Esc leaves without saving. Nothing is
  saved until the source parses.

  The ink crop is painted by the ink engine when the block comes near the view, and drawn only
  with the pen up (CLAUDE.md §3).
-->
<script lang="ts">
  import type { Block, BlockType } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { checkSource, type MathError } from '@paigares/preview';
  import { tick } from 'svelte';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import type { Locale } from '../lib/locale';
  import type { PenGate } from '../lib/ink-saver';
  import { renderPieces, renderSource } from '../lib/render-tex';
  import {
    contentPieces,
    editableSource,
    isMath,
    showsInk,
    sourceOf,
    type Crop,
  } from '../lib/typeset';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    block: Block;
    locale: Locale;
    expanded: boolean;
    /** A lasso selection on the page holds strokes of this block. */
    selected: boolean;
    editing: boolean;
    /** The student may correct (not a viewer). */
    canWrite: boolean;
    /** Blocks of the course with the same wrong reading, after a correction here. */
    offer: number;
    /** A short note under the actions, such as a reading that changed meanwhile. */
    notice: string | undefined;
    gate: PenGate;
    crop: Crop | undefined;
    /** Watches the canvas: `near` says whether it is close to the view, to paint it lazily. */
    watch: (node: Element, near: (near: boolean) => void) => () => void;
    ontoggle: () => void;
    onalt: (text: string) => void;
    onaccept: () => void;
    onedit: () => void;
    oncancel: () => void;
    /** Saves the source; answers the message to show when it could not be saved. */
    onsave: (text: string) => Promise<string | undefined>;
    onreadas: (anchor: HTMLElement) => void;
    onsamefix: () => void;
    onretry: () => void;
  }

  let {
    block,
    locale,
    expanded,
    selected,
    editing,
    canWrite,
    offer,
    notice,
    gate,
    crop,
    watch,
    ontoggle,
    onalt,
    onaccept,
    onedit,
    oncancel,
    onsave,
    onreadas,
    onsamefix,
    onretry,
  }: Props = $props();

  const uid = $props.id();
  /** Page units to CSS px of the ink crop: about the size of the typeset text. */
  const CROP_SCALE = 0.6;
  /** Room around the strokes in the crop, page units. */
  const CROP_PAD = 8;

  const math = $derived(isMath(block.block_type));
  /** A formula block is drawn, and so checked, in display mode. */
  const display = $derived(block.content.kind === 'math' ? block.content.display : math);
  const ink = $derived(showsInk(block));
  const uncertain = $derived(block.status === 'uncertain' || block.status === 'stale');
  const confirmable = $derived(uncertain && sourceOf(block.content) !== '');
  const shownAlts = $derived(block.alts.filter((a) => a.text !== '').slice(0, 3));
  const RUN_IN: Partial<Record<BlockType, () => string>> = {
    definition: m.block_type_definition,
    theorem: m.block_type_theorem,
    proof: m.block_type_proof,
    example: m.block_type_example,
    remark: m.block_type_remark,
  };
  /** A run-in label in the manner of LaTeX environments: "Definition", "Satz", … */
  const runIn = $derived(RUN_IN[block.block_type]?.());

  let draft = $state('');
  let fieldError: string | undefined = $state();
  let saveError: string | undefined = $state();
  let saving = $state(false);
  let field: HTMLTextAreaElement | undefined = $state();
  let face: HTMLButtonElement | undefined = $state();
  let readAs: HTMLButtonElement | undefined = $state();

  // The field opens with the block's source and focus; it closes back onto the block.
  let wasEditing = false;
  $effect(() => {
    if (editing && !wasEditing) {
      draft = editableSource(block);
      fieldError = undefined;
      saveError = undefined;
      void tick().then(() => {
        field?.focus();
        field?.setSelectionRange(field.value.length, field.value.length);
      });
    }
    if (!editing && wasEditing) void tick().then(() => face?.focus());
    wasEditing = editing;
  });

  function errorMessage(error: MathError): string {
    const { line } = error;
    const name = error.name ?? '';
    switch (error.kind) {
      case 'unclosed':
        return m.latex_error_unclosed({ line });
      case 'extra_brace':
        return m.latex_error_extra_brace({ line });
      case 'unknown_command':
        return m.latex_error_unknown_command({ line, name });
      case 'unknown_environment':
        return m.latex_error_unknown_environment({ line, name });
      case 'missing_right':
        return m.latex_error_missing_right({ line });
      case 'extra_right':
        return m.latex_error_extra_right({ line });
      case 'missing_end':
        return m.latex_error_missing_end({ line });
      case 'missing_group':
        return m.latex_error_missing_group({ line });
      case 'stray_ampersand':
        return m.latex_error_stray_ampersand({ line });
      case 'unclosed_dollar':
        return m.latex_error_unclosed_dollar({ line });
      default:
        return m.latex_error_other({ line });
    }
  }

  async function save() {
    if (saving) return;
    const error = checkSource(draft, math, display);
    if (error) {
      // field.invalid: the message under the field, the field stays open with the text.
      fieldError = errorMessage(error);
      return;
    }
    fieldError = undefined;
    saving = true;
    try {
      saveError = await onsave(draft);
    } finally {
      saving = false;
    }
  }

  function fieldKey(event: KeyboardEvent) {
    // Inside the field only Enter, Shift+Enter and Esc act (latex-panel.md, criterion 13).
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      void save();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      oncancel();
    }
  }

  function typeset(node: HTMLElement, source: { text: string; math: boolean; display: boolean }) {
    const draw = (s: typeof source) =>
      renderSource(node, {
        source: s.text,
        math: s.math,
        display: s.display,
        unsureLabel: m.block_uncertain(),
      });
    draw(source);
    return { update: draw };
  }

  /**
   * The reading with its uncertain parts, drawn from the content's pieces. A formula KaTeX
   * rejects shows its source with the solid line, never an empty row (review of #63).
   */
  function reading(node: HTMLElement, b: Block) {
    const draw = (next: Block) =>
      renderPieces(
        node,
        contentPieces(next.content, next.status === 'uncertain' ? next.uncertain : []),
        {
          display: next.content.kind === 'math' && next.content.display,
          unsure: next.status === 'uncertain',
          unsureLabel: m.block_uncertain(),
        },
      );
    draw(b);
    return { update: draw };
  }

  /** The live preview under the field: what parses now, nothing while it does not. */
  function preview(node: HTMLElement, text: string) {
    const draw = (t: string) => {
      if (!renderSource(node, { source: t, math, unsureLabel: '' })) node.textContent = '';
    };
    draw(text);
    return { update: draw };
  }

  /**
   * Paints the block's handwriting while it is near the view, with the pen up: once per set of
   * strokes and box, again when they change, and again after a paint that failed (the page was
   * not laid out yet). A reload that leaves the block as it was paints nothing (review of #63).
   */
  function paintCrop(canvas: HTMLCanvasElement, params: { block: Block; crop: Crop | undefined }) {
    let { block: b, crop: paintWith } = params;
    let alive = true;
    let near = false;
    let painted = '';
    let asked = '';
    const keyOf = (x: Block) =>
      `${x.page} ${x.strokes.join()} ${x.bbox.x} ${x.bbox.y} ${x.bbox.w} ${x.bbox.h}`;
    const paint = () => {
      const key = keyOf(b);
      if (!near || !paintWith || painted === key || asked === key) return;
      asked = key;
      const rect = {
        x: b.bbox.x - CROP_PAD,
        y: b.bbox.y - CROP_PAD,
        w: b.bbox.w + 2 * CROP_PAD,
        h: b.bbox.h + 2 * CROP_PAD,
      };
      const room = canvas.parentElement?.clientWidth ?? rect.w;
      const width = Math.max(1, Math.min(room, rect.w * CROP_SCALE));
      void paintWith(b.page, rect, width * (devicePixelRatio || 1)).then(
        async (image) => {
          await gate.up();
          if (alive && asked === key) {
            canvas.width = image.width;
            canvas.height = image.height;
            canvas.getContext('2d')?.drawImage(image, 0, 0);
            canvas.dataset['painted'] = '';
            painted = key;
            asked = '';
          }
          if ('close' in image) image.close();
        },
        () => {
          if (asked === key) asked = '';
        },
      );
    };
    const stop = watch(canvas, (isNear) => {
      near = isNear;
      paint();
    });
    return {
      update(next: { block: Block; crop: Crop | undefined }) {
        b = next.block;
        paintWith = next.crop;
        paint();
      },
      destroy() {
        alive = false;
        stop();
      },
    };
  }
</script>

<li
  class={['block', block.block_type, { expanded, selected, ink }]}
  data-key={block.key}
  data-status={block.status}
>
  <button
    bind:this={face}
    type="button"
    class={['face', { hidden: editing }]}
    aria-expanded={expanded}
    aria-controls={expanded ? `${uid}-tools` : undefined}
    data-block={block.key}
    data-place="row"
    onclick={ontoggle}
  >
    {#if ink}
      <span class="ink-wrap" role="img" aria-label={m.block_ink()}>
        <canvas
          use:paintCrop={{ block, crop }}
          class={['crop', block.status === 'parse_error' && 'bad']}
          aria-hidden="true"
          style:aspect-ratio="{block.bbox.w + 2 * CROP_PAD} / {block.bbox.h + 2 * CROP_PAD}"
          style:max-width="{(block.bbox.w + 2 * CROP_PAD) * CROP_SCALE}px"
        ></canvas>
        {#if block.status === 'reading'}
          <span class="dot" aria-hidden="true"></span>
          <span class="visually-hidden">{m.block_reading()}</span>
        {/if}
      </span>
    {:else}
      <span class={['typeset', block.block_type === 'heading' && 'heading']}>
        {#if runIn}<strong class="run-in">{runIn}.</strong>{/if}
        <span class="reading" use:reading={block}></span>
      </span>
    {/if}
  </button>

  {#if expanded}
    <div class="tools" id="{uid}-tools">
      {#if block.status === 'parse_error'}
        <p class="note">{m.block_parse_error()}</p>
      {:else if block.status === 'unreadable'}
        <p class="note">{m.block_unreadable()}</p>
      {:else if block.status === 'stale'}
        <p class="note">{m.correction_ink_changed()}</p>
      {/if}

      {#if editing}
        <label class="visually-hidden" for="{uid}-field">{m.latex_field_label()}</label>
        <textarea
          bind:this={field}
          bind:value={draft}
          id="{uid}-field"
          class="field"
          data-action="block.edit"
          data-place="context"
          rows={Math.min(8, Math.max(2, draft.split('\n').length))}
          spellcheck="false"
          autocapitalize="off"
          autocomplete="off"
          aria-invalid={fieldError ? 'true' : undefined}
          aria-describedby={fieldError ? `${uid}-error` : undefined}
          oninput={() => {
            // The message goes as soon as the source parses again.
            if (fieldError && !checkSource(draft, math)) fieldError = undefined;
          }}
          onkeydown={fieldKey}></textarea>
        {#if fieldError}
          <p class="error" id="{uid}-error">{fieldError}</p>
        {/if}
        <div class="preview" role="group" aria-label={m.latex_preview_label()}>
          <span use:preview={draft}></span>
        </div>
        <div class="actions">
          <Button
            variant="primary"
            data-action="block.accept"
            data-place="context"
            onclick={() => void save()}
          >
            {labelOf(actionById('block.accept'), locale)}
          </Button>
          <Button
            variant="ghost"
            data-action="block.cancel"
            data-place="context"
            onclick={oncancel}
          >
            {labelOf(actionById('block.cancel'), locale)}
          </Button>
        </div>
        {#if saveError}
          <p class="error" role="alert">{saveError}</p>
        {/if}
      {:else if canWrite}
        {#if shownAlts.length > 0}
          <div class="alts" role="group" aria-label={m.block_alternatives()}>
            {#each shownAlts as alt, i (alt.text)}
              <button
                type="button"
                class="chip"
                data-action="block.alt"
                data-place="context"
                aria-keyshortcuts={String(i + 1)}
                onclick={() => onalt(alt.text)}
              >
                <span class="visually-hidden">{i + 1}.</span>
                <span use:typeset={{ text: alt.text, math, display: false }}></span>
              </button>
            {/each}
          </div>
        {/if}
        <div class="actions">
          {#if confirmable}
            <Button
              variant="secondary"
              data-action="block.accept"
              data-place="context"
              onclick={onaccept}
            >
              <Icon name="check" size="menu" />
              {labelOf(actionById('block.accept'), locale)}
            </Button>
          {/if}
          {#if block.status === 'unreadable'}
            <Button
              variant="secondary"
              data-action="block.retry"
              data-place="context"
              onclick={onretry}
            >
              {labelOf(actionById('block.retry'), locale)}
            </Button>
          {/if}
          <Button
            variant="secondary"
            data-action="block.edit"
            data-place="context"
            aria-keyshortcuts="E"
            onclick={onedit}
          >
            {labelOf(actionById('block.edit'), locale)}
          </Button>
          <Button
            bind:ref={readAs}
            variant="ghost"
            data-action="block.readAs"
            data-place="context"
            aria-haspopup="menu"
            onclick={() => readAs && onreadas(readAs)}
          >
            {labelOf(actionById('block.readAs'), locale)}
          </Button>
        </div>
      {/if}
      {#if notice}
        <p class="error" role="alert">{notice}</p>
      {/if}
      {#if offer > 0 && !editing}
        <button
          type="button"
          class="offer"
          data-action="block.sameFix"
          data-place="context"
          onclick={onsamefix}
        >
          {m.same_fix_offer({ count: offer })}
        </button>
      {/if}
    </div>
  {/if}
</li>

<style>
  .block {
    position: relative;
    border-radius: var(--radius-control);
  }

  /* While the field is open the reading becomes the field, in the same box (latex-panel.md). */
  .face.hidden {
    display: none;
  }

  .face {
    display: block;
    width: 100%;
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: var(--space-8) var(--space-12);
    background: none;
    color: var(--pv-text);
    font: inherit;
    text-align: start;
    cursor: pointer;
  }

  @media (hover: hover) and (pointer: fine) {
    .face:hover {
      background: var(--hover-overlay);
    }
  }

  .selected .face {
    background: var(--accent-soft);
  }

  /* The expanded block: a 2 px accent outline around the block and its tools. */
  .expanded {
    outline: var(--focus-width) solid var(--accent);
    outline-offset: 0;
  }

  .typeset {
    display: block;
    overflow-x: auto;
    overflow-y: hidden;
  }

  .heading {
    font-size: var(--type-h3-size);
    font-weight: var(--weight-semibold);
  }

  .run-in {
    margin-inline-end: var(--space-4);
    font-weight: var(--weight-semibold);
  }

  .ink-wrap {
    position: relative;
    display: block;
  }

  .crop {
    display: block;
    width: 100%;
    border-radius: var(--radius-paper);
    background: var(--paper);
  }

  /* A formula KaTeX rejects inside a reading: its source with the solid line. */
  .reading :global(.pg-bad) {
    border-bottom: var(--focus-width) solid var(--confidence-bad);
    font-family: var(--font-code);
  }

  /* A reading KaTeX rejects: its ink with a solid underline (plan, "KaTeX-Fehler"). */
  .crop.bad {
    border-bottom: var(--focus-width) solid var(--confidence-bad);
  }

  /* The quiet "wird gelesen" dot: no spinner, no animation (budget row 12). */
  .dot {
    position: absolute;
    top: var(--space-4);
    inset-inline-end: var(--space-4);
    width: var(--space-8);
    height: var(--space-8);
    border-radius: var(--radius-round);
    background: var(--text-muted);
  }

  .tools {
    display: grid;
    gap: var(--space-8);
    padding: 0 var(--space-12) var(--space-12);
  }

  .face.hidden + .tools {
    padding-top: var(--space-12);
  }

  .note {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .error {
    color: var(--danger);
    font: var(--type-secondary);
  }

  .field {
    width: 100%;
    min-height: var(--size-target);
    margin: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: var(--space-8);
    background: var(--bg);
    color: var(--text);
    font: var(--type-code);
    resize: vertical;
  }

  .field[aria-invalid='true'] {
    border-color: var(--danger);
  }

  .preview {
    min-height: var(--space-24);
    overflow-x: auto;
    color: var(--pv-text);
  }

  .alts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    min-width: var(--size-target);
    min-height: var(--size-target);
    max-width: 100%;
    margin: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: 0 var(--space-12);
    overflow-x: auto;
    background: var(--bg);
    color: var(--pv-text);
    font: inherit;
    cursor: pointer;
  }

  @media (hover: hover) and (pointer: fine) {
    .chip:hover {
      background: var(--hover-overlay);
    }
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  .offer {
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: 0 var(--space-12);
    background: var(--accent-soft);
    color: var(--accent);
    font: var(--type-label);
    text-align: start;
    cursor: pointer;
  }
</style>
