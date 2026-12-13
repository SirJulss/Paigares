<!--
  The pen editor: pen type, colour and width of one saved pen (plan: "Antippen des aktiven Stifts
  öffnet Farbe, Breite, Werkzeug"). Used in the editor's pen popover and in Einstellungen. Every
  change applies at once. Pen type and colour are content choices; the width slider is the one
  control (counting rule for context surfaces).
-->
<script lang="ts">
  import type { PenColour, PenPreset } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { formatNumber } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import {
    colourName,
    colourToken,
    HIGHLIGHTERS,
    INKS,
    sameColour,
    toolIcon,
    toolName,
    TOOLS,
    widthInMm,
    WIDTH_RANGE,
    withTool,
  } from '../lib/pens';
  import Icon from './Icon.svelte';

  interface Props {
    pen: PenPreset;
    locale: Locale;
    onchange: (pen: PenPreset) => void;
  }

  let { pen, locale, onchange }: Props = $props();
  const uid = $props.id();

  const colours = $derived<PenColour[]>(
    pen.tool === 'highlighter'
      ? HIGHLIGHTERS.map((highlighter) => ({ highlighter }))
      : INKS.map((ink) => ({ ink })),
  );
  const range = $derived(WIDTH_RANGE[pen.tool]);
  const mm = $derived(formatNumber(widthInMm(pen.width), locale));
</script>

<div class="editor">
  <fieldset>
    <legend>{m.pen_type()}</legend>
    <div class="tools">
      {#each TOOLS as tool (tool)}
        <label class={['tool', { checked: tool === pen.tool }]} data-place="row">
          <input
            type="radio"
            name="{uid}-tool"
            checked={tool === pen.tool}
            onchange={() => onchange(withTool(pen, tool))}
          />
          <Icon name={toolIcon(tool)} size="menu" />
          <span>{toolName(tool)}</span>
        </label>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend>{m.action_colour()}<span class="value">{colourName(pen.colour)}</span></legend>
    <div class="swatches">
      {#each colours as colour (JSON.stringify(colour))}
        <label class="swatch" data-place="row">
          <input
            type="radio"
            name="{uid}-colour"
            aria-label={colourName(colour)}
            checked={sameColour(colour, pen.colour)}
            onchange={() => onchange({ ...pen, colour })}
          />
          <span class="dot" style:background={colourToken(colour)}></span>
        </label>
      {/each}
    </div>
  </fieldset>

  <div class="width">
    <label for="{uid}-width">{m.pen_width()}</label>
    <output for="{uid}-width">{m.pen_width_value({ mm })}</output>
    <input
      id="{uid}-width"
      type="range"
      min={range.min}
      max={range.max}
      step={range.step}
      value={pen.width}
      aria-valuetext={m.pen_width_value({ mm })}
      data-place="context"
      onchange={(event) => onchange({ ...pen, width: Number(event.currentTarget.value) })}
    />
  </div>
  {#if pen.tool === 'fountain'}<p class="note">{m.pen_pressure_note()}</p>{/if}
</div>

<style>
  .editor {
    display: grid;
    gap: var(--space-16);
    width: min(calc(100vw - 2 * var(--space-24)), calc(var(--space-64) * 5));
  }

  fieldset {
    margin: 0;
    border: 0;
    padding: 0;
    min-width: 0;
  }

  legend,
  .width label {
    display: flex;
    gap: var(--space-8);
    margin-bottom: var(--space-8);
    padding: 0;
    font: var(--type-label);
  }

  .value,
  output {
    color: var(--text-muted);
    font: var(--type-body);
    font-variant-numeric: tabular-nums;
  }

  .tools {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-4);
  }

  .tool {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: var(--size-target);
    border-radius: var(--radius-control);
    padding: 0 var(--space-8);
    cursor: pointer;
  }

  .tool.checked {
    background: var(--accent-soft);
    color: var(--accent);
  }

  @media (hover: hover) and (pointer: fine) {
    .tool:not(.checked):hover {
      background: var(--hover-overlay);
    }
  }

  input[type='radio'] {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  .tool:has(input:focus-visible),
  .swatch:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--focus-offset);
  }

  .swatches {
    display: flex;
    flex-wrap: wrap;
  }

  .swatch {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--size-target);
    height: var(--size-target);
    border-radius: var(--radius-round);
    cursor: pointer;
  }

  /* The swatch: the ink itself on the paper colour, ringed when chosen. */
  .dot {
    width: var(--space-24);
    height: var(--space-24);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-round);
  }

  .swatch:has(input:checked) .dot {
    box-shadow:
      0 0 0 var(--space-4) var(--surface-raised),
      0 0 0 calc(var(--space-4) + var(--focus-width)) var(--text);
  }

  .width {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
  }

  .width input {
    grid-column: 1 / -1;
    width: 100%;
    min-height: var(--size-target);
    margin: 0;
    accent-color: var(--accent);
  }

  .note {
    color: var(--text-muted);
    font: var(--type-secondary);
  }
</style>
