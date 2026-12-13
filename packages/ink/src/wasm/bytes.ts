// The bytes of the WASM module. Kept apart from core.ts, so the tile worker's bundle (which gets
// the bytes from the main thread) does not contain this import.

/**
 * The module's bytes, decoded from the generated wasm/paigares_ink.wasm.js. A dynamic import of
 * a script from 'self': the app's CSP allows that and `'wasm-unsafe-eval'`, but no `fetch` of a
 * .wasm file (it has no `connect-src 'self'`).
 */
export async function wasmBytes(): Promise<Uint8Array<ArrayBuffer>> {
  // One character per byte (U+0000 to U+00FF); see scripts/build-wasm.mjs.
  const { default: text } = await import('../../wasm/paigares_ink.wasm.js');
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return bytes;
}
