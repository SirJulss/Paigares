// What the engine and the thumbnail painter share about pictures under the ink (PDF slides).

/**
 * Whether the failure of a picture is for good (types.ts, `BackdropSource`): the source
 * rejected with an error whose `permanent` is `true`.
 */
export function isPermanentFailure(error: unknown): boolean {
  return (
    typeof error === 'object' &&
    error !== null &&
    (error as { permanent?: unknown }).permanent === true
  );
}
