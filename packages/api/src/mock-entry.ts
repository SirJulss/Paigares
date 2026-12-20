// `@paigares/api/mock`: the in-memory backend and its demo data, for UI work and browser e2e.

export {
  MOCK_SCENARIOS,
  MockBackend,
  defaultPrefs,
  type MockOptions,
  type MockScenario,
} from './mock';
export { MOCK_SERVER_KINDS, type MockServerKind } from './mock-server';
export { DEMO_COURSES, demoBackend, type DemoLanguage } from './demo';
export { encodeSyntheticStroke, strokeBounds, type SyntheticStroke } from './stroke';
