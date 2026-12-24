<!--
  Vorlesung, the editor (docs/screens/editor.md). The canvas exception E2 of .ux-profile.md: one
  bar from the action registry (top on medium and expanded, bottom on phones) and the page stack
  of the ink engine (@paigares/ink, README is its API). Transient: the page indicator while
  scrolling, the selection toolbar next to a lasso selection (at most 6 controls, on the side of
  the free hand), popovers for the active pen and the eraser, ⋮, the page overview, the export
  slide-over and the toast. The Reinschrift button left of ⋮ (in ⋮ on phones) slides in the
  Reinschrift panel (docs/screens/latex-panel.md): beside the page on expanded widths, below it
  on medium, a full-screen sheet on phones. Panel closed is Handschrift, open is Beides, its
  Vollbild is Reinschrift, without the tools that write on the page. Zoom and the page overview
  are the first groups of ⋮ at every width.

  Pen down means no DOM write and no core call: the engine holds its events until the pen is up,
  and this screen passes the pen gate (lib/ink-saver.ts) before every call to the core and before
  whatever follows an answer or an event of the core. In the `pen` listener it only sets plain
  flags. At rest it runs no timer and no animation frame; the page indicator's hide timer and
  the reading position's debounce end within 800 ms of the last scroll.

  Ink goes to the core through the save queue of lib/ink-saver.ts: each stroke at its pen-up, in
  order, one call at a time. The person's own strokes never make the editor read the page list
  again; only a stroke that made a page does (docs/api/test1.md §7). Rückgängig and Wiederholen,
  from the bar, the keyboard or a finger tap, pass the same queue (lib/app.svelte.ts): they act
  on the stroke the person sees as last, also while it is still on its way to the core. So do
  the commands that put a page or the lecture into the trash or take a page out of it.
-->
<script module lang="ts">
  import type { DocId as Id } from '@paigares/api';

  /**
   * The editor that is open hears what became of an operation in the save queue of an editor
   * that has closed: the core saved it, or refused it for good. A stroke that waited for
   * another try when the person left reaches the core after the lecture was read again (review
   * finding ui-save-4 of 14 December 2026).
   */
  let answeredLate: ((section: Id, pages: readonly Id[]) => void) | undefined;
</script>

<script lang="ts">
  import {
    BackendError,
    decodeInkBatch,
    encodeInkBatch,
    type Block,
    type Course,
    type DocId,
    type InkDelta,
    type InkRecord,
    type Highlighter,
    type PageSummary,
    type Pages,
    type Pen,
    type PenColour,
    type TypesetView,
    type UndoResult,
  } from '@paigares/api';
  import {
    A4_HEIGHT,
    InkEngine,
    opPages,
    scaleOf,
    themeFromCss,
    type InkOp,
    type LinuxHelperSource,
    type PageLayout,
    type Selection,
    type Viewport,
  } from '@paigares/ink';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick, untrack } from 'svelte';
  import themeIndex from 'virtual:paigares/themes';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf, menuItem, placed } from '../actions/run';
  import { placeOf, type Action, type ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import EraserEditor from '../components/EraserEditor.svelte';
  import ExportSheet from '../components/ExportSheet.svelte';
  // The panel and KaTeX load only when the panel opens; this is the type alone.
  import type TypesetPanel from '../components/TypesetPanel.svelte';
  import Icon from '../components/Icon.svelte';
  import IconButton from '../components/IconButton.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import PageOverview from '../components/PageOverview.svelte';
  import PenEditor from '../components/PenEditor.svelte';
  import Popover from '../components/Popover.svelte';
  import { app } from '../lib/app.svelte';
  import { onAndroid } from '../lib/connect';
  import { errorText } from '../lib/errors';
  import { InkSaver } from '../lib/ink-saver';
  import { leaveInk, leftInk } from '../lib/left-ink';
  import type { ThemeIndex } from '../lib/theme';
  import type { Locale } from '../lib/locale';
  import { penHelper } from '../lib/pen-source';
  import { pdfImports, type PdfTarget } from '../lib/pdf-import.svelte';
  import { backdropKey, slidePictures, type SlideWait } from '../lib/slides';
  import {
    colourName,
    dotColour,
    HIGHLIGHTERS,
    highlighterStyle,
    highlighterSummary,
    INKS,
    penStyle,
    penSummary,
    toolIcon,
  } from '../lib/pens';
  import { dockAboveBar, placeNear, selectionSide, type Edges } from '../lib/position';
  import { router } from '../lib/router.svelte';
  import { screen } from '../lib/screen.svelte';
  import { toasts } from '../lib/toast.svelte';
  import type { Crop } from '../lib/typeset';
  import { pageTarget, type PageTarget } from '../lib/undo-target';

  interface Props {
    ctx: ActionContext;
    locale: Locale;
    course: DocId;
    section: DocId;
    page?: DocId | undefined;
  }

  let { ctx, locale, course: courseId, section, page: startPage }: Props = $props();
  /**
   * The lecture this editor shows, as it opened. An editor lives for one lecture (the key in
   * App.svelte), but its properties follow the route: once the person has left they name no
   * lecture any more, and the stroke of a contact that was still open then is sent after that.
   */
  const home = untrack(() => ({ course: courseId, section }));
  /** What an editor of this lecture that closed still has to save. */
  const left = leftInk(home.section);

  const themes: ThemeIndex = themeIndex;

  /** Desk between A4 pages, in page units. */
  const PAGE_GAP = 24;
  /** Room below the ink of an endless page, in page units. */
  const ENDLESS_ROOM = A4_HEIGHT / 2;
  /** The page indicator hides this long after the last scroll (budget row 12: < 1 s). */
  const INDICATOR_MS = 800;
  /** The reading position is sent this long after the last scroll. */
  const POSITION_MS = 500;

  /** The writing tools: the Stift and the Textmarker (owner decision of 19 December 2026). */
  type Writing = 'pen' | 'marker';
  type ToolState = { kind: Writing } | { kind: 'eraser' } | { kind: 'lasso' };

  let host: HTMLDivElement | undefined = $state();
  let engine: InkEngine | undefined = $state.raw();
  /** The Linux pen helper's source while this editor uses it (lib/pen-source.ts). */
  let helper: LinuxHelperSource | undefined;
  let course: Course | undefined = $state.raw();
  let pages: Pages | undefined = $state.raw();
  /** The pictures of this editor's slides; their PDFs close with the editor. */
  /** Why the PDF of a slide is not on this device, by blob; empty when every file is here. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping; `slideNotes` is what is rendered
  const slideWaits = new Map<string, SlideWait>();
  const slides = slidePictures(undefined, undefined, (blob, why) => {
    if (slideWaits.get(blob) === why) return;
    if (why) slideWaits.set(blob, why);
    else slideWaits.delete(blob);
    // A picture that was on its way may end under the pen: the note waits for the lift.
    void gate.up().then(() => {
      if (alive) placeSlideNote();
    });
  });
  /** The slides in view that wait for their file: the part of each on screen, why, and where the
      whole slide lies from there. */
  let slideNotes: {
    page: DocId;
    x: number;
    y: number;
    width: number;
    height: number;
    why: SlideWait;
    slide: { x: number; y: number; width: number; height: number };
  }[] = $state.raw([]);
  /** The empty page after the last one on A4 paper; it becomes real with its first stroke. */
  let extraPage: DocId = left?.extraPage ?? app.ids.next();
  let failed = $state(false);
  let ready = $state(false);
  /** Every page's ink is in the engine: the panel's ink crops paint from then on. */
  let inkLoaded = $state(false);
  /** Erneut versuchen after a failed open: runs the open again (set on mount). */
  let reload: (() => void) | undefined;
  /** The writing tool the lasso took over from; ending the lasso on a phone goes back to it. */
  let lastPen: Writing = 'pen';
  let tool: ToolState = $state({ kind: 'pen' });
  let selection: Selection | undefined = $state.raw();
  let current: DocId | undefined = $state();
  let indicator = $state(false);
  let open:
    | { kind: Writing }
    | { kind: 'eraser' }
    | { kind: 'more' }
    | { kind: 'colour' }
    | { kind: 'move' }
    | { kind: 'pages' }
    | { kind: 'insert' }
    | { kind: 'export' }
    | undefined = $state();
  /** False once the screen is gone: what an answer brings after that is dropped. */
  let alive = true;
  /**
   * Whether the pen is down: the window's one gate, which this screen feeds from the engine's
   * `pen` event. Every call to the core and every change of the screen that does not come from
   * the person's own hand waits here for the pen to lift, and so does what the window's state
   * takes from the core (lib/app.svelte.ts).
   */
  const gate = app.pen;
  /** Set while the pen is down; acted on at pen-up. */
  let closeOnPenUp = false;
  let indicatorTimer: ReturnType<typeof setTimeout> | undefined;
  let positionTimer: ReturnType<typeof setTimeout> | undefined;
  /** The view the page indicator last answered to: page, offset and zoom. */
  let lastView = '';
  /** The zoom, for the percentage in ⋮; read only while the menu is open. */
  let zoom = $state(1);
  /**
   * What a screen reader hears: the page once a scroll has come to rest, and the zoom a button or
   * a key asked for. The page indicator is for the eyes only.
   */
  let restedOn: DocId | undefined = $state();
  let zoomSaid = $state('');
  /** The pages as the engine shows them. */
  let laidOut: readonly PageLayout[] = [];
  /**
   * The page in the middle of the view has a slide: light paper in every theme (pdf-import.md).
   * The colour dots show the ink as it lands there.
   */
  let onSlide = $state(false);
  /**
   * The desk above and right of the page in CSS px. The page indicator sits inside the page's
   * corner, wherever the page is: centred with desk beside it, or filling the width.
   */
  let desk = $state.raw({ top: 0, right: 0 });
  const anchors: Record<string, HTMLButtonElement | undefined> = $state({});
  let selectionBar: HTMLDivElement | undefined = $state();
  /** The tool bar; on a phone the selection toolbar docks just above it. */
  let toolBar: HTMLDivElement | undefined = $state();
  let barPos = $state({ x: 0, y: 0 });

  const prefs = $derived(app.prefs);
  const realPages = $derived(pages?.pages ?? []);
  const endless = $derived(pages?.paper.format === 'endless');
  const lectureNumber = $derived(pages?.section.number ?? 0);
  const compact = $derived(ctx.width === 'compact');

  // The bar follows the undo state and the clipboard, but never under the pen: the core's
  // `undo_changed` for one stroke may arrive in the middle of the next.
  $effect(() => {
    const extras = {
      canRedo: app.undo.can_redo,
      hasClipboard: app.clipboard !== undefined,
      ...(panelMode ? { panel: panelMode } : {}),
    };
    void gate.up().then(() => {
      if (alive) screen.extras = extras;
    });
  });

  // ----- the bar, from the registry -----

  const BAR = [
    'nav.back',
    'pen.main',
    'pen.marker',
    'tool.eraser',
    'tool.lasso',
    'edit.undo',
    'edit.redo',
    'insert.sheet',
    'view.typeset',
    'more.open',
  ];
  /** The writing tool of a bar button. */
  const WRITING: Readonly<Record<string, Writing>> = { 'pen.main': 'pen', 'pen.marker': 'marker' };
  const bar = $derived(
    // A lecture that did not open keeps only the way back: no tool acts on a page that is not
    // there, and the back button keeps its place (and the course name on medium and expanded).
    (failed ? ['nav.back'] : BAR)
      .map((id) => actionById(id))
      .map((action) => ({ action, place: placeOf(action, ctx) }))
      // The reserved Redo slot exists wherever Rückgängig is in the bar, empty until an Undo.
      .filter(
        ({ action, place }) =>
          place === 'bar' ||
          (action.id === 'edit.redo' && placeOf(actionById('edit.undo'), ctx) === 'bar'),
      ),
  );
  const redoShown = $derived(placeOf(actionById('edit.redo'), ctx) === 'slot');
  /** The right-end group sits at the trailing edge: "+", Reinschrift and ⋮ never move. */
  const rightEnd = $derived(
    bar.find(
      ({ action }) =>
        action.id === 'insert.sheet' || action.id === 'view.typeset' || action.id === 'more.open',
    )?.action.id,
  );
  /** Phones keep the Lasso in ⋮: while it is the tool or a selection exists, ⋮ shows it. */
  const lassoInMenu = $derived.by(
    () =>
      placeOf(actionById('tool.lasso'), ctx) === 'menu' &&
      (tool.kind === 'lasso' || selection !== undefined),
  );
  /**
   * ⋮ shows the pressed look while the Lasso is the tool and nothing is selected; with a
   * selection the selection toolbar's pressed Lasso says it, and ⋮ is plain again (loop 2).
   */
  const moreShowsLasso = $derived(lassoInMenu && selection === undefined);

  function pressed(action: Action): boolean | undefined {
    const writing = WRITING[action.id];
    if (writing) return tool.kind === writing;
    if (action.id === 'tool.eraser') return tool.kind === 'eraser';
    if (action.id === 'tool.lasso') return tool.kind === 'lasso';
    if (action.id === 'view.typeset') return panelState !== 'closed';
    return undefined;
  }

  // ----- the Reinschrift panel -----

  /** The panel follows the page this long after the pen lifted. */
  const FOLLOW_MS = 2000;

  let innerWidth = $state(window.innerWidth);
  /**
   * The panel: closed (Handschrift), open (Beides) or full (its Vollbild, Reinschrift). A device
   * setting (`prefs.typeset_view`); "auto" starts closed, so the page keeps its whole width until
   * the student opens the panel (plan, "Entscheidungen beim Bau", 20.12.2026).
   */
  let panelState: 'closed' | 'open' | 'full' = $state(
    untrack(() => {
      const view = app.prefs?.typeset_view;
      return view === 'open' || view === 'full' ? view : 'closed';
    }),
  );
  /**
   * The panel is as the device keeps it, or as the student set it since. At the start of the app
   * the editor may open before the preferences are there; then they decide once they are.
   */
  let panelSet = untrack(() => app.prefs !== undefined);
  $effect(() => {
    const view = app.prefs?.typeset_view;
    if (view === undefined || panelSet) return;
    panelSet = true;
    if (view === 'open' || view === 'full') untrack(() => showPanel(view));
  });
  /** The panel as the width class shows it; undefined while it is closed. */
  const panelMode = $derived.by((): 'open' | 'full' | 'sheet' | undefined => {
    if (panelState === 'closed' || failed) return undefined;
    return compact ? 'sheet' : panelState;
  });
  /** The panel covers the page: Vollbild, and the sheet on phones, which covers the bar too. */
  const pageCovered = $derived(panelMode === 'full' || panelMode === 'sheet');
  /** Show only the readings to check: the header's entry, or "Zuerst prüfen" of the export. */
  let checking = $state(false);
  /** The block tapped in the panel: its strokes are marked on the page. */
  let marked: Block | undefined = $state.raw();
  let markRect: { x: number; y: number; width: number; height: number } | undefined = $state();
  /** The page part in view, sent to the panel 2 s after the pen lifted. */
  let follow: { page: DocId | undefined; y: number; at: number } | undefined = $state.raw();
  let followTimer: ReturnType<typeof setTimeout> | undefined;
  /** Set while the editor itself changes the view (the panel's fit): the indicator stays away. */
  let quietView = false;
  let panelModule: Promise<{ default: typeof TypesetPanel }> | undefined;
  /** The theme the engine paints in, so the crops follow a change of it. */
  let paintTheme = $state(document.documentElement.dataset['theme']);

  /** The ink crop of a block, painted by the engine; a slide's with its PDF page under it. */
  const cropOf =
    (live: InkEngine): Crop =>
    async (page, rect, width, slide) => {
      if (!slide) return live.crop(page, rect, width);
      // pdf.js draws with the pen up only (CLAUDE.md §3).
      await gate.up();
      // A page pdf.js cannot draw stays light paper, as on the page itself.
      const picture = await slides
        .source(backdropKey(slide), width, new AbortController().signal)
        .catch(() => undefined);
      return live.crop(page, rect, width, picture);
    };

  /** Another function after a change of the theme: the panel then paints its crops again. */
  const crop = $derived.by(() => {
    void paintTheme;
    return engine && inkLoaded ? cropOf(engine) : undefined;
  });

  function loadPanel() {
    panelModule ??= import('../components/TypesetPanel.svelte');
    return panelModule;
  }

  function setPanel(next: 'closed' | 'open' | 'full') {
    if (next === panelState) return;
    panelSet = true;
    showPanel(next);
    void app.setPrefs({ typeset_view: next satisfies TypesetView }).catch(() => {});
  }

  function showPanel(next: 'closed' | 'open' | 'full') {
    const wide = ctx.width === 'expanded';
    // It opens at the page part in view; on the way to Vollbild and back it stays where it is.
    if (panelState === 'closed') followNow();
    panelState = next;
    if (next === 'closed') {
      marked = undefined;
      checking = false;
      // The focus leaves with the panel: back to the control that opens it.
      if (document.activeElement?.closest('[data-key-scope="panel"]')) {
        void tick().then(() => (anchors['view.typeset'] ?? anchors['more.open'])?.focus());
      }
    }
    // Beside the page the page column changes its width: it zooms to fit it again.
    // Two frames: the engine measures its new size in the first, after the layout. The new zoom
    // is the panel's doing, not the student's: no page indicator for it.
    if (wide) {
      void tick().then(() =>
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            quietView = true;
            engine?.fitWidth();
            quietView = false;
          }),
        ),
      );
    }
  }

  /**
   * Every slide in view whose PDF is not on this device has a note that says why, in place of
   * blank paper: in the middle of its part on screen. None while every file is here.
   */
  function placeSlideNote() {
    const box = slideWaits.size > 0 ? host?.getBoundingClientRect() : undefined;
    if (!box) {
      if (slideNotes.length > 0) slideNotes = [];
      return;
    }
    const notes: typeof slideNotes = [];
    for (const { id, background } of pages?.pages ?? []) {
      const why = background ? slideWaits.get(background.blob) : undefined;
      const r = background && why ? engine?.screenRect(id, background.rect) : undefined;
      if (!r || !why) continue;
      const x = Math.max(box.left, box.x + r.x);
      const y = Math.max(box.top, box.y + r.y);
      const width = Math.min(box.right, box.x + r.x + r.width) - x;
      const height = Math.min(box.bottom, box.y + r.y + r.height) - y;
      if (width <= 0 || height <= 0) continue;
      const slide = { x: box.x + r.x - x, y: box.y + r.y - y, width: r.width, height: r.height };
      notes.push({ page: id, x, y, width, height, why, slide });
    }
    slideNotes = notes;
  }

  function slideNoteText(why: SlideWait): string {
    if (why === 'fetching') return m.slide_wait_fetching();
    if (why === 'not_on_server') return m.slide_wait_not_on_server();
    return m.slide_wait_missing();
  }

  /** Where the tapped block is on screen, for its mark; nothing while it is off the page. */
  function placeMark() {
    const b = marked;
    const box = host?.getBoundingClientRect();
    const r = b && box ? engine?.screenRect(b.page, b.bbox) : undefined;
    markRect =
      r && box ? { x: box.x + r.x, y: box.y + r.y, width: r.width, height: r.height } : undefined;
  }

  /**
   * The block open in the panel: its strokes are marked, and brought into view when it was
   * tapped (P2); a reading that only changed never moves the page.
   */
  function selectBlock(b: Block | undefined, reveal: boolean) {
    marked = b;
    if (b && reveal && engine) engine.reveal(b.page, b.bbox);
    placeMark();
  }

  /** After the pen lifted and 2 s passed, the panel scrolls to the page part in view. */
  function followLater() {
    if (panelState === 'closed') return;
    clearTimeout(followTimer);
    followTimer = setTimeout(() => {
      followTimer = undefined;
      void gate.up().then(followNow);
    }, FOLLOW_MS);
  }

  /** The panel scrolls to the page part in view. The pen is up. */
  function followNow() {
    const view = engine?.viewport();
    if (alive && view) follow = { page: view.page, y: view.y, at: performance.now() };
  }

  // ----- pages and layout -----

  /**
   * The pages the engine shows: the real ones, plus the extra one on A4 paper. A page with a
   * slide shows it under its ink (pdf-import.md), and is at least as tall as the slide.
   */
  function layoutPages(list: readonly PageSummary[]): PageLayout[] {
    const out: PageLayout[] = [];
    const backdrop = (p: PageSummary | undefined) =>
      p?.background ? { key: backdropKey(p.background), rect: p.background.rect } : undefined;
    const slideBottom = (p: PageSummary | undefined) =>
      p?.background ? p.background.rect.y + p.background.rect.h : 0;
    let top = 0;
    if (endless) {
      const ids = list.length > 0 ? list.map((p) => p.id) : [extraPage];
      ids.forEach((id, i) => {
        const bottom = engine?.inkBounds(id);
        const inkBottom = Math.max(
          list[i]?.ink_bottom ?? 0,
          bottom ? bottom.y + bottom.h : 0,
          slideBottom(list[i]),
        );
        const last = i === ids.length - 1;
        const height = Math.max(A4_HEIGHT, inkBottom + (last ? ENDLESS_ROOM : PAGE_GAP));
        const bg = backdrop(list[i]);
        out.push({ id, top, height, ...(bg ? { backdrop: bg } : {}) });
        top += height;
      });
      return out;
    }
    for (const p of [...list, undefined]) {
      const height = Math.max(A4_HEIGHT, slideBottom(p));
      const bg = backdrop(p);
      out.push({ id: p?.id ?? extraPage, top, height, ...(bg ? { backdrop: bg } : {}) });
      top += height + PAGE_GAP;
    }
    return out;
  }

  function applyLayout() {
    if (!engine || !pages) return;
    laidOut = layoutPages(pages.pages);
    engine.setLayout(laidOut);
  }

  /** Endless paper grows with its ink, from what the engine shows; A4 pages keep their size. */
  function grow() {
    if (alive && endless) applyLayout();
  }

  /** The `page.list` call that has not started yet; whoever asks meanwhile shares it. */
  let pagesWaiting: Promise<Pages> | undefined;
  let pagesChain: Promise<unknown> = Promise.resolve();

  /**
   * Reads the page list again: after a stroke made a page, after an undo or redo, after a page
   * went to the trash or came back, and when another window changed the course. Never for a
   * stroke on a page that exists (docs/api/test1.md §7). One call at a time, never under the
   * pen, and several changes that arrive during one stroke share one call.
   */
  function loadPages(): Promise<Pages> {
    if (pagesWaiting) return pagesWaiting;
    const run = pagesChain.then(async () => {
      await gate.up();
      // The answer may miss whatever changes from here on: who asks now gets a call of their own.
      pagesWaiting = undefined;
      const next = await app.core.call('page.list', { course: courseId, section });
      await gate.up();
      if (!alive) return next;
      if (
        pages &&
        (next.paper.format !== pages.paper.format || next.paper.pattern !== pages.paper.pattern)
      ) {
        engine?.setPaper(next.paper);
      }
      // Pages the list did not have before, other than the empty page a stroke of this screen
      // just made real: back from the trash (the layout dropped them with their ink when they
      // went), or made elsewhere. Nothing else reads their ink (review finding ui-save-2 of
      // 14 December 2026: a page that came back showed empty).
      const before = pages?.pages;
      const standIn = extraPage;
      const came = before
        ? next.pages.filter((p) => p.id !== standIn && !before.some((old) => old.id === p.id))
        : [];
      // The extra page became real: the next stroke below goes to a new one.
      if (next.pages.some((p) => p.id === extraPage)) extraPage = app.ids.next();
      pages = next;
      applyLayout();
      for (const p of came) await loadInk(p.id).catch(() => {});
      return next;
    });
    pagesWaiting = run;
    pagesChain = run.catch(() => undefined);
    return run;
  }

  /** The strokes the core does not have yet, for the engine that mounts next (lib/left-ink.ts). */
  let unsaved: ReadonlyMap<DocId, readonly InkRecord[]> = left?.ink ?? new Map();

  /** Before the engine goes: the strokes the open operations touched, as it shows them now. */
  function keepUnsaved() {
    const live = engine;
    if (!live) return;
    unsaved = new Map([
      ...unsaved,
      ...laidOut.map(({ id }) => [id, live.strokes(id, saver.waiting(id))] as const),
    ]);
  }

  /**
   * Puts those strokes on their pages before any ink is read. The loads leave them as they are
   * until the core has answered their operations ({@link InkSaver.watch}); what it answered
   * meanwhile, the loads read.
   */
  function showUnsaved(live: InkEngine) {
    for (const { id } of laidOut) {
      const waiting = saver.waiting(id);
      const upsert = unsaved.get(id)?.filter((stroke) => waiting.has(stroke.id)) ?? [];
      if (upsert.length > 0) live.applyInk(id, { upsert });
    }
    grow();
  }

  /**
   * Shows a page's ink as the core has it. The answer never changes a stroke whose operation
   * the core had not answered when the call started, nor one written since: such a stroke
   * stays as the person sees it (review finding 1 of 13 December 2026).
   *
   * With `unknown: 'empty'` a page the core does not know shows no ink: the stroke that was to
   * make it, on the empty page after the last one, was refused. That answer is as old as any
   * other, so it passes the same watch, which stays open until the pen is up and the page is
   * cleared: the stroke written right after the refused one makes the page and may be saved
   * before then, and it stays on the screen (the recheck of review finding ui-save-6 of
   * 14 December 2026: a second watch, opened after the answer, no longer held it).
   */
  async function loadInk(page: DocId, unknown: 'fail' | 'empty' = 'fail') {
    await gate.up();
    const watch = saver.watch(page);
    try {
      const bytes = await app.core.call('ink.page', { page }).catch((error: unknown) => {
        const noPage = error instanceof BackendError && error.msgKey === 'error.page_not_found';
        if (unknown === 'empty' && noPage) return undefined;
        throw error;
      });
      await gate.up();
      if (alive) engine?.setPageInk(page, bytes ? decodeInkBatch(bytes).records : [], watch.keep);
    } finally {
      watch.close();
    }
  }

  async function fetchStrokes(page: DocId, ids: string[]): Promise<InkRecord[]> {
    if (ids.length === 0) return [];
    const bytes = await app.core.call('ink.strokes', { page, ids });
    return decodeInkBatch(bytes).records;
  }

  // ----- operations to the core -----

  const EMPTY_BATCH = (page: DocId) => encodeInkBatch({ page, rev: 0, records: [] });

  /**
   * Sends one operation to the core. It resolves, after the core's answer, with what follows
   * from it; the save queue runs that once the pen is up.
   */
  async function send(op: InkOp): Promise<() => void | Promise<void>> {
    const backend = app.core;
    const session = app.session;
    switch (op.type) {
      case 'add': {
        const listed = () => pages?.pages.some((p) => p.id === op.page) ?? false;
        const isNew = !listed();
        // Every stroke says where its page belongs, also on a page this window has in its
        // list: the undo of a page's first stroke takes the page along, and a stroke written
        // on it meanwhile is sent before the list is read again. The core makes the page again
        // for it and ignores `new_page` for a page it has (review finding core-1 of
        // 13 December 2026: without it the stroke was refused and lost). `home`, not the
        // properties: this may run after the editor has gone.
        const applied = await backend.call('ink.add', {
          session,
          page: op.page,
          new_page: home,
          payload: encodeInkBatch({ page: op.page, rev: 0, records: op.records }),
        });
        return async () => {
          app.noteUndo(applied.undo);
          if (applied.in_trash) showInTrash(op.page);
          // Only a stroke that made a page changes the page list: one on a page the list did
          // not have when it was sent, or does not have now.
          const unlisted = !listed();
          // Neither in the list nor the empty page after the last one: the page is not on the
          // screen. The list was read while the core had no such page (behind such an undo,
          // when this stroke's save took another try), and the layout dropped the page with
          // the ink on it.
          const dropped = unlisted && op.page !== extraPage;
          if ((isNew || unlisted) && alive) await loadPages();
          else grow();
          // The page is in the list again, so its ink shows again, as the core has it.
          if (dropped && alive && listed()) await loadInk(op.page);
        };
      }
      case 'erase': {
        const applied = await backend.call('ink.erase', {
          session,
          page: op.page,
          remove: op.remove,
          parents: op.parents,
          payload:
            op.pieces.length > 0
              ? encodeInkBatch({ page: op.page, rev: 0, records: op.pieces })
              : EMPTY_BATCH(op.page),
        });
        return () => {
          app.noteUndo(applied.undo);
          if (applied.in_trash) showInTrash(op.page);
          grow();
        };
      }
      case 'transform': {
        const applied = await backend.call('ink.transform', {
          session,
          page: op.page,
          ids: op.ids,
          matrix: op.matrix,
        });
        return () => {
          app.noteUndo(applied.undo);
          grow();
        };
      }
      case 'restyle': {
        const applied = await backend.call('ink.restyle', {
          session,
          page: op.page,
          ids: op.ids,
          colour: op.colour,
        });
        return () => app.noteUndo(applied.undo);
      }
      case 'move': {
        const applied = await backend.call('ink.move_to_page', {
          session,
          from: op.from,
          to: op.to,
          ids: op.ids,
          matrix: op.matrix,
        });
        return () => {
          app.noteUndo(applied.undo);
          grow();
        };
      }
    }
  }

  /** The toast that says saving fails and is tried again, while this editor showed one. */
  let saveToast: number | undefined;

  /**
   * The save queue: every operation of the engine goes to the core at its pen-up, in order. A
   * failure that may pass is tried again with the same ids, never under the pen.
   */
  const saver = new InkSaver(gate, {
    behind: left?.saver,
    send: async (op) => {
      const follow = await send(op);
      return async () => {
        await follow();
        // Saved after this editor closed: the editor that is open now shows it.
        if (!alive) answeredLate?.(home.section, opPages(op));
      };
    },
    retryable: (error) => error instanceof BackendError && error.retryable,
    failing: (failing) => {
      if (failing) {
        // Said again with every change made while saving still fails, so the notice is back
        // once the person closed it or another toast took its place (review finding ui-save-5
        // of 14 December 2026). While it shows or waits to show, it stays as it is.
        if (saveToast === undefined || !toasts.has(saveToast)) {
          saveToast = toasts.show({ message: m.error_save_retry(), error: true });
        }
        return;
      }
      // Saving works again: only this notice goes. A toast that took its place meanwhile (an
      // undo chip, the pen helper's hint) is someone else's and stays.
      if (saveToast !== undefined) toasts.dismiss(saveToast);
      saveToast = undefined;
    },
    refused: (op) => {
      // Not the general message: it calls the notes safe, and this change is not saved
      // (review finding ui-save-6 of 14 December 2026).
      toasts.show({ message: m.error_change_refused(), error: true });
      // The engine shows a change the core refused: show the core's ink again, and none on a
      // page the core does not have. Once this editor closed, the one that is open shows it.
      if (!alive) answeredLate?.(home.section, opPages(op));
      else for (const page of opPages(op)) void loadInk(page, 'empty').catch(() => {});
    },
    finish: () => engine?.finishStroke(),
  });

  /**
   * Shows these pages of this lecture as the core has them, since it answered an operation of
   * an editor that closed. A page that is new in the list is read with the list, all but the
   * empty page after the last one, which a stroke that waited has made. When the core refused
   * that stroke, it still has no such page.
   */
  async function showAnsweredLate(changed: readonly DocId[]) {
    if (!alive || !pages) return;
    const had = new Set([...pages.pages.map((p) => p.id), extraPage]);
    const next = await loadPages();
    for (const page of changed) {
      if (!had.has(page)) continue;
      if (next.pages.some((p) => p.id === page)) await loadInk(page);
      else if (page === extraPage) await loadInk(page, 'empty');
    }
    await gate.up();
    grow();
  }

  /** The journal commands of this editor that wait for their turn or for the core's answer. */
  let asked: string[] = [];

  /**
   * Runs a command the person chose, unless the same one is still under way. Behind a stroke
   * that waits for its save a command can wait long and nothing shows, so people choose it
   * again; that is the same wish, not a second command (the core would refuse the second one,
   * and its error would cover the first one's toast).
   */
  async function once(key: string, run: () => Promise<void>): Promise<void> {
    if (asked.includes(key)) return;
    asked.push(key);
    try {
      await run();
    } finally {
      asked = asked.filter((other) => other !== key);
    }
  }

  function showInTrash(page: DocId) {
    toasts.show({
      message: m.trash_page_notice(),
      action: {
        label: m.action_trash_restore_page(),
        run: async () => {
          const restored = await app.inTurn(() =>
            app.core.call('trash.restore', {
              session: app.session,
              target: { kind: 'page', page },
            }),
          );
          await gate.up();
          app.noteUndo(restored.undo);
          // This window's own change: its event is skipped, so read the page list here.
          if (alive) await loadPages();
        },
      },
    });
  }

  // ----- tools -----

  function choose(next: ToolState) {
    // Tapping the active tool opens its popover (the Stift, the Textmarker, the eraser).
    if (next.kind === tool.kind && next.kind !== 'lasso') {
      open = open?.kind === next.kind ? undefined : { kind: next.kind };
      return;
    }
    if (next.kind === 'pen' || next.kind === 'marker') lastPen = next.kind;
    tool = next;
    open = undefined;
    applyTool();
  }

  /** Phones: the selection bar's Lasso ends the selection and goes back to the pen before it. */
  function endLasso() {
    engine?.clearSelection();
    choose({ kind: lastPen });
  }

  function applyTool() {
    if (!engine) return;
    if (tool.kind === 'pen' || tool.kind === 'marker') {
      if (!prefs) return;
      engine.setTool({
        kind: 'pen',
        pen: tool.kind === 'pen' ? penStyle(prefs.pen) : highlighterStyle(prefs.highlighter),
      });
    } else engine.setTool({ kind: tool.kind });
  }

  /**
   * Stores a changed Stift or Textmarker. Plain data for the core: the preferences are Svelte
   * state, and a state proxy inside the request cannot be cloned on its way there (the pen pick
   * failed with a DataCloneError).
   */
  async function setWriting(patch: { pen: Pen } | { highlighter: Highlighter }) {
    try {
      await app.setPrefs($state.snapshot(patch));
      applyTool();
    } catch (error) {
      toasts.show({ message: errorText(error), error: true });
    }
  }

  // ----- "+" and the PDF import -----

  /** The lecture as the PDF import's target (pdf-import.md): slides go after its last page. */
  const importTarget = $derived.by((): PdfTarget | undefined =>
    failed || !pages || ctx.readOnly
      ? undefined
      : {
          kind: 'lecture',
          course: courseId,
          section,
          number: lectureNumber,
          // This window's own import: its event is skipped, so the page list is read here.
          imported: () => {
            if (alive) void loadPages().catch(() => {});
          },
          // The toast outlives this editor: once it is gone, Öffnen opens the lecture there.
          open: (page) => {
            if (alive && engine) engine.scrollTo(page);
            // `home`: once the person left, the properties name no lecture any more.
            else router.go({ name: 'editor', course: home.course, section: home.section, page });
          },
        },
  );

  $effect(() => {
    const target = importTarget;
    pdfImports.target = target;
    return () => {
      if (pdfImports.target === target) pdfImports.target = undefined;
    };
  });

  // The route can name another page of the lecture this editor already shows: Öffnen of an
  // import's toast pressed after the person left and came back. The editor stays (the app
  // mounts one per lecture), so it goes to that page itself; before, Öffnen did nothing.
  let routePage = untrack(() => startPage);
  $effect(() => {
    const page = startPage;
    if (page === routePage) return;
    routePage = page;
    if (!page) return;
    void (async () => {
      await gate.up();
      if (!alive || !ready) return;
      // A page the list does not have yet: the import that made it ended a moment ago.
      if (!pages?.pages.some((p) => p.id === page)) await loadPages().catch(() => {});
      await gate.up();
      if (alive && pages?.pages.some((p) => p.id === page)) engine?.scrollTo(page);
    })();
  });

  /** "+" › PDF… and Mod+O: the file dialog, then the slides after the last page. */
  function choosePdf() {
    open = undefined;
    const target = importTarget;
    if (target) void pdfImports.choose(target, anchors['insert.sheet'] ?? anchors['more.open']);
  }

  /** What "+" adds: the PDF (and the picture once it comes). */
  const inserts = $derived(placed(['insert.pdf'], ctx, 'menu'));
  /**
   * While there is one thing to add, "+" and its row in ⋮ are that action, with its name; the
   * menu is there again as soon as there are two (round of 23 December 2026: a menu of one row
   * cost a tap for every PDF).
   */
  const onlyInsert = $derived(inserts.length === 1 ? inserts[0] : undefined);

  function insert() {
    if (onlyInsert) void onlyInsert.run(ctx);
    else open = open?.kind === 'insert' ? undefined : { kind: 'insert' };
  }

  // ----- view -----

  /** The zoom of a button or a key: a factor, or the page's width. A screen reader hears it. */
  function zoomTo(factor: number | 'fit') {
    if (!engine) return;
    const before = engine.viewport().zoom;
    if (factor === 'fit') engine.fitWidth();
    else engine.setZoom(before * factor);
    const after = engine.viewport().zoom;
    // With the pen down the zoom stays, and nothing is written.
    if (after !== before) zoomSaid = m.zoom_label({ percent: percentOf(after) });
  }

  const percentOf = (z: number) => Math.round(z * 100);

  const viewKey = (view: Viewport) => `${view.page} ${view.y} ${view.zoom}`;

  /** Room for the page indicator in CSS px. */
  const INDICATOR_PX = 260;

  /** Follows the page's corner. No DOM changes unless the indicator shows. */
  function followDesk(view: Viewport) {
    const top = Math.round(view.desk.top);
    // The page column may end before the window does: the Reinschrift panel sits beside it.
    const beside = host ? Math.max(0, innerWidth - host.getBoundingClientRect().right) : 0;
    // A page pushed far to the left takes the indicator along only as far as it can be read.
    const most = Math.max(0, (host?.clientWidth ?? 0) - INDICATOR_PX);
    const right = Math.round(Math.min(view.desk.right, most) + beside);
    if (top !== desk.top || right !== desk.right) desk = { top, right };
  }

  /** Follows the paper under the middle of the view, by the rule of the engine's live layer. */
  function followPaper(view: Viewport) {
    const middle = view.column.y + (host?.clientHeight ?? 0) / scaleOf(view.zoom) / 2;
    const page = laidOut.findLast((p) => p.top <= middle) ?? laidOut[0];
    onSlide = page?.backdrop !== undefined;
  }

  function onViewport(view: Viewport) {
    current = view.page;
    zoom = view.zoom;
    followDesk(view);
    followPaper(view);
    if (marked) placeMark();
    if (slideWaits.size > 0 || slideNotes.length > 0) placeSlideNote();
    // A new layout reports the view too. The indicator is for scrolling and zooming only.
    const key = viewKey(view);
    if (key === lastView) return;
    lastView = key;
    if (quietView) return;
    indicator = true;
    clearTimeout(indicatorTimer);
    indicatorTimer = setTimeout(() => {
      indicatorTimer = undefined;
      // Under the pen nothing changes on screen: the indicator goes at the lift.
      void gate.up().then(() => {
        if (indicatorTimer === undefined) indicator = false;
      });
    }, INDICATOR_MS);
    clearTimeout(positionTimer);
    positionTimer = setTimeout(() => void gate.up().then(sendPosition), POSITION_MS);
  }

  /**
   * Tells the core where the person reads: the page at the top of the view. Sent when a lecture
   * opens and after every scroll, so the app can reopen the page (plan, "Start").
   */
  function sendPosition() {
    const view = engine?.viewport();
    if (alive) restedOn = view?.page;
    if (!alive || !view?.page || !pages?.pages.some((p) => p.id === view.page)) return;
    void app.core
      .call('position.set', {
        session: app.session,
        course: courseId,
        page: view.page,
        y: view.y,
      })
      .catch(() => {});
  }

  /** "Vorlesung 8, Seite 3 von 12". It names the lecture too: on a phone nothing else says it. */
  function placeName(page: DocId | undefined): string {
    const number = realPages.find((p) => p.id === page)?.number;
    const total = realPages.length;
    if (lectureNumber > 0) {
      return number
        ? m.editor_lecture_page_of({ lecture: lectureNumber, number, total })
        : m.editor_lecture_blank_page({ lecture: lectureNumber });
    }
    return number ? m.editor_page_of({ number, total }) : m.editor_blank_page();
  }

  /** Whether a finger writes: always, or until this device has seen a pen (`auto`). */
  const fingerWrites = $derived(prefs ? prefs.finger_mode === 'on' || !prefs.pen_seen : false);

  // ----- selection -----

  /** The page's side margins on a phone (the ink engine's fit margin), and a panel's gap to a bar. */
  const PAGE_MARGIN = 16;
  const BAR_GAP = 8;
  /** Between the selection's frame and its toolbar: the corner handles stand on the frame, and a
      finger or a pen has to find them (round of 23 December 2026). */
  const SELECTION_GAP = 16;

  /**
   * Where a floating panel may go beside the bar. On a phone, popovers, menus and the selection
   * toolbar stay inside the page's side margins and 8 px above the bottom bar; on medium and
   * expanded the selection toolbar stays 8 px below the top bar (bar round of 20 December 2026:
   * it covered the bar's lower edge at 800x1280).
   */
  function barEdges(): Partial<Edges> {
    const bar = toolBar?.getBoundingClientRect();
    if (compact) {
      return {
        left: PAGE_MARGIN,
        right: PAGE_MARGIN,
        bottom: bar ? innerHeight - bar.top + BAR_GAP : BAR_GAP,
      };
    }
    return { top: bar ? bar.bottom + BAR_GAP : BAR_GAP };
  }

  /** The edges of a popover or a menu: only a phone's, where they open over the page. */
  const popoverEdges = () => (compact ? barEdges() : {});

  /**
   * The selection toolbar sits above the selection, on the side of the free hand, and below it
   * where the bar leaves no room above. On a phone it docks just above the bottom bar, in thumb
   * reach; where it would cover the selection there, it takes the thumb's side of the selection
   * (above one in the lower half).
   */
  $effect(() => {
    if (!selection || !selectionBar || !host) return;
    const box = host.getBoundingClientRect();
    const size = selectionBar.getBoundingClientRect();
    const anchor = {
      x: box.x + selection.rect.x,
      y: box.y + selection.rect.y,
      width: selection.rect.width,
      height: selection.rect.height,
    };
    const view = { width: innerWidth, height: innerHeight };
    const at = placeNear(
      anchor,
      { width: size.width, height: size.height },
      view,
      {
        side: selectionSide(anchor, view, compact),
        align: prefs?.handedness === 'left' ? 'end' : 'start',
      },
      SELECTION_GAP,
      barEdges(),
    );
    const docked =
      compact && toolBar
        ? dockAboveBar(anchor, size, toolBar.getBoundingClientRect().top, BAR_GAP)
        : undefined;
    barPos = { x: at.x, y: docked ?? at.y };
  });

  function recolour(colour: PenColour) {
    engine?.recolourSelection(colour);
    open = undefined;
  }

  // ----- undo and redo -----

  async function onUndo(result: UndoResult): Promise<boolean> {
    if (!engine || !pages) return false;
    const at = result.location;
    if (at && at.at !== 'page') return false;
    if (at && at.section !== section) return false;
    // Pages may have come or gone (a new page, page trash), then the ink.
    const next = await loadPages();
    for (const delta of result.ink) {
      // A page that went took its ink along: the layout forgot both.
      if (!next.pages.some((p) => p.id === delta.page)) continue;
      await gate.up();
      const upsert = await fetchStrokes(delta.page, delta.upserted).catch(() => []);
      engine?.applyInk(delta.page, { upsert, remove: delta.removed });
    }
    await gate.up();
    if (!alive) return true;
    applyLayout();
    const target = pageTarget(result);
    // The page that went with its first stroke is here again: a stroke written on it meanwhile
    // made it once more. The view stays with that stroke.
    const back =
      target?.gone === true &&
      result.ink.some((delta) => next.pages.some((p) => p.id === delta.page));
    if (target && !back) showTarget(target);
    return true;
  }

  // ----- changes from other windows -----

  let remote: Promise<void> = Promise.resolve();

  /** Ink another window changed: applied in the order it happened, never under the pen. */
  function remoteInk(delta: InkDelta) {
    remote = remote
      .then(async () => {
        await gate.up();
        if (!alive) return;
        const upsert = await fetchStrokes(delta.page, delta.upserted);
        await gate.up();
        if (!alive) return;
        engine?.applyInk(delta.page, { upsert, remove: delta.removed });
        grow();
      })
      .catch(() => {});
  }

  /**
   * Shows the page an undo or redo leads to. When the step's own page is gone again (the stroke
   * that made it was undone), the core names the last page of the lecture and the empty page
   * after it stands for the one that went: the view stays if that page is on screen and goes to
   * its top otherwise (docs/api/test1.md §6.6).
   */
  function showTarget(target: PageTarget) {
    if (!engine || !host) return;
    if (!target.gone || endless) {
      engine.reveal(target.page, target.rect ?? undefined);
      return;
    }
    const standIn = layoutPages(realPages).find((p) => p.id === extraPage);
    const view = engine.viewport();
    const bottom = view.column.y + host.clientHeight / scaleOf(view.zoom);
    if (standIn && standIn.top >= bottom) engine.reveal(extraPage);
  }

  // ----- mount -----

  onMount(() => {
    // The pen shows where it is; the mouse cursor over it is in the way (styles/base.css).
    const penCursor = (hidden: boolean) =>
      document.documentElement.toggleAttribute('data-pen-near', hidden);
    const stops: (() => void)[] = [];
    const backend = app.core;

    const start = async () => {
      try {
        // The course name shows on its own, so a lecture that fails to open keeps it in the bar.
        const courseCall = backend.call('course.get', { course: courseId });
        void courseCall.then(
          (loaded) => {
            if (alive) course = loaded;
          },
          () => {},
        );
        const [loadedCourse, loadedPages] = await Promise.all([
          courseCall,
          backend.call('page.list', { course: courseId, section }),
        ]);
        if (!alive || !host) return;
        course = loadedCourse;
        pages = loadedPages;
        // The stroke that waited on the empty page after the last one has made it meanwhile.
        if (loadedPages.pages.some((pg) => pg.id === extraPage)) extraPage = app.ids.next();
        const variant = themes.variants.find(
          (v) => v.id === document.documentElement.dataset['theme'],
        );
        const p = app.prefs;
        // Inside the Linux app the pen comes from the GTK helper; elsewhere, and when the
        // helper is off or has failed, the engine reads Pointer Events itself.
        const source = await penHelper.source(p?.pen_helper ?? 'auto');
        if (!alive || !host) return;
        helper = source;
        engine = await InkEngine.mount(host, {
          theme: themeFromCss(host, variant?.highlighterAlpha ?? {}),
          paper: loadedPages.paper,
          ids: app.ids,
          // The slides under the ink, drawn by pdf.js in the window's idle time.
          backdrops: slides.source,
          // Phones have less memory to spare for tiles (budget row 8).
          ...(onAndroid() ? { tileBudget: 48 * 1024 * 1024 } : {}),
          ...(source ? { source } : {}),
          ...(p
            ? {
                penSeen: p.pen_seen,
                fingerMode: p.finger_mode,
                handedness: p.handedness,
                gestures: p.gestures,
                eraser: p.eraser,
                tool: { kind: 'pen', pen: penStyle(p.pen) },
              }
            : {}),
        });
        if (!alive) {
          engine.destroy();
          return;
        }
        const live = engine;
        // Listen before any ink is asked for. The engine takes the pen from now on: a stroke
        // written while the pages still load goes to the core at its pen-up, and the loads
        // leave it on the screen (review finding 1 of 13 December 2026).
        stops.push(
          live.on('pen', ({ down }) => {
            gate.set(down);
            toasts.pen(down);
            if (down) {
              if (open) closeOnPenUp = true;
              clearTimeout(followTimer);
            } else {
              if (closeOnPenUp) {
                closeOnPenUp = false;
                open = undefined;
              }
              followLater();
            }
          }),
          live.on('op', (op) => saver.enqueue(op)),
          live.on('cursor', ({ hidden }) => penCursor(hidden)),
          () => penCursor(false),
          live.on('penSeen', () => void app.setPrefs({ pen_seen: true }).catch(() => {})),
          // A finger tap is the same step as the button: it takes its place behind the
          // strokes written so far now, and goes to the core with the pen up.
          live.on('gesture', ({ action }) => void app.step(action)),
          live.on('selection', (next) => {
            selection = next ?? undefined;
            if (!next && (open?.kind === 'colour' || open?.kind === 'move')) open = undefined;
          }),
        );
        // The zoom first: tiles are painted from the layout on, and a layout at the engine's
        // first zoom would paint a screen of tiles that nobody sees.
        live.fitWidth();
        applyLayout();
        showUnsaved(live);
        stops.push(live.guardTouches(document.body));

        // The page to open first: an undo target, the route's page, or the first page.
        const reveal = app.pendingReveal?.section === section ? app.pendingReveal : undefined;
        app.pendingReveal = undefined;
        const first = reveal?.page ?? startPage ?? loadedPages.pages[0]?.id;
        // Show the place first and ask for its ink then: what the person writes while the ink
        // is on its way stays where they wrote it. The page indicator stays hidden for this
        // view; it answers to the scrolls and zooms that follow.
        if (reveal) showTarget(reveal);
        else if (first) live.scrollTo(first);
        const shown = live.viewport();
        current = shown.page;
        zoom = shown.zoom;
        followDesk(shown);
        followPaper(shown);
        lastView = viewKey(shown);
        if (panelState !== 'closed') followNow();
        stops.push(live.on('viewport', onViewport));
        if (first && loadedPages.pages.some((pg) => pg.id === first)) await loadInk(first);
        await gate.up();
        if (!alive) return;
        ready = true;
        // The lecture is open: this is where the person reads, also when they never scroll, so
        // the app reopens it within 2 h (plan, "Start").
        sendPosition();

        for (const pg of loadedPages.pages) {
          if (pg.id !== first) await loadInk(pg.id).catch(() => {});
        }
        await gate.up();
        if (!alive) return;
        grow();
        inkLoaded = true;

        stops.push(
          backend.events(
            [
              { topic: 'course', course: courseId },
              ...loadedPages.pages.map((pg) => ({ topic: 'page', page: pg.id }) as const),
            ],
            (event) => {
              // This window's own commands: their answers already told it what changed, and a
              // `page.list` per stroke would lay out the page stack while the person writes.
              if (event.type === 'course_changed' && event.session !== app.session) {
                void loadPages().catch(() => {});
                // The file of a slide may have arrived: the pages that wait ask again now.
                if (slideWaits.size > 0) void gate.up().then(() => engine?.retryBackdrops());
              }
              if (event.type === 'ink_changed' && event.session !== app.session) {
                remoteInk(event.delta);
              }
            },
          ),
        );
      } catch {
        if (alive) failed = true;
      }
    };
    // Ends when the lecture is read, or failed to open.
    let opening = start();
    // What the core answers an editor that closed is shown once this one has read the lecture.
    const late = (lateSection: DocId, changed: readonly DocId[]) => {
      if (lateSection !== home.section) return;
      void opening.then(() => showAnsweredLate(changed)).catch(() => {});
    };
    answeredLate = late;
    reload = () => {
      engine?.finishStroke();
      keepUnsaved();
      stops.splice(0).forEach((stop) => stop());
      engine?.destroy();
      engine = undefined;
      // No pen lifts on an engine that is gone.
      gate.set(false);
      ready = false;
      inkLoaded = false;
      failed = false;
      opening = start();
    };

    // The theme can change while the editor is open (Einstellungen in another window, the system).
    const observer = new MutationObserver(() => {
      if (!engine || !host) return;
      const variant = themes.variants.find(
        (v) => v.id === document.documentElement.dataset['theme'],
      );
      engine.setTheme(themeFromCss(host, variant?.highlighterAlpha ?? {}));
      paintTheme = document.documentElement.dataset['theme'];
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });

    // Undo and redo of this window pass this editor's save queue from now on.
    const leaveSaves = app.behindSaves(saver);

    const handlers = [
      app.handleUndo(onUndo),
      provide('nav.back', () => router.back()),
      provide('pen.main', () => choose({ kind: 'pen' })),
      provide('pen.marker', () => choose({ kind: 'marker' })),
      provide('tool.eraser', () => choose({ kind: 'eraser' })),
      provide('tool.lasso', () => choose({ kind: 'lasso' })),
      provide('more.open', () => {
        open = open?.kind === 'more' ? undefined : { kind: 'more' };
      }),
      provide('view.pages', () => {
        open = { kind: 'pages' };
      }),
      provide('insert.sheet', insert),
      provide('insert.menu', insert),
      provide('insert.pdf', () => choosePdf()),
      provide('pdf.import', () => choosePdf()),
      provide('view.typeset', () => setPanel(panelState === 'closed' ? 'open' : 'closed')),
      provide('typeset.fullscreen', () => setPanel(panelState === 'full' ? 'open' : 'full')),
      provide('typeset.close', () => setPanel('closed')),
      provide('export.open', () => {
        if (!failed) open = { kind: 'export' };
      }),
      provide('zoom.in', () => zoomTo(1.25)),
      provide('zoom.out', () => zoomTo(0.8)),
      provide('zoom.fit', () => zoomTo('fit')),
      provide('edit.paste', () => {
        const target = current ?? realPages[0]?.id ?? extraPage;
        if (app.clipboard) engine?.paste(target, app.clipboard);
      }),
      provide('input.finger', async () => {
        // Off means "fingers only scroll", which `auto` does once a pen was seen. On a device
        // without a pen nothing else would switch it off, so taking the check away says that.
        const patch = fingerWrites
          ? ({ finger_mode: 'auto', pen_seen: true } as const)
          : ({ finger_mode: 'on' } as const);
        await app.setPrefs(patch).catch(() => {});
      }),
      provide('page.trash', async () => {
        const page = realPages.find((p) => p.id === current);
        if (!page) return;
        await once(`page.trash ${page.id}`, async () => {
          try {
            // In its turn behind the strokes written so far, like an undo: the journal keeps
            // the order the person acted in, so the toast's Rückgängig brings this page back.
            // The journal's mark is taken in the turn: a stroke written meanwhile waits for it.
            const { applied, mark } = await app.inTurn(async () => {
              const applied = await app.core.call('page.trash', {
                session: app.session,
                page: page.id,
              });
              return { applied, mark: app.journalMark };
            });
            await gate.up();
            app.noteUndo(applied.undo);
            await loadPages();
            toasts.show({
              message: m.trash_page_moved({ number: page.number }),
              action: {
                label: m.action_edit_undo(),
                run: async () => {
                  // After a newer step (a stroke) the page is restored instead, and this
                  // window's own change is not announced to it: read the page list here.
                  let restored = false;
                  try {
                    await app.undoStep(mark, async () => {
                      await app.restore({ kind: 'page', page: page.id });
                      restored = true;
                    });
                    if (restored && alive) {
                      await gate.up();
                      await loadPages();
                    }
                  } catch (error) {
                    toasts.show({ message: errorText(error), error: true });
                  }
                },
              },
            });
          } catch (error) {
            toasts.show({ message: errorText(error), error: true });
          }
        });
      }),
      provide('lecture.trash', () =>
        once('lecture.trash', async () => {
          try {
            // Taken now: the toast outlives this editor, and its properties with it.
            const course = courseId;
            const lecture = section;
            const { applied, mark } = await app.inTurn(async () => {
              const applied = await app.core.call('section.trash', {
                session: app.session,
                course,
                section: lecture,
              });
              return { applied, mark: app.journalMark };
            });
            await gate.up();
            app.noteUndo(applied.undo);
            // The command may have waited for a save: someone who went elsewhere meanwhile
            // stays.
            if (alive) router.go({ name: 'course', course });
            toasts.show({
              message: m.toast_lecture_trashed({ number: lectureNumber }),
              action: {
                label: m.action_edit_undo(),
                // After a newer step (Mitschreiben) the lecture is restored instead; the Kurs
                // screen follows the core's event.
                run: () =>
                  app
                    .undoStep(mark, () =>
                      app.restore({ kind: 'section', course, section: lecture }),
                    )
                    .catch((error: unknown) => {
                      toasts.show({ message: errorText(error), error: true });
                    }),
              },
            });
          } catch (error) {
            toasts.show({ message: errorText(error), error: true });
          }
        }),
      ),
      provide('app.settings', () => router.go({ name: 'settings' })),
      provide('sel.colour', () => {
        open = { kind: 'colour' };
      }),
      provide('sel.copy', () => {
        if (engine?.selection()) app.clipboard = engine.copySelection();
      }),
      provide('sel.move', () => {
        open = { kind: 'move' };
      }),
      provide('sel.delete', () => engine?.deleteSelection()),
    ];

    return () => {
      alive = false;
      reload = undefined;
      if (answeredLate === late) answeredLate = undefined;
      observer.disconnect();
      clearTimeout(indicatorTimer);
      clearTimeout(positionTimer);
      clearTimeout(followTimer);
      // A contact that is still open (its lift never came, or the person leaves mid-stroke)
      // ends here: its stroke goes to the save queue while the queue still listens.
      engine?.finishStroke();
      keepUnsaved();
      leaveInk(home.section, {
        saver,
        ink: unsaved,
        extraPage: saver.waiting(extraPage).size > 0 ? extraPage : undefined,
      });
      stops.forEach((stop) => stop());
      handlers.forEach((release) => release());
      engine?.destroy();
      engine = undefined;
      helper = undefined;
      slides.close();
      // No pen lifts on an engine that is gone: what waited for the lift goes on now, so a
      // stroke that is still on its way to the core is sent.
      gate.set(false);
      // An undo on the next screen still waits for the strokes that are on their way.
      void saver.settled().then(leaveSaves);
      screen.extras = {};
    };
  });

  // Preferences changed (Einstellungen in another window, a pen edited here).
  $effect(() => {
    const p = app.prefs;
    if (!engine || !p) return;
    engine.setInput({
      fingerMode: p.finger_mode,
      handedness: p.handedness,
      gestures: p.gestures,
      penSeen: p.pen_seen,
    });
    engine.setEraser(p.eraser);
    helper?.setMode(p.pen_helper);
    applyTool();
  });

  /** How far the page keys and arrows scroll, as a share of the page's area on the screen. */
  const SCROLL_KEYS: Record<string, number> = {
    PageDown: 0.9,
    PageUp: -0.9,
    ArrowDown: 0.1,
    ArrowUp: -0.1,
  };

  /**
   * The page scrolls by keyboard (audit of 23 December 2026: with the keyboard alone there was no
   * way past the first screenful). The stage draws itself, so no browser scrolls it. Focus rests
   * on the document or on a button of the bar; a dialog, a menu, a field and the panel keep their
   * keys.
   */
  function scrollKey(event: KeyboardEvent): boolean {
    const share = SCROLL_KEYS[event.key];
    if (share === undefined || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) {
      return false;
    }
    if (open || pageCovered || failed) return false;
    const at = event.target;
    if (at !== document.body && !(at instanceof Node && toolBar?.contains(at))) return false;
    engine?.scrollBy(share);
    return true;
  }

  // Esc: close what is open, else end the selection (ux-design §10: Esc never navigates).
  function keydown(event: KeyboardEvent) {
    if (event.defaultPrevented) return;
    if (scrollKey(event)) {
      event.preventDefault();
      return;
    }
    if (event.key !== 'Escape') return;
    if (selection && !pageCovered) {
      event.preventDefault();
      engine?.clearSelection();
      return;
    }
    // With the panel in Vollbild, Esc returns to Beides; it closes only the sheet on phones,
    // which covers the page like a dialog.
    if (pageCovered && !open) {
      event.preventDefault();
      setPanel(panelMode === 'sheet' ? 'closed' : 'open');
    }
  }

  // ----- menus -----

  /**
   * The zoom in one row of ⋮ (ux-design §8.13): −, the percentage, +, and Seitenbreite at the
   * end. The menu stays open, so several steps cost one tap each.
   */
  const zoomRow = (): MenuItem[] => {
    const percent = percentOf(zoom);
    const extra: Record<string, Partial<MenuItem>> = {
      'zoom.out': {
        row: 'icon',
        value: { text: m.zoom_percent({ percent }), label: m.zoom_label({ percent }) },
      },
      'zoom.in': { row: 'icon' },
      'zoom.fit': { row: 'label' },
    };
    return placed(['zoom.out', 'zoom.in', 'zoom.fit'], ctx, 'menu').map((a) =>
      menuItem(a, ctx, locale, { ...extra[a.id], stays: true }),
    );
  };
  const moreGroups = $derived.by(() => {
    const inMenu = (ids: string[]) =>
      placed(ids, ctx, 'menu').map((a) =>
        menuItem(a, ctx, locale, a.id === 'input.finger' ? { checked: fingerWrites } : {}),
      );
    // One list from the ⋮ button outward, with one separator only, before the two trash entries
    // at the far end (bar round of 20 December 2026: a hairline under every row read as a list of
    // groups). The view block, Seitenübersicht and then the zoom row, is the same at every width;
    // on phones the Lasso and Einfügen come before it, on medium and expanded Einfügen follows it.
    const view = [...inMenu(['view.pages']), ...zoomRow()];
    // Phones: the Lasso, Reinschrift, Hinzufügen… and Einfügen first; wider: the view block,
    // then Einfügen; Exportieren… after them (editor.md, "⋮ menu").
    const tools = inMenu(['tool.lasso', 'view.typeset', 'insert.menu', 'edit.paste']).map((item) =>
      item.id === 'insert.menu' && onlyInsert ? menuItem(onlyInsert, ctx, locale) : item,
    );
    const near = [
      ...(compact ? [...tools, ...view] : [...view, ...tools]),
      ...inMenu(['export.open', 'input.finger', 'app.settings']),
    ];
    // Seite and Vorlesung in den Papierkorb together, the lecture last: away from the frequent
    // entries, so one mis-tap there does not take the whole lecture (round of 13 December 2026).
    const trash = inMenu(['page.trash', 'lecture.trash']);
    // On a phone ⋮ opens upward from the bottom bar: the list runs from the bottom up, so the Lasso
    // and the frequent entries sit next to the button and the trash entries at the top.
    if (compact) return [[...trash].reverse(), mirror(near)];
    return [near, trash];
  });

  /** The list read from its end, with the zoom row kept in its own order. */
  function mirror(items: MenuItem[]): MenuItem[] {
    const runs: MenuItem[][] = [];
    for (const item of items) {
      const last = runs.at(-1);
      if (item.row && last?.[0]?.row) last.push(item);
      else runs.push([item]);
    }
    return runs.reverse().flat();
  }

  /** The rows of the "+" menu name the content only: the menu says Hinzufügen. */
  const CONTENT: Record<string, () => string> = { 'insert.pdf': m.insert_pdf };
  const insertGroups = $derived([
    inserts.map((a) =>
      menuItem(a, ctx, locale, { label: CONTENT[a.id]?.() ?? labelOf(a, locale) }),
    ),
  ]);

  const moveTargets = $derived(
    realPages.filter((p) => p.id !== selection?.page).map((p) => ({ id: p.id, number: p.number })),
  );

  const overviewPages = $derived(
    layoutPagesFor(realPages).map((p) => ({
      id: p.id,
      number: realPages.find((r) => r.id === p.id)?.number ?? 0,
      ratio: p.height / 1000,
    })),
  );

  function layoutPagesFor(list: readonly PageSummary[]) {
    return layoutPages(list);
  }
</script>

<svelte:window onkeydown={keydown} bind:innerWidth />

<main
  class={['editor', ctx.width, panelMode && `panel-${panelMode}`]}
  aria-labelledby="editor-title"
>
  <!-- The page is the content; the heading names it for screen readers and landmarks. A lecture
       that did not open has a visible heading in its message instead. -->
  {#if !failed}
    <h1 id="editor-title" class="visually-hidden">
      {lectureNumber > 0
        ? m.section_lecture({ number: lectureNumber })
        : (course?.title ?? m.editor_title_fallback())}
    </h1>
  {/if}
  <!-- On phones the bar sits at the bottom; the toast host reads data-bottom-bar to sit above it. -->
  <div
    class="bar"
    role="toolbar"
    aria-label={m.editor_tools_label()}
    data-bottom-bar={compact || undefined}
    inert={panelMode === 'sheet'}
    bind:this={toolBar}
  >
    {#each bar as { action } (action.id)}
      {#if action.id === rightEnd}<span class="spacer" aria-hidden="true"></span>{/if}
      {#if action.id === 'edit.redo'}
        <span class="slot">
          {#if redoShown}
            <IconButton
              label={labelOf(action, locale)}
              icon={action.icon}
              shortcut={action.shortcut}
              action={action.id}
              place="slot"
              tooltip={compact ? 'above' : 'below'}
              onclick={() => void action.run(ctx)}
            />
          {/if}
        </span>
      {:else if WRITING[action.id] && prefs}
        <!-- The Stift shows its kind and ink, the Textmarker its colour: the one filled mark in
             the bar, and the description names them. -->
        {@const writing = WRITING[action.id]}
        {@const style =
          writing === 'pen' ? penStyle(prefs.pen) : highlighterStyle(prefs.highlighter)}
        <IconButton
          bind:ref={anchors[action.id]}
          label={labelOf(action, locale)}
          description={writing === 'pen'
            ? penSummary(prefs.pen)
            : highlighterSummary(prefs.highlighter)}
          shortcut={action.shortcut}
          action={action.id}
          place="bar"
          pressed={pressed(action)}
          haspopup={pressed(action) ? 'dialog' : undefined}
          expanded={open?.kind === writing}
          roomy
          aside
          caret={pressed(action) ? (compact ? 'up' : 'down') : undefined}
          tooltip={compact ? 'above' : 'below'}
          onclick={() => void action.run(ctx)}
        >
          <span class="preset">
            <Icon name={toolIcon(style.tool)} />
            <span
              class={['dot', writing === 'marker' && 'band']}
              data-paper={onSlide ? 'light' : undefined}
              style:background={dotColour(style.colour)}
            ></span>
          </span>
        </IconButton>
      {:else if action.id === 'view.typeset'}
        <!-- Reinschrift, Σ: pressed while the panel is open; its second tooltip line says what
             it is for (owner, 19 December 2026). -->
        <IconButton
          bind:ref={anchors[action.id]}
          label={labelOf(action, locale)}
          icon={action.icon}
          shortcut={action.shortcut}
          action={action.id}
          place="bar"
          pressed={pressed(action)}
          hint={m.typeset_description()}
          tooltip={compact ? 'above' : 'below-end'}
          onclick={() => void action.run(ctx)}
        />
      {:else if action.id === 'nav.back' && !compact && course}
        <button
          type="button"
          class="back-named"
          aria-label={m.editor_back_named({ course: course.title })}
          aria-keyshortcuts="Alt+ArrowLeft"
          data-action={action.id}
          data-place="bar"
          onclick={() => void action.run(ctx)}
        >
          <Icon name="chevron-left" />
          <span class="course-name">{course.title}</span>
        </button>
      {:else}
        <IconButton
          bind:ref={anchors[action.id]}
          label={labelOf((action.id === 'insert.sheet' && onlyInsert) || action, locale)}
          icon={action.icon}
          shortcut={action.shortcut}
          action={action.id}
          place="bar"
          pressed={pressed(action)}
          active={action.id === 'more.open' && moreShowsLasso}
          description={action.id === 'more.open' && moreShowsLasso
            ? m.editor_lasso_active()
            : undefined}
          haspopup={action.id === 'more.open' || (action.id === 'insert.sheet' && !onlyInsert)
            ? 'menu'
            : action.id === 'tool.eraser' && pressed(action)
              ? 'dialog'
              : undefined}
          expanded={(action.id === 'more.open' && open?.kind === 'more') ||
            (action.id === 'insert.sheet' && open?.kind === 'insert') ||
            (action.id === 'tool.eraser' && open?.kind === 'eraser')}
          roomy={action.id === 'tool.eraser'}
          caret={action.id === 'tool.eraser' && pressed(action)
            ? compact
              ? 'up'
              : 'down'
            : undefined}
          tooltip={compact ? 'above' : 'below'}
          onclick={() => void action.run(ctx)}
        />
      {/if}
    {/each}
  </div>

  <div
    class="stage"
    bind:this={host}
    role="img"
    aria-label={lectureNumber > 0
      ? m.editor_pages_label({ number: lectureNumber })
      : m.editor_title_fallback()}
    aria-describedby="editor-place"
    aria-hidden={failed || undefined}
    aria-busy={!ready}
    inert={pageCovered}
  ></div>

  <!-- Where the person is, for a screen reader: said once a scroll has come to rest, and the zoom
       of a button or a key. -->
  {#if !failed}
    <p id="editor-place" class="visually-hidden" aria-live="polite">
      {ready ? placeName(restedOn) : ''}
    </p>
    <p class="visually-hidden" aria-live="polite">{zoomSaid}</p>
    <p class="visually-hidden" role="status">
      {slideNotes[0] ? slideNoteText(slideNotes[0].why) : ''}
    </p>
  {/if}

  {#if ready && !pageCovered}
    <!-- The slides that wait for their PDF (ADR-0051): said on the page, not as an error. A
         screen reader has it once, in the status above. -->
    {#each slideNotes as note (note.page)}
      <div
        class="slide-place"
        data-paper="light"
        aria-hidden="true"
        style:left="{note.x}px"
        style:top="{note.y}px"
        style:width="{note.width}px"
        style:height="{note.height}px"
      >
        <span
          class="slide-edge"
          style:left="{note.slide.x}px"
          style:top="{note.slide.y}px"
          style:width="{note.slide.width}px"
          style:height="{note.slide.height}px"
        ></span>
        <p class="slide-note">{slideNoteText(note.why)}</p>
      </div>
    {/each}
  {/if}

  {#if marked && markRect && !pageCovered}
    <!-- The strokes of the block tapped in the panel (latex-panel.md, "Linking the two panes"). -->
    <span
      class="mark"
      aria-hidden="true"
      style:left="{markRect.x}px"
      style:top="{markRect.y}px"
      style:width="{markRect.width}px"
      style:height="{markRect.height}px"
    ></span>
  {/if}

  {#if panelMode}
    {#await loadPanel() then Panel}
      <Panel.default
        {ctx}
        {locale}
        course={courseId}
        {section}
        mode={panelMode}
        {crop}
        lasso={selection ? { page: selection.page, ids: selection.ids } : undefined}
        {follow}
        bind:checking
        onselect={selectBlock}
        onfullscreen={() => setPanel(panelState === 'full' ? 'open' : 'full')}
        onclose={() => setPanel('closed')}
      />
    {/await}
  {/if}

  {#if failed}
    <!-- page.error: what failed, what is safe, one way to try again; Zurück stays in the bar. -->
    <div class="failed" role="alert" data-place="content">
      <h1 id="editor-title">{m.editor_error_title()}</h1>
      <p>{m.editor_load_error()}</p>
      <Button variant="primary" onclick={() => reload?.()}>{m.action_retry()}</Button>
    </div>
  {/if}

  {#if indicator && ready && !pageCovered}
    <p
      class="indicator"
      aria-hidden="true"
      style:--desk-top="{desk.top}px"
      style:--desk-right="{desk.right}px"
    >
      {placeName(current)}
    </p>
  {/if}

  {#if selection && !pageCovered}
    <div
      bind:this={selectionBar}
      class="selection"
      role="toolbar"
      aria-label={m.selection_label()}
      style:left="{barPos.x}px"
      style:top="{barPos.y}px"
    >
      {#if lassoInMenu}
        <!-- Phones: the Lasso, pressed, at the start of the bar; pressing it ends the selection
             and returns to the pen before it (desktop ends it with Esc or a tap outside). -->
        {@const lasso = actionById('tool.lasso')}
        <IconButton
          label={labelOf(lasso, locale)}
          icon={lasso.icon}
          action={lasso.id}
          place="context"
          pressed={true}
          tooltip="above"
          description={m.editor_lasso_end()}
          onclick={endLasso}
        />
      {/if}
      {#each ['sel.colour', 'sel.copy', 'sel.move', 'sel.delete'] as id (id)}
        {@const action = actionById(id)}
        {#if placeOf(action, ctx) === 'context'}
          <IconButton
            bind:ref={anchors[id]}
            label={labelOf(action, locale)}
            icon={action.icon}
            shortcut={action.shortcut}
            action={id}
            place="context"
            tooltip={compact ? 'above' : 'below'}
            haspopup={id === 'sel.colour' || id === 'sel.move' ? 'dialog' : undefined}
            expanded={(id === 'sel.colour' && open?.kind === 'colour') ||
              (id === 'sel.move' && open?.kind === 'move')}
            onclick={() => void action.run(ctx)}
          />
        {/if}
      {/each}
    </div>
  {/if}

  <!-- Popovers, menus and the page overview stay inside the main landmark (axe region). -->
  {#if open?.kind === 'pen' && prefs}
    <!-- On a phone the writing tools' popovers span the page's width, between its margins. -->
    <Popover
      anchor={anchors['pen.main']}
      label={m.action_pen_edit()}
      placement={{ side: compact ? 'above' : 'below', align: 'start' }}
      edges={popoverEdges}
      fill={compact}
      onclose={() => (open = undefined)}
    >
      <PenEditor
        pen={prefs.pen}
        {locale}
        fill={compact}
        paper={onSlide ? 'light' : undefined}
        onpen={(pen) => void setWriting({ pen })}
      />
    </Popover>
  {:else if open?.kind === 'marker' && prefs}
    <Popover
      anchor={anchors['pen.marker']}
      label={m.action_highlighter_edit()}
      placement={{ side: compact ? 'above' : 'below', align: 'start' }}
      edges={popoverEdges}
      fill={compact}
      onclose={() => (open = undefined)}
    >
      <PenEditor
        highlighter={prefs.highlighter}
        {locale}
        fill={compact}
        onhighlighter={(highlighter) => void setWriting({ highlighter })}
      />
    </Popover>
  {:else if open?.kind === 'eraser' && prefs}
    <!-- The same frame as the Stift and Textmarker: under its button, a full-width sheet on a
         phone (bar round 2 of 20 December 2026). -->
    <Popover
      anchor={anchors['tool.eraser']}
      label={m.action_eraser_edit()}
      placement={{ side: compact ? 'above' : 'below', align: 'start' }}
      edges={popoverEdges}
      fill={compact}
      onclose={() => (open = undefined)}
    >
      <EraserEditor
        eraser={prefs.eraser}
        onchange={(eraser) => void app.setPrefs({ eraser }).catch(() => {})}
      />
    </Popover>
  {:else if open?.kind === 'insert'}
    <!-- "+" (editor.md, "Popovers and surfaces") with more than one thing to add: a short menu of
         content choices under "+"; on phones "+" is in ⋮, and the menu opens from there. -->
    <Menu
      anchor={anchors['insert.sheet'] ?? anchors['more.open']}
      label={labelOf(actionById('insert.sheet'), locale)}
      groups={insertGroups}
      placement={{ side: compact ? 'above' : 'below', align: 'end' }}
      edges={popoverEdges}
      onclose={() => (open = undefined)}
    />
  {:else if open?.kind === 'more'}
    <Menu
      anchor={anchors['more.open']}
      label={labelOf(actionById('more.open'), locale)}
      groups={moreGroups}
      placement={{ side: compact ? 'above' : 'below', align: 'end' }}
      edges={popoverEdges}
      onclose={() => (open = undefined)}
    />
  {:else if open?.kind === 'colour' && selection}
    <Popover
      anchor={anchors['sel.colour']}
      label={m.action_colour()}
      edges={popoverEdges}
      onclose={() => (open = undefined)}
    >
      <div class="colours">
        {#each [INKS.map((ink) => ({ ink }) as PenColour), HIGHLIGHTERS.map((highlighter) => ({ highlighter }) as PenColour)] as row, r (r)}
          <div class="swatch-row">
            {#each row as colour (JSON.stringify(colour))}
              <button
                type="button"
                class="swatch"
                aria-label={colourName(colour)}
                onclick={() => recolour(colour)}
              >
                <span class="swatch-dot" style:background={dotColour(colour)}></span>
              </button>
            {/each}
          </div>
        {/each}
      </div>
    </Popover>
  {:else if open?.kind === 'move' && selection}
    <Popover
      anchor={anchors['sel.move']}
      label={m.move_to_page_title()}
      edges={popoverEdges}
      onclose={() => (open = undefined)}
    >
      {#if moveTargets.length === 0}
        <p class="none">{m.move_to_page_none()}</p>
      {:else}
        <div class="targets" role="group" aria-label={m.move_to_page_title()}>
          {#each moveTargets as target (target.id)}
            <Button
              variant="secondary"
              onclick={() => {
                engine?.moveSelectionToPage(target.id);
                open = undefined;
              }}
            >
              {m.page_number({ number: target.number })}
            </Button>
          {/each}
        </div>
      {/if}
    </Popover>
  {:else if open?.kind === 'export' && engine}
    {@const live = engine}
    <ExportSheet
      {locale}
      returnFocus={anchors['more.open']}
      course={courseId}
      {section}
      thumbnail={(page, width) => live.thumbnail(page, width)}
      ratio={(page) =>
        (layoutPages(realPages).find((p) => p.id === page)?.height ?? A4_HEIGHT) / 1000}
      oncheckfirst={() => {
        open = undefined;
        checking = true;
        setPanel(panelState === 'closed' ? 'open' : panelState);
      }}
      onclose={() => (open = undefined)}
    />
  {:else if open?.kind === 'pages' && engine}
    {@const live = engine}
    <PageOverview
      pages={overviewPages}
      {current}
      thumbnail={(page, width) => live.thumbnail(page, width)}
      onpick={(page) => {
        live.scrollTo(page);
        open = undefined;
      }}
      onclose={() => (open = undefined)}
    />
  {/if}
</main>

<style>
  .editor {
    position: fixed;
    inset: 0;
    display: grid;
    grid-template-rows: var(--bar-top) 1fr;
    background: var(--desk);
  }

  /* Even gaps between the bar's controls on medium and expanded (bar round of 20 December 2026:
     they were 0, 8 and 0 px between the tools); a phone's bar spreads its slots evenly instead. */
  .bar {
    z-index: var(--z-sticky);
    display: flex;
    align-items: center;
    gap: var(--space-group);
    min-width: 0;
    padding-inline: max(var(--space-8), env(safe-area-inset-left))
      max(var(--space-8), env(safe-area-inset-right));
    border-bottom: 1px solid var(--border);
    background: var(--bg);
  }

  .spacer {
    flex: 1;
  }

  .slot {
    display: inline-flex;
    flex: none;
    width: var(--size-target);
    height: var(--size-target);
  }

  .stage {
    position: relative;
    min-height: 0;
  }

  /* The Reinschrift panel (latex-panel.md). Beides on expanded widths: beside the page, 40 % of
     the window and at least 360 dp, the bar over both. */
  .editor > :global(.panel) {
    z-index: var(--z-sticky);
    animation: slide-in var(--motion-200) var(--ease-out);
  }

  /* The bar's tooltips hang over the panel, whose top edge is the bar's lower edge. */
  .panel-open .bar,
  .panel-full .bar {
    z-index: calc(var(--z-sticky) + 1);
  }

  .panel-open.expanded {
    grid-template-columns: 1fr max(var(--pane-tex-min), 40%);
  }

  .panel-open.expanded .bar {
    grid-column: 1 / -1;
  }

  .panel-open.expanded > :global(.panel) {
    grid-row: 2;
    grid-column: 2;
  }

  /* Medium, a tablet in portrait: below the page over the whole width, 40 % of the window and at
     least four bars high. The page keeps its width and is never covered. */
  .panel-open.medium {
    grid-template-rows: var(--bar-top) minmax(0, 1fr) max(40%, calc(var(--bar-top) * 4));
  }

  .panel-open.medium > :global(.panel) {
    grid-row: 3;
    border-inline-start: 0;
    border-top: 1px solid var(--border);
    animation-name: slide-up;
  }

  /* Vollbild: the whole area under the bar, which keeps the way back, Rückgängig and Σ. */
  .panel-full > :global(.panel) {
    position: fixed;
    inset: var(--bar-top) 0 0;
    border-inline-start: 0;
  }

  /* Phones: a full-screen sheet over the editor, its bar included. */
  .panel-sheet > :global(.panel) {
    position: fixed;
    inset: 0;
    z-index: var(--z-sheet);
    border-inline-start: 0;
    padding-bottom: env(safe-area-inset-bottom);
  }

  @keyframes slide-in {
    from {
      transform: translateX(var(--space-48));
      opacity: 0;
    }
  }

  @keyframes slide-up {
    from {
      transform: translateY(var(--space-48));
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .editor > :global(.panel) {
      animation: none;
    }
  }

  /* The strokes of the tapped block: an accent frame around them, under nothing the pen needs. */
  .mark {
    position: fixed;
    z-index: var(--z-flow);
    border: var(--focus-width) solid var(--accent);
    border-radius: var(--radius-control);
    pointer-events: none;
    /* Room all around, so the frame touches no stroke, not even the dot of a list. */
    transform: translate(
      calc((var(--space-8) + var(--focus-width)) * -1),
      calc((var(--space-8) + var(--focus-width)) * -1)
    );
    padding: var(--space-8);
    box-sizing: content-box;
  }

  /* Phones: the bar at the bottom, in thumb reach; seven even slots. */
  .compact {
    grid-template-rows: 1fr calc(var(--bar-bottom) + env(safe-area-inset-bottom));
  }

  .compact .bar {
    order: 2;
    justify-content: space-between;
    gap: 0;
    padding-bottom: env(safe-area-inset-bottom);
    border-top: 1px solid var(--border);
    border-bottom: 0;
  }

  .compact .spacer {
    display: none;
  }

  .compact .stage {
    order: 1;
  }

  /* The way back sits in the bar at the bottom on phones: the message leaves it free. */
  .compact .failed {
    inset: 0 0 calc(var(--bar-bottom) + env(safe-area-inset-bottom));
  }

  /* The writing tools: the glyph, and beside it one column for the caret and the ink dot. */
  .preset {
    position: relative;
    display: inline-flex;
    margin-inline-end: var(--space-4);
  }

  /* The ink dot: the pen's colour, the one filled mark in the bar (ux-design §8.11). 8 px, beside
     the glyph on its base line, so the nib and the highlighter's chisel stay whole (bar round 2 of
     20 December 2026: the 12 px dot on the corner hid half of the Textmarker). The same place on
     both tools, under the caret and clear of the glyph, the caret and the button's edge (round of
     23 December 2026). */
  .dot {
    position: absolute;
    bottom: calc(var(--space-4) / 2);
    left: calc(100% + var(--space-4));
    width: var(--space-8);
    height: var(--space-8);
    border-radius: var(--radius-round);
    /* A hairline gap in the bar colour keeps the dot apart from the icon; a hairline ring just
       outside it in the bar's contrast colour lets a dark ink still read as a dot. */
    box-shadow: 0 0 0 1px var(--bg);
    outline: 1px solid var(--border-strong);
    outline-offset: 1px;
  }

  /* Over a slide the dot is the ink on the slide's light paper: on a dark bar the gap shows that
     paper, or the dark ink would read as an empty ring (round of 23 December 2026). */
  .dot[data-paper] {
    box-shadow: 0 0 0 var(--rim-width) var(--paper);
    outline-offset: var(--rim-width);
  }

  /* A highlighter's dot shows its bright base colour, the same on light and dark paper (owner
     decision E8), which is pale on a light bar: its ring takes the muted text colour, so the
     dot always reads. */
  .dot.band {
    outline-color: var(--text-muted);
  }

  .back-named {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    /* A fixed width, not a maximum: the pens (M targets) start at the same x in every course
       (fresh beauty round of 13 December 2026). A longer name takes a second line, and only what
       two lines cannot hold is cut with an ellipsis (round of 23 December 2026). */
    flex: none;
    width: calc(var(--space-64) * 3.5);
    container-type: inline-size;
    min-height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: 0 var(--space-12) 0 var(--space-8);
    background: none;
    color: var(--text);
    font: var(--type-label);
    cursor: pointer;
  }

  /* The upright tablet ("[‹ ThI]" in the plan's tablet bar): the same fixed width, which gives
     way only where the window is too narrow for the whole bar, never for a longer name. */
  .medium .back-named {
    flex-shrink: 1;
    min-width: var(--size-target);
  }

  .course-name {
    display: -webkit-box;
    overflow: hidden;
    min-width: 0;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow-wrap: anywhere;
    hyphens: auto;
    text-align: start;
  }

  /* Too narrow for syllables (a window just above a phone's width): one line. */
  @container (max-width: 119px) {
    .course-name {
      display: block;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }

  /* Room for fewer than about six letters: only the arrow, as on a phone. The button keeps its
     name for screen readers. */
  @container (max-width: 83px) {
    .course-name {
      display: none;
    }
  }

  @media (hover: hover) and (pointer: fine) {
    .back-named:hover {
      background: var(--hover-overlay);
    }
  }

  .back-named:active {
    background: var(--pressed-overlay);
  }

  /* A slide that waits for its file: its part on screen, with a note in the middle. It lets the
     pen through. Over the page and under the bar: on phones the page comes after it in the
     grid's order and would cover it at the level of the flow. */
  .slide-place {
    position: fixed;
    z-index: calc(var(--z-sticky) - 1);
    display: grid;
    place-content: safe center;
    overflow: hidden;
    padding-inline: var(--space-12);
    pointer-events: none;
  }

  /* Where the slide will lie: the hairline the engine draws around such paper, nothing in it. */
  .slide-edge {
    position: absolute;
    border: 1px solid var(--rule-margin);
  }

  /* Printed on the paper, in its tones (light under slides, in every theme) and without a
     ground: what is written there stays in sight. */
  .slide-note {
    max-width: 32rem;
    color: var(--ink-grey);
    font: var(--type-secondary);
    text-align: center;
    text-wrap: balance;
  }

  /* The transient page indicator in the page's trailing top corner, inside the page's edges
     wherever the page sits (the desk around it comes from the engine), with tabular figures
     (UX-TNUM). */
  .indicator {
    position: fixed;
    top: calc(var(--bar-top) + var(--desk-top, 0px) + var(--space-12));
    right: calc(var(--desk-right, 0px) + var(--space-12));
    z-index: var(--z-sticky);
    border-radius: var(--radius-control);
    padding: var(--space-4) var(--space-12);
    background: var(--surface-raised);
    color: var(--text);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
    box-shadow: var(--shadow-2);
    pointer-events: none;
  }

  /* The dark themes' top highlight on its own layer: light themes set --edge-highlight to none,
     dark themes --shadow-2, and none cannot stand in a shadow list. */
  .indicator::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  .compact .indicator {
    top: calc(var(--desk-top, 0px) + var(--space-12));
  }

  /* Its edge as the popovers' (Floating): the strong border on a dark theme, where there is no
     shadow to lift it off the paper's grid. */
  .selection {
    position: fixed;
    z-index: var(--z-menu);
    display: flex;
    gap: var(--space-4);
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    padding: var(--space-4);
    background: var(--surface-raised);
    box-shadow: var(--shadow-2);
  }

  /* The dark themes' top highlight on its own: in one list with the shadow it was invalid. */
  .selection::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  .failed {
    position: fixed;
    inset: var(--bar-top) 0 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: var(--space-16);
    padding: var(--space-24);
    background: var(--bg);
    text-align: center;
  }

  .failed h1 {
    font: var(--type-h3);
  }

  .failed p {
    max-width: 45ch;
    color: var(--text-muted);
    text-wrap: pretty;
  }

  .colours {
    display: grid;
    gap: var(--space-8);
  }

  .swatch-row {
    display: flex;
    flex-wrap: wrap;
  }

  .swatch {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--size-target);
    height: var(--size-target);
    margin: 0;
    border: 0;
    border-radius: var(--radius-round);
    padding: 0;
    background: none;
    cursor: pointer;
  }

  .swatch-dot {
    width: var(--space-24);
    height: var(--space-24);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-round);
  }

  .targets {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--space-8);
  }

  .none {
    max-width: 30ch;
    color: var(--text-muted);
  }
</style>
