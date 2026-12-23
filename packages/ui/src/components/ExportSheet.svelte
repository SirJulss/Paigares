<!--
  Exportieren (docs/screens/export.md): a slide-over from the trailing edge on medium and
  expanded, a full-screen sheet on compact; modal, Esc and Schließen close it and focus returns
  to ⋮. From top to bottom: the heading with Schließen, the format (Lern-PDF, Handschrift-PDF,
  Bild (PNG), LaTeX-Projekt; the last one used is chosen), the pages ("Alles exportieren" on top,
  tri-state, with the count, where there is more than one, then the thumbnails, all selected), the
  note about unchecked readings of the chosen pages with Zuerst prüfen where a format would show
  them as handwriting, and the footer with the button named for what it does. While the pages
  load, the same surface stands there with blocks in their place. Once the file is chosen the surface closes and the
  progress card takes over (ExportCard.svelte), so the student can keep writing.

  Thumbnails are painted by the ink engine when they come near the view; until then each is
  plain paper with its edge.
-->
<script lang="ts">
  import type { DocId, ExportFormat, ExportOverview, SectionId } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { app } from '../lib/app.svelte';
  import { exports } from '../lib/export.svelte';
  import { sectionName } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { matches } from '../lib/shortcut';
  import { toCheck } from '../lib/typeset';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    locale: Locale;
    course: DocId;
    section: SectionId;
    /** Paints a page's thumbnail, `width` device px wide (the ink engine's). */
    thumbnail: (page: DocId, width: number) => Promise<ImageBitmap | HTMLCanvasElement>;
    /** Height over width of a page, for its thumbnail before it is painted. */
    ratio: (page: DocId) => number;
    /** Where focus goes when the surface closes: ⋮, whichever way it was opened. */
    returnFocus?: HTMLElement | undefined;
    /** Zuerst prüfen: the surface closes and the panel opens on the readings to check. */
    oncheckfirst: () => void;
    onclose: () => void;
  }

  let { locale, course, section, thumbnail, ratio, returnFocus, oncheckfirst, onclose }: Props =
    $props();

  const uid = $props.id();
  /** Thumbnails are about this many CSS px wide; the grid gives them their real width. */
  const THUMB = 144;
  const FORMATS: readonly { id: ExportFormat; name: () => string; hint: () => string }[] = [
    { id: 'study_pdf', name: m.export_study_pdf, hint: m.export_study_pdf_hint },
    { id: 'ink_pdf', name: m.export_ink_pdf, hint: m.export_ink_pdf_hint },
    { id: 'png', name: m.export_png, hint: m.export_png_hint },
    { id: 'tex_zip', name: m.export_latex, hint: m.export_latex_hint },
  ];
  /** The sheets that stand for the pages until they are known: one row of the slide-over. */
  const PENDING = [0, 1, 2];
  /** Formats that show readings: unchecked ones appear as handwriting there. */
  const TYPESET: readonly ExportFormat[] = ['study_pdf', 'tex_zip'];

  let dialog: HTMLDialogElement | undefined = $state();
  let info: ExportOverview | undefined = $state.raw();
  /** Unchecked readings per page; undefined when the core did not answer for the blocks. */
  let byPage: ReadonlyMap<DocId, number> | undefined = $state.raw();
  let failed = $state(false);
  let format: ExportFormat = $state(
    FORMATS.some((f) => f.id === app.prefs?.export_format)
      ? (app.prefs?.export_format ?? 'study_pdf')
      : 'study_pdf',
  );
  const selected = new SvelteSet<DocId>();
  /** The page last toggled by itself: Shift extends from here. */
  let pivot = 0;
  let tried = $state(false);
  let busy = $state(false);
  let wanted = $state(false);
  let runError: string | undefined = $state();
  let all: HTMLInputElement | undefined = $state();
  let primary: HTMLButtonElement | undefined = $state();

  const pages = $derived(info?.pages ?? []);
  const empty = $derived(info !== undefined && !pages.some((p) => p.strokes > 0 || p.background));
  const count = $derived(pages.filter((p) => selected.has(p.id)).length);
  const name = $derived(info ? sectionName(info.section) : '');
  /** Those of the chosen pages: only they end up in the file. */
  const unchecked = $derived.by(() => {
    if (!info || !TYPESET.includes(format) || count === 0) return 0;
    if (!byPage) return info.unchecked;
    return pages.reduce((n, p) => n + (selected.has(p.id) ? (byPage?.get(p.id) ?? 0) : 0), 0);
  });
  const runLabel = $derived(
    format === 'png'
      ? m.action_export_png({ count: Math.max(1, count) })
      : format === 'tex_zip'
        ? m.action_export_latex()
        : m.action_export_pdf(),
  );

  // The tri-state of Alles exportieren: checked, mixed, empty.
  $effect(() => {
    if (!all) return;
    all.checked = count > 0 && count === pages.length;
    all.indeterminate = count > 0 && count < pages.length;
  });

  onMount(() => {
    const trigger = document.activeElement as HTMLElement | null;
    dialog?.showModal();
    // dialog.open: focus on the selected format, which is there before the pages are.
    dialog?.querySelector<HTMLInputElement>('input[type="radio"]:checked')?.focus();
    void load();
    return () => (returnFocus ?? trigger)?.focus();
  });

  async function load() {
    failed = false;
    try {
      const overview = await app.core.call('export.info', { course, section });
      byPage = overview.unchecked > 0 ? await readingsToCheck() : undefined;
      info = overview;
      setAll(true, overview.pages);
      if (wanted) {
        wanted = false;
        if (!empty) void run();
      }
      // Exportieren pressed again after a failure: the retry button is gone.
      await tick();
      if (!dialog?.contains(document.activeElement) || document.activeElement === dialog) {
        dialog?.querySelector<HTMLInputElement>('input[type="radio"]:checked')?.focus();
      }
    } catch {
      failed = true;
      wanted = false;
    }
  }

  /** How many readings to check each page holds; `export.info` only knows the lecture's sum. */
  async function readingsToCheck(): Promise<ReadonlyMap<DocId, number> | undefined> {
    try {
      const { blocks } = await app.core.call('typeset.get', { course, section });
      // eslint-disable-next-line svelte/prefer-svelte-reactivity -- built once, then only read
      const found = new Map<DocId, number>();
      for (const b of blocks) if (toCheck(b)) found.set(b.page, (found.get(b.page) ?? 0) + 1);
      return found;
    } catch {
      return undefined;
    }
  }

  function setAll(on: boolean, list = pages) {
    selected.clear();
    if (on) for (const p of list) selected.add(p.id);
  }

  function toggle(index: number, extend: boolean) {
    const page = pages[index];
    if (!page) return;
    if (extend) {
      // Shift: the range from the last page toggled takes that page's state.
      const on = selected.has(pages[pivot]?.id ?? '');
      const [from, to] = pivot < index ? [pivot, index] : [index, pivot];
      for (const p of pages.slice(from, to + 1)) {
        if (on) selected.add(p.id);
        else selected.delete(p.id);
      }
    } else {
      if (selected.has(page.id)) selected.delete(page.id);
      else selected.add(page.id);
      pivot = index;
    }
  }

  /** The arrow keys move between thumbnails, row by row in the grid. */
  function gridKey(event: KeyboardEvent, index: number) {
    const columns = Number(
      getComputedStyle(event.currentTarget as HTMLElement).getPropertyValue('--columns') || 3,
    );
    const by: Record<string, number> = {
      ArrowRight: 1,
      ArrowLeft: -1,
      ArrowDown: columns,
      ArrowUp: -columns,
    };
    const step = by[event.key];
    if (step !== undefined) {
      event.preventDefault();
      const next = Math.min(pages.length - 1, Math.max(0, index + step));
      dialog?.querySelectorAll<HTMLElement>('[data-thumb]')[next]?.focus();
    } else if (event.key.toLowerCase() === 'a' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      setAll(count < pages.length);
    }
  }

  async function run() {
    if (busy) return;
    if (!info) {
      // Pressed before the pages are there: it runs as soon as they are.
      wanted = !failed;
      return;
    }
    if (count === 0) {
      // field.invalid: the button stays enabled and says why nothing happens.
      tried = true;
      return;
    }
    busy = true;
    runError = undefined;
    const chosen = pages.filter((p) => selected.has(p.id));
    const request = {
      course,
      section,
      pages: chosen.map((p) => p.id),
      numbers: chosen.map((p) => p.number),
      format,
      stem: m.export_file_lecture({ course: info.course_title, section: name }),
      section_name: name,
      slides: chosen.some((p) => p.background),
    };
    try {
      const started = await exports.start(request);
      if (started === 'cancelled') {
        // Nothing was written; focus goes back to the button.
        primary?.focus();
        return;
      }
      if (started !== 'started') {
        runError = started.error;
        return;
      }
      // The last format used is the device's choice for next time.
      void app.setPrefs({ export_format: format }).catch(() => {});
      close();
    } finally {
      busy = false;
    }
  }

  function close() {
    // Closed while the pages were still loading: the export that waited for them goes too.
    wanted = false;
    dialog?.close();
    onclose();
  }

  function keydown(event: KeyboardEvent) {
    if (matches(event, 'Mod+Enter')) {
      event.preventDefault();
      void run();
    }
  }

  /** Paints a page's thumbnail once it is near the view. */
  function paint(canvas: HTMLCanvasElement, page: DocId) {
    let alive = true;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        observer.disconnect();
        const dpr = devicePixelRatio || 1;
        void thumbnail(page, Math.round(Math.max(THUMB, canvas.clientWidth) * dpr)).then(
          (image) => {
            if (!alive) return;
            canvas.width = image.width;
            canvas.height = image.height;
            canvas.getContext('2d')?.drawImage(image, 0, 0);
            // The canvas has the picture now: the bitmap's memory goes at once, not with the
            // next garbage collection (a lecture of a hundred slides).
            if ('close' in image) image.close();
          },
          () => {},
        );
      },
      { rootMargin: `${THUMB}px` },
    );
    observer.observe(canvas);
    return {
      destroy() {
        alive = false;
        observer.disconnect();
      },
    };
  }
</script>

<dialog
  bind:this={dialog}
  class="sheet"
  aria-labelledby="{uid}-title"
  oncancel={(event) => {
    event.preventDefault();
    close();
  }}
  onkeydown={keydown}
>
  <header class="head">
    <h2 id="{uid}-title">{info ? m.export_title({ section: name }) : m.export_title_loading()}</h2>
    <IconButton
      label={labelOf(actionById('export.close'), locale)}
      icon="x"
      action="export.close"
      place="context"
      tooltip="none"
      onclick={close}
    />
  </header>

  {#if failed}
    <div class="message" role="alert">
      <p>{m.error_generic()}</p>
      <Button variant="secondary" onclick={() => void load()}>{m.action_retry()}</Button>
    </div>
  {:else if empty}
    <div class="message">
      <p>{m.export_empty({ section: name })}</p>
      <Button variant="secondary" data-action="export.close" data-place="context" onclick={close}>
        {labelOf(actionById('export.close'), locale)}
      </Button>
    </div>
  {:else}
    <div class="body">
      <fieldset class="formats">
        <legend>{m.export_format()}</legend>
        {#each FORMATS as f (f.id)}
          <label class="format" data-place="row">
            <input
              type="radio"
              name="{uid}-format"
              value={f.id}
              bind:group={format}
              data-action="export.format"
            />
            <span class="radio" aria-hidden="true"></span>
            <span class="text">
              <span class="name">{f.name()}</span>
              <span class="hint">{f.hint()}</span>
            </span>
          </label>
        {/each}
      </fieldset>

      <section class="pages" aria-labelledby="{uid}-pages" aria-busy={info ? undefined : 'true'}>
        <h3 id="{uid}-pages" class="visually-hidden">{m.export_pages()}</h3>
        {#if !info}
          <!-- Blocks in the place and size of Alles exportieren and the first pages. -->
          <div class="pending" aria-hidden="true">
            <div class="all-row"><span class="line"></span></div>
            <ul class="grid">
              {#each PENDING as i (i)}
                <li class="thumb"><span class="tick"></span><span class="blank"></span></li>
              {/each}
            </ul>
          </div>
        {/if}
        {#if pages.length > 1}
          <div class="all-row">
            <label class="all">
              <input
                bind:this={all}
                type="checkbox"
                data-action="export.all"
                data-place="context"
                onchange={(event) => setAll(event.currentTarget.checked)}
              />
              <span class={['box', { on: count > 0 }]} aria-hidden="true">
                {#if count > 0 && count === pages.length}
                  <Icon name="check" size="menu" />
                {:else if count > 0}
                  <span class="mixed"></span>
                {/if}
              </span>
              <span>{m.export_all()}</span>
            </label>
            <span class="count" aria-live="polite">
              {m.export_count({ selected: count, total: pages.length })}
            </span>
          </div>
        {/if}
        <ul class="grid" aria-label={m.export_pages()}>
          {#each pages as page, i (page.id)}
            {@const on = selected.has(page.id)}
            <li>
              <button
                type="button"
                role="checkbox"
                class="thumb"
                aria-checked={on}
                aria-label={m.page_number({ number: page.number })}
                data-thumb
                data-action="export.page"
                data-place="row"
                onclick={(event) => {
                  toggle(i, event.shiftKey);
                  tried = false;
                }}
                onkeydown={(event) => gridKey(event, i)}
              >
                <!-- The number stands over the sheet with its box, so the edge of the list never
                     cuts it off. -->
                <span class="tick" aria-hidden="true">
                  <span class={['box', { on }]}>
                    {#if on}<Icon name="check" size="menu" />{/if}
                  </span>
                  <span class="number">{page.number}</span>
                </span>
                <canvas
                  use:paint={page.id}
                  aria-hidden="true"
                  style:aspect-ratio="1 / {ratio(page.id)}"
                ></canvas>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    </div>

    <footer class="foot">
      {#if unchecked > 0}
        <div class="note" role="status">
          <p>{m.export_unchecked({ count: unchecked })}</p>
          <Button
            variant="link"
            data-action="export.checkFirst"
            data-place="context"
            onclick={() => {
              dialog?.close();
              oncheckfirst();
            }}
          >
            {labelOf(actionById('export.checkFirst'), locale)}
          </Button>
        </div>
      {/if}
      <!-- Next to the button that was pressed, so the pages above do not move (round of 23
           December 2026, loop 2: the line pushed them down by 33 px). -->
      {#if tried && count === 0}
        <p class="error" role="alert">{m.export_none_selected()}</p>
      {/if}
      {#if runError}<p class="error" role="alert">{runError}</p>{/if}
      <Button
        bind:ref={primary}
        variant="primary"
        data-action="export.run"
        data-place="context"
        aria-keyshortcuts="Control+Enter"
        aria-busy={busy || wanted}
        onclick={() => void run()}
      >
        <Icon name="file-down" size="menu" />
        {runLabel}
      </Button>
    </footer>
  {/if}
</dialog>

<style>
  .sheet {
    width: 100vw;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    border: 0;
    padding: 0;
    background: var(--surface-raised);
    color: var(--text);
    animation: enter var(--motion-200) var(--ease-out);
  }

  .sheet[open] {
    display: grid;
    grid-template-rows: auto 1fr auto;
  }

  .sheet::backdrop {
    background: var(--scrim);
  }

  @media (min-width: 600px) and (min-height: 480px) {
    .sheet {
      width: clamp(var(--slideover-min), 40vw, var(--slideover-max));
      margin-inline-start: auto;
      border-inline-start: 1px solid var(--float-edge);
      box-shadow: var(--shadow-3);
    }

    /* The dark themes' top highlight on its own layer: light themes set --edge-highlight to none,
     * dark themes --shadow-3, and none cannot stand in a shadow list (elevation.test.ts). The
     * dialog does not scroll (its body does), and showModal() makes it position: fixed. */
    .sheet::after {
      position: absolute;
      inset: 0;
      box-shadow: var(--edge-highlight);
      content: '';
      pointer-events: none;
    }
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--bar-top);
    padding: 0 var(--space-8) 0 var(--space-16);
    border-bottom: 1px solid var(--border);
  }

  h2 {
    font: var(--type-h3);
  }

  .body {
    display: grid;
    align-content: start;
    gap: var(--space-24);
    min-height: 0;
    padding: var(--space-16);
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .formats {
    display: grid;
    margin: 0;
    border: 0;
    padding: 0;
  }

  legend {
    margin-bottom: var(--space-8);
    font: var(--type-label);
  }

  .format {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    border-radius: var(--radius-control);
    padding: var(--space-8);
    cursor: pointer;
  }

  @media (hover: hover) and (pointer: fine) {
    .format:hover {
      background: var(--hover-overlay);
    }
  }

  /* The input is stretched over its row, so the whole row is the target (48 dp on touch); the
     drawn radio and box are its face. */
  .format,
  .all {
    position: relative;
  }

  .format input,
  .all input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  .format:has(input:focus-visible),
  .all:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(var(--focus-width) * -1);
  }

  .radio {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--space-24);
    height: var(--space-24);
    border: var(--focus-width) solid var(--border-strong);
    border-radius: var(--radius-round);
    background: var(--bg);
  }

  .format:has(input:checked) .radio {
    border-color: var(--accent);
  }

  .format:has(input:checked) .radio::after {
    content: '';
    width: var(--space-12);
    height: var(--space-12);
    border-radius: var(--radius-round);
    background: var(--accent);
  }

  .mixed {
    width: var(--space-12);
    height: var(--focus-width);
    background: currentColor;
  }

  .format:has(input:checked) {
    background: var(--accent-soft);
  }

  .text {
    display: grid;
  }

  .name {
    font: var(--type-label);
  }

  .hint {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .pages {
    display: grid;
    gap: var(--space-12);
  }

  .all-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
  }

  .all {
    display: inline-flex;
    align-items: center;
    gap: var(--space-12);
    min-height: var(--size-target);
    padding-inline: var(--space-8);
    font: var(--type-label);
    cursor: pointer;
  }

  .count {
    color: var(--text-muted);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  .grid {
    --columns: 3;
    display: grid;
    grid-template-columns: repeat(var(--columns), 1fr);
    gap: var(--space-12);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .thumb {
    display: grid;
    gap: var(--space-4);
    justify-items: start;
    width: 100%;
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: var(--space-4);
    background: none;
    color: var(--text);
    cursor: pointer;
  }

  canvas {
    display: block;
    width: 100%;
    border: 1px solid var(--paper-edge);
    border-radius: var(--radius-paper);
    background: var(--paper);
  }

  .thumb[aria-checked='false'] canvas {
    opacity: 0.55;
  }

  .box {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--space-24);
    height: var(--space-24);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    background: var(--bg);
  }

  .box.on {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--text-on-accent);
  }

  .tick {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: var(--space-24);
  }

  .number {
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  .foot {
    display: grid;
    gap: var(--space-12);
    padding: var(--space-12) var(--space-16) max(var(--space-12), env(safe-area-inset-bottom));
    border-top: 1px solid var(--border);
  }

  /* One line: what happens, and the way out at its end, flush with the button below. */
  .note {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-16);
    font: var(--type-secondary);
  }

  .note p {
    text-wrap: pretty;
  }

  .note :global(.button) {
    flex: none;
  }

  .error {
    color: var(--danger);
    font: var(--type-secondary);
  }

  .message {
    display: grid;
    align-content: start;
    justify-items: center;
    gap: var(--space-16);
    padding: var(--space-48) var(--space-24);
    color: var(--text-muted);
    text-align: center;
    text-wrap: pretty;
  }

  .pending {
    display: grid;
    gap: var(--space-12);
    animation: appear 0s linear var(--motion-100) both;
  }

  .pending .all-row {
    min-height: var(--size-target);
    padding-inline: var(--space-8);
  }

  .line {
    width: 40%;
    height: var(--space-12);
    border-radius: var(--space-4);
    background: var(--skeleton);
  }

  .pending .thumb {
    cursor: default;
  }

  .blank {
    width: 100%;
    aspect-ratio: 210 / 297;
    border-radius: var(--radius-paper);
    background: var(--skeleton);
  }

  @keyframes appear {
    from {
      visibility: hidden;
    }
  }

  @keyframes enter {
    from {
      transform: translateX(var(--space-24));
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .sheet {
      animation: none;
    }
  }
</style>
