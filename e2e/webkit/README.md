# Scroll check in WebKitGTK

Opens the first lecture of the demo in a plain WebKitGTK window under Xvfb, turns the wheel down and
back up five times, each time further, and compares the screen with what the page has drawn.

```sh
pnpm run build
bash e2e/webkit/run.sh      # about 30 seconds
```

## Why it exists

On 24 December 2026 the page was blank on R1 after scrolling down and back up. WebKitGTK shows a
canvas empty that it had shown before, once `display: none` takes it out of the rendering and it
comes back, until something is drawn into it (ADR-0053). No test had seen it:

- Chromium does not do it.
- The real-app tests (`e2e/app`) passed on the broken build, with WebKitWebDriver's screenshot and
  with the picture of the X server. Why the app under WebKitWebDriver is spared is not known.

## How it looks

After every trip it takes the picture of the X server, writes one pixel of every canvas back as it
was, which makes WebKitGTK present the canvas again, and takes a second picture. Both must be equal;
only the strip of the scrollbar at the right is left out. On the broken build four of the six
comparisons fail, on the repaired one none (WebKitGTK 2.52.6).

It sees what WebKitGTK fails to present. It does not see a tile that the engine never drew: that is
for the unit tests in `packages/ink`. A failed comparison leaves its two pictures in
`e2e/webkit/test-results/`; CI keeps them as `scroll-check-pictures`.
