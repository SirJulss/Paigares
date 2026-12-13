/// <reference types="svelte" />
/// <reference types="vite/client" />

declare module 'virtual:paigares/themes' {
  import type { ThemeIndex } from './lib/theme';

  /** The theme list from @paigares/design/themes.json, without colours (vite-plugins.ts). */
  const index: ThemeIndex;
  export default index;
}
