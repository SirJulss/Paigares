<!--
  The lectures of the Kurs screen as page previews (docs/screens/course.md, variant B): one grid
  of 5 (wide), 4, 3 or 2 equal columns; the first row shows the newest lecture's last pages under
  its caption, each page with its number, every older lecture is a tile with its page 1 and up to
  two stack edges. One sheet size everywhere.

  Data from the Test 1 contract only: the screen passes `course.get`'s lectures; this grid loads
  `page.list` for each lecture near the viewport (newest first), `ink.page` only when the painter
  misses its cache, and subscribes to page events for the lectures near the viewport. Ink written
  elsewhere marks its preview stale; it repaints at the next load, focus or visibility change,
  never per event. No timer, no animation frame.

  Keyboard: the grid is one tab stop (roving tabindex); arrows, Home and End move, Enter opens.
-->
<script lang="ts" module>
  import type { DocId, PageSummary } from '@paigares/api';

  /** Where the grid was left for the editor, per course: the item that opened it and the scroll. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const left = new Map<DocId, { key: string; scroll: number }>();
  /**
   * The page lists of the last visit per course: the way back from the editor paints cached
   * previews in its first frame; each list is loaded again and a changed rev repaints.
   */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const seen = new Map<DocId, Record<string, readonly PageSummary[]>>();
</script>

<script lang="ts">
  import type { Course, Position, SectionId, SectionSummary } from '@paigares/api';
  import { themeFromCss, type InkTheme } from '@paigares/ink';
  import { m } from '@paigares/i18n/messages';
  import themeIndex from 'virtual:paigares/themes';
  import { onMount, tick, untrack } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { formatDate } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { hashOf } from '../lib/router.svelte';
  import type { ThemeIndex } from '../lib/theme';
  import { backdropKey } from '../lib/slides';
  import LectureTile from './LectureTile.svelte';
  import PageThumb, {
    nearby,
    thumbPainter,
    type Painter,
    type PaperTone,
    type ThumbPage,
  } from './PageThumb.svelte';

  interface Props {
    courseId: DocId;
    /** The course; undefined while it loads (the grid shows static loading sheets). */
    course?: Course | undefined;
    /** The lectures to show, newest first. */
    lectures: readonly SectionSummary[];
    /** Whether the first lecture is the course's newest: it then fills the first row. */
    newestRow: boolean;
    columns: number;
    locale: Locale;
    /** The id of the (visually hidden) heading that names the list. */
    labelledby: string;
  }

  let { courseId, course, lectures, newestRow, columns, locale, labelledby }: Props = $props();

  const themes: ThemeIndex = themeIndex;

  let list: HTMLUListElement | undefined = $state();
  let painter: Painter | undefined = $state.raw();
  let tone: PaperTone = $state('light');
  let themeKey = $state('');
  /** `page.list` per lecture, loaded when the lecture comes near the viewport. */
  let pageLists: Record<SectionId, readonly PageSummary[]> = $state(
    untrack(() => seen.get(courseId) ?? {}),
  );
  /** Lectures whose page list was loaded since this screen mounted. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const fresh = new Set<SectionId>();
  let position: Position | undefined = $state.raw();
  /** The item that holds the grid's one tab stop. */
  let active: string | undefined = $state();

  /** Cancels every waiting paint job when the screen goes (row 7). */
  const jobs = new AbortController();
  /** Pages whose ink changed in another session; their old preview stays until the next load,
   *  focus or visibility change. Not reactive: an event writes nothing to the DOM. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const stale = new Set<DocId>();
  /** Lectures near the viewport, and their page subscriptions. */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const near = new Set<SectionId>();
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const subscriptions = new Map<SectionId, () => void>();
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
  const loading = new Map<SectionId, Promise<void>>();

  const newest = $derived(newestRow ? lectures[0] : undefined);
  const older = $derived(newestRow ? lectures.slice(1) : lectures);

  /** The newest lecture's last pages, at most one per column, ending on its last page. */
  const shown = $derived.by(() => {
    if (!newest) return [];
    const count = Math.min(columns, newest.pages);
    return Array.from({ length: count }, (_, i) => newest.pages - count + i + 1);
  });

  const pageKey = (section: SectionId, number: number) => `page:${section}:${number}`;
  const lectureKey = (section: SectionId) => `lecture:${section}`;

  /** The tab stop when nothing had focus yet: the newest lecture's last page. */
  const firstStop = $derived(
    newest && shown.length > 0
      ? pageKey(newest.id, shown.at(-1) ?? 1)
      : older[0]
        ? lectureKey(older[0].id)
        : undefined,
  );
  const stop = $derived(active ?? firstStop);

  function summary(section: SectionId, number: number): PageSummary | undefined {
    return pageLists[section]?.find((p) => p.number === number);
  }

  function thumbOf(p: PageSummary | undefined): ThumbPage | undefined {
    if (!p || !course) return undefined;
    // A page with a slide shows it under its ink, as in the editor.
    const background = p.background
      ? { background: { key: backdropKey(p.background), rect: p.background.rect } }
      : {};
    return { id: p.id, rev: p.rev, strokes: p.strokes, paper: course.paper, ...background };
  }

  const inkOf = (page: DocId | undefined) => () =>
    page ? app.core.call('ink.page', { page }) : Promise.reject(new Error('no page'));

  /**
   * Where a tile opens its lecture (spec, Interaction): the page `position.last` names when it is
   * in this lecture, else the last page with ink, else the first page.
   */
  function tileTarget(lecture: SectionSummary): DocId | undefined {
    const pages = pageLists[lecture.id];
    if (position?.section === lecture.id) return position.page;
    const written = pages?.filter((p) => p.strokes > 0).at(-1);
    return written?.id ?? lecture.first_page ?? undefined;
  }

  function hrefOf(section: SectionId, page: DocId | undefined) {
    return hashOf({ name: 'editor', course: courseId, section, ...(page ? { page } : {}) });
  }

  // ----- data -----

  /** Loads a lecture's page list; pages marked stale keep the summary their preview shows. */
  function loadPages(section: SectionId, force = false): Promise<void> {
    const running = loading.get(section);
    if (running && !force) return running;
    if (fresh.has(section) && !force) return Promise.resolve();
    const run = app.core.call('page.list', { course: courseId, section }).then(
      (list) => {
        const old = pageLists[section];
        const pages = list.pages.map((p) =>
          stale.has(p.id) ? (old?.find((o) => o.id === p.id) ?? p) : p,
        );
        pageLists = { ...pageLists, [section]: pages };
        fresh.add(section);
        seen.set(courseId, pageLists);
        subscribe(section);
      },
      // thumb.failed: the sheets stay pending; the lecture still opens.
      () => {},
    );
    loading.set(section, run);
    void run.finally(() => {
      if (loading.get(section) === run) loading.delete(section);
    });
    return run;
  }

  /** The pages of a lecture this grid shows: the newest row's, or page 1 of a tile. */
  function shownPages(section: SectionId): DocId[] {
    const pages = pageLists[section] ?? [];
    if (newest?.id === section) {
      return shown
        .map((n) => pages.find((p) => p.number === n)?.id)
        .filter((id) => id !== undefined);
    }
    return pages[0] ? [pages[0].id] : [];
  }

  /** Page events for the shown pages of a lecture near the viewport only. */
  function subscribe(section: SectionId) {
    subscriptions.get(section)?.();
    subscriptions.delete(section);
    if (!near.has(section)) return;
    const pages = shownPages(section);
    if (pages.length === 0) return;
    const stopEvents = app.core.events(
      pages.map((page) => ({ topic: 'page', page })),
      (event) => {
        // The Kurs screen never writes ink: every change comes from another session. It
        // repaints when that session has ended (spec, "Ink written elsewhere").
        if (event.type === 'ink_changed' && event.session !== app.session) {
          stale.add(event.delta.page);
        }
      },
    );
    subscriptions.set(section, stopEvents);
  }

  /** Watches a lecture's item: near the viewport it loads its pages and subscribes. */
  function watch(node: HTMLElement, section: SectionId) {
    const stopWatching = nearby(node, (isNear) => {
      if (isNear) {
        near.add(section);
        void loadPages(section);
        subscribe(section);
      } else {
        near.delete(section);
        subscriptions.get(section)?.();
        subscriptions.delete(section);
      }
    });
    return {
      destroy() {
        stopWatching();
        near.delete(section);
        subscriptions.get(section)?.();
        subscriptions.delete(section);
      },
    };
  }

  /** The writing elsewhere is over as far as this screen can tell: repaint what went stale. */
  function refreshStale() {
    if (stale.size === 0) return;
    const pages = new Set(stale);
    stale.clear();
    for (const [section, list] of Object.entries(pageLists)) {
      if (list.some((p) => pages.has(p.id))) void loadPages(section, true);
    }
  }

  // ----- theme -----

  function readThemes(): Record<PaperTone, InkTheme> {
    const variant = themes.variants.find((v) => v.id === document.documentElement.dataset['theme']);
    const theme = themeFromCss(list ?? document.documentElement, variant?.highlighterAlpha ?? {});
    // The screen paints in the app's paper tone only; the other entry is never asked for.
    return { light: theme, dark: theme };
  }

  async function useTheme() {
    const current = readThemes();
    const key = `${document.documentElement.dataset['theme'] ?? ''}`;
    tone = current.light.tone;
    const ready = await thumbPainter(() => current, key);
    themeKey = key;
    painter = ready;
  }

  // ----- keyboard -----

  function items(): HTMLElement[] {
    return list ? [...list.querySelectorAll<HTMLElement>('.grid-item')] : [];
  }

  function move(from: HTMLElement, key: string): HTMLElement | undefined {
    const all = items();
    const i = all.indexOf(from);
    if (key === 'Home') return all[0];
    if (key === 'End') return all.at(-1);
    if (key === 'ArrowRight') return all[i + 1];
    if (key === 'ArrowLeft') return all[i - 1];
    // Up and down: the row above or below, then the item whose left edge is nearest.
    const r = from.getBoundingClientRect();
    const down = key === 'ArrowDown';
    const rows = all
      .filter((el) => el !== from)
      .map((el) => ({ el, box: el.getBoundingClientRect() }))
      .filter(({ box }) => (down ? box.top > r.top + 1 : box.top < r.top - 1));
    if (rows.length === 0) return undefined;
    const rowTop = down
      ? Math.min(...rows.map(({ box }) => box.top))
      : Math.max(...rows.map(({ box }) => box.top));
    return rows
      .filter(({ box }) => Math.abs(box.top - rowTop) <= 1)
      .sort((a, b) => Math.abs(a.box.left - r.left) - Math.abs(b.box.left - r.left))[0]?.el;
  }

  function keydown(event: KeyboardEvent) {
    const from = event.target as HTMLElement;
    if (!from.classList.contains('grid-item')) return;
    if (event.key === ' ') {
      event.preventDefault();
      from.click();
      return;
    }
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) {
      return;
    }
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    const next = move(from, event.key);
    if (!next) return;
    active = next.dataset['key'];
    next.focus();
  }

  function focusin(event: FocusEvent) {
    const key = (event.target as HTMLElement).dataset['key'];
    if (key) active = key;
  }

  /** An item opens the editor: remember it for the way back, and cancel waiting paints. */
  function opened(key: string) {
    left.set(courseId, { key, scroll: document.scrollingElement?.scrollTop ?? 0 });
    jobs.abort();
  }

  // ----- lifecycle -----

  /** Back from the editor: the scroll position before, and focus on the item that opened it. */
  let restored = false;
  $effect(() => {
    if (restored || !course || !list) return;
    restored = true;
    const back = left.get(courseId);
    if (!back) return;
    left.delete(courseId);
    void tick().then(() => {
      const target =
        items().find((el) => el.dataset['key'] === back.key) ??
        items().find((el) => el.dataset['key'] === firstStop);
      document.scrollingElement?.scrollTo({ top: back.scroll });
      if (!target) return;
      active = target.dataset['key'];
      target.focus({ preventScroll: true });
    });
  });

  onMount(() => {
    void useTheme();
    void app.core.call('position.last', {}).then(
      (answer) => {
        if (answer.position?.course === courseId) position = answer.position;
      },
      () => {},
    );
    const stopCourse = app.core.events([{ topic: 'course', course: courseId }], (event) => {
      if (event.type !== 'course_changed') return;
      for (const section of near) void loadPages(section, true);
    });
    const observer = new MutationObserver(() => void useTheme());
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    const visible = () => {
      if (document.visibilityState === 'visible') refreshStale();
    };
    addEventListener('focus', refreshStale);
    document.addEventListener('visibilitychange', visible);
    return () => {
      jobs.abort();
      stopCourse();
      observer.disconnect();
      removeEventListener('focus', refreshStale);
      document.removeEventListener('visibilitychange', visible);
      for (const stopEvents of subscriptions.values()) stopEvents();
      subscriptions.clear();
    };
  });

  const metaOf = (lecture: SectionSummary) =>
    m.lecture_meta({ pages: lecture.pages, date: formatDate(lecture.created_at, locale) });
</script>

{#if !course}
  <!-- page.loading: static surface sheets, no paper, no shimmer, nothing to press. -->
  <ul
    class={['grid', { compact: columns === 2 }]}
    style:--columns={columns}
    aria-busy="true"
    aria-labelledby={labelledby}
  >
    <li class="newest" aria-hidden="true">
      <span class="label caption">
        <span class="bar title-bar"></span><span class="bar meta-bar"></span>
      </span>
      {#each { length: columns } as _, i (i)}
        <span class="cell">
          <PageThumb loading />
          <span class="page-label"><span class="bar page-bar"></span></span>
        </span>
      {/each}
    </li>
    {#each { length: columns * 2 } as _, i (i)}
      <li aria-hidden="true">
        <PageThumb loading />
        <span class="label">
          <span class="bar title-bar"></span><span class="bar meta-bar"></span>
        </span>
      </li>
    {/each}
  </ul>
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <ul
    class={['grid', { compact: columns === 2 }]}
    style:--columns={columns}
    aria-labelledby={labelledby}
    bind:this={list}
    onkeydown={keydown}
    onfocusin={focusin}
  >
    {#if newest}
      <!-- Keyed by the lecture: when another one becomes the newest (an undo, Mitschreiben), its
           row watches, loads and paints that lecture, not the one before (review finding
           ui-screens-3). -->
      {#key newest.id}
        <li class="newest" use:watch={newest.id}>
          <!-- One unit: the caption spans the row above the pages, and each page carries its
             number, so no sheet stands without a label (fresh round, loop 0). -->
          <span class="label caption">
            <span class="title">{m.section_lecture({ number: newest.number })}</span>
            <span class="meta">{metaOf(newest)}</span>
          </span>
          {#each shown as number, i (number)}
            {@const key = pageKey(newest.id, number)}
            {@const p = summary(newest.id, number)}
            <!-- Single pages only, at every width: a stack is the sign of an older lecture's tile,
               and the caption's meta line counts the pages before them (fresh round, loop 2:
               both raters read the phone's "Seiten 1–2" stack as unclear). -->
            <a
              class="cell sheet-link grid-item"
              href={hrefOf(newest.id, p?.id)}
              tabindex={stop === key ? 0 : -1}
              data-key={key}
              data-place="row"
              aria-label={m.lecture_page_open({ page: number, lecture: newest.number })}
              onclick={() => opened(key)}
            >
              <PageThumb
                page={thumbOf(p)}
                ink={inkOf(p?.id)}
                {painter}
                {tone}
                theme={themeKey}
                priority={i}
                signal={jobs.signal}
              />
              <span class="page-label" aria-hidden="true">{m.page_number({ number })}</span>
            </a>
          {/each}
        </li>
      {/key}
    {/if}
    {#each older as lecture, i (lecture.id)}
      {@const key = lectureKey(lecture.id)}
      {@const first = summary(lecture.id, 1)}
      <li use:watch={lecture.id}>
        <LectureTile
          title={m.section_lecture({ number: lecture.number })}
          meta={metaOf(lecture)}
          pages={lecture.pages}
          href={hrefOf(lecture.id, tileTarget(lecture))}
          tabindex={stop === key ? 0 : -1}
          {key}
          page={thumbOf(first)}
          ink={inkOf(first?.id)}
          {painter}
          {tone}
          theme={themeKey}
          priority={columns + i}
          signal={jobs.signal}
          onopen={opened}
        />
      </li>
    {/each}
  </ul>
{/if}

<style>
  /* 5 columns wide, 4 expanded, 3 medium, 2 compact; equal tracks. The grid starts on the edge
     the screen passes in --grid-edge (the Kurs screen: the H1's edge, so title, meta line and
     sheets share one left edge). */
  .grid {
    display: grid;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    gap: var(--space-32) var(--space-16);
    margin: 0;
    padding: 0;
    padding-inline-start: var(--grid-edge, 0);
    list-style: none;
  }

  /* The newest lecture spans the first row with the same tracks, so its sheets line up with the
     columns below to the pixel. */
  .newest {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    column-gap: var(--space-16);
  }

  /* A hairline closes the newest row across the whole grid, so a row with fewer pages than
     columns still ends on the grid's right edge, and its page labels never read as the titles of
     the tiles below (fresh round, loop 2, both raters). The loading row has none. */
  .newest:not([aria-hidden]) {
    border-bottom: 1px solid var(--border);
    padding-bottom: var(--space-24);
  }

  .cell {
    display: block;
    min-width: 0;
  }

  .sheet-link {
    border-radius: var(--radius-control);
    color: var(--text);
    text-decoration: none;
  }

  .sheet-link:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--space-4);
  }

  @media (hover: hover) {
    .sheet-link:hover :global(.sheet) {
      border-color: var(--border-strong);
    }
  }

  .sheet-link:active :global(canvas) {
    opacity: 0.85;
  }

  .label {
    display: grid;
    margin-top: var(--space-16);
  }

  /* The newest lecture's caption spans its row above the pages. */
  .caption {
    grid-column: 1 / -1;
    margin-block: var(--space-8) var(--space-12);
  }

  /* The caption heads the newest row: a section header, a step above the tile titles and the
     page labels under the sheets (fresh round, loop 1). */
  .caption .title {
    font: var(--type-h3);
  }

  /* Under each page of the newest row: its number, where the tiles below have their title. */
  .page-label {
    display: block;
    margin-top: var(--space-16);
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .title {
    color: var(--text);
    font: var(--type-label);
    overflow-wrap: anywhere;
  }

  .meta {
    color: var(--text-muted);
    font: var(--type-secondary);
    overflow-wrap: anywhere;
  }

  /* Loading: two static bars in place of title and meta. */
  .bar {
    display: block;
    border-radius: var(--space-4);
    background: var(--border);
  }

  .title-bar {
    width: 50%;
    height: var(--space-12);
    margin-block: var(--space-4) var(--space-8);
  }

  .meta-bar {
    width: 70%;
    height: var(--space-8);
    margin-block: var(--space-4);
  }

  .page-bar {
    width: 40%;
    height: var(--space-8);
    margin-block: var(--space-8) var(--space-4);
  }

  /* The caption spans the row: its bars are as long as the text they stand for. */
  .caption .title-bar {
    width: 20%;
  }

  .caption .meta-bar {
    width: 28%;
  }

  .grid.compact {
    row-gap: var(--space-24);
  }
</style>
