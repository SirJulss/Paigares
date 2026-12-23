// pdf.js's renderer worker: it draws a page with OffscreenCanvas, so the main thread only shows
// the result. Where the webview has no OffscreenCanvas, pdf.js draws on the main thread instead.
// Loading the module starts it.
// The legacy build, as in pdf.ts: the webviews lack what the modern one calls.
import 'pdfjs-dist/legacy/build/pdf.renderer.mjs';
