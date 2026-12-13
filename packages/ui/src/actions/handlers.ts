// The registry names actions; screens and stores implement them. A mounted screen provides the
// handlers it owns and removes them when it unmounts, so the registry imports no screen and no
// store. An action whose handler is not mounted does nothing.

import type { ActionContext } from './types';

type Handler = (ctx: ActionContext) => void | Promise<void>;

const handlers = new Map<string, Handler>();

/** Provides the handler of action `id`; the returned function removes it again. */
export function provide(id: string, handler: Handler): () => void {
  handlers.set(id, handler);
  return () => {
    if (handlers.get(id) === handler) handlers.delete(id);
  };
}

/** Runs the handler of action `id`, if one is mounted. */
export function perform(id: string, ctx: ActionContext): void | Promise<void> {
  return handlers.get(id)?.(ctx);
}
