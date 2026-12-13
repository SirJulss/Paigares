//! The undo journal of a session (plan, "Rückgängig": one journal per window over all pages,
//! 200 steps, only the window's own changes).
//!
//! A step is the list of keys one command wrote, each with the value before and after. Undo and
//! redo put a key back only while it still holds what the step wrote and no other peer wrote it
//! since (`engine/undo.rs`), so a step never takes back another window's change.

use std::collections::VecDeque;
use std::sync::Arc;

use paigares_doc::loro::LoroValue;
use paigares_model::DocId;
use paigares_model::ops::{UNDO_LIMIT, UndoState};

/// One field of one document: a key of a root map.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Slot {
    pub doc: DocId,
    pub map: &'static str,
    pub key: String,
}

/// What a step did to one slot. `None` means the key is absent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub slot: Slot,
    pub before: Option<LoroValue>,
    pub after: Option<LoroValue>,
}

/// One undo step: everything one command changed, also across documents.
pub(crate) type Step = Arc<Vec<Change>>;

/// A session's journal. Cloning is cheap (steps are shared), which is how a failed save puts
/// the journal back.
#[derive(Clone, Debug, Default)]
pub(crate) struct Journal {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
}

impl Journal {
    /// A new step of a command: joins the undo side and clears redo.
    pub fn push(&mut self, step: Step) {
        self.redo.clear();
        self.push_undo(step);
    }

    /// Puts a step on the undo side without touching redo (the result of a redo).
    pub fn push_undo(&mut self, step: Step) {
        self.undo.push_back(step);
        while self.undo.len() > usize::from(UNDO_LIMIT) {
            self.undo.pop_front();
        }
    }

    /// Puts a step on the redo side (the result of an undo).
    pub fn push_redo(&mut self, step: Step) {
        self.redo.push(step);
    }

    pub fn pop_undo(&mut self) -> Option<Step> {
        self.undo.pop_back()
    }

    pub fn pop_redo(&mut self) -> Option<Step> {
        self.redo.pop()
    }

    pub fn state(&self) -> UndoState {
        UndoState {
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
        }
    }

    /// Drops every change `dead` names and every step that is empty afterwards (purge).
    /// Returns whether anything was dropped.
    pub fn forget(&mut self, dead: impl Fn(&Slot) -> bool) -> bool {
        let mut dropped = false;
        let mut clean = |step: &Step| -> Option<Step> {
            if !step.iter().any(|c| dead(&c.slot)) {
                return Some(step.clone());
            }
            dropped = true;
            let kept: Vec<Change> = step.iter().filter(|c| !dead(&c.slot)).cloned().collect();
            (!kept.is_empty()).then(|| Arc::new(kept))
        };
        self.undo = self.undo.iter().filter_map(&mut clean).collect();
        self.redo = self.redo.iter().filter_map(&mut clean).collect();
        dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::Id;

    fn step(n: u128) -> Step {
        Arc::new(vec![Change {
            slot: Slot {
                doc: DocId(Id::from_u128(n)),
                map: "ink",
                key: n.to_string(),
            },
            before: None,
            after: Some(LoroValue::from(1i64)),
        }])
    }

    #[test]
    fn two_hundred_steps_and_redo_cleared_by_a_new_step() {
        let mut j = Journal::default();
        assert_eq!(j.state(), UndoState::default());
        for n in 0..250 {
            j.push(step(n));
        }
        let mut undone = 0;
        while let Some(s) = j.pop_undo() {
            j.push_redo(s);
            undone += 1;
        }
        assert_eq!(undone, 200);
        assert!(j.state().can_redo && !j.state().can_undo);
        let s = j.pop_redo().unwrap();
        j.push_undo(s);
        assert!(j.state().can_redo, "a redo keeps the rest of the redo side");
        j.push(step(999));
        assert!(!j.state().can_redo);
    }

    #[test]
    fn forgetting_drops_changes_and_empty_steps() {
        let mut j = Journal::default();
        j.push(step(1));
        j.push(step(2));
        assert!(j.forget(|slot| slot.doc == DocId(Id::from_u128(1))));
        assert!(!j.forget(|slot| slot.doc == DocId(Id::from_u128(1))));
        assert_eq!(j.pop_undo().unwrap()[0].slot.key, "2");
        assert!(j.pop_undo().is_none());
    }
}
