/// <reference types="svelte" />
/// <reference types="vite/client" />

declare module 'virtual:paigares/themes' {
  import type { ThemeIndex } from './lib/theme';

  /** The theme list from @paigares/design/themes.json, without colours (vite-plugins.ts). */
  const index: ThemeIndex;
  export default index;
}

declare module 'virtual:paigares/icons' {
  /** The shapes of every icon in src/actions/icons.ts (vite-plugins.ts, `iconSet`). */
  const icons: Record<string, [string, Record<string, string>][]>;
  export default icons;
}
