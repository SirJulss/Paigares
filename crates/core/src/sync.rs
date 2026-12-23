//! The core as a sync endpoint (plan "Sync, Server und Zusammenarbeit").
//!
//! On a device, [`Core::replicas`] hands the sync client ([`paigares_sync::Client`]) the main
//! replicas: their versions, exports, and imports that are checked and saved like a command.
//! [`Core::sync_changed`] tells it which documents changed since it last asked. At pairing,
//! [`Core::adopt_account`] makes the device part of the account.
//!
//! The hub side is [`crate::hub::HubCore`].

use paigares_model::{ApiError, DocId, UserId};
pub use paigares_sync::Imported;
use paigares_sync::{Replicas, Source, VersionVector};

use crate::Core;

/// The person and the documents every device of an account shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
    /// The person.
    pub user: UserId,
    /// Their library.
    pub library: DocId,
    /// Their private document.
    pub private: DocId,
}

/// The documents of a core as the sync client sees them.
#[derive(Debug)]
pub struct CoreReplicas<'a>(&'a Core);

impl Source for CoreReplicas<'_> {
    fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        self.0.engine().version(doc)
    }

    fn export(&mut self, doc: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
        self.0.engine().export_since(doc, since)
    }
}

impl Replicas for CoreReplicas<'_> {
    fn held(&mut self) -> Vec<DocId> {
        self.0.engine().held()
    }

    fn import(&mut self, doc: DocId, bytes: &[u8]) -> Imported {
        self.0.sync_import(doc, bytes)
    }
}

/// One import as a group of its own ([`Core::sync_import`]).
pub(crate) fn import(engine: &mut crate::engine::Engine, doc: DocId, bytes: &[u8]) -> Imported {
    engine.begin();
    let result = engine.import_remote(doc, bytes);
    match engine.end() {
        Ok(()) => result,
        Err(e) => match result {
            Imported::Applied { .. } => Imported::Failed(e.to_string()),
            other => other,
        },
    }
}

impl Core {
    /// The documents of this core for the sync client.
    pub fn replicas(&self) -> CoreReplicas<'_> {
        CoreReplicas(self)
    }

    /// Imports an update from another replica: checked on a fork, saved, announced. Answers
    /// after it is durable.
    pub fn sync_import(&self, doc: DocId, bytes: &[u8]) -> Imported {
        import(&mut self.engine(), doc, bytes)
    }

    /// Documents saved since the last call, by commands or imports: the sync client sends
    /// what the server lacks of them.
    pub fn sync_changed(&self) -> Vec<DocId> {
        self.engine().take_changed()
    }

    /// Documents the library or a course lists and this device does not hold, found since the
    /// last call: the sync client asks the server for them ([`paigares_sync::Client::want`]).
    pub fn sync_missing(&self) -> Vec<DocId> {
        let mut missing = Vec::new();
        // The engine is taken once per list, never across the library.
        while let Some(found) = self.engine().scan_for_missing() {
            missing.extend(found);
        }
        missing
    }

    /// The person and shared documents of this installation.
    pub fn account(&self) -> Account {
        self.engine().account()
    }

    /// Joins `account` at pairing; see the module documentation. Answers whether anything
    /// changed.
    pub fn adopt_account(&self, account: Account) -> Result<bool, ApiError> {
        let mut engine = self.engine();
        engine.begin();
        let result = engine.adopt(account);
        let end = engine.end();
        let changed = result?;
        end?;
        Ok(changed)
    }
}
