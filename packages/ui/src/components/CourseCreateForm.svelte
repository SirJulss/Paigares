<!--
  Kurs anlegen: one field and one action, inline (vectorlab surfaces: one field = inline, never a
  dialog). The name is checked when the field is left and when the form is sent; an error clears
  with the next keystroke (vectorlab forms). Enter creates, Esc cancels. The button is never
  disabled; a second press while the call runs does nothing (ui-ux-form: form.submitting).
  Kurs anlegen and Abbrechen stand directly under the field on every size.
-->
<script lang="ts">
  import { LIMITS } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { errorText, titleError } from '../lib/errors';
  import { router } from '../lib/router.svelte';
  import Button from './Button.svelte';

  interface Props {
    /** There is no course yet: the help line gives an example. Later the list shows them. */
    first?: boolean;
    oncancel: () => void;
  }

  let { first = false, oncancel }: Props = $props();

  const uid = $props.id();
  let input: HTMLInputElement | undefined = $state();
  let name = $state('');
  let error: string | undefined = $state();
  let busy = $state(false);
  /** Ids of this attempt: a retry after a failure sends the same ones (idempotent). */
  let ids: { id: string; section: string } | undefined;

  onMount(() => input?.focus());

  function blur() {
    error = titleError(name, LIMITS.titleMax);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !app.backend) return;
    error = titleError(name, LIMITS.titleMax);
    if (error) {
      input?.focus();
      return;
    }
    busy = true;
    ids ??= { id: app.ids.next(), section: app.ids.next() };
    try {
      const created = await app.backend.call('course.create', {
        session: app.session,
        id: ids.id,
        section: ids.section,
        title: name.trim(),
      });
      app.noteUndo(created.undo);
      router.go({
        name: 'editor',
        course: created.course,
        section: created.section,
        page: created.page,
      });
    } catch (failure) {
      error = errorText(failure);
      input?.focus();
    } finally {
      busy = false;
    }
  }
</script>

<form class="create" onsubmit={submit} novalidate data-place="content">
  <div class="fields">
    <label for="{uid}-name">{m.course_name_label()}</label>
    <!-- data-action ties the field to its registry action, so the beauty metrics name it. -->
    <input
      bind:this={input}
      bind:value={name}
      id="{uid}-name"
      type="text"
      autocomplete="off"
      enterkeyhint="done"
      data-action="course.create"
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error || first ? `${uid}-help` : undefined}
      oninput={() => (error = undefined)}
      onblur={blur}
      onkeydown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          oncancel();
        }
      }}
    />
    <!-- The live region is there from the start, so the error is read out when it comes. -->
    <p id="{uid}-help" class={['help', { error }]} aria-live="polite">
      {error ?? (first ? m.course_name_hint() : '')}
    </p>
  </div>
  <!-- A press on a button keeps the field's focus: the check on leaving the field would put its
       error above the buttons and move them away from under the pointer. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="buttons" onmousedown={(event) => event.preventDefault()}>
    <Button variant="primary" type="submit" aria-busy={busy} data-action="course.create">
      {m.action_course_create()}
    </Button>
    <Button variant="ghost" onclick={oncancel}>{m.action_cancel()}</Button>
  </div>
</form>

<style>
  .create {
    display: grid;
    gap: var(--space-16);
  }

  .fields {
    display: grid;
    gap: var(--space-8);
  }

  label {
    font: var(--type-label);
  }

  input {
    min-height: var(--size-target);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    padding: 0 var(--space-12);
    background: var(--surface-raised);
    color: var(--text);
    font: var(--type-body);
  }

  input[aria-invalid='true'] {
    border-color: var(--danger);
  }

  .help {
    color: var(--text-muted);
    font: var(--type-secondary);
  }

  /* Empty it takes no room, and it stays in the accessibility tree as the live region it is. */
  .help:empty {
    margin-top: calc(var(--space-8) * -1);
  }

  .help.error {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-12);
  }
</style>
