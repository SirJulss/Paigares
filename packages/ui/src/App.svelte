<!--
  The app shell. One screen so far: the Bibliothek at the first start. Routing, the core
  connection (Backend) and the editor arrive with M1.
-->
<script lang="ts">
  import type { ActionContext } from './actions/types';
  import type { Locale } from './lib/locale';
  import { widthClassOf } from './lib/width';
  import Library from './screens/Library.svelte';

  let { locale }: { locale: Locale } = $props();

  let innerWidth = $state(window.innerWidth);
  let innerHeight = $state(window.innerHeight);

  const ctx: ActionContext = $derived({
    screen: 'library',
    width: widthClassOf(innerWidth, innerHeight),
    empty: true,
  });
</script>

<svelte:window bind:innerWidth bind:innerHeight />

<Library {ctx} {locale} />
