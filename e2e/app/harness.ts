// Starts and stops the real app for a test: Paigares Next (the `paigares-app` binary) under
// tauri-driver, on the display the runner provides (Xvfb in `run.sh`), with its own data
// directory. One driver per start, so every start has its own environment
// (`PAIGARES_DATA_DIR`) and a killed app leaves no driver state behind.

import { spawn, type ChildProcess } from 'node:child_process';
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { Session, waitFor, type Point } from './webdriver.ts';

/** The app binary: `PAIGARES_APP`, else the debug build in cargo's target directory. */
export function appBinary(): string {
  const named = process.env['PAIGARES_APP'];
  if (named) return resolve(named);
  const target = process.env['CARGO_TARGET_DIR'] ?? resolve(import.meta.dirname, '../../target');
  return join(target, 'debug', 'paigares-app');
}

/** A fresh, empty data directory; the caller removes it with {@link removeDir}. */
export function freshDataDir(): string {
  return mkdtempSync(join(tmpdir(), 'paigares-app-test-'));
}

export function removeDir(dir: string): void {
  rmSync(dir, { recursive: true, force: true });
}

// Not from 4600 on, as before: `fetch` refuses 5060 and 5061 (SIP) as bad ports, so about one run
// in twenty waited for a driver that was there. It refuses none from 7000 to 7700.
let nextPort = 7000 + (process.pid % 300) * 2;

/** The app's process: the one running the binary with this data directory. */
function appPid(binary: string, dataDir: string): number | undefined {
  for (const entry of readdirSync('/proc')) {
    if (!/^\d+$/.test(entry)) continue;
    try {
      if (basename(readlinkSync(`/proc/${entry}/exe`)) !== basename(binary)) continue;
      const env = readFileSync(`/proc/${entry}/environ`, 'utf8').split('\0');
      if (env.includes(`PAIGARES_DATA_DIR=${dataDir}`)) return Number(entry);
    } catch {
      // The process ended, or is not ours to read.
    }
  }
  return undefined;
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/** The WebKit process that shows the page of the app `pid`; undefined while there is none. */
function pagePid(pid: number): number | undefined {
  for (const entry of readdirSync('/proc')) {
    if (!/^\d+$/.test(entry)) continue;
    try {
      if (basename(readlinkSync(`/proc/${entry}/exe`)) !== 'WebKitWebProcess') continue;
      // "pid (name) state ppid …": the name may hold spaces and brackets.
      const stat = readFileSync(`/proc/${entry}/stat`, 'utf8');
      if (stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1] === String(pid)) return Number(entry);
    } catch {
      // The process ended, or is not ours to read.
    }
  }
  return undefined;
}

/** Stops tauri-driver and the WebKitWebDriver it started (one process group). */
function stopGroup(driver: ChildProcess): void {
  if (driver.pid === undefined) return;
  try {
    process.kill(-driver.pid, 'SIGKILL');
  } catch {
    // Already gone.
  }
}

/**
 * A D-Bus session of its own, as every login on a desktop has one: the app is single-instance per
 * session, so two apps that are to run side by side as two devices each need one. The bus starts
 * nothing by itself (no service files), so no portal or keyring of the machine joins in.
 */
export class SessionBus {
  readonly address: string;
  readonly #daemon: ChildProcess;
  readonly #dir: string;

  private constructor(address: string, daemon: ChildProcess, dir: string) {
    this.address = address;
    this.#daemon = daemon;
    this.#dir = dir;
  }

  static async start(): Promise<SessionBus> {
    const dir = mkdtempSync(join(tmpdir(), 'paigares-app-bus-'));
    const config = join(dir, 'session.conf');
    writeFileSync(
      config,
      `<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
         "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
       <busconfig>
         <type>session</type>
         <listen>unix:path=${join(dir, 'bus')}</listen>
         <policy context="default">
           <allow send_destination="*" eavesdrop="true"/>
           <allow eavesdrop="true"/>
           <allow own="*"/>
         </policy>
       </busconfig>`,
    );
    const daemon = spawn(
      'dbus-daemon',
      [`--config-file=${config}`, '--nofork', '--print-address=1'],
      { stdio: ['ignore', 'pipe', 'inherit'] },
    );
    const address = await new Promise<string>((done, fail) => {
      let printed = '';
      daemon.once('error', fail);
      daemon.once('exit', (code) => fail(new Error(`dbus-daemon ended with ${code}`)));
      daemon.stdout.on('data', (chunk) => {
        printed += String(chunk);
        const [line, rest] = printed.split('\n');
        if (line && rest !== undefined) done(line);
      });
    });
    return new SessionBus(address, daemon, dir);
  }

  async stop(): Promise<void> {
    if (this.#daemon.exitCode === null && this.#daemon.signalCode === null) {
      const exited = new Promise((done) => this.#daemon.once('exit', done));
      this.#daemon.kill('SIGTERM');
      await exited;
    }
    removeDir(this.#dir);
  }
}

/** One running app with its WebDriver session. */
export class App {
  readonly session: Session;
  readonly dataDir: string;
  readonly pid: number;
  readonly #driver: ChildProcess;

  private constructor(session: Session, dataDir: string, pid: number, driver: ChildProcess) {
    this.session = session;
    this.dataDir = dataDir;
    this.pid = pid;
    this.#driver = driver;
  }

  /** Starts the app on `dataDir` and waits until the first screen is there. */
  static async start(dataDir: string, env: Record<string, string> = {}): Promise<App> {
    const binary = appBinary();
    if (!existsSync(binary)) {
      throw new Error(`${binary} is missing: build it with cargo build -p paigares-app`);
    }
    const port = nextPort;
    nextPort += 2;
    const driver = spawn(
      'tauri-driver',
      ['--port', String(port), '--native-port', String(port + 1)],
      {
        env: {
          ...process.env,
          PAIGARES_DATA_DIR: dataDir,
          // English, whatever the machine speaks: the tests read a few texts.
          LANGUAGE: 'en',
          LANG: 'C.UTF-8',
          // Software rendering: Xvfb has no GPU, and the DMA-BUF renderer needs one.
          WEBKIT_DISABLE_DMABUF_RENDERER: '1',
          // No session bus for the app, as in a container. Some tests start a second app on its
          // own data directory while the first one runs; on a desktop session bus the
          // single-instance plugin would hand that launch to the first app, and the second one
          // would never start (seen on the CI runner, 14 December 2026).
          DBUS_SESSION_BUS_ADDRESS: 'unix:path=/nonexistent/paigares-e2e-session-bus',
          ...env,
        },
        stdio: ['ignore', 'ignore', 'inherit'],
        // Its own process group, so stopping it takes WebKitWebDriver along.
        detached: true,
      },
    );
    const server = `http://127.0.0.1:${port}`;
    let app: App | undefined;
    try {
      await waitFor(
        'tauri-driver to listen',
        async () => (await fetch(`${server}/status`)).ok,
        Boolean,
        10_000,
      );
      const session = await Session.start(server, binary);
      const pid = await waitFor('the app process', async () => appPid(binary, dataDir));
      app = new App(session, dataDir, pid as number, driver);
      await app.waitForScreen();
      return app;
    } catch (error) {
      if (app) await app.stop();
      else stopGroup(driver);
      throw error;
    }
  }

  /** Waits until a screen is mounted and its first load is over. */
  async waitForScreen(): Promise<void> {
    await waitFor(
      'the first screen',
      () =>
        this.session.execute<boolean>(
          `return location.protocol === 'tauri:' &&
             document.querySelector('#app > *') !== null &&
             document.querySelector('[aria-busy="true"]') === null;`,
        ),
      Boolean,
      30_000,
    );
  }

  /** Quits as a person does: closes the window and waits for the process to end. */
  async quit(): Promise<void> {
    await this.session.closeWindow().catch(() => undefined);
    await waitFor('the app to exit', async () => !alive(this.pid), Boolean, 10_000);
    await this.#stopDriver();
  }

  /** `kill -9`: the process is gone at once, nothing gets to clean up. */
  async kill(): Promise<void> {
    process.kill(this.pid, 'SIGKILL');
    await waitFor('the killed app to be gone', async () => !alive(this.pid), Boolean, 5_000);
    await this.#stopDriver();
  }

  /**
   * Ends the process that shows the page, as a crash of the web engine does, and waits until
   * another one shows it and the page has written to the library: it opened a lecture, which
   * records the place. The WebDriver session ends with the old process, so nothing else can be
   * asked of this app.
   */
  async crashPage(): Promise<void> {
    const before = pagePid(this.pid);
    if (before === undefined) throw new Error('no web process');
    const written = () => statSync(join(this.dataDir, 'library.sqlite-wal')).mtimeMs;
    const last = written();
    process.kill(before, 'SIGKILL');
    await waitFor(
      'another web process',
      async () => pagePid(this.pid),
      (now) => now !== undefined && now !== before,
      10_000,
    );
    await waitFor(
      'the page to reach the core again',
      async () => written(),
      (now) => now > last,
    );
  }

  /** Ends the app however it is doing (test teardown). */
  async stop(): Promise<void> {
    await this.session.end();
    if (alive(this.pid)) process.kill(this.pid, 'SIGKILL');
    await this.#stopDriver();
  }

  async #stopDriver(): Promise<void> {
    if (this.#driver.exitCode !== null || this.#driver.signalCode !== null) return;
    const exited = new Promise((done) => this.#driver.once('exit', done));
    stopGroup(this.#driver);
    await exited;
  }

  // ----- the core, through the app's own IPC -----

  /** A JSON operation of the core, sent from the page like the UI sends it. */
  async core<T>(name: string, args: object = {}): Promise<T> {
    return this.session.executeAsync<T>(
      `return window.__TAURI_INTERNALS__.invoke('call', { name: arguments[0], args: arguments[1] });`,
      name,
      args,
    );
  }

  /**
   * The ink batch of a page through `call_bin`, as the UI fetches it: the raw answer's size, its
   * magic, its record count and the id of every stroke in it (docs/api/test1.md §3.2).
   */
  async inkPage(
    page: string,
  ): Promise<{ bytes: number; magic: string; records: number; strokes: string[] }> {
    return this.session.executeAsync(
      `const name = new TextEncoder().encode('ink.page');
       const args = new TextEncoder().encode(JSON.stringify({ page: arguments[0] }));
       const frame = new Uint8Array(10 + name.length + args.length);
       const view = new DataView(frame.buffer);
       frame.set([0x50, 0x47, 0x43, 0x31], 0);
       view.setUint16(4, name.length, true);
       frame.set(name, 6);
       view.setUint32(6 + name.length, args.length, true);
       frame.set(args, 10 + name.length);
       const answer = new Uint8Array(await window.__TAURI_INTERNALS__.invoke('call_bin', frame));
       const batch = new DataView(answer.buffer);
       const strokes = [];
       for (let at = 36; at < answer.length; ) {
         const id = answer.slice(at, at + 16);
         strokes.push([...id].map((b) => b.toString(16).padStart(2, '0')).join(''));
         const flags = answer[at + 16];
         at += 24 + batch.getUint32(at + 20, true);
         at += (flags & 1 ? 24 : 0) + (flags & 2 ? 8 : 0) + (flags & 4 ? 16 : 0);
       }
       return {
         bytes: answer.length,
         magic: String.fromCharCode(...answer.slice(0, 4)),
         records: batch.getUint32(32, true),
         strokes,
       };`,
      page,
    );
  }

  // ----- the UI -----

  /** Clicks the control of a registry action (`data-action`). */
  async act(action: string): Promise<void> {
    const css = `[data-action="${action}"]`;
    const element = await waitFor(`the control ${action}`, () => this.session.find(css));
    if (element) await this.session.click(element);
  }

  /** Clicks the first button, link or menu item whose text or label is `name`. */
  async press(name: string): Promise<void> {
    const literal = JSON.stringify(name);
    const xpath =
      `//*[self::button or self::a or @role="menuitem" or @role="menuitemcheckbox"]` +
      `[normalize-space(.)=${literal} or @aria-label=${literal}]`;
    const element = await waitFor(`"${name}"`, () => this.session.findXPath(xpath));
    if (element) await this.session.click(element);
  }

  /** Clicks the menu item whose text starts with `name` (its shortcut may follow). */
  async pressItem(name: string): Promise<void> {
    const xpath = `//*[@role="menuitem" or @role="menuitemcheckbox"][starts-with(normalize-space(.), ${JSON.stringify(name)})]`;
    const element = await waitFor(`the menu item "${name}"`, () => this.session.findXPath(xpath));
    if (element) await this.session.click(element);
  }

  /**
   * Clicks the first link whose address contains `part`, for example `/lecture/<id>`. The
   * screens rename and redraw their links; the addresses stay.
   */
  async pressHref(part: string): Promise<void> {
    const css = `a[href*=${JSON.stringify(part)}]`;
    const element = await waitFor(`a link to ${part}`, () => this.session.find(css));
    // The driver scrolls a target only to the top edge, where the course's sticky header lies
    // over it ("element click intercepted"); a person scrolls it into the middle first.
    await this.session.execute(
      `document.querySelector(${JSON.stringify(css)})?.scrollIntoView({ block: 'center' });`,
    );
    if (element) await this.session.click(element);
  }

  /** Types `text` into the field with this visible label. */
  async fill(label: string, text: string): Promise<void> {
    const xpath = `//input[@id=//label[normalize-space(.)=${JSON.stringify(label)}]/@for]`;
    const field = await waitFor(`the field "${label}"`, () => this.session.findXPath(xpath));
    if (field) await this.session.type(field, text);
  }

  /** What the window shows as text. */
  async text(): Promise<string> {
    return this.session.execute<string>('return document.body.innerText;');
  }

  /** The place the router shows: the hash without `#`. */
  async route(): Promise<string> {
    return this.session.execute<string>('return location.hash.slice(1);');
  }

  /** Waits until the editor's page stack accepts ink. */
  async editorReady(): Promise<void> {
    await waitFor(
      'the editor',
      () =>
        this.session.execute<boolean>(
          `return document.querySelector('.stage')?.getAttribute('aria-busy') === 'false';`,
        ),
      Boolean,
      30_000,
    );
  }

  /** Points across the page, as fractions of the page area's width. */
  async onPage(fractions: Point[]): Promise<Point[]> {
    const box = await this.session.execute<{ x: number; y: number; width: number }>(
      `const r = document.querySelector('.stage').getBoundingClientRect();
       return { x: r.x, y: r.y, width: r.width };`,
    );
    return fractions.map((f) => ({ x: box.x + f.x * box.width, y: box.y + f.y * box.width }));
  }
}
