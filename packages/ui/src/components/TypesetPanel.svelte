<!--
  The Reinschrift panel (docs/screens/latex-panel.md): the typeset document of the open lecture
  beside the handwriting. A Split Pane panel of the canvas exception E2, not a dialog: the page
  stays usable. The editor places it (beside the page on expanded widths, below it on medium, a
  full-screen sheet on compact) and owns the link to the page; this component owns the document:
  its loading, the reader's state, the check list behind "7 Lesarten prüfen", the blocks and the
  corrections. What was typed and not saved lives in lib/drafts.svelte.ts, by block.

  In the check list a decision goes on by itself: the decided entry closes to one line that says
  what was done, and the next open one opens in view. In the document nothing jumps.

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
    type BlockAt,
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
  import { drafts } from '../lib/drafts.svelte';
  import { cannotReadHere, errorText, modelErrorText } from '../lib/errors';
  import { formatBytes, formatDate, sectionName } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { spotIn, type Point } from '../lib/place';
  import { offeredAlts } from '../lib/render-tex';
  import { router } from '../lib/router.svelte';
  import { copyText } from '../lib/server';
  import { typingIn } from '../lib/shortcut';
  import {
    anchorOf,
    blockInView,
    blockOf,
    blocksOfStrokes,
    checkEntries,
    checkList,
    choicesOf,
    confirmable,
    correctable,
    heldEntries,
    idOf,
    isCode,
    paragraphsOf,
    READ_AS,
    slideOf,
    sourceOf,
    toCheck,
    type Crop,
  } from '../lib/typeset';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import TypesetBlock from './TypesetBlock.svelte';
  import type { SourceSpan } from '@paigares/preview';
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
    /** The page part in view, as the panel opened or after the pen lifted; the panel follows it. */
    follow: { page: DocId | undefined; y: number; at: number } | undefined;
    /** Show only the readings to check (the header's entry, or "Zuerst prüfen" of the export). */
    checking?: boolean;
    /**
     * The open block: its strokes are marked on the page, and with `reveal` (it was tapped) the
     * page goes there. Undefined: no block is open.
     */
    onselect: (block: Block | undefined, reveal: boolean) => void;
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

  const gate = app.pen;
  /** The panel follows the page only when the student has not scrolled it for this long. */
  const OWN_SCROLL_MS = 10_000;

  let doc: Doc | undefined = $state.raw();
  let failed = $state(false);
  let reader: ReaderStatus | undefined = $state.raw();
  /** The block expanded in place, by its name (`idOf`). */
  let openId: string | undefined = $state();
  let offer: { id: string; count: number; page: DocId; anchor: StrokeId } | undefined = $state();
  let notice: { id: string; text: string } | undefined = $state();
  /** The open block's other readings in the order they stood in when one was chosen. */
  let order: { id: string; texts: string[] } | undefined = $state.raw();
  /** What was decided last: said in the block's place, and no second tap decides again. */
  let decided: { id: string; at: number; said: string | undefined } | undefined = $state.raw();
  /** What was decided in the check list since it was opened, by block. */
  let done: ReadonlyMap<string, Decision> = $state.raw(new Map());
  /** The blocks whose correction is on its way to the core. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const busy = new Set<string>();
  /** After a decision a block takes no other for this long: a double tap is one tap. */
  const DECIDED_MS = 600;
  /** When the check list went on to another entry: a tap already on its way meant what was there. */
  let movedAt = Number.NEGATIVE_INFINITY;
  const justMoved = () => performance.now() - movedAt < DECIDED_MS;
  /** Counts the decisions, to tell an answer of the core that was asked for before the last one. */
  let decisions = 0;
  /** What stays free under an answer that is scrolled into view, in CSS pixels. */
  const ANSWER_GAP = 8;
  /** The last announcement; `n` makes the same words news again for a screen reader. */
  let said = $state.raw({ text: '', n: 0 });
  let readAsFor: { block: Block; anchor: HTMLElement } | undefined = $state.raw();
  /** The entries of the check list since it was opened, so a decided one stays in its place. */
  let held: string[][] = $state.raw([]);
  let root: HTMLElement | undefined = $state();
  let scroller: HTMLDivElement | undefined = $state();
  let row: HTMLDivElement | undefined = $state();
  let lastOwnScroll = Number.NEGATIVE_INFINITY;
  let alive = true;

  const blocks = $derived(doc?.blocks ?? []);
  const remaining = $derived(checkList(blocks));

  /** How a reading was decided. */
  type Decision = 'corrected' | 'accepted';
  /** What is said about `count` decided readings. */
  const saidOf = (how: Decision, count: number) =>
    how === 'corrected' ? m.typeset_corrected({ count }) : m.typeset_accepted({ count });

  /** One item of the list: the lines set as one, and in the check list what they stand for. */
  interface Entry {
    id: string;
    lines: readonly Block[];
    same: readonly Block[];
  }
  /**
   * What the list shows: handwritten lines of one paragraph as one paragraph, and in the check
   * list every reading for itself, identical ones as one entry.
   */
  const entries = $derived.by((): Entry[] => {
    if (!checking) {
      return paragraphsOf(blocks).map((lines) => ({
        id: idOf(lines[0] as Block),
        lines,
        same: [],
      }));
    }
    return heldEntries(held, blocks).map((same) => {
      const first = same[0] as Block;
      return { id: idOf(first), lines: [same.find((b) => idOf(b) === openId) ?? first], same };
    });
  });
  /** What a decided entry of the check list says; undefined while a reading of it is open. */
  function doneText(same: readonly Block[]): string | undefined {
    const [how] = same.map((b) => done.get(idOf(b)));
    return how && same.every((b) => done.has(idOf(b))) ? saidOf(how, same.length) : undefined;
  }
  /** The blocks the list shows, line by line. */
  const shown = $derived(entries.flatMap((e) => e.lines));
  const highlighted = $derived(
    lasso ? blocksOfStrokes(blocks, lasso.page, lasso.ids) : new Set<string>(),
  );
  const canWrite = $derived(placeOf(actionById('block.edit'), ctx) !== 'none');
  const fullscreenShown = $derived(placeOf(actionById('typeset.fullscreen'), ctx) === 'header');
  const closeShown = $derived(placeOf(actionById('typeset.close'), ctx) === 'header');

  $effect(() => {
    if (!checking) {
      if (held.length > 0) held = [];
      if (done.size > 0) done = new Map();
      return;
    }
    // Readings that became uncertain join the list at its end. With nothing new nothing is
    // written, or the effect would run for ever (review of 23 December 2026).
    const known = new Set(held.flat());
    const fresh = checkEntries(remaining.filter((b) => !known.has(idOf(b))));
    if (fresh.length > 0) held = [...held, ...fresh.map((e) => e.map(idOf))];
  });

  /** The other readings `b` offers, in the order the open block shows them. */
  function choicesFor(b: Block): string[] {
    return choicesOf(
      offeredAlts(b).map((a) => a.text),
      sourceOf(b.content),
      order?.id === idOf(b) ? order.texts : undefined,
    );
  }

  /** Says `text` once to a screen reader, also when it is what it said last. */
  function announce(text: string) {
    said = { text, n: said.n + 1 };
  }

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
        // This read answers every change heard of so far: no timer asks for it again.
        clearTimeout(pauseTimer);
        clearTimeout(readingsTimer);
        pauseTimer = readingsTimer = undefined;
        const asked = decisions;
        try {
          const next = await app.core.call('typeset.get', { course, section });
          await gate.up();
          if (!alive) return;
          // Asked for before a decision, it shows the reading as it was: ask again.
          if (asked !== decisions) {
            again = true;
            continue;
          }
          const back = takenBack(next.blocks);
          await anchored(() => {
            carry(doc?.blocks ?? [], next.blocks);
            doc = next;
            failed = false;
          });
          if (back) await moveTo(back);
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
   * The decision of the check list that `next` no longer has, because Rückgängig took it back:
   * its question stands again. New ink over a corrected reading is no such step.
   */
  function takenBack(next: readonly Block[]): Block | undefined {
    return next.find((b) => done.has(idOf(b)) && toCheck(b) && b.status !== 'stale');
  }

  /**
   * What belongs to a block goes on with its handwriting into the next document: the open block
   * and its mark on the page, the draft, a note. What was about a reading that is gone goes.
   */
  function carry(before: readonly Block[], next: readonly Block[]) {
    drafts.follow(next);
    const now = (id: string | undefined): Block | undefined => {
      if (id === undefined) return undefined;
      const same = next.find((b) => idOf(b) === id);
      if (same) return same;
      const old = before.find((b) => idOf(b) === id);
      return old && blockOf(next, old.page, old.strokes);
    };
    if (openId !== undefined) {
      const old = before.find((b) => idOf(b) === openId);
      const b = now(openId);
      if (order?.id === openId) order = b && { ...order, id: idOf(b) };
      const offers = (x: Block) => [sourceOf(x.content), ...x.alts.map((a) => a.text)].join('\n');
      if (b && old && offers(old) !== offers(b)) {
        // Other readings stand there now: a tap already on its way meant the ones before.
        // Without the decision (Rückgängig took it back) the question stands again.
        const kept = decided?.id === openId && !toCheck(b) ? decided.said : undefined;
        decided = { id: idOf(b), at: performance.now(), said: kept };
      } else if (decided?.id === openId) {
        decided = b && {
          ...decided,
          id: idOf(b),
          said: toCheck(b) ? undefined : decided.said,
        };
      }
      openId = b && idOf(b);
      onselect(b, false);
    }
    if (notice) {
      const b = now(notice.id);
      notice = b && { ...notice, id: idOf(b) };
    }
    if (offer) {
      const b = now(offer.id);
      offer = b?.origin?.corrected ? { ...offer, id: idOf(b) } : undefined;
    }
    if (done.size > 0) {
      const kept = [...done].flatMap(([id, how]): [string, Decision][] => {
        const b = now(id);
        return b && !toCheck(b) ? [[idOf(b), how]] : [];
      });
      done = new Map(kept);
    }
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
    const lines = entries.find((e) => e.lines[0]?.key === face?.dataset['block'])?.lines;
    const mine = lines?.find((b) => idOf(b) === openId) ?? lines?.[0];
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
    // A field that was drawn anew takes the focus itself.
    const typing = openId !== undefined && drafts.of(openId) !== undefined;
    if (mine && !typing && !focused?.isConnected) {
      const now = blockOf(blocks, mine.page, mine.strokes);
      if (now) faceOf(now)?.focus({ preventScroll: true });
    }
    if (!scroller || !key || before === undefined) return;
    const after = scroller
      .querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]`)
      ?.getBoundingClientRect().top;
    if (after !== undefined && after !== before) scroller.scrollTop += after - before;
  }

  /**
   * The reader's state as the row says it. A download reports twice a second, so a screen reader
   * hears of its start only; the button that started it is gone then, and the focus stays in the
   * panel.
   */
  function showReader(status: ReaderStatus) {
    const started = status.state === 'downloading' && reader?.state === 'no_model';
    const pressed = document.activeElement;
    const held = pressed !== null && row?.contains(pressed) === true;
    reader = status;
    if (started && readerRow) announce(readerRow.text);
    if (!held) return;
    void tick().then(() => {
      if (!pressed.isConnected) root?.focus({ preventScroll: true });
    });
  }

  async function loadReader() {
    try {
      await gate.up();
      const status = await app.core.call('reader.status', {});
      await gate.up();
      if (alive) showReader(status);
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
            if (alive) showReader(event.status);
          });
        }
      }),
      provide('typeset.check', () => toggleCheck()),
      provide('block.next', () => step(1)),
      provide('block.previous', () => step(-1)),
      provide('block.edit', () => editFocused()),
      provide('typeset.settings', () => openReaderSettings()),
      provide('reader.download', () => downloadModel()),
      provide('reader.copyCommand', () => copyCommand()),
      provide('reader.retry', () => tryReader()),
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
      if (openId !== undefined) drafts.leave(openId);
      onselect(undefined, false);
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
   * Back in the window: the model or the program that runs it may have been installed meanwhile,
   * in a terminal. The core looks for them when it is asked (docs/api/test3.md §3).
   */
  function windowFocused() {
    const fixable = ['no_model', 'no_runtime', 'failing', 'off'];
    if (reader && fixable.includes(reader.state)) void loadReader();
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

  /** Scrolls the document by as little as shows all of `el`, or its top when it is too tall. */
  function reveal(el: HTMLElement) {
    if (!scroller) return;
    const view = scroller.getBoundingClientRect();
    const box = el.getBoundingClientRect();
    const above = box.top - view.top - ANSWER_GAP;
    const below = box.bottom - view.bottom + ANSWER_GAP;
    if (above < 0) scroller.scrollTop += above;
    else if (below > 0) scroller.scrollTop += Math.min(above, below);
  }

  /**
   * What the open block has to say after a decision can stand outside a low panel: it comes into
   * view, unless the student scrolled since the decision (`since`).
   */
  async function showAnswer(since: number) {
    await tick();
    const el = scroller?.querySelector<HTMLElement>('[data-answer]');
    if (el && !gate.down && lastOwnScroll <= since) reveal(el);
  }

  /**
   * The check list goes on: closes the open entry and opens `b` in view, or nothing when nothing is
   * left; then the line that says so is in view. A focus inside the panel goes with it. The pen is
   * up here.
   */
  async function moveTo(b: Block | undefined) {
    const focused = root?.contains(document.activeElement) === true;
    const from = shown.find((x) => idOf(x) === openId);
    if (openId !== undefined) drafts.leave(openId);
    movedAt = performance.now();
    openId = b && idOf(b);
    notice = order = decided = undefined;
    onselect(b, b !== undefined);
    await tick();
    const at = b ?? from;
    const face = at && faceOf(at);
    if (focused) face?.focus({ preventScroll: true });
    if (!b) scroller?.scrollTo({ top: 0 });
    else if (face?.parentElement) reveal(face.parentElement);
  }

  /** After a decision in the check list: on to the next entry that is still open. */
  function goOn() {
    const from = entries.findIndex((e) => e.lines.some((b) => idOf(b) === openId));
    const next = [...entries.slice(from + 1), ...entries.slice(0, from)].find((e) =>
      e.lines.some((b) => toCheck(b) && !done.has(idOf(b))),
    );
    return moveTo(next?.lines[0]);
  }

  /** Whether the student scrolled the panel lately or works on a block: then it stays. */
  const holding = () => openId !== undefined || performance.now() - lastOwnScroll < OWN_SCROLL_MS;

  // The panel follows the page when it opens and after the pen lifted (the editor sends it 2 s
  // later), once each: a reload of the document does not scroll it again. The place it opens at
  // waits for the first blocks.
  let followed = 0;
  $effect(() => {
    const at = follow;
    if (!at || at.at === followed || blocks.length === 0) return;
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

  /** Whether the block is being decided, or was a moment ago. */
  const deciding = (id: string) =>
    busy.has(id) || (decided?.id === id && performance.now() - decided.at < DECIDED_MS);
  /** Whether a tap or a key may not decide anything about the block yet. */
  const settling = (id: string) => deciding(id) || justMoved();

  /** What the last tap on a block was on, as it was drawn: "LaTeX bearbeiten" opens there. */
  let pointed: { block: Block; point: Point } | undefined;

  function toggle(b: Block, point?: Point) {
    const id = idOf(b);
    pointed = point && { block: b, point };
    if (tap) tap.block = b;
    if (deciding(id)) return;
    notice = undefined;
    order = undefined;
    decided = undefined;
    // A field that was only opened closes; one with typed text waits in its block.
    if (openId !== undefined) drafts.leave(openId);
    if (openId === id) {
      openId = undefined;
      onselect(undefined, false);
      return;
    }
    openId = id;
    if (offer?.id !== id) offer = undefined;
    onselect(b, true);
  }

  /** Opens the field of a block, with the place that was tapped selected. */
  function edit(b: Block) {
    let spot: SourceSpan | undefined;
    if (pointed && idOf(pointed.block) === idOf(b)) {
      const { block: drawn, point } = pointed;
      // A reading that arrived since the tap has other glyphs.
      if (sourceOf(drawn.content) === sourceOf(b.content)) {
        const unsure = drawn.status === 'uncertain' ? drawn.uncertain : [];
        spot = spotIn(drawn.content, point, unsure, {
          code: isCode(drawn.block_type),
          lead: drawn.lead,
        });
      }
    }
    drafts.open(b, spot);
  }

  function faces(): HTMLElement[] {
    return [...(scroller?.querySelectorAll<HTMLElement>('button[data-block]') ?? [])];
  }

  /** J and K: the next or previous block, expanded and marked on the page. */
  function step(by: 1 | -1) {
    const focused = (document.activeElement as HTMLElement | null)?.dataset['block'];
    const lines = entries.find((e) => e.lines[0]?.key === focused)?.lines;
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
    edit(b);
  }

  /** Opens the check list on its first entry, or goes back to the whole document. */
  async function toggleCheck() {
    const focused = root?.contains(document.activeElement) === true;
    checking = !checking;
    if (openId !== undefined) drafts.leave(openId);
    openId = undefined;
    offer = undefined;
    notice = undefined;
    onselect(undefined, false);
    if (scroller) scroller.scrollTop = 0;
    if (!focused) return;
    // The control that was pressed is gone: the focus goes on to what it led to.
    await tick();
    const next = checking
      ? faces()[0]
      : root?.querySelector<HTMLElement>('[data-action="typeset.check"]');
    (next ?? root)?.focus({ preventScroll: true });
  }

  /** A command of the journal, in its turn behind the strokes written so far. */
  function command<T>(call: () => Promise<T>): Promise<T> {
    return app.inTurn(call);
  }

  /** Why a correction failed, in words of its own where there are any, else that it did. */
  function correctionError(error: unknown): string {
    const text = errorText(error);
    return text === m.error_generic() ? m.error_correction_save() : text;
  }

  /**
   * The block was decided, and with it the `same` readings its entry stands for: said to a screen
   * reader, and in the block's place where a question stood. The check list goes on to the next
   * one, unless the student has opened another entry meanwhile.
   */
  function settle(b: Block, same: readonly Block[], how: Decision, count: number) {
    const id = idOf(b);
    const text = saidOf(how, count);
    decisions += 1;
    if (notice?.id === id) notice = undefined;
    if (checking) {
      done = new Map([...done, ...[b, ...same].map((x) => [idOf(x), how] as const)]);
      if (openId === id) void goOn();
    } else if (openId === id) {
      const asked = confirmable(b) || (decided?.id === id && decided.said !== undefined);
      decided = { id, at: performance.now(), said: asked ? text : undefined };
      // "Stimmt so" goes with its question: the focus goes on to the block it was about.
      const pressed = document.activeElement;
      if (pressed && root?.contains(pressed)) {
        void tick().then(() => {
          if (!pressed.isConnected) faceOf(b)?.focus({ preventScroll: true });
        });
      }
    }
    announce(text);
  }

  /** The blocks an entry stands for besides `b`, as a command names them. */
  function othersOf(b: Block, same: readonly Block[]): BlockAt[] {
    return same.flatMap((x) => {
      const anchor = anchorOf(x);
      return x === b || !anchor ? [] : [{ page: x.page, anchor }];
    });
  }

  /**
   * Saves `text` as the reading of `b`, and of the identical readings its entry stands for: all
   * of them in one undo step, or none. Answers what to say when it failed, with the pen up.
   */
  async function correct(
    b: Block,
    same: readonly Block[],
    text: string,
  ): Promise<string | undefined> {
    const anchor = anchorOf(b);
    const id = idOf(b);
    if (!anchor || busy.has(id)) return undefined;
    busy.add(id);
    const others = othersOf(b, same);
    const since = performance.now();
    try {
      const done = await command(() =>
        app.core.call('reading.correct', {
          session: app.session,
          page: b.page,
          anchor,
          text,
          others,
        }),
      );
      await gate.up();
      app.noteUndo(done.undo);
      drafts.drop(id);
      // Another block may be open by now: the offer belongs to this one.
      if (openId === id) {
        offer =
          done.same_count > 0 ? { id, count: done.same_count, page: b.page, anchor } : undefined;
      }
      settle(b, same, 'corrected', 1 + others.length);
      await reload();
      await showAnswer(since);
      return undefined;
    } catch (error) {
      await gate.up();
      return correctionError(error);
    } finally {
      busy.delete(id);
    }
  }

  /**
   * Another reading, from its row or keys 1 to 3: a correction whose failure is said under the
   * block (review of #63: it went unsaid).
   */
  async function pick(b: Block, same: readonly Block[], text: string) {
    const id = idOf(b);
    const now = choicesFor(b);
    if (settling(id)) return;
    const since = performance.now();
    const before = order;
    order = { id, texts: now };
    const error = await correct(b, same, text);
    if (!error) return;
    order = before;
    notice = { id, text: error };
    await showAnswer(since);
  }

  /** The field: what went wrong stands under it, and the text stays. */
  async function saveField(b: Block, same: readonly Block[], text: string) {
    const error = await correct(b, same, text);
    const draft = drafts.of(idOf(b));
    if (error && draft) draft.error = error;
  }

  /**
   * "Stimmt so": the shown reading is right, for every handwriting the entry stands for, in one
   * undo step.
   */
  async function accept(b: Block, same: readonly Block[]) {
    const anchor = anchorOf(b);
    const id = idOf(b);
    if (!anchor || settling(id)) return;
    busy.add(id);
    const others = othersOf(b, same);
    const since = performance.now();
    let failure: string | undefined;
    try {
      const done = await command(() =>
        app.core.call('reading.accept', {
          session: app.session,
          page: b.page,
          anchor,
          text: sourceOf(b.content),
          others,
        }),
      );
      await gate.up();
      app.noteUndo(done.undo);
      settle(b, same, 'accepted', 1 + others.length);
    } catch (error) {
      // A reading that arrived since is never confirmed unseen: show it, say so.
      failure = correctionError(error);
    } finally {
      busy.delete(id);
    }
    await reload();
    if (!failure) return;
    await gate.up();
    notice = { id, text: failure };
    await showAnswer(since);
  }

  async function sameFix() {
    const o = offer;
    if (!o || settling(o.id)) return;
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
      if (done.count > 0) announce(m.typeset_fixed_same({ count: done.count }));
    } catch (error) {
      await gate.up();
      notice = { id: o.id, text: correctionError(error) };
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
      await gate.up();
      notice = { id: idOf(b), text: correctionError(error) };
    }
    await reload();
  }

  async function retry(b: Block) {
    const anchor = anchorOf(b);
    notice = undefined;
    try {
      await gate.up();
      await app.core.call('reading.retry', { page: b.page, anchor: anchor ?? null });
    } catch {
      await gate.up();
      notice = { id: idOf(b), text: m.error_read_again() };
      return;
    }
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
        chosen: target.block_type === t,
        run: () => void setType(target, t),
      })),
    ];
  });

  /**
   * Listens on a node for events its role does not announce: the panel's keys for its blocks,
   * the student's own scrolling of the document (passive), and the taps on it before they arrive.
   */
  function listen(node: HTMLElement, events: Record<string, (event: Event) => void>) {
    const options = (name: string) => ({
      passive: name !== 'keydown' && name !== 'click',
      capture: name === 'click',
    });
    for (const [name, handler] of Object.entries(events)) {
      node.addEventListener(name, handler, options(name));
    }
    return {
      destroy() {
        for (const [name, handler] of Object.entries(events))
          node.removeEventListener(name, handler, options(name));
      },
    };
  }

  /** Two taps on one place within this time are a double tap. */
  const DOUBLE_MS = 500;
  const DOUBLE_PX = 24;
  /** The last tap in the document, and the block it opened or closed. */
  let tap: { time: number; x: number; y: number; block?: Block } | undefined;

  /**
   * Every tap in the document, before it arrives. The second tap of a double tap on a block edits
   * that block at the tapped place. It never reaches what lies under the finger by then: the
   * first tap has opened or closed a block and moved the others, and the check list moves on.
   */
  function tapped(event: Event) {
    const stop = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    // A key that presses a button has no place.
    if (!(event instanceof MouseEvent) || event.detail === 0) {
      tap = undefined;
      if (justMoved()) stop();
      return;
    }
    const { clientX: x, clientY: y, timeStamp: time } = event;
    const again =
      tap && time - tap.time < DOUBLE_MS && Math.hypot(x - tap.x, y - tap.y) < DOUBLE_PX;
    const twice = again ? tap?.block : undefined;
    tap = twice || justMoved() ? undefined : { time, x, y };
    if (twice || justMoved()) stop();
    if (twice) write(idOf(twice));
  }

  /** Straight into the field of a block, whether the first tap opened the block or closed it. */
  function write(id: string) {
    const b = shown.find((x) => idOf(x) === id);
    if (!b || !canWrite || !correctable(b) || deciding(id)) return;
    const here = pointed;
    if (openId !== id) toggle(b);
    pointed = here;
    edit(b);
  }

  function keydown(event: Event) {
    if (!(event instanceof KeyboardEvent)) return;
    if (event.defaultPrevented || typingIn(event.target)) return;
    // Held down on a button, Enter would press what the focus goes on to as well.
    if (event.key === 'Enter' && event.repeat) {
      event.preventDefault();
      return;
    }
    const entry = entries.find((e) => e.lines.some((b) => idOf(b) === openId));
    const open = entry?.lines.find((b) => idOf(b) === openId);
    // 1 to 3 pick another reading of the open block, only here (never the Stift). A key held
    // down is one press.
    if (/^[1-3]$/.test(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      const choice = open && choicesFor(open)[Number(event.key) - 1];
      if (entry && choice && canWrite && !event.repeat) void pick(open, entry.same, choice);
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

  /** The model cannot be loaded from here: the command that does it (`instead` of the core). */
  let manual: string | undefined = $state();
  let copied = $state(false);
  let modelFailed = $state(false);

  /** One way out of a state of the reader, with the size of what it loads. */
  interface ReaderRow {
    text: string;
    action?: string;
    label?: string;
    /** Something is broken or missing, and the person can mend it: a warning, not a note. */
    problem?: boolean;
  }

  const readerRow = $derived.by((): ReaderRow | undefined => {
    if (cannotReadHere(reader)) return { text: m.reader_not_here() };
    switch (reader?.state) {
      case 'off':
        return {
          text: app.prefs?.reader === 'off' ? m.typeset_reader_off() : m.typeset_no_reader(),
          action: 'typeset.settings',
        };
      case 'no_model':
        if (manual) return { text: m.typeset_model_manual(), action: 'reader.copyCommand' };
        // The last download ended early: why, and the same button goes on where it stopped.
        if (reader.error) {
          return {
            text: modelErrorText(reader.error, locale),
            action: 'reader.download',
            label: m.action_retry(),
          };
        }
        return {
          text: m.typeset_model_needed(),
          action: 'reader.download',
          label: m.action_model_download({ size: formatBytes(reader.size, locale) }),
        };
      case 'downloading':
        return {
          text: m.typeset_model_loading({
            done: formatBytes(reader.done, locale),
            size: formatBytes(reader.size, locale),
          }),
        };
      // What to install, and how the program failed, stand in Einstellungen. The panel looks for
      // the program again when it opens and when the person comes back to the window.
      case 'no_runtime':
        return { text: m.typeset_program_missing(), problem: true, action: 'typeset.settings' };
      case 'failing':
        return { text: m.typeset_program_failing(), problem: true, action: 'reader.retry' };
      case 'offline':
        return { text: m.typeset_server_offline() };
      default:
        return undefined;
    }
  });

  /**
   * Loads the model, or what is missing of it. A core that cannot do it here names the command
   * that does; only then the row shows it, and the focus goes to the button that copies it.
   */
  async function downloadModel() {
    modelFailed = false;
    try {
      await app.core.call('reader.download', {});
    } catch (error) {
      await gate.up();
      if (!alive) return;
      const instead = error instanceof BackendError ? error.params['instead'] : undefined;
      if (typeof instead !== 'string') {
        modelFailed = true;
        return;
      }
      manual = instead;
      await tick();
      root?.querySelector<HTMLElement>('[data-action="reader.copyCommand"]')?.focus();
    }
  }

  /** Starts over with the program that kept failing; `reader_changed` says what came of it. */
  async function tryReader() {
    try {
      await app.core.call('reader.retry', {});
    } catch {
      // The row stays as it is, with its button.
    }
  }

  async function copyCommand() {
    if (manual && (await copyText(manual))) copied = true;
  }

  /** Einstellungen, at the row that says who reads. */
  async function openReaderSettings() {
    router.go({ name: 'settings' });
    await tick();
    document.getElementById('reading')?.focus();
  }

  // ----- the sheet and Vollbild -----

  // Over the whole window the panel is where the person is: the focus goes in, and the editor
  // keeps it out of the page behind and gives it back at the end.
  $effect(() => {
    if (mode === 'open' || !root) return;
    const box = root;
    untrack(() => {
      if (!box.contains(document.activeElement)) box.focus({ preventScroll: true });
    });
  });
</script>

<svelte:window onfocus={windowFocused} />

<section
  bind:this={root}
  class={['panel', mode]}
  aria-label={m.typeset_title()}
  tabindex="-1"
  data-key-scope="panel"
  use:listen={{ keydown }}
>
  <header class="head">
    {#if checking}
      <IconButton
        label={m.typeset_all_blocks()}
        icon="chevron-left"
        action="typeset.check"
        place="header"
        tooltip="below"
        onclick={() => void toggleCheck()}
      />
      <h2>{m.action_typeset_check()}</h2>
      {#if remaining.length > 0}
        <span class="left">{m.typeset_left({ count: remaining.length })}</span>
      {/if}
    {:else}
      <h2>{m.typeset_title()}</h2>
    {/if}
    <span class="tools">
      {#if !checking && remaining.length > 0}
        <button
          type="button"
          class="check"
          data-action="typeset.check"
          data-place="header"
          onclick={() => void toggleCheck()}
        >
          {m.typeset_to_check({ count: remaining.length })}
        </button>
      {/if}
      {#if fullscreenShown}
        {@const full = mode === 'full'}
        <IconButton
          label={full ? m.action_typeset_fullscreen_exit() : m.action_typeset_fullscreen()}
          icon={full ? 'minimize-2' : 'maximize-2'}
          shortcut="F"
          action="typeset.fullscreen"
          place="header"
          pressed={full}
          tooltip="below-end"
          onclick={onfullscreen}
        />
      {/if}
      {#if closeShown}
        <IconButton
          label={labelOf(actionById('typeset.close'), locale)}
          icon="x"
          action="typeset.close"
          place="header"
          tooltip="below-end"
          onclick={onclose}
        />
      {/if}
    </span>
  </header>

  {#if readerRow}
    <div
      bind:this={row}
      class={['status', { problem: readerRow.problem }]}
      role="status"
      aria-live={reader?.state === 'downloading' ? 'off' : undefined}
    >
      <p>
        {#if readerRow.problem}<Icon name="triangle-alert" size="menu" />{/if}
        <span>{readerRow.text}</span>
      </p>
      {#if manual && readerRow.action === 'reader.copyCommand'}<code>{manual}</code>{/if}
      {#if readerRow.action}
        {@const action = actionById(readerRow.action)}
        <Button
          variant="secondary"
          data-action={action.id}
          data-place="context"
          onclick={() => void action.run(ctx)}
        >
          {copied && action.id === 'reader.copyCommand'
            ? m.command_copied()
            : (readerRow.label ?? labelOf(action, locale))}
        </Button>
      {/if}
      {#if modelFailed && reader?.state === 'no_model'}
        <p class="error">{m.typeset_model_failed()}</p>
      {/if}
    </div>
  {/if}

  <div
    class="scroll"
    bind:this={scroller}
    use:listen={{
      wheel: ownScroll,
      touchmove: ownScroll,
      pointerdown: ownScroll,
      click: tapped,
    }}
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
          {#each entries as { id: entry, lines, same } (entry)}
            {@const open = lines.find((b) => idOf(b) === openId)}
            {@const block = open ?? (lines[0] as Block)}
            {@const id = idOf(block)}
            <TypesetBlock
              {lines}
              {open}
              {same}
              {locale}
              {gate}
              {crop}
              watch={nearby}
              ink={slideOf(block) ? inkOf(block) : ''}
              selected={highlighted}
              alone={mode !== 'open'}
              {canWrite}
              choices={open ? choicesFor(open) : []}
              settled={decided?.id === id ? decided.said : doneText(same)}
              done={doneText(same)}
              offer={offer?.id === id ? offer.count : 0}
              notice={notice?.id === id ? notice.text : undefined}
              ontoggle={toggle}
              onalt={(text) => void pick(block, same, text)}
              onaccept={() => void accept(block, same)}
              onedit={() => edit(block)}
              oncancel={() => drafts.drop(id)}
              onsave={(text) => saveField(block, same, text)}
              onreadas={(anchor) => (readAsFor = { block, anchor })}
              onsamefix={() => void sameFix()}
              onretry={() => void retry(block)}
            />
          {/each}
        </ul>
      </article>
    {/if}
  </div>
  <p class="visually-hidden" aria-live="polite">
    {#key said.n}<span>{said.text}</span>{/key}
  </p>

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
    /* The document's column: 70 characters of its type, whose digits are half as wide as high. */
    --measure: calc(var(--type-document-size) * 35);

    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-inline-start: 1px solid var(--border);
    background: var(--pv-paper);
    color: var(--pv-text);
  }

  .panel:focus {
    outline: none;
  }

  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-8);
    min-height: var(--bar-top);
    padding-inline: var(--space-24) var(--space-8);
    border-bottom: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
  }

  /* The back arrow stands where the text starts without it. */
  .head > :global(.wrap:first-child) {
    margin-inline-start: calc(var(--space-16) * -1);
  }

  h2 {
    font: var(--type-h3);
  }

  .left {
    color: var(--text-muted);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  .tools {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    margin-inline-start: auto;
  }

  .check {
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: 0 var(--space-12);
    background: none;
    color: var(--link);
    font: var(--type-label);
    white-space: nowrap;
    cursor: pointer;
  }

  @media (hover: hover) and (pointer: fine) {
    .check:hover {
      background: var(--hover-overlay);
    }
  }

  .check:active {
    background: var(--pressed-overlay);
  }

  .status {
    display: grid;
    flex: none;
    gap: var(--space-8);
    justify-items: start;
    padding: var(--space-12) var(--space-24);
    border-bottom: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font: var(--type-secondary);
  }

  /* Something the person can mend: the warning fill and sign, the text in the text colour. The
     button stands under the text, or beside it where there is room for both. */
  .status.problem {
    --sign: calc(var(--size-icon-menu) + var(--space-12));

    display: flex;
    flex-wrap: wrap;
    gap: var(--space-12) 0;
    align-items: center;
    background: var(--warning-soft);
  }

  .problem p {
    display: flex;
    flex: 1 1 calc(var(--space-64) * 5);
    gap: var(--space-12);
    align-items: flex-start;
    max-width: calc(65ch + var(--sign));
    text-wrap: pretty;
  }

  .problem p > :global(svg) {
    color: var(--warning);
  }

  /* The strong border has less than 3:1 on this fill; the warning colour is held to it there in
     every theme (`cargo xtask themes`). */
  .problem > :global(.button) {
    margin-inline-start: var(--sign);
    border-color: var(--warning);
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

  .status .error {
    color: var(--danger);
  }

  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  /* The column stands in the middle of the panel, and the header's text over its edge. An open
     block grows into the room beside it, on both sides alike. */
  .doc {
    max-width: calc(var(--measure) + 2 * var(--space-24));
    margin-inline: auto;
    padding: var(--space-16) var(--space-12) var(--space-48);
    font-family: var(--font-document);
    font-size: var(--type-document-size);
    line-height: 1.5;
  }

  .head,
  .status {
    padding-inline-start: max(var(--space-24), calc((100% - var(--measure)) / 2));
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
    /* Never wider than the column: a strip of ink is scaled down to it. */
    grid-template-columns: minmax(0, 1fr);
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
    padding-inline: var(--space-12);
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
    background: var(--skeleton);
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

  /* A formula on its own line, uncertain as a whole: the line runs under the formula alone. */
  .panel :global(.pg-unsure:has(.katex-display)) {
    display: block;
    width: fit-content;
    margin-inline: auto;
  }

  .panel :global(.katex-display) {
    margin: var(--space-4) 0;
  }
</style>
