<!--
  Papierkorb (docs/screens/trash.md). Pattern 1, List / Index with E3: a count line, rows in the
  L1 frame, newest first. Wiederherstellen is reversible: the row goes, a toast offers
  Rückgängig, focus moves to the next row. Endgültig löschen and Papierkorb leeren cannot be
  undone: a dialog names what goes, with Abbrechen focused (vectorlab surfaces, ui-ux-dialog).
-->
<script lang="ts">
  import type { Trash, TrashItem } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf, menuItem } from '../actions/run';
  import { placeOf, type ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import IconButton from '../components/IconButton.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import { app } from '../lib/app.svelte';
  import { errorText } from '../lib/errors';
  import type { Locale } from '../lib/locale';
  import { Resource } from '../lib/resource.svelte';
  import { router } from '../lib/router.svelte';
  import { screen } from '../lib/screen.svelte';
  import { toasts } from '../lib/toast.svelte';

  let { ctx, locale }: { ctx: ActionContext; locale: Locale } = $props();

  const trash = new Resource<Trash>(() => app.core.call('trash.list', {}));
  const items = $derived(trash.data?.items ?? []);
  const uid = $props.id();

  const back = actionById('nav.back');
  const more = actionById('more.open');
  const restore = actionById('trash.restore');
  const purge = actionById('trash.purge');

  let menuOpen = $state(false);
  let moreButton: HTMLButtonElement | undefined = $state();
  let rowMenu:
    { item: TrashItem; anchor: HTMLElement; label: string; groups: MenuItem[][] } | undefined =
    // Raw: `item` stays the list's own object, so the row knows that its menu is open.
    $state.raw();

  /** The row's ⋮: built when it opens, so its action keeps its item after the menu closes. */
  function openRowMenu(item: TrashItem, index: number, anchor: HTMLElement) {
    rowMenu = {
      item,
      anchor,
      label: m.trash_item_more({ name: nameOf(item) }),
      groups: [
        [
          {
            id: purge.id,
            label: labelOf(purge, locale),
            icon: purge.icon,
            danger: true,
            run: () => askPurge(item, index, anchor),
          },
        ],
      ],
    };
  }

  /**
   * The open confirmation. `returnTo` is the ⋮ that led to it: the menu item that opened the
   * dialog is gone once the dialog closes, so focus goes back to the ⋮ (or, when the row went,
   * to the row in its place, or the heading).
   */
  let confirm:
    | {
        title: string;
        body: string;
        run: () => Promise<void>;
        returnTo: HTMLElement | undefined;
        index: number;
      }
    | undefined = $state();
  let list: HTMLUListElement | undefined = $state();

  async function closeConfirm() {
    const from = confirm;
    confirm = undefined;
    await tick();
    const rows = list?.querySelectorAll<HTMLElement>('[data-action="trash.restore"]');
    const target =
      (from?.returnTo?.isConnected ? from.returnTo : undefined) ??
      rows?.[Math.min(from?.index ?? 0, rows.length - 1)] ??
      document.getElementById(`${uid}-title`);
    target?.focus();
  }

  $effect(() => {
    screen.extras = { hasItems: items.length > 0 };
  });

  const keyOf = (item: TrashItem) => JSON.stringify(item.target);

  function nameOf(item: TrashItem): string {
    switch (item.target.kind) {
      case 'course':
        return item.course_title;
      case 'section':
        return m.trash_item_lecture({ lecture: item.section?.number ?? 0 });
      case 'page':
        return m.trash_item_page({
          page: item.page_number ?? 0,
          lecture: item.section?.number ?? 0,
        });
    }
  }

  /** The purge day written out ("12. Januar 2027", "12 January 2027"): never 12/01/2027. */
  const purgeDay = $derived(
    new Intl.DateTimeFormat(locale === 'de' ? 'de-DE' : 'en-GB', {
      day: 'numeric',
      month: 'long',
      year: 'numeric',
    }),
  );

  function metaOf(item: TrashItem): string {
    const date = purgeDay.format(item.purge_at);
    return item.target.kind === 'course'
      ? m.trash_course_meta({ date })
      : m.trash_item_meta({ course: item.course_title, date });
  }

  /** The toast's Rückgängig once newer steps joined the journal: the item goes back. */
  async function trashAgain(target: TrashItem['target']) {
    const session = app.session;
    const applied =
      target.kind === 'course'
        ? await app.core.call('course.trash', { session, course: target.course })
        : target.kind === 'section'
          ? await app.core.call('section.trash', {
              session,
              course: target.course,
              section: target.section,
            })
          : await app.core.call('page.trash', { session, page: target.page });
    app.noteUndo(applied.undo);
  }

  async function restoreItem(item: TrashItem, index: number) {
    if (!app.backend) return;
    try {
      const restored = await app.backend.call('trash.restore', {
        session: app.session,
        target: item.target,
      });
      const mark = app.journalMark;
      app.noteUndo(restored.undo);
      await trash.load();
      toasts.show({
        message: m.trash_restored_toast({ name: nameOf(item) }),
        action: {
          label: m.action_edit_undo(),
          run: () =>
            app
              .undoStep(mark, () => trashAgain(item.target))
              .catch((error: unknown) => {
                toasts.show({ message: errorText(error), error: true });
              }),
        },
      });
      // Focus moves to the row that took this one's place, or the heading.
      await tick();
      const rows = list?.querySelectorAll<HTMLElement>('[data-action="trash.restore"]');
      (
        rows?.[Math.min(index, rows.length - 1)] ?? document.getElementById(`${uid}-title`)
      )?.focus();
    } catch (error) {
      toasts.show({ message: errorText(error), error: true });
    }
  }

  function askPurge(item: TrashItem, index: number, returnTo: HTMLElement) {
    confirm = {
      title: m.purge_title({ name: nameOf(item) }),
      body: m.trash_purge_body(),
      run: async () => {
        await app.core.call('trash.purge', { session: app.session, targets: [item.target] });
        await trash.load();
      },
      returnTo,
      index,
    };
  }

  function askEmpty() {
    confirm = {
      title: m.trash_empty_confirm_title({ count: items.length }),
      body: m.trash_purge_body(),
      run: async () => {
        await app.core.call('trash.empty', { session: app.session });
        await trash.load();
      },
      returnTo: moreButton,
      index: 0,
    };
  }

  onMount(() => {
    const stop = app.core.events([{ topic: 'trash' }], () => void trash.load());
    void trash.load();
    const handlers = [
      provide('nav.back', () => router.back()),
      provide('more.open', () => {
        menuOpen = !menuOpen;
      }),
      provide('trash.empty', () => askEmpty()),
    ];
    return () => {
      stop();
      handlers.forEach((release) => release());
      screen.extras = {};
    };
  });
</script>

<main class="screen-page" aria-labelledby="{uid}-title">
  <header class="screen-header">
    <span class="back">
      <IconButton
        label={labelOf(back, locale)}
        icon="chevron-left"
        shortcut={back.shortcut}
        action={back.id}
        place="header"
        onclick={() => void back.run(ctx)}
      />
    </span>
    <h1 id="{uid}-title" tabindex="-1">{m.trash_title()}</h1>
    {#if placeOf(more, ctx) === 'header'}
      <span class="more">
        <IconButton
          bind:ref={moreButton}
          label={m.trash_more()}
          icon="ellipsis-vertical"
          action={more.id}
          place="header"
          haspopup="menu"
          expanded={menuOpen}
          onclick={() => void more.run(ctx)}
        />
      </span>
    {/if}
  </header>

  {#if trash.failed}
    <section class="plain" aria-labelledby="{uid}-error">
      <div class="screen-message" role="alert" data-place="content">
        <h2 id="{uid}-error">{m.trash_load_error_title()}</h2>
        <p>{m.trash_load_error()}</p>
        <div class="actions">
          <Button variant="secondary" onclick={() => void trash.load()}>{m.action_retry()}</Button>
        </div>
      </div>
    </section>
  {:else if trash.loading}
    <!-- The skeleton takes the ready layout: a count line, then rows with the name, meta and
         actions (beside them, or on their own line on the phone) at the real row height, so
         nothing moves when the list arrives. -->
    <section aria-busy="true" aria-label={m.trash_title()}>
      {#if trash.slow}
        <p class="screen-count" aria-hidden="true"><span class="bar count-bar"></span></p>
        <div class="screen-frame" aria-hidden="true">
          <ul>
            {#each [0, 1, 2] as i (i)}
              <li class="screen-row">
                <span class="item-name"><span class="bar name-bar"></span></span>
                <span class="meta"><span class="bar meta-bar"></span></span>
                <span class="row-actions skeleton-actions"></span>
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </section>
  {:else if items.length === 0}
    <section class="plain" aria-labelledby="{uid}-empty">
      <div class="screen-message">
        <h2 id="{uid}-empty">{m.trash_empty_title()}</h2>
        <p>{m.trash_empty_body()}</p>
      </div>
    </section>
  {:else}
    <p class="screen-count" aria-live="polite">{m.trash_count({ count: items.length })}</p>
    <section class="screen-frame" aria-label={m.trash_title()}>
      <ul bind:this={list}>
        {#each items as item, index (keyOf(item))}
          <li class="screen-row">
            <span class="item-name">{nameOf(item)}</span>
            <span class="meta">{metaOf(item)}</span>
            <span class="row-actions">
              <Button
                variant="ghost"
                data-action={restore.id}
                data-place="row"
                aria-label={m.trash_restore_named({ name: nameOf(item) })}
                onclick={() => void restoreItem(item, index)}
              >
                {labelOf(restore, locale)}
              </Button>
              <IconButton
                label={m.trash_item_more({ name: nameOf(item) })}
                icon="ellipsis-vertical"
                place="row"
                haspopup="menu"
                tooltip="below-end"
                expanded={rowMenu?.item === item}
                onclick={(event) => openRowMenu(item, index, event.currentTarget as HTMLElement)}
              />
            </span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</main>

{#if menuOpen}
  <Menu
    anchor={moreButton}
    label={m.trash_more()}
    groups={[[menuItem(actionById('trash.empty'), ctx, locale, { danger: true })]]}
    onclose={() => (menuOpen = false)}
  />
{/if}

{#if rowMenu}
  <Menu
    anchor={rowMenu.anchor}
    label={rowMenu.label}
    groups={rowMenu.groups}
    onclose={() => (rowMenu = undefined)}
  />
{/if}

{#if confirm}
  <ConfirmDialog
    title={confirm.title}
    body={confirm.body}
    confirm={labelOf(purge, locale)}
    onconfirm={confirm.run}
    onclose={() => void closeConfirm()}
  />
{/if}

<style>
  /* The header ⋮ follows the title it belongs to ("Mehr zum Papierkorb"), so it never stands
   * in the column of the row ⋮ below it: two identical glyphs stacked read as one control. */
  header h1 {
    flex: 0 1 auto;
  }

  .more {
    display: inline-flex;
  }

  /* Empty and error messages sit on the background, without a frame, on the left edge of the
   * title, the count line and the list frame. The heading takes the row name's style, so no
   * state adds a type size. */
  .plain {
    margin-top: var(--space-16);
  }

  .plain .screen-message {
    padding: 0;
  }

  .plain .screen-message h2 {
    font: var(--type-label);
  }

  /* Dates in the meta line and the count are prose: proportional figures, like the text around
   * them. */
  .screen-row .meta,
  .screen-count {
    font-variant-numeric: normal;
  }

  /* Skeleton blocks sit in line boxes of the real type, so each row has the ready height. */
  .bar {
    display: inline-block;
    height: var(--space-12);
    border-radius: var(--space-4);
    background: var(--skeleton);
    vertical-align: middle;
  }

  .count-bar {
    width: calc(var(--space-16) * 4);
  }

  .name-bar {
    width: 40%;
  }

  .meta-bar {
    width: 60%;
  }

  .skeleton-actions {
    width: calc(var(--size-target) * 4);
    height: var(--size-target);
  }

  /* The row ⋮ shows its tooltip, which may reach past the frame. Trash rows are not links, so
   * nothing needs the frame to clip a hover fill. */
  .screen-frame {
    overflow: visible;
    container-type: inline-size;
  }

  /* From a 560 px list up: name and meta stacked tightly on the left, Wiederherstellen and the
   * row ⋮ centred on the right across both lines. Narrower (phones): name and meta take the full
   * width and the two actions their own line under the meta, at the row's end, so the meta does
   * not wrap into a narrow column. */
  .screen-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas:
      'name actions'
      'meta actions';
    gap: 0 var(--space-16);
    align-content: center;
    align-items: center;
  }

  .item-name {
    grid-area: name;
    font: var(--type-label);
    overflow-wrap: anywhere;
  }

  .screen-row .meta {
    grid-area: meta;
    overflow-wrap: anywhere;
  }

  .row-actions {
    grid-area: actions;
    display: inline-flex;
    align-items: center;
  }

  @container (max-width: 559px) {
    .screen-row {
      grid-template-columns: minmax(0, 1fr);
      grid-template-areas:
        'name'
        'meta'
        'actions';
      /* The 48 px targets bring their own air below the text. */
      padding-bottom: var(--space-4);
    }

    .row-actions {
      justify-self: end;
    }
  }
</style>
