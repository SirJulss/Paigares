<!--
  The PDF import's card (docs/screens/pdf-import.md, "Anatomy of the surfaces"): the progress
  card, in its place the error card, and for a drop in the Bibliothek the course chooser. At the
  bottom end on medium and expanded widths, 360 px wide at most; full width above the bottom
  edge (and the editor's bar) on phones. The page behind stays usable. It changes only with the
  pen up: the controller writes its state at the lift (lib/pdf-import.svelte.ts).
  A screen reader hears the progress at most once every 10 pages, and each error with its
  heading.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { formatNumber } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { pdfImports, type PdfFailure } from '../lib/pdf-import.svelte';
  import Button from './Button.svelte';

  let { locale }: { locale: Locale } = $props();

  const card = $derived(pdfImports.card);
  let active = $state(0);
  let list: HTMLUListElement | undefined = $state();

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

  // The chooser: the first row is active and the list has focus, so Enter picks it.
  $effect(() => {
    if (card?.kind === 'choosing' && list) {
      active = 0;
      list.focus();
    }
  });

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      if (card?.kind === 'failed') pdfImports.dismiss();
      else pdfImports.cancel();
    }
  }

  function chooserKey(event: KeyboardEvent) {
    if (card?.kind !== 'choosing') return;
    const last = card.courses.length - 1;
    if (event.key === 'ArrowDown') active = Math.min(last, active + 1);
    else if (event.key === 'ArrowUp') active = Math.max(0, active - 1);
    else if (event.key === 'Home') active = 0;
    else if (event.key === 'End') active = last;
    else if (event.key === 'Enter' || event.key === ' ') {
      pdfImports.pick(card.courses[active]?.id);
    } else return;
    event.preventDefault();
  }
</script>

{#if card}
  <!-- Esc on the card closes it; its buttons are the controls. -->
  <div
    class={['card', card.kind]}
    onkeydown={keydown}
    role={card.kind === 'failed' ? 'alert' : 'group'}
    aria-label={m.pdf_import_label()}
  >
    {#if card.kind === 'reading'}
      <p class="name">{middle(card.name)}</p>
      <p class="line" aria-hidden="true">
        {card.total === undefined
          ? m.pdf_opening()
          : m.pdf_progress({ done: card.done, total: card.total })}
      </p>
      <span class="visually-hidden" role="status">{spoken}</span>
      <div class="track" aria-hidden="true">
        <div class="fill" style:transform="scaleX({card.total ? card.done / card.total : 0})"></div>
      </div>
      <div class="buttons">
        <Button
          variant="ghost"
          data-action="pdf.cancel"
          data-place="context"
          onclick={() => pdfImports.cancel()}
        >
          {labelOf(actionById('pdf.cancel'), locale)}
        </Button>
      </div>
    {:else if card.kind === 'failed'}
      {@const text = lines(card.failure)}
      <p class="heading">{text.heading}</p>
      {#each text.body as line (line)}<p class="line">{line}</p>{/each}
      <div class="buttons">
        {#if card.retry}
          <Button
            variant="secondary"
            data-action="pdf.retry"
            data-place="context"
            onclick={() => pdfImports.retry()}
          >
            {labelOf(actionById('pdf.retry'), locale)}
          </Button>
        {/if}
        <Button
          variant="ghost"
          data-action="pdf.dismiss"
          data-place="context"
          onclick={() => pdfImports.dismiss()}
        >
          {labelOf(actionById('pdf.dismiss'), locale)}
        </Button>
      </div>
    {:else}
      <p class="heading" id="pdf-choose-title">{m.pdf_choose_course_title()}</p>
      <p class="line">
        {m.pdf_choose_course_file({ name: middle(card.name, 28), pages: card.pages })}
      </p>
      <ul
        bind:this={list}
        class="courses"
        role="listbox"
        tabindex="0"
        aria-labelledby="pdf-choose-title"
        aria-activedescendant="pdf-choose-{active}"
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
            onclick={() => pdfImports.pick(course.id)}
          >
            {course.title}
          </li>
        {/each}
      </ul>
      <div class="buttons">
        <Button
          variant="ghost"
          data-action="pdf.cancel"
          data-place="context"
          onclick={() => pdfImports.cancel()}
        >
          {labelOf(actionById('pdf.cancel'), locale)}
        </Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .card {
    position: fixed;
    right: max(var(--space-16), env(safe-area-inset-right));
    bottom: calc(var(--space-16) + env(safe-area-inset-bottom));
    z-index: var(--z-toast);
    display: grid;
    gap: var(--space-4);
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-48) * 7.5));
    border: 1px solid var(--border);
    /* On a dark theme the edge is the strong border, as on every floating surface (Floating). */
    border-color: light-dark(var(--border), var(--border-strong));
    border-radius: var(--radius-float);
    padding: var(--space-12) var(--space-16) var(--space-8);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-2);
  }

  /* The dark themes' top highlight on its own layer: light themes set --edge-highlight to none,
     dark themes --shadow-2, and none cannot stand in a shadow list (elevation.test.ts). */
  .card::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  /* Phones: full width just above the bottom bar of the editor (and Kurs's foot action), in
     thumb reach, clear of the bar. */
  @media (max-width: 599px), (max-height: 479px) {
    .card {
      left: var(--space-16);
      right: var(--space-16);
      width: auto;
    }

    :global(body:has([data-bottom-bar])) .card {
      bottom: calc(var(--bar-bottom) + var(--space-8) + env(safe-area-inset-bottom));
    }
  }

  .name,
  .heading {
    overflow: hidden;
    font: var(--type-label);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .failed .heading {
    white-space: normal;
  }

  .line {
    color: var(--text-muted);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  .track {
    height: var(--space-4);
    margin-top: var(--space-8);
    border-radius: var(--radius-round);
    background: var(--border);
    overflow: hidden;
  }

  .fill {
    height: 100%;
    background: var(--accent);
    transform-origin: 0 50%;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-8);
    margin-top: var(--space-4);
  }

  .courses {
    max-height: calc(var(--row-one-line) * 5);
    margin: var(--space-8) calc(var(--space-16) * -1) 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    border-block: 1px solid var(--border);
  }

  .courses:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(var(--focus-width) * -1);
  }

  .courses li {
    display: flex;
    align-items: center;
    min-height: var(--row-one-line);
    padding: 0 var(--space-16);
    font: var(--type-body);
    cursor: pointer;
  }

  .courses li + li {
    border-top: 1px solid var(--border);
  }

  .courses li.active {
    background: var(--accent-soft);
    color: var(--accent);
  }

  @media (hover: hover) and (pointer: fine) {
    .courses li:not(.active):hover {
      background: var(--hover-overlay);
    }
  }
</style>
