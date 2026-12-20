// Routes live in the location hash, so a reload, the browser's back button and the Tauri shell's
// own scheme all keep the place: #/, #/course/<id>, #/course/<id>/lecture/<id>[/page/<id>],
// #/settings, #/pair (Mit Heimserver verbinden), #/trash. Ids are Crockford base32 and need no escaping.

import type { DocId, SectionId } from '@paigares/api';

export type Route =
  | { name: 'library' }
  | { name: 'course'; course: DocId }
  | { name: 'editor'; course: DocId; section: SectionId; page?: DocId }
  | { name: 'settings' }
  | { name: 'pair' }
  | { name: 'trash' };

const ID = '[0-9A-Z]{26}';

/** The route of a hash; anything unknown is the library. */
export function parseRoute(hash: string): Route {
  const path = hash.replace(/^#/, '');
  let match = new RegExp(`^/course/(${ID})/lecture/(${ID})(?:/page/(${ID}))?$`).exec(path);
  if (match) {
    const [, course, section, page] = match as unknown as [string, string, string, string?];
    return page ? { name: 'editor', course, section, page } : { name: 'editor', course, section };
  }
  match = new RegExp(`^/course/(${ID})$`).exec(path);
  if (match) return { name: 'course', course: match[1] as string };
  if (path === '/settings') return { name: 'settings' };
  if (path === '/pair') return { name: 'pair' };
  if (path === '/trash') return { name: 'trash' };
  return { name: 'library' };
}

/** The hash of a route. */
export function hashOf(route: Route): string {
  switch (route.name) {
    case 'library':
      return '#/';
    case 'course':
      return `#/course/${route.course}`;
    case 'editor':
      return `#/course/${route.course}/lecture/${route.section}${route.page ? `/page/${route.page}` : ''}`;
    case 'settings':
      return '#/settings';
    case 'pair':
      return '#/pair';
    case 'trash':
      return '#/trash';
  }
}

/**
 * One level up: the editor goes to its course, Verbinden to Einstellungen, everything else to
 * the library (ux-design §2).
 */
export function parentOf(route: Route): Route {
  if (route.name === 'editor') return { name: 'course', course: route.course };
  if (route.name === 'pair') return { name: 'settings' };
  return { name: 'library' };
}

class Router {
  route: Route = $state(parseRoute(globalThis.location?.hash ?? ''));
  /** Where Einstellungen was opened from, so ‹ returns there. */
  #settingsFrom: Route | undefined;

  constructor() {
    globalThis.addEventListener?.('hashchange', () => {
      this.route = parseRoute(location.hash);
    });
  }

  go(route: Route, options: { replace?: boolean } = {}) {
    // Verbinden is a page of Einstellungen: coming back from it keeps where they were opened.
    if (route.name === 'settings' && this.route.name !== 'settings' && this.route.name !== 'pair') {
      this.#settingsFrom = this.route;
    }
    const hash = hashOf(route);
    if (options.replace) history.replaceState(history.state, '', hash);
    else if (location.hash !== hash) history.pushState(history.state, '', hash);
    this.route = route;
  }

  /** Hierarchical back (‹, Alt+←): never leaves the app. */
  back() {
    const from = this.route;
    if (from.name === 'settings' && this.#settingsFrom) {
      this.go(this.#settingsFrom);
      return;
    }
    if (from.name !== 'library') this.go(parentOf(from));
  }
}

export const router = new Router();
