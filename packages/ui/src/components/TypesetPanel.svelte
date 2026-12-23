<!--
  The Reinschrift panel (docs/screens/latex-panel.md): the typeset document of the open lecture
  beside the handwriting. A Split Pane panel of the canvas exception E2, not a dialog: the page
  stays usable. The editor places it (beside the page on expanded widths, over its right edge
  on medium, a full-screen sheet on compact) and owns the link to the page; this component owns
  the document: its loading, the reader's state, the count row "7 Lesarten prüfen", the blocks
  and the corrections.

  Pen rule (CLAUDE.md §3): nothing here calls the core or changes the DOM while the pen is down.
  Readings that arrive meanwhile are applied at the lift in one write, and the block the student
  looks at stays where it is (scroll anchoring). An idle panel runs no timer.
-->
<script module lang="ts">
  /** How close to the panel's view a block's ink is painted, in CSS px. */
  const NEAR_PX = 200;
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const watched = new Map<Element, (near: boolean) => void>();
  let observer: IntersectionObserver | undefined;

  /**
   * Tells `near` whether `node` is within 200 px of the view, whenever that changes; returns how
   * to stop watching.
   */
  function nearby(node: Element, near: (near: boolean) => void): () => void {
    observer ??= new IntersectionObserver(
      (entries) => {
        for (const entry of entries) watched.get(entry.target)?.(entry.isIntersecting);
      },
      { rootMargin: `${NEAR_PX}px` },
    );
    watched.set(node, near);
    observer.observe(node);
    return () => {
      watched.delete(node);
      observer?.unobserve(node);
    };
  }
</script>

<script lang="ts">
  import {
    BackendError,
    type Block,
    type BlockType,
    type Doc,
    type DocId,
    type ReaderStatus,
    type SectionId,
    type StrokeId,
  } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick, untrack } from 'svelte';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { placeOf, type ActionContext } from '../actions/types';
  import { app } from '../lib/app.svelte';
  import { errorText } from '../lib/errors';
  import { formatBytes, formatDate, sectionName } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { offeredAlts } from '../lib/render-tex';
  import { router } from '../lib/router.svelte';
  import { typingIn } from '../lib/shortcut';
  import {
    anchorOf,
    blockInView,
    blocksOfStrokes,
    checkList,
    correctable,
    paragraphsOf,
    READ_AS,
    slideOf,
    sourceOf,
    type Crop,
  } from '../lib/typeset';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import TypesetBlock from './TypesetBlock.svelte';
  import '@paigares/preview/style';

  interface Props {
    ctx: ActionContext;
    locale: Locale;
    course: DocId;
    section: SectionId;
    /** Beides, its Vollbild, or the full-screen sheet of narrow windows. */
    mode: 'open' | 'full' | 'sheet';
    /** Paints the handwriting of a block; undefined until the page is there. */
    crop: Crop | undefined;
    /** The lasso selection on the page: its blocks are highlighted here. */
    lasso: { page: DocId; ids: readonly StrokeId[] } | undefined;
    /** The page part in view after the pen lifted; the panel follows it. */
    follow: { page: DocId | undefined; y: number; at: number } | undefined;
    /** Show only the readings to check (the count row, or "Zuerst prüfen" of the export). */
    checking?: boolean;
    /** A block was tapped: its strokes are marked on the page. Undefined: nothing is. */
    onselect: (block: Block | undefined) => void;
    onfullscreen: () => void;
    onclose: () => void;
  }

  let {
    ctx,
    locale,
    course,
    section,
    mode,
    crop,
    lasso,
    follow,
    checking = $bindable(false),
    onselect,
    onfullscreen,
    onclose,
  }: Props = $props();

  const uid = $props.id();
  const gate = app.pen;
  /** The panel follows the page only when the student has not scrolled it for this long. */
  const OWN_SCROLL_MS = 10_000;

  let doc: Doc | undefined = $state.raw();
  let failed = $state(false);
  let reader: ReaderStatus | undefined = $state.raw();
  /** The block expanded in place, by its page and smallest stroke (stable across "Lesen als"). */
  let openId: string | undefined = $state();
  let editingId: string | undefined = $state();
  let offer: { id: string; count: number; page: DocId; anchor: StrokeId } | undefined = $state();
  let notice: { id: string; text: string } | undefined = $state();
  let announce = $state('');
  let readAsFor: { block: Block; anchor: HTMLElement } | undefined = $state.raw();
  /** The order of the check list when it was opened, so a corrected block stays in place. */
  let checkOrder: string[] = $state([]);
  let scroller: HTMLDivElement | undefined = $state();
  let lastOwnScroll = Number.NEGATIVE_INFINITY;
  let alive = true;

  const idOf = (b: Block) => (b.strokes[0] ? `${b.page}/${b.strokes[0]}` : b.key);
  const blocks = $derived(doc?.blocks ?? []);
  const remaining = $derived(checkList(blocks));
  const shown = $derived.by(() => {
    if (!checking) return blocks;
    const byId = new Map(blocks.map((b) => [idOf(b), b]));
    const kept = checkOrder.map((id) => byId.get(id)).filter((b): b is Block => b !== undefined);
    const fresh = remaining.filter((b) => !checkOrder.includes(idOf(b)));
    return [...kept, ...fresh];
  });
  /**
   * What the list shows: handwritten lines of one paragraph as one paragraph, and in the check
   * list every reading for itself.
   */
  const paragraphs = $derived(checking ? shown.map((b) => [b]) : paragraphsOf(shown));
  const highlighted = $derived(
    lasso ? blocksOfStrokes(blocks, lasso.page, lasso.ids) : new Set<string>(),
  );
  const canWrite = $derived(placeOf(actionById('block.edit'), ctx) !== 'none');
  const fullscreenShown = $derived(placeOf(actionById('typeset.fullscreen'), ctx) === 'header');

  $effect(() => {
    if (checking && checkOrder.length === 0) checkOrder = remaining.map(idOf);
    if (!checking && checkOrder.length > 0) checkOrder = [];
  });

  /** What a slide's picture depends on beside the slide: the ink of its page. */
  const inkOf = (slide: Block) =>
    blocks
      .filter((b) => b.page === slide.page && b.region)
      .map((b) => b.region)
      .join(' ');

  // ----- loading -----

  let loading: Promise<void> | undefined;
  let again = false;

  /**
   * Reads the document again: never under the pen, one call at a time, and the changes that
   * arrive during a call share the next one. The new blocks are written at the lift in one
   * write, with the block in view kept in place.
   */
  function reload(): Promise<void> {
    if (loading) {
      again = true;
      return loading;
    }
    loading = (async () => {
      do {
        again = false;
        await gate.up();
        if (!alive) return;
        try {
          const next = await app.core.call('typeset.get', { course, section });
          await gate.up();
          if (!alive) return;
          await anchored(() => {
            doc = next;
            failed = false;
          });
        } catch {
          await gate.up();
          if (alive && !doc) failed = true;
        }
      } while (again && alive);
    })().finally(() => {
      loading = undefined;
    });
    return loading;
  }

  /**
   * Runs a write that changes the blocks without moving the block at the top of the view. A line
   * that is confirmed joins its paragraph, and a button may go with the question it answered: the
   * focus then goes to the block, so a keyboard keeps its place.
   */
  async function anchored(write: () => void) {
    const focused = document.activeElement;
    const face =
      focused && scroller?.contains(focused)
        ? focused.closest('li')?.querySelector<HTMLElement>('button[data-block]')
        : undefined;
    const beside = paragraphs.find((p) => p[0]?.key === face?.dataset['block']);
    const held = beside?.find((b) => idOf(b) === openId) ?? beside?.[0];
    const box = scroller?.getBoundingClientRect();
    const first = box
      ? [...(scroller?.querySelectorAll<HTMLElement>('[data-key]') ?? [])].find(
          (el) => el.getBoundingClientRect().bottom > box.top,
        )
      : undefined;
    const key = first?.dataset['key'];
    const before = first?.getBoundingClientRect().top;
    write();
    await tick();
    if (held && !focused?.isConnected) {
      const now = blocks.find((b) => idOf(b) === idOf(held));
      if (now) faceOf(now)?.focus({ preventScroll: true });
    }
    if (!scroller || !key || before === undefined) return;
    const after = scroller
      .querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]`)
      ?.getBoundingClientRect().top;
    if (after !== undefined && after !== before) scroller.scrollTop += after - before;
  }

  async function loadReader() {
    try {
      await gate.up();
      const status = await app.core.call('reader.status', {});
      await gate.up();
      if (alive) reader = status;
    } catch {
      // Without an answer the panel shows no reader row; the blocks say what they are.
    }
  }

  onMount(() => {
    void reload();
    void loadReader();
    const stops = [
      app.core.events([{ topic: 'course', course }, { topic: 'reader' }], (event) => {
        if (event.type === 'readings_changed' && event.section === section) readingsArrived();
        // New ink makes new blocks to read. A course change comes with every stroke, so the
        // document is read once the writing pauses, never between two strokes (the core's queue
        // belongs to the ink then).
        if (event.type === 'course_changed') reloadLater();
        if (event.type === 'reader_changed') {
          void gate.up().then(() => {
            if (alive) reader = event.status;
          });
        }
      }),
      provide('typeset.check', () => toggleCheck()),
      provide('block.next', () => step(1)),
      provide('block.previous', () => step(-1)),
      provide('block.edit', () => editFocused()),
      provide('typeset.settings', () => router.go({ name: 'settings' })),
      provide('typeset.reload', () => {
        failed = false;
        void reload();
      }),
    ];
    return () => {
      alive = false;
      clearTimeout(pauseTimer);
      clearTimeout(readingsTimer);
      stops.forEach((stop) => stop());
      onselect(undefined);
    };
  });

  /** The writing pause after which new ink is read into the document. */
  const PAUSE_MS = 800;
  let pauseTimer: ReturnType<typeof setTimeout> | undefined;

  /** Reads the document once no change has come for {@link PAUSE_MS}; the timer then ends. */
  function reloadLater() {
    clearTimeout(pauseTimer);
    pauseTimer = setTimeout(() => {
      pauseTimer = undefined;
      void reload();
    }, PAUSE_MS);
  }

  /** How long the panel collects news of the reader before it reads the document again. */
  const READINGS_MS = 200;
  let readingsTimer: ReturnType<typeof setTimeout> | undefined;

  /**
   * The reader tells every block it starts, reads or gives up on (docs/api/test3.md §4), so its
   * events come in bursts: the first one opens a short wait, the others share its one reload. The
   * wait never grows, so readings also show while the reader keeps working.
   */
  function readingsArrived() {
    readingsTimer ??= setTimeout(() => {
      readingsTimer = undefined;
      void reload();
    }, READINGS_MS);
  }

  /**
   * Back in the window: the model may have been downloaded meanwhile, in a terminal. The core
   * looks for it when it is asked (docs/api/test3.md §3).
   */
  function windowFocused() {
    if (reader?.state === 'no_model' || reader?.state === 'off') void loadReader();
  }

  // ----- linking with the page -----

  /** The block element of `b`, if it is shown. */
  function elementOf(b: Block): HTMLElement | null | undefined {
    return scroller?.querySelector<HTMLElement>(`[data-key="${CSS.escape(b.key)}"]`);
  }

  /** The button of the block or paragraph that shows `b`. */
  function faceOf(b: Block): HTMLElement | null | undefined {
    return elementOf(b)?.closest('li')?.querySelector<HTMLElement>('button[data-block]');
  }

  function scrollToBlock(b: Block) {
    const el = elementOf(b);
    if (!el || !scroller) return;
    const top = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    const bottom = top + el.getBoundingClientRect().height;
    if (top >= 0 && bottom <= scroller.clientHeight) return;
    scroller.scrollTop += top;
  }

  /** Whether the student scrolled the panel lately or works on a block: then it stays. */
  const holding = () =>
    openId !== undefined ||
    editingId !== undefined ||
    performance.now() - lastOwnScroll < OWN_SCROLL_MS;

  // The panel follows the page after the pen lifted (the editor sends it 2 s later), once per
  // lift: a reload of the document does not scroll it again.
  let followed = 0;
  $effect(() => {
    const at = follow;
    if (!at || at.at === followed) return;
    followed = at.at;
    untrack(() => {
      const target = blockInView(blocks, at.page, at.y);
      if (target && !gate.down && !holding()) scrollToBlock(target);
    });
  });

  // A new lasso selection on the page shows its first block, once.
  let lassoed = '';
  $effect(() => {
    const key = lasso ? `${lasso.page} ${lasso.ids.join()}` : '';
    if (key === lassoed) return;
    lassoed = key;
    untrack(() => {
      const first = blocks.find((b) => highlighted.has(b.key));
      if (first && !gate.down && !holding()) scrollToBlock(first);
    });
  });

  function ownScroll() {
    lastOwnScroll = performance.now();
  }

  // ----- blocks -----

  function toggle(b: Block) {
    const id = idOf(b);
    notice = undefined;
    if (openId === id) {
      openId = undefined;
      editingId = undefined;
      onselect(undefined);
      return;
    }
    openId = id;
    editingId = undefined;
    if (offer?.id !== id) offer = undefined;
    onselect(b);
  }

  function faces(): HTMLElement[] {
    return [...(scroller?.querySelectorAll<HTMLElement>('button[data-block]') ?? [])];
  }

  /** J and K: the next or previous block, expanded and marked on the page. */
  function step(by: 1 | -1) {
    const focused = (document.activeElement as HTMLElement | null)?.dataset['block'];
    const lines = paragraphs.find((p) => p[0]?.key === focused);
    const open = shown.find((b) => idOf(b) === openId);
    // From the block with focus; inside a paragraph from its expanded line.
    const from = lines && !(open && lines.includes(open)) ? lines[0] : open;
    const next = Math.min(shown.length - 1, Math.max(0, (from ? shown.indexOf(from) : -1) + by));
    const b = shown[next];
    if (!b) return;
    if (idOf(b) !== openId) toggle(b);
    faceOf(b)?.focus();
    scrollToBlock(b);
  }

  /** E: LaTeX bearbeiten for the open block, or the one that has focus. */
  function editFocused() {
    const focused = (document.activeElement as HTMLElement | null)?.dataset['block'];
    const b =
      shown.find((x) => idOf(x) === openId) ?? shown.find((x) => x.key === focused) ?? undefined;
    if (!b || !correctable(b)) return;
    if (idOf(b) !== openId) toggle(b);
    editingId = idOf(b);
  }

  function toggleCheck() {
    checking = !checking;
    openId = undefined;
    editingId = undefined;
    onselect(undefined);
    if (scroller) scroller.scrollTop = 0;
  }

  /** A command of the journal, in its turn behind the strokes written so far. */
  function command<T>(call: () => Promise<T>): Promise<T> {
    return app.inTurn(call);
  }

  async function correct(b: Block, text: string): Promise<string | undefined> {
    const anchor = anchorOf(b);
    if (!anchor) return undefined;
    try {
      const done = await command(() =>
        app.core.call('reading.correct', { session: app.session, page: b.page, anchor, text }),
      );
      await gate.up();
      app.noteUndo(done.undo);
      editingId = undefined;
      notice = undefined;
      offer =
        done.same_count > 0
          ? { id: idOf(b), count: done.same_count, page: b.page, anchor }
          : undefined;
      announce = m.typeset_corrected();
      await reload();
      return undefined;
    } catch (error) {
      return error instanceof BackendError && error.msgKey !== 'error.internal'
        ? errorText(error)
        : m.error_correction_save();
    }
  }

  /**
   * An alternative, from its chip or keys 1 to 3: a correction whose failure is said under the
   * block (review of #63: it went unsaid).
   */
  async function pick(b: Block, text: string) {
    const error = await correct(b, text);
    if (error) notice = { id: idOf(b), text: error };
  }

  async function accept(b: Block) {
    const anchor = anchorOf(b);
    if (!anchor) return;
    try {
      const done = await command(() =>
        app.core.call('reading.accept', {
          session: app.session,
          page: b.page,
          anchor,
          text: sourceOf(b.content),
        }),
      );
      await gate.up();
      app.noteUndo(done.undo);
      notice = undefined;
      announce = m.typeset_accepted();
    } catch (error) {
      // A reading that arrived since is never confirmed unseen: show it, say so.
      notice = { id: idOf(b), text: errorText(error) };
    }
    await reload();
  }

  async function sameFix() {
    const o = offer;
    if (!o) return;
    offer = undefined;
    try {
      const done = await command(() =>
        app.core.call('reading.correct_same', {
          session: app.session,
          page: o.page,
          anchor: o.anchor,
        }),
      );
      await gate.up();
      app.noteUndo(done.undo);
      announce = m.typeset_fixed_same({ count: done.count });
    } catch (error) {
      notice = { id: o.id, text: errorText(error) };
    }
    await reload();
  }

  async function setType(b: Block, blockType: BlockType) {
    const anchor = anchorOf(b);
    readAsFor = undefined;
    if (!anchor) return;
    try {
      const done = await command(() =>
        app.core.call('reading.set_type', {
          session: app.session,
          page: b.page,
          anchor,
          block_type: blockType,
        }),
      );
      await gate.up();
      app.noteUndo(done.undo);
    } catch (error) {
      notice = { id: idOf(b), text: errorText(error) };
    }
    await reload();
  }

  async function retry(b: Block) {
    const anchor = anchorOf(b);
    await gate.up();
    await app.core.call('reading.retry', { page: b.page, anchor: anchor ?? null }).catch(() => {});
    await reload();
  }

  const TYPE_LABEL: Record<string, () => string> = {
    paragraph: m.block_type_paragraph,
    math: m.block_type_math,
    heading: m.block_type_heading,
    definition: m.block_type_definition,
    theorem: m.block_type_theorem,
    proof: m.block_type_proof,
    example: m.block_type_example,
    remark: m.block_type_remark,
    code: m.block_type_code,
  };

  const readAsGroups = $derived.by((): MenuItem[][] => {
    const target = readAsFor?.block;
    if (!target) return [];
    return [
      READ_AS.map((t) => ({
        id: `block.readAs.${t}`,
        label: TYPE_LABEL[t]?.() ?? t,
        checked: target.block_type === t,
        run: () => void setType(target, t),
      })),
    ];
  });

  /**
   * Listens on a node for events its role does not announce: the panel's keys for its blocks,
   * and the student's own scrolling of the document (passive).
   */
  function listen(node: HTMLElement, events: Record<string, (event: Event) => void>) {
    for (const [name, handler] of Object.entries(events)) {
      node.addEventListener(name, handler, { passive: name !== 'keydown' });
    }
    return {
      destroy() {
        for (const [name, handler] of Object.entries(events))
          node.removeEventListener(name, handler);
      },
    };
  }

  function keydown(event: Event) {
    if (!(event instanceof KeyboardEvent)) return;
    if (event.defaultPrevented || typingIn(event.target)) return;
    const open = shown.find((b) => idOf(b) === openId);
    // 1 to 3 pick an alternative of the open block, only here (never the Stift).
    if (/^[1-3]$/.test(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      const alt = open && offeredAlts(open)[Number(event.key) - 1];
      if (open && alt && canWrite) void pick(open, alt.text);
      return;
    }
    if (event.key === 'Escape' && open) {
      event.preventDefault();
      event.stopPropagation();
      const face = faceOf(open);
      toggle(open);
      face?.focus();
      return;
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const all = faces();
      const at = all.indexOf(document.activeElement as HTMLElement);
      if (at < 0) return;
      event.preventDefault();
      all[
        Math.min(all.length - 1, Math.max(0, at + (event.key === 'ArrowDown' ? 1 : -1)))
      ]?.focus();
    }
  }

  // ----- the reader's row -----

  interface ReaderRow {
    text: string;
    /** What to type in a terminal: the app does not download the model itself yet. */
    command?: string;
    action?: string;
  }

  const readerRow = $derived.by((): ReaderRow | undefined => {
    switch (reader?.state) {
      case 'off':
        return { text: m.typeset_no_reader(), action: 'typeset.settings' };
      case 'no_model':
        return {
          text: m.typeset_model_needed({ size: formatBytes(reader.size, locale) }),
          command: m.typeset_model_command(),
        };
      case 'downloading':
        return {
          text: m.typeset_model_loading({
            done: formatBytes(reader.done, locale),
            size: formatBytes(reader.size, locale),
          }),
        };
      case 'offline':
        return { text: m.typeset_server_offline() };
      default:
        return undefined;
    }
  });
</script>

<svelte:window onfocus={windowFocused} />

<section
  class={['panel', mode]}
  aria-labelledby="{uid}-title"
  data-key-scope="panel"
  use:listen={{ keydown }}
>
  <header class="head">
    <h2 id="{uid}-title">{m.typeset_title()}</h2>
    <span class="tools">
      {#if fullscreenShown}
        {@const full = mode === 'full'}
        <IconButton
          label={full ? m.action_typeset_fullscreen_exit() : m.action_typeset_fullscreen()}
          icon={full ? 'minimize-2' : 'maximize-2'}
          shortcut="F"
          action="typeset.fullscreen"
          place="header"
          pressed={full}
          tooltip="below"
          onclick={onfullscreen}
        />
      {/if}
      <IconButton
        label={labelOf(actionById('typeset.close'), locale)}
        icon="x"
        action="typeset.close"
        place="header"
        tooltip="below-end"
        onclick={onclose}
      />
    </span>
  </header>

  {#if readerRow}
    <div class="status" role="status">
      <p>{readerRow.text}</p>
      {#if readerRow.command}<code>{readerRow.command}</code>{/if}
      {#if readerRow.action}
        {@const action = actionById(readerRow.action)}
        <Button
          variant="secondary"
          data-action={action.id}
          data-place="context"
          onclick={() => void action.run(ctx)}
        >
          {labelOf(action, locale)}
        </Button>
      {/if}
    </div>
  {/if}

  {#if doc && (remaining.length > 0 || checking)}
    <button
      type="button"
      class="count"
      data-action="typeset.check"
      data-place="row"
      aria-pressed={checking}
      onclick={toggleCheck}
    >
      {#if checking}
        <Icon name="chevron-left" size="menu" />
        <span>{m.typeset_all_blocks()}</span>
      {:else}
        <span>{m.typeset_to_check({ count: remaining.length })}</span>
        <Icon name="chevron-right" size="menu" />
      {/if}
    </button>
  {/if}

  <div
    class="scroll"
    bind:this={scroller}
    use:listen={{ wheel: ownScroll, touchmove: ownScroll, pointerdown: ownScroll }}
  >
    {#if failed}
      <div class="message" role="alert">
        <p>{m.typeset_error()}</p>
        <Button
          variant="secondary"
          data-action="typeset.reload"
          data-place="context"
          onclick={() => void actionById('typeset.reload').run(ctx)}
        >
          {labelOf(actionById('typeset.reload'), locale)}
        </Button>
      </div>
    {:else if !doc}
      <div class="skeleton" aria-hidden="true">
        <span class="line title"></span>
        <span class="line"></span>
        <span class="line short"></span>
        <span class="line"></span>
      </div>
    {:else if blocks.length === 0}
      <p class="message">{m.typeset_empty()}</p>
    {:else}
      <article class="doc">
        <p class="course">{doc.course.title}</p>
        <h3 class="lecture">
          {sectionName(doc.section)}
          <span class="date">{formatDate(doc.section.date, locale)}</span>
        </h3>
        {#if checking && remaining.length === 0}
          <p class="message done">{m.typeset_nothing_to_check()}</p>
        {/if}
        <ul class="blocks" aria-label={m.typeset_blocks_label()}>
          {#each paragraphs as lines (lines[0]?.key)}
            {@const open = lines.find((b) => idOf(b) === openId)}
            {@const block = open ?? (lines[0] as Block)}
            {@const id = idOf(block)}
            <TypesetBlock
              {lines}
              {open}
              {locale}
              {gate}
              {crop}
              watch={nearby}
              ink={slideOf(block) ? inkOf(block) : ''}
              selected={highlighted}
              editing={open !== undefined && editingId === id}
              canWrite={canWrite && correctable(block)}
              offer={offer?.id === id ? offer.count : 0}
              notice={notice?.id === id ? notice.text : undefined}
              ontoggle={toggle}
              onalt={(text) => void pick(block, text)}
              onaccept={() => void accept(block)}
              onedit={() => (editingId = id)}
              oncancel={() => (editingId = undefined)}
              onsave={(text) => correct(block, text)}
              onreadas={(anchor) => (readAsFor = { block, anchor })}
              onsamefix={() => void sameFix()}
              onretry={() => void retry(block)}
            />
          {/each}
        </ul>
      </article>
    {/if}
  </div>
  <p class="visually-hidden" aria-live="polite">{announce}</p>

  {#if readAsFor}
    <Menu
      anchor={readAsFor.anchor}
      label={labelOf(actionById('block.readAs'), locale)}
      groups={readAsGroups}
      placement={{ side: 'below', align: 'start' }}
      onclose={() => (readAsFor = undefined)}
    />
  {/if}
</section>

<style>
  .panel {
    display: grid;
    grid-template-rows: auto auto auto 1fr;
    min-width: 0;
    min-height: 0;
    border-inline-start: 1px solid var(--border);
    background: var(--pv-paper);
    color: var(--pv-text);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--bar-top);
    padding: 0 var(--space-8) 0 var(--space-16);
    border-bottom: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
  }

  h2 {
    font: var(--type-h3);
  }

  .tools {
    display: inline-flex;
    gap: var(--space-4);
  }

  .status {
    display: grid;
    gap: var(--space-8);
    justify-items: start;
    padding: var(--space-12) var(--space-16);
    border-bottom: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font: var(--type-secondary);
  }

  /* The command wraps inside the row and can be selected, to take it into a terminal. */
  .status code {
    max-width: 100%;
    border-radius: var(--radius-paper);
    padding: var(--space-4) var(--space-8);
    background: var(--surface);
    font: var(--type-code);
    overflow-wrap: anywhere;
    user-select: text;
  }

  .count {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-8);
    min-height: var(--row-one-line);
    margin: 0;
    border: 0;
    border-bottom: 1px solid var(--border);
    padding: 0 var(--space-16);
    background: var(--bg);
    color: var(--text);
    font: var(--type-label);
    text-align: start;
    cursor: pointer;
  }

  .count[aria-pressed='true'] {
    justify-content: start;
  }

  @media (hover: hover) and (pointer: fine) {
    .count:hover {
      background: var(--hover-overlay);
    }
  }

  .scroll {
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .doc {
    max-width: var(--type-document-measure);
    margin-inline: auto;
    padding: var(--space-16) var(--space-12) var(--space-48);
    font-family: var(--font-document);
    font-size: var(--type-document-size);
    line-height: 1.5;
  }

  .course {
    padding-inline: var(--space-12);
    color: var(--pv-muted);
    font: var(--type-secondary);
  }

  .lecture {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-12);
    margin-bottom: var(--space-12);
    padding-inline: var(--space-12);
    font: var(--type-h3);
    font-family: var(--font-document);
  }

  .date {
    color: var(--pv-muted);
    font: var(--type-secondary);
  }

  .blocks {
    display: grid;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .message {
    max-width: 40ch;
    margin: var(--space-48) auto;
    padding: 0 var(--space-16);
    color: var(--text-muted);
    font: var(--type-body);
    text-align: center;
    text-wrap: pretty;
  }

  div.message {
    display: grid;
    gap: var(--space-16);
    justify-items: center;
  }

  .message.done {
    margin: var(--space-12) 0;
    text-align: start;
  }

  /* page.loading: block-shaped lines after 100 ms, no spinner. */
  .skeleton {
    display: grid;
    gap: var(--space-16);
    padding: var(--space-24) var(--space-24);
    animation: appear 0s linear var(--motion-100) both;
  }

  .line {
    height: var(--space-16);
    border-radius: var(--radius-control);
    background: var(--surface);
  }

  .line.title {
    width: 40%;
    height: var(--space-24);
  }

  .line.short {
    width: 60%;
  }

  @keyframes appear {
    from {
      visibility: hidden;
    }
  }

  /* Uncertain tokens: a dotted underline in the warning colour; KaTeX output is not scoped. */
  .panel :global(.pg-unsure) {
    border-bottom: var(--focus-width) dotted var(--confidence-low);
  }

  .panel :global(.katex-display) {
    margin: var(--space-4) 0;
  }
</style>
