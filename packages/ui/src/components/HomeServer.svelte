<!--
  The section Heimserver of Einstellungen (docs/screens/pair.md): where the device stands with
  its home server, the way in (Mit Heimserver verbinden) or the way to add another device
  (Weiteres Gerät koppeln), both rows with a chevron, and the paired devices. A device row is
  one target: tapping it asks to unpair that device, and on this device's own row to leave the
  home server. That cannot be undone, so a dialog names the device with Abbrechen focused
  (ui-ux-dialog); afterwards the row is gone, focus moves to the next row and a live region says
  so. Without a connection the list stays as it was last seen, read-only, under the time of the
  last sync; Paigares retries by itself, so Erneut versuchen is a quiet text action.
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
  import { forgetDevices, formatSynced, knownDevices, rememberDevices } from '../lib/server';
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
    try {
      const answer = await app.core.call('server.devices', {});
      rememberDevices(status.data, answer.devices);
      return answer.devices;
    } catch (error) {
      // Without a connection: the list as this device last saw it.
      const known = knownDevices(status.data);
      if (known) return known;
      throw error;
    }
  });
  const standing = $derived(status.data?.state);
  const name = $derived(status.data?.name ?? '');
  const online = $derived(standing === 'connected' || standing === 'connecting');
  /** The list is shown when connected, and read-only while the home server cannot answer. */
  const listed = $derived(online || standing === 'offline');

  let sheet = $state(false);
  let asking: { device: PairedDevice; index: number } | undefined = $state();
  let said = $state('');
  let list: HTMLUListElement | undefined = $state();

  /** The row's name: this device is "Dieses Gerät", its platform goes to the meta line. */
  const nameOf = (device: PairedDevice) => (device.this ? m.device_this() : device.name);
  const metaOf = (device: PairedDevice) => {
    const date = formatDate(device.paired, locale);
    return device.this
      ? m.device_this_meta({ name: device.name, date })
      : m.device_paired({ date });
  };
  /** What tapping the row does, as its accessible name: unpair it, or leave for this device. */
  const actionOf = (device: PairedDevice) =>
    device.this ? m.device_leave({ server: name }) : m.device_revoke_named({ name: device.name });

  const statusLine = $derived.by(() => {
    const s = status.data;
    if (!s) return '';
    switch (s.state) {
      case 'none':
        return m.server_none();
      case 'offline':
        return s.last_synced == null
          ? m.server_status_offline({ name })
          : m.server_status_offline_synced({ name, time: formatSynced(s.last_synced, locale) });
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
    const state = status.data?.state;
    if (state === 'connected' || state === 'connecting' || state === 'offline') {
      await devices.load();
    } else if (state === 'none' || state === 'revoked') {
      forgetDevices();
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
    const server = name;
    const left = await app.core.call('server.revoke_device', { device: device.id });
    devices.data = left.devices;
    if (device.this) {
      forgetDevices();
      said = m.device_left({ server });
      await status.load();
    } else {
      rememberDevices(status.data, left.devices);
      said = m.device_revoked({ name: device.name });
    }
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
      const state = event.status.state;
      // Connected: the list as it is now. Offline: keep what is shown, or the list last seen.
      if (state === 'connected' || (state === 'offline' && !devices.data)) void devices.load();
      if (state === 'none' || state === 'revoked') forgetDevices();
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
      variant="primary"
      data-action={retry.id}
      data-place="context"
      onclick={() => void reload()}
    >
      {labelOf(retry, locale)}
    </Button>
  {:else if status.data}
    <p class="line">{statusLine}</p>

    {#if standing === 'none' || standing === 'revoked'}
      <a
        class="screen-frame entry"
        href={hashOf({ name: 'pair' })}
        data-action={connect.id}
        data-place="row"
      >
        <span class="entry-label">{labelOf(connect, locale)}</span>
        <span class="chevron"><Icon name="chevron-right" /></span>
      </a>
    {:else if standing === 'offline'}
      <!-- Paigares tries again by itself; this only asks for it now. -->
      <span class="retry">
        <Button
          variant="link"
          data-action={retry.id}
          data-place="context"
          onclick={() => void tryAgain()}
        >
          {labelOf(retry, locale)}
        </Button>
      </span>
    {:else if online}
      <button
        type="button"
        class="screen-frame entry"
        data-action={pair.id}
        data-place="row"
        aria-haspopup="dialog"
        onclick={() => (sheet = true)}
      >
        <span class="entry-label">{labelOf(pair, locale)}</span>
        <span class="chevron"><Icon name="chevron-right" /></span>
      </button>
    {/if}

    {#if listed}
      <h3 id="{uid}-devices" tabindex="-1">{m.devices_title()}</h3>
      {#if devices.failed}
        <p class="line">{m.devices_offline()}</p>
      {:else if devices.data}
        <ul bind:this={list} class="screen-frame devices" aria-labelledby="{uid}-devices">
          {#each devices.data as device, index (device.id)}
            <li class="device">
              {#if online}
                <!-- The whole row is the target: the button's area covers it. Its name says
                     what tapping does; the meta line is its description. -->
                <button
                  type="button"
                  class="device-name"
                  data-action={revoke.id}
                  data-place="row"
                  aria-haspopup="dialog"
                  aria-label={actionOf(device)}
                  aria-describedby="{uid}-meta-{index}"
                  onclick={() => (asking = { device, index })}
                >
                  {nameOf(device)}
                </button>
                <span class="device-meta" id="{uid}-meta-{index}">{metaOf(device)}</span>
                <span class="chevron"><Icon name="chevron-right" /></span>
              {:else}
                <span class="device-name">{nameOf(device)}</span>
                <span class="device-meta">{metaOf(device)}</span>
              {/if}
            </li>
          {/each}
        </ul>
      {:else if devices.slow}
        <!-- Two rows in the devices' own places, so the list does not move when they arrive. -->
        <ul class="screen-frame devices" aria-hidden="true">
          {#each [0, 1] as row (row)}
            <li class="device">
              <span class="device-name bar"></span>
              <span class="device-meta bar"></span>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  {:else if status.slow}
    <span class="skeleton-line" aria-hidden="true"></span>
  {/if}

  <!-- One polite live region for what happened to a device. -->
  <p class="visually-hidden" aria-live="polite">{said}</p>
</section>

{#if sheet}
  <PairSheet {locale} address={status.data?.address ?? ''} onclose={() => (sheet = false)} />
{/if}

{#if asking}
  <ConfirmDialog
    title={asking.device.this
      ? m.device_leave_title({ server: name })
      : m.device_revoke_title({ name: asking.device.name })}
    body={asking.device.this ? m.device_revoke_this_body() : m.device_revoke_body()}
    confirm={asking.device.this
      ? m.device_leave_confirm({ server: name })
      : m.device_revoke_named({ name: asking.device.name })}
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

  /* An entry row: the whole row is the target, a chevron says it leads on (as the pen rows). It
     and the devices stand in the lists' own frame (base.css), as Stift and Textmarker do. */
  .entry {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    width: 100%;
    min-height: var(--row-one-line);
    padding: 0 var(--space-8) 0 var(--space-16);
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
    margin-bottom: 0;
    padding: 0;
    list-style: none;
  }

  .device + .device {
    border-top: 1px solid var(--border);
  }

  /* Name over meta on the left, the chevron at the row's end, on phones too: a two-line row of
   * 72 dp. The button holds the name and stretches its area over the whole row. */
  .device {
    position: relative;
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

  button.device-name {
    /* The box reaches over the row's padding (and the meta line's rows), so the target itself
       measures the row's height, not the text's; the text stays where it was. */
    margin: calc(var(--space-12) * -1) 0 calc(var(--space-12) * -1) calc(var(--space-16) * -1);
    border: 0;
    padding: var(--space-12) 0 var(--space-12) var(--space-16);
    background: none;
    color: var(--text);
    text-align: start;
    cursor: pointer;
  }

  button.device-name::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
  }

  /* The ring goes around the row, the area the button covers. */
  button.device-name:focus-visible {
    outline: none;
  }

  .device:has(> button:focus-visible) {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(var(--focus-width) * -1);
  }

  @media (hover: hover) and (pointer: fine) {
    .device:has(> button:hover) {
      background: var(--hover-overlay);
    }
  }

  .device:has(> button:active) {
    background: var(--pressed-overlay);
  }

  .device .chevron {
    grid-area: action;
  }

  /* The quiet retry: a text action, its hit area lined up with the status line's text. */
  .retry {
    display: flex;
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

  /* A skeleton line: the text's line box with a 12 px bar in its middle, as in the library. */
  .bar {
    display: flex;
    align-items: center;
    width: 40%;
    height: 1lh;
  }

  .device-meta.bar {
    width: 24%;
  }

  .bar::before {
    flex: 1;
    height: var(--space-12);
    border-radius: var(--space-4);
    background: var(--skeleton);
    content: '';
  }

  .skeleton-line {
    display: block;
    width: 60%;
    height: var(--space-12);
    border-radius: var(--space-4);
    background: var(--skeleton);
  }
</style>
