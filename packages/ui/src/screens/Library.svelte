<!--
  Bibliothek, first start (plan: Oberfläche, "Erster Start"; ux-design §2 and §7).

  Pattern 1, List / Index (vectorlab page-patterns; .ux-profile.md exception E3: no pagination
  below 50 rows).
  The empty state keeps the pattern's skeleton: the page heading and the visible L1 list frame,
  with the empty state inside the frame where the course rows will be. No cards, no illustration.
  Search and the filter appear with the first course: with nothing to search they would be dead
  controls (plan, P3). The ⋮ menu arrives with Einstellungen (M1).

  Behaves (ui-ux-behaves): table.empty. Heading, what belongs here and what is safe, the primary
  action, and the ways in without typing: the home server and an example in the UI language.
  The 0.3 import row shows only when ~/Paigares exists. Every control comes from the action
  registry and carries its id as data-action. On phones held upright the frame fills the screen
  and the actions sit at its foot, in reach of the thumb.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { actionById } from '../actions/registry';
  import { placeOf, type Action, type ActionContext } from '../actions/types';
  import Button from '../components/Button.svelte';
  import type { Locale } from '../lib/locale';

  interface Props {
    ctx: ActionContext;
    locale: Locale;
  }

  let { ctx, locale }: Props = $props();

  const create = actionById('course.create');
  const connect = actionById('server.connect');
  const importV03 = actionById('import.v03');
  const example = actionById('example.open');

  const shown = (action: Action) => placeOf(action, ctx) === 'content';
  const links = $derived([importV03, example].filter(shown));
</script>

<main class="page" aria-labelledby="library-title">
  <header class="header">
    <h1 id="library-title">{m.library_title()}</h1>
  </header>

  <section class="frame" aria-labelledby="library-empty-title">
    <h2 id="library-empty-title">{m.library_empty_title()}</h2>
    <p class="body">
      <span>{m.library_empty_body()}</span>
      <span>{m.library_empty_local()}</span>
    </p>

    <div class="actions">
      {#if shown(create)}
        <Button variant="primary" data-action={create.id} onclick={() => create.run(ctx)}>
          {create.label[locale]}
        </Button>
      {/if}
      {#if shown(connect)}
        <Button variant="secondary" data-action={connect.id} onclick={() => connect.run(ctx)}>
          {connect.label[locale]}
        </Button>
      {/if}
    </div>

    {#if links.length > 0}
      <div class="links">
        {#each links as link (link.id)}
          <Button variant="link" data-action={link.id} onclick={() => link.run(ctx)}>
            {link.label[locale]}
          </Button>
        {/each}
      </div>
    {/if}
  </section>
</main>

<style>
  /* The main column: centred and capped on wide screens (vectorlab viewports), with the page
     margin of the width class and room for display cut-outs. */
  .page {
    max-width: var(--page-max);
    margin-inline: auto;
    padding-inline: max(var(--space-page), env(safe-area-inset-left))
      max(var(--space-page), env(safe-area-inset-right));
    padding-bottom: max(var(--space-page), env(safe-area-inset-bottom));
  }

  /* The header row keeps the page margin above the title; the ⋮ menu will sit at its end. */
  .header {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    padding-top: max(var(--space-page), env(safe-area-inset-top));
  }

  h1 {
    font: var(--type-h1);
  }

  /* The list frame: an L1 surface with a hairline (vectorlab colour-palette). Course rows go
     here; until then it holds the empty state. */
  .frame {
    --frame-pad: var(--space-24);
    margin-top: var(--space-16);
    border: 1px solid var(--border);
    border-radius: var(--radius-float);
    /* The last row is a text action whose hit area is taller than its line; the bottom padding
       gives that back, so the text sits as far from the bottom edge as the title from the top. */
    padding: var(--frame-pad) var(--frame-pad)
      calc(var(--frame-pad) - (var(--size-target) - var(--type-body-line)) / 2);
    background: var(--surface);
    box-shadow: var(--edge-highlight);
  }

  h2 {
    font: var(--type-h3);
  }

  /* Two short sentences, each on its own line: what to do, then what is safe. Balanced wrapping
     keeps a separable verb ("einen Kurs an.") from ending up alone on a phone. */
  .body {
    max-width: 65ch;
    margin-top: var(--space-8);
    color: var(--text-muted);
  }

  .body span {
    display: block;
    text-wrap: balance;
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    margin-top: var(--space-24);
  }

  .links {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    margin-top: var(--space-8);
  }

  /* Phones held upright: the frame fills the screen and the actions sit at its foot, in reach of
     the thumb; the title and the two sentences stay at the top. */
  @media (max-width: 599px) {
    .page {
      display: flex;
      flex-direction: column;
      min-height: 100dvh;
    }

    .frame {
      display: flex;
      flex: 1;
      flex-direction: column;
    }

    .actions {
      margin-top: auto;
      padding-top: var(--space-24);
    }
  }

  /* From 600 px of width (medium, expanded, and phones held sideways): the buttons side by side
     at their own width, more air inside the frame. Full-width buttons only where the window is
     narrow; the height-based compact class is for the bars, not for this content. */
  @media (min-width: 600px) {
    .frame {
      --frame-pad: var(--space-32);
    }

    .actions {
      flex-direction: row;
      flex-wrap: wrap;
    }
  }
</style>
