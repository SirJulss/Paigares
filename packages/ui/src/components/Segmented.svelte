<!--
  SegmentedControl (ux-design §8.13): 2 to 4 options as a radio group with a visible label;
  arrow keys move the choice (native radios). Each segment is a 48 px target on touch.
-->
<script lang="ts" generics="T extends string">
  interface Props {
    label: string;
    /** Hide the label visually when the surface already names it. */
    hideLabel?: boolean;
    options: { value: T; label: string }[];
    value: T;
    onchange: (value: T) => void;
    describedby?: string | undefined;
    /** A place another screen leads to: the group can take focus, and Tab still skips it. */
    id?: string | undefined;
  }

  let { label, hideLabel = false, options, value, onchange, describedby, id }: Props = $props();
  const uid = $props.id();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<fieldset
  {id}
  class="segmented"
  tabindex={id === undefined ? undefined : -1}
  aria-describedby={describedby}
  data-place="row"
>
  <legend class={{ hidden: hideLabel }}>{label}</legend>
  <div class="track">
    {#each options as option (option.value)}
      <label class={['segment', { checked: option.value === value }]}>
        <input
          type="radio"
          name={uid}
          value={option.value}
          checked={option.value === value}
          onchange={() => onchange(option.value)}
        />
        <span>{option.label}</span>
      </label>
    {/each}
  </div>
</fieldset>

<style>
  .segmented {
    margin: 0;
    border: 0;
    padding: 0;
    min-width: 0;
  }

  legend {
    margin-bottom: var(--space-8);
    padding: 0;
    font: var(--type-label);
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  /* The segments touch inside one hairline frame; each is a full target. */
  .track {
    display: inline-flex;
    flex-wrap: wrap;
    max-width: 100%;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    overflow: hidden;
  }

  .segment {
    position: relative;
    display: inline-flex;
    flex: 1 0 auto;
    align-items: center;
    justify-content: center;
    min-width: var(--size-target);
    min-height: var(--size-target);
    padding: 0 var(--space-16);
    font: var(--type-label);
    cursor: pointer;
  }

  .segment + .segment {
    border-inline-start: 1px solid var(--border);
  }

  /* The radio stays in the accessibility tree and the tab order; the segment is its face. */
  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  .segment:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: calc(var(--focus-width) * -1);
  }

  .checked {
    background: var(--accent-soft);
    color: var(--accent);
  }

  @media (hover: hover) and (pointer: fine) {
    .segment:not(.checked):hover {
      background: var(--hover-overlay);
    }
  }
</style>
