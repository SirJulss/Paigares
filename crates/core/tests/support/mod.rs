//! A core with a manual clock and seeded ids, and short forms of the calls the tests make.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use paigares_core::{Core, ManualEnv, MemoryBacking, Options};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{ApiError, CoreRole, DocId, Id, IdGenerator, SectionId, SessionId, StrokeId};
use paigares_testkit::{Rng, synth};

pub mod pdfgen;

pub const START_MS: u64 = 1_797_400_000_000;
pub const DAY_MS: u64 = 86_400_000;

pub struct World {
    pub core: Core,
    pub env: Arc<ManualEnv>,
    pub backing: MemoryBacking,
    pub options: Options,
    ids: Mutex<(IdGenerator, Rng)>,
}

impl World {
    pub fn new() -> World {
        World::with(Options::default())
    }

    pub fn with(options: Options) -> World {
        World::seeded(7, 99, options)
    }

    /// A world whose device and ids come from other seeds than the default one's: a second
    /// device of the same person.
    pub fn second() -> World {
        World::device(1)
    }

    /// Device `n` of the same person (0 is [`World::new`]).
    pub fn device(n: u64) -> World {
        World::seeded(7 + n, 99 + n, Options::default())
    }

    fn seeded(env_seed: u64, id_seed: u64, options: Options) -> World {
        let env = Arc::new(ManualEnv::new(env_seed, START_MS));
        let backing = MemoryBacking::new();
        let core = Core::with(
            CoreRole::Device,
            Box::new(backing.clone()),
            env.clone(),
            options,
        )
        .unwrap();
        World {
            core,
            env,
            backing,
            options,
            ids: Mutex::new((IdGenerator::new(), Rng::new(id_seed))),
        }
    }

    /// A world on SQLite in `dir` (`<dir>/library.sqlite`, blobs beside it), like an app; `seed`
    /// keeps the ids of two runs on the same directory apart. [`World::restart`] does not apply
    /// to it.
    pub fn on_disk(dir: &std::path::Path, seed: u64) -> World {
        std::fs::create_dir_all(dir).unwrap();
        let env = Arc::new(ManualEnv::new(7, START_MS));
        let backing =
            paigares_core::SqliteBacking::open(&dir.join(paigares_core::DATABASE_FILE)).unwrap();
        let options = Options::default();
        let core = Core::with(CoreRole::Device, Box::new(backing), env.clone(), options).unwrap();
        World {
            core,
            env,
            backing: MemoryBacking::new(),
            options,
            ids: Mutex::new((IdGenerator::new(), Rng::new(seed))),
        }
    }

    /// Ends the process and starts again on the same storage.
    pub fn restart(&mut self) {
        self.core = Core::with(
            CoreRole::Device,
            Box::new(self.backing.clone()),
            self.env.clone(),
            self.options,
        )
        .unwrap();
    }

    /// A fresh UUIDv7, as the UI would make one.
    pub fn id(&self) -> Id {
        use paigares_core::Env;
        let mut g = self.ids.lock().unwrap();
        let random = g.1.id_bytes();
        g.0.next(self.env.now_ms(), random)
    }

    pub fn session(&self) -> SessionId {
        self.core.run(&SessionOpen {}, None).unwrap().session
    }

    pub fn course(&self, session: SessionId, title: &str) -> CourseCreated {
        self.core
            .run(
                &CourseCreate {
                    session,
                    id: DocId(self.id()),
                    section: SectionId(self.id()),
                    title: title.to_owned(),
                },
                None,
            )
            .unwrap()
    }

    /// A stroke of about `len_mm` near (x, y), with a fresh id.
    pub fn stroke(&self, x: f64, y: f64) -> InkRecord {
        let id = StrokeId(self.id());
        let mut g = self.ids.lock().unwrap();
        let s = synth::stroke(&mut g.1, x, y, 12.0, START_MS);
        InkRecord::new(id, paigares_ink::encode(&s).unwrap())
    }

    pub fn add(
        &self,
        session: SessionId,
        page: DocId,
        records: Vec<InkRecord>,
    ) -> Result<Applied, ApiError> {
        self.add_to(session, page, None, records)
    }

    pub fn add_to(
        &self,
        session: SessionId,
        page: DocId,
        new_page: Option<NewPage>,
        records: Vec<InkRecord>,
    ) -> Result<Applied, ApiError> {
        let batch = InkBatch {
            page,
            rev: 0,
            records,
        };
        self.core.run(
            &InkAdd {
                session,
                page,
                new_page,
            },
            Some(&batch),
        )
    }

    /// Writes one fresh stroke and answers its id.
    pub fn write(&self, session: SessionId, page: DocId) -> StrokeId {
        let r = self.stroke(100.0, 200.0);
        let id = r.id;
        self.add(session, page, vec![r]).unwrap();
        id
    }

    pub fn erase(
        &self,
        session: SessionId,
        page: DocId,
        remove: Vec<StrokeId>,
        pieces: Vec<(StrokeId, InkRecord)>,
    ) -> Result<Applied, ApiError> {
        let (parents, records): (Vec<StrokeId>, Vec<InkRecord>) = pieces.into_iter().unzip();
        let batch = InkBatch {
            page,
            rev: 0,
            records,
        };
        self.core.run(
            &InkErase {
                session,
                page,
                remove,
                parents,
            },
            Some(&batch),
        )
    }

    pub fn ink(&self, page: DocId) -> InkBatch {
        self.core.ink(&InkPage { page }).unwrap()
    }

    pub fn ids_on(&self, page: DocId) -> Vec<StrokeId> {
        self.ink(page).records.iter().map(|r| r.id).collect()
    }

    pub fn undo(&self, session: SessionId) -> UndoResult {
        self.core.run(&Undo { session }, None).unwrap()
    }

    pub fn redo(&self, session: SessionId) -> UndoResult {
        self.core.run(&Redo { session }, None).unwrap()
    }

    pub fn library(&self) -> Library {
        self.core.run(&LibraryList {}, None).unwrap()
    }

    pub fn pages(&self, course: DocId, section: SectionId) -> Pages {
        self.core.run(&PageList { course, section }, None).unwrap()
    }

    pub fn trash(&self) -> Trash {
        self.core.run(&TrashList {}, None).unwrap()
    }
}

pub fn key(e: &ApiError) -> &str {
    &e.msg_key
}

pub const SHIFT: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 50.0, 25.0]);

/// Corrects the only block of a section as another client would, whatever this core refuses: the
/// correction arrives by sync.
pub fn correct_elsewhere(
    w: &World,
    course: DocId,
    section: SectionId,
    op: paigares_model::reading::CorrectionOp,
) {
    use paigares_doc::loro::{ExportMode, LoroDoc};
    use paigares_model::reading::{Anchor, Correction};
    use paigares_model::{CorrectionId, UserId};
    use paigares_sync::{Imported, Source, VersionVector};

    let doc = w
        .core
        .run(&paigares_model::ast::TypesetGet { course, section }, None)
        .unwrap();
    let [block] = &doc.blocks[..] else {
        panic!("one block")
    };
    let bytes = w
        .core
        .replicas()
        .export(block.page, &VersionVector::default())
        .unwrap();
    let other = LoroDoc::new();
    other.import(&bytes).unwrap();
    let base = other.oplog_vv();
    let id = w.id();
    other
        .set_peer_id(u64::from_le_bytes(id.as_bytes()[8..].try_into().unwrap()) | 1)
        .unwrap();
    paigares_doc::ensure_peer(&other, w.core.account().user, w.id()).unwrap();
    let correction = Correction {
        op,
        anchor: Anchor::new(block.strokes.clone(), block.bbox, block.region.unwrap()),
        by: UserId(w.id()),
        at: START_MS + 1,
    };
    paigares_doc::page::put_correction(&other, CorrectionId(id), &correction).unwrap();
    other.commit();
    let update = other.export(ExportMode::updates(&base)).unwrap();
    assert_eq!(
        w.core.sync_import(block.page, &update),
        Imported::Applied { changed: true }
    );
}
