<!--
  Gerät koppeln (docs/screens/pair.md): the connected device shows a code for another one. A
  surface, not a page (vectorlab surfaces: a code to read plus two actions): a slide-over from
  medium up, a bottom sheet on phones. A native modal <dialog> traps focus and closes on Esc;
  focus returns to the row that opened it. The code is text to read and select, set in the mono
  face in groups of four. One timer runs while a code is on screen, set to the moment it
  expires (no countdown); it goes with the surface.
-->
<script lang="ts">
  import type { PairCodeShown } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { app } from '../lib/app.svelte';
  import type { Locale } from '../lib/locale';
  import { LOADER_DELAY_MS } from '../lib/resource.svelte';
  import { copyText, formatTime, spokenCode } from '../lib/server';
  import { toasts } from '../lib/toast.svelte';
  import Button from './Button.svelte';

  let { locale, onclose }: { locale: Locale; onclose: () => void } = $props();

  const copy = actionById('pair.link.copy');
  const again = actionById('pair.code.new');
  const close = actionById('pair.close');
  const retry = actionById('pair.retry');
  const uid = $props.id();

  let dialog: HTMLDialogElement | undefined = $state();
  let codeText: HTMLElement | undefined = $state();
  let againButton: HTMLButtonElement | undefined = $state();
  let shown: PairCodeShown | undefined = $state.raw();
  let phase: 'loading' | 'ready' | 'expired' | 'error' = $state('loading');
  let slow = $state(false);
  let run = 0;
  let expiry: ReturnType<typeof setTimeout> | undefined;

  async function load() {
    const mine = ++run;
    clearTimeout(expiry);
    phase = 'loading';
    slow = false;
    const loader = setTimeout(() => {
      if (mine === run) slow = true;
    }, LOADER_DELAY_MS);
    try {
      const code = await app.core.call('server.pair_code', {});
      if (mine !== run) return;
      shown = code;
      phase = 'ready';
      // One timer, set to the moment the code stops working.
      expiry = setTimeout(() => void expire(mine), Math.max(0, code.expires - Date.now()));
      await tick();
      codeText?.focus();
    } catch {
      if (mine !== run) return;
      phase = 'error';
    } finally {
      clearTimeout(loader);
    }
  }

  async function expire(mine: number) {
    if (mine !== run) return;
    phase = 'expired';
    await tick();
    againButton?.focus();
  }

  async function copyLink() {
    if (!shown) return;
    if (await copyText(shown.link)) toasts.show({ message: m.toast_pair_link_copied() });
  }

  onMount(() => {
    const trigger = document.activeElement as HTMLElement | null;
    dialog?.showModal();
    void load();
    return () => {
      run++;
      clearTimeout(expiry);
      trigger?.focus();
    };
  });
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="{uid}-title"
  data-place="context"
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
>
  <h2 id="{uid}-title">{m.pair_show_title()}</h2>

  {#if phase === 'loading'}
    <!-- sheet.loading: nothing for 100 ms, then a block where the code goes. -->
    <div class="body" aria-busy="true">
      {#if slow}<span class="skeleton" aria-hidden="true"></span>{/if}
    </div>
  {:else if phase === 'ready' && shown}
    <div class="body">
      <p class="hint">{m.pair_show_hint()}</p>
      <dl>
        <div>
          <dt>{m.pair_show_code_label()}</dt>
          <!-- Read out character by character; shown as the home server wrote it. -->
          <dd bind:this={codeText} tabindex="-1">
            <span class="code" aria-hidden="true">{shown.code}</span>
            <span class="visually-hidden">{spokenCode(shown.code)}</span>
          </dd>
        </div>
        <div>
          <dt>{m.pair_show_address_label()}</dt>
          <dd class="address">{shown.address}</dd>
        </div>
      </dl>
      <p class="valid">{m.pair_show_valid({ time: formatTime(shown.expires, locale) })}</p>
    </div>
  {:else if phase === 'expired'}
    <div class="body">
      <p role="status">{m.pair_show_expired()}</p>
    </div>
  {:else}
    <div class="body">
      <p role="alert">{m.pair_show_error()}</p>
    </div>
  {/if}

  <div class="buttons">
    {#if phase === 'ready'}
      <Button variant="primary" data-action={copy.id} onclick={() => void copyLink()}>
        {labelOf(copy, locale)}
      </Button>
    {:else if phase === 'expired'}
      <Button
        variant="primary"
        bind:ref={againButton}
        data-action={again.id}
        onclick={() => void load()}
      >
        {labelOf(again, locale)}
      </Button>
    {:else if phase === 'error'}
      <Button
        variant="primary"
        data-action={retry.id}
        data-place="context"
        onclick={() => void load()}
      >
        {labelOf(retry, locale)}
      </Button>
    {/if}
    <Button variant="secondary" data-action={close.id} onclick={() => onclose()}>
      {labelOf(close, locale)}
    </Button>
  </div>
</dialog>

<style>
  /* From medium up: a slide-over on the right edge, full height. */
  dialog {
    display: flex;
    flex-direction: column;
    width: min(100vw, calc(var(--space-64) * 7));
    max-width: none;
    height: 100%;
    max-height: none;
    margin: 0 0 0 auto;
    border: 0;
    border-inline-start: 1px solid var(--border);
    padding: var(--space-24);
    padding-top: max(var(--space-24), env(safe-area-inset-top));
    padding-bottom: max(var(--space-24), env(safe-area-inset-bottom));
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-3), var(--edge-highlight);
    animation: slide var(--motion-200) var(--ease-out);
  }

  dialog:not([open]) {
    display: none;
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  h2 {
    font: var(--type-h3);
  }

  /* The buttons follow what they act on; the rest of the slide-over stays empty. */
  .body {
    min-height: calc(var(--space-64) * 2);
    margin-top: var(--space-16);
  }

  .body p {
    max-width: 65ch;
    color: var(--text-muted);
  }

  dl {
    display: grid;
    gap: var(--space-16);
    margin-top: var(--space-24);
  }

  dt {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  dd {
    margin: var(--space-4) 0 0;
    user-select: all;
    overflow-wrap: anywhere;
  }

  /* The code: the one large thing on the surface, in the mono face so 0 and O, 1 and I never
   * look alike (the alphabet has none of them anyway). */
  .code {
    color: var(--text);
    font: var(--type-h2);
    font-family: var(--font-code);
    letter-spacing: 0.04em;
  }

  .address {
    color: var(--text);
    font: var(--type-code);
  }

  .valid {
    margin-top: var(--space-24);
    font: var(--type-secondary);
  }

  .skeleton {
    display: block;
    width: 60%;
    height: var(--space-32);
    margin-top: var(--space-24);
    border-radius: var(--space-4);
    background: var(--border);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-12);
    margin-top: var(--space-24);
  }

  /* Phones: a bottom sheet, the buttons full width one under the other, in thumb reach. */
  @media (max-width: 599px) {
    dialog {
      inset: auto 0 0;
      width: 100%;
      height: fit-content;
      margin: 0;
      border: 0;
      border-top: 1px solid var(--border);
      border-radius: var(--radius-sheet) var(--radius-sheet) 0 0;
      box-shadow: var(--edge-highlight);
      animation-name: rise;
    }

    .body {
      min-height: 0;
    }

    .buttons {
      flex-direction: column;
      align-items: stretch;
    }
  }

  @keyframes slide {
    from {
      transform: translateX(var(--space-24));
      opacity: 0;
    }
  }

  @keyframes rise {
    from {
      transform: translateY(var(--space-24));
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    dialog {
      animation: none;
    }
  }
</style>
