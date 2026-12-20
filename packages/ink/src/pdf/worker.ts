// pdf.js's own worker: it parses the PDF, off the main thread (ADR-0041: the core never parses a
// PDF; pdf.js runs in the webview's renderer process). Loading the module starts it.
import 'pdfjs-dist/build/pdf.worker.mjs';
