<!--
  The PDF import's card (docs/screens/pdf-import.md, "Anatomy of the surfaces"): the progress
  card and in its place the error card (StatusCard, the same as the export's), and for a drop in
  the Bibliothek the course chooser. The page behind the cards stays usable; the chooser is a
  question and dims it, since its rows are the names that lie behind it. All change only with the pen
  up: the controller writes its state at the lift (lib/pdf-import.svelte.ts).
  A screen reader hears the progress at most once every 10 pages, and each error with its
  heading.
-->
<script lang="ts">
  import type { DocId } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { tick } from 'svelte';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { formatNumber } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { pdfImports, type PdfFailure } from '../lib/pdf-import.svelte';
  import { hashOf } from '../lib/router.svelte';
  import Button from './Button.svelte';
  import StatusCard from './StatusCard.svelte';

  let { locale }: { locale: Locale } = $props();

  const card = $derived(pdfImports.card);
  const choosing = $derived(card?.kind === 'choosing');
  /** The course the arrow keys stand on; none until a key is pressed, so none looks chosen. */
  let active: number | undefined = $state();
  let list: HTMLUListElement | undefined = $state();
  let dialog: HTMLDialogElement | undefined = $state();
  /** The course picked last: its row in the Bibliothek is where the work goes on. */
  let picked: DocId | undefined;

  /** "Folien_Vorlesung_3_Automaten.pdf" → "Folien_Vorles…aten.pdf": the end stays. */
  function middle(name: string, max = 36): string {
    if (name.length <= max) return name;
    const tail = Math.ceil((max - 1) / 2);
    return `${name.slice(0, max - 1 - tail)}…${name.slice(-tail)}`;
  }

  function megabytes(bytes: number): string {
    return `${formatNumber(bytes / (1024 * 1024), locale, 0)} MB`;
  }

  /** Heading and the lines under it, for each failure. */
  function lines(failure: PdfFailure): { heading: string; body: string[] } {
    switch (failure.kind) {
      case 'multiple':
        return { heading: m.error_pdf_multiple(), body: [] };
      case 'not_pdf':
        return { heading: m.error_pdf_not_pdf(), body: [m.error_pdf_not_pdf_body()] };
      case 'too_large_size':
        return {
          heading: m.error_pdf_too_large(),
          body: [
            m.error_pdf_too_large_size({
              size: megabytes(failure.size),
              limit: megabytes(failure.limit),
            }),
            m.error_pdf_too_large_way(),
          ],
        };
      case 'too_large_pages':
        return {
          heading: m.error_pdf_too_large(),
          body: [
            m.error_pdf_too_large_pages({
              pages: formatNumber(failure.pages, locale, 0),
              limit: formatNumber(failure.limit, locale, 0),
            }),
            m.error_pdf_too_large_way(),
          ],
        };
      case 'encrypted':
        return { heading: m.error_pdf_encrypted(), body: [m.error_pdf_encrypted_way()] };
      case 'save':
        return { heading: m.error_pdf_save(), body: [m.error_pdf_save_way()] };
      case 'expired':
        return { heading: m.error_pdf_expired(), body: [m.error_pdf_expired_way()] };
      case 'failed':
        return { heading: m.error_generic(), body: [m.error_pdf_busy_way()] };
      case 'no_course':
        return { heading: m.error_pdf_no_course(), body: [] };
      case 'busy':
        return { heading: m.error_pdf_busy(), body: [m.error_pdf_busy_way()] };
      case 'unreadable':
        return { heading: m.error_pdf_unreadable(), body: [m.error_pdf_unreadable_way()] };
    }
  }

  /** The progress a screen reader hears: every 10 pages and the last one. */
  const spoken = $derived.by(() => {
    if (card?.kind !== 'reading') return '';
    if (card.total === undefined) return m.pdf_opening();
    const step = card.done === card.total ? card.done : Math.floor(card.done / 10) * 10;
    return m.pdf_progress({ done: step, total: card.total });
  });

  // The chooser takes the focus, so the arrow keys work at once. When it goes, so would the
  // focus (code review of 23 December 2026: it fell to the document after Enter): it moves to the
  // picked course in the Bibliothek, or back to where it was.
  $effect(() => {
    if (!choosing) return;
    const before = document.activeElement as HTMLElement | null;
    active = undefined;
    picked = undefined;
    dialog?.showModal();
    list?.focus();
    return () => {
      const row = picked
        ? document.querySelector<HTMLElement>(
            `a[href="${hashOf({ name: 'course', course: picked })}"]`,
          )
        : null;
      void tick().then(() => {
        const at = document.activeElement;
        if (!at || at === document.body) (row ?? before)?.focus();
      });
    };
  });

  function pick(course: DocId | undefined) {
    if (course === undefined) return;
    picked = course;
    pdfImports.pick(course);
  }

  /** Steps to a course and brings it into view. */
  async function step(to: number) {
    active = to;
    await tick();
    document.getElementById(`pdf-choose-${to}`)?.scrollIntoView({ block: 'nearest' });
  }

  function chooserKey(event: KeyboardEvent) {
    if (card?.kind !== 'choosing') return;
    const last = card.courses.length - 1;
    if (event.key === 'ArrowDown') void step(active === undefined ? 0 : Math.min(last, active + 1));
    else if (event.key === 'ArrowUp') {
      void step(active === undefined ? last : Math.max(0, active - 1));
    } else if (event.key === 'Home') void step(0);
    else if (event.key === 'End') void step(last);
    else if (event.key === 'Enter' || event.key === ' ') {
      if (active !== undefined) pick(card.courses[active]?.id);
    } else return;
    event.preventDefault();
  }
</script>

{#snippet cancel()}
  <Button
    variant="ghost"
    data-action="pdf.cancel"
    data-place="context"
    onclick={() => pdfImports.cancel()}
  >
    {labelOf(actionById('pdf.cancel'), locale)}
  </Button>
{/snippet}

{#snippet again()}
  <Button
    variant="secondary"
    data-action="pdf.retry"
    data-place="context"
    onclick={() => pdfImports.retry()}
  >
    {labelOf(actionById('pdf.retry'), locale)}
  </Button>
{/snippet}

{#snippet other()}
  <Button
    variant="secondary"
    data-action="pdf.other"
    data-place="context"
    onclick={() => pdfImports.other()}
  >
    {labelOf(actionById('pdf.other'), locale)}
  </Button>
{/snippet}

{#if card?.kind === 'reading'}
  <StatusCard
    label={m.pdf_import_label()}
    title={middle(card.name, 28)}
    lines={[
      card.total === undefined
        ? m.pdf_opening()
        : m.pdf_progress({ done: card.done, total: card.total }),
    ]}
    progress={{ part: card.total ? card.done / card.total : 0, spoken }}
    onescape={() => pdfImports.cancel()}
    buttons={cancel}
  />
{:else if card?.kind === 'failed'}
  {@const text = lines(card.failure)}
  <StatusCard
    label={m.pdf_import_label()}
    title={text.heading}
    lines={text.body}
    close={{ action: 'pdf.dismiss', run: () => pdfImports.dismiss() }}
    onescape={() => pdfImports.dismiss()}
    buttons={card.way === 'retry' ? again : card.way === 'other' ? other : undefined}
  />
{:else if card?.kind === 'choosing'}
  <!-- A question, so it stands where one looks: in the middle of the window, on a phone above the
       foot. The library lies dimmed behind it: its rows are the same names, and a press beside
       the card opened a course (round of 23 December 2026, loop 2). -->
  <dialog
    bind:this={dialog}
    class="chooser"
    aria-labelledby="pdf-choose-title"
    aria-describedby="pdf-choose-file"
    oncancel={(event) => {
      event.preventDefault();
      pdfImports.cancel();
    }}
  >
    <p class="heading" id="pdf-choose-title">{m.pdf_choose_course_title()}</p>
    <p class="line" id="pdf-choose-file">
      {m.pdf_choose_course_file({ name: middle(card.name, 28), pages: card.pages })}
    </p>
    <ul
      bind:this={list}
      class="courses"
      role="listbox"
      tabindex="0"
      aria-labelledby="pdf-choose-title"
      aria-activedescendant={active === undefined ? undefined : `pdf-choose-${active}`}
      onkeydown={chooserKey}
    >
      {#each card.courses as course, i (course.id)}
        <!-- The listbox takes the keys; a click on a row picks it. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="pdf-choose-{i}"
          role="option"
          aria-selected={i === active}
          class={{ active: i === active }}
          data-place="row"
          onclick={() => pick(course.id)}
        >
          {course.title}
        </li>
      {/each}
    </ul>
    <div class="buttons">{@render cancel()}</div>
  </dialog>
{/if}

<style>
  .chooser {
    width: calc(var(--space-64) * 7);
    max-width: calc(100vw - 2 * var(--space-16));
    max-height: none;
    margin: auto;
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    padding: var(--space-16) var(--space-16) var(--space-8);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-3);
    pointer-events: auto;
    /* What stands around the list: the card's own lines and buttons, and the window's margins. */
    --around: calc(var(--space-64) * 3 + var(--space-24) * 2);
  }

  .chooser[open] {
    display: grid;
    gap: var(--space-4);
  }

  .chooser::backdrop {
    background: var(--scrim);
  }

  /* The dark themes' top highlight on its own layer (elevation.test.ts). */
  .chooser::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  @media (max-width: 599px) {
    .chooser {
      width: auto;
      margin: auto var(--space-16) calc(var(--space-16) + env(safe-area-inset-bottom));
    }
  }

  .heading {
    font: var(--type-h3);
  }

  .line {
    color: var(--text-muted);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-4);
  }

  /* Abbrechen has no frame, so its text ends where the lines above it do. */
  .buttons > :global(.ghost:last-child) {
    margin-inline-end: calc(var(--space-8) * -1);
    padding-inline: var(--space-8);
  }

  /* The list grows until all courses fit. Where the window is too low it scrolls, and its height is
     so many whole rows and a half: the cut row says that more follow. */
  .courses {
    --room: calc(100dvh - var(--around));

    max-height: var(--room);
    max-height: calc(
      round(down, var(--room) - var(--row-one-line) / 2, var(--row-one-line)) +
        var(--row-one-line) / 2
    );
    margin: var(--space-8) calc(var(--space-16) * -1) 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    border-block: 1px solid var(--border);
  }

  /* The row the keys stand on carries the focus ring; the list has no frame of its own. */
  .courses:focus {
    outline: none;
  }

  .courses li {
    display: flex;
    align-items: center;
    min-height: var(--row-one-line);
    padding: var(--space-8) var(--space-16);
    font: var(--type-body);
    cursor: pointer;
  }

  .courses li + li {
    border-top: 1px solid var(--border);
  }

  .courses:focus li.active {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(var(--focus-width) * -1);
  }

  @media (hover: hover) and (pointer: fine) {
    .courses li:hover {
      background: var(--hover-overlay);
    }
  }

  .courses li:active {
    background: var(--pressed-overlay);
  }
</style>
