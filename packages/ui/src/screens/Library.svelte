<!--
  Bibliothek (docs/screens/library.md). Pattern 1, List / Index, with exception E3 of
  .ux-profile.md: a count line, no pagination below 50 rows. The rows sit in the L1 list frame;
  the first start is the empty state inside the same frame. Kurs anlegen is an inline form
  (one field). ⋮ holds Kurs anlegen (once courses exist), Papierkorb and Einstellungen.
  Behaves: table.loading (skeleton after 100 ms), table.empty, table.ready, table.loadError.
-->
<script lang="ts">
  import type { Library } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf, menuItem } from '../actions/run';
  import { placeOf, type ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import CourseCreateForm from '../components/CourseCreateForm.svelte';
  import Icon from '../components/Icon.svelte';
  import IconButton from '../components/IconButton.svelte';
  import Menu from '../components/Menu.svelte';
  import { app } from '../lib/app.svelte';
  import { formatDate } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { pdfImports, type PdfTarget } from '../lib/pdf-import.svelte';
  import { Resource } from '../lib/resource.svelte';
  import { hashOf, router } from '../lib/router.svelte';
  import { screen } from '../lib/screen.svelte';

  let { ctx, locale }: { ctx: ActionContext; locale: Locale } = $props();

  const library = new Resource<Library>(() => app.core.call('library.list', {}));
  const courses = $derived(library.data?.courses ?? []);
  const empty = $derived(library.data !== undefined && courses.length === 0);

  let creating = $state(false);
  let menuOpen = $state(false);
  let moreButton: HTMLButtonElement | undefined = $state();
  let createButton: HTMLButtonElement | undefined = $state();

  /** Esc or Abbrechen in the form: focus goes back to what opened it (vectorlab keyboard):
   *  Kurs anlegen at the first start, else ⋮, whose menu held Kurs anlegen. */
  async function cancelCreate() {
    creating = false;
    await tick();
    (empty ? createButton : moreButton)?.focus();
  }

  const more = actionById('more.open');
  const create = actionById('course.create');

  $effect(() => {
    screen.extras = { empty };
  });

  onMount(() => {
    const stop = app.core.events([{ topic: 'library' }], () => void library.load());
    void library.load();
    const handlers = [
      provide('more.open', () => {
        menuOpen = !menuOpen;
      }),
      provide('course.create', () => {
        creating = true;
      }),
      provide('trash.open', () => router.go({ name: 'trash' })),
      provide('app.settings', () => router.go({ name: 'settings' })),
    ];
    // A PDF dropped here asks for its course first (pdf-import.md).
    const target: PdfTarget = { kind: 'library' };
    if (!ctx.readOnly) pdfImports.target = target;
    return () => {
      stop();
      handlers.forEach((release) => release());
      screen.extras = {};
      if (pdfImports.target === target) pdfImports.target = undefined;
    };
  });

  const menuGroups = $derived([
    [create].filter((a) => placeOf(a, ctx) === 'menu').map((a) => menuItem(a, ctx, locale)),
    ['trash.open', 'app.settings'].map((id) => menuItem(actionById(id), ctx, locale)),
  ]);
</script>

<main class="screen-page library" aria-labelledby="library-title">
  <header class="screen-header">
    <h1 id="library-title">{m.library_title()}</h1>
    {#if placeOf(more, ctx) === 'header'}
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

  {#if library.failed}
    <section class="screen-frame anchored" aria-labelledby="library-error">
      <div class="screen-message" role="alert" data-place="content">
        <div class="copy">
          <h2 id="library-error">{m.library_error_title()}</h2>
          <p>{m.library_load_error()}</p>
        </div>
        <div class="foot" data-bottom-bar>
          <Button variant="primary" onclick={() => void library.load()}>
            {m.action_retry()}
          </Button>
        </div>
      </div>
    </section>
  {:else if library.loading}
    <!-- The count line's place is kept and the skeleton rows have the rows' height and dividers,
         so the list does not move when it arrives. -->
    <p class="screen-count" aria-hidden="true">&nbsp;</p>
    <section class="screen-frame list" aria-busy="true" aria-label={m.library_list_label()}>
      {#if library.slow}
        <ul aria-hidden="true">
          {#each [0, 1, 2] as i (i)}<li>
              <div class="screen-skeleton"><span></span><span></span></div>
            </li>{/each}
        </ul>
      {/if}
    </section>
  {:else if empty}
    {#if creating}
      <!-- The same form as from ⋮: the field takes the place of the message (the label says
           what to type), the same inset, the buttons in the same place. -->
      <section class="screen-frame anchored empty" aria-label={labelOf(create, locale)}>
        <div class="create-row">
          <CourseCreateForm oncancel={() => void cancelCreate()} />
        </div>
      </section>
    {:else}
      <section class="screen-frame anchored empty" aria-labelledby="library-empty-title">
        <div class="screen-message">
          <div class="copy">
            <h2 id="library-empty-title">{m.library_empty_title()}</h2>
            <p>
              <span class="line">{m.library_empty_body()}</span>
              <span class="line">{m.library_empty_local()}</span>
            </p>
          </div>
          {#if placeOf(create, ctx) === 'content'}
            <div class="foot" data-bottom-bar>
              <Button
                bind:ref={createButton}
                variant="primary"
                data-action={create.id}
                data-place="content"
                onclick={() => void create.run(ctx)}
              >
                {labelOf(create, locale)}
              </Button>
            </div>
          {/if}
        </div>
      </section>
    {/if}
  {:else}
    <!-- Kurs anlegen from ⋮: its own frame above the count line, so "7 Kurse" stays next to its
         list. On a phone the field sits under the title and the buttons at the foot, as at the
         first start, with the count line and the list between them. -->
    {#if creating}
      <section class="screen-frame anchored creating" aria-label={labelOf(create, locale)}>
        <div class="create-row">
          <CourseCreateForm oncancel={() => void cancelCreate()} />
        </div>
      </section>
    {/if}
    <p class="screen-count" aria-live="polite">{m.library_count({ count: courses.length })}</p>
    <section class="screen-frame list" aria-label={m.library_list_label()}>
      <ul>
        {#each courses as course (course.id)}
          <li>
            <a
              class="screen-row"
              href={hashOf({ name: 'course', course: course.id })}
              data-place="row"
            >
              <span class="lines">
                <span class="name">{course.title}</span>
                <span class="meta">
                  {m.course_meta({
                    count: course.lectures,
                    date: formatDate(course.updated_at, locale),
                  })}
                </span>
              </span>
              <span class="chevron"><Icon name="chevron-right" /></span>
            </a>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</main>

{#if menuOpen}
  <Menu
    anchor={moreButton}
    label={labelOf(more, locale)}
    groups={menuGroups}
    onclose={() => (menuOpen = false)}
  />
{/if}

<style>
  .line {
    display: block;
    text-wrap: balance;
  }

  .foot {
    margin-top: var(--space-24);
  }

  /* One text inset for the whole frame: the rows, the empty and error messages and the form all
     start 16 px inside it, so the text edge does not jump between states. */
  .screen-message {
    padding: var(--space-16);
  }

  /* The date in the meta line reads as prose: proportional figures (the UI font's default
     figures are tabular). Its slashed zero is the font's only zero (.ux-profile.md, E7). */
  .screen-row .meta {
    font-variant-numeric: proportional-nums;
  }

  /* One resting affordance per row: the chevron (page-patterns, List). The course name is a
     title, so it takes the text colour instead of the link colour. Scoped to the Library while
     the Kurs and Papierkorb rounds run; base.css keeps the shared default. */
  .screen-row .name {
    color: var(--text);
  }

  /* Kurs anlegen, at the first start and from ⋮: the same form with the rows' inset, the field
     as wide as the frame allows, the buttons under it. */
  .create-row {
    padding: var(--space-16);
  }

  /* From ⋮ the form's frame sits above the count line, at the same distance from the header as
     at the first start, so the form has one top offset on both paths (the frame's 8 px). */

  /* Skeleton rows have the rows' padding and two lines of the name's and the meta line's height,
     each with its 12 px bar in the middle, so a row arrives in the skeleton row's place and size. */
  .screen-skeleton {
    gap: 0;
    align-content: center;
    padding: var(--space-12) var(--space-8) var(--space-12) var(--space-16);
  }

  .screen-skeleton span {
    display: flex;
    align-items: center;
    height: 1lh;
    background: none;
    font: var(--type-label);
  }

  .screen-skeleton span::before {
    flex: 1;
    height: var(--space-12);
    border-radius: var(--space-4);
    background: var(--border);
    content: '';
  }

  .screen-skeleton span:last-child {
    font: var(--type-secondary);
  }

  /* Phones held upright. Every state starts under the title "Kurse": the count line and the
     list (newest first, so the newest course is visible without scrolling and the skeleton
     keeps its place), and the message surfaces. When a message is the only content it stands on
     the page without a card frame; only its action sits at the foot, full width (Kurs anlegen,
     Erneut versuchen). Creating looks the same at the first start and from ⋮: the field in a
     surface under the title, the form's buttons pinned at the foot; from ⋮ the count line and the
     list stay between them, so the existing names stay visible while naming. */
  @media (max-width: 599px) {
    .library:has(.anchored) {
      display: flex;
      flex-direction: column;
      min-height: 100dvh;
    }

    .anchored {
      display: flex;
      flex: 1;
      flex-direction: column;
      border: 0;
      background: none;
      box-shadow: none;
      overflow: visible;
    }

    .anchored .screen-message,
    .anchored .create-row,
    .anchored :global(.create) {
      display: flex;
      flex: 1;
      flex-direction: column;
      border: 0;
      padding: 0;
    }

    /* Without a card the message lines up with the title "Kurse", the page's text edge. */
    .anchored .copy {
      padding-block: var(--space-16);
    }

    .anchored :global(.fields) {
      border: 1px solid var(--border);
      border-radius: var(--radius-float);
      padding: var(--space-16);
      background: var(--surface);
      box-shadow: var(--edge-highlight);
    }

    .anchored .foot,
    .anchored :global(.buttons) {
      display: grid;
      margin-top: auto;
      padding-top: var(--space-24);
    }

    /* From ⋮: the form's two blocks join the page's column, the field under the title, the count
       line and the list under it, the buttons last and pinned to the foot while the list
       scrolls. */
    .library:has(.creating) {
      padding-bottom: 0;
    }

    .creating,
    .creating .create-row,
    .creating :global(.create) {
      display: contents;
    }

    .creating :global(.fields) {
      margin-top: var(--space-8);
    }

    .creating :global(.buttons) {
      position: sticky;
      bottom: 0;
      order: 1;
      padding-bottom: max(var(--space-page), env(safe-area-inset-bottom));
      background: var(--bg);
    }
  }
</style>
