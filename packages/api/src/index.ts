// @paigares/api: the contract between the UI and the core (docs/api/test1.md).
// The backends live in subpath exports, so a build only loads the one it uses:
// `@paigares/api/tauri` (TauriBackend) and `@paigares/api/mock` (MockBackend and demo data).

export * from './model';
export * from './backend';
export { LIMITS, OPS, type Api, type OpInfo, type OpName, type WithPayload } from './generated/api';
export * from './id';
export * from './wire';
