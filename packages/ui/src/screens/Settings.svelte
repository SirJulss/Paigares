<!--
  Einstellungen (docs/screens/settings.md). Pattern 5, Settings: one column of sections, every
  control saves itself (ui-ux-form: toggles take effect at once), a failure shows under its
  control and the old value stays. Only what Test 1 can do: Darstellung, Sprache, Schreiben.
-->
<script lang="ts">
  import type { PenPreset, Prefs, PrefsSet } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import themeIndex from 'virtual:paigares/themes';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import type { ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import IconButton from '../components/IconButton.svelte';
  import PenEditor from '../components/PenEditor.svelte';
  import Popover from '../components/Popover.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import { app } from '../lib/app.svelte';
  import type { Locale } from '../lib/locale';
  import { colourToken, penSummary, toolIcon } from '../lib/pens';
  import { router } from '../lib/router.svelte';
  import type { ThemeIndex, ThemeVariant } from '../lib/theme';
  import Icon from '../components/Icon.svelte';

  let { ctx, locale }: { ctx: ActionContext; locale: Locale } = $props();

  const themes: ThemeIndex = themeIndex;
  const back = actionById('nav.back');
  const uid = $props.id();
  const prefs = $derived(app.prefs);
  const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

  let failedAt: string | undefined = $state();
  let loadFailed = $state(false);
  let editing: number | undefined = $state();
  let systemDark = $state(matchMedia('(prefers-color-scheme: dark)').matches);
  const penButtons: (HTMLButtonElement | undefined)[] = $state([]);

  // The tone in use now: the card for it carries the accent ring.
  const activeTone = $derived(
    prefs?.appearance === 'light' || prefs?.appearance === 'dark'
      ? prefs.appearance
      : systemDark
        ? 'dark'
        : 'light',
  );
  const themeCards = $derived(
    prefs
      ? ([
          { tone: 'light', current: prefs.theme_light },
          { tone: 'dark', current: prefs.theme_dark },
        ] as const)
      : [],
  );
  const variants = (tone: 'light' | 'dark') => themes.variants.filter((v) => v.tone === tone);
  const themeLabel = (v: ThemeVariant) =>
    v.adjusted ? m.theme_adjusted({ name: v.name[locale] }) : v.name[locale];

  async function set(key: string, patch: PrefsSet) {
    failedAt = undefined;
    try {
      await app.setPrefs(patch);
    } catch {
      failedAt = key;
    }
  }

  function setPen(index: number, pen: PenPreset) {
    if (!prefs) return;
    const pens = [...prefs.pens] as Prefs['pens'];
    pens[index] = pen;
    void set('pens', { pens });
  }

  async function retry() {
    loadFailed = false;
    try {
      app.prefs = await app.core.call('prefs.get', {});
    } catch {
      loadFailed = true;
    }
  }

  onMount(() => {
    if (!app.prefs) void retry();
    const scheme = matchMedia('(prefers-color-scheme: dark)');
    const follow = (event: MediaQueryListEvent) => (systemDark = event.matches);
    scheme.addEventListener('change', follow);
    const unprovide = provide('nav.back', () => router.back());
    return () => {
      scheme.removeEventListener('change', follow);
      unprovide();
    };
  });
</script>

{#snippet error(key: string)}
  {#if failedAt === key}<p class="error" role="alert">{m.settings_save_error()}</p>{/if}
{/snippet}

<main class="screen-page settings" aria-labelledby="{uid}-title">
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
    <h1 id="{uid}-title">{m.settings_title()}</h1>
  </header>

  {#if loadFailed}
    <section class="screen-frame">
      <div class="screen-message" role="alert" data-place="content">
        <p>{m.error_generic()}</p>
        <div class="actions">
          <Button variant="secondary" onclick={retry}>{m.action_retry()}</Button>
        </div>
      </div>
    </section>
  {:else if prefs}
    <section class="section" aria-labelledby="{uid}-appearance">
      <h2 id="{uid}-appearance">{m.settings_appearance()}</h2>
      <Segmented
        label={m.appearance_mode()}
        options={[
          { value: 'auto', label: m.appearance_system() },
          { value: 'light', label: m.appearance_light() },
          { value: 'dark', label: m.appearance_dark() },
        ]}
        value={prefs.appearance}
        onchange={(appearance) => void set('appearance', { appearance })}
      />
      {@render error('appearance')}
      <div class="themes">
        {#each themeCards as { tone, current } (tone)}
          <div class="theme-card">
            <div class={['sample', { active: activeTone === tone }]} aria-hidden="true">
              <span class="paper" data-theme={current}>
                <span class="stroke ink"></span>
                <span class="stroke blue"></span>
                <span class="stroke red"></span>
              </span>
            </div>
            <label class="theme-field">
              <span>{tone === 'light' ? m.theme_light() : m.theme_dark()}</span>
              <select
                value={current}
                data-place="row"
                onchange={(event) =>
                  void set(
                    'theme',
                    tone === 'light'
                      ? { theme_light: event.currentTarget.value }
                      : { theme_dark: event.currentTarget.value },
                  )}
              >
                {#each variants(tone) as variant (variant.id)}
                  <option value={variant.id}>{themeLabel(variant)}</option>
                {/each}
              </select>
            </label>
          </div>
        {/each}
      </div>
      {@render error('theme')}
    </section>

    <section class="section" aria-labelledby="{uid}-language">
      <h2 id="{uid}-language">{m.settings_language()}</h2>
      <Segmented
        label={m.settings_language()}
        hideLabel
        describedby="{uid}-language-hint"
        options={[
          { value: 'system', label: m.language_system() },
          { value: 'de', label: m.language_de() },
          { value: 'en', label: m.language_en() },
        ]}
        value={prefs.language}
        onchange={(language) => void set('language', { language })}
      />
      <p class="hint" id="{uid}-language-hint">{m.language_hint()}</p>
      {@render error('language')}
    </section>

    <section class="section" aria-labelledby="{uid}-writing">
      <h2 id="{uid}-writing">{m.settings_writing()}</h2>

      <h3>{m.settings_pens()}</h3>
      <ul class="pens">
        {#each prefs.pens as pen, i (i)}
          <li>
            <button
              bind:this={penButtons[i]}
              type="button"
              class="pen-row"
              data-place="row"
              aria-haspopup="dialog"
              aria-expanded={editing === i}
              onclick={() => (editing = editing === i ? undefined : i)}
            >
              <span class="pen-icon">
                <Icon name={toolIcon(pen.tool)} />
                <span class="dot" style:background={colourToken(pen.colour)}></span>
              </span>
              <span class="pen-text">
                <span class="pen-name">{m.action_pen({ number: i + 1 })}</span>
                <span class="pen-meta">{penSummary(pen)}</span>
              </span>
              <span class="chevron"><Icon name="chevron-right" /></span>
            </button>
          </li>
        {/each}
      </ul>
      {@render error('pens')}

      <h3>{m.settings_gestures()}</h3>
      <div class="rows">
        <Switch
          label={m.gesture_taps()}
          checked={prefs.gestures.two_finger_undo}
          onchange={(on) =>
            void set('gestures', { gestures: { ...prefs.gestures, two_finger_undo: on } })}
        />
        <Switch
          label={m.gesture_barrel()}
          checked={prefs.gestures.barrel_erase}
          onchange={(on) =>
            void set('gestures', { gestures: { ...prefs.gestures, barrel_erase: on } })}
        />
      </div>
      {@render error('gestures')}

      <div class="field">
        <Segmented
          label={m.settings_hand()}
          describedby="{uid}-hand-hint"
          options={[
            { value: 'right', label: m.hand_right() },
            { value: 'left', label: m.hand_left() },
          ]}
          value={prefs.handedness}
          onchange={(handedness) => void set('handedness', { handedness })}
        />
        <p class="hint" id="{uid}-hand-hint">{m.hand_hint()}</p>
        {@render error('handedness')}
      </div>

      <div class="field">
        <Segmented
          label={m.settings_finger()}
          describedby="{uid}-finger-hint"
          options={[
            { value: 'auto', label: m.finger_auto() },
            { value: 'on', label: m.finger_on() },
          ]}
          value={prefs.finger_mode}
          onchange={(finger_mode) => void set('finger', { finger_mode })}
        />
        <p class="hint" id="{uid}-finger-hint">{m.finger_hint()}</p>
        {@render error('finger')}
      </div>

      {#if linux}
        <div class="field">
          <Segmented
            label={m.settings_pen_helper()}
            describedby="{uid}-helper-hint"
            options={[
              { value: 'auto', label: m.helper_auto() },
              { value: 'off', label: m.helper_off() },
            ]}
            value={prefs.pen_helper}
            onchange={(pen_helper) => void set('helper', { pen_helper })}
          />
          <p class="hint" id="{uid}-helper-hint">{m.helper_hint()}</p>
          {@render error('helper')}
        </div>
      {/if}
    </section>
  {:else}
    <div class="screen-frame" aria-busy="true"></div>
  {/if}
</main>

{#if editing !== undefined && prefs}
  {@const index = editing}
  <Popover
    anchor={penButtons[index]}
    label={m.action_pen({ number: index + 1 })}
    placement={{ side: 'below', align: 'start' }}
    onclose={() => (editing = undefined)}
  >
    <PenEditor
      pen={prefs.pens[index] ?? prefs.pens[0]}
      {locale}
      onchange={(pen) => setPen(index, pen)}
    />
  </Popover>
{/if}

<style>
  .section {
    margin-top: var(--space-32);
  }

  /* Children include the form components' own roots, hence :global. */
  .section > :global(* + *) {
    margin-top: var(--space-16);
  }

  h2 {
    font: var(--type-h3);
  }

  /* Group headings one step above the field labels (type-label), one below the section h2. */
  h3 {
    padding-top: var(--space-8);
    font: var(--type-h4);
  }

  .hint {
    max-width: 65ch;
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .field > :global(* + *) {
    margin-top: var(--space-8);
  }

  .error {
    color: var(--danger);
    font: var(--type-secondary);
  }

  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(calc(var(--space-64) * 4), 1fr));
    gap: var(--space-16);
  }

  /* The card sits on the current surface; only its page sample renders the chosen theme's
   * tokens (paper, three inks). The sample of the tone in use carries the accent ring. */
  .sample {
    display: flex;
    border-radius: var(--radius-paper);
  }

  .sample.active {
    outline: var(--focus-width) solid var(--accent);
    outline-offset: var(--focus-offset);
  }

  .sample .paper {
    display: grid;
    flex: 1;
    gap: var(--space-8);
    border: 1px solid var(--paper-edge);
    border-radius: var(--radius-paper);
    padding: var(--space-12);
    background: var(--paper);
  }

  .stroke {
    height: var(--space-4);
    border-radius: var(--radius-round);
  }

  .stroke.ink {
    width: 80%;
    background: var(--ink-ink);
  }

  .stroke.blue {
    width: 60%;
    background: var(--ink-blue);
  }

  .stroke.red {
    width: 40%;
    background: var(--ink-red);
  }

  .theme-field {
    display: grid;
    gap: var(--space-8);
    margin-top: var(--space-12);
    font: var(--type-label);
  }

  select {
    min-height: var(--size-target);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: 0 var(--space-8);
    background: var(--surface-raised);
    color: var(--text);
    font: var(--type-body);
  }

  .pens {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-float);
    background: var(--surface);
    overflow: hidden;
  }

  .pens li + li {
    border-top: 1px solid var(--border);
  }

  .pen-row {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    width: 100%;
    min-height: var(--row-two-line);
    margin: 0;
    border: 0;
    padding: var(--space-8) var(--space-16);
    background: none;
    color: var(--text);
    text-align: start;
    cursor: pointer;
  }

  .pen-row:focus-visible {
    outline-offset: calc(var(--focus-width) * -1);
  }

  @media (hover: hover) and (pointer: fine) {
    .pen-row:hover {
      background: var(--hover-overlay);
    }
  }

  .pen-icon {
    position: relative;
    display: inline-flex;
  }

  .dot {
    position: absolute;
    right: calc(var(--space-4) * -1);
    bottom: calc(var(--space-4) * -1);
    width: var(--space-12);
    height: var(--space-12);
    border: 1px solid var(--surface);
    border-radius: var(--radius-round);
    /* A ring in the strong border colour keeps dark highlighter dots at 3:1 on the surface. */
    box-shadow: 0 0 0 1px var(--border-strong);
  }

  .pen-text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  .chevron {
    display: inline-flex;
    color: var(--text-muted);
  }

  .pen-name {
    font: var(--type-label);
  }

  .pen-meta {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  .rows {
    display: grid;
    gap: var(--space-4);
  }
</style>
