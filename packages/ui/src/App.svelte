<!--
  The app shell: the route decides the screen; the window's width class, the screen's state and
  the route make the action context that bars, menus and shortcuts read. One keyboard handler
  runs the registry's shortcuts (vectorlab keyboard). It also passes on the two things the home
  server can ask of the person, and asks before the window closes on strokes that are not saved.
  No timer and no animation frame here.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import { provide } from './actions/handlers';
  import { actionById } from './actions/registry';
  import { shortcutAction } from './actions/run';
  import type { ActionContext } from './actions/types';
  import ConfirmDialog from './components/ConfirmDialog.svelte';
  import DropHint from './components/DropHint.svelte';
  import Notices from './components/Notices.svelte';
  import { Closing } from './lib/closing.svelte';
  import { browserDrop, closeWindow, inTauri } from './lib/connect';
  import { pdfImports } from './lib/pdf-import.svelte';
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

  /** The window waits for the strokes that are not saved before it closes (#19). */
  const closing = new Closing(app, closeWindow);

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
    // Files dropped on the window and dragged over it (docs/screens/pdf-import.md).
    const files = pdfImports.attach();
    const close = closing.attach(!inTauri());
    return () => {
      undo();
      redo();
      server();
      files();
      close();
    };
  });

  // In a browser the page sees a drag itself; the webview never opens a dropped file, on any
  // screen (pdf-import.md, criterion 12). Inside the app the native side takes drops.
  const browser = !inTauri();
  const carriesFiles = (event: DragEvent) => event.dataTransfer?.types.includes('Files') === true;

  function dragover(event: DragEvent) {
    if (!browser || !carriesFiles(event)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = pdfImports.target ? 'copy' : 'none';
    if (!pdfImports.hover) pdfImports.setHover(true);
  }

  function dragleave(event: DragEvent) {
    // Leaving an element inside the window is no leaving of the window.
    if (!browser || event.relatedTarget !== null) return;
    pdfImports.setHover(false);
  }

  async function drop(event: DragEvent) {
    if (!browser || !carriesFiles(event)) return;
    event.preventDefault();
    pdfImports.setHover(false);
    const files = [...(event.dataTransfer?.files ?? [])];
    if (!pdfImports.target || files.length === 0) return;
    if (files.length > 1) {
      pdfImports.droppedSeveral();
      return;
    }
    const [file] = files;
    if (file) browserDrop(file.name, new Uint8Array(await file.arrayBuffer()));
  }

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

<svelte:window
  bind:innerWidth
  bind:innerHeight
  onkeydown={keydown}
  ondragenter={dragover}
  ondragover={dragover}
  ondragleave={dragleave}
  ondrop={drop}
/>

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

<DropHint />
<!-- The question below says itself what is not saved. -->
<Notices {locale} toast={closing.unsaved === 0} />

{#if closing.unsaved > 0}
  <ConfirmDialog
    title={m.close_unsaved_title({ count: closing.unsaved })}
    body={m.close_unsaved_body()}
    confirm={m.close_unsaved_confirm()}
    cancel={m.close_unsaved_stay()}
    stay
    onconfirm={() => closing.anyway()}
    onclose={() => closing.stay()}
  />
{/if}
