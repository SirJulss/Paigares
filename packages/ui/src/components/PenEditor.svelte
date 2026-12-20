<!--
  The editor of the Stift or the Textmarker (owner decision of 19 December 2026, editor.md
  "Popovers and surfaces"; settings.md "Schreiben"). Used in the editor's popovers and in
  Einstellungen. Every change applies at once. Stiftart and Farbe are content choices; the width
  slider is the one control (counting rule for context surfaces).
  The Stift: Stiftart (Füller, Kugelschreiber, Bleistift) as one segmented control in one row,
  Farbe (the seven inks in one row at every width) and Breite. The Textmarker: the same frame and
  order without Stiftart, with its five colours as their bright base colour (E8).
  In the popover the editor stays compact; in Einstellungen (`wide`) it takes the width of its
  row and, from 560 px, splits into two columns: Stiftart beside Farbe and Breite; from 660 px,
  Stiftart runs across the top over Farbe and Breite.
-->
<script lang="ts">
  import type { Highlighter, Pen, PenColour } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { formatNumber } from '../lib/format';
  import type { Locale } from '../lib/locale';
  import {
    colourName,
    HIGHLIGHTERS,
    INKS,
    PEN_KINDS,
    sameColour,
    toolIcon,
    toolName,
    widthInMm,
    WIDTH_RANGE,
    withKind,
  } from '../lib/pens';
  import Icon from './Icon.svelte';
  import { swatchToken } from './swatch';

  type Props = {
    locale: Locale;
    /** Einstellungen: fill the row, two columns when there is room, with the pressure note. */
    wide?: boolean;
  } & (
    | { pen: Pen; onpen: (pen: Pen) => void; highlighter?: never; onhighlighter?: never }
    | {
        highlighter: Highlighter;
        onhighlighter: (highlighter: Highlighter) => void;
        pen?: never;
        onpen?: never;
      }
  );

  let props: Props = $props();
  const uid = $props.id();

  const pen = $derived(props.pen);
  const tool = $derived(props.pen ? props.pen.kind : 'highlighter');
  const colour = $derived<PenColour>(
    props.pen ? { ink: props.pen.ink } : { highlighter: props.highlighter.colour },
  );
  const width = $derived(props.pen ? props.pen.width : props.highlighter.width);
  const colours = $derived<PenColour[]>(
    props.pen ? INKS.map((ink) => ({ ink })) : HIGHLIGHTERS.map((highlighter) => ({ highlighter })),
  );
  const range = $derived(WIDTH_RANGE[tool]);
  const mm = $derived(formatNumber(widthInMm(width), props.locale));

  function pick(next: PenColour) {
    if (props.pen && 'ink' in next) props.onpen({ ...props.pen, ink: next.ink });
    else if (props.highlighter && 'highlighter' in next) {
      props.onhighlighter({ ...props.highlighter, colour: next.highlighter });
    }
  }

  function setWidth(next: number) {
    if (props.pen) props.onpen({ ...props.pen, width: next });
    else props.onhighlighter({ ...props.highlighter, width: next });
  }
</script>

<div class={['editor', { wide: props.wide, marker: !pen }]}>
  <div class="body">
    {#if pen}
      <fieldset class="type">
        <legend>{m.pen_type()}</legend>
        <div class="kinds">
          {#each PEN_KINDS as kind (kind)}
            <label class={['kind', { checked: kind === pen.kind }]} data-place="row">
              <input
                type="radio"
                name="{uid}-kind"
                checked={kind === pen.kind}
                onchange={() => props.onpen?.(withKind(pen, kind))}
              />
              <Icon name={toolIcon(kind)} size="menu" />
              <span>{toolName(kind)}</span>
            </label>
          {/each}
        </div>
        {#if props.wide && pen.kind === 'fountain'}<p class="note">{m.pen_pressure_note()}</p>{/if}
      </fieldset>
    {/if}

    <fieldset class="colour">
      <!-- No colour name beside the heading: the chosen swatch shows it, and the default's name
           "Tinte" read as a second heading (fresh beauty round of 13 December 2026). -->
      <legend>{m.action_colour()}</legend>
      <div class="swatches">
        {#each colours as option (JSON.stringify(option))}
          <label class="swatch" data-place="row">
            <input
              type="radio"
              name="{uid}-colour"
              aria-label={colourName(option)}
              checked={sameColour(option, colour)}
              onchange={() => pick(option)}
            />
            <span class="dot" style:background={swatchToken(option)}></span>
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
        value={width}
        aria-valuetext={m.pen_width_value({ mm })}
        data-place="context"
        onchange={(event) => setWidth(Number(event.currentTarget.value))}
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
    container-type: inline-size;
  }

  .editor.wide {
    width: auto;
  }

  /* Two columns where the row is wide enough: Stiftart on the left, Farbe and Breite on the
     right, so the open card is not half empty. The Textmarker has no Stiftart: its colours and
     width share the row instead. */
  @container (min-width: 560px) {
    .wide .body {
      grid-template-columns: 1fr 1fr;
      gap: var(--space-16) var(--space-32);
      align-items: start;
    }

    .wide:not(.marker) .type {
      grid-row: span 2;
    }

    .wide:not(.marker) .kinds {
      grid-template-columns: 1fr;
    }

    .wide:not(.marker) .kind {
      justify-content: flex-start;
    }

    .wide:not(.marker) .kind:nth-child(n + 2) {
      box-shadow: inset 0 1px 0 var(--border);
    }
  }

  /* Where the three kinds fit in one row, Stiftart runs across the top and Farbe and Breite
     share the row below, so both columns end together and no empty band stays under Stiftart. */
  @container (min-width: 660px) {
    .wide .type {
      grid-column: 1 / -1;
      grid-row: auto;
    }

    .wide:not(.marker) .kinds {
      grid-template-columns: repeat(3, 1fr);
    }

    .wide:not(.marker) .kind {
      justify-content: center;
    }

    .wide:not(.marker) .kind:nth-child(n + 2) {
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

  /* One segmented control in one row: one frame, hairlines between the three segments. Each
     segment is as wide as its name needs, so "Kugelschreiber" fits next to the others down to a
     360 px phone; the icons join where the row has room for them. */
  .kinds {
    display: grid;
    grid-template-columns: auto auto auto;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    overflow: hidden;
  }

  .kind {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
    min-height: var(--size-target);
    padding: 0 var(--space-12);
    font: var(--type-label);
    white-space: nowrap;
    cursor: pointer;
  }

  /* The popover and a phone's row have room for the three names only; the bar's button shows
     the kind's icon. */
  .kind :global(.icon) {
    display: none;
  }

  @container (min-width: 400px) {
    .kind :global(.icon) {
      display: block;
    }
  }

  /* Hairlines drawn inside the segments, so every segment keeps a full target. */
  .kind:nth-child(n + 2) {
    box-shadow: inset 1px 0 0 var(--border);
  }

  .kind.checked {
    background: var(--accent-soft);
    color: var(--accent);
  }

  @media (hover: hover) and (pointer: fine) {
    .kind:not(.checked):hover {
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

  .kind:has(input:focus-visible) {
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

  /* Narrower than seven full targets (Einstellungen inside its card on a 360 px phone): the
     inks wrap into a second row rather than shrink below 48 px. The popover is wide enough
     down to 360 px. */
  @container (max-width: 311px) {
    .swatches {
      flex-wrap: wrap;
    }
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
