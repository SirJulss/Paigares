// pdf.js's own worker: it parses the PDF, off the main thread (ADR-0041: the core never parses a
// PDF; pdf.js runs in the webview's renderer process). Loading the module starts it.
// The legacy build, as in pdf.ts: the webviews lack what the modern one calls.
import 'pdfjs-dist/legacy/build/pdf.worker.mjs';
