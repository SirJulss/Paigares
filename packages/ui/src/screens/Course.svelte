<!--
  Kurs (docs/screens/course.md). Pattern 2, Detail / Record: header with ‹, the name, the one
  primary action (Weiterschreiben while the newest lecture is from today, else Mitschreiben) and ⋮
  (PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb); a line with the count;
  the Vorlesungen as page previews, newest first (CourseTiles, variant B: the newest lecture's
  last pages in the first row, every older lecture a tile). Umbenennen edits the name in place
  with no layout shift (vectorlab surfaces); Papier… is an anchored popover whose choices apply
  at once and are undoable (Ctrl+Z works inside it too); the trash is reversible, so no dialog
  (E1) but a toast with Rückgängig.
-->
<script lang="ts">
  import type { Course, PaperFormat, PaperPattern } from '@paigares/api';
  import { LIMITS } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick, untrack } from 'svelte';
  import { provide } from '../actions/handlers';
  import { REGISTRY, actionById } from '../actions/registry';
  import { labelOf, menuItem, shortcutAction } from '../actions/run';
  import { placeOf, type ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import CourseTiles from '../components/CourseTiles.svelte';
  import Icon from '../components/Icon.svelte';
  import IconButton from '../components/IconButton.svelte';
  import Menu from '../components/Menu.svelte';
  import Popover from '../components/Popover.svelte';
  import Segmented from '../components/Segmented.svelte';
  import { app } from '../lib/app.svelte';
  import { errorText, titleError } from '../lib/errors';
  import { lastPlace, sameDay } from '../lib/last-place';
  import type { Locale } from '../lib/locale';
  import { pdfImports, type PdfTarget } from '../lib/pdf-import.svelte';
  import { Resource } from '../lib/resource.svelte';
  import { router } from '../lib/router.svelte';
  import { screen } from '../lib/screen.svelte';
  import { toasts } from '../lib/toast.svelte';

  interface Props {
    ctx: ActionContext;
    locale: Locale;
    course: string;
  }

  let { ctx, locale, course: id }: Props = $props();

  const course = new Resource<Course>(() => app.core.call('course.get', { course: id }));
  const lectures = $derived(
    [...(course.data?.sections ?? [])]
      .filter((s) => s.kind === 'lecture')
      .sort((a, b) => b.number - a.number),
  );

  /** The day it is: read again when the course arrives and when the window comes back, so an app
   *  left open over night offers Mitschreiben in the morning. No timer. */
  let now = $state(Date.now());
  const newest = $derived(lectures[0]);
  const today = $derived(newest !== undefined && sameDay(newest.created_at, now));

  $effect(() => {
    screen.extras = { empty: course.data !== undefined && lectures.length === 0, today };
  });

  // Row 5: from the screen's start to the paint with header, titles and pending sheets.
  const started = performance.now();
  let measured = false;
  $effect(() => {
    if (measured || !course.data) return;
    measured = true;
    void tick().then(() => performance.measure('course.open', { start: started }));
  });

  /** From this window width the page widens to 1.5 × --page-max and the grid gets a fifth column,
   *  so a large screen shows more lectures and larger pages (spec, Anatomy). */
  const WIDE = 1440;
  let innerWidth = $state(globalThis.innerWidth ?? 0);
  const wide = $derived(ctx.width === 'expanded' && innerWidth >= WIDE);

  /** 5 columns wide, 4 expanded, 3 medium, 2 compact (spec, Anatomy). */
  const columns = $derived(
    wide ? 5 : ctx.width === 'expanded' ? 4 : ctx.width === 'medium' ? 3 : 2,
  );

  /** The tab names the course (WCAG 2.4.2); the shell's title comes back when the screen goes. */
  $effect(() => {
    const before = document.title;
    const name = course.failed ? m.course_error_title() : course.data?.title;
    if (name) document.title = `${name} – ${before}`;
    return () => {
      document.title = before;
    };
  });

  /** Above 50 lectures the grid pages (E3): the newest 50 first. */
  const PAGE_SIZE = 50;
  let offset = $state(0);
  const shownLectures = $derived(lectures.slice(offset, offset + PAGE_SIZE));
  /** Ältere zeigen and Neuere zeigen, once the registry has them (shell group). */
  const pager = ['lectures.newer', 'lectures.older']
    .map((pid) => REGISTRY.find((a) => a.id === pid))
    .filter((a) => a !== undefined);

  const back = actionById('nav.back');
  const more = actionById('more.open');
  /** The main action says what it does (round of 23 December 2026): go on, or start a lecture. */
  const main = $derived(actionById(ctx.today ? 'lecture.continue' : 'lecture.start'));
  const save = actionById('course.rename.save');

  /** A press on ✓ or ‹ while renaming keeps the field's focus, so its blur does not save first. */
  function keepField(event: MouseEvent) {
    if (renaming) event.preventDefault();
  }

  /** The sticky header shows its edge only while the sheets scroll under it (fresh round, loop 2). */
  let scrolled = $state(false);

  let menuOpen = $state(false);
  let paperOpen = $state(false);
  let renaming = $state(false);
  let draft = $state('');
  let renameError: string | undefined = $state();
  let starting = $state(false);
  /** The main action was pressed before the course arrived: it runs as soon as it has. */
  let waiting = $state(false);
  let moreButton: HTMLButtonElement | undefined = $state();
  let nameInput: HTMLTextAreaElement | undefined = $state();
  let heading: HTMLHeadingElement | undefined = $state();
  /** The name's height at rest: while renaming the box never gets shorter, so emptying the field
   *  or a shorter draft moves nothing below it (spec AC3; fresh round, loop 1). */
  let restHeight: number | undefined = $state();
  /** Phones: the paper popover opens above the foot bar, so the newest row, which confirms each
   *  change, stays in view; wider screens keep it under ⋮. */
  let paperRect = $state<DOMRect | undefined>();
  /** Enter and Esc exist only with a keyboard: with touch or pen the count line stays as it is, the
   *  on-screen keyboard's Fertig or a tap outside saves, and the system back cancels. */
  let keyboardHint = $state(true);
  /** The foot bar with Mitschreiben on phones: the paper popover opens above it. */
  let footBar: HTMLDivElement | undefined = $state();
  /** The input that last acted on the screen; the rename hint follows the one that opened it. */
  let lastInput: 'keyboard' | 'mouse' | 'touch' | 'pen' | undefined;
  /** A save is on its way to the core: a blur or a second Enter does not send it twice. */
  let saving = false;
  const uid = $props.id();

  const patterns = $derived<{ value: PaperPattern; label: string }[]>([
    { value: 'grid', label: m.paper_grid() },
    { value: 'lined', label: m.paper_lined() },
    { value: 'dotted', label: m.paper_dotted() },
    { value: 'blank', label: m.paper_blank() },
  ]);
  const formats = $derived<{ value: PaperFormat; label: string }[]>([
    { value: 'a4', label: m.paper_a4() },
    { value: 'endless', label: m.paper_endless() },
  ]);

  async function takeNotes() {
    if (starting || !app.backend) return;
    starting = true;
    try {
      const created = await app.backend.call('section.create', {
        session: app.session,
        id: app.ids.next(),
        course: id,
      });
      app.noteUndo(created.undo);
      router.go({ name: 'editor', course: id, section: created.section.id, page: created.page });
    } catch (error) {
      toasts.show({ message: errorText(error), error: true });
    } finally {
      starting = false;
    }
  }

  /** Weiterschreiben: today's lecture, on the page it was left on. */
  async function continueNotes() {
    if (starting || !newest) return;
    starting = true;
    const lecture = newest;
    // Without an answer the lecture opens on its first page.
    const [position, pages] = await Promise.all([
      app.core.call('position.last', {}).then(
        (answer) => answer.position ?? undefined,
        () => undefined,
      ),
      app.core.call('page.list', { course: id, section: lecture.id }).then(
        (list) => list.pages,
        () => undefined,
      ),
    ]);
    starting = false;
    const page = lastPlace(lecture, pages, position);
    router.go({ name: 'editor', course: id, section: lecture.id, ...(page ? { page } : {}) });
  }

  /** The main action, also before the course is there: only then it knows which of the two. */
  function write() {
    if (course.loading) waiting = true;
    else void (today ? continueNotes() : takeNotes());
  }

  $effect(() => {
    if (course.loading || !waiting) return;
    waiting = false;
    if (course.data) untrack(write);
  });

  function inputOf(event: PointerEvent) {
    const kind = event.pointerType;
    lastInput = kind === 'touch' || kind === 'pen' ? kind : 'mouse';
  }

  async function startRename() {
    draft = course.data?.title ?? '';
    renameError = undefined;
    // The hint names keys, so it shows only where a keyboard is likely: a key chose Umbenennen,
    // or the device has no touch or pen at all. Enter and Esc work either way.
    keyboardHint = lastInput === 'keyboard' || !matchMedia('(any-pointer: coarse)').matches;
    restHeight = heading?.getBoundingClientRect().height;
    renaming = true;
    await tick();
    nameInput?.select();
  }

  /** Ends the edit. After Enter or Esc the focus goes back to ⋮, whose menu opened it. */
  async function endRename(refocus: boolean) {
    renaming = false;
    renameError = undefined;
    if (!refocus) return;
    await tick();
    moreButton?.focus();
  }

  /** Esc: the old name stays; nothing is sent (spec AC3). */
  function cancelRename() {
    draft = course.data?.title ?? '';
    void endRename(true);
  }

  /** Enter or a tap outside: the typed name is saved. A blur after the edit closed does nothing. */
  async function saveRename(refocus: boolean) {
    if (!renaming || saving || !app.backend || !course.data) return;
    if (draft.trim() === course.data.title) {
      await endRename(refocus);
      return;
    }
    renameError = titleError(draft, LIMITS.titleMax);
    if (renameError) return;
    saving = true;
    try {
      const applied = await app.backend.call('course.rename', {
        session: app.session,
        course: id,
        title: draft.trim(),
      });
      app.noteUndo(applied.undo);
      await endRename(refocus);
      await course.load();
    } catch (error) {
      renameError = errorText(error);
    } finally {
      saving = false;
    }
  }

  async function setPaper(patch: { pattern?: PaperPattern; format?: PaperFormat }) {
    if (!app.backend || !course.data) return;
    try {
      const applied = await app.backend.call('course.set_paper', {
        session: app.session,
        course: id,
        paper: { ...course.data.paper, ...patch },
      });
      app.noteUndo(applied.undo);
      await course.load();
    } catch (error) {
      toasts.show({ message: errorText(error), error: true });
    }
  }

  /** Ctrl+Z and Ctrl+Shift+Z inside the paper popover act on the course, as everywhere else. */
  function undoInPopover(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat) return;
    const action = shortcutAction(event, ctx);
    if (action?.id !== 'edit.undo' && action?.id !== 'edit.redo') return;
    event.preventDefault();
    event.stopPropagation();
    void action.run(ctx);
  }

  async function trash() {
    if (!app.backend || !course.data) return;
    const name = course.data.title;
    try {
      const course = id;
      const applied = await app.backend.call('course.trash', { session: app.session, course });
      const mark = app.journalMark;
      app.noteUndo(applied.undo);
      router.go({ name: 'library' });
      toasts.show({
        message: m.toast_course_trashed({ name }),
        action: {
          label: m.action_edit_undo(),
          run: () =>
            app
              .undoStep(mark, () => app.restore({ kind: 'course', course }))
              .catch((error: unknown) => {
                toasts.show({ message: errorText(error), error: true });
              }),
        },
      });
    } catch (error) {
      toasts.show({ message: errorText(error), error: true });
    }
  }

  onMount(() => {
    const load = () => {
      now = Date.now();
      void course.load();
    };
    // The topic also carries `readings_changed`, once per page that was read; nothing here
    // shows readings (#52).
    const stop = app.core.events([{ topic: 'course', course: id }], (event) => {
      if (event.type === 'course_changed') load();
    });
    load();
    const handlers = [
      // While renaming, Zurück cancels the edit first (spec: the system back cancels too).
      provide('nav.back', () => (renaming ? cancelRename() : router.back())),
      provide('course.rename.save', () => saveRename(true)),
      provide('more.open', () => {
        menuOpen = !menuOpen;
      }),
      provide('lecture.start', write),
      provide('lecture.continue', write),
      provide('lecture.new', () => takeNotes()),
      provide('course.rename', () => startRename()),
      provide('course.paper', () => {
        paperRect = ctx.width === 'compact' ? footBar?.getBoundingClientRect() : undefined;
        paperOpen = true;
      }),
      provide('course.trash', () => trash()),
      // ⋮ › PDF importieren… and Mod+O: the slides become the next lecture (pdf-import.md).
      provide('pdf.import', () => {
        menuOpen = false;
        void pdfImports.choose({ kind: 'course', course: id }, moreButton);
      }),
      ...pager.map((action) =>
        provide(action.id, () => {
          const step = action.id === 'lectures.older' ? PAGE_SIZE : -PAGE_SIZE;
          offset = Math.min(Math.max(0, offset + step), Math.max(0, lectures.length - 1));
          scrollTo({ top: 0 });
        }),
      ),
    ];
    // A PDF dropped here becomes the next lecture.
    const target: PdfTarget = { kind: 'course', course: id };
    if (!ctx.readOnly) pdfImports.target = target;
    return () => {
      stop();
      handlers.forEach((release) => release());
      screen.extras = {};
      if (pdfImports.target === target) pdfImports.target = undefined;
    };
  });

  const menuGroups = $derived([
    [actionById('lecture.new'), actionById('pdf.import')]
      .filter((a) => placeOf(a, ctx) === 'menu')
      .map((a) => menuItem(a, ctx, locale)),
    ['course.rename', 'course.paper'].map((a) => menuItem(actionById(a), ctx, locale)),
    // E1: the trash is reversible, so the entry keeps the normal text colour.
    [menuItem(actionById('course.trash'), ctx, locale)],
  ]);
</script>

<svelte:window
  bind:innerWidth
  onpointerdowncapture={inputOf}
  onkeydowncapture={() => (lastInput = 'keyboard')}
  onscroll={() => (scrolled = scrollY > 0)}
  onfocus={() => (now = Date.now())}
/>
<svelte:document onvisibilitychange={() => (now = Date.now())} />

<main
  class={['screen-page', 'course', { compact: ctx.width === 'compact', wide }]}
  aria-labelledby="{uid}-title"
>
  <header class={['screen-header', { scrolled }]}>
    <!-- A course that could not be opened keeps the ready header's ‹ as the way back; the H1
         says what failed and the frame offers Erneut versuchen. The main action and ⋮ stand
         there from the start, so nothing moves when the course arrives; pressed before that, they
         do their work as soon as it is there. A course that failed has neither. -->
    <!-- While renaming, ‹ cancels the edit first, as the system back and Esc do; its press keeps
         the field's focus, so the blur does not save on the way (fresh round, loop 2). -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <span class="back" onmousedown={keepField}>
      <IconButton
        label={labelOf(back, locale)}
        icon="chevron-left"
        shortcut={back.shortcut}
        action={back.id}
        place="header"
        onclick={() => void back.run(ctx)}
      />
    </span>
    <div class={['title-box', { renaming, invalid: renaming && renameError }]}>
      <!-- While renaming, the hidden H1 holds the draft and sizes the field, so a long name
           wraps to a second line like the title instead of being clipped, and the field is as
           wide as the name, not the whole header (fresh round, loop 2). The field's frame is the
           title's resting box, so the text sits centred with equal padding above and below. -->
      <div class="field">
        <div class="name" style:min-height={renaming && restHeight ? `${restHeight}px` : undefined}>
          <h1 id="{uid}-title" class:sizing={renaming} bind:this={heading}>
            {renaming
              ? draft || '\u00a0'
              : course.failed
                ? m.course_error_title()
                : (course.data?.title ?? '')}
          </h1>
          {#if renaming}
            <textarea
              bind:this={nameInput}
              bind:value={draft}
              class="title-input"
              rows="1"
              cols="1"
              enterkeyhint="done"
              data-place="header"
              aria-label={m.course_name_label()}
              aria-invalid={renameError ? 'true' : undefined}
              aria-describedby="{uid}-rename-help"
              oninput={() => {
                renameError = undefined;
                draft = draft.replace(/\s*\n\s*/g, ' ');
              }}
              onblur={() => void saveRename(false)}
              onkeydown={(event) => {
                if (event.key === 'Enter') {
                  event.preventDefault();
                  void saveRename(true);
                } else if (event.key === 'Escape') {
                  event.preventDefault();
                  event.stopPropagation();
                  cancelRename();
                }
              }}></textarea>
          {/if}
        </div>
        {#if renaming}
          <!-- The visible commit for touch and pen; its press keeps the field's focus. -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <span class="save" onmousedown={keepField}>
            <IconButton
              label={labelOf(save, locale)}
              icon="check"
              action={save.id}
              place="context"
              onclick={() => void save.run(ctx)}
            />
          </span>
        {/if}
      </div>
      {#if course.loading && course.slow}
        <span class="title-skeleton" aria-hidden="true"></span>
      {/if}
    </div>
    {#if placeOf(main, ctx) === 'header' && !course.failed}
      <Button
        variant="primary"
        data-action={main.id}
        data-place="header"
        aria-busy={starting || waiting}
        aria-keyshortcuts="N"
        onclick={() => void main.run(ctx)}
      >
        <Icon name="notebook-pen" />{labelOf(main, locale)}
      </Button>
    {/if}
    <!-- Phones: the foot bar sits in the header's DOM between the name and ⋮, so Tab reaches
         the main action before ⋮ and the rows (spec AC6); CSS pins it to the foot. -->
    {#if placeOf(main, ctx) === 'content' && ctx.width === 'compact' && !course.failed}
      <div class="thumb" data-bottom-bar bind:this={footBar}>
        <Button
          variant="primary"
          data-action={main.id}
          data-place="content"
          aria-busy={starting || waiting}
          onclick={() => void main.run(ctx)}
        >
          <Icon name="notebook-pen" />{labelOf(main, locale)}
        </Button>
      </div>
    {/if}
    {#if !course.failed}
      <IconButton
        bind:ref={moreButton}
        label={labelOf(more, locale)}
        icon="ellipsis-vertical"
        action={more.id}
        place="header"
        haspopup="menu"
        expanded={menuOpen}
        onclick={() => void more.run(ctx)}
      />
    {/if}
  </header>

  {#if course.failed}
    <!-- page.error: no frame. The H1 says what failed, the line under it what is safe, and
         Erneut versuchen sits on the same edge. -->
    <div class="failed" role="alert" data-place="content">
      <p>{m.course_load_error()}</p>
      <Button variant="primary" onclick={() => void course.load()}>
        {m.action_retry()}
      </Button>
    </div>
  {:else}
    <!-- The line under the name: how many lectures the course holds, or the rename hint or
         error. With touch or pen the rename has no hint: the line keeps the count. It is a live
         region, so a refused name is read out. -->
    <p class="meta" id="{uid}-rename-help" class:error={renameError} aria-live="polite">
      {#if renaming && (renameError || keyboardHint)}
        {renameError ?? m.course_rename_hint()}
      {:else if course.loading && course.slow}
        <span class="meta-skeleton" aria-hidden="true"></span>
      {:else if lectures.length > 0}
        <!-- An empty course has no count: the text below says "Noch keine Vorlesung". -->
        {m.course_count_lectures({ count: lectures.length })}
      {/if}
    </p>
  {/if}

  {#if course.failed}
    <!-- Nothing below the message. -->
  {:else if course.loading}
    {#if course.slow}
      <h2 class="visually-hidden" id="{uid}-lectures">{m.course_lectures_title()}</h2>
      <CourseTiles
        courseId={id}
        lectures={[]}
        newestRow
        {columns}
        {locale}
        labelledby="{uid}-lectures"
      />
    {/if}
  {:else if course.data}
    <!-- The line above already counts the lectures; the heading is for screen readers only
         (ui-ux-behaves copy-check: no stuttering). -->
    <h2 class="visually-hidden" id="{uid}-lectures">{m.course_lectures_title()}</h2>
    {#if lectures.length === 0}
      <div class="empty">
        <h3>{m.course_empty_title()}</h3>
        <p>{m.course_empty_body()}</p>
      </div>
    {:else}
      <CourseTiles
        courseId={id}
        course={course.data}
        lectures={shownLectures}
        newestRow={offset === 0}
        {columns}
        {locale}
        labelledby="{uid}-lectures"
      />
      {#if lectures.length > PAGE_SIZE}
        <!-- table.scale (E3): the newest 50, a range line and the two page buttons. -->
        <div class="pager" data-place="content">
          <p class="range">
            {m.course_lectures_range({
              from: offset + 1,
              to: Math.min(offset + PAGE_SIZE, lectures.length),
              total: lectures.length,
            })}
          </p>
          {#each pager as action (action.id)}
            <Button
              variant="secondary"
              data-action={action.id}
              disabled={action.id === 'lectures.newer'
                ? offset === 0
                : offset + PAGE_SIZE >= lectures.length}
              onclick={() => void action.run(ctx)}
            >
              {labelOf(action, locale)}
            </Button>
          {/each}
        </div>
      {/if}
    {/if}
  {/if}
</main>

{#if menuOpen && course.data}
  <Menu
    anchor={moreButton}
    label={labelOf(more, locale)}
    groups={menuGroups}
    onclose={() => (menuOpen = false)}
  />
{/if}

{#if paperOpen && course.data}
  <Popover
    anchor={moreButton}
    rect={paperRect}
    placement={paperRect ? { side: 'above', align: 'end' } : undefined}
    label={m.paper_title()}
    onclose={() => (paperOpen = false)}
  >
    <!-- An open dialog owns the keyboard (App.svelte), so the popover passes Rückgängig and
         Wiederholen on to the window's journal itself (spec AC4). -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="paper" onkeydown={undoInPopover}>
      <Segmented
        label={m.paper_pattern()}
        options={patterns}
        value={course.data.paper.pattern}
        onchange={(pattern) => void setPaper({ pattern })}
      />
      <Segmented
        label={m.paper_format()}
        options={formats}
        value={course.data.paper.format}
        onchange={(format) => void setPaper({ format })}
      />
      <p class="hint">{m.paper_hint()}</p>
    </div>
  </Popover>
{/if}

<style>
  /* One left edge for the name, the count, the grid, the empty and the error state: the H1's
     offset after ‹ (half of ‹'s hit area plus half its icon, then the header gap). ‹ alone
     stands out to the left. */
  .course {
    --title-edge: calc((var(--size-target) + var(--size-icon)) / 2 + var(--space-8));
    --grid-edge: var(--title-edge);
    --name-type: var(--type-h1);
    --name-line: var(--type-h1-line);
  }

  /* Phones: the name at H2 size, and the grid, its caption and the empty state start on the
     screen margin (‹'s icon edge), so the sheets get the width the H1's indent took (fresh
     round, loop 1). The count stays under the name. */
  .course.compact {
    --grid-edge: 0px;
    --name-type: var(--type-h2);
    --name-line: var(--type-h2-line);
  }

  .course h1 {
    font: var(--name-type);
  }

  /* Wide screens: a wider page with five columns (spec, Anatomy). */
  .course.wide {
    max-width: calc(var(--page-max) * 1.5);
  }

  /* Medium and expanded: the header stays at the top while the sheets scroll under it, so
     Mitschreiben and ⋮ are always in reach. Phones have Mitschreiben at the foot. */
  .course:not(.compact) .screen-header {
    position: sticky;
    z-index: var(--z-sticky);
    top: 0;
    border-bottom: 1px solid transparent;
    background: var(--bg);
  }

  /* While the sheets scroll under it, a hairline gives the header its edge, so a cut caption
     reads as passing under it (fresh round, loop 2). Only the colour changes: nothing moves. */
  .course:not(.compact) .screen-header.scrolled {
    border-bottom-color: var(--border);
  }

  /* A focused sheet scrolls clear of the sticky header (WCAG 2.4.11). */
  :global(html:has(.course:not(.compact))) {
    scroll-padding-top: calc(var(--bar-top) + var(--space-24));
  }

  /* page.error: the line that says what is safe, then Erneut versuchen, on the title's edge. */
  .failed {
    display: grid;
    justify-items: start;
    gap: var(--space-16);
    margin-top: var(--space-4);
    margin-inline-start: var(--title-edge);
  }

  .failed p {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  /* Name and field share one box, so entering the edit moves nothing (vectorlab surfaces). */
  .title-box {
    display: grid;
    flex: 1;
    align-items: center;
    min-width: 0;
    min-height: var(--size-target);
  }

  .title-box > *,
  .name > * {
    grid-area: 1 / 1;
  }

  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: center;
    min-width: 0;
  }

  .name {
    display: grid;
    min-width: 0;
  }

  /* ✓ at the field's end, its hit area inside the frame. */
  .save {
    display: flex;
    grid-area: 1 / 2;
  }

  /* While renaming, the H1 stays a heading (axe page-has-heading-one) but only sizes the box;
     the field on top shows the text. */
  .sizing {
    color: transparent;
  }

  /* While renaming, the title's resting box becomes the field: same top, same height as
     Mitschreiben (--size-target), the text centred in it with equal padding above and below.
     It reaches --space-8 before the name, so the text does not move, and ends --space-8 before
     Mitschreiben and ⋮, so its outline stays clear of them. */
  /* The frame is as wide as the name plus ✓ (at least --space-64 × 3 for a short or empty
     name), never the whole header: Mitschreiben and ⋮ keep their place (fresh round, loop 2). */
  .renaming .field {
    grid-template-columns: minmax(0, 1fr) auto;
    justify-self: start;
    min-width: min(100%, calc(var(--space-64) * 3));
    margin-inline: calc(var(--space-8) * -1) var(--space-8);
    border-radius: var(--radius-control);
    padding-inline: var(--space-8) 0;
    background: var(--surface-raised);
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--focus-offset);
  }

  .invalid .field {
    outline-color: var(--danger);
  }

  /* On a phone ✓ takes the place of ⋮ while renaming, so the name keeps its width and does not
     break into a second line (round of 23 December 2026, loop 2: the page moved by 8 px). */
  @media (max-width: 599px) {
    .screen-header:has(.renaming) > :global(:has(> [data-action='more.open'])) {
      display: none;
    }

    .renaming .field {
      margin-inline-end: 0;
    }
  }

  /* The field's text is exactly as tall as the hidden H1 (one or more lines); the box around it
     draws the frame and the focus outline. Its hit area reaches a full target: padding above and
     below, taken back by a negative margin, so the box and the layout do not move (48 px with
     touch or pen, 40 px with a mouse only). */
  .title-input {
    --reach: max(0px, calc((var(--size-target) - var(--name-line)) / 2));
    width: 100%;
    min-width: 0;
    margin: calc(var(--reach) * -1) 0;
    border: 0;
    padding: var(--reach) 0;
    background: transparent;
    color: var(--text);
    font: var(--name-type);
    overflow: hidden;
    overflow-wrap: anywhere;
    resize: none;
  }

  .title-input:focus-visible {
    outline: none;
  }

  /* The count starts on the H1's left edge (after ‹ and the header gap), close under it: the
     name's box is a full target high, so the line needs no gap of its own. */
  .meta {
    display: flow-root;
    min-height: var(--type-secondary-line);
    margin-bottom: var(--space-16);
    margin-inline-start: var(--title-edge);
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  /* Header skeleton while the course loads (spec: page.loading), static like the rows. */
  .title-skeleton,
  .meta-skeleton {
    display: block;
    border-radius: var(--space-4);
    background: var(--skeleton);
  }

  /* As long as a name and its count are, also on a wide screen. */
  .title-skeleton {
    width: min(60%, calc(var(--space-64) * 4));
    height: var(--space-24);
  }

  .meta-skeleton {
    width: calc(var(--space-64) * 1.5);
    height: var(--space-12);
    margin-block: calc((var(--type-secondary-line) - var(--space-12)) / 2);
  }

  .meta.error {
    color: var(--danger);
  }

  /* table.empty: in place of the newest row, on the grid's left edge. */
  .empty {
    display: grid;
    gap: var(--space-4);
    margin-inline-start: var(--grid-edge);
  }

  .empty h3 {
    color: var(--text);
    font: var(--type-label);
  }

  .empty p {
    color: var(--text-muted);
    font: var(--type-secondary);
    text-wrap: pretty;
  }

  /* table.scale: the range line and the two page buttons under the grid. */
  .pager {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-8) var(--space-16);
    margin-top: var(--space-32);
    margin-inline-start: var(--grid-edge);
  }

  .range {
    flex: 1;
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .paper {
    display: grid;
    gap: var(--space-16);
    max-width: calc(var(--space-64) * 6);
  }

  /* Both groups fill the popover's width, so Muster and Format line up, and the four Muster
     segments keep one row on a 360 px phone (each segment still grows to fill its share). */
  .paper :global(.track) {
    display: flex;
  }

  .paper :global(.segment) {
    padding-inline: var(--space-8);
  }

  /* No single word on the last line ("… where it / is." at 412 in English). */
  .hint {
    color: var(--text-muted);
    font: var(--type-secondary);
    text-wrap: pretty;
  }

  /* Phones: Mitschreiben at the foot of the screen, full width, in thumb reach. */
  .compact {
    padding-bottom: calc(var(--bar-bottom) + var(--space-24));
  }

  /* Above the sheets, which scroll under it. */
  .thumb {
    position: fixed;
    z-index: var(--z-sticky);
    right: 0;
    bottom: 0;
    left: 0;
    display: grid;
    padding: var(--space-8) max(var(--space-page), env(safe-area-inset-right))
      max(var(--space-8), env(safe-area-inset-bottom))
      max(var(--space-page), env(safe-area-inset-left));
    background: var(--bg);
  }
</style>
