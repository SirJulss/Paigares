<!--
  One block of the Reinschrift panel (docs/screens/latex-panel.md): its reading typeset with KaTeX,
  or its handwriting where there is no reading to show (unread, being read, unparsable,
  unreadable, a drawing), with the dotted underline under uncertain tokens and the solid one under
  a reading KaTeX rejects. Tapping it expands it in place with a 2 px accent outline: the shown
  reading with "Stimmt so" under it, then the other readings as a list to choose from, then LaTeX
  bearbeiten and Lesen als…. LaTeX bearbeiten turns the reading into a monospace field in the same
  box, with the live preview under it: Enter saves, Shift+Enter adds a line, Esc leaves without
  saving. Nothing is saved until the source parses. The field opens with the word or sign selected
  that was tapped (lib/place.ts); a double tap goes straight there (TypesetPanel).

  Every handwritten line is a block of its own (docs/api/test3.md §2). Lines that go on with one
  paragraph (`paragraphsOf`) are set as one paragraph here: the tap opens the line under the pen,
  which is then marked inside the paragraph, with its tools below. In the check list one entry can
  stand for several identical readings (`same`): open, it shows the handwriting of each. A decided
  entry closes to one line that says what was done (`done`).

  A slide is a figure: the PDF page with the page's ink over it, and nothing to correct.

  The ink crop is painted by the ink engine when the block comes near the view, and drawn only
  with the pen up (CLAUDE.md §3).
-->
<script lang="ts">
  import type { Block, BlockType } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { checkSource, type MathError } from '@paigares/preview';
  import { onDestroy, tick } from 'svelte';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { drafts } from '../lib/drafts.svelte';
  import type { Locale } from '../lib/locale';
  import type { PenGate } from '../lib/ink-saver';
  import { pointAt, type Point } from '../lib/place';
  import { renderPieces, renderSource, type TexSource } from '../lib/render-tex';
  import {
    confirmable,
    contentPieces,
    correctable,
    idOf,
    isCode,
    showsInk,
    slideOf,
    sourceKind,
    typable,
    type Crop,
  } from '../lib/typeset';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    /** The lines set as one paragraph; every other block comes alone. */
    lines: readonly Block[];
    /** The line of them that is expanded. */
    open: Block | undefined;
    /** In the check list: the identical readings this entry stands for, itself included. */
    same: readonly Block[];
    locale: Locale;
    /** The keys of the blocks a lasso selection on the page holds strokes of. */
    selected: ReadonlySet<string>;
    /** Changes with the ink of the page: a slide is painted again with it. */
    ink: string;
    /** The page is not beside the panel: an open block always shows its handwriting itself. */
    alone: boolean;
    /** The student may correct (not a viewer). */
    canWrite: boolean;
    /** The other readings of the open block, in the order they stand in. */
    choices: readonly string[];
    /** What was just decided about this block, said where "Stimmt so" stood. */
    settled: string | undefined;
    /** In the check list: what was decided about this entry, all that is left of it once closed. */
    done: string | undefined;
    /** Blocks of the course with the same wrong reading, after a correction here. */
    offer: number;
    /** A short note under the actions, such as a reading that changed meanwhile. */
    notice: string | undefined;
    gate: PenGate;
    crop: Crop | undefined;
    /** Watches the canvas: `near` says whether it is close to the view, to paint it lazily. */
    watch: (node: Element, near: (near: boolean) => void) => () => void;
    /** A tap on a line, with the glyph under it. */
    ontoggle: (line: Block, point?: Point) => void;
    onalt: (text: string) => void;
    onaccept: () => void;
    onedit: () => void;
    oncancel: () => void;
    /** Saves the source of the field; what went wrong is said in the draft. */
    onsave: (text: string) => Promise<void>;
    onreadas: (anchor: HTMLElement) => void;
    onsamefix: () => void;
    onretry: () => void;
  }

  let {
    lines,
    open,
    same,
    locale,
    selected,
    ink: pageInk,
    alone,
    canWrite,
    choices,
    settled,
    done,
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

  /** The part of the page a crop shows: the strokes with some room, or exactly the slide. */
  function cropRect(b: Block) {
    const pad = slideOf(b) ? 0 : CROP_PAD;
    return {
      x: b.bbox.x - pad,
      y: b.bbox.y - pad,
      w: b.bbox.w + 2 * pad,
      h: b.bbox.h + 2 * pad,
    };
  }
  /** Page units to CSS px of the ink crop: about the size of the typeset text. */
  const CROP_SCALE = 0.6;
  /** How wide a crop may be, in CSS px: a slide is a figure as wide as the text. */
  const widest = (b: Block) => (slideOf(b) ? undefined : cropRect(b).w * CROP_SCALE);
  /**
   * The width of a crop among several, in CSS: their answers belong in view with them, so the
   * tallest is as high as the style allows, and all have its scale.
   */
  const amongSeveral = (b: Block) => {
    const tallest = Math.max(...beside.map((x) => cropRect(x).h));
    const { w } = cropRect(b);
    return `min(${w * CROP_SCALE}px, calc(var(--several-height) * ${w / tallest}))`;
  };
  /** Room around the strokes in the crop, page units. */
  const CROP_PAD = 8;

  /** What the tools work on: the expanded line, else the block itself. */
  const block = $derived(open ?? (lines[0] as Block));
  const expanded = $derived(open !== undefined);
  /** The first line says what the paragraph is: a heading, a definition, … */
  const head = $derived((lines[0] ?? block).block_type);
  const flows = $derived(lines.length > 1);
  const slide = $derived(slideOf(block));
  const kind = $derived(sourceKind(block.block_type));
  const ink = $derived(showsInk(block));
  /** The field is open while its block is and has a draft; a closed block keeps the draft. */
  const draft = $derived(open && drafts.of(idOf(open)));
  const editing = $derived(draft !== undefined && canWrite);
  const waiting = $derived(!expanded && lines.some((l) => drafts.changed(idOf(l))));
  /**
   * The handwriting an open block shows over its reading: the places of an entry that stands for
   * several, without the one the page beside it marks; else its own where no page is beside it.
   */
  const beside = $derived.by((): readonly Block[] => {
    if (!expanded || slide) return [];
    if (same.length > 1) return alone ? same : same.filter((b) => b.key !== block.key);
    return alone && (!ink || editing) ? [block] : [];
  });
  /** A decided entry of the check list, closed: one line. */
  const said = $derived(expanded ? undefined : done);
  const pages = $derived([...new Set(same.map((b) => b.page_number))]);
  const RUN_IN: Partial<Record<BlockType, () => string>> = {
    definition: m.block_type_definition,
    theorem: m.block_type_theorem,
    proof: m.block_type_proof,
    example: m.block_type_example,
    remark: m.block_type_remark,
  };
  /** A run-in label in the manner of LaTeX environments: "Definition", "Satz", … */
  const runIn = $derived(RUN_IN[head]?.());

  let field: HTMLTextAreaElement | undefined = $state();
  let face: HTMLButtonElement | undefined = $state();
  let readAs: HTMLButtonElement | undefined = $state();
  let alive = true;

  // The field takes the focus when it opens, with the tapped place selected, else the caret at the
  // end or where it was; it closes back onto the block.
  let wasEditing = false;
  $effect(() => {
    if (!editing && wasEditing && expanded) void tick().then(() => face?.focus());
    wasEditing = editing;
  });

  function opened(node: HTMLTextAreaElement) {
    const mine = draft;
    const at = Math.min(mine?.caret ?? node.value.length, node.value.length);
    const spot = mine?.spot ?? { start: at, end: at };
    node.focus();
    if (mine?.spot) show(node, mine.spot.end);
    node.setSelectionRange(spot.start, spot.end);
    if (mine) mine.spot = undefined;
    return {
      destroy() {
        if (mine) mine.caret = node.selectionStart;
      },
    };
  }

  /** Scrolls a long field so that the line of `at` is in its middle: a selection does not. */
  function show(node: HTMLTextAreaElement, at: number) {
    if (node.scrollHeight <= node.clientHeight) return;
    const { value } = node;
    const { height } = node.style;
    node.value = value.slice(0, at);
    node.style.height = '0';
    const bottom = node.scrollHeight;
    node.value = value;
    node.style.height = height;
    node.scrollTop = bottom - node.clientHeight / 2;
  }

  /** The field is as tall as its text, up to the height its style allows. */
  function grow(node: HTMLTextAreaElement, text: string) {
    const fit = (current: string) => {
      if (node.value !== current) node.value = current;
      node.style.height = 'auto';
      node.style.height = `${node.scrollHeight + node.offsetHeight - node.clientHeight}px`;
    };
    fit(text);
    return { update: fit };
  }

  /**
   * The line a tap means: the one under the pen, or on the row beside it. A key has no place, so
   * it means the expanded line, else the first; J and K go through the others.
   */
  function lineOf(event: MouseEvent): Block {
    if (!flows || event.detail === 0) return block;
    const key = (event.target as Element).closest<HTMLElement>('[data-line]')?.dataset['line'];
    const hit = lines.find((l) => l.key === key);
    if (hit) return hit;
    const drawn = [...(face?.querySelectorAll<HTMLElement>('[data-line]') ?? [])];
    const at = drawn.findIndex((el) =>
      [...el.getClientRects()].some((r) => event.clientY <= r.bottom),
    );
    return lines[at] ?? lines.at(-1) ?? block;
  }

  /** A tap opens or closes the line under it. */
  function tapped(event: MouseEvent) {
    const line = lineOf(event);
    if (event.detail === 0) return ontoggle(line);
    const drawn = face?.querySelector(`[data-line="${CSS.escape(line.key)}"]`);
    ontoggle(line, (drawn && pointAt(drawn, event.clientX, event.clientY)) ?? undefined);
  }

  function errorMessage(error: MathError): string {
    const { line } = error;
    const name = error.name ?? '';
    switch (error.kind) {
      case 'empty':
        return m.latex_error_empty();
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

  /** How long the typing rests before the field says what is wrong with the source. */
  const PAUSE_MS = 600;
  let pause: ReturnType<typeof setTimeout> | undefined;
  let saving = false;
  onDestroy(() => {
    alive = false;
    clearTimeout(pause);
  });

  /**
   * The message under the field comes once the typing rests, never in the middle of a command,
   * and goes as soon as the source can be set. The timer ends with it.
   */
  function typed() {
    const mine = draft;
    if (!mine) return;
    if (mine.error && !checkSource(mine.text, kind)) mine.error = undefined;
    clearTimeout(pause);
    pause = setTimeout(() => {
      void gate.up().then(() => {
        if (!alive) return;
        const error = checkSource(mine.text, kind);
        // An empty field is one that is being written anew, until it is to be saved.
        if (error && error.kind !== 'empty') mine.error = errorMessage(error);
      });
    }, PAUSE_MS);
  }

  /** Saves the field, or leads to what is wrong: the message, with the caret at the place. */
  async function save() {
    const mine = draft;
    if (!mine || saving) return;
    clearTimeout(pause);
    const error = checkSource(mine.text, kind);
    if (error) {
      mine.error = errorMessage(error);
      field?.focus();
      const at = Math.min(error.position ?? mine.text.length, mine.text.length);
      field?.setSelectionRange(at, at);
      return;
    }
    mine.error = undefined;
    saving = true;
    try {
      await onsave(mine.text);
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

  /** Another reading in one row; one that stands only on its own line is set as it would stand. */
  function typeset(node: HTMLElement, source: Omit<TexSource, 'unsureLabel'>) {
    const draw = (s: typeof source) => {
      if (!renderSource(node, { ...s, display: false, unsureLabel: '' })) {
        renderSource(node, { ...s, unsureLabel: '' });
      }
    };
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
        contentPieces(next.content, next.status === 'uncertain' ? next.uncertain : [], next.lead),
        {
          display: next.content.kind === 'math' && next.content.display,
          code: isCode(next.block_type),
          unsure: next.status === 'uncertain',
          unsureLabel: m.block_uncertain(),
        },
      );
    draw(b);
    return { update: draw };
  }

  /** The live preview under the field: the last source that parsed, so it never goes blank. */
  function preview(node: HTMLElement, source: Omit<TexSource, 'unsureLabel'>) {
    const draw = (s: typeof source) => {
      const next = document.createElement('span');
      if (renderSource(next, { ...s, unsureLabel: '' })) node.replaceChildren(next);
    };
    draw(source);
    return { update: draw };
  }

  /**
   * Paints the block's handwriting while it is near the view, with the pen up: once per set of
   * strokes and box, again when they change, and again after a paint that failed (the page was
   * not laid out yet). A reload that leaves the block as it was paints nothing (review of #63).
   * A slide is painted with its PDF page under the ink, and again when the page's ink changed. The
   * editor hands over a new painter when the theme changed: then everything is painted again.
   */
  function paintCrop(
    canvas: HTMLCanvasElement,
    params: { block: Block; crop: Crop | undefined; ink: string },
  ) {
    let { block: b, crop: paintWith, ink: stamp } = params;
    let alive = true;
    let near = false;
    let painted = '';
    let paintedWith: Crop | undefined;
    let asked = '';
    const keyOf = (x: Block) =>
      `${x.page} ${x.strokes.join()} ${x.bbox.x} ${x.bbox.y} ${x.bbox.w} ${x.bbox.h} ${stamp}`;
    const paint = () => {
      const key = keyOf(b);
      const painter = paintWith;
      if (!near || !painter || asked === key) return;
      if (painted === key && paintedWith === painter) return;
      asked = key;
      const background = slideOf(b);
      const rect = cropRect(b);
      const room = canvas.parentElement?.clientWidth ?? rect.w;
      const width = Math.max(1, Math.min(room, widest(b) ?? room));
      void painter(b.page, rect, width * (devicePixelRatio || 1), background).then(
        async (image) => {
          await gate.up();
          if (alive && asked === key) {
            canvas.width = image.width;
            canvas.height = image.height;
            canvas.getContext('2d')?.drawImage(image, 0, 0);
            canvas.dataset['painted'] = '';
            painted = key;
            paintedWith = painter;
            asked = '';
          }
          if ('close' in image) image.close();
          // The theme changed while this one was on its way.
          if (alive && painter !== paintWith) paint();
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
      update(next: { block: Block; crop: Crop | undefined; ink: string }) {
        b = next.block;
        paintWith = next.crop;
        stamp = next.ink;
        paint();
      },
      destroy() {
        alive = false;
        stop();
      },
    };
  }
</script>

{#snippet picture(of: Block, label: string, rejected = false, width = '')}
  {@const rect = cropRect(of)}
  <span
    class="ink-wrap"
    role="img"
    aria-label={label}
    style:width={width || (widest(of) === undefined ? undefined : `${widest(of)}px`)}
  >
    <canvas
      use:paintCrop={{ block: of, crop, ink: slide ? pageInk : '' }}
      class={['crop', rejected && 'bad', slide && 'slide']}
      aria-hidden="true"
      style:aspect-ratio="{rect.w} / {rect.h}"
    ></canvas>
    {#if of.status === 'reading'}
      <span class="dot" aria-hidden="true"></span>
      <span class="visually-hidden">{m.block_reading()}</span>
    {/if}
  </span>
{/snippet}

<!-- Where an entry of the check list stands, and for how many identical readings, or what was
     decided about them. -->
{#snippet where()}
  <span class="where">
    <span>
      {pages.length > 1
        ? m.typeset_on_pages({ pages: pages.join(', ') })
        : m.page_number({ number: pages[0] ?? 1 })}
    </span>
    {#if said}
      <span class="verdict-said"><Icon name="check" size="menu" />{said}</span>
    {:else if same.length > 1}
      <span aria-hidden="true">{same.length}×</span>
      <span class="visually-hidden">{m.typeset_same_readings({ count: same.length })}</span>
    {/if}
  </span>
{/snippet}

{#snippet sameFix()}
  <Button
    variant="secondary"
    data-action="block.sameFix"
    data-place="context"
    data-answer
    onclick={onsamefix}
  >
    {m.same_fix_offer({ count: offer })}
  </Button>
{/snippet}

<li
  class={[
    'block',
    head,
    { expanded, editing, selected: !flows && selected.has(block.key), ink },
    { code: isCode(head) || block.code !== undefined },
  ]}
  data-key={flows ? undefined : block.key}
  data-status={block.status}
>
  {#if beside.length > 0}
    <div class="source">
      {#each beside as b (b.key)}
        {@render picture(b, m.block_ink(), false, same.length > 1 ? amongSeveral(b) : undefined)}
      {/each}
    </div>
  {/if}
  <!-- The field takes the place of the reading it edits; the lines beside one stay in view. -->
  <button
    bind:this={face}
    type="button"
    class={['face', { hidden: editing && !flows, said }]}
    aria-expanded={slide ? undefined : expanded}
    aria-pressed={slide ? expanded : undefined}
    aria-controls={expanded && !slide ? `${uid}-tools` : undefined}
    data-block={lines[0]?.key}
    data-place="row"
    onclick={tapped}
  >
    {#if same.length > 0}{@render where()}{/if}
    {#if slide}
      {@render picture(block, m.block_slide({ number: slide.page }))}
    {:else if ink && !said}
      {@render picture(block, m.block_ink(), block.status === 'parse_error')}
    {:else if !said}
      <span
        class={['typeset', head === 'heading' && 'heading']}
        style:--depth={block.code || undefined}
      >
        {#if runIn}<strong class="run-in">{runIn}.</strong>{/if}
        {#each lines as line, i (line.key)}
          {i > 0 ? ' ' : ''}<span
            class={[
              'reading',
              flows && { active: line.key === open?.key, picked: selected.has(line.key) },
            ]}
            data-key={flows ? line.key : undefined}
            data-line={line.key}
            use:reading={line}
          ></span>
        {/each}
      </span>
    {/if}
    {#if waiting}<span class="waiting">{m.block_draft()}</span>{/if}
  </button>
  {#if !expanded && offer > 0}
    <div class="after">{@render sameFix()}</div>
  {/if}

  {#if expanded && !slide}
    <div class="tools" id="{uid}-tools">
      {#if block.status === 'parse_error' && !draft?.error}
        <p class="note">{m.block_parse_error()}</p>
      {:else if block.status === 'unreadable'}
        <p class="note">{m.block_unreadable()}</p>
      {:else if block.status === 'stale'}
        <p class="note">{m.correction_ink_changed()}</p>
      {/if}

      {#if editing && draft}
        {@const mine = draft}
        <div class="edit">
          <!-- The save counts for every place, so they stay named while the reading is hidden. -->
          {#if same.length > 0 && !flows}{@render where()}{/if}
          <label class="visually-hidden" for="{uid}-field">{m.latex_field_label()}</label>
          <textarea
            bind:this={field}
            use:grow={mine.text}
            use:opened
            id="{uid}-field"
            class="field"
            data-action="block.edit"
            data-place="context"
            rows={kind === 'math' ? 2 : 3}
            spellcheck="false"
            autocapitalize="off"
            autocomplete="off"
            aria-invalid={mine.error ? 'true' : undefined}
            aria-describedby={mine.error ? `${uid}-error` : undefined}
            oninput={(event) => {
              mine.text = event.currentTarget.value;
              typed();
            }}
            onkeydown={fieldKey}></textarea>
          {#if mine.error}
            <p class="error" id="{uid}-error" role="alert">{mine.error}</p>
          {/if}
        </div>
        <div
          class={['preview', { code: kind === 'code' }]}
          role="group"
          aria-label={m.latex_preview_label()}
        >
          <span use:preview={{ source: mine.text, kind }}></span>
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
      {:else if canWrite && typable(block)}
        <!-- "Stimmt so" belongs to the reading above it. Its row stays when it has been pressed,
             or another reading chosen, and says what was done; the offer to do the same elsewhere
             belongs to it. -->
        {#if settled}
          <p class="settled"><Icon name="check" size="menu" />{settled}</p>
        {:else if confirmable(block)}
          <div class="verdict">
            <Button
              variant="secondary"
              data-action="block.confirm"
              data-place="context"
              onclick={onaccept}
            >
              <Icon name="check" size="menu" />
              {labelOf(actionById('block.confirm'), locale)}
            </Button>
          </div>
        {/if}
        {#if offer > 0}
          <div>{@render sameFix()}</div>
        {/if}
        {#if choices.length > 0}
          <div class="alts" role="group" aria-labelledby="{uid}-alts">
            <p class="alts-label" id="{uid}-alts">{m.block_alternatives()}</p>
            <div class="list">
              {#each choices as choice, i (choice)}
                <button
                  type="button"
                  class="choice"
                  data-action="block.alt"
                  data-place="context"
                  aria-keyshortcuts={i < 3 ? String(i + 1) : undefined}
                  onclick={() => onalt(choice)}
                >
                  <!-- Its number, as the keys count: a name also where MathML is not read out. -->
                  <span class="visually-hidden">{i + 1}.</span>
                  <span
                    class={['choice-text', { code: kind === 'code' }]}
                    use:typeset={{ source: choice, kind }}
                  ></span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
        <div class="actions">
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
          {#if correctable(block)}
            <Button
              variant="secondary"
              data-action="block.edit"
              data-place="context"
              aria-keyshortcuts="E"
              onclick={onedit}
            >
              {labelOf(actionById('block.edit'), locale)}
            </Button>
          {/if}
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
        <p class="error" role="alert" data-answer>{notice}</p>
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

  /* The tint covers the whole block, also an open one with its tools. */
  @media (hover: hover) and (pointer: fine) {
    .block:has(> .face:hover) {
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

  /* An entry of the check list: its page, and how often the same reading stands. */
  .where {
    display: flex;
    gap: var(--space-12);
    color: var(--pv-muted);
    font: var(--type-secondary);
  }

  /* A decided entry: this line is all of it, in the middle of its target. */
  .face.said {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: var(--space-12);
  }

  .verdict-said {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }

  .after {
    padding: 0 var(--space-12) var(--space-8);
  }

  .waiting {
    display: block;
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  /* The handwriting over an open reading: where the page is not beside it, or marks one place of
     several. Those stand in one row as long as there is room. */
  .source {
    /* How high the tallest of several may be: the panel below the page is low, the others not. */
    --several-height: calc(var(--space-48) * 2);

    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8) var(--space-16);
    padding: var(--space-12) var(--space-12) 0;
  }

  @media (min-width: 600px) and (max-width: 839px) {
    .source {
      --several-height: var(--space-64);
    }
  }

  /* The expanded line of a paragraph, and the lines a lasso selection touches: marked in the text,
     on every row they run over. */
  .active,
  .picked {
    border-radius: var(--radius-paper);
    background: var(--accent-soft);
    -webkit-box-decoration-break: clone;
    box-decoration-break: clone;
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

  /* Code as it is written: every line and every space, in the code font. */
  .code .reading,
  .preview.code,
  .choice-text.code {
    font: var(--type-code);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* A line of code that stands inside another. */
  .code .typeset {
    padding-inline-start: calc(var(--depth, 0) * var(--space-24));
  }

  /* A task number is no part of its formula: "2   f(x)", never "2f(x)". */
  .reading :global(.pg-number) {
    display: inline-block;
    min-inline-size: var(--space-24);
    margin-inline-end: var(--space-8);
  }

  .reading :global(.pg-number ~ .katex-display) {
    display: inline-block;
    max-inline-size: 100%;
    vertical-align: middle;
  }

  .run-in {
    margin-inline-end: var(--space-4);
    font-weight: var(--weight-semibold);
  }

  .ink-wrap {
    position: relative;
    display: block;
    max-width: 100%;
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

  /* A slide as a figure: the hairline a page has, because its paper is as light as the panel's. */
  .crop.slide {
    border: 1px solid var(--border);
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

  .edit {
    display: grid;
    gap: var(--space-4);
  }

  .field {
    width: 100%;
    max-height: calc(var(--type-code-line) * 12);
    margin: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: var(--space-8) var(--space-12);
    background: var(--bg);
    color: var(--text);
    font: var(--type-code);
    resize: none;
  }

  /* The open block keeps its frame around it, so the field's own turns into one accent line. */
  .field:focus {
    border-color: var(--accent);
    outline: none;
  }

  .field[aria-invalid='true'] {
    border-color: var(--danger);
  }

  .preview {
    overflow-x: auto;
    color: var(--pv-text);
  }

  /* Nothing could be set yet: no gap between the message and the buttons. */
  .preview:has(> span:empty) {
    display: none;
  }

  .verdict,
  .settled {
    display: flex;
    align-items: center;
    min-height: var(--size-target);
  }

  .settled {
    gap: var(--space-8);
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .alts {
    display: grid;
    gap: var(--space-4);
  }

  .alts-label {
    color: var(--pv-muted);
    font: var(--type-secondary);
  }

  /* The other readings are a list to choose from: one framed box with a row per reading in the
     type of the document. The frame says on touch, too, that the rows can be pressed, and the
     full width that they are not the action buttons below. */
  .list {
    overflow: hidden;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
  }

  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    width: 100%;
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    padding: var(--space-4) var(--space-12);
    background: none;
    color: var(--pv-text);
    font: inherit;
    text-align: start;
    cursor: pointer;
  }

  .choice + .choice {
    border-top: 1px solid var(--border-strong);
  }

  .choice-text {
    min-width: 0;
    overflow-x: auto;
    overflow-y: hidden;
  }

  .choice:focus-visible {
    outline-offset: calc(var(--focus-width) * -1);
  }

  @media (hover: hover) and (pointer: fine) {
    .choice:hover {
      background: var(--hover-overlay);
    }
  }

  .choice:active {
    background: var(--pressed-overlay);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }
</style>
