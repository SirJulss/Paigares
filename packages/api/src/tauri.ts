// TauriBackend: the core inside this app, over Tauri IPC (docs/api/test1.md, "Transport").
//
// - JSON operations: `invoke('call', { name, args })`.
// - Operations with bytes (`OPS[name].bytesIn` or `bytesOut`): a call frame (wire.ts) as the raw
//   request body of `invoke('call_bin', frame)`. The answer is JSON, or an ArrayBuffer for an ink
//   batch. Desktop IPC carries raw bodies; the Android transport waits for SP-IPC-ANDROID
//   (ADR-0017) and is not part of Test 1.
// - Events: `invoke('subscribe', { topics, events: Channel })` answers a subscription id;
//   `invoke('unsubscribe', { id })` ends it.
//
// - `tauriCore`: Tauri's `invoke` and `Channel` for the one other user, the bridge to the Linux
//   pen helper in @paigares/ink (`tauriPenBridge(tauriCore)`), which reaches a plugin, not the core.
//
// - `destroyWindow`: the one window command of the UI (`core:window:allow-destroy`).
//
// This is the only file of the UI packages besides packages/ink/src/input/ that imports Tauri.

import { Channel, invoke } from '@tauri-apps/api/core';
import { BackendError, type Backend, type Req, type Res } from './backend';
import { OPS, type OpName } from './generated/api';
import type { ApiEvent, Topic } from './model';
import { encodeCallFrame } from './wire';

/**
 * Tauri's `invoke` and `Channel`, for `tauriPenBridge` of @paigares/ink. The UI gets them from
 * here, so this file stays its only import of Tauri and @paigares/ink needs no Tauri dependency.
 */
export const tauriCore = { invoke, Channel };

/**
 * Closes the page's own window without a close request, so the shell does not ask the page again
 * (crates/app/src/closing.rs). Called once every stroke is saved, or when the person said so.
 */
export function destroyWindow(): Promise<void> {
  return invoke('plugin:window|destroy');
}

/** The core of this app, reached over Tauri IPC. */
export class TauriBackend implements Backend {
  async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    const info = OPS[name];
    try {
      if (!info.bytesIn && !info.bytesOut) {
        return await invoke<Res<K>>('call', { name, args });
      }
      const { payload, ...rest } = args as { payload?: Uint8Array };
      const frame = encodeCallFrame({
        name,
        args: JSON.stringify(rest),
        payload: payload ?? new Uint8Array(0),
      });
      const answer = await invoke<unknown>('call_bin', frame);
      return (info.bytesOut ? new Uint8Array(answer as ArrayBuffer) : answer) as Res<K>;
    } catch (reason) {
      throw BackendError.from(reason);
    }
  }

  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    let open = true;
    const channel = new Channel<ApiEvent>((event) => {
      if (open) onEvent(event);
    });
    const id = invoke<number>('subscribe', { topics, events: channel });
    // A failed subscribe leaves nothing to undo; the caller sees no events.
    id.catch(() => undefined);
    return () => {
      if (!open) return;
      open = false;
      void id.then((sub) => invoke('unsubscribe', { id: sub })).catch(() => undefined);
    };
  }
}
