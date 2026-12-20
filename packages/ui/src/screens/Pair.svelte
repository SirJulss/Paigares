<!--
  Mit Heimserver verbinden (docs/screens/pair.md): the new device's side of pairing. A form as a
  wizard on one page: address and code, then the line that says which home server answered,
  then "Verbunden". Nothing is saved before the last button, so ‹ is also the way to cancel.

  ui-ux-form: labels above the fields and a line under each, never a placeholder. Each line
  holds the hint, a mistake, or (under the address) who answered or why the home server did
  not; the line keeps the height of its hint, so nothing on the page moves between these
  states. Mistakes show when a field is left or the form is sent and go with the next
  keystroke. The one button changes its label with the state and says when a call runs
  ("Prüft …"); a second press then does nothing. A pairing link pasted into the address field
  only fills the form. The page opens no connection itself: the core checks and connects.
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
  /** A failure of the home server itself; it shows in the address line. */
  let failure: (PairFailure & { again: () => void }) | undefined = $state.raw();
  /** A call runs: which one, and whether it has taken long enough to say so. */
  let busy: 'check' | 'connect' | undefined = $state();
  let slow = $state(false);
  let paired: { name: string; courses: number } | undefined = $state.raw();
  /** The one polite live region: a call that runs, who answered, a failure, the result. */
  let said = $state('');
  /** The address the identity belongs to, so leaving the field unchanged checks nothing again. */
  let checked = '';
  let run = 0;

  /** Who answered at the address, and what pairing will do with the courses. */
  const answered = $derived(
    identity
      ? {
          lead: m.pair_identity_title({ name: identity.name }),
          text:
            identity.courses > 0
              ? `${m.pair_done_upload({ count: identity.courses })} ${m.pair_courses_hint()}`
              : m.pair_courses_from_server(),
        }
      : undefined,
  );

  /** What the address line shows in place of its hint. */
  const addressLine = $derived(
    addressError
      ? { error: true, lead: '', text: addressError }
      : failure
        ? { error: true, lead: '', text: failure.text }
        : answered
          ? { error: false, ...answered }
          : undefined,
  );

  /** The button's label while a call runs, once it has run long enough to say so. */
  const busyLabel = $derived(
    !slow
      ? undefined
      : busy === 'check'
        ? m.pair_checking_short()
        : busy === 'connect'
          ? m.pair_connecting_short()
          : undefined,
  );

  $effect(() => {
    screen.extras = { identified: identity !== undefined, paired: paired !== undefined };
  });

  /**
   * Shows a failure where it belongs. Focus moves to a field only when the user sent the form;
   * a check that started because the address field was left keeps focus where the user went,
   * and the live region says what happened.
   */
  function fail(found: PairFailure, again: () => void, focus: boolean) {
    if (found.at === 'address') {
      addressError = found.text;
      if (focus) addressInput?.focus();
      else said = found.text;
    } else if (found.at === 'code') {
      codeError = found.text;
      codeExtra = found.extra;
      codeInput?.focus();
      codeInput?.select();
    } else {
      failure = { ...found, again };
      said = found.text;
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
    failure = undefined;
    addressError = undefined;
    said = '';
    const loader = setTimeout(() => {
      if (mine !== run) return;
      slow = true;
      said = m.pair_checking();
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
      said = answered ? `${answered.lead} ${answered.text}` : '';
    } catch (error) {
      if (mine !== run) return;
      identity = undefined;
      fail(pairFailure(error, 'check', { address: typed }), () => void runCheck(true), focus);
    } finally {
      clearTimeout(loader);
      if (mine === run) {
        busy = undefined;
        slow = false;
      }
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
    slow = false;
    failure = undefined;
    said = m.pair_connecting();
    const target = identity;
    const loader = setTimeout(() => {
      if (mine === run) slow = true;
    }, LOADER_DELAY_MS);
    try {
      await app.core.call('server.connect', {
        address: target.address,
        code,
        ...(target.fingerprint == null ? {} : { fingerprint: target.fingerprint }),
      });
      if (mine !== run) return;
      paired = { name: target.name, courses: target.courses };
      said = m.pair_done_title({ name: target.name });
      await tick();
      doneTitle?.focus();
    } catch (error) {
      if (mine !== run) return;
      fail(
        pairFailure(error, 'connect', { address: target.address, name: target.name }),
        () => void runConnect(),
        true,
      );
    } finally {
      clearTimeout(loader);
      if (mine === run) {
        busy = undefined;
        slow = false;
      }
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
    failure = undefined;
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
      <p>{m.pair_done_next()}</p>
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
          aria-required="true"
          aria-invalid={addressError ? 'true' : undefined}
          aria-describedby="{uid}-address-help"
          oninput={addressInputChanged}
          onblur={addressBlur}
          onpaste={addressPaste}
        />
        <!-- The hint keeps its place under whatever covers it, so the line never changes its
             height. Who answered is text nodes only. -->
        <div id="{uid}-address-help" class="help">
          <p class={['hint', { covered: addressLine }]}>{m.pair_address_paste_hint()}</p>
          {#if addressLine}
            <p class={['line', { error: addressLine.error }]}>
              {#if addressLine.lead}<span class="lead">{addressLine.lead}</span>{/if}
              {addressLine.text}
            </p>
          {/if}
        </div>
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
          aria-required="true"
          aria-invalid={codeError ? 'true' : undefined}
          aria-describedby="{uid}-code-help"
          oninput={() => {
            codeError = undefined;
            codeExtra = undefined;
          }}
        />
        <div id="{uid}-code-help" class="help">
          <p class={['hint', { covered: codeError }]}>{m.pair_code_hint()}</p>
          {#if codeError}
            <p class="line error">{codeExtra ? `${codeError} ${codeExtra}` : codeError}</p>
          {/if}
        </div>
      </div>
    </form>
  {/if}

  <!-- The foot: the one button of the state, and the polite live region that says what the
       page does and what came of it. -->
  <div class="foot">
    <p class="visually-hidden" role="status">{said}</p>
    {#if paired}
      <Button
        variant="primary"
        data-action={done.id}
        data-place="row"
        onclick={() => void done.run(ctx)}
      >
        {labelOf(done, locale)}
      </Button>
    {:else if failure?.retry}
      <Button
        variant="primary"
        aria-disabled={busy !== undefined}
        aria-busy={busy !== undefined}
        data-action={retry.id}
        data-place="row"
        onclick={failure.again}
      >
        {busyLabel ?? labelOf(retry, locale)}
      </Button>
    {:else if identity}
      <Button
        variant="primary"
        type="submit"
        form="{uid}-form"
        aria-disabled={busy !== undefined}
        aria-busy={busy === 'connect'}
        data-action={connect.id}
        data-place="row"
      >
        {busyLabel ?? m.action_pair_connect({ name: identity.name })}
      </Button>
    {:else}
      <Button
        variant="primary"
        type="submit"
        form="{uid}-form"
        aria-disabled={busy !== undefined}
        aria-busy={busy === 'check'}
        data-action={check.id}
        data-place="row"
      >
        {busyLabel ?? labelOf(check, locale)}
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

  .done {
    gap: var(--space-8);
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

  /* One outline on a field with a mistake: while it has focus, the focus ring takes the danger
   * colour and the border is the plain one, so no red edge sits inside a second ring. */
  input[aria-invalid='true']:focus-visible {
    border-color: var(--border-strong);
    outline-color: var(--danger);
  }

  /* The code is typed in the mono face, so its characters stand apart as on the other device. */
  input.code {
    max-width: calc(var(--space-64) * 5);
    font-family: var(--font-code);
  }

  /* The line under a field: hint, mistake or answer in one grid cell. The hint stays in the
   * cell, hidden, while something covers it, so the cell keeps the hint's height. */
  .help {
    display: grid;
    max-width: 65ch;
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .help > p {
    grid-area: 1 / 1;
    text-wrap: pretty;
  }

  .covered {
    visibility: hidden;
  }

  .line.error {
    color: var(--danger);
  }

  .lead {
    color: var(--text);
    font-weight: var(--weight-medium);
  }

  .done p {
    max-width: 65ch;
    color: var(--text-muted);
  }

  .foot {
    display: grid;
    justify-items: start;
    max-width: calc(var(--space-64) * 9);
    margin-top: var(--space-24);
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
