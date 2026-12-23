<!--
  Gerät koppeln (docs/screens/pair.md): the connected device shows a code for another one. A
  surface, not a page (vectorlab surfaces: a code to read plus two actions): a centred dialog
  from 600 px up, like the revoke dialog, and a bottom sheet on phones; both are as tall as their
  content. A native modal <dialog> traps focus and closes on Esc; focus returns to the row that
  opened it.

  The surface keeps one frame while the code loads, shows, expires or does not come: the hint,
  the code's place, the address, the validity line and the two buttons are always there, and
  only what sits in them changes, so it never jumps. The main button is one button whose label
  and action follow the phase; it is as wide as its widest label, so Schließen never moves. The code is text to read and select, set in the mono face in
  groups of four. One timer runs while a code is on screen, set to the moment it expires (no
  countdown); it goes with the surface. What happens here that the eye may miss (copied,
  expired, no code) is said through one polite live region inside the dialog, because the page
  behind it is inert.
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
  import { copyText, formatTime, isLoopback, spokenCode } from '../lib/server';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  let {
    locale,
    address: known = '',
    onclose,
  }: {
    locale: Locale;
    /** The home server's address as this device knows it, shown while the code loads. */
    address?: string;
    onclose: () => void;
  } = $props();

  const copy = actionById('pair.link.copy');
  const again = actionById('pair.code.new');
  const close = actionById('pair.close');
  const retry = actionById('pair.retry');
  const uid = $props.id();

  /** How long the copy button says the link was copied. */
  const COPIED_MS = 2000;

  let dialog: HTMLDialogElement | undefined = $state();
  let codeText: HTMLElement | undefined = $state();
  let mainButton: HTMLButtonElement | undefined = $state();
  let shown: PairCodeShown | undefined = $state.raw();
  let phase: 'loading' | 'ready' | 'expired' | 'error' = $state('loading');
  let slow = $state(false);
  let copied = $state(false);
  /** The live region: copied, expired, no code. */
  let said = $state('');
  let run = 0;
  let expiry: ReturnType<typeof setTimeout> | undefined;
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;

  const address = $derived(shown?.address ?? known);
  const local = $derived(isLoopback(address));

  /** The main button per phase: copy (waiting while the code loads), a new code, or again. */
  const main = $derived.by(() => {
    if (phase === 'expired') return { key: 'again', action: again.id };
    if (phase === 'error') return { key: 'retry', action: retry.id };
    return { key: copied ? 'copied' : 'copy', action: copy.id };
  });
  /** Every label the main button can have, stacked, so its width never changes. */
  const labels = $derived([
    { key: 'copy', text: labelOf(copy, locale) },
    { key: 'copied', text: m.pair_link_copied() },
    { key: 'again', text: labelOf(again, locale) },
    { key: 'retry', text: labelOf(retry, locale) },
  ]);

  function pressMain() {
    if (phase === 'ready') void copyLink();
    else if (phase === 'expired' || phase === 'error') void load();
  }

  async function load() {
    const mine = ++run;
    clearTimeout(expiry);
    clearTimeout(copiedTimer);
    copied = false;
    phase = 'loading';
    slow = false;
    said = '';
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
      said = m.pair_show_error();
    } finally {
      clearTimeout(loader);
    }
  }

  async function expire(mine: number) {
    if (mine !== run) return;
    clearTimeout(copiedTimer);
    copied = false;
    phase = 'expired';
    said = m.pair_show_expired();
    await tick();
    mainButton?.focus();
  }

  async function copyLink() {
    if (!shown || phase !== 'ready') return;
    if (!(await copyText(shown.link))) return;
    // Seen on the button that was pressed, heard through the live region. A second copy says
    // it again.
    said = '';
    await tick();
    said = m.pair_link_copied();
    copied = true;
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied = false), COPIED_MS);
  }

  onMount(() => {
    const trigger = document.activeElement as HTMLElement | null;
    dialog?.showModal();
    void load();
    return () => {
      run++;
      clearTimeout(expiry);
      clearTimeout(copiedTimer);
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
  <p class="hint">{m.pair_show_paste_hint()}</p>

  <dl>
    <div>
      <dt>{m.pair_show_code_label()}</dt>
      {#if phase === 'ready' && shown}
        <!-- Read out character by character; shown as the home server wrote it. -->
        <dd class="value" bind:this={codeText} tabindex="-1">
          <span class="code" aria-hidden="true">{shown.code}</span>
          <span class="visually-hidden">{spokenCode(shown.code)}</span>
        </dd>
      {:else if phase === 'expired'}
        <dd class="value message">{m.pair_show_expired()}</dd>
      {:else if phase === 'error'}
        <dd class="value message">{m.pair_show_error()}</dd>
      {:else}
        <!-- sheet.loading: nothing for 100 ms, then a block where the code goes. -->
        <dd class="value" aria-busy="true">
          {#if slow}<span class="skeleton" aria-hidden="true"></span>{/if}
        </dd>
      {/if}
    </div>
    {#if address}
      <div>
        <dt>{m.pair_show_address_label()}</dt>
        <dd class="address">{address}</dd>
      </div>
    {/if}
  </dl>

  {#if local}
    <!-- Test 2 runs the home server on 127.0.0.1: a warning says so, and what other devices
         need, instead of offering an address that another device cannot reach. -->
    <div class="local">
      <span class="local-icon"><Icon name="triangle-alert" size="menu" /></span>
      <p><span class="lead">{m.pair_show_local()}</span> {m.pair_show_local_next()}</p>
    </div>
  {/if}

  <!-- The validity line keeps its place in every phase; it shows only with a code. -->
  <p class={['valid', { quiet: phase !== 'ready' }]}>
    {#if phase === 'ready' && shown}
      {m.pair_show_valid({ time: formatTime(shown.expires, locale) })}
    {:else}
      <!-- Hidden, so the line keeps its height. -->
      {m.pair_show_valid({ time: formatTime(0, locale) })}
    {/if}
  </p>

  <p class="visually-hidden" role="status">{said}</p>

  <div class="buttons">
    <Button variant="secondary" data-action={close.id} onclick={() => onclose()}>
      {labelOf(close, locale)}
    </Button>
    <!-- One button for the main action of every phase. While the code loads it is Koppel-Link
         kopieren, waiting: it holds its place and does nothing yet. -->
    <Button
      variant="primary"
      bind:ref={mainButton}
      data-action={main.action}
      aria-disabled={phase === 'loading'}
      onclick={pressMain}
    >
      <span class="labels">
        {#each labels as label (label.key)}
          <span class={{ shown: label.key === main.key }}>{label.text}</span>
        {/each}
      </span>
    </Button>
  </div>
</dialog>

<style>
  /* From 600 px up: a centred dialog as tall as its content, like the revoke dialog. */
  dialog {
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-64) * 7));
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    padding: var(--space-24);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-3);
  }

  /* The dark themes' top highlight on its own layer: light themes set --edge-highlight to none,
   * dark themes --shadow-3, and none cannot stand in a shadow list. showModal() makes the dialog
   * position: fixed, so it holds this layer without a position of its own. */
  dialog::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  h2 {
    font: var(--type-h3);
  }

  .hint {
    max-width: 65ch;
    margin-top: var(--space-8);
    color: var(--text-muted);
    text-wrap: pretty;
  }

  dl {
    display: grid;
    gap: var(--space-16);
    margin: var(--space-24) 0 0;
  }

  dt {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  dd {
    margin: var(--space-4) 0 0;
    overflow-wrap: anywhere;
  }

  /* The code's place: as high as the code in every phase. */
  .value {
    display: flex;
    align-items: center;
    min-height: var(--type-h2-line);
    user-select: all;
  }

  .value.message {
    color: var(--text);
    user-select: auto;
  }

  /* The code: the one large thing on the surface, in the mono face so 0 and O, 1 and I never
   * look alike (the alphabet has none of them anyway). */
  .code {
    color: var(--text);
    font: var(--type-h2);
    font-family: var(--font-code);
    letter-spacing: 0.04em;
  }

  /* The address in the same face as the address field of the other device. */
  .address {
    color: var(--text);
    user-select: all;
  }

  /* A warning, not a footnote: the warning fill and sign, the text in the text colour. */
  .local {
    display: flex;
    gap: var(--space-12);
    align-items: flex-start;
    margin-top: var(--space-16);
    border-radius: var(--radius-control);
    padding: var(--space-12);
    background: var(--warning-soft);
    color: var(--text);
    font: var(--type-secondary);
  }

  .local p {
    max-width: 65ch;
    text-wrap: pretty;
  }

  .local-icon {
    display: inline-flex;
    color: var(--warning);
  }

  .lead {
    font-weight: var(--weight-medium);
  }

  .valid {
    margin-top: var(--space-16);
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .valid.quiet {
    visibility: hidden;
  }

  .skeleton {
    display: block;
    width: 60%;
    height: var(--space-24);
    border-radius: var(--space-4);
    background: var(--skeleton);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-12);
    margin-top: var(--space-24);
  }

  /* The main button's labels in one cell: the widest sets the width, one is seen and named. */
  .labels {
    display: grid;
  }

  .labels > span {
    grid-area: 1 / 1;
    visibility: hidden;
  }

  .labels > .shown {
    visibility: visible;
  }

  /* Phones: a bottom sheet, the buttons full width one under the other, in thumb reach, the
   * main action on top and Schließen lowest, nearest the thumb. */
  @media (max-width: 599px) {
    dialog {
      width: 100%;
      max-width: none;
      margin: auto 0 0;
      border-width: 1px 0 0;
      border-radius: var(--radius-sheet) var(--radius-sheet) 0 0;
      padding-bottom: max(var(--space-24), env(safe-area-inset-bottom));
      /* No shadow on the sheet; its top highlight stays on ::after. */
      box-shadow: none;
      animation: rise var(--motion-200) var(--ease-out);
    }

    .buttons {
      flex-direction: column-reverse;
      align-items: stretch;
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
