<!--
  The editor of the Stift or the Textmarker (owner decision of 19 December 2026, editor.md
  "Popovers and surfaces"; settings.md "Schreiben"). Used in the editor's popovers and in
  Einstellungen. Every change applies at once. Stiftart and Farbe are content choices; the width
  slider is the one control (counting rule for context surfaces).
  The Stift: Stiftart (Füller, Kugelschreiber, Bleistift) as one segmented control in one row,
  names only, the same in the popover and in Einstellungen; Farbe (the seven inks in one row
  wherever seven full targets fit, else four and three) with the chosen colour's name at the
  label's end, as Breite shows its width; Breite as a slider whose track keeps 3:1. The
  Textmarker: the same frame and order without Stiftart, with its five colours as their bright
  base colour (E8).
  In a popover the editor keeps one width (`fill`: a phone's popover, the width between the page's
  margins); in Einstellungen (`wide`) it takes the width of its row and, where Farbe and Breite
  each have room for a full row of colours, sets them side by side under Stiftart.
  The seven inks span the column, and the chosen one's ring ends on the edge the labels, the
  segments and the slider share. The five highlighter colours keep the inks' pitch from the same
  left edge (bar round 2 of 20 December 2026: spread over the same width they stood 78 px apart
  against the inks' 51), so the two popovers and the two rows in Einstellungen share one rhythm.
  In Einstellungen Stiftart is as wide as its names, like the other segmented controls there.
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
    toolName,
    widthInMm,
    WIDTH_RANGE,
    withKind,
  } from '../lib/pens';
  import { swatchToken } from './swatch';

  type Props = {
    locale: Locale;
    /** Einstellungen: fill the row, two columns when there is room. */
    wide?: boolean;
    /** A phone's popover: fill the popover, whose width the page's margins set. */
    fill?: boolean;
    /** The inks as they land on this paper; the theme's own paper otherwise. */
    paper?: 'light' | undefined;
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
  /** The width while the slider is dragged, before it is stored at the release. */
  let draft: number | undefined = $state();
  const shown = $derived(draft ?? width);
  const mm = $derived(formatNumber(widthInMm(shown), props.locale));
  /** How far along its range the width is, 0 to 1: the slider's filled part. */
  const along = $derived(Math.min(1, Math.max(0, (shown - range.min) / (range.max - range.min))));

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

<div class={['editor', { wide: props.wide, fill: props.fill, marker: !pen }]}>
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
              <span>{toolName(kind)}</span>
            </label>
          {/each}
        </div>
      </fieldset>
    {/if}

    <fieldset class="colour">
      <!-- The chosen colour's name at the label's end, muted, as Breite shows "0,5 mm" (bar round
           of 20 December 2026): it names the swatch, and "Tinte" in the summaries becomes a
           colour one can learn. Assistive technology hears it from the checked radio. -->
      <legend>
        <span>{m.action_colour()}</span>
        <span class="value" aria-hidden="true">{colourName(colour)}</span>
      </legend>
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
            <span class="dot" data-paper={props.paper} style:background={swatchToken(option)}
            ></span>
          </label>
        {/each}
      </div>
    </fieldset>

    <div class="width">
      <label for="{uid}-width">{m.pen_width()}</label>
      <output for="{uid}-width">{m.pen_width_value({ mm })}</output>
      <!-- The app's own slider: a track in the strong border colour (3:1 on every surface; the
           native one measured 2.1:1, bar round of 20 December 2026), filled in the accent up to
           the thumb. The value follows the drag and is stored at the release. -->
      <span class="slider" style:--along={along}>
        <input
          id="{uid}-width"
          type="range"
          min={range.min}
          max={range.max}
          step={range.step}
          value={width}
          aria-valuetext={m.pen_width_value({ mm })}
          data-place="context"
          oninput={(event) => (draft = Number(event.currentTarget.value))}
          onchange={(event) => {
            setWidth(Number(event.currentTarget.value));
            draft = undefined;
          }}
        />
      </span>
    </div>
  </div>
</div>

<style>
  .body {
    display: grid;
    gap: var(--space-16);
  }

  /* In a popover: wide enough for seven full targets in one row with the chosen ring inside the
     content edge (7 × 48 − 2 × 6 = 324 px), and never wider than the window allows. */
  .editor {
    --ring: calc(var(--space-4) + var(--focus-width));

    width: min(calc(100vw - 2 * var(--space-24)), calc(var(--space-64) * 5.25));
    container-type: inline-size;
  }

  .editor.wide,
  .editor.fill {
    width: auto;
  }

  /* Einstellungen: where Farbe and Breite each have room for a full row of colours (two columns
     of 324 px and the 32 px between them), they share a row under Stiftart, so the open card is
     not half empty; the Textmarker has no Stiftart, and its five colours need less. */
  @container (min-width: 680px) {
    .wide .body {
      grid-template-columns: 1fr 1fr;
      gap: var(--space-16) var(--space-32);
      align-items: start;
    }

    .wide .type {
      grid-column: 1 / -1;
    }
  }

  @container (min-width: 560px) {
    .wide.marker .body {
      grid-template-columns: 1fr 1fr;
      gap: var(--space-16) var(--space-32);
      align-items: start;
    }
  }

  fieldset {
    margin: 0;
    border: 0;
    padding: 0;
    min-width: 0;
  }

  /* A label with its value at the end: Farbe and the colour's name, Breite and the width. */
  legend,
  .width label {
    display: flex;
    gap: var(--space-8);
    margin-bottom: var(--space-8);
    padding: 0;
    font: var(--type-label);
  }

  legend {
    justify-content: space-between;
    width: 100%;
  }

  output,
  .value {
    color: var(--text-muted);
    font: var(--type-body);
    font-variant-numeric: tabular-nums;
  }

  /* One segmented control in one row, the same in the popover and in Einstellungen: one frame,
     hairlines between the three segments, names only (the bar's button shows the kind's icon).
     Each segment is as wide as its name needs and the row's rest is shared out, so
     "Kugelschreiber" fits next to the others down to a 360 px phone. */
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
    min-height: var(--size-target);
    padding: 0 var(--space-12);
    font: var(--type-label);
    white-space: nowrap;
    cursor: pointer;
  }

  /* Hairlines drawn inside the segments, so every segment keeps a full target. */
  .kind:nth-child(n + 2) {
    box-shadow: inset 1px 0 0 var(--border);
  }

  /* Einstellungen: as wide as the names, like Darstellung, Sprache and Schreibhand there (bar
     round 2 of 20 December 2026), with their 16 px inside each segment. */
  .wide .kinds {
    width: fit-content;
    max-width: 100%;
  }

  .wide .kind {
    padding: 0 var(--space-16);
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

  /* Seven columns: six that share the row and a last one of one target, so the seven inks span
     the column, first and last on its edges. Each 48 px target reaches past the column's edge
     just so far that the chosen dot's outer ring ends on it, where the labels, the segments and
     the slider start and end (bar round of 20 December 2026: the ring stood 6 px outside). The
     five highlighter colours take the first five columns: the inks' pitch, from the same edge. */
  .swatches {
    display: grid;
    grid-template-columns: repeat(6, minmax(var(--size-target), 1fr)) var(--size-target);
    margin-inline: calc(var(--ring) - (var(--size-target) - var(--space-24)) / 2);
  }

  /* Narrower than seven full targets (a phone below 390 px, Einstellungen inside its card on a
     360 px phone): the inks four and three, the highlighter colours in one row, both at the
     pitch of one target, rather than shrink below 48 px or push past the margins. */
  @container (max-width: 323px) {
    .swatches {
      grid-template-columns: repeat(4, var(--size-target));
    }

    .marker .swatches {
      grid-template-columns: repeat(5, var(--size-target));
    }
  }

  .swatch {
    position: relative;
    display: inline-flex;
    flex: none;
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

  /* Over a slide the ink lands on light paper: a rim of that paper inside the ring, or a dark ink
     would not read on a dark theme (round of 23 December 2026). */
  .dot[data-paper='light'] {
    --rim: inset 0 0 0 var(--rim-width) var(--paper);
    box-shadow: var(--rim);
  }

  .swatch:has(input:checked) .dot {
    box-shadow:
      var(--rim, 0 0 transparent),
      0 0 0 var(--space-4) var(--surface-raised),
      0 0 0 var(--ring) var(--text);
  }

  .width {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
  }

  /* The slider: the track in the strong border colour, its filled part in the accent up to the
     thumb's centre, the native input on top for pointer, keyboard and assistive technology. */
  .slider {
    --thumb: calc(var(--space-16) + var(--space-4));
    --track: var(--space-4);

    position: relative;
    display: flex;
    grid-column: 1 / -1;
    align-items: center;
    min-height: var(--size-target);
  }

  .slider::before,
  .slider::after {
    position: absolute;
    inset-inline-start: 0;
    height: var(--track);
    border-radius: var(--radius-round);
    content: '';
  }

  .slider::before {
    inset-inline-end: 0;
    background: var(--border-strong);
  }

  .slider::after {
    width: calc(var(--thumb) / 2 + (100% - var(--thumb)) * var(--along));
    background: var(--accent);
  }

  .width input {
    position: relative;
    z-index: 1;
    width: 100%;
    min-height: var(--size-target);
    margin: 0;
    background: none;
    cursor: pointer;
    appearance: none;
  }

  .width input::-webkit-slider-runnable-track {
    height: var(--track);
    background: none;
  }

  .width input::-moz-range-track {
    height: var(--track);
    background: none;
  }

  .width input::-webkit-slider-thumb {
    width: var(--thumb);
    height: var(--thumb);
    margin-top: calc((var(--track) - var(--thumb)) / 2);
    border: 0;
    border-radius: var(--radius-round);
    background: var(--accent);
    appearance: none;
  }

  .width input::-moz-range-thumb {
    width: var(--thumb);
    height: var(--thumb);
    border: 0;
    border-radius: var(--radius-round);
    background: var(--accent);
  }

  .width input:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--focus-offset);
    border-radius: var(--radius-control);
  }
</style>
