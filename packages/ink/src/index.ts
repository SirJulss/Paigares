// @paigares/ink: pen input and the ink engine. README.md documents the API.

export { DEFAULT_BACKDROP_BUDGET, ERASER_RADIUS, InkEngine, PENCIL_OPACITY } from './engine';
export { DEFAULT_TILE_BUDGET } from './render/tiles';
export type * from './types';
export { opPages, opStrokes } from './ops';
export * from './units';
export * from './input/source';
export { createPointerSource, type PointerSourceOptions } from './input/pointer';
export {
  createLinuxHelperSource,
  switchPenHelper,
  tauriPenBridge,
  type HelperLatency,
  type HelperState,
  type HelperStatus,
  type LinuxHelperOptions,
  type LinuxHelperSource,
  type PenHelperBridge,
  type PenHelperMode,
  type TauriCore,
} from './input/linux-helper';
export { createClockSync, type ClockSync } from './input/linux-helper';
export {
  FREE_HAND_PX,
  InputController,
  MAX_CONTACT_PX,
  PALM_QUIET_MS,
  TAP_MS,
  TAP_SLOP_PX,
  guardTouches,
  type InputActions,
  type InputConfig,
  type StrokeRole,
} from './input/controller';
export { DEFAULT_HIGHLIGHTER_ALPHA, themeFromCss, type InkTheme } from './render/theme';
export { GRID_STEP, LINE_STEP, MARGIN_X } from './render/paper';
export { InkCore, InkCoreError, replayPath, type Box, type Outline } from './wasm/core';
export { wasmBytes } from './wasm/bytes';
export { createThumbnailPainter } from './thumbs/painter';
export { WIDTH_BUCKETS, bucketOf } from './thumbs/cache';
export type * from './thumbs/types';
export {
  PDF_CHUNK,
  PdfDocument,
  PdfOpenError,
  type PdfOpenFailure,
  type PdfOpenOptions,
  type PdfPageSize,
  type PdfSource,
  type PdfTextLine,
} from './pdf/pdf';
