<!--
  Einstellungen (docs/screens/settings.md). Pattern 5, Settings: one column of sections, every
  control saves itself (ui-ux-form: toggles take effect at once), a failure shows under its
  control and the old value stays. Darstellung, Sprache, Schreiben, and since Test 2 Heimserver
  (a component of its own).
-->
<script lang="ts">
  import type { Highlighter, Pen, PrefsSet } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount, tick } from 'svelte';
  import themeIndex from 'virtual:paigares/themes';
  import { provide } from '../actions/handlers';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import type { ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import HomeServer from '../components/HomeServer.svelte';
  import IconButton from '../components/IconButton.svelte';
  import PenEditor from '../components/PenEditor.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import { app } from '../lib/app.svelte';
  import { inTauri } from '../lib/connect';
  import type { Locale } from '../lib/locale';
  import {
    dotColour,
    highlighterStyle,
    highlighterSummary,
    penStyle,
    penSummary,
    toolIcon,
  } from '../lib/pens';
  import { router } from '../lib/router.svelte';
  import type { ThemeIndex, ThemeVariant } from '../lib/theme';
  import Icon from '../components/Icon.svelte';

  let { ctx, locale }: { ctx: ActionContext; locale: Locale } = $props();

  const themes: ThemeIndex = themeIndex;
  const back = actionById('nav.back');
  const uid = $props.id();
  const prefs = $derived(app.prefs);
  // The pen helper runs only in the desktop app on Linux; the browser and Android have nothing
  // to set (docs/screens/settings.md).
  const linux =
    inTauri() && /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

  let failedAt: string | undefined = $state();
  // The app loads the preferences at start, next to this screen's mount; until they are there
  // the header stands and the skeleton follows.
  const loadFailed = $derived(!prefs && app.prefsFailed);
  let editing: number | undefined = $state();
  /** The sticky header shows its edge only while the page scrolls under it, as on Kurs. */
  let scrolled = $state(false);
  const penButtons: (HTMLButtonElement | undefined)[] = $state([]);

  // Only the theme the chosen appearance uses; System uses both.
  const themeCards = $derived(
    prefs
      ? [
          { tone: 'light' as const, current: prefs.theme_light },
          { tone: 'dark' as const, current: prefs.theme_dark },
        ].filter(({ tone }) => prefs.appearance === 'auto' || prefs.appearance === tone)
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

  /** The two rows Stift and Textmarker (owner decision of 19 December 2026). */
  const writingRows = $derived(
    prefs
      ? [
          {
            name: m.action_pen(),
            summary: penSummary(prefs.pen),
            style: penStyle(prefs.pen),
          },
          {
            name: m.action_highlighter(),
            summary: highlighterSummary(prefs.highlighter),
            style: highlighterStyle(prefs.highlighter),
          },
        ]
      : [],
  );

  function setWriting(patch: { pen: Pen } | { highlighter: Highlighter }) {
    void set('pens', patch);
  }

  // One row open at a time. An opened row scrolls just far enough to show its editor (on a
  // phone it unfolds below the fold), and never past its own top: the header stays at the top
  // with Zurück and the title, and the page's scroll padding keeps the row clear of it (bar
  // round 2 of 20 December 2026: the title went off screen). 'nearest' does nothing when the row
  // is already in view, and the jump is instant, so reduced motion needs no branch.
  async function toggle(index: number) {
    editing = editing === index ? undefined : index;
    if (editing === undefined) return;
    await tick();
    document
      .getElementById(`${uid}-pen-${index}`)
      ?.closest('li')
      ?.scrollIntoView({ block: 'nearest', behavior: 'instant' });
  }

  function retry() {
    void app.loadPrefs();
  }

  // Escape on the open row or inside its pen editor folds it and returns focus to its row.
  function foldOnEscape(event: KeyboardEvent) {
    if (event.key !== 'Escape' || editing === undefined) return;
    const target = event.target as HTMLElement | null;
    const inside =
      target === penButtons[editing] ||
      target?.closest?.(`#${CSS.escape(`${uid}-pen-${editing}`)}`);
    if (!inside) return;
    event.preventDefault();
    penButtons[editing]?.focus();
    editing = undefined;
  }

  onMount(() => {
    if (!app.prefs && app.prefsFailed) retry();
    return provide('nav.back', () => router.back());
  });
</script>

<svelte:window onkeydown={foldOnEscape} onscroll={() => (scrolled = scrollY > 0)} />

{#snippet error(key: string)}
  {#if failedAt === key}<p class="error" role="alert">{m.settings_save_error()}</p>{/if}
{/snippet}

<main class="screen-page settings" aria-labelledby="{uid}-title">
  <header class={['screen-header', { scrolled }]}>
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
    <!-- page.error, the editor's pattern (bar round of 20 December 2026): what failed as a
         heading, what is safe under it, and the filled Erneut versuchen; no card around it. -->
    <section class="load-error" aria-labelledby="{uid}-error">
      <div class="screen-message" role="alert" data-place="content">
        <h2 id="{uid}-error">{m.settings_error_title()}</h2>
        <p>{m.settings_load_error()}</p>
        <div class="actions">
          <Button variant="primary" onclick={retry}>{m.action_retry()}</Button>
        </div>
      </div>
    </section>
  {:else if prefs}
    <section class="section" aria-labelledby="{uid}-appearance">
      <h2 id="{uid}-appearance">{m.settings_appearance()}</h2>
      <Segmented
        label={m.appearance_mode()}
        hideLabel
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
            <label class="theme-name" for="{uid}-theme-{tone}">
              {tone === 'light' ? m.theme_light() : m.theme_dark()}
            </label>
            <!-- The app's own field: the native arrow gives way to the chevron the pen rows use,
                 and the theme's swatch (its paper with three of its inks) leads inside the field
                 as its icon, small, so it reads as part of the field, not as a button. -->
            <span class="select">
              <span class="sample" data-theme={current} aria-hidden="true">
                <span class="stroke ink"></span>
                <span class="stroke blue"></span>
                <span class="stroke red"></span>
              </span>
              <select
                id="{uid}-theme-{tone}"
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
              <span class="select-chevron"><Icon name="chevron-right" /></span>
            </span>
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

      <ul class="pens">
        {#each writingRows as row, i (i)}
          <li>
            <button
              bind:this={penButtons[i]}
              type="button"
              class="pen-row"
              data-place="row"
              aria-controls="{uid}-pen-{i}"
              aria-expanded={editing === i}
              onclick={() => void toggle(i)}
            >
              <span class="pen-icon">
                <Icon name={toolIcon(row.style.tool)} />
                <span class="dot" style:background={dotColour(row.style.colour)}></span>
              </span>
              <!-- Open, the editor below shows the kind, the colour and the width: the summary
                   would say them a second time (bar round 2 of 20 December 2026). -->
              <span class="pen-text">
                <span class="pen-name">{row.name}</span>
                {#if editing !== i}<span class="pen-meta">{row.summary}</span>{/if}
              </span>
              <span class={['chevron', { open: editing === i }]}>
                <Icon name="chevron-right" />
              </span>
            </button>
            {#if editing === i}
              <!-- The editor opens in place under its row (disclosure), so it never covers
                   another section; Escape folds it and returns focus to the row. -->
              <div class="pen-editor" id="{uid}-pen-{i}" role="group" aria-label={row.name}>
                {#if i === 0}
                  <PenEditor pen={prefs.pen} {locale} wide onpen={(pen) => setWriting({ pen })} />
                {:else}
                  <PenEditor
                    highlighter={prefs.highlighter}
                    {locale}
                    wide
                    onhighlighter={(highlighter) => setWriting({ highlighter })}
                  />
                {/if}
              </div>
            {/if}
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

    <!-- Heimserver: its own data (the status and the devices), so it loads by itself and a
         failure there never hides the settings above (docs/screens/pair.md). -->
    <HomeServer {locale} />
  {:else}
    <!-- page.loading: the header stays usable; the skeleton appears after 100 ms (CSS delay, no
         timer) and takes the ready layout, so nothing moves when the preferences arrive (bar
         round of 20 December 2026): Darstellung with its segmented control at its real width
         (the real names, unseen) over one theme field, Sprache with its control and hint,
         Schreiben with the two rows Stift and Textmarker. A named section
         is a region, so its name is allowed (axe aria-prohibited-attr). -->
    <section class="loading" aria-busy="true" aria-label={m.settings_title()}>
      <div class="section" aria-hidden="true">
        <span class="sk-line sk-h2"><span></span></span>
        <span class="sk-segments">
          <span>{m.appearance_system()}</span>
          <span>{m.appearance_light()}</span>
          <span>{m.appearance_dark()}</span>
        </span>
        <div class="theme-card">
          <span class="sk-line sk-label"><span></span></span>
          <span class="sk-field"></span>
        </div>
      </div>
      <div class="section" aria-hidden="true">
        <span class="sk-line sk-h2"><span></span></span>
        <span class="sk-segments">
          <span>{m.language_system()}</span>
          <span>{m.language_de()}</span>
          <span>{m.language_en()}</span>
        </span>
        <span class="sk-line sk-hint"><span></span></span>
      </div>
      <div class="section" aria-hidden="true">
        <span class="sk-line sk-h2"><span></span></span>
        <span class="pens sk-rows">
          <span class="sk-row"><span></span><span></span></span>
          <span class="sk-row"><span></span><span></span></span>
        </span>
      </div>
    </section>
  {/if}
</main>

<style>
  /* The header stays at the top while the page scrolls under it, so Zurück is always in reach,
     also when an opened row brings its editor into view (bar round 2 of 20 December 2026). Only
     the hairline's colour changes once the page scrolls: nothing moves. */
  .screen-header {
    position: sticky;
    z-index: var(--z-sticky);
    top: 0;
    border-bottom: 1px solid transparent;
    background: var(--bg);
  }

  .screen-header.scrolled {
    border-bottom-color: var(--border);
  }

  /* What scrolls into view, an opened row or a focused control, stays clear of the header. */
  :global(html:has(main.settings)) {
    scroll-padding-top: calc(var(--bar-top) + var(--space-8));
  }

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

  /* The group heading (Gesten) shares the field labels' type (Schreibhand, Mit dem Finger
   * schreiben); the extra space above it marks the group. Four type sizes on the screen. */
  h3 {
    padding-top: var(--space-8);
    font: var(--type-label);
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

  /* Each card reads top to bottom as one unit: the name over the swatch and the select. */
  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(calc(var(--space-64) * 4), 1fr));
    gap: var(--space-16);
  }

  .theme-card {
    display: grid;
    gap: var(--space-8);
    min-width: 0;
  }

  .theme-name {
    font: var(--type-label);
  }

  /* The swatch renders the chosen theme's tokens (paper, three inks as dots) in a small chip at
   * the field's start, the field's leading icon; it is a picture, the field around it is the
   * control. Kept this small, a light paper stays a small spot in dark mode. */
  .sample {
    position: absolute;
    inset-block: 0;
    inset-inline-start: var(--space-12);
    display: flex;
    align-items: center;
    gap: calc(var(--space-4) / 2);
    height: var(--space-24);
    margin-block: auto;
    border: 1px solid var(--paper-edge);
    border-radius: calc(var(--radius-control) / 2);
    padding: 0 var(--space-4);
    background: var(--paper);
    pointer-events: none;
  }

  .stroke {
    width: calc(var(--space-4) * 1.5);
    height: calc(var(--space-4) * 1.5);
    border-radius: var(--radius-round);
  }

  .stroke.ink {
    background: var(--ink-ink);
  }

  .stroke.blue {
    background: var(--ink-blue);
  }

  .stroke.red {
    background: var(--ink-red);
  }

  /* The theme field: the native arrow is replaced by the app's chevron, turned down, at the
   * field's end; the whole field stays the native select (keyboard, screen readers, the
   * platform's own list). */
  .select {
    position: relative;
    display: grid;
  }

  select {
    appearance: none;
    min-height: var(--size-target);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: 0 calc(var(--space-16) + var(--size-icon)) 0 calc(var(--space-32) + var(--space-24));
    background: var(--surface-raised);
    color: var(--text);
    font: var(--type-body);
    cursor: pointer;
  }

  select:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--focus-offset);
  }

  .select-chevron {
    position: absolute;
    inset-block: 0;
    inset-inline-end: var(--space-8);
    display: inline-flex;
    align-items: center;
    color: var(--text-muted);
    pointer-events: none;
    transform: rotate(90deg);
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
    /* The ink, or a highlighter's bright base colour (E8); the ring in the strong border colour
     * gives every dot 3:1 on the surface where the colour alone does not. */
    box-shadow: 0 0 0 1px var(--border-strong);
  }

  .pen-text {
    display: grid;
    flex: 1;
    min-width: 0;
  }

  /* The chevron points down: the row unfolds in place (a disclosure), it does not lead to
   * another page; open, it points up. */
  .chevron {
    display: inline-flex;
    color: var(--text-muted);
    transform: rotate(90deg);
  }

  .pen-name {
    font: var(--type-label);
  }

  .pen-meta {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  /* The switches end on the same right edge as the Stift and Textmarker card and the theme
   * fields; only the label text keeps the measure. */
  .rows {
    display: grid;
    gap: var(--space-4);
  }

  /* A group heading sits close to what it names: the first Gesten label 8 px below it, since a
   * switch row is a full target with its label centred in it. */
  .section > .rows {
    margin-top: 0;
  }

  .rows :global(.text) {
    max-width: 65ch;
  }

  .load-error {
    margin-top: var(--space-32);
  }

  .load-error .screen-message {
    padding: 0;
  }

  .chevron.open {
    transform: rotate(-90deg);
  }

  .pen-editor {
    border-top: 1px solid var(--border);
    padding: var(--space-16);
  }

  .loading {
    animation: settings-appear 0s linear var(--motion-100) both;
  }

  /* The skeleton's parts take the height of what they stand for (a text line's line box, a
     control's target, a row's height) and draw a quiet block inside it. */
  .sk-line {
    display: flex;
    align-items: center;
  }

  .sk-line > span,
  .sk-row > span {
    display: block;
    height: var(--space-12);
    border-radius: var(--radius-control);
    background: var(--border);
  }

  .sk-h2 {
    height: var(--type-h3-line);
  }

  .sk-h2 > span {
    width: calc(var(--space-64) * 2);
    height: var(--space-16);
  }

  .sk-label {
    height: var(--type-body-line);
  }

  .sk-label > span {
    width: calc(var(--space-64) * 1.5);
  }

  .sk-hint {
    height: var(--type-secondary-line);
  }

  .sk-hint > span {
    width: min(100%, calc(var(--space-64) * 5.5));
  }

  /* A segmented control at its real width: the real names in the real type and padding, unseen,
     inside the frame's 1 px. */
  .sk-segments {
    display: inline-flex;
    max-width: 100%;
    border: 1px solid transparent;
    border-radius: var(--radius-control);
    background: var(--border);
    color: transparent;
  }

  .sk-segments > span {
    display: inline-flex;
    align-items: center;
    min-height: var(--size-target);
    padding: 0 var(--space-16);
    font: var(--type-label);
    white-space: nowrap;
  }

  .sk-field {
    display: block;
    height: var(--size-target);
    border-radius: var(--radius-control);
    background: var(--border);
  }

  .sk-row {
    display: grid;
    align-content: center;
    gap: var(--space-8);
    min-height: var(--row-two-line);
    padding: var(--space-8) var(--space-16) var(--space-8)
      calc(var(--space-16) * 2 + var(--size-icon));
  }

  .sk-row + .sk-row {
    border-top: 1px solid var(--border);
  }

  .sk-row > span:first-child {
    width: calc(var(--space-64) * 1.5);
  }

  .sk-row > span:last-child {
    width: calc(var(--space-64) * 2);
  }

  @keyframes settings-appear {
    from {
      opacity: 0;
    }
  }
</style>
