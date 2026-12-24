<!--
  What the window says at its bottom edge, in one place, so nothing covers anything (code review of
  23 December 2026: the export's card lay over the import's, whose Abbrechen could not be
  reached): the toast at the bottom centre (plan, "Hinweise unten"), and the cards of the running
  import and export at the bottom end, one above the other. Where the window is too narrow for
  both next to each other the toast stands above the cards. On phones everything takes the width
  above the screen's bottom bar (the editor's bar, the course's Mitschreiben and the library's
  main action carry `data-bottom-bar`). The layer takes no pointer events, only what lies in it
  does, and it is fixed, so nothing on the page moves.
-->
<script lang="ts">
  import type { Locale } from '../lib/locale';
  import ExportCard from './ExportCard.svelte';
  import PdfImportCard from './PdfImportCard.svelte';
  import ToastHost from './ToastHost.svelte';

  /** `toast`: false while a dialog says the same; the toast comes back after it. */
  let { locale, toast = true }: { locale: Locale; toast?: boolean } = $props();
</script>

<div class="notices">
  <ToastHost shown={toast} />
  <div class="cards">
    <PdfImportCard {locale} />
    <ExportCard {locale} />
  </div>
</div>

<style>
  /* The toast's 576 px in the middle and a card's 384 px at the end need 1392 px with their gaps
     (the media query below). */
  .notices {
    --toast: calc(var(--space-64) * 9);
    --card: calc(var(--space-64) * 6);

    position: fixed;
    right: max(var(--space-16), env(safe-area-inset-right));
    bottom: calc(var(--space-16) + env(safe-area-inset-bottom));
    left: max(var(--space-16), env(safe-area-inset-left));
    z-index: var(--z-toast);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    justify-items: center;
    pointer-events: none;
  }

  .cards {
    display: grid;
    gap: var(--space-8);
    justify-self: end;
    width: min(100%, var(--card));
  }

  /* The toast keeps its distance only from a card that is there. */
  .cards:has(> :global(*)) {
    margin-top: var(--space-8);
  }

  @media (min-width: 1392px) {
    .notices {
      grid-template-columns: 1fr minmax(0, var(--toast)) 1fr;
      align-items: end;
    }

    .notices > :global(.region) {
      grid-column: 2;
    }

    .cards {
      grid-column: 3;
      margin-top: 0;
    }
  }

  /* Phones, where a screen pins a bar or its main action to the foot: just above it, in thumb
     reach, so nothing here covers either. Wider screens have nothing pinned there. */
  @media (max-width: 599px), (max-height: 479px) {
    :global(body:has([data-bottom-bar])) .notices {
      bottom: calc(var(--bar-bottom) + var(--space-8) + env(safe-area-inset-bottom));
    }

    /* A menu or popover opens upwards from that bar, right where the cards stand, and a running
       import covered most of ⋮. The cards step back while one is open. (A lower layer does not
       do it: the editor is a layer of its own, and its menus stay below everything outside.) */
    :global(body:has(.floating)) .cards {
      visibility: hidden;
    }
  }

  @media (max-width: 599px) {
    .cards {
      width: 100%;
    }
  }
</style>
