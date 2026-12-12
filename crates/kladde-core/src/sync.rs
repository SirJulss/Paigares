//! Keeping one notebook the same on several devices.
//!
//! Every device holds a `Doc` per notebook next to the notebook's files. A `Doc` is a set of
//! registers: the notebook's fields (title, ...), one per setting, the page order, and per page its
//! existence, each field, each entry of `results` and `overrides`, and each stroke by id. A change is
//! an `Op` that sets one register to a value at a time from a hybrid logical clock (`Hlc`); a
//! register keeps the value with the latest time. Applying ops is therefore free of order and
//! repetition: two devices that have seen the same ops hold the same notebook, however the ops
//! reached them.
//!
//! Strokes are registers keyed by id, and devices pick ids that cannot collide (`next_stroke_id`),
//! so strokes drawn on two devices while offline are all kept; erasing a stroke sets it to null. A
//! page deleted on one device comes back if another device changed its strokes later, so no ink is
//! lost to a deletion made without seeing it.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};

pub type Object = Map<String, Value>;

/// Fields of notebook.json that are not synced as plain fields: the store's bookkeeping, the order
/// (its own register), the settings (one register each) and the stroke counter, which every device
/// keeps for itself.
const NOT_META: [&str; 8] = ["pages", "order", "rev", "created", "modified", "slug", "nextId", "settings"];

/// Page fields that are maps merged entry by entry: recognition results and the user's corrections.
pub const ENTRY_FIELDS: [&str; 2] = ["results", "overrides"];

/// Stroke ids are `sequence × ID_STRIDE + device`. A device takes the sequence after the highest in
/// the notebook, so ids follow drawing order across devices and two devices never pick the same id.
pub const ID_STRIDE: i64 = 1024;
pub const MAX_DEVICE: u32 = (ID_STRIDE - 1) as u32;

// ------------------------------------------------------------------ time

/// A hybrid logical clock time: wall-clock milliseconds, a counter for several times within one
/// millisecond or behind a clock that went back, and the device that made it, which breaks ties.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hlc {
    pub ms: u64,
    pub n: u32,
    pub dev: u32,
}

impl Hlc {
    pub const ZERO: Hlc = Hlc { ms: 0, n: 0, dev: 0 };
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.ms, self.n, self.dev)
    }
}

impl FromStr for Hlc {
    type Err = String;
    fn from_str(s: &str) -> Result<Hlc, String> {
        let bad = || format!("not a clock time: {s:?}");
        let mut it = s.split('.');
        let (Some(ms), Some(n), Some(dev), None) = (it.next(), it.next(), it.next(), it.next()) else { return Err(bad()) };
        Ok(Hlc { ms: ms.parse().map_err(|_| bad())?, n: n.parse().map_err(|_| bad())?, dev: dev.parse().map_err(|_| bad())? })
    }
}

impl Serialize for Hlc {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hlc {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Hlc, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// A device's clock: every time it gives out is later than every time it gave out or saw before.
#[derive(Clone, Debug)]
pub struct Clock {
    pub dev: u32,
    last: Hlc,
}

impl Clock {
    pub fn new(dev: u32) -> Clock {
        Clock { dev, last: Hlc { dev, ..Hlc::ZERO } }
    }

    pub fn tick(&mut self) -> Hlc {
        self.tick_at(now_ms())
    }

    pub fn tick_at(&mut self, ms: u64) -> Hlc {
        self.last = if ms > self.last.ms {
            Hlc { ms, n: 0, dev: self.dev }
        } else {
            match self.last.n.checked_add(1) {
                Some(n) => Hlc { n, dev: self.dev, ..self.last },
                None => Hlc { ms: self.last.ms + 1, n: 0, dev: self.dev },
            }
        };
        self.last
    }

    /// Note a time from elsewhere, so the next tick comes after it.
    pub fn observe(&mut self, at: Hlc) {
        if (at.ms, at.n) > (self.last.ms, self.last.n) {
            self.last = Hlc { dev: self.dev, ..at };
        }
    }

    pub fn last(&self) -> Hlc {
        self.last
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

// ------------------------------------------------------------------ registers and ops

/// A value and the time it was set; null means removed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reg(pub Value, pub Hlc);

impl Reg {
    /// Take `v` if it was set later than what is here; true if the register changed. Equal times
    /// only happen when a device's state was copied; the larger value wins then, on every device.
    fn set(&mut self, v: &Value, at: Hlc) -> bool {
        let later = at > self.1 || (at == self.1 && *v != self.0 && tie_key(v) > tie_key(&self.0));
        if later {
            self.0 = v.clone();
            self.1 = at;
        }
        later
    }
}

fn tie_key(v: &Value) -> String {
    v.to_string()
}

/// Which register an op sets.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Key {
    /// The notebook itself: true while it exists, null once it is in the trash.
    Book,
    /// A field of notebook.json, like the title.
    Meta { f: String },
    /// One of the notebook's settings.
    Setting { f: String },
    /// The page order, a list of page ids.
    Order,
    /// A page: true while it exists, null once deleted.
    Page { p: String },
    /// A field of a page, like its paper.
    Field { p: String, f: String },
    /// One entry of a page's `results` or `overrides` (`m`).
    Entry { p: String, m: String, k: String },
    /// A stroke, by id; null once erased.
    Stroke { p: String, id: i64 },
}

impl Key {
    pub fn page(&self) -> Option<&str> {
        match self {
            Key::Page { p } | Key::Field { p, .. } | Key::Entry { p, .. } | Key::Stroke { p, .. } => Some(p),
            _ => None,
        }
    }
}

/// One change: set the register `key` to `v` at time `at`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub at: Hlc,
    #[serde(flatten)]
    pub key: Key,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub v: Value,
}

// ------------------------------------------------------------------ the notebook

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageDoc {
    #[serde(default)]
    pub alive: Reg,
    #[serde(default)]
    pub fields: BTreeMap<String, Reg>,
    #[serde(default)]
    pub entries: BTreeMap<String, BTreeMap<String, Reg>>,
    #[serde(default)]
    pub strokes: BTreeMap<i64, Reg>,
}

impl PageDoc {
    /// The time of the latest change to a stroke.
    pub fn inked(&self) -> Hlc {
        self.strokes.values().map(|r| r.1).max().unwrap_or(Hlc::ZERO)
    }

    /// A page exists if it was created and not deleted since, or if its strokes changed after the
    /// deletion.
    pub fn live(&self) -> bool {
        truthy(&self.alive.0) || self.inked() > self.alive.1
    }

    fn view(&self, id: &str) -> Value {
        let mut out = Object::new();
        out.insert("id".into(), json!(id));
        for (f, r) in &self.fields {
            if !r.0.is_null() {
                out.insert(f.clone(), r.0.clone());
            }
        }
        let maps = ENTRY_FIELDS.iter().map(|m| m.to_string()).chain(self.entries.keys().cloned()).collect::<Vec<_>>();
        for m in maps {
            let map: Object = self.entries.get(&m).into_iter().flatten().filter(|(_, r)| !r.0.is_null()).map(|(k, r)| (k.clone(), r.0.clone())).collect();
            out.insert(m, Value::Object(map));
        }
        out.insert("strokes".into(), self.strokes.values().filter(|r| !r.0.is_null()).map(|r| r.0.clone()).collect());
        Value::Object(out)
    }
}

/// One notebook as a set of registers. `pages` is kept apart from the rest when stored, so a change
/// to one page rewrites only that page's file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    #[serde(default)]
    pub alive: Reg,
    #[serde(default)]
    pub meta: BTreeMap<String, Reg>,
    #[serde(default)]
    pub settings: BTreeMap<String, Reg>,
    #[serde(default)]
    pub order: Reg,
    #[serde(skip)]
    pub pages: BTreeMap<String, PageDoc>,
}

impl Doc {
    /// Apply one op; true if it changed anything.
    pub fn apply(&mut self, op: &Op) -> bool {
        let (v, at) = (&op.v, op.at);
        match &op.key {
            Key::Book => self.alive.set(v, at),
            Key::Meta { f } => self.meta.entry(f.clone()).or_default().set(v, at),
            Key::Setting { f } => self.settings.entry(f.clone()).or_default().set(v, at),
            Key::Order => self.order.set(v, at),
            Key::Page { p } => self.page_mut(p).alive.set(v, at),
            Key::Field { p, f } => self.page_mut(p).fields.entry(f.clone()).or_default().set(v, at),
            Key::Entry { p, m, k } => self.page_mut(p).entries.entry(m.clone()).or_default().entry(k.clone()).or_default().set(v, at),
            Key::Stroke { p, id } => self.page_mut(p).strokes.entry(*id).or_default().set(v, at),
        }
    }

    fn page_mut(&mut self, p: &str) -> &mut PageDoc {
        self.pages.entry(p.to_owned()).or_default()
    }

    /// Every register as an op: all a device needs to hold this notebook.
    pub fn ops(&self) -> Vec<Op> {
        let mut out = vec![];
        let mut push = |key: Key, r: &Reg| {
            if r.1 != Hlc::ZERO {
                out.push(Op { at: r.1, key, v: r.0.clone() });
            }
        };
        push(Key::Book, &self.alive);
        for (f, r) in &self.meta {
            push(Key::Meta { f: f.clone() }, r);
        }
        for (f, r) in &self.settings {
            push(Key::Setting { f: f.clone() }, r);
        }
        push(Key::Order, &self.order);
        for (p, pg) in &self.pages {
            push(Key::Page { p: p.clone() }, &pg.alive);
            for (f, r) in &pg.fields {
                push(Key::Field { p: p.clone(), f: f.clone() }, r);
            }
            for (m, es) in &pg.entries {
                for (k, r) in es {
                    push(Key::Entry { p: p.clone(), m: m.clone(), k: k.clone() }, r);
                }
            }
            for (id, r) in &pg.strokes {
                push(Key::Stroke { p: p.clone(), id: *id }, r);
            }
        }
        out
    }

    /// The notebook exists unless it was put in the trash and no stroke changed since.
    pub fn live(&self) -> bool {
        truthy(&self.alive.0) || self.pages.values().map(PageDoc::inked).max().unwrap_or(Hlc::ZERO) > self.alive.1
    }

    /// notebook.json's synced part: its fields and settings.
    pub fn meta_view(&self) -> Object {
        let mut out: Object = self.meta.iter().filter(|(_, r)| !r.0.is_null()).map(|(f, r)| (f.clone(), r.0.clone())).collect();
        let settings: Object = self.settings.iter().filter(|(_, r)| !r.0.is_null()).map(|(f, r)| (f.clone(), r.0.clone())).collect();
        out.insert("settings".into(), Value::Object(settings));
        out
    }

    /// The pages that exist, in order: as the order says, then pages it does not list (created on a
    /// device whose order lost), by id, which starts with the creation time.
    pub fn order_view(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let listed = self.order.0.as_array().into_iter().flatten().filter_map(Value::as_str);
        let mut out: Vec<String> = listed.filter(|p| self.pages.get(*p).is_some_and(PageDoc::live) && seen.insert(*p)).map(str::to_owned).collect();
        out.extend(self.pages.iter().filter(|(p, pg)| pg.live() && !seen.contains(p.as_str())).map(|(p, _)| p.clone()));
        out
    }

    /// A page as the client knows it, or None if it does not exist.
    pub fn page_view(&self, p: &str) -> Option<Value> {
        self.pages.get(p).filter(|pg| pg.live()).map(|pg| pg.view(p))
    }

    // -------------------------------------------------------------- what changed

    /// What turns this notebook's fields and settings into `meta` (notebook.json, or the meta a
    /// client saved).
    pub fn diff_meta(&self, meta: &Object) -> Vec<(Key, Value)> {
        let fields: Object = meta.iter().filter(|(f, _)| !NOT_META.contains(&f.as_str())).map(|(f, v)| (f.clone(), v.clone())).collect();
        let empty = Object::new();
        let settings = meta.get("settings").and_then(Value::as_object).unwrap_or(&empty);
        let mut out = vec![];
        diff_map(&self.meta, &fields, |f| Key::Meta { f }, &mut out);
        diff_map(&self.settings, settings, |f| Key::Setting { f }, &mut out);
        out
    }

    /// What turns the page order into `order`.
    pub fn diff_order(&self, order: &[String]) -> Vec<(Key, Value)> {
        if self.order_view() == order { vec![] } else { vec![(Key::Order, json!(order))] }
    }

    /// What turns page `p` into `page`; None deletes it.
    pub fn diff_page(&self, p: &str, page: Option<&Value>) -> Vec<(Key, Value)> {
        let empty = PageDoc::default();
        let cur = self.pages.get(p).unwrap_or(&empty);
        let mut out = vec![];
        let Some(page) = page.and_then(Value::as_object) else {
            if cur.live() {
                out.push((Key::Page { p: p.into() }, Value::Null));
            }
            return out;
        };
        if !cur.live() {
            out.push((Key::Page { p: p.into() }, Value::Bool(true)));
        }
        let fields: Object = page
            .iter()
            .filter(|(f, _)| !matches!(f.as_str(), "id" | "strokes") && !ENTRY_FIELDS.contains(&f.as_str()))
            .map(|(f, v)| (f.clone(), v.clone()))
            .collect();
        diff_map(&cur.fields, &fields, |f| Key::Field { p: p.into(), f }, &mut out);
        let none = BTreeMap::new();
        let empty = Object::new();
        for m in ENTRY_FIELDS {
            let new = page.get(m).and_then(Value::as_object).unwrap_or(&empty);
            diff_map(cur.entries.get(m).unwrap_or(&none), new, |k| Key::Entry { p: p.into(), m: m.into(), k }, &mut out);
        }
        let mut strokes = BTreeMap::new();
        for st in page.get("strokes").and_then(Value::as_array).into_iter().flatten() {
            strokes.insert(stroke_id(st), st);
        }
        for (id, st) in &strokes {
            if cur.strokes.get(id).map_or(&Value::Null, |r| &r.0) != *st {
                out.push((Key::Stroke { p: p.into(), id: *id }, (*st).clone()));
            }
        }
        for (id, r) in &cur.strokes {
            if !r.0.is_null() && !strokes.contains_key(id) {
                out.push((Key::Stroke { p: p.into(), id: *id }, Value::Null));
            }
        }
        out
    }

    /// Apply local changes at one new time from `clock`; returns the ops to send to other devices.
    pub fn record(&mut self, changes: Vec<(Key, Value)>, clock: &mut Clock) -> Vec<Op> {
        if changes.is_empty() {
            return vec![];
        }
        let at = clock.tick();
        let ops: Vec<Op> = changes.into_iter().map(|(key, v)| Op { at, key, v }).collect();
        for op in &ops {
            self.apply(op);
        }
        ops
    }
}

fn diff_map(cur: &BTreeMap<String, Reg>, new: &Object, key: impl Fn(String) -> Key, out: &mut Vec<(Key, Value)>) {
    for (k, v) in new {
        if cur.get(k).map_or(&Value::Null, |r| &r.0) != v {
            out.push((key(k.clone()), v.clone()));
        }
    }
    for (k, r) in cur {
        if !r.0.is_null() && !new.contains_key(k) {
            out.push((key(k.clone()), Value::Null));
        }
    }
}

fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Null | Value::Bool(false))
}

/// A stroke's id. Strokes from before ids existed get a negative one from their content, the same
/// on every device.
pub fn stroke_id(st: &Value) -> i64 {
    let id = st.get("id");
    if let Some(n) = id.and_then(Value::as_i64) {
        return n;
    }
    if let Some(f) = id.and_then(Value::as_f64).filter(|f| f.fract() == 0.0 && f.abs() < 9.0e15) {
        return f as i64;
    }
    let mut h = DefaultHasher::new();
    st.to_string().hash(&mut h);
    -((h.finish() >> 12) as i64) - 1
}

/// The id the next stroke drawn on device `dev` gets: the sequence after the highest in `pages`
/// (a notebook's pages), ending in the device number.
pub fn next_stroke_id<'a>(pages: impl IntoIterator<Item = &'a Value>, dev: u32) -> i64 {
    let top = pages
        .into_iter()
        .flat_map(|p| p.get("strokes").and_then(Value::as_array).into_iter().flatten())
        .map(|st| stroke_id(st).div_euclid(ID_STRIDE))
        .max()
        .unwrap_or(0)
        .max(0);
    (top + 1) * ID_STRIDE + i64::from(dev.min(MAX_DEVICE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(id: i64, color: &str) -> Value {
        json!({"id": id, "pts": [[1, 2, 0.5], [3, 4, 0.5]], "color": color})
    }

    fn page(id: &str, strokes: &[Value]) -> Value {
        json!({"id": id, "format": "a4", "paper": "grid", "strokes": strokes, "results": {}, "overrides": {}, "unitTypes": []})
    }

    /// A device: a doc and a clock, saving whole pages like the client does.
    struct Dev {
        doc: Doc,
        clock: Clock,
        sent: Vec<Op>,
    }

    impl Dev {
        fn new(dev: u32) -> Dev {
            Dev { doc: Doc::default(), clock: Clock::new(dev), sent: vec![] }
        }
        fn save(&mut self, pages: &[(&str, Option<Value>)], order: Option<Vec<&str>>, meta: Option<Value>) {
            let mut changes = vec![];
            if let Some(m) = meta {
                changes.extend(self.doc.diff_meta(m.as_object().unwrap()));
            }
            if let Some(o) = order {
                changes.extend(self.doc.diff_order(&o.iter().map(|s| s.to_string()).collect::<Vec<_>>()));
            }
            for (p, pg) in pages {
                changes.extend(self.doc.diff_page(p, pg.as_ref()));
            }
            let ops = self.doc.record(changes, &mut self.clock);
            self.sent.extend(ops);
        }
        fn take(&mut self) -> Vec<Op> {
            std::mem::take(&mut self.sent)
        }
        fn receive(&mut self, ops: &[Op]) {
            for op in ops {
                self.clock.observe(op.at);
                self.doc.apply(op);
            }
        }
        fn strokes(&self, p: &str) -> Vec<Value> {
            self.doc.page_view(p).map(|v| v["strokes"].as_array().unwrap().clone()).unwrap_or_default()
        }
    }

    fn synced() -> (Dev, Dev) {
        let (mut a, mut b) = (Dev::new(1), Dev::new(2));
        a.save(&[("p1", Some(page("p1", &[stroke(1, "red"), stroke(2, "red")])))], Some(vec!["p1"]), Some(json!({"title": "Maths", "settings": {"format": "a4", "color": "#c33"}, "nextId": 3})));
        let ops = a.take();
        b.receive(&ops);
        (a, b)
    }

    #[test]
    fn clock_times() {
        let mut c = Clock::new(3);
        let t1 = c.tick_at(100);
        let t2 = c.tick_at(100);
        let t3 = c.tick_at(50);
        assert!(t1 < t2 && t2 < t3, "{t1} {t2} {t3}");
        c.observe(Hlc { ms: 500, n: 7, dev: 1 });
        let t4 = c.tick_at(200);
        assert_eq!(t4, Hlc { ms: 500, n: 8, dev: 3 });
        assert_eq!("500.8.3".parse::<Hlc>(), Ok(t4));
        assert!("500.8".parse::<Hlc>().is_err() && "a.b.c".parse::<Hlc>().is_err());
    }

    #[test]
    fn ops_as_json() {
        let op = Op { at: Hlc { ms: 5, n: 0, dev: 1 }, key: Key::Stroke { p: "p1".into(), id: 1025 }, v: json!({"id": 1025}) };
        let s = serde_json::to_string(&op).unwrap();
        assert_eq!(s, r#"{"at":"5.0.1","t":"stroke","p":"p1","id":1025,"v":{"id":1025}}"#);
        assert_eq!(serde_json::from_str::<Op>(&s).unwrap(), op);
        let gone: Op = serde_json::from_str(r#"{"at":"6.0.2","t":"page","p":"p1"}"#).unwrap();
        assert_eq!(gone, Op { at: Hlc { ms: 6, n: 0, dev: 2 }, key: Key::Page { p: "p1".into() }, v: Value::Null });
        assert_eq!(serde_json::to_string(&gone).unwrap(), r#"{"at":"6.0.2","t":"page","p":"p1"}"#);
        let book: Op = serde_json::from_str(r#"{"at":"1.0.0","t":"book","v":true}"#).unwrap();
        assert_eq!(book.key, Key::Book);
    }

    #[test]
    fn offline_ink_on_both_devices_is_kept() {
        let (mut a, mut b) = synced();
        assert_eq!(a.doc, b.doc);
        // a draws two strokes and erases one of the old ones; b draws one and recolours the other
        let ia = next_stroke_id([&a.doc.page_view("p1").unwrap()], 1);
        let ib = next_stroke_id([&b.doc.page_view("p1").unwrap()], 2);
        assert_ne!(ia, ib);
        a.save(&[("p1", Some(page("p1", &[stroke(2, "red"), stroke(ia, "blue"), stroke(ia + ID_STRIDE, "blue")])))], None, None);
        b.save(&[("p1", Some(page("p1", &[stroke(1, "red"), stroke(2, "green"), stroke(ib, "black")])))], None, None);
        let (from_a, from_b) = (a.take(), b.take());
        a.receive(&from_b);
        b.receive(&from_a);
        assert_eq!(a.doc, b.doc);
        let ids: Vec<i64> = a.strokes("p1").iter().map(stroke_id).collect();
        assert_eq!(ids, vec![2, ia, ib, ia + ID_STRIDE], "stroke 1 erased on a, the rest all kept, in drawing order");
        assert_eq!(a.strokes("p1")[0]["color"], "green");
    }

    #[test]
    fn order_of_arrival_does_not_matter() {
        let (mut a, mut b) = synced();
        let base = a.doc.ops();
        a.save(&[("p1", Some(page("p1", &[stroke(1, "blue")])))], None, Some(json!({"title": "Maths I", "settings": {"format": "a4", "color": "#c33"}})));
        b.save(&[("p1", Some(page("p1", &[stroke(1, "black"), stroke(2, "red"), stroke(2050, "red")])))], None, Some(json!({"title": "Analysis", "settings": {"format": "a5", "color": "#c33"}})));
        let mut all: Vec<Op> = [a.take(), b.take()].concat();
        let mut one = Doc::default();
        let mut two = Doc::default();
        for op in base.iter().chain(&all) {
            one.apply(op);
        }
        all.reverse();
        for op in all.iter().chain(&base).chain(&all) {
            two.apply(op);
        }
        assert_eq!(one, two);
        // b saved later, so its title and stroke 1 win; settings merge key by key
        assert_eq!(one.meta_view()["title"], "Analysis");
        assert_eq!(one.meta_view()["settings"], json!({"color": "#c33", "format": "a5"}));
        let mut rebuilt = Doc::default();
        for op in one.ops() {
            rebuilt.apply(&op);
        }
        assert_eq!(rebuilt, one, "a doc's ops rebuild it");
    }

    #[test]
    fn deleted_page_comes_back_for_later_ink() {
        let (mut a, mut b) = synced();
        a.save(&[("p1", None)], Some(vec![]), None);
        let deleted = a.take();
        // b draws on p1 after a deleted it, without having heard of it
        b.save(&[("p1", Some(page("p1", &[stroke(1, "red"), stroke(2, "red"), stroke(1026, "red")])))], None, None);
        let drawn = b.take();
        a.receive(&drawn);
        b.receive(&deleted);
        assert_eq!(a.doc, b.doc);
        assert_eq!(a.doc.order_view(), vec!["p1"]);
        assert_eq!(a.strokes("p1").len(), 3, "all ink, the deleted page's included");
        // deleted again by someone who saw the ink: gone everywhere
        a.save(&[("p1", None)], Some(vec![]), None);
        let ops = a.take();
        b.receive(&ops);
        assert!(b.doc.page_view("p1").is_none() && b.doc.order_view().is_empty());
    }

    #[test]
    fn pages_added_on_both_devices_both_stay() {
        let (mut a, mut b) = synced();
        a.save(&[("p2a", Some(page("p2a", &[])))], Some(vec!["p1", "p2a"]), None);
        b.save(&[("p2b", Some(page("p2b", &[stroke(2, "red")]))), ("p1", None)], Some(vec!["p2b"]), None);
        let (x, y) = (a.take(), b.take());
        a.receive(&y);
        b.receive(&x);
        assert_eq!(a.doc.order_view(), b.doc.order_view());
        assert_eq!(a.doc.order_view(), vec!["p2b", "p2a"], "b's order is later; a's page is added at the end; p1 is gone");
    }

    #[test]
    fn entries_merge_by_key() {
        let (mut a, mut b) = synced();
        let mut pa = page("p1", &[stroke(1, "red"), stroke(2, "red")]);
        pa["results"] = json!({"k1": {"latex": "x^2", "model": "math"}});
        let mut pb = page("p1", &[stroke(1, "red"), stroke(2, "red")]);
        pb["overrides"] = json!({"k2": "text"});
        pb["results"] = json!({"k3": {"latex": "y", "model": "math"}});
        a.save(&[("p1", Some(pa))], None, None);
        b.save(&[("p1", Some(pb))], None, None);
        let (x, y) = (a.take(), b.take());
        a.receive(&y);
        b.receive(&x);
        let v = a.doc.page_view("p1").unwrap();
        assert_eq!(v["results"].as_object().unwrap().len(), 2);
        assert_eq!(v["overrides"], json!({"k2": "text"}));
        assert_eq!(a.doc, b.doc);
    }

    #[test]
    fn a_view_diffs_to_nothing() {
        let (a, _) = synced();
        let view = a.doc.page_view("p1").unwrap();
        assert!(a.doc.diff_page("p1", Some(&view)).is_empty());
        assert!(a.doc.diff_order(&a.doc.order_view()).is_empty());
        let mut meta = a.doc.meta_view();
        meta.insert("nextId".into(), json!(77));
        meta.insert("rev".into(), json!(4));
        assert!(a.doc.diff_meta(&meta).is_empty(), "the stroke counter and the store's fields are not synced");
        meta.remove("title");
        assert_eq!(a.doc.diff_meta(&meta), vec![(Key::Meta { f: "title".into() }, Value::Null)]);
    }

    #[test]
    fn stroke_ids() {
        let p = page("p1", &[stroke(5, "red"), stroke(3 * ID_STRIDE + 2, "red"), json!({"pts": []})]);
        assert_eq!(next_stroke_id([&p], 1), 4 * ID_STRIDE + 1);
        assert_eq!(next_stroke_id([], 7), ID_STRIDE + 7);
        assert_eq!(stroke_id(&json!({"id": 12.0})), 12);
        let legacy = json!({"pts": [[1, 1]]});
        assert!(stroke_id(&legacy) < 0 && stroke_id(&legacy) == stroke_id(&legacy.clone()));
    }
}
