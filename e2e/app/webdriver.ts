// A W3C WebDriver client, as small as the real-app tests need: sessions, scripts, elements,
// pointer and key actions, screenshots. It speaks plain JSON over `fetch` to tauri-driver, which
// forwards to WebKitWebDriver. Our own code instead of a WebDriver library: about 150 lines cover
// everything the tests use, and no package enters the workspace for it (CLAUDE.md, "A dependency
// needs a reason").

export class WebDriverError extends Error {
  readonly code: string;
  constructor(code: string, message: string) {
    super(`${code}: ${message}`);
    this.name = 'WebDriverError';
    this.code = code;
  }
}

/** The key of an element reference in WebDriver JSON. */
const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';

export interface ElementRef {
  [ELEMENT]: string;
}

export type PointerKind = 'mouse' | 'pen' | 'touch';

export interface Point {
  x: number;
  y: number;
}

async function request(method: string, url: string, body?: unknown): Promise<unknown> {
  const response = await fetch(url, {
    method,
    headers: { 'content-type': 'application/json; charset=utf-8' },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
  const text = await response.text();
  let value: unknown;
  try {
    value = (JSON.parse(text) as { value: unknown }).value;
  } catch {
    throw new WebDriverError('bad response', `${method} ${url}: ${text.slice(0, 200)}`);
  }
  const failure = value as { error?: string; message?: string } | null;
  if (!response.ok || (failure && typeof failure === 'object' && failure.error)) {
    throw new WebDriverError(failure?.error ?? String(response.status), failure?.message ?? text);
  }
  return value;
}

/** One WebDriver session: one start of the app. */
export class Session {
  readonly #base: string;

  private constructor(base: string) {
    this.#base = base;
  }

  /** Starts `application` through the driver at `server` (`tauri:options`). */
  static async start(server: string, application: string): Promise<Session> {
    const value = (await request('POST', `${server}/session`, {
      capabilities: { alwaysMatch: { 'tauri:options': { application } } },
    })) as { sessionId: string };
    const session = new Session(`${server}/session/${value.sessionId}`);
    // A script may wait for a core call; the default of 30 s is fine, but say it.
    await request('POST', `${session.#base}/timeouts`, { script: 30_000 });
    return session;
  }

  /** Ends the session; the driver stops the app. */
  async end(): Promise<void> {
    await request('DELETE', this.#base).catch(() => undefined);
  }

  /** Closes the window, as the person does: the app quits. */
  async closeWindow(): Promise<void> {
    await request('DELETE', `${this.#base}/window`);
  }

  async url(): Promise<string> {
    return (await request('GET', `${this.#base}/url`)) as string;
  }

  /** Runs `script` as a function body in the page; `arguments` are `args`. */
  async execute<T>(script: string, ...args: unknown[]): Promise<T> {
    return (await request('POST', `${this.#base}/execute/sync`, { script, args })) as T;
  }

  /**
   * Runs an async function body in the page and answers what it returns. A rejection comes back
   * as an error with the reason's JSON, so API errors of the core stay readable.
   */
  async executeAsync<T>(body: string, ...args: unknown[]): Promise<T> {
    const script = `
      const done = arguments[arguments.length - 1];
      const args = Array.prototype.slice.call(arguments, 0, -1);
      (async function () { ${body} }).apply(null, args).then(
        (value) => done({ ok: true, value: value === undefined ? null : value }),
        (reason) => done({ ok: false, reason: reason instanceof Error ? String(reason) : JSON.stringify(reason) }),
      );`;
    const answer = (await request('POST', `${this.#base}/execute/async`, { script, args })) as
      { ok: true; value: T } | { ok: false; reason: string };
    if (!answer.ok) throw new WebDriverError('script rejected', answer.reason);
    return answer.value;
  }

  /** The first element matching a CSS selector, or undefined. */
  async find(css: string): Promise<ElementRef | undefined> {
    const found = (await request('POST', `${this.#base}/elements`, {
      using: 'css selector',
      value: css,
    })) as ElementRef[];
    return found[0];
  }

  /** The first element matching an XPath expression, or undefined. */
  async findXPath(xpath: string): Promise<ElementRef | undefined> {
    const found = (await request('POST', `${this.#base}/elements`, {
      using: 'xpath',
      value: xpath,
    })) as ElementRef[];
    return found[0];
  }

  async click(element: ElementRef): Promise<void> {
    await request('POST', `${this.#base}/element/${element[ELEMENT]}/click`, {});
  }

  async type(element: ElementRef, text: string): Promise<void> {
    await request('POST', `${this.#base}/element/${element[ELEMENT]}/value`, { text });
  }

  async text(element: ElementRef): Promise<string> {
    return (await request('GET', `${this.#base}/element/${element[ELEMENT]}/text`)) as string;
  }

  async rect(
    element: ElementRef,
  ): Promise<{ x: number; y: number; width: number; height: number }> {
    return (await request('GET', `${this.#base}/element/${element[ELEMENT]}/rect`)) as {
      x: number;
      y: number;
      width: number;
      height: number;
    };
  }

  /** Presses keys; `` is Control, `` Shift (WebDriver key codes). */
  async keys(...keys: string[]): Promise<void> {
    const actions = [
      ...keys.map((value) => ({ type: 'keyDown', value })),
      ...keys.toReversed().map((value) => ({ type: 'keyUp', value })),
    ];
    await request('POST', `${this.#base}/actions`, {
      actions: [{ type: 'key', id: 'keyboard', actions }],
    });
    await request('DELETE', `${this.#base}/actions`);
  }

  /** One contact along `points` (viewport CSS px): down at the first, up at the last. */
  async stroke(kind: PointerKind, points: Point[], stepMs = 16): Promise<void> {
    const [first, ...rest] = points;
    if (!first) return;
    const move = (p: Point, duration: number) => ({
      type: 'pointerMove',
      duration,
      origin: 'viewport',
      x: Math.round(p.x),
      y: Math.round(p.y),
    });
    await request('POST', `${this.#base}/actions`, {
      actions: [
        {
          type: 'pointer',
          id: `${kind}-1`,
          parameters: { pointerType: kind },
          actions: [
            move(first, 0),
            { type: 'pointerDown', button: 0 },
            ...rest.map((p) => move(p, stepMs)),
            { type: 'pointerUp', button: 0 },
          ],
        },
      ],
    });
    await request('DELETE', `${this.#base}/actions`);
  }

  /** Turns the wheel at `at` (viewport CSS px) by `deltaY` px: scrolls what is under it. */
  async wheel(at: Point, deltaY: number): Promise<void> {
    await request('POST', `${this.#base}/actions`, {
      actions: [
        {
          type: 'wheel',
          id: 'wheel-1',
          actions: [
            {
              type: 'scroll',
              duration: 0,
              origin: 'viewport',
              x: Math.round(at.x),
              y: Math.round(at.y),
              deltaX: 0,
              deltaY: Math.round(deltaY),
            },
          ],
        },
      ],
    });
    await request('DELETE', `${this.#base}/actions`);
  }

  /** A PNG of the window. */
  async screenshot(): Promise<Buffer> {
    return Buffer.from((await request('GET', `${this.#base}/screenshot`)) as string, 'base64');
  }
}

/** Polls `read` until `accept` likes its answer; throws with `what` and the last answer. */
export async function waitFor<T>(
  what: string,
  read: () => Promise<T>,
  accept: (value: T) => boolean = Boolean,
  timeoutMs = 15_000,
): Promise<T> {
  const deadline = Date.now() + timeoutMs;
  let last: T | undefined;
  let failure: unknown;
  for (;;) {
    try {
      last = await read();
      failure = undefined;
      if (accept(last)) return last;
    } catch (error) {
      failure = error;
    }
    if (Date.now() > deadline) {
      // `fetch` says only "fetch failed"; its cause names the reason.
      const cause = failure instanceof Error && failure.cause ? ` (${String(failure.cause)})` : '';
      const seen = failure ? `${String(failure)}${cause}` : JSON.stringify(last);
      throw new Error(`timed out after ${timeoutMs} ms waiting for ${what}; last: ${seen}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}
