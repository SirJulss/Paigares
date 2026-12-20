<!--
  The app shell: the route decides the screen; the window's width class, the screen's state and
  the route make the action context that bars, menus and shortcuts read. One keyboard handler
  runs the registry's shortcuts (vectorlab keyboard). It also passes on the two things the home
  server can ask of the person. No timer and no animation frame here.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import { provide } from './actions/handlers';
  import { actionById } from './actions/registry';
  import { shortcutAction } from './actions/run';
  import type { ActionContext } from './actions/types';
  import ToastHost from './components/ToastHost.svelte';
  import type { Locale } from './lib/locale';
  import { app } from './lib/app.svelte';
  import { router } from './lib/router.svelte';
  import { screen } from './lib/screen.svelte';
  import { toasts } from './lib/toast.svelte';
  import { widthClassOf } from './lib/width';
  import Course from './screens/Course.svelte';
  import Editor from './screens/Editor.svelte';
  import Library from './screens/Library.svelte';
  import Pair from './screens/Pair.svelte';
  import Settings from './screens/Settings.svelte';
  import Trash from './screens/Trash.svelte';

  let { locale }: { locale: Locale } = $props();

  let innerWidth = $state(window.innerWidth);
  let innerHeight = $state(window.innerHeight);

  const route = $derived(router.route);
  const width = $derived(widthClassOf(innerWidth, innerHeight));
  const ctx: ActionContext = $derived({ ...screen.extras, screen: route.name, width });

  // Rückgängig and Wiederholen belong to the window's one journal, on every screen.
  onMount(() => {
    const undo = provide('edit.undo', () => app.step('undo'));
    const redo = provide('edit.redo', () => app.step('redo'));
    // The home server says nothing while all is well (plan, P7). Only when the person has to
    // act does a message come, on any screen: the device was unpaired, or the app is too old.
    // The toast waits for the pen like every other.
    const server = app.core.events([{ topic: 'server' }], (event) => {
      if (event.type !== 'server_changed') return;
      if (event.status.state === 'revoked' && route.name !== 'pair') {
        toasts.show({
          message: m.toast_server_revoked(),
          error: true,
          action: {
            label: actionById('server.connect').label[locale],
            run: () => router.go({ name: 'pair' }),
          },
        });
      } else if (event.status.state === 'outdated') {
        toasts.show({ message: m.toast_server_outdated(), error: true });
      }
    });
    return () => {
      undo();
      redo();
      server();
    };
  });

  function keydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.repeat) return;
    // An open dialog or menu owns the keyboard.
    if ((event.target as HTMLElement | null)?.closest?.('dialog, [role="menu"], [role="dialog"]')) {
      return;
    }
    const action = shortcutAction(event, ctx);
    if (!action) return;
    event.preventDefault();
    void action.run(ctx);
  }
</script>

<svelte:window bind:innerWidth bind:innerHeight onkeydown={keydown} />

<!-- A screen of one course or lecture mounts again for another one: an undo can lead from one
     course's screen to another's (review finding ui-screens-1). -->
{#key route.name === 'editor' ? `${route.course}/${route.section}` : route.name === 'course' ? `course/${route.course}` : route.name}
  {#if route.name === 'library'}
    <Library {ctx} {locale} />
  {:else if route.name === 'course'}
    <Course {ctx} {locale} course={route.course} />
  {:else if route.name === 'editor'}
    <Editor {ctx} {locale} course={route.course} section={route.section} page={route.page} />
  {:else if route.name === 'settings'}
    <Settings {ctx} {locale} />
  {:else if route.name === 'pair'}
    <Pair {ctx} {locale} />
  {:else}
    <Trash {ctx} {locale} />
  {/if}
{/key}

<ToastHost />
