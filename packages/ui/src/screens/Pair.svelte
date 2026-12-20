<!--
  Mit Heimserver verbinden (docs/screens/pair.md): the new device's side of pairing. A form as a
  wizard on one page: address and code, then the card that says which home server answered,
  then "Verbunden". Nothing is saved before the last button, so ‹ is also the way to cancel.

  ui-ux-form: labels above the fields and a helper line under each, never a placeholder;
  mistakes show under their field when it is left or the form is sent and go with the next
  keystroke; the button is never disabled, it changes its label with the state, and a second
  press while a call runs does nothing. A pairing link pasted into the address field only fills
  the form. The page opens no connection itself: the core checks and connects.
-->
<script lang="ts">
  import type { ServerIdentity } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import type { ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import IconButton from '../components/IconButton.svelte';
  import { app } from '../lib/app.svelte';
  import type { Locale } from '../lib/locale';
  import { LOADER_DELAY_MS } from '../lib/resource.svelte';
  import { router } from '../lib/router.svelte';
  import { screen } from '../lib/screen.svelte';
  import { isCode, isPairLink, pairFailure, type PairFailure } from '../lib/server';

  let { ctx, locale }: { ctx: ActionContext; locale: Locale } = $props();

  const back = actionById('nav.back');
  const check = actionById('pair.check');
  const connect = actionById('pair.connect');
  const retry = actionById('pair.retry');
  const done = actionById('pair.done');
  const uid = $props.id();

  let addressInput: HTMLInputElement | undefined = $state();
  let codeInput: HTMLInputElement | undefined = $state();
  let doneTitle: HTMLElement | undefined = $state();
  let address = $state('');
  let code = $state('');
  let addressError: string | undefined = $state();
  let codeError: string | undefined = $state();
  let codeExtra: string | undefined = $state();
  let identity: ServerIdentity | undefined = $state.raw();
  let block: (PairFailure & { again: () => void }) | undefined = $state.raw();
  /** A call runs: which one, and whether it has taken long enough to say so. */
  let busy: 'check' | 'connect' | undefined = $state();
  let slow = $state(false);
  let paired: { name: string; courses: number } | undefined = $state.raw();
  /** The address the card belongs to, so leaving the field unchanged checks nothing again. */
  let checked = '';
  let run = 0;

  const status = $derived(
    paired
      ? m.pair_done_title({ name: paired.name })
      : busy === 'connect'
        ? m.pair_connecting()
        : busy === 'check' && slow
          ? m.pair_checking()
          : '',
  );

  $effect(() => {
    screen.extras = { identified: identity !== undefined, paired: paired !== undefined };
  });

  function fail(failure: PairFailure, again: () => void) {
    if (failure.at === 'address') {
      addressError = failure.text;
      addressInput?.focus();
    } else if (failure.at === 'code') {
      codeError = failure.text;
      codeExtra = failure.extra;
      codeInput?.focus();
      codeInput?.select();
    } else {
      block = { ...failure, again };
    }
  }

  /** Asks the home server who it is; a pairing link fills address and code. */
  async function runCheck(focus = false) {
    if (busy) return;
    const typed = address.trim();
    if (typed === '') {
      addressError = m.error_pair_address_required();
      if (focus) addressInput?.focus();
      return;
    }
    const mine = ++run;
    busy = 'check';
    slow = false;
    block = undefined;
    addressError = undefined;
    const loader = setTimeout(() => {
      if (mine === run) slow = true;
    }, LOADER_DELAY_MS);
    try {
      const answer = await app.core.call('server.check', { address: typed });
      if (mine !== run) return;
      identity = answer;
      // A link gives way to what it held; an address is shown as the core will use it.
      address = answer.address;
      checked = answer.address;
      if (answer.code != null) {
        code = answer.code;
        codeError = undefined;
        codeExtra = undefined;
      }
    } catch (error) {
      if (mine !== run) return;
      identity = undefined;
      fail(pairFailure(error, 'check'), () => void runCheck(true));
    } finally {
      clearTimeout(loader);
      if (mine === run) busy = undefined;
    }
  }

  async function runConnect() {
    if (busy || !identity) return;
    if (!isCode(code)) {
      // Answered here, without a request (the home server would say the same).
      codeError = m.error_pair_code_length();
      codeExtra = undefined;
      codeInput?.focus();
      return;
    }
    const mine = ++run;
    busy = 'connect';
    block = undefined;
    const target = identity;
    try {
      await app.core.call('server.connect', {
        address: target.address,
        code,
        ...(target.fingerprint == null ? {} : { fingerprint: target.fingerprint }),
      });
      if (mine !== run) return;
      paired = { name: target.name, courses: target.courses };
      await tick();
      doneTitle?.focus();
    } catch (error) {
      if (mine !== run) return;
      fail(pairFailure(error, 'connect'), () => void runConnect());
    } finally {
      if (mine === run) busy = undefined;
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (identity) void runConnect();
    else void runCheck(true);
  }

  function addressBlur() {
    const typed = address.trim();
    if (typed === '' || typed === checked || busy) return;
    void runCheck();
  }

  function addressInputChanged() {
    addressError = undefined;
    block = undefined;
    if (address.trim() !== checked) {
      identity = undefined;
      checked = '';
    }
  }

  function addressPaste(event: ClipboardEvent) {
    const text = event.clipboardData?.getData('text') ?? '';
    if (!isPairLink(text)) return;
    // The link replaces what the field holds and is checked at once; nothing connects.
    event.preventDefault();
    address = text.trim();
    addressInputChanged();
    void runCheck();
  }

  onMount(() => {
    addressInput?.focus();
    const handlers = [
      provide('nav.back', () => router.back()),
      provide('pair.check', () => void runCheck(true)),
      provide('pair.connect', () => void runConnect()),
      provide('pair.done', () => router.go({ name: 'library' })),
    ];
    return () => {
      run++;
      handlers.forEach((release) => release());
      screen.extras = {};
    };
  });
</script>

<main class="screen-page pair" aria-labelledby="{uid}-title">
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
    {#if paired}
      <h1 id="{uid}-title" bind:this={doneTitle} tabindex="-1">
        {m.pair_done_title({ name: paired.name })}
      </h1>
    {:else}
      <h1 id="{uid}-title">{m.pair_title()}</h1>
    {/if}
  </header>

  {#if paired}
    <!-- State 3: connected. -->
    <div class="done">
      <p>
        {paired.courses > 0
          ? m.pair_done_upload({ count: paired.courses })
          : m.pair_courses_from_server()}
      </p>
    </div>
  {:else}
    <form class="form" id="{uid}-form" onsubmit={submit} novalidate>
      <div class="field">
        <label for="{uid}-address">{m.pair_address_label()}</label>
        <input
          bind:this={addressInput}
          bind:value={address}
          id="{uid}-address"
          type="text"
          inputmode="url"
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          enterkeyhint="go"
          data-place="row"
          readonly={busy === 'connect'}
          aria-invalid={addressError ? 'true' : undefined}
          aria-describedby="{uid}-address-help"
          oninput={addressInputChanged}
          onblur={addressBlur}
          onpaste={addressPaste}
        />
        <p id="{uid}-address-help" class={['help', { error: addressError }]}>
          {addressError ?? m.pair_address_paste_hint()}
        </p>
      </div>

      <div class="field">
        <label for="{uid}-code">{m.pair_code_label()}</label>
        <input
          bind:this={codeInput}
          bind:value={code}
          id="{uid}-code"
          class="code"
          type="text"
          autocomplete="off"
          autocapitalize="characters"
          spellcheck="false"
          enterkeyhint="go"
          data-place="row"
          readonly={busy === 'connect'}
          aria-invalid={codeError ? 'true' : undefined}
          aria-describedby="{uid}-code-help"
          oninput={() => {
            codeError = undefined;
            codeExtra = undefined;
          }}
        />
        <p id="{uid}-code-help" class={['help', { error: codeError }]}>
          {codeError ?? m.pair_code_hint()}
          {#if codeExtra}<span class="extra">{codeExtra}</span>{/if}
        </p>
      </div>

      {#if block}
        <!-- A failure that belongs to no field: what happened, what is safe, one way out. It
             stays until the next try or the next keystroke in the address. The way out is the
             page's one button, which then says Erneut versuchen. -->
        <div class="block" role="alert">
          {#if block.title}<h2>{block.title}</h2>{/if}
          <p>{block.text}</p>
        </div>
      {:else if identity}
        <!-- The identity card: which home server answered, before anything connects. Text
             nodes only. -->
        <section class="card" aria-labelledby="{uid}-identity">
          <h2 id="{uid}-identity">{m.pair_identity_title({ name: identity.name })}</h2>
          <p class="host">{identity.host}</p>
          {#if identity.courses > 0}
            <p class="courses">{m.pair_courses_title({ count: identity.courses })}</p>
            <p class="note">{m.pair_courses_hint()}</p>
          {:else}
            <p class="note">{m.pair_courses_from_server()}</p>
          {/if}
        </section>
      {/if}
    </form>
  {/if}

  <!-- The foot: one polite live region (checking, connecting, connected), shown while a call
       runs so the wait is not silent on screen either, and the one button of the state. -->
  <div class="foot">
    <p
      class={['status', { 'visually-hidden': status === '' || paired !== undefined }]}
      role="status"
    >
      {status}
    </p>
    {#if paired}
      <Button
        variant="primary"
        data-action={done.id}
        data-place="row"
        onclick={() => void done.run(ctx)}
      >
        {labelOf(done, locale)}
      </Button>
    {:else if block?.retry}
      <Button
        variant="primary"
        aria-busy={busy !== undefined}
        data-action={retry.id}
        data-place="row"
        onclick={block.again}
      >
        {labelOf(retry, locale)}
      </Button>
    {:else if identity}
      <Button
        variant="primary"
        type="submit"
        form="{uid}-form"
        aria-busy={busy === 'connect'}
        data-action={connect.id}
        data-place="row"
      >
        {m.action_pair_connect({ name: identity.name, host: identity.host })}
      </Button>
    {:else}
      <Button
        variant="primary"
        type="submit"
        form="{uid}-form"
        aria-busy={busy === 'check'}
        data-action={check.id}
        data-place="row"
      >
        {labelOf(check, locale)}
      </Button>
    {/if}
  </div>
</main>

<style>
  .form,
  .done {
    display: grid;
    gap: var(--space-24);
    max-width: calc(var(--space-64) * 9);
    margin-top: var(--space-24);
  }

  .field {
    display: grid;
    gap: var(--space-8);
  }

  label {
    font: var(--type-label);
  }

  input {
    min-height: var(--size-target);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: 0 var(--space-12);
    background: var(--surface-raised);
    color: var(--text);
    font: var(--type-body);
  }

  input[aria-invalid='true'] {
    border-color: var(--danger);
  }

  /* The code is typed in the mono face, so its characters stand apart as on the other device. */
  input.code {
    max-width: calc(var(--space-64) * 5);
    font-family: var(--font-code);
  }

  .help {
    max-width: 65ch;
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .help.error {
    color: var(--danger);
  }

  .extra {
    display: block;
  }

  .card,
  .block {
    display: grid;
    gap: var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--space-16);
    background: var(--surface);
  }

  .card h2,
  .block h2 {
    font: var(--type-label);
  }

  .host {
    color: var(--text-muted);
    font: var(--type-code);
    overflow-wrap: anywhere;
  }

  .courses {
    margin-top: var(--space-12);
  }

  .note,
  .block p,
  .done p {
    max-width: 65ch;
    color: var(--text-muted);
  }

  .card .note {
    font: var(--type-secondary);
  }

  .foot {
    display: grid;
    justify-items: start;
    gap: var(--space-12);
    max-width: calc(var(--space-64) * 9);
    margin-top: var(--space-24);
  }

  .status {
    color: var(--text-muted);
  }

  /* Phones: the one button full width at the foot, in thumb reach; the form scrolls above. */
  @media (max-width: 599px) {
    .foot {
      position: sticky;
      bottom: 0;
      justify-items: stretch;
      padding-block: var(--space-12) max(var(--space-12), env(safe-area-inset-bottom));
      background: var(--bg);
    }
  }
</style>
