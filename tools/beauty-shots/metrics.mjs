// The metrics of one shot (schoenheit step 4), measured in the page:
//
// - controlsAtRest: focusable or tappable elements at rest by the plan's counting rule. Counted:
//   everything in the bar, the reserved slot, a header or the content (`data-place`), and any
//   control without a `data-place` outside list rows and overlays (`unregistered` names those:
//   every control should come from the registry). Not counted: list rows (`data-place="row"`,
//   items of a list frame), menus, popovers, dialogs, the selection toolbar, and what is inert
//   (the editor's bar under the full-screen sheet of the Reinschrift).
// - contextControls: the most controls in one open context surface (popover, selection toolbar,
//   dialog) without its content choices (`data-place="row"`); menus are exempt (Zählregel).
// - pageShare: the editor's page area over the window; null elsewhere, and null while the
//   Reinschrift panel is open (editor.md: with the panel open the page share is the panel
//   spec's; the student chose to see both).
// - smallestTarget, smallestFont: the smallest hit box side and font size on screen, in CSS px.
// - overflow: how far the page scrolls sideways.
// - typeSizes, fontWeights, radii: distinct values on screen (≤ 5 sizes, 3 weights).
//   Typeset maths (KaTeX, `.katex`) is not UI text: it follows TeX's sizes for scripts and limits,
//   as the PDF will (.ux-profile.md E4), so it counts toward neither the sizes nor the smallest
//   font.

/** Runs in the browser. */
function measure() {
  const INTERACTIVE =
    'button, a[href], input:not([type="hidden"]), select, textarea, [tabindex]:not([tabindex="-1"]), [role="button"]';
  const OVERLAY = '[role="menu"], [role="dialog"], dialog, .selection[role="toolbar"], [role="status"]';
  const COUNTED = new Set(['bar', 'slot', 'header', 'content']);

  const visible = (el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    if (r.bottom <= 0 || r.right <= 0 || r.top >= innerHeight || r.left >= innerWidth) return false;
    for (let e = el; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.display === 'none' || s.visibility === 'hidden') return false;
      if (Number(s.opacity) === 0 && !(e instanceof HTMLInputElement)) return false;
    }
    return true;
  };

  const controls = [...document.querySelectorAll(INTERACTIVE)]
    .filter(visible)
    .filter((el) => !el.closest('[inert]'));
  // A radio or checkbox stretched over its label is one target with the label.
  const targets = controls.filter((el) => !el.closest('label') || el.matches('input'));

  let atRest = 0;
  const unregistered = [];
  const counted = [];
  for (const el of targets) {
    if (el.closest(OVERLAY)) continue;
    const placeEl = el.closest('[data-place]');
    const place = placeEl?.getAttribute('data-place');
    if (place === 'row' || el.closest('.screen-frame li')) continue;
    if (place && !COUNTED.has(place)) continue;
    if (!place) unregistered.push(el.getAttribute('aria-label') || el.textContent?.trim() || el.tagName);
    atRest++;
    counted.push(el.getAttribute('data-action') || el.getAttribute('aria-label') || el.textContent?.trim());
  }

  let contextControls = 0;
  for (const surface of document.querySelectorAll('[role="dialog"], dialog[open], .selection[role="toolbar"]')) {
    if (!visible(surface)) continue;
    const inside = [...surface.querySelectorAll(INTERACTIVE)]
      .filter(visible)
      .filter((el) => el.closest('[data-place]')?.getAttribute('data-place') !== 'row');
    contextControls = Math.max(contextControls, inside.length);
  }

  let smallestTarget = null;
  for (const el of targets) {
    const r = el.getBoundingClientRect();
    const side = Math.round(Math.min(r.width, r.height));
    smallestTarget = smallestTarget === null ? side : Math.min(smallestTarget, side);
  }

  const sizes = new Set();
  const weights = new Set();
  let smallestFont = null;
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.textContent?.trim()) continue;
    const el = node.parentElement;
    if (!el || !visible(el) || el.closest('.katex')) continue;
    const s = getComputedStyle(el);
    const size = Number.parseFloat(s.fontSize);
    sizes.add(size);
    weights.add(s.fontWeight);
    smallestFont = smallestFont === null ? size : Math.min(smallestFont, size);
  }

  const stage = document.querySelector('.stage');
  const panel = document.querySelector('[data-key-scope="panel"]');
  const pageShare = stage && !panel
    ? Math.round(
        ((stage.getBoundingClientRect().width * stage.getBoundingClientRect().height) /
          (innerWidth * innerHeight)) *
          1000,
      ) / 1000
    : null;

  return {
    controlsAtRest: atRest,
    counted,
    unregistered,
    contextControls,
    pageShare,
    smallestTarget,
    smallestFont,
    overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    typeSizes: [...sizes].sort((a, b) => a - b),
    fontWeights: [...weights].sort(),
  };
}

export async function collectMetrics(page) {
  return page.evaluate(measure);
}
