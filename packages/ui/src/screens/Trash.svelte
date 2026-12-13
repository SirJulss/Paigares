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
  import { formatDate } from '../lib/format';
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
    $state();

  /** The row's ⋮: built when it opens, so its action keeps its item after the menu closes. */
  function openRowMenu(item: TrashItem, anchor: HTMLElement) {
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
            run: () => askPurge(item),
          },
        ],
      ],
    };
  }
  let confirm: { title: string; body: string; run: () => Promise<void> } | undefined = $state();
  let list: HTMLUListElement | undefined = $state();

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

  function metaOf(item: TrashItem): string {
    const date = formatDate(item.purge_at, locale);
    return item.target.kind === 'course'
      ? m.trash_course_meta({ date })
      : m.trash_item_meta({ course: item.course_title, date });
  }

  async function restoreItem(item: TrashItem, index: number) {
    if (!app.backend) return;
    try {
      const restored = await app.backend.call('trash.restore', {
        session: app.session,
        target: item.target,
      });
      app.noteUndo(restored.undo);
      await trash.load();
      toasts.show({
        message: m.trash_restored_toast({ name: nameOf(item) }),
        action: { label: m.action_edit_undo(), run: () => app.step('undo') },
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

  function askPurge(item: TrashItem) {
    confirm = {
      title: m.purge_title({ name: nameOf(item) }),
      body: m.trash_purge_body(),
      run: async () => {
        await app.core.call('trash.purge', { session: app.session, targets: [item.target] });
        await trash.load();
      },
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

  {#if trash.failed}
    <section class="screen-frame">
      <div class="screen-message" role="alert" data-place="content">
        <p>{m.trash_load_error()}</p>
        <div class="actions">
          <Button variant="secondary" onclick={() => void trash.load()}>{m.action_retry()}</Button>
        </div>
      </div>
    </section>
  {:else if trash.loading}
    <section class="screen-frame" aria-busy="true" aria-label={m.trash_title()}>
      {#if trash.slow}
        {#each [0, 1, 2] as i (i)}<div class="screen-skeleton">
            <span></span><span></span>
          </div>{/each}
      {/if}
    </section>
  {:else if items.length === 0}
    <section class="screen-frame" aria-labelledby="{uid}-empty">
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
            <span class="lines">
              <span class="item-name">{nameOf(item)}</span>
              <span class="meta">{metaOf(item)}</span>
            </span>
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
                tooltip="none"
                expanded={rowMenu?.item === item}
                onclick={(event) => openRowMenu(item, event.currentTarget as HTMLElement)}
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
    label={labelOf(more, locale)}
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
    onclose={() => (confirm = undefined)}
  />
{/if}

<style>
  /* On narrow screens the actions move under the name instead of squeezing it. */
  .screen-row {
    flex-wrap: wrap;
    row-gap: 0;
  }

  .screen-row .lines {
    flex: 1 0 calc(var(--space-64) * 4);
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    margin-inline-start: auto;
  }

  .item-name {
    font: var(--type-label);
    overflow-wrap: anywhere;
  }
</style>
