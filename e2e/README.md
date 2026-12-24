# @paigares/e2e

Playwright 1.66 tests of the production build in Chromium and WebKit. `playwright.config.ts`
builds `@paigares/ui` and serves it with `vite preview` on port 4173.

```sh
pnpm e2e                                   # both engines
pnpm e2e --project=chromium                # one engine
PLAYWRIGHT_CHROMIUM_EXECUTABLE=/path/to/chrome pnpm e2e --project=chromium
```

CI installs the browsers with `playwright install --with-deps chromium webkit`. On a machine with
its own Chromium, point `PLAYWRIGHT_CHROMIUM_EXECUTABLE` at it instead of downloading one.

`tests/library.spec.ts` is the smoke test of the first start: the empty state in German and English,
the theme following the system, keyboard access, no sideways scrolling and 48 px targets on a phone,
and axe-core (MPL-2.0, tests only, unmodified) without serious or critical findings.

`webkit/` scrolls the built UI in WebKitGTK and compares the screen with what the page has drawn;
its [README](webkit/README.md) says why.
