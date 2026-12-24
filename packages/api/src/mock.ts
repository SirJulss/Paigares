// MockBackend: the Test 1 contract in memory, for UI work and browser e2e without the core.
//
// It follows docs/api/test1.md closely: courses with Vorlesung 1 and its first page (derived id),
// numbering, pages that come into being with their first stroke, ink batches both ways, the
// trash with restore and purge, an undo journal per session (200 steps, cross-page steps, scroll
// target, never touching what another window changed since), reading positions, preferences and
// events. Where it differs from the core it says so:
// - nothing is saved; a reload starts from the seed again;
// - stroke bytes are checked only for their version byte and bounds, not fully decoded;
// - search finds course titles only, with the core's spellings (umlauts, ß, word starts, words
//   inside compounds) but without typo matching; every hit scores the same, in library order;
// - undo compares fields of rows (a course's title, a stroke's transform) and remembers which
//   session wrote each of them last, where the core keeps keys of Loro maps and their peers. The
//   outcome is the same (docs/api/test1.md §5).
// - the home server is a scenario in memory (./mock-server.ts): pairing, the status and the
//   device list answer as the scenario says, and nothing syncs;
// - it reads no files: `dropPdf` stands in for a drop on the window and grants bytes in memory;
//   their blob hash is a stand-in, not BLAKE3, and new slide pages get fresh ids instead of
//   derived ones.
// - Test 3 (the Reinschrift panel, the reader, the export): it has no segmentation kernel, no
//   model and no writers. Blocks come from a stand-in segmentation and readings from a fixed
//   list (typeset-demo.ts); corrections are kept per block, with undo; an export asks for the
//   pictures of its slides and waits for them as the core does, but only counts its pages and
//   keeps a small placeholder file. `MockOptions.scenario` puts it into the states the screen
//   specs name (`?mock=no-reader` and so on).

import { BackendError, type Backend, type Req, type Res } from './backend';
import { LIMITS, OPS, type OpName } from './generated/api';
import { IdGenerator, firstPageId, idToBigInt } from './id';
import type {
  ApiError,
  ApiEvent,
  Applied,
  Block,
  BlockAt,
  BlockType,
  CourseSummary,
  Doc,
  DocId,
  ErrorCode,
  ErrorParam,
  ExportFormat,
  InkDelta,
  JobId,
  Location,
  Matrix,
  PageBackground,
  PageRect,
  PageSummary,
  Paper,
  Position,
  Prefs,
  ReaderStatus,
  SectionId,
  SectionKind,
  SectionRef,
  SectionSummary,
  SessionId,
  SlideWanted,
  StrokeId,
  Topic,
  TrashItem,
  TrashRef,
  UndoResult,
  UndoState,
  UserId,
} from './model';
import { brokenPdf, encryptedPdf, slidePdf, type SlideOptions } from './demo-pdf';
import { MockHomeServer, type MockServerKind } from './mock-server';
import { strokeBounds, unionRect } from './stroke';
import {
  BROKEN_READING,
  SAME_AT,
  SAME_MISREADING,
  UNCERTAIN_AT,
  cannedReading,
  contentOf,
  differingSpan,
  DRAWING,
  DRAWING_AT,
  isBlank,
  isRead,
  segment,
  sourceOf,
  uncertain,
  type CannedReading,
  type Segment,
} from './typeset-demo';
import {
  decodeInkRequest,
  encodeInkBatch,
  isValidMatrix,
  penColourCode,
  WireError,
  type InkRecord,
  type StyleOverride,
} from './wire';

const DAY_MS = 86_400_000;

/**
 * A state of the Test 3 screens the mock can be put into (`?mock=<scenario>` on the demo data;
 * `docs/screens/latex-panel.md` and `docs/screens/export.md`, "States"):
 * - `latex-invalid`: the first uncertain block of the lecture to check carries a reading KaTeX
 *   rejects (status `parse_error`);
 * - `no-reader`: nobody reads (`reader.status` is `off`), every block waits as ink;
 * - `no-model`: this device would read but has no model; `reader.download` loads it;
 * - `model-fail`: as `no-model`, but the connection breaks half way: `no_model` with the reason
 *   (`error.model_network`). Asked again, the download goes on from there and ends well;
 * - `no-download`: the same, and `reader.download` answers as where nothing can download (no `curl`,
 *   a phone): `not_implemented`, with the command to use instead;
 * - `no-runtime`: the model is there, but not the program that runs it (`no_runtime`);
 * - `reader-failing`: that program ends with code 127 every time (`failing`); `reader.retry` cures
 *   it;
 * - `reader-offline`: the home server reads and cannot be reached;
 * - `typeset-fail`: `typeset.get` fails;
 * - `export`: exports take long enough to show the progress card;
 * - `export-writefail`: every export fails while writing its file;
 * - `export-typesetfail`: exports of typeset formats fail in typesetting.
 *
 * And the PDF import (`docs/screens/pdf-import.md`, "States"); "Datei wählen" (`pdf.choose`)
 * picks a deck of 12 slides unless the scenario says otherwise:
 * - `pdf`: a deck of 30 slides that reads slowly, so the progress card shows;
 * - `pdf-large`: the chosen file is over the core's size limit;
 * - `pdf-corrupt`: the chosen file starts like a PDF and is none;
 * - `pdf-encrypted`: the chosen PDF asks for a password;
 * - `pdf-savefail`: the import cannot write (disk full);
 * - `pdf-notpdf`: the chosen file is not a PDF at all;
 * - `pdf-notext`: the deck has no text (a scan).
 */
export type MockScenario = (typeof MOCK_SCENARIOS)[number];

/** Every {@link MockScenario}. */
export const MOCK_SCENARIOS = [
  'latex-invalid',
  'no-reader',
  'no-model',
  'model-fail',
  'no-download',
  'no-runtime',
  'reader-failing',
  'reader-offline',
  'typeset-fail',
  'export',
  'export-writefail',
  'export-typesetfail',
  'pdf',
  'pdf-large',
  'pdf-corrupt',
  'pdf-encrypted',
  'pdf-savefail',
  'pdf-notpdf',
  'pdf-notext',
] as const;

/** Options of {@link MockBackend}. */
export interface MockOptions {
  /** The clock; defaults to `Date.now`. */
  now?: () => number;
  /** Delay of every call in ms, to see loading states; 0 by default. */
  latencyMs?: number;
  /** How long a page of an export takes in the scenario `export` (at least 250 ms). */
  exportPageMs?: number;
  /** The person writing; a fixed id by default. */
  user?: UserId;
  /** The language of the stand-in readings; German by default. */
  language?: 'de' | 'en';
  /** A state of the Test 3 screens; none by default. */
  scenario?: MockScenario;
  /** How the home server behaves (./mock-server.ts); not paired by default. */
  server?: MockServerKind;
}

interface CourseRow {
  id: DocId;
  title: string;
  paper: Paper;
  created_at: number;
  trashed_at: number | null;
}

interface SectionRow {
  id: SectionId;
  course: DocId;
  kind: SectionKind;
  number: number;
  created_at: number;
  trashed_at: number | null;
}

interface PageRow {
  id: DocId;
  course: DocId;
  section: SectionId;
  order: number;
  created_at: number;
  trashed_at: number | null;
  trashed_number: number | null;
  background?: PageBackground;
}

/** A file the mock pretends was dropped (`dropPdf`). */
interface MockFile {
  name: string;
  bytes: Uint8Array;
  /** The size the file claims, where it stands for one too large to hold in the mock. */
  size?: number;
}

/** Limits of `pdf.import`, as in crates/model/src/pdf.rs. */
const PDF_PAGES_MAX = 2000;
/** Most bytes of an imported PDF (`PDF_BYTES_MAX`, 256 MiB). */
const PDF_BYTES_MAX = 256 * 1024 * 1024;
const PDF_SIDE_MIN = 1;
const PDF_SIDE_MAX = 14_400;
const PDF_ASPECT_MAX = 8;
const FILE_GRANTS_MAX = 16;
/** Most bytes one `blob.read` answers, as `BLOB_READ_MAX` in crates/model. */
const BLOB_READ_MAX = 4 * 1024 * 1024;

/** A stand-in for a BLAKE3 hash: 64 hex digits from FNV-1a over the bytes and their length. */
function standInHash(bytes: Uint8Array): string {
  let out = '';
  for (let round = 0; round < 8; round++) {
    let h = (0x811c9dc5 ^ round ^ bytes.length) >>> 0;
    for (const b of bytes) h = Math.imul(h ^ b, 0x01000193) >>> 0;
    out += h.toString(16).padStart(8, '0');
  }
  return out;
}

interface InkRow {
  stroke: Uint8Array;
  xf?: Matrix;
  style?: StyleOverride;
  author: UserId;
}

/**
 * What the person said about a block, by `<page>/<smallest stroke of the block>`: the core
 * keeps `reading` and `type` corrections in the page (crates/model/src/reading.rs).
 */
interface CorrectionRow {
  page: DocId;
  /** The corrected or confirmed source text. */
  text?: string;
  /** "Lesen als…". */
  block_type?: BlockType;
  /** The source the block showed before `text`, for "the same wrong readings". */
  replaced?: string;
  /** The block's region when `text` was set; another one since means the ink changed. */
  region?: string;
  at: number;
}

/** The pretended download of the model: the bytes that are there, and why the last one ended. */
interface MockDownload {
  done: number;
  state: 'waits' | 'runs' | 'over';
  error?: ApiError;
}

interface Rows {
  course: CourseRow;
  section: SectionRow;
  page: PageRow;
  ink: InkRow;
  correction: CorrectionRow;
}

type Table = keyof Rows;

interface Change<T extends Table = Table> {
  table: T;
  key: string;
  before: Rows[T] | undefined;
  after: Rows[T] | undefined;
}

type Step = Map<string, Change>;

type Put = <T extends Table>(table: T, key: string, row: Rows[T] | undefined) => void;

interface Session {
  user: UserId;
  undo: Step[];
  redo: Step[];
}

/** What undoing or redoing one change does: write `row` (undefined removes it), or skip. */
const SKIP = Symbol('skip');

interface Subscription {
  topics: Set<string>;
  onEvent: (event: ApiEvent) => void;
}

/** The default preferences (the same as `Prefs::default()` in crates/model). */
export function defaultPrefs(): Prefs {
  return {
    appearance: 'auto',
    theme_light: 'paigares-light',
    theme_dark: 'paigares-dark',
    language: 'system',
    pen: { kind: 'fountain', ink: 'ink', width: 240 },
    highlighter: { colour: 'yellow', width: 2400 },
    eraser: { mode: 'stroke', size: 'medium' },
    gestures: { two_finger_undo: false, barrel_erase: true },
    handedness: 'right',
    finger_mode: 'auto',
    pen_helper: 'auto',
    pen_seen: false,
    reader: 'auto',
    typeset_view: 'auto',
    export_format: 'study_pdf',
  };
}

function fail(
  code: ErrorCode,
  msgKey: string,
  params: Record<string, ErrorParam> = {},
): BackendError {
  const error: ApiError = { code, msg_key: msgKey, params, retryable: false };
  return new BackendError(error);
}

function topicKey(topic: Topic): string {
  switch (topic.topic) {
    case 'course':
      return `course/${topic.course}`;
    case 'page':
      return `page/${topic.page}`;
    case 'session':
      return `session/${topic.session}`;
    default:
      return topic.topic;
  }
}

function eventTopic(event: ApiEvent): string {
  switch (event.type) {
    default:
      return 'status';
    case 'library_changed':
      return 'library';
    case 'course_changed':
      return `course/${event.course}`;
    case 'ink_changed':
      return `page/${event.delta.page}`;
    case 'undo_changed':
      return `session/${event.session}`;
    case 'prefs_changed':
      return 'prefs';
    case 'trash_changed':
      return 'trash';
    case 'file_dropped':
    case 'file_hover':
      return 'files';
    case 'readings_changed':
      return `course/${event.course}`;
    case 'reader_changed':
      return 'reader';
    case 'export_progress':
    case 'export_slides':
    case 'export_done':
    case 'export_failed':
      return 'exports';
    case 'server_changed':
      return 'server';
  }
}

/** `m` after `first`, as `Matrix::after` in crates/model. */
export function matrixAfter(m: Matrix, first: Matrix): Matrix {
  const f = Math.fround;
  const [a, b, c, d, e, g] = m;
  const [a1, b1, c1, d1, e1, f1] = first;
  return [
    f(a * a1 + c * b1),
    f(b * a1 + d * b1),
    f(a * c1 + c * d1),
    f(b * c1 + d * d1),
    f(a * e1 + c * f1 + e),
    f(b * e1 + d * f1 + g),
  ];
}

/** The Test 1 contract in memory. */
export class MockBackend implements Backend {
  readonly #now: () => number;
  readonly #latency: number;
  readonly #exportPage: number;
  readonly #user: UserId;
  readonly #ids = new IdGenerator();
  readonly #sessions = new Map<SessionId, Session>();
  readonly #subs = new Set<Subscription>();
  readonly #courses = new Map<DocId, CourseRow>();
  readonly #sections = new Map<SectionId, SectionRow>();
  readonly #pages = new Map<DocId, PageRow>();
  readonly #ink = new Map<DocId, Map<StrokeId, InkRow>>();
  readonly #revs = new Map<DocId, number>();
  readonly #updated = new Map<string, number>();
  /**
   * Who wrote what last: the presence of a row (`table:key`) and each of its fields
   * (`table:key#field`), by session. The core reads this from Loro (the last peer of a key).
   */
  readonly #editors = new Map<string, SessionId>();
  /** The arguments each created course or section came with, for idempotent retries. */
  readonly #created = new Map<string, string>();
  #position: Position | null = null;
  #prefs: Prefs = defaultPrefs();
  /** PDFs `pdf.import` can read, by path, and the stored blobs. */
  /** Granted files by token, oldest first (insertion order). */
  readonly #grants = new Map<string, MockFile>();
  /** The pages `pdf.import` made (the core knows them by their derived ids). */
  #slidePages = new Set<DocId>();
  /** What the next `pdf.choose` answers (`chooseNext`); else the scenario's file. */
  #nextChoice: MockFile | 'cancel' | undefined;
  readonly #blobs = new Map<string, Uint8Array>();
  /** Set while the stored PDFs count as not here (`blobsAway`). */
  #blobsAway: string | undefined;
  readonly #language: 'de' | 'en';
  readonly #scenario: MockScenario | undefined;
  readonly #corrections = new Map<string, CorrectionRow>();
  /** Lectures whose readings include the uncertain ones (`seedToCheck`). */
  readonly #toCheck = new Set<SectionId>();
  /** The stand-in segmentation of a page, for its current rev. */
  readonly #segments = new Map<DocId, { rev: number; segments: Segment[] }>();
  /** Strokes written a moment ago, by page: their blocks are still "being read". */
  readonly #fresh = new Map<DocId, { at: number; strokes: Set<StrokeId> }>();
  /** The model download of `reader.download`, while it runs or after it finished. */
  #download: MockDownload = { done: 0, state: 'waits' };
  /** `reader-failing`: the reader was tried again (`reader.retry`), and it works now. */
  #cured = false;
  #export: MockExport | undefined;
  /** The newest finished export, for `export.read`. */
  #exported: { job: JobId; bytes: Uint8Array } | undefined;

  readonly #server: MockHomeServer;

  constructor(options: MockOptions = {}) {
    this.#now = options.now ?? Date.now;
    this.#latency = options.latencyMs ?? 0;
    this.#exportPage = Math.max(250, options.exportPageMs ?? this.#latency);
    this.#user = options.user ?? '01KCB0JR0000000000000000SR';
    this.#language = options.language ?? 'de';
    this.#scenario = options.scenario;
    this.#server = new MockHomeServer(
      options.server ?? 'none',
      this.#now,
      (events) => this.#emit(events),
      () => [...this.#courses.values()].filter((c) => c.trashed_at === null).length,
    );
  }

  /**
   * Stands in for a file dropped on the window: grants it and sends `file_dropped` with the
   * token, as the app's native side does. Answers the token.
   */
  dropPdf(name: string, bytes: Uint8Array, window = 'main'): string {
    const token = [...this.newId()]
      .map((c) => c.charCodeAt(0).toString(16))
      .join('')
      .slice(0, 32);
    this.#grants.set(token, { name, bytes: bytes.slice() });
    while (this.#grants.size > FILE_GRANTS_MAX) {
      const oldest = this.#grants.keys().next().value;
      if (oldest === undefined) break;
      this.#grants.delete(oldest);
    }
    this.#emit([{ type: 'file_dropped', token, name, window }]);
    return token;
  }

  /**
   * Stands in for files dragged over the window (`over`), or a drag that ended there with
   * `dropped` files: `file_hover`, as the app's native side sends it. Several dropped files are
   * granted none.
   */
  hoverFiles(over: boolean, dropped = 0, window = 'main'): void {
    this.#emit([{ type: 'file_hover', window, over, dropped }]);
  }

  /** A slide deck of `pages` pages as PDF bytes (demo data, e2e drops). */
  demoPdf(pages: number, options: SlideOptions = {}): Uint8Array {
    return slidePdf(pages, options);
  }

  /** PDFs the import's error states need: a broken one and one with a password. */
  badPdf(kind: 'broken' | 'encrypted'): Uint8Array {
    return kind === 'broken' ? brokenPdf() : encryptedPdf();
  }

  /**
   * What the next "Datei wählen" (`pdf.choose`) answers: a file, or `cancel` for a closed
   * dialog. Afterwards the scenario's file again.
   */
  chooseNext(choice: { name: string; bytes: Uint8Array } | 'cancel'): void {
    this.#nextChoice =
      choice === 'cancel' ? choice : { name: choice.name, bytes: choice.bytes.slice() };
  }

  /**
   * Stored PDFs are not on this device, as on one that got the pages from its home server
   * before their file: `blob.read` fails with `key` (`error.blob_on_its_way`,
   * `error.blob_not_on_server`). Without a key the files are here again, and every course is
   * said to have changed, as when a file arrives.
   */
  blobsAway(key?: string): void {
    this.#blobsAway = key;
    if (key === undefined) {
      this.#emit(
        [...this.#courses.keys()].map((course) => ({ type: 'course_changed', course }) as const),
      );
    }
  }

  /** The file "Datei wählen" picks in this scenario. */
  #scenarioFile(): MockFile {
    switch (this.#scenario) {
      case 'pdf':
        return { name: 'Folien_VL3.pdf', bytes: slidePdf(30, { pad: 256 * 1024 }) };
      case 'pdf-large':
        return { name: 'Vorlesungsaufzeichnung.pdf', bytes: slidePdf(1), size: 629_145_600 };
      case 'pdf-corrupt':
        return { name: 'Folien_kaputt.pdf', bytes: brokenPdf() };
      case 'pdf-encrypted':
        return { name: 'Klausur_2025.pdf', bytes: encryptedPdf() };
      case 'pdf-notpdf':
        return { name: 'Notizen.txt', bytes: new TextEncoder().encode('Notizen, keine PDF') };
      case 'pdf-notext':
        return { name: 'Scan_VL4.pdf', bytes: slidePdf(8, { text: false }) };
      default:
        return { name: 'Folien_VL3.pdf', bytes: slidePdf(12) };
    }
  }

  #granted(token: string): MockFile {
    const file = this.#grants.get(token);
    if (!file) throw fail('not_found', 'error.file_token');
    if (file.size !== undefined && file.size > PDF_BYTES_MAX) {
      throw fail('payload_too_large', 'error.pdf_too_large', {
        max: PDF_BYTES_MAX,
        size: file.size,
      });
    }
    const head = new TextDecoder('latin1').decode(file.bytes.slice(0, 1029));
    if (!head.includes('%PDF-')) throw fail('bad_request', 'error.pdf_invalid');
    return file;
  }

  /** A fresh id from the mock's generator (demo data and tests). */
  newId(): string {
    return this.#ids.next(this.#now());
  }

  async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    if (this.#latency > 0) await new Promise((r) => setTimeout(r, this.#latency));
    // The slow deck of the `pdf` scenario: every read and the copy of the file take their time, so
    // the progress card shows (pdf-import.md, "States").
    const slow = this.#scenario === 'pdf' ? { 'pdf.read': 400, 'pdf.store': 1500 } : {};
    const wait = (slow as Partial<Record<string, number>>)[name] ?? 0;
    if (wait > 0) await new Promise((r) => setTimeout(r, wait));
    if (!(name in OPS)) {
      throw fail('not_implemented', 'error.unknown_command', { command: String(name) });
    }
    // Copy in and out, so neither side can change the other's objects.
    const answer = this.#dispatch(name, structuredClone(args) as never);
    return structuredClone(answer) as Res<K>;
  }

  events(topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    const sub: Subscription = { topics: new Set(topics.map(topicKey)), onEvent };
    this.#subs.add(sub);
    return () => this.#subs.delete(sub);
  }

  // -------------------------------------------------------------------------------------------
  // Dispatch
  // -------------------------------------------------------------------------------------------

  #dispatch(name: OpName, a: never): unknown {
    const h = this.#handlers[name] as (args: never) => unknown;
    return h(a);
  }

  readonly #handlers: { [K in OpName]: (args: Req<K>) => Res<K> } = {
    'session.open': () => {
      const session = this.newId();
      this.#sessions.set(session, { user: this.#user, undo: [], redo: [] });
      return { session, user: this.#user, undo_limit: LIMITS.undoLimit };
    },
    'session.close': ({ session }) => {
      this.#sessions.delete(session);
      return null;
    },

    'library.list': () => ({
      courses: [...this.#courses.values()]
        .filter((c) => c.trashed_at === null)
        .map((c) => this.#courseSummary(c))
        .sort((x, y) => y.updated_at - x.updated_at || x.title.localeCompare(y.title)),
    }),
    'course.create': ({ session, id: course, section, title }) => {
      const s = this.#session(session);
      const clean = checkTitle(title);
      const page = firstPageId(section);
      if (this.#retry(course, JSON.stringify([section, clean]), section)) {
        return { course, section, page, undo: undoState(s) };
      }
      const now = this.#now();
      this.#tx(session, true, (put) => {
        put('course', course, {
          id: course,
          title: clean,
          paper: { pattern: 'grid', format: 'a4' },
          created_at: now,
          trashed_at: null,
        });
        put('section', section, this.#newSection(section, course, 1, now));
        put('page', page, this.#newPage(page, course, section, 1, now));
      });
      return { course, section, page, undo: undoState(s) };
    },
    'course.get': ({ course }) => {
      const c = this.#liveCourse(course);
      const sections = [...this.#sections.values()]
        .filter((s) => s.course === course && s.trashed_at === null)
        .sort((x, y) => x.kind.localeCompare(y.kind) || x.number - y.number)
        .map((s) => this.#sectionSummary(s));
      return {
        id: c.id,
        title: c.title,
        paper: { ...c.paper },
        created_at: c.created_at,
        updated_at: this.#updatedAt(c.id, c.created_at),
        sections,
      };
    },
    'course.rename': ({ session, course, title }) => {
      const clean = checkTitle(title);
      const c = this.#liveCourse(course);
      return this.#applied(session, (put) => put('course', course, { ...c, title: clean }));
    },
    'course.set_paper': ({ session, course, paper }) => {
      const c = this.#liveCourse(course);
      return this.#applied(session, (put) => put('course', course, { ...c, paper: { ...paper } }));
    },
    'course.trash': ({ session, course }) => {
      const c = this.#liveCourse(course);
      return this.#applied(session, (put) =>
        put('course', course, { ...c, trashed_at: this.#now() }),
      );
    },

    'section.create': ({ session, id, course }) => {
      const s = this.#session(session);
      const page = firstPageId(id);
      if (this.#retry(id, course)) {
        const sec = this.#sections.get(id);
        if (sec) return { section: sectionRef(sec), page, undo: undoState(s) };
      }
      this.#liveCourse(course);
      // Lectures in the trash count too, so a restored lecture never shares its number.
      const number =
        Math.max(
          0,
          ...[...this.#sections.values()]
            .filter((x) => x.course === course && x.kind === 'lecture')
            .map((x) => x.number),
        ) + 1;
      const now = this.#now();
      this.#tx(session, true, (put) => {
        put('section', id, this.#newSection(id, course, number, now));
        put('page', page, this.#newPage(page, course, id, 1, now));
      });
      return { section: { id, kind: 'lecture', number }, page, undo: undoState(s) };
    },
    'section.trash': ({ session, course, section }) => {
      const sec = this.#liveSection(course, section);
      return this.#applied(session, (put) =>
        put('section', section, { ...sec, trashed_at: this.#now() }),
      );
    },

    'page.list': ({ course, section }) => {
      const c = this.#liveCourse(course);
      const sec = this.#liveSection(course, section);
      return {
        course,
        section: sectionRef(sec),
        paper: { ...c.paper },
        pages: this.#pageSummaries(section),
      };
    },
    'page.trash': ({ session, page }) => {
      const p = this.#page(page);
      if (p.trashed_at !== null) throw fail('conflict', 'error.in_trash');
      const number = this.#livePages(p.section).findIndex((x) => x.id === page) + 1;
      return this.#applied(session, (put) =>
        put('page', page, { ...p, trashed_at: this.#now(), trashed_number: number }),
      );
    },

    'ink.page': ({ page }) => {
      this.#page(page);
      return this.#batch(page, [...(this.#ink.get(page)?.keys() ?? [])]);
    },
    'ink.strokes': ({ page, ids }) => {
      this.#page(page);
      checkIds(ids);
      return this.#batch(page, ids);
    },
    'ink.add': ({ session, page, new_page, payload }) => {
      const s = this.#session(session);
      const records = this.#records(page, payload);
      let row = this.#pages.get(page);
      if (row && new_page && row.section !== new_page.section) {
        throw fail('conflict', 'error.page_elsewhere');
      }
      if (!row && !new_page) throw fail('not_found', 'error.page_not_found');
      // The pen never loses ink: a page, section or course in the trash takes it and stays there.
      let inTrash: boolean;
      if (row) {
        inTrash = row.trashed_at !== null || !this.#reachable(row);
      } else {
        const sec = this.#sections.get(new_page?.section ?? '');
        const course = this.#courses.get(new_page?.course ?? '');
        if (!course) throw fail('not_found', 'error.course_not_found');
        if (!sec || sec.course !== course.id) throw fail('not_found', 'error.section_not_found');
        inTrash = sec.trashed_at !== null || course.trashed_at !== null;
      }
      const ink = this.#ink.get(page);
      for (const r of records) {
        const old = ink?.get(r.id);
        if (old && !sameBytes(old.stroke, r.stroke)) throw fail('conflict', 'error.stroke_exists');
      }
      return this.#applied(session, inTrash, (put) => {
        if (!row && new_page) {
          const order =
            Math.max(
              0,
              ...[...this.#pages.values()]
                .filter((p) => p.section === new_page.section)
                .map((p) => p.order),
            ) + 1;
          row = this.#newPage(page, new_page.course, new_page.section, order, this.#now());
          put('page', page, row);
        }
        for (const r of records) {
          if (ink?.has(r.id)) continue;
          put('ink', inkKey(page, r.id), inkRow(r, s.user));
        }
      });
    },
    'ink.erase': ({ session, page, remove, parents, payload }) => {
      this.#session(session);
      checkIds(remove);
      const p = this.#page(page);
      const inTrash = p.trashed_at !== null || !this.#reachable(p);
      const pieces = this.#records(page, payload);
      if (parents.length !== pieces.length) {
        throw fail('bad_request', 'error.stroke_invalid', {
          index: Math.min(parents.length, pieces.length),
          reason: 'parent',
        });
      }
      pieces.forEach((r, index) => {
        if (!remove.includes(parents[index] ?? '')) {
          throw fail('bad_request', 'error.stroke_invalid', { index, reason: 'parent' });
        }
        if (r.xf || r.style) {
          throw fail('bad_request', 'error.stroke_invalid', { index, reason: 'piece' });
        }
      });
      const ink = this.#ink.get(page);
      for (const r of pieces) {
        if (ink?.has(r.id) && !remove.includes(r.id)) throw fail('conflict', 'error.stroke_exists');
      }
      return this.#applied(session, inTrash, (put) => {
        // A piece takes author, transform and style from its parent; a parent that another
        // window erased first takes its pieces with it.
        const parentRows = new Map(remove.map((id) => [id, ink?.get(id)]));
        for (const id of remove) if (ink?.has(id)) put('ink', inkKey(page, id), undefined);
        pieces.forEach((r, i) => {
          const parent = parentRows.get(parents[i] ?? '');
          if (!parent) return;
          const row: InkRow = { stroke: r.stroke, author: parent.author };
          if (parent.xf) row.xf = parent.xf;
          if (parent.style) row.style = parent.style;
          put('ink', inkKey(page, r.id), row);
        });
      });
    },
    'ink.transform': ({ session, page, ids, matrix }) => {
      checkIds(ids);
      if (!isValidMatrix(matrix)) throw fail('bad_request', 'error.matrix_invalid');
      const ink = this.#liveInk(page);
      return this.#applied(session, (put) => {
        for (const id of ids) {
          const r = ink.get(id);
          if (r) put('ink', inkKey(page, id), { ...r, xf: matrixAfter(matrix, r.xf ?? IDENTITY) });
        }
      });
    },
    'ink.restyle': ({ session, page, ids, colour }) => {
      checkIds(ids);
      const ink = this.#liveInk(page);
      return this.#applied(session, (put) => {
        for (const id of ids) {
          const r = ink.get(id);
          if (!r) continue;
          const style: StyleOverride = { ...r.style, colour: { code: penColourCode(colour) } };
          put('ink', inkKey(page, id), { ...r, style });
        }
      });
    },
    'ink.move_to_page': ({ session, from, to, ids, matrix }) => {
      checkIds(ids);
      if (!isValidMatrix(matrix)) throw fail('bad_request', 'error.matrix_invalid');
      if (from === to) throw fail('bad_request', 'error.same_page');
      const src = this.#liveInk(from);
      const dst = this.#liveInk(to);
      if (this.#page(from).course !== this.#page(to).course) {
        throw fail('bad_request', 'error.other_course');
      }
      for (const id of ids)
        if (src.has(id) && dst.has(id)) throw fail('conflict', 'error.stroke_exists');
      return this.#applied(session, (put) => {
        for (const id of ids) {
          const r = src.get(id);
          if (!r) continue;
          put('ink', inkKey(from, id), undefined);
          put('ink', inkKey(to, id), { ...r, xf: matrixAfter(matrix, r.xf ?? IDENTITY) });
        }
      });
    },

    'edit.undo': ({ session }) => this.#undoRedo(session, 'undo'),
    'edit.redo': ({ session }) => this.#undoRedo(session, 'redo'),

    'prefs.get': () => this.#prefs,
    'prefs.set': (patch) => {
      for (const key of ['theme_light', 'theme_dark'] as const) {
        const v = patch[key];
        if (v !== undefined && v !== null && !/^[a-z0-9-]+$/.test(v)) {
          throw fail('bad_request', 'error.theme_unknown', { theme: v });
        }
      }
      const next: Prefs = { ...this.#prefs };
      for (const [k, v] of Object.entries(patch)) {
        if (v !== undefined && v !== null) (next as unknown as Record<string, unknown>)[k] = v;
      }
      const reader = JSON.stringify(this.#readerStatus());
      this.#prefs = next;
      // Nobody reads, so nobody needs the model; what is there of it stays.
      if (next.reader === 'off' && this.#download.state !== 'over') {
        this.#download = { done: this.#download.done, state: 'waits' };
      }
      this.#emit([{ type: 'prefs_changed', prefs: structuredClone(next) }]);
      // "Handschrift lesen" decides who reads: the reader's state and every block follow.
      if (JSON.stringify(this.#readerStatus()) !== reader) {
        this.#emit([{ type: 'reader_changed', status: this.#readerStatus() }]);
        this.#announceReadings();
      }
      return next;
    },

    'position.set': ({ session, course, page, y }) => {
      this.#session(session);
      const p = this.#page(page);
      if (p.course !== course) throw fail('not_found', 'error.page_not_found');
      if (!Number.isFinite(y)) {
        throw fail('bad_request', 'error.bad_arguments', { command: 'position.set', reason: 'y' });
      }
      this.#position = { course, section: p.section, page, y: Math.fround(y), at: this.#now() };
      return null;
    },
    'position.last': () => {
      const pos = this.#position;
      const p = pos ? this.#pages.get(pos.page) : undefined;
      if (!pos || !p || p.trashed_at !== null || !this.#reachable(p)) return {};
      return { position: { ...pos } };
    },

    'trash.list': () => ({ items: this.#trashItems() }),
    'trash.restore': ({ session, target }) => {
      const s = this.#session(session);
      const location = this.#restore(session, target);
      return { location, undo: undoState(s) };
    },
    'trash.purge': ({ session, targets }) => {
      this.#session(session);
      for (const t of targets) if (!this.#inTrash(t)) throw fail('conflict', 'error.not_in_trash');
      this.#purge(targets, session);
      return { items: targets.length };
    },
    'trash.empty': ({ session }) => {
      this.#session(session);
      const targets = this.#trashItems().map((i) => i.target);
      this.#purge(targets, session);
      return { items: targets.length };
    },
    // The mock has no folders to read; only the core imports 0.3 notes.
    'import.legacy': ({ session }) => {
      this.#session(session);
      throw fail('not_implemented', 'error.not_implemented');
    },

    'pdf.choose': () => {
      const choice = this.#nextChoice ?? this.#scenarioFile();
      this.#nextChoice = undefined;
      if (choice === 'cancel') return { chosen: 'cancelled' };
      const token = [...this.newId()]
        .map((c) => c.charCodeAt(0).toString(16))
        .join('')
        .slice(0, 32);
      this.#grants.set(token, choice);
      while (this.#grants.size > FILE_GRANTS_MAX) {
        const oldest = this.#grants.keys().next().value;
        if (oldest === undefined) break;
        this.#grants.delete(oldest);
      }
      return { chosen: 'file', token, name: choice.name };
    },
    'pdf.file': ({ token }) => {
      const file = this.#granted(token);
      return { name: file.name, size: file.bytes.length };
    },
    'pdf.read': ({ token, offset, len }) => {
      const bytes = this.#granted(token).bytes;
      const start = Math.min(offset, bytes.length);
      return bytes.slice(start, Math.min(bytes.length, start + Math.min(len, BLOB_READ_MAX)));
    },
    'pdf.store': ({ token }) => {
      // The copy is where a full disk shows.
      if (this.#scenario === 'pdf-savefail') throw fail('storage_full', 'error.storage_full');
      const file = this.#granted(token);
      const blob = standInHash(file.bytes);
      this.#blobs.set(blob, file.bytes);
      return { blob };
    },
    'pdf.remove': ({ session, course, section, blob, lecture }) => {
      const s = this.#session(session);
      const sec = this.#liveSection(course, section);
      const live = this.#livePages(section);
      const empty = (p: PageRow) => (this.#ink.get(p.id)?.size ?? 0) === 0;
      const showing = live.filter((p) => p.background?.blob === blob);
      if (showing.length === 0) {
        return { trashed: [], kept: [], lecture_trashed: false, undo: undoState(s) };
      }
      const now = this.#now();
      const whole =
        lecture && live.every((p) => empty(p) && (!p.background || p.background.blob === blob));
      if (whole) {
        this.#tx(session, true, (put) => put('section', section, { ...sec, trashed_at: now }));
        return { trashed: [], kept: [], lecture_trashed: true, undo: undoState(s) };
      }
      // As the core: a page the import made and nobody wrote on goes, any other only loses
      // the slide behind it.
      const trashed = showing.filter((p) => this.#slidePages.has(p.id) && empty(p));
      const kept = showing.filter((p) => !trashed.includes(p));
      const left = live.map((p) => p.id);
      this.#tx(session, true, (put) => {
        for (const p of trashed) {
          const at = left.indexOf(p.id);
          left.splice(at, 1);
          put('page', p.id, { ...p, trashed_at: now, trashed_number: at + 1 });
        }
        for (const p of kept) {
          const { background: _, ...plain } = p;
          put('page', p.id, plain);
        }
      });
      return {
        trashed: trashed.map((p) => p.id),
        kept: kept.map((p) => p.id),
        lecture_trashed: false,
        undo: undoState(s),
      };
    },
    'pdf.import': ({ session, course, section, new_lecture, token, pages: sizes }) => {
      const s = this.#session(session);
      if (this.#scenario === 'pdf-savefail') throw fail('storage_full', 'error.storage_full');
      if (sizes.length === 0) throw fail('bad_request', 'error.pdf_empty');
      if (sizes.length > PDF_PAGES_MAX) {
        throw fail('payload_too_large', 'error.pdf_pages', { max: PDF_PAGES_MAX });
      }
      const side = (v: number) => Number.isFinite(v) && v >= PDF_SIDE_MIN && v <= PDF_SIDE_MAX;
      for (const { w, h } of sizes) {
        const ratio = Math.fround(h / w);
        if (!side(w) || !side(h) || ratio < 1 / PDF_ASPECT_MAX || ratio > PDF_ASPECT_MAX) {
          throw fail('bad_request', 'error.pdf_page_size');
        }
      }
      this.#liveCourse(course);
      const newLecture = new_lecture && !this.#sections.has(section);
      if (!newLecture) this.#liveSection(course, section);
      const file = this.#granted(token);
      const pdf = { blob: standInHash(file.bytes), bytes: file.bytes };
      const backgrounds: PageBackground[] = sizes.map(({ w, h }, i) => ({
        blob: pdf.blob,
        page: i + 1,
        rect: { x: 0, y: 0, w: 1000, h: Math.fround(1000 * Math.fround(h / w)) },
      }));
      this.#grants.delete(token);
      this.#blobs.set(pdf.blob, pdf.bytes);
      const all = [...this.#pages.values()].filter((p) => p.section === section);
      const showing = all
        .filter((p) => p.background?.blob === pdf.blob)
        .sort((x, y) => (x.background?.page ?? 0) - (y.background?.page ?? 0));
      if (showing.length > 0) {
        return {
          blob: pdf.blob,
          pdf_pages: backgrounds.length,
          pages: showing.map((p) => p.id),
          created: 0,
          already: true,
          undo: undoState(s),
        };
      }
      const now = this.#now();
      const fresh = newLecture
        ? this.#newPage(firstPageId(section), course, section, 1, now)
        : undefined;
      const only = fresh ?? (all.length === 1 ? all[0] : undefined);
      const blankFirst =
        only &&
        only.trashed_at === null &&
        !only.background &&
        (this.#ink.get(only.id)?.size ?? 0) === 0
          ? only
          : undefined;
      let order = Math.max(fresh ? 1 : 0, ...all.map((p) => p.order));
      const pages: DocId[] = [];
      let created = 0;
      this.#tx(session, true, (put) => {
        if (newLecture) {
          // As `section.create`: lectures in the trash count for the number.
          const number =
            Math.max(
              0,
              ...[...this.#sections.values()]
                .filter((x) => x.course === course && x.kind === 'lecture')
                .map((x) => x.number),
            ) + 1;
          put('section', section, this.#newSection(section, course, number, now));
        }
        for (const bg of backgrounds) {
          if (bg.page === 1 && blankFirst) {
            put('page', blankFirst.id, { ...blankFirst, background: bg });
            pages.push(blankFirst.id);
            continue;
          }
          const id = this.newId();
          order += 1;
          put('page', id, { ...this.#newPage(id, course, section, order, now), background: bg });
          pages.push(id);
          this.#slidePages.add(id);
          created += 1;
        }
      });
      return {
        blob: pdf.blob,
        pdf_pages: backgrounds.length,
        pages,
        created,
        already: false,
        undo: undoState(s),
      };
    },
    'blob.read': ({ blob, offset, len }) => {
      const bytes = this.#blobs.get(blob);
      if (this.#blobsAway !== undefined) throw fail('not_found', this.#blobsAway);
      if (!bytes) throw fail('not_found', 'error.blob_not_found');
      const start = Math.min(offset, bytes.length);
      return bytes.slice(start, Math.min(bytes.length, start + Math.min(len, BLOB_READ_MAX)));
    },
    'search.find': ({ text, course, cursor }) => {
      if (course) this.#liveCourse(course);
      const typed = text.slice(0, LIMITS.queryMax);
      const longest = Math.max(0, ...typed.split(/[^\p{L}\p{N}]+/u).map((w) => [...w].length));
      const query = longest < LIMITS.queryMin ? [] : searchWords(typed);
      const listed = this.#handlers['library.list']({}).courses;
      const hits = query.length
        ? listed
            .filter((c) => !course || c.id === course)
            .map((c) => ({ c, matches: searchMatches(c.title, query) }))
            .filter((h) => h.matches !== null)
        : [];
      const from = cursor ?? 0;
      const page = hits.slice(from, from + LIMITS.searchPage);
      const seen = from + page.length;
      return {
        hits: page.map(({ c, matches }) => ({
          kind: 'course' as const,
          course: c.id,
          course_title: c.title,
          snippet: c.title,
          matches: matches ?? [],
        })),
        total: hits.length,
        ...(seen < hits.length ? { next: seen } : {}),
        pending: 0,
      };
    },
    // The mock has no PDFs: it takes the text and finds nothing in it.
    'search.set_pdf_text': ({ session }) => {
      this.#session(session);
      return null;
    },
    'search.rebuild': ({ session }) => {
      this.#session(session);
      return { documents: this.#courses.size };
    },

    'typeset.get': ({ course, section }) => {
      const c = this.#liveCourse(course);
      const sec = this.#liveSection(course, section);
      if (this.#scenario === 'typeset-fail') {
        throw new BackendError({ code: 'internal', msg_key: 'error.internal', retryable: true });
      }
      const doc: Doc = {
        course: { id: c.id, title: c.title },
        section: { id: sec.id, kind: sec.kind, number: sec.number, date: sec.created_at },
        blocks: this.#blocks(sec),
      };
      return doc;
    },
    'reading.accept': ({ session, page, anchor, text, others }) => {
      const blocks = this.#decided(page, anchor, others);
      for (const block of blocks) {
        const shown = sourceOf(block.content);
        if (shown === '') throw fail('conflict', 'error.reading_missing');
        // The person confirms what they saw, not what arrived since.
        if (shown !== text) throw fail('conflict', 'error.reading_changed');
      }
      return this.#applied(session, (put) => {
        for (const block of blocks) {
          const key = correctionKey(block);
          const before = this.#corrections.get(key);
          put('correction', key, {
            ...before,
            page: block.page,
            text,
            replaced: before?.replaced ?? text,
            region: block.region ?? '',
            at: this.#now(),
          });
        }
      });
    },
    'reading.correct': ({ session, page, anchor, text, others }) => {
      const s = this.#session(session);
      if (new TextEncoder().encode(text).length > READING_TEXT_MAX) {
        throw fail('bad_request', 'error.reading_too_long');
      }
      const block = this.#blockAt(page, anchor);
      const blocks = this.#decided(page, anchor, others);
      const formula = block.block_type === 'math';
      if (blocks.some((b) => (b.block_type === 'math') !== formula)) {
        throw fail('conflict', 'error.reading_changed');
      }
      if (isBlank(block.block_type, text)) throw fail('bad_request', 'error.reading_empty');
      const replaced = this.#replacedBy(block);
      this.#tx(session, true, (put) => {
        for (const b of blocks) {
          const key = correctionKey(b);
          put('correction', key, {
            ...this.#corrections.get(key),
            page: b.page,
            text,
            replaced: this.#replacedBy(b),
            region: b.region ?? '',
            at: this.#now(),
          });
        }
      });
      const same = replaced === text ? [] : this.#sameReadings(block, replaced);
      return { same_count: same.length, undo: undoState(s) };
    },
    'reading.correct_same': ({ session, page, anchor }) => {
      const s = this.#session(session);
      const block = this.#blockAt(page, anchor);
      const row = this.#corrections.get(correctionKey(block));
      const { text, replaced } = row ?? {};
      if (text === undefined || replaced === undefined || replaced === text) {
        return { count: 0, undo: undoState(s) };
      }
      const same = this.#sameReadings(block, replaced);
      this.#tx(session, true, (put) => {
        for (const b of same) {
          // Keeps what else the person said about the block ("Lesen als…").
          put('correction', correctionKey(b), {
            ...this.#corrections.get(correctionKey(b)),
            page: b.page,
            text,
            replaced,
            region: b.region ?? '',
            at: this.#now(),
          });
        }
      });
      return { count: same.length, undo: undoState(s) };
    },
    'reading.set_type': ({ session, page, anchor, block_type }) => {
      const block = this.#blockAt(page, anchor);
      const key = correctionKey(block);
      const before = this.#corrections.get(key);
      return this.#applied(session, (put) =>
        put('correction', key, { ...before, page, block_type, at: before?.at ?? this.#now() }),
      );
    },
    'reading.retry': ({ page, anchor }) => {
      this.#page(page);
      if (anchor !== undefined && anchor !== null) this.#blockAt(page, anchor);
      return null;
    },

    'reader.status': () => this.#readerStatus(),
    'reader.download': () => {
      if (this.#readerStatus().state !== 'no_model') return null;
      if (this.#scenario === 'no-download') {
        throw fail('not_implemented', 'error.not_implemented', {
          command: 'reader.download',
          instead: 'paigares models fetch',
        });
      }
      const total = MODEL_SIZE;
      // What was loaded before stays, and with it the one break of `model-fail`.
      const breaks = this.#scenario === 'model-fail' && this.#download.done === 0;
      const d: MockDownload = { done: this.#download.done, state: 'runs' };
      this.#download = d;
      const step = () => {
        // "Aus" ended it meanwhile, or a newer one runs.
        if (this.#download !== d) return;
        if (breaks && d.done >= total / 2) {
          this.#download = {
            done: d.done,
            state: 'waits',
            error: { code: 'unavailable', msg_key: 'error.model_network', retryable: true },
          };
          this.#emit([{ type: 'reader_changed', status: this.#readerStatus() }]);
          return;
        }
        d.done = Math.min(total, d.done + total / 4);
        if (d.done >= total) d.state = 'over';
        this.#emit([{ type: 'reader_changed', status: this.#readerStatus() }]);
        if (d.state === 'over') this.#announceReadings();
        else setTimeout(step, DOWNLOAD_STEP_MS);
      };
      this.#emit([{ type: 'reader_changed', status: this.#readerStatus() }]);
      setTimeout(step, DOWNLOAD_STEP_MS);
      return null;
    },

    'reader.retry': () => {
      if (this.#readerStatus().state !== 'failing') return null;
      this.#cured = true;
      this.#emit([{ type: 'reader_changed', status: this.#readerStatus() }]);
      this.#announceReadings();
      return null;
    },

    'export.info': ({ course, section }) => {
      const c = this.#liveCourse(course);
      const sec = this.#liveSection(course, section);
      return {
        course_title: c.title,
        section: sectionRef(sec),
        paper: { ...c.paper },
        pages: this.#pageSummaries(section),
        unchecked: this.#blocks(sec).filter(needsCheck).length,
      };
    },
    'export.choose': ({ format, pages, name }) => {
      // Characters a file system forbids become a hyphen (control characters too).
      const clean = [...name.trim()]
        .map((c) => ('\\/:*?"<>|'.includes(c) || c < ' ' ? '-' : c))
        .join('');
      if (clean === '' || [...clean].length > EXPORT_NAME_MAX) {
        throw fail('bad_request', 'error.export_name');
      }
      // A browser has no save dialog: the file stays in memory and the UI downloads it.
      const file = `${clean}.${fileExtension(format, pages)}`;
      return { choice: 'target', target: { kind: 'memory', name: file }, name: file };
    },
    'export.run': ({ course, section, pages, format, target }) => {
      this.#liveSection(course, section);
      if (pages.length === 0) throw fail('bad_request', 'error.export_no_pages');
      const live = this.#livePages(section).map((p) => p.id);
      if (new Set(pages).size !== pages.length || pages.some((p) => !live.includes(p))) {
        throw fail('not_found', 'error.page_not_found');
      }
      if (target.kind !== 'memory') throw fail('not_found', 'error.file_token');
      if (this.#export) throw fail('conflict', 'error.export_running');
      const job = this.newId();
      const total = pages.length;
      const run: MockExport = { job, format, timer: undefined };
      this.#export = run;
      const chosen = this.#livePages(section)
        .map((p, i) => ({ number: i + 1, background: p.background, id: p.id }))
        .filter((p) => pages.includes(p.id));
      const drawn = new Set<string>();
      // In its own scenario a page takes as long as an answer: long enough to look at, or to
      // start a second export meanwhile.
      const tick = this.#scenario === 'export' ? this.#exportPage : 20;
      const failed = (reason: 'write' | 'typeset'): void => {
        this.#export = undefined;
        const error: ApiError = { code: 'internal', msg_key: 'error.internal', retryable: true };
        this.#emit([{ type: 'export_failed', job, format, reason, error }]);
      };
      let done = 0;
      const step = (): void => {
        if (this.#export !== run) return;
        if (this.#scenario === 'export-typesetfail' && TYPESET_FORMATS.includes(format)) {
          return failed('typeset');
        }
        if (done === total) {
          if (this.#scenario === 'export-writefail') return failed('write');
          const bytes = new TextEncoder().encode(
            `Paigares mock export\n${format}\n${target.name}\n${total} pages\n`,
          );
          this.#export = undefined;
          this.#exported = { job, bytes };
          this.#emit([
            {
              type: 'export_done',
              job,
              format,
              name: target.name,
              pages: total,
              skipped: chosen
                .filter((p) => p.background && !drawn.has(slideKey(p.background)))
                .map((p) => p.number),
              size: bytes.length,
            },
          ]);
          return;
        }
        done += 1;
        this.#emit([{ type: 'export_progress', job, done, total }]);
        run.timer = setTimeout(step, tick);
      };
      // The slides first, as in the core: they are asked for once each, and the job goes on when
      // all are answered or none came for 120 s. Without a window that listens it does not wait.
      const wanted = slidesWanted(chosen.flatMap((p) => p.background ?? []));
      const listening = [...this.#subs].some((s) => s.topics.has('exports'));
      const begin = (): void => {
        if (wanted.length === 0 || !listening) return step();
        run.slides = {
          wanted: new Map(wanted.map((w) => [slideKey(w), w])),
          drawn,
          go: () => {
            clearTimeout(run.timer);
            delete run.slides;
            run.timer = setTimeout(step, tick);
          },
        };
        run.timer = setTimeout(run.slides.go, SLIDE_WAIT_MS);
        this.#emit([{ type: 'export_slides', job, slides: wanted }]);
      };
      run.timer = setTimeout(begin, tick);
      return { job };
    },
    'export.cancel': ({ job }) => {
      const run = this.#export;
      if (!run || run.job !== job) return null;
      clearTimeout(run.timer);
      this.#export = undefined;
      const error: ApiError = { code: 'conflict', msg_key: 'error.cancelled', retryable: false };
      this.#emit([{ type: 'export_failed', job, format: run.format, reason: 'cancelled', error }]);
      return null;
    },
    'export.read': ({ job, offset, len }) => {
      const file = this.#exported;
      if (!file || file.job !== job) throw fail('not_found', 'error.export_not_found');
      const start = Math.min(offset, file.bytes.length);
      const end = Math.min(file.bytes.length, start + Math.min(len, BLOB_READ_MAX));
      return file.bytes.slice(start, end);
    },
    'export.slide': ({ job, blob, page, payload }) => {
      const run = this.#export;
      if (!run?.slides || run.job !== job) throw fail('not_found', 'error.export_not_found');
      const { wanted, drawn, go } = run.slides;
      const key = slideKey({ blob, page });
      const want = wanted.get(key);
      if (!want) throw fail('bad_request', 'error.export_slide', { reason: 'not_wanted' });
      // Answered once, also with nothing or with a picture that does not fit.
      wanted.delete(key);
      clearTimeout(run.timer);
      if (wanted.size === 0) go();
      else run.timer = setTimeout(go, SLIDE_WAIT_MS);
      if (payload.length === 0) return null;
      const reason = pictureFault(payload, want);
      if (reason) throw fail('bad_request', 'error.export_slide', { reason });
      drawn.add(key);
      return null;
    },
    'server.status': () => this.#server.status(),
    'server.check': ({ address }) => this.#server.check(address),
    'server.connect': ({ address, code }) => this.#server.connect(address, code),
    'server.retry': () => this.#server.status(),
    'server.pair_code': () => this.#server.pairCode(),
    'server.devices': () => this.#server.devices(),
    'server.revoke_device': ({ device }) => this.#server.revoke(device),
  };

  // -------------------------------------------------------------------------------------------
  // Test 3: blocks, readings, the reader
  // -------------------------------------------------------------------------------------------

  #pageSummaries(section: SectionId): PageSummary[] {
    return this.#livePages(section).map((p, i) => {
      const ink = this.#ink.get(p.id);
      const bottom = Math.max(
        0,
        ...[...(ink?.values() ?? [])].map((r) => {
          const b = strokeBounds(r.stroke, r.xf);
          return b ? b.y + b.h : 0;
        }),
      );
      return {
        id: p.id,
        number: i + 1,
        rev: this.#revs.get(p.id) ?? 0,
        strokes: ink?.size ?? 0,
        ink_bottom: bottom,
        ...(p.background
          ? { background: { ...p.background, rect: { ...p.background.rect } } }
          : {}),
      };
    });
  }

  /** Who reads, by scenario, the setting "Handschrift lesen" and the pretended download. */
  #readerStatus(): ReaderStatus {
    if (this.#prefs.reader === 'off' || this.#scenario === 'no-reader') return { state: 'off' };
    if (this.#scenario === 'reader-offline') return { state: 'offline' };
    if (this.#scenario === 'no-runtime') return { state: 'no_runtime' };
    if (this.#scenario === 'reader-failing' && !this.#cured) {
      return { state: 'failing', reason: { kind: 'exit', code: 127 } };
    }
    const { done, state, error } = this.#download;
    const missing =
      this.#scenario === 'no-model' ||
      this.#scenario === 'model-fail' ||
      this.#scenario === 'no-download';
    if (missing && state !== 'over') {
      return state === 'runs'
        ? { state: 'downloading', model: MODEL, done, size: MODEL_SIZE }
        : { state: 'no_model', model: MODEL, size: MODEL_SIZE, ...(error ? { error } : {}) };
    }
    return { state: 'ready', model: MODEL, server: false };
  }

  /** Tells every open lecture that its readings changed (the reader came or went). */
  #announceReadings(): void {
    const events: ApiEvent[] = [];
    for (const p of this.#pages.values()) {
      if (p.trashed_at === null && (this.#ink.get(p.id)?.size ?? 0) > 0) {
        events.push({ type: 'readings_changed', course: p.course, section: p.section, page: p.id });
      }
    }
    this.#emit(events);
  }

  /** The stand-in segmentation of a page's ink. */
  #segmentsOf(page: DocId): Segment[] {
    const rev = this.#revs.get(page) ?? 0;
    const cached = this.#segments.get(page);
    if (cached?.rev === rev) return cached.segments;
    const strokes = [...(this.#ink.get(page)?.entries() ?? [])].flatMap(([id, r]) => {
      const box = strokeBounds(r.stroke, r.xf);
      // Byte 2 of a stroke is its tool; 3 is the highlighter.
      return box ? [{ id, box, highlighter: r.stroke[2] === 3 }] : [];
    });
    const segments = segment(strokes);
    this.#segments.set(page, { rev, segments });
    return segments;
  }

  /** The blocks of a lecture: per page its slide, then its ink from top to bottom. */
  #blocks(sec: SectionRow): Block[] {
    const reads = this.#readerStatus().state === 'ready';
    const toCheck = this.#toCheck.has(sec.id);
    const out: Block[] = [];
    let index = 0;
    let drawing = toCheck ? DRAWING_AT : -1;
    this.#livePages(sec.id).forEach((p, i) => {
      if (p.background) {
        const background = { ...p.background, rect: { ...p.background.rect } };
        out.push({
          key: `slide:${p.id}`,
          page: p.id,
          page_number: i + 1,
          block_type: 'figure',
          bbox: { ...background.rect },
          strokes: [],
          status: 'confirmed',
          content: { kind: 'slide', background },
          tok_conf: [],
          uncertain: [],
          alts: [],
        });
      }
      const fresh = this.#fresh.get(p.id);
      const beingRead = fresh !== undefined && this.#now() - fresh.at < READ_MS;
      for (const seg of this.#segmentsOf(p.id)) {
        if (index === drawing) {
          drawing = -1;
          out.push(this.#block(p, i + 1, seg, structuredClone(DRAWING), reads ? 'read' : 'unread'));
          continue;
        }
        const at = index++;
        let reading = cannedReading(this.#language, at);
        let status: Block['status'] = 'read';
        if (toCheck && UNCERTAIN_AT.includes(at)) {
          status = 'uncertain';
          reading = SAME_AT.includes(at) ? structuredClone(SAME_MISREADING) : uncertain(reading);
          if (this.#scenario === 'latex-invalid' && at === UNCERTAIN_AT[0]) {
            status = 'parse_error';
            reading = structuredClone(BROKEN_READING);
          }
        }
        const read = reads && !(beingRead && seg.strokes.some((id) => fresh.strokes.has(id)));
        if (!read) status = reads ? 'reading' : 'unread';
        out.push(this.#block(p, i + 1, seg, reading, status));
      }
    });
    return out;
  }

  /** One block: its stand-in reading, unless the person corrected it. */
  #block(
    p: PageRow,
    pageNumber: number,
    seg: Segment,
    reading: CannedReading,
    status: Block['status'],
  ): Block {
    const first = seg.strokes[0] ?? '';
    const row = this.#corrections.get(`${p.id}/${first}`);
    const blockType = row?.block_type ?? reading.block_type;
    const block: Block = {
      key: `${first}:${blockType}`,
      page: p.id,
      page_number: pageNumber,
      block_type: blockType,
      bbox: { ...seg.bbox },
      strokes: [...seg.strokes],
      region: standInHash(new TextEncoder().encode(seg.strokes.join())).slice(0, 32),
      status,
      content: { kind: 'ink' },
      tok_conf: [],
      uncertain: [],
      alts: [],
    };
    // A drawing or a rule is not read: it stays its ink.
    if (!isRead(blockType)) return { ...block, status: 'confirmed' };
    // Which paragraph a line belongs to is in the handwriting, so a correction keeps it.
    if (reading.continues && blockType === reading.block_type) block.continues = true;
    if (row?.text !== undefined) {
      // A correction shows whoever reads or not: it is the person's own text. When the ink of
      // the block changed since, it stays and is to check again.
      block.status =
        row.region === undefined || row.region === block.region ? 'confirmed' : 'stale';
      block.content = contentOf(blockType, row.text);
      block.origin = { model: MODEL, at: row.at, corrected: true };
      // What the machine read and its alternatives stay to choose from, without the text that is
      // shown now (`alternatives` in crates/export).
      if (status !== 'unread' && status !== 'reading') {
        block.alts = [{ text: sourceOf(reading.content), conf: 0 }, ...reading.alts]
          .filter((a, i, all) => all.findIndex((x) => x.text === a.text) === i)
          .filter((a) => a.text !== '' && a.text !== row.text)
          .slice(0, 3);
      }
      return block;
    }
    if (status === 'unread' || status === 'reading') return block;
    const drawn = reading.content.kind === 'ink';
    const source = drawn ? (reading.alts[0]?.text ?? '') : sourceOf(reading.content);
    block.content = row?.block_type === undefined ? reading.content : contentOf(blockType, source);
    block.tok_conf = reading.tok_conf;
    block.alts = drawn ? [] : reading.alts;
    block.origin = { model: MODEL, at: p.created_at, corrected: false };
    if (status === 'uncertain') {
      const span = differingSpan(source, reading.alts[0]?.text ?? source);
      if (span) block.uncertain = [span];
    }
    return block;
  }

  /** The block of `page` that holds the stroke `anchor`. */
  #blockAt(page: DocId, anchor: StrokeId): Block {
    const p = this.#page(page);
    const sec = this.#sections.get(p.section);
    const block = sec
      ? this.#blocks(sec).find((b) => b.page === page && b.strokes.includes(anchor))
      : undefined;
    if (!block) throw fail('not_found', 'error.block_not_found');
    return block;
  }

  /** The blocks a decision is for, each of them once. */
  #decided(page: DocId, anchor: StrokeId, others: readonly BlockAt[] = []): Block[] {
    const blocks = new Map<string, Block>();
    for (const at of [{ page, anchor }, ...others]) {
      const block = this.#blockAt(at.page, at.anchor);
      if (!isRead(block.block_type)) throw fail('conflict', 'error.reading_no_text');
      blocks.set(correctionKey(block), block);
    }
    return [...blocks.values()];
  }

  /** The source a correction of `block` replaces: what the model read there. */
  #replacedBy(block: Block): string {
    const row = this.#corrections.get(correctionKey(block));
    return row?.replaced ?? sourceOf(block.content);
  }

  /**
   * Other blocks of the course that still show the machine reading `source`. The stand-in
   * readings repeat after a while, so the mock counts only uncertain ones; the core counts
   * every block that shows the replaced reading.
   */
  #sameReadings(block: Block, source: string): Block[] {
    if (source === '') return [];
    const course = this.#page(block.page).course;
    return [...this.#sections.values()]
      .filter((s) => s.course === course && s.trashed_at === null)
      .flatMap((s) => this.#blocks(s))
      .filter(
        (b) =>
          !(b.page === block.page && b.key === block.key) &&
          b.status === 'uncertain' &&
          sourceOf(b.content) === source,
      );
  }

  /**
   * Marks a lecture as the one with readings to check (demo data): seven of its blocks carry
   * an uncertain reading, three of them the same wrong one.
   */
  seedToCheck(section: SectionId): void {
    this.#toCheck.add(section);
  }

  // -------------------------------------------------------------------------------------------
  // Rows and lookups
  // -------------------------------------------------------------------------------------------

  #session(id: SessionId): Session {
    const s = this.#sessions.get(id);
    if (!s) throw fail('not_found', 'error.session_unknown');
    return s;
  }

  #liveCourse(id: DocId): CourseRow {
    const c = this.#courses.get(id);
    if (!c) throw fail('not_found', 'error.course_not_found');
    if (c.trashed_at !== null) throw fail('conflict', 'error.in_trash');
    return c;
  }

  #liveSection(course: DocId, id: SectionId): SectionRow {
    this.#liveCourse(course);
    const s = this.#sections.get(id);
    if (!s || s.course !== course) throw fail('not_found', 'error.section_not_found');
    if (s.trashed_at !== null) throw fail('conflict', 'error.in_trash');
    return s;
  }

  #page(id: DocId): PageRow {
    const p = this.#pages.get(id);
    if (!p) throw fail('not_found', 'error.page_not_found');
    return p;
  }

  #liveInk(page: DocId): Map<StrokeId, InkRow> {
    const p = this.#page(page);
    if (p.trashed_at !== null || this.#reachable(p) !== true) {
      throw fail('conflict', 'error.in_trash');
    }
    return this.#ink.get(page) ?? new Map();
  }

  #reachable(p: PageRow): boolean {
    return (
      this.#sections.get(p.section)?.trashed_at === null &&
      this.#courses.get(p.course)?.trashed_at === null
    );
  }

  #livePages(section: SectionId): PageRow[] {
    return [...this.#pages.values()]
      .filter((p) => p.section === section && p.trashed_at === null)
      .sort((a, b) => a.order - b.order);
  }

  #newSection(id: SectionId, course: DocId, number: number, now: number): SectionRow {
    return { id, course, kind: 'lecture', number, created_at: now, trashed_at: null };
  }

  #newPage(id: DocId, course: DocId, section: SectionId, order: number, now: number): PageRow {
    return { id, course, section, order, created_at: now, trashed_at: null, trashed_number: null };
  }

  #updatedAt(key: string, fallback: number): number {
    return this.#updated.get(key) ?? fallback;
  }

  #courseSummary(c: CourseRow): CourseSummary {
    const lectures = [...this.#sections.values()].filter(
      (s) => s.course === c.id && s.kind === 'lecture' && s.trashed_at === null,
    );
    const last = lectures.reduce<SectionRow | undefined>(
      (m, s) => (!m || s.number > m.number ? s : m),
      undefined,
    );
    const summary: CourseSummary = {
      id: c.id,
      title: c.title,
      paper: { ...c.paper },
      lectures: lectures.length,
      created_at: c.created_at,
      updated_at: this.#updatedAt(c.id, c.created_at),
    };
    if (last) summary.last_lecture = sectionRef(last);
    return summary;
  }

  #sectionSummary(s: SectionRow): SectionSummary {
    const pages = this.#livePages(s.id);
    const out: SectionSummary = {
      id: s.id,
      kind: s.kind,
      number: s.number,
      created_at: s.created_at,
      updated_at: this.#updatedAt(s.id, s.created_at),
      pages: pages.length,
    };
    if (pages[0]) out.first_page = pages[0].id;
    return out;
  }

  /**
   * Whether a create call repeats an earlier one with the same id (idempotency key): true with
   * the same arguments, `conflict`/`error.id_exists` with others. Remembers new calls.
   */
  #retry(id: string, args: string, ...others: string[]): boolean {
    const seen = this.#created.get(id);
    if (seen === args) return true;
    if (seen !== undefined) throw fail('conflict', 'error.id_exists');
    for (const other of [id, ...others]) {
      if (this.#created.has(other) || this.#courses.has(other) || this.#sections.has(other)) {
        throw fail('conflict', 'error.id_exists');
      }
    }
    this.#created.set(id, args);
    return false;
  }

  #records(page: DocId, payload: Uint8Array): InkRecord[] {
    let batch;
    try {
      batch = decodeInkRequest(payload);
    } catch (e) {
      if (e instanceof WireError) {
        throw fail(
          e.kind === 'too_many' ? 'payload_too_large' : 'bad_request',
          'error.batch_invalid',
          {
            reason: e.kind,
            offset: e.offset,
          },
        );
      }
      throw e;
    }
    if (batch.page !== page) {
      throw fail('bad_request', 'error.batch_invalid', { reason: 'page', offset: 8 });
    }
    batch.records.forEach((r, index) => {
      if (r.author !== undefined) {
        throw fail('bad_request', 'error.batch_invalid', { reason: 'author', index });
      }
      if (((idToBigInt(r.id) >> 76n) & 0xfn) !== 7n) {
        throw fail('bad_request', 'error.stroke_invalid', { index, reason: 'id' });
      }
      if (r.stroke[0] !== 1 || !strokeBounds(r.stroke)) {
        throw fail('bad_request', 'error.stroke_invalid', { index, reason: 'stroke' });
      }
    });
    return batch.records;
  }

  #batch(page: DocId, ids: readonly StrokeId[]): Uint8Array {
    const ink = this.#ink.get(page);
    const records: InkRecord[] = [];
    for (const id of new Set(ids)) {
      const r = ink?.get(id);
      if (!r) continue;
      const rec: InkRecord = { id, stroke: r.stroke, author: r.author };
      if (r.xf) rec.xf = r.xf;
      if (r.style) rec.style = r.style;
      records.push(rec);
    }
    return encodeInkBatch({ page, rev: this.#revs.get(page) ?? 0, records });
  }

  // -------------------------------------------------------------------------------------------
  // Transactions, journal, events
  // -------------------------------------------------------------------------------------------

  /** Runs `fn` as one step of `session`; `journal` puts the step into its undo journal. */
  #tx(
    session: SessionId,
    journal: boolean,
    fn: (put: <T extends Table>(table: T, key: string, row: Rows[T] | undefined) => void) => void,
  ): Step {
    const s = this.#session(session);
    const step: Step = new Map();
    fn((table, key, row) => {
      this.#wrote(session, table, key, this.#get(table, key), row);
      this.#put(step, table, key, row);
    });
    if (step.size === 0) return step;
    if (journal) {
      s.undo.push(step);
      if (s.undo.length > LIMITS.undoLimit) s.undo.shift();
      s.redo = [];
    }
    this.#afterStep(step, session, journal);
    return step;
  }

  #applied(
    session: SessionId,
    inTrash: boolean | ((put: Put) => void),
    body?: (put: Put) => void,
  ): Applied {
    const fn = typeof inTrash === 'function' ? inTrash : body;
    const step = this.#tx(session, true, fn ?? (() => undefined));
    return {
      undo: undoState(this.#session(session)),
      pages: this.#pageRevs(step),
      in_trash: inTrash === true,
    };
  }

  #pageRevs(step: Step): { page: DocId; rev: number }[] {
    const pages = new Set<DocId>();
    for (const c of step.values()) if (c.table === 'ink') pages.add(c.key.split('/')[0] ?? '');
    return [...pages].map((page) => ({ page, rev: this.#revs.get(page) ?? 0 }));
  }

  #put<T extends Table>(step: Step, table: T, key: string, row: Rows[T] | undefined): void {
    const id = `${table}:${key}`;
    const before = step.has(id) ? step.get(id)?.before : this.#get(table, key);
    step.set(id, { table, key, before, after: row } as Change);
    this.#set(table, key, row);
  }

  /** Notes `session` as the last writer of everything that differs between two states of a row. */
  #wrote(
    session: SessionId,
    table: Table,
    key: string,
    before: Rows[Table] | undefined,
    after: Rows[Table] | undefined,
  ): void {
    const id = `${table}:${key}`;
    if (!before !== !after) this.#editors.set(id, session);
    const b = (before ?? {}) as unknown as Record<string, unknown>;
    const a = (after ?? {}) as unknown as Record<string, unknown>;
    for (const field of new Set([...Object.keys(b), ...Object.keys(a)])) {
      if (!sameValue(b[field], a[field])) this.#editors.set(`${id}#${field}`, session);
    }
  }

  /** Whether `session` wrote a row's presence, or one of its fields, last (or nobody did). */
  #wroteLast(session: SessionId, c: Change, field?: string): boolean {
    const id = `${c.table}:${c.key}`;
    const editor = this.#editors.get(field === undefined ? id : `${id}#${field}`);
    return editor === undefined || editor === session;
  }

  #get(table: Table, key: string): Rows[Table] | undefined {
    switch (table) {
      case 'course':
        return this.#courses.get(key);
      case 'section':
        return this.#sections.get(key);
      case 'page':
        return this.#pages.get(key);
      case 'ink': {
        const [page = '', stroke = ''] = key.split('/');
        return this.#ink.get(page)?.get(stroke);
      }
      case 'correction':
        return this.#corrections.get(key);
    }
  }

  #set(table: Table, key: string, row: Rows[Table] | undefined): void {
    const maps = {
      course: this.#courses,
      section: this.#sections,
      page: this.#pages,
    } as const;
    if (table === 'correction') {
      if (row) this.#corrections.set(key, row as CorrectionRow);
      else this.#corrections.delete(key);
      return;
    }
    if (table !== 'ink') {
      const map = maps[table] as Map<string, Rows[Table]>;
      if (row) map.set(key, row);
      else map.delete(key);
      return;
    }
    const [page = '', stroke = ''] = key.split('/');
    let ink = this.#ink.get(page);
    if (!ink) this.#ink.set(page, (ink = new Map()));
    if (row) ink.set(stroke, row as InkRow);
    else ink.delete(stroke);
  }

  /** Raises revs and update times, and sends the events of a step. */
  #afterStep(step: Step, session: SessionId | null, journal: boolean): void {
    const now = this.#now();
    const events = new Map<string, ApiEvent>();
    const deltas = new Map<DocId, InkDelta>();
    const touch = (course: DocId, section?: SectionId) => {
      this.#updated.set(course, now);
      if (section) this.#updated.set(section, now);
      events.set('library', { type: 'library_changed' });
      // The event names the session that caused it; its editor skips the reload.
      events.set(`course/${course}`, {
        type: 'course_changed',
        course,
        ...(session ? { session } : {}),
      });
    };
    for (const c of step.values()) {
      const row = (c.after ?? c.before) as Rows[Table];
      if (c.table === 'correction') {
        const p = this.#pages.get((row as CorrectionRow).page);
        if (p) {
          // A correction is written into the page's document, so the course changed too, as with
          // every other write (`engine/mod.rs` in crates/core).
          events.set('library', { type: 'library_changed' });
          events.set(`course/${p.course}`, {
            type: 'course_changed',
            course: p.course,
            ...(session ? { session } : {}),
          });
          events.set(`readings/${p.id}`, {
            type: 'readings_changed',
            course: p.course,
            section: p.section,
            page: p.id,
            ...(session ? { session } : {}),
          });
        }
        continue;
      }
      const trashMoved =
        c.table !== 'ink' &&
        ((c.before as { trashed_at?: number | null } | undefined)?.trashed_at ?? null) !==
          ((c.after as { trashed_at?: number | null } | undefined)?.trashed_at ?? null);
      if (trashMoved || !c.before !== !c.after) events.set('trash', { type: 'trash_changed' });
      if (c.table === 'course') touch((row as CourseRow).id);
      if (c.table === 'section') touch((row as SectionRow).course, (row as SectionRow).id);
      if (c.table === 'page') touch((row as PageRow).course, (row as PageRow).section);
      if (c.table === 'ink') {
        const [page = '', stroke = ''] = c.key.split('/');
        let d = deltas.get(page);
        if (!d) deltas.set(page, (d = { page, rev: 0, upserted: [], removed: [] }));
        (c.after ? d.upserted : d.removed).push(stroke);
        const p = this.#pages.get(page);
        if (p) touch(p.course, p.section);
      }
    }
    for (const d of deltas.values()) {
      d.rev = (this.#revs.get(d.page) ?? 0) + 1;
      this.#revs.set(d.page, d.rev);
      const ev: ApiEvent = { type: 'ink_changed', delta: d };
      if (session) ev.session = session;
      events.set(`page/${d.page}`, ev);
      this.#reads(d.page, d.upserted, now);
    }
    if (journal && session) {
      const s = this.#sessions.get(session);
      if (s)
        events.set(`session/${session}`, { type: 'undo_changed', session, undo: undoState(s) });
    }
    this.#emit([...events.values()]);
  }

  /**
   * The pretended reader: new strokes are "being read" for {@link READ_MS}, then their
   * readings are there and the lecture hears of it. Only while somebody listens to the course
   * and a reader is ready, so seeding and tests without subscribers start no timer.
   */
  #reads(page: DocId, strokes: readonly StrokeId[], now: number): void {
    const p = this.#pages.get(page);
    if (!p || strokes.length === 0) return;
    const listening = [...this.#subs].some((sub) => sub.topics.has(`course/${p.course}`));
    if (!listening || this.#readerStatus().state !== 'ready') return;
    this.#fresh.set(page, { at: now, strokes: new Set(strokes) });
    setTimeout(() => {
      if (this.#fresh.get(page)?.at !== now) return;
      this.#fresh.delete(page);
      this.#emit([{ type: 'readings_changed', course: p.course, section: p.section, page }]);
    }, READ_MS);
  }

  #emit(events: ApiEvent[]): void {
    for (const event of events) {
      const key = eventTopic(event);
      for (const sub of this.#subs) {
        if (!sub.topics.has(key)) continue;
        const copy = structuredClone(event);
        queueMicrotask(() => {
          if (this.#subs.has(sub)) sub.onEvent(copy);
        });
      }
    }
  }

  /**
   * Undoes or redoes the session's last step. Each change is reverted only while its key still
   * holds what the step wrote and the session itself wrote it last (I10: undo never takes back
   * another window's change), and only where its page or course is still there; a step that
   * changes nothing is dropped and the next one is tried.
   */
  #undoRedo(session: SessionId, which: 'undo' | 'redo'): UndoResult {
    const s = this.#session(session);
    const from = which === 'undo' ? s.undo : s.redo;
    const to = which === 'undo' ? s.redo : s.undo;
    let inverse: Step = new Map();
    let dropped = false;
    while (inverse.size === 0) {
      const step = from.pop();
      if (!step) {
        if (dropped) this.#emit([{ type: 'undo_changed', session, undo: undoState(s) }]);
        return { applied: false, ink: [], undo: undoState(s) };
      }
      dropped = true;
      inverse = new Map();
      // What comes back, comes back from the outside in (course, section, page, then ink), so
      // ink never lands on a page that is not there yet. What goes, goes from the inside out,
      // so a created page is checked after its own ink is gone.
      const depth = { course: 0, section: 1, page: 2, ink: 4, correction: 4 } as const;
      const rank = (c: Change) =>
        c.before && c.after ? 3 : c.before ? depth[c.table] : 9 - depth[c.table];
      const order = [...step.entries()].sort(([, x], [, y]) => rank(x) - rank(y));
      for (const [id, c] of order) {
        const current = this.#get(c.table, c.key);
        const next = this.#revert(session, c, current);
        if (next === SKIP) continue;
        inverse.set(id, { table: c.table, key: c.key, before: current, after: next } as Change);
        this.#wrote(session, c.table, c.key, current, next);
        this.#set(c.table, c.key, next);
      }
    }
    to.push(inverse);
    this.#afterStep(inverse, session, true);
    const ink: InkDelta[] = [];
    const byPage = new Map<DocId, InkDelta>();
    for (const c of inverse.values()) {
      if (c.table !== 'ink') continue;
      const [page = '', stroke = ''] = c.key.split('/');
      let d = byPage.get(page);
      if (!d) {
        d = { page, rev: this.#revs.get(page) ?? 0, upserted: [], removed: [] };
        byPage.set(page, d);
        ink.push(d);
      }
      (c.after ? d.upserted : d.removed).push(stroke);
    }
    const result: UndoResult = { applied: true, ink, undo: undoState(s) };
    const location = this.#location(inverse);
    if (location) result.location = location;
    return result;
  }

  /**
   * Whether the place of a change is still part of the library: ink needs its page, a page its
   * course (and, to come back, its section), a section its course. They are gone after a purge
   * or when the window that made them undid that; ink is never put where nobody can reach it.
   */
  #placeExists(c: Change): boolean {
    if (c.table === 'ink' || c.table === 'correction') {
      const page = this.#pages.get(c.key.split('/')[0] ?? '');
      return page !== undefined && this.#courses.has(page.course);
    }
    if (c.table === 'page') {
      const row = (c.before ?? c.after) as PageRow;
      return (
        this.#courses.has(row.course) && (c.after !== undefined || this.#sections.has(row.section))
      );
    }
    if (c.table === 'section') {
      return this.#courses.has(((c.before ?? c.after) as SectionRow).course);
    }
    return true;
  }

  /**
   * What reverting `c` writes, given the key's `current` row, or {@link SKIP}. Nothing is
   * written where the place is gone ({@link #placeExists}) or where another session wrote last:
   * - a removed row comes back only while the key is still empty;
   * - a created stroke goes; a created page, section or course goes only while it holds
   *   nothing (no ink, pages or sections that another session added), else it stays live;
   * - a changed row gets back each field that still holds the value the step wrote.
   */
  #revert(
    session: SessionId,
    c: Change,
    current: Rows[Table] | undefined,
  ): Rows[Table] | undefined | typeof SKIP {
    if (!this.#placeExists(c)) return SKIP;
    if (!c.after) return current || !this.#wroteLast(session, c) ? SKIP : c.before;
    if (!current) return SKIP;
    if (!c.before) {
      if (!this.#wroteLast(session, c)) return SKIP;
      if (c.table === 'page' && (this.#ink.get(c.key)?.size ?? 0) > 0) return SKIP;
      if (c.table === 'section' && [...this.#pages.values()].some((p) => p.section === c.key)) {
        return SKIP;
      }
      if (c.table === 'course' && [...this.#sections.values()].some((x) => x.course === c.key)) {
        return SKIP;
      }
      return undefined;
    }
    const before = c.before as unknown as Record<string, unknown>;
    const after = c.after as unknown as Record<string, unknown>;
    const next = new Map(Object.entries(current as unknown as Record<string, unknown>));
    let changed = false;
    for (const field of new Set([...Object.keys(before), ...Object.keys(after)])) {
      if (sameValue(before[field], after[field])) continue;
      if (!sameValue(next.get(field), after[field])) continue;
      if (!this.#wroteLast(session, c, field)) continue;
      if (before[field] === undefined) next.delete(field);
      else next.set(field, before[field]);
      changed = true;
    }
    return changed ? (Object.fromEntries(next) as unknown as Rows[Table]) : SKIP;
  }

  /**
   * Where a step happened: a course that appeared or went to the trash is in the library, a
   * section that did is in its course; otherwise the changed ink, then the changed page, then a
   * renamed course (library) or its paper (course). A page that is gone (its creation was
   * undone) answers the last page of its section, where the UI shows the empty page that
   * stands for it, or the course when the section has no page left.
   */
  #location(step: Step): Location | undefined {
    const changes = [...step.values()];
    const moved = (c: Change) => {
      const b = c.before as { trashed_at: number | null } | undefined;
      const a = c.after as { trashed_at: number | null } | undefined;
      return !b !== !a || (b?.trashed_at ?? null) !== (a?.trashed_at ?? null);
    };
    if (changes.some((c) => c.table === 'course' && moved(c))) return { at: 'library' };
    const section = changes.find((c) => c.table === 'section' && moved(c));
    if (section) {
      return { at: 'course', course: ((section.after ?? section.before) as SectionRow).course };
    }
    const ink = changes.filter((c) => c.table === 'ink');
    if (ink.length > 0) {
      // The page where strokes appeared: undo of a move goes to the source page, redo to the
      // target page.
      const first = ink.find((c) => c.after) ?? ink[0];
      const page = first?.key.split('/')[0] ?? '';
      const p = this.#pages.get(page);
      if (!p) return this.#goneLocation(changes, page);
      const rect = unionRect(
        ink
          .filter((c) => c.key.startsWith(`${page}/`))
          .map((c) => {
            const r = (c.after ?? c.before) as InkRow;
            return strokeBounds(r.stroke, r.xf);
          }),
      );
      const loc: Location = { at: 'page', course: p.course, section: p.section, page };
      if (rect) (loc as { rect?: PageRect }).rect = rect;
      return loc;
    }
    const correction = changes.find((c) => c.table === 'correction');
    if (correction) {
      const p = this.#pages.get(((correction.after ?? correction.before) as CorrectionRow).page);
      if (p) return { at: 'page', course: p.course, section: p.section, page: p.id };
    }
    const page = changes.find((c) => c.table === 'page');
    if (page) {
      if (!page.after) return this.#goneLocation(changes, page.key);
      const p = page.after as PageRow;
      return { at: 'page', course: p.course, section: p.section, page: p.id };
    }
    const course = changes.find((c) => c.table === 'course');
    if (course) {
      const before = course.before as CourseRow | undefined;
      const after = course.after as CourseRow | undefined;
      return before && after && before.title === after.title
        ? { at: 'course', course: after.id }
        : { at: 'library' };
    }
    return undefined;
  }

  /** The location that stands for a page the step removed: the last page of its section. */
  #goneLocation(changes: Change[], page: DocId): Location {
    const was = changes.find((c) => c.table === 'page' && c.key === page)?.before as
      PageRow | undefined;
    if (!was) return { at: 'library' };
    const last = this.#livePages(was.section).at(-1);
    return last
      ? { at: 'page', course: was.course, section: was.section, page: last.id }
      : { at: 'course', course: was.course };
  }

  // -------------------------------------------------------------------------------------------
  // Trash
  // -------------------------------------------------------------------------------------------

  #trashItems(): TrashItem[] {
    const items: TrashItem[] = [];
    const add = (target: TrashRef, course: CourseRow, at: number, extra: Partial<TrashItem>) =>
      items.push({
        target,
        course: course.id,
        course_title: course.title,
        trashed_at: at,
        purge_at: at + LIMITS.trashDays * DAY_MS,
        ...extra,
      });
    for (const c of this.#courses.values()) {
      if (c.trashed_at !== null) add({ kind: 'course', course: c.id }, c, c.trashed_at, {});
    }
    for (const s of this.#sections.values()) {
      const c = this.#courses.get(s.course);
      if (c && s.trashed_at !== null) {
        add({ kind: 'section', course: c.id, section: s.id }, c, s.trashed_at, {
          section: sectionRef(s),
        });
      }
    }
    for (const p of this.#pages.values()) {
      const c = this.#courses.get(p.course);
      const s = this.#sections.get(p.section);
      if (c && s && p.trashed_at !== null) {
        add({ kind: 'page', page: p.id }, c, p.trashed_at, {
          section: sectionRef(s),
          page_number: p.trashed_number ?? 1,
        });
      }
    }
    return items.sort((a, b) => b.trashed_at - a.trashed_at);
  }

  #inTrash(t: TrashRef): boolean {
    switch (t.kind) {
      case 'course':
        return this.#courses.get(t.course)?.trashed_at != null;
      case 'section': {
        const s = this.#sections.get(t.section);
        return s?.course === t.course && s.trashed_at !== null;
      }
      case 'page':
        return this.#pages.get(t.page)?.trashed_at != null;
    }
  }

  #restore(session: SessionId, t: TrashRef): Location {
    if (!this.#inTrash(t)) throw fail('conflict', 'error.not_in_trash');
    let location: Location = { at: 'library' };
    this.#tx(session, true, (put) => {
      const course = (id: DocId) => {
        const c = this.#courses.get(id);
        if (c && c.trashed_at !== null) put('course', id, { ...c, trashed_at: null });
      };
      const section = (id: SectionId) => {
        const s = this.#sections.get(id);
        if (!s) return;
        course(s.course);
        if (s.trashed_at !== null) put('section', id, { ...s, trashed_at: null });
      };
      switch (t.kind) {
        case 'course':
          course(t.course);
          location = { at: 'course', course: t.course };
          break;
        case 'section':
          section(t.section);
          location = { at: 'course', course: t.course };
          break;
        case 'page': {
          const p = this.#pages.get(t.page);
          if (!p) return;
          section(p.section);
          put('page', p.id, { ...p, trashed_at: null, trashed_number: null });
          location = { at: 'page', course: p.course, section: p.section, page: p.id };
          break;
        }
      }
    });
    return location;
  }

  #purge(targets: readonly TrashRef[], session: SessionId): void {
    const pages = new Set<DocId>();
    const sections = new Set<SectionId>();
    const courses = new Set<DocId>();
    /** The courses whose lists change, as the core announces them. */
    const changed = new Set<DocId>();
    for (const t of targets) {
      if (t.kind === 'course') {
        courses.add(t.course);
        changed.add(t.course);
      }
      if (t.kind === 'section') {
        sections.add(t.section);
        changed.add(t.course);
      }
      if (t.kind === 'page') {
        pages.add(t.page);
        const course = this.#pages.get(t.page)?.course;
        if (course) changed.add(course);
      }
    }
    for (const s of this.#sections.values()) if (courses.has(s.course)) sections.add(s.id);
    for (const p of this.#pages.values()) if (sections.has(p.section)) pages.add(p.id);
    const dead = (c: Change): boolean => {
      if (c.table === 'course') return courses.has(c.key);
      if (c.table === 'section') return sections.has(c.key);
      if (c.table === 'page') return pages.has(c.key);
      return pages.has(c.key.split('/')[0] ?? '');
    };
    for (const id of pages) {
      this.#pages.delete(id);
      this.#ink.delete(id);
      this.#revs.delete(id);
      this.#segments.delete(id);
      this.#fresh.delete(id);
    }
    for (const [key, row] of this.#corrections)
      if (pages.has(row.page)) this.#corrections.delete(key);
    for (const id of sections) this.#sections.delete(id);
    for (const id of courses) this.#courses.delete(id);
    // Journal steps never bring back what was deleted for good.
    for (const [id, s] of this.#sessions) {
      const clean = (steps: Step[]) =>
        steps
          .map((step) => new Map([...step].filter(([, c]) => !dead(c))))
          .filter((step) => step.size > 0);
      s.undo = clean(s.undo);
      s.redo = clean(s.redo);
      this.#emit([{ type: 'undo_changed', session: id, undo: undoState(s) }]);
    }
    this.#emit([
      { type: 'trash_changed' },
      { type: 'library_changed' },
      ...[...changed].map((course): ApiEvent => ({ type: 'course_changed', course, session })),
    ]);
  }

  // -------------------------------------------------------------------------------------------
  // Seeding (demo.ts)
  // -------------------------------------------------------------------------------------------

  /** Adds a course directly, outside any session (demo data). */
  seedCourse(row: {
    title: string;
    paper?: Paper;
    created_at: number;
    trashed_at?: number;
  }): DocId {
    const id = this.newId();
    this.#courses.set(id, {
      id,
      title: row.title,
      paper: row.paper ?? { pattern: 'grid', format: 'a4' },
      created_at: row.created_at,
      trashed_at: row.trashed_at ?? null,
    });
    this.#updated.set(id, row.created_at);
    return id;
  }

  /** Adds a lecture with its first page directly (demo data); returns both ids. */
  seedLecture(
    course: DocId,
    number: number,
    createdAt: number,
    trashedAt?: number,
  ): { section: SectionId; page: DocId } {
    const section = this.newId();
    const page = firstPageId(section);
    this.#sections.set(section, {
      ...this.#newSection(section, course, number, createdAt),
      trashed_at: trashedAt ?? null,
    });
    this.#pages.set(page, this.#newPage(page, course, section, 1, createdAt));
    this.#updated.set(section, createdAt);
    if (trashedAt === undefined) {
      this.#updated.set(course, Math.max(this.#updated.get(course) ?? 0, createdAt));
    }
    return { section, page };
  }

  /** Adds strokes to a page directly (demo data); `author` defaults to this device's person. */
  seedInk(page: DocId, strokes: readonly Uint8Array[], author: UserId = this.#user): void {
    let ink = this.#ink.get(page);
    if (!ink) this.#ink.set(page, (ink = new Map()));
    for (const stroke of strokes) ink.set(this.newId(), { stroke, author });
    this.#revs.set(page, (this.#revs.get(page) ?? 0) + 1);
  }
}

const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

/** A running export of the mock. */
interface MockExport {
  job: JobId;
  format: ExportFormat;
  timer: ReturnType<typeof setTimeout> | undefined;
  /** While it waits for pictures of its slides: those still to come, and those that came. */
  slides?: { wanted: Map<string, SlideWanted>; drawn: Set<string>; go: () => void };
}

/** The model the mock pretends to read with, and the size of its download. */
const MODEL = 'qwen3-vl-2b-q4';
const MODEL_SIZE = 1_552_463_168;
/**
 * How long the mock "reads" new strokes, and one step of its model download, in ms (the core
 * reports a download at most twice a second).
 */
const READ_MS = 1500;
const DOWNLOAD_STEP_MS = 500;
/** Limits as in crates/model/src/reading.rs and export.rs. */
const READING_TEXT_MAX = 16 * 1024;
const EXPORT_NAME_MAX = 200;
const SLIDE_WIDTH_MAX = 1654;
const SLIDE_WAIT_MS = 120_000;
/** The formats that show readings (`ExportFormat::is_typeset`), as far as the surface offers them. */
const TYPESET_FORMATS: readonly ExportFormat[] = [
  'study_pdf',
  'tex_zip',
  'tex',
  'typst',
  'markdown',
];

/** A slide by PDF and page. */
const slideKey = (slide: { blob: string; page: number }): string => `${slide.blob}#${slide.page}`;

/**
 * The pictures an export needs (`Bundle::slides_wanted` in crates/export): each slide once, as
 * wide as it lies on the page (1000 units) at 200 dpi.
 */
function slidesWanted(backgrounds: PageBackground[]): SlideWanted[] {
  const wanted = new Map<string, SlideWanted>();
  for (const { blob, page, rect } of backgrounds) {
    const width = Math.min(SLIDE_WIDTH_MAX, Math.round((rect.w / 1000) * SLIDE_WIDTH_MAX));
    const height = Math.max(1, Math.round((width * rect.h) / rect.w));
    const key = slideKey({ blob, page });
    if ((wanted.get(key)?.width ?? 0) < width) wanted.set(key, { blob, page, width, height });
  }
  return [...wanted.values()];
}

/** Width and height of a PNG or a JPEG from its header (`picture::size` in crates/export). */
function pictureSize(bytes: Uint8Array): [number, number] | undefined {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const png = [137, 80, 78, 71, 13, 10, 26, 10];
  if (bytes.length >= 33 && png.every((b, i) => bytes[i] === b)) {
    return [view.getUint32(16), view.getUint32(20)];
  }
  if (bytes[0] !== 0xff || bytes[1] !== 0xd8) return undefined;
  // One segment after the other, up to the frame header (baseline or progressive).
  for (let at = 2; at + 9 <= bytes.length && bytes[at] === 0xff; at += 2 + view.getUint16(at + 2)) {
    const marker = bytes[at + 1];
    if (marker === 0xc0 || marker === 0xc2) return [view.getUint16(at + 7), view.getUint16(at + 5)];
  }
  return undefined;
}

/** Why the core refuses a slide's picture, from its header (`SlideInbox::put`). */
function pictureFault(bytes: Uint8Array, want: SlideWanted): 'format' | 'size' | undefined {
  const size = pictureSize(bytes);
  if (!size) return 'format';
  const [w, h] = size;
  const expected = (w * want.height) / want.width;
  const fits = w > 0 && w <= want.width && Math.abs(h - expected) <= expected * 0.02 + 1.5;
  return fits ? undefined : 'size';
}

/** The key of a block's correction: its page and its smallest stroke. */
function correctionKey(block: Block): string {
  return `${block.page}/${block.strokes[0] ?? ''}`;
}

/** `BlockStatus::needs_check` in crates/model. */
function needsCheck(block: Block): boolean {
  return block.status === 'uncertain' || block.status === 'parse_error' || block.status === 'stale';
}

/** `ExportFormat::file_extension` in crates/model. */
function fileExtension(format: ExportFormat, pages: number): string {
  switch (format) {
    case 'png':
      return pages > 1 ? 'zip' : 'png';
    case 'tex':
      return 'tex';
    case 'tex_zip':
    case 'archive':
      return 'zip';
    case 'typst':
      return 'typ';
    case 'markdown':
      return 'md';
    case 'anki':
      return 'apkg';
    default:
      return 'pdf';
  }
}

function inkKey(page: DocId, stroke: StrokeId): string {
  return `${page}/${stroke}`;
}

function inkRow(r: InkRecord, author: UserId): InkRow {
  const row: InkRow = { stroke: r.stroke, author };
  if (r.xf) row.xf = r.xf;
  if (r.style) row.style = r.style;
  return row;
}

function sectionRef(s: SectionRow): SectionRef {
  return { id: s.id, kind: s.kind, number: s.number };
}

function undoState(s: Session): UndoState {
  return { can_undo: s.undo.length > 0, can_redo: s.redo.length > 0 };
}

/** Deep equality of row fields (plain data: numbers, strings, arrays, objects, bytes). */
function sameValue(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;
  if (a instanceof Uint8Array || b instanceof Uint8Array) {
    return a instanceof Uint8Array && b instanceof Uint8Array && sameBytes(a, b);
  }
  const ka = Object.keys(a);
  const kb = Object.keys(b);
  return (
    ka.length === kb.length &&
    ka.every((k) => sameValue((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]))
  );
}

function sameBytes(a: Uint8Array, b: Uint8Array): boolean {
  return a.length === b.length && a.every((v, i) => v === b[i]);
}

function checkIds(ids: readonly StrokeId[]): void {
  if (ids.length > LIMITS.idsMax) throw fail('payload_too_large', 'error.too_many_ids');
}

/** A word three ways, as the core spells it: as written (NFKC, lower case, ß as ss), without
 * accents and with the umlauts spelled out. */
function searchForms(word: string): string[] {
  const base = word.normalize('NFKC').toLowerCase().replace(/ß/g, 'ss');
  const strip = (w: string) => w.normalize('NFKD').replace(/\p{M}/gu, '');
  return [
    ...new Set([
      base,
      strip(base),
      strip(base.replace(/ä/g, 'ae').replace(/ö/g, 'oe').replace(/ü/g, 'ue')),
    ]),
  ];
}

const WORD = /[\p{L}\p{N}]+/gu;

/** The words of a query, each in its spellings; at most twelve. */
function searchWords(text: string): string[][] {
  return [...text.matchAll(WORD)].slice(0, 12).map((m) => searchForms(m[0]));
}

/** Where the words of `text` match the query (UTF-16 ranges), or null when a query word matches
 * none: a word of four letters or more anywhere in a word, a shorter one at its start. */
function searchMatches(text: string, query: string[][]): { start: number; end: number }[] | null {
  const words = [...text.matchAll(WORD)].map((m) => ({
    start: m.index,
    end: m.index + m[0].length,
    forms: searchForms(m[0]),
  }));
  const hit = (forms: string[], q: string[]) =>
    forms.some((f) => q.some((v) => ([...v].length >= 4 ? f.includes(v) : f.startsWith(v))));
  if (!query.every((q) => words.some((w) => hit(w.forms, q)))) return null;
  return words
    .filter((w) => query.some((q) => hit(w.forms, q)))
    .map(({ start, end }) => ({ start, end }));
}

/** The core's title rule (`check_title` in crates/model). */
export function checkTitle(title: string): string {
  const t = title.trim();
  if (t.length === 0) throw fail('bad_request', 'error.title_empty');
  if ([...t].length > LIMITS.titleMax) {
    throw fail('bad_request', 'error.title_too_long', { max: LIMITS.titleMax });
  }
  // eslint-disable-next-line no-control-regex -- the rule is exactly "no control characters"
  if (/[\u0000-\u001f\u007f-\u009f]/.test(t)) throw fail('bad_request', 'error.title_invalid');
  return t;
}
