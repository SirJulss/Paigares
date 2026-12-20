<!--
  The section Heimserver of Einstellungen (docs/screens/pair.md): where the device stands with
  its home server, the way in (Mit Heimserver verbinden…, a page) or the way to add another
  device (Gerät koppeln…, a surface), and the paired devices with Trennen. Trennen cannot be
  undone, so a dialog names the device with Abbrechen focused (ui-ux-dialog); afterwards the row
  is gone, focus moves to the next row and a live region says so.
-->
<script lang="ts">
  import type { PairedDevice, ServerStatus } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { app } from '../lib/app.svelte';
  import { formatDate } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import { Resource } from '../lib/resource.svelte';
  import { hashOf } from '../lib/router.svelte';
  import { formatSynced } from '../lib/server';
  import Button from './Button.svelte';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import Icon from './Icon.svelte';
  import PairSheet from './PairSheet.svelte';

  let { locale }: { locale: Locale } = $props();

  const connect = actionById('server.connect');
  const pair = actionById('device.pair');
  const revoke = actionById('device.revoke');
  const retry = actionById('pair.retry');
  const uid = $props.id();

  const status = new Resource<ServerStatus>(() => app.core.call('server.status', {}));
  const devices = new Resource<PairedDevice[]>(async () => {
    const answer = await app.core.call('server.devices', {});
    return answer.devices;
  });
  const standing = $derived(status.data?.state);
  const name = $derived(status.data?.name ?? '');
  const online = $derived(standing === 'connected' || standing === 'connecting');

  let sheet = $state(false);
  let asking: { device: PairedDevice; index: number } | undefined = $state();
  let said = $state('');
  let list: HTMLUListElement | undefined = $state();

  const nameOf = (device: PairedDevice) => (device.this ? m.device_this() : device.name);

  const statusLine = $derived.by(() => {
    const s = status.data;
    if (!s) return '';
    switch (s.state) {
      case 'none':
        return m.server_none();
      case 'offline':
        return m.server_status_offline({ name });
      case 'revoked':
        return m.server_status_revoked({ name });
      case 'outdated':
        return m.server_status_outdated({ name });
      default:
        return s.last_synced == null
          ? m.server_status_first({ name })
          : m.server_status({ name, time: formatSynced(s.last_synced, locale) });
    }
  });

  async function reload() {
    await status.load();
    if (status.data?.state === 'connected' || status.data?.state === 'connecting') {
      await devices.load();
    }
  }

  async function tryAgain() {
    try {
      await app.core.call('server.retry', {});
    } catch {
      // The status below says where the device stands.
    }
    await reload();
  }

  async function revokeDevice(device: PairedDevice) {
    const left = await app.core.call('server.revoke_device', { device: device.id });
    devices.data = left.devices;
    said = m.device_revoked({ name: nameOf(device) });
    if (device.this) await status.load();
  }

  async function closeDialog() {
    const from = asking;
    asking = undefined;
    await tick();
    // The row is gone: the row in its place, else the heading. A dialog that was cancelled
    // returns focus to its button by itself.
    const still = devices.data?.some((d) => d.id === from?.device.id);
    if (still) return;
    const rows = list?.querySelectorAll<HTMLElement>('[data-action="device.revoke"]');
    const target =
      rows?.[Math.min(from?.index ?? 0, (rows?.length ?? 1) - 1)] ??
      document.getElementById(`${uid}-devices`) ??
      document.getElementById(`${uid}-title`);
    target?.focus();
  }

  onMount(() => {
    const stop = app.core.events([{ topic: 'server' }], (event) => {
      if (event.type !== 'server_changed') return;
      status.data = event.status;
      if (event.status.state === 'connected') void devices.load();
    });
    void reload();
    return stop;
  });
</script>

<section class="section" aria-labelledby="{uid}-title">
  <h2 id="{uid}-title" tabindex="-1">{m.server_title()}</h2>

  {#if status.failed}
    <p class="line" role="alert">{m.server_load_error()}</p>
    <Button
      variant="secondary"
      data-action={retry.id}
      data-place="context"
      onclick={() => void reload()}
    >
      {labelOf(retry, locale)}
    </Button>
  {:else if status.data}
    <p class="line">{statusLine}</p>

    {#if standing === 'none' || standing === 'revoked'}
      <a class="entry" href={hashOf({ name: 'pair' })} data-action={connect.id} data-place="row">
        <span class="entry-label">{labelOf(connect, locale)}</span>
        <span class="chevron"><Icon name="chevron-right" /></span>
      </a>
    {:else if standing === 'offline'}
      <Button
        variant="secondary"
        data-action={retry.id}
        data-place="context"
        onclick={() => void tryAgain()}
      >
        {labelOf(retry, locale)}
      </Button>
    {:else if online}
      <button
        type="button"
        class="entry"
        data-action={pair.id}
        data-place="row"
        aria-haspopup="dialog"
        onclick={() => (sheet = true)}
      >
        <span class="entry-label">{labelOf(pair, locale)}</span>
        <span class="chevron"><Icon name="chevron-right" /></span>
      </button>

      <h3 id="{uid}-devices" tabindex="-1">{m.devices_title()}</h3>
      {#if devices.failed}
        <p class="line">{m.devices_offline()}</p>
      {:else if devices.data}
        <ul bind:this={list} class="devices" aria-labelledby="{uid}-devices">
          {#each devices.data as device, index (device.id)}
            <li class="device">
              <span class="device-name">{device.name}</span>
              <span class="device-meta">
                {device.this
                  ? m.device_this_paired({ date: formatDate(device.paired, locale) })
                  : m.device_paired({ date: formatDate(device.paired, locale) })}
              </span>
              <span class="device-action">
                <Button
                  variant="ghost"
                  data-action={revoke.id}
                  data-place="row"
                  aria-label={m.device_revoke_named({ name: nameOf(device) })}
                  onclick={() => (asking = { device, index })}
                >
                  {labelOf(revoke, locale)}
                </Button>
              </span>
            </li>
          {/each}
        </ul>
      {:else if devices.slow}
        <div class="devices skeleton" aria-hidden="true"></div>
      {/if}
    {/if}
  {:else if status.slow}
    <span class="skeleton-line" aria-hidden="true"></span>
  {/if}

  <!-- One polite live region for what happened to a device. -->
  <p class="visually-hidden" aria-live="polite">{said}</p>
</section>

{#if sheet}
  <PairSheet {locale} onclose={() => (sheet = false)} />
{/if}

{#if asking}
  <ConfirmDialog
    title={m.device_revoke_title({ name: nameOf(asking.device) })}
    body={asking.device.this ? m.device_revoke_this_body() : m.device_revoke_body()}
    confirm={m.device_revoke_named({ name: nameOf(asking.device) })}
    onconfirm={() => (asking ? revokeDevice(asking.device) : Promise.resolve())}
    onclose={() => void closeDialog()}
  />
{/if}

<style>
  /* The section follows the others of Einstellungen: the same heading sizes and rhythm. */
  .section {
    margin-top: var(--space-32);
  }

  .section > :global(* + *) {
    margin-top: var(--space-16);
  }

  h2 {
    font: var(--type-h3);
  }

  h3 {
    padding-top: var(--space-8);
    font: var(--type-label);
  }

  .line {
    max-width: 65ch;
    color: var(--text-muted);
  }

  /* An entry row: the whole row is the target, a chevron says it leads on (as the pen rows). */
  .entry {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    width: 100%;
    min-height: var(--row-one-line);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    padding: 0 var(--space-8) 0 var(--space-16);
    background: var(--surface);
    color: var(--text);
    font: var(--type-label);
    text-align: start;
    text-decoration: none;
    cursor: pointer;
  }

  @media (hover: hover) and (pointer: fine) {
    .entry:hover {
      background: var(--hover-overlay);
    }
  }

  .entry:active {
    background: var(--pressed-overlay);
  }

  .entry-label {
    flex: 1;
    min-width: 0;
  }

  .chevron {
    display: inline-flex;
    color: var(--text-muted);
  }

  .devices {
    margin-inline: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface);
    container-type: inline-size;
  }

  .device + .device {
    border-top: 1px solid var(--border);
  }

  /* Name over meta on the left, Trennen at the row's end; on a phone Trennen takes its own
   * line under the meta, as the rows of the Papierkorb do. */
  .device {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas:
      'name action'
      'meta action';
    gap: 0 var(--space-16);
    align-items: center;
    min-height: var(--row-two-line);
    padding: var(--space-12) var(--space-8) var(--space-12) var(--space-16);
  }

  .device-name {
    grid-area: name;
    font: var(--type-label);
    overflow-wrap: anywhere;
  }

  .device-meta {
    grid-area: meta;
    color: var(--text-muted);
    font: var(--type-secondary);
    overflow-wrap: anywhere;
  }

  .device-action {
    grid-area: action;
    display: inline-flex;
  }

  @container (max-width: 479px) {
    .device {
      grid-template-columns: minmax(0, 1fr);
      grid-template-areas:
        'name'
        'meta'
        'action';
      padding-bottom: var(--space-4);
    }

    .device-action {
      justify-self: end;
    }
  }

  .skeleton {
    height: calc(var(--row-two-line) * 2);
    border-color: transparent;
    background: var(--border);
    opacity: 0.5;
  }

  .skeleton-line {
    display: block;
    width: 60%;
    height: var(--space-12);
    border-radius: var(--space-4);
    background: var(--border);
  }
</style>
