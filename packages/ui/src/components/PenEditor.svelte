<!--
  The pen editor: pen type, colour and width of one saved pen (plan: "Antippen des aktiven Stifts
  öffnet Farbe, Breite, Werkzeug"). Used in the editor's pen popover and in Einstellungen. Every
  change applies at once. Pen type and colour are content choices; the width slider is the one
  control (counting rule for context surfaces).
  Stiftart is one segmented control (four segments in one frame); the seven inks keep one row at
  every width. In the popover the editor stays compact; in Einstellungen (`wide`) it takes the
  width of its row and, from 560 px, splits into two columns: Stiftart beside Farbe and Breite;
  from 660 px, Stiftart (four segments in a row) runs across the top over Farbe and Breite.
-->
<script lang="ts">
  import type { PenColour, PenPreset } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { formatNumber } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import {
    colourName,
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
  import { swatchToken } from './swatch';

  interface Props {
    pen: PenPreset;
    locale: Locale;
    onchange: (pen: PenPreset) => void;
    /** Einstellungen: fill the row, two columns when there is room, with the pressure note. */
    wide?: boolean;
  }

  let { pen, locale, onchange, wide = false }: Props = $props();
  const uid = $props.id();

  const colours = $derived<PenColour[]>(
    pen.tool === 'highlighter'
      ? HIGHLIGHTERS.map((highlighter) => ({ highlighter }))
      : INKS.map((ink) => ({ ink })),
  );
  const range = $derived(WIDTH_RANGE[pen.tool]);
  const mm = $derived(formatNumber(widthInMm(pen.width), locale));
</script>

<div class={['editor', { wide }]}>
  <div class="body">
    <fieldset class="type">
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
      {#if wide && pen.tool === 'fountain'}<p class="note">{m.pen_pressure_note()}</p>{/if}
    </fieldset>

    <fieldset class="colour">
      <!-- No colour name beside the heading: the chosen swatch shows it, and the default's name
           "Tinte" read as a second heading (fresh beauty round of 13 December 2026). -->
      <legend>{m.action_colour()}</legend>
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
            <span class="dot" style:background={swatchToken(colour)}></span>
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
  </div>
</div>

<style>
  .body {
    display: grid;
    gap: var(--space-16);
  }

  .editor {
    width: min(calc(100vw - 2 * var(--space-24)), calc(var(--space-64) * 5));
  }

  .editor.wide {
    width: auto;
    container-type: inline-size;
  }

  /* Two columns where the row is wide enough: Stiftart on the left, Farbe and Breite on the
     right, so the open card is not half empty. */
  @container (min-width: 560px) {
    .wide .body {
      grid-template-columns: 1fr 1fr;
      gap: var(--space-16) var(--space-32);
      align-items: start;
    }

    .wide .type {
      grid-row: span 2;
    }
  }

  /* Where the four pen types fit in one row, Stiftart runs across the top and Farbe and Breite
     share the row below, so both columns end together and no empty band stays under Stiftart. */
  @container (min-width: 660px) {
    .wide .type {
      grid-column: 1 / -1;
      grid-row: auto;
    }

    .wide .tools {
      grid-template-columns: repeat(4, 1fr);
    }

    .wide .tool:nth-child(n + 2) {
      box-shadow: inset 1px 0 0 var(--border);
    }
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

  output {
    color: var(--text-muted);
    font: var(--type-body);
    font-variant-numeric: tabular-nums;
  }

  /* One segmented control: one frame, hairlines between the four segments (two by two). */
  .tools {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    overflow: hidden;
  }

  .tool {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-height: var(--size-target);
    padding: 0 var(--space-12);
    font: var(--type-label);
    cursor: pointer;
  }

  /* Hairlines drawn inside the segments, so every segment keeps a full target. */
  .tool:nth-child(2) {
    box-shadow: inset 1px 0 0 var(--border);
  }

  .tool:nth-child(3) {
    box-shadow: inset 0 1px 0 var(--border);
  }

  .tool:nth-child(4) {
    box-shadow:
      inset 1px 0 0 var(--border),
      inset 0 1px 0 var(--border);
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

  .tool:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(var(--focus-width) * -1);
  }

  .swatch:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--focus-offset);
  }

  /* The seven inks in one row at every width: the 48 px hit areas reach into the surface's
     padding by half a dot's inset, so the first and last dot still line up with the text. */
  .swatches {
    display: flex;
    flex-wrap: nowrap;
    margin-inline: calc(var(--space-12) * -1);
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

  /* The swatch: the ink itself, or the highlighter's bright base colour on light and dark (E8),
     always in its border-strong ring (the ring carries the 3:1 where a light colour does not);
     a second ring marks the chosen one. */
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
    margin-top: var(--space-8);
    color: var(--text-muted);
    font: var(--type-secondary);
  }
</style>
