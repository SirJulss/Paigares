// Starts and stops the real home server for a test: `paigares serve` on a loopback port with its
// own data directory, and the command line beside it (`paigares user add`, `paigares pair`), as
// the person runs it. `run.sh` builds the binary.

import { execFile, spawn, type ChildProcess } from 'node:child_process';
import { closeSync, existsSync, openSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { waitFor } from './webdriver.ts';

/** The server binary: `PAIGARES_HOME_SERVER`, else the debug build in cargo's target directory. */
function serverBinary(): string {
  const named = process.env['PAIGARES_HOME_SERVER'];
  if (named) return resolve(named);
  const target = process.env['CARGO_TARGET_DIR'] ?? resolve(import.meta.dirname, '../../target');
  return join(target, 'debug', 'paigares');
}

/** Whether a listener can have this port on 127.0.0.1 now. */
function free(port: number): Promise<boolean> {
  return new Promise((done) => {
    const probe = createServer();
    probe.once('error', () => done(false));
    probe.listen(port, '127.0.0.1', () => probe.close(() => done(true)));
  });
}

/**
 * The first free port from the runbooks' 8795 on. Never one the system hands out by itself
 * (from 32768): the apps keep connecting to it while the server is stopped, and a connection
 * within loopback whose own port happens to be the one it calls would connect to itself. `fetch`
 * refuses none of these.
 */
async function freePort(): Promise<number> {
  for (let port = 8795; port < 8895; port++) if (await free(port)) return port;
  throw new Error('no free port for the home server from 8795 to 8894');
}

/** One home server: its data directory, its address and, while it runs, its process. */
export class HomeServer {
  static readonly NAME = 'Heimserver Test';
  readonly url: string;
  readonly #binary: string;
  readonly #env: NodeJS.ProcessEnv;
  readonly #log: string;
  #process: ChildProcess | undefined;

  private constructor(binary: string, dataDir: string, port: number, log: string) {
    this.#binary = binary;
    this.#log = log;
    this.url = `http://127.0.0.1:${port}`;
    this.#env = {
      ...process.env,
      PAIGARES_SERVER_DATA_DIR: dataDir,
      PAIGARES_SERVER_LISTEN: `127.0.0.1:${port}`,
      PAIGARES_SERVER_NAME: HomeServer.NAME,
      NO_COLOR: '1',
    };
  }

  /** Starts a server on `dataDir`; what it logs goes to the file `log`. */
  static async start(dataDir: string, log: string): Promise<HomeServer> {
    const binary = serverBinary();
    if (!existsSync(binary)) {
      throw new Error(`${binary} is missing: build it with cargo build -p paigares-server`);
    }
    const server = new HomeServer(binary, dataDir, await freePort(), log);
    rmSync(log, { force: true });
    await server.serve();
    return server;
  }

  /** Runs `paigares serve`, again after a {@link stop} on the same data and address. */
  async serve(): Promise<void> {
    const log = openSync(this.#log, 'a');
    const child = spawn(this.#binary, ['serve'], { env: this.#env, stdio: ['ignore', log, log] });
    closeSync(log);
    this.#process = child;
    try {
      await waitFor('the home server to answer', async () => {
        if (child.exitCode !== null) return true;
        return (await fetch(`${this.url}/api/v1/hello`)).ok;
      });
    } catch (error) {
      await this.stop();
      throw error;
    }
    if (child.exitCode !== null) {
      throw new Error(`paigares serve ended with ${child.exitCode}; see ${this.#log}`);
    }
  }

  /** `paigares <args>` beside the running server: what it prints. */
  async cli(...args: string[]): Promise<string> {
    const { stdout } = await promisify(execFile)(this.#binary, args, { env: this.#env });
    return stdout;
  }

  /** Stops the server as `docker stop` does (SIGTERM) and waits until its process is gone. */
  async stop(): Promise<void> {
    const child = this.#process;
    this.#process = undefined;
    if (!child || child.exitCode !== null || child.signalCode !== null) return;
    const exited = new Promise((done) => child.once('exit', done));
    child.kill('SIGTERM');
    const late = setTimeout(() => child.kill('SIGKILL'), 10_000);
    await exited;
    clearTimeout(late);
  }
}
