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

  /** Esc or Abbrechen in the form: focus goes back to what opened it (vectorlab keyboard). */
  async function cancelCreate() {
    creating = false;
    await tick();
    (createButton ?? moreButton)?.focus();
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
    return () => {
      stop();
      handlers.forEach((release) => release());
      screen.extras = {};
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
        <div class="foot">
          <Button variant="primary" onclick={() => void library.load()}>
            {m.action_retry()}
          </Button>
        </div>
      </div>
    </section>
  {:else if library.loading}
    <!-- The count line's place is kept, so the list does not move when it arrives. -->
    <p class="screen-count" aria-hidden="true">&nbsp;</p>
    <section class="screen-frame" aria-busy="true" aria-label={m.library_list_label()}>
      {#if library.slow}
        {#each [0, 1, 2] as i (i)}<div class="screen-skeleton">
            <span></span><span></span>
          </div>{/each}
      {/if}
    </section>
  {:else if empty}
    <section class="screen-frame anchored empty" aria-labelledby="library-empty-title">
      <div class="screen-message">
        <div class="copy">
          <h2 id="library-empty-title">{m.library_empty_title()}</h2>
          <p>
            <span class="line">{m.library_empty_body()}</span>
            <span class="line">{m.library_empty_local()}</span>
          </p>
        </div>
        <div class="foot">
          {#if creating}
            <CourseCreateForm oncancel={() => void cancelCreate()} />
          {:else if placeOf(create, ctx) === 'content'}
            <Button
              bind:ref={createButton}
              variant="primary"
              data-action={create.id}
              data-place="content"
              onclick={() => void create.run(ctx)}
            >
              {labelOf(create, locale)}
            </Button>
          {/if}
        </div>
      </div>
    </section>
  {:else}
    <p class="screen-count" aria-live="polite">{m.library_count({ count: courses.length })}</p>
    <section class="screen-frame" aria-label={m.library_list_label()}>
      {#if creating}
        <div class="create-row">
          <CourseCreateForm oncancel={() => void cancelCreate()} />
        </div>
      {/if}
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

  /* The date in the meta line reads as prose: proportional figures (the UI font's default
     figures are tabular). Its slashed zero is the font's only zero. */
  .screen-row .meta {
    font-variant-numeric: proportional-nums;
  }

  /* One resting affordance per row: the chevron (page-patterns, List). The course name is a
     title, so it takes the text colour instead of the link colour. Scoped to the Library while
     the Kurs and Papierkorb rounds run; base.css keeps the shared default. */
  .screen-row .name {
    color: var(--text);
  }

  .create-row {
    border-bottom: 1px solid var(--border);
    padding: var(--space-16);
  }

  /* Phones held upright: the frame hugs its text instead of filling the screen, and the action
     (or the form) sits at the foot of the page, outside the frame, full width, in reach of the
     thumb. The text block sits right above the action, so the explanation and the button (or the
     form) read as one group; the free space stays between the header and the block. The empty
     state and the error state use the same placement (.anchored).
     The frame's look moves from the section to the text block; the tokens stay the same. */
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

    .anchored .screen-message {
      display: flex;
      flex: 1;
      flex-direction: column;
      padding: 0;
    }

    .anchored .copy {
      margin-top: auto;
      border: 1px solid var(--border);
      border-radius: var(--radius-float);
      padding: var(--space-24);
      background: var(--surface);
      box-shadow: var(--edge-highlight);
    }

    .anchored .foot {
      display: grid;
      margin-top: 0;
      padding-top: var(--space-24);
    }
  }
</style>
