/** The bytes of a string that holds one character (U+0000 to U+00FF) per byte: how data the page
 * may not `fetch` comes in a script (scripts/byte-module.mjs). */
export function textBytes(text: string): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return bytes;
}
