<!--
  A switch that takes effect at once (ui-ux-form: toggles save themselves); the label says what
  happens. The whole row is the target.
-->
<script lang="ts">
  interface Props {
    label: string;
    checked: boolean;
    onchange: (checked: boolean) => void;
  }

  let { label, checked, onchange }: Props = $props();
</script>

<label class="row" data-place="row">
  <span class="text">{label}</span>
  <input
    type="checkbox"
    role="switch"
    {checked}
    onchange={(event) => onchange(event.currentTarget.checked)}
  />
  <span class="track" aria-hidden="true"><span class="thumb"></span></span>
</label>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-16);
    min-height: var(--size-target);
    cursor: pointer;
  }

  .text {
    flex: 1;
  }

  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  /* The switch keeps the row's end even when a caller caps the label's measure. */
  .track {
    display: inline-flex;
    flex: none;
    margin-inline-start: auto;
    align-items: center;
    width: calc(var(--space-24) * 2);
    height: var(--space-24);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-round);
    padding: 0 var(--space-4);
    background: var(--surface);
  }

  .thumb {
    width: var(--space-16);
    height: var(--space-16);
    border-radius: var(--radius-round);
    background: var(--text-muted);
    transition: transform var(--motion-150) var(--ease-out);
  }

  input:checked + .track {
    border-color: var(--accent);
    background: var(--accent);
  }

  input:checked + .track .thumb {
    background: var(--text-on-accent);
    transform: translateX(calc(var(--space-24) - var(--space-4) / 2));
  }

  input:focus-visible + .track {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--focus-offset);
  }
</style>
