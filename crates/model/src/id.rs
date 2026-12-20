//! Ids: UUIDv7 for everything a person creates, deterministic UUIDv8 for what Paigares creates on
//! its own, both rendered as 26 characters of Crockford base32.
//!
//! UUIDv7 puts a 48-bit millisecond timestamp first and 74 random bits after it, so ids sort by
//! creation time, as bytes and as text (the alphabet is in ASCII order). No device numbers and no
//! counters are involved, which removes the 0.3 limit of 1,023 devices and the bug where two
//! windows reused stroke ids.

use core::fmt;
use core::str::FromStr;

/// Crockford base32 digits in value order (no I, L, O, U).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Length of the text form: 26 digits of 5 bits hold 130 bits, the first digit only 3.
pub const TEXT_LEN: usize = 26;

const STRICT: [u8; 256] = decode_table(false);
const LENIENT: [u8; 256] = decode_table(true);

const fn decode_table(lenient: bool) -> [u8; 256] {
    let mut table = [0xff; 256];
    let mut i = 0;
    while i < 32 {
        table[ALPHABET[i] as usize] = i as u8;
        if lenient {
            table[ALPHABET[i].to_ascii_lowercase() as usize] = i as u8;
        }
        i += 1;
    }
    if lenient {
        // Crockford's decoding rules: O reads as 0, I and L as 1.
        table[b'O' as usize] = 0;
        table[b'o' as usize] = 0;
        table[b'I' as usize] = 1;
        table[b'i' as usize] = 1;
        table[b'L' as usize] = 1;
        table[b'l' as usize] = 1;
    }
    table
}

const TS_SHIFT: u32 = 80;
const TS_MASK: u64 = (1 << 48) - 1;
const RAND_B_BITS: u32 = 62;
const RAND_B_MASK: u128 = (1 << RAND_B_BITS) - 1;
const RAND_BITS: u32 = 74;
const RAND_MASK: u128 = (1 << RAND_BITS) - 1;

/// A 128-bit id (UUID layout). The text form is 26 characters of Crockford base32.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "string"))]
pub struct Id([u8; 16]);

impl Id {
    /// The all-zero id.
    pub const NIL: Id = Id([0; 16]);

    /// An id from its 16 bytes (big-endian, as in a UUID).
    pub const fn from_bytes(bytes: [u8; 16]) -> Id {
        Id(bytes)
    }

    /// The 16 bytes.
    pub const fn to_bytes(self) -> [u8; 16] {
        self.0
    }

    /// The 16 bytes, borrowed.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// The id as a number; ids compare like these numbers.
    pub const fn to_u128(self) -> u128 {
        u128::from_be_bytes(self.0)
    }

    /// An id from a number.
    pub const fn from_u128(v: u128) -> Id {
        Id(v.to_be_bytes())
    }

    /// The UUID version (7 for created ids, 8 for derived ones).
    pub const fn version(self) -> u8 {
        self.0[6] >> 4
    }

    /// A UUIDv7 from a Unix time in ms (the low 48 bits are used) and 10 random bytes (the low
    /// 74 bits are used). Use [`IdGenerator`] to get ids that rise within a session.
    pub const fn v7(unix_ms: u64, random: [u8; 10]) -> Id {
        let mut wide = [0u8; 16];
        let mut i = 0;
        while i < 10 {
            wide[6 + i] = random[i];
            i += 1;
        }
        let rand = u128::from_be_bytes(wide) & RAND_MASK;
        Id::from_u128(assemble_v7(unix_ms, rand))
    }

    /// The creation time in ms since the Unix epoch, for a UUIDv7.
    pub const fn v7_unix_ms(self) -> Option<u64> {
        if self.version() == 7 {
            Some((self.to_u128() >> TS_SHIFT) as u64)
        } else {
            None
        }
    }

    /// A UUIDv8 from 16 bytes of hash output: sets the version and variant bits.
    pub const fn v8(mut bytes: [u8; 16]) -> Id {
        bytes[6] = (bytes[6] & 0x0f) | 0x80;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Id(bytes)
    }

    /// A deterministic UUIDv8: BLAKE3 in key-derivation mode with `context` (a fixed string
    /// unique to the purpose, for example `"paigares v1 slot section"`) over the parts, each
    /// prefixed with its length. Every machine derives the same id from the same parts, so two
    /// devices that create the same thing offline end up with one object.
    pub fn derive(context: &str, parts: &[&[u8]]) -> Id {
        let mut hasher = blake3::Hasher::new_derive_key(context);
        for part in parts {
            hasher.update(&(part.len() as u64).to_le_bytes());
            hasher.update(part);
        }
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
        Id::v8(bytes)
    }

    /// The 26-character text form, as ASCII bytes.
    pub const fn to_text(self) -> [u8; TEXT_LEN] {
        let mut v = self.to_u128();
        let mut out = [b'0'; TEXT_LEN];
        let mut i = TEXT_LEN;
        while i > 0 {
            i -= 1;
            out[i] = ALPHABET[(v & 31) as usize];
            v >>= 5;
        }
        out
    }

    /// Parses the canonical text form: exactly 26 upper-case Crockford digits, the first one at
    /// most 7. Every id has exactly one canonical text, so ids work as map keys.
    pub fn parse(text: &str) -> Result<Id, IdParseError> {
        decode(text.as_bytes(), &STRICT)
    }

    /// Parses text typed or pasted by a person: lower case is accepted, and O, I and L read as
    /// 0, 1 and 1.
    pub fn parse_lenient(text: &str) -> Result<Id, IdParseError> {
        decode(text.trim().as_bytes(), &LENIENT)
    }
}

const fn assemble_v7(unix_ms: u64, rand: u128) -> u128 {
    let ts = (unix_ms & TS_MASK) as u128;
    let rand_a = (rand >> RAND_B_BITS) & 0xfff;
    let rand_b = rand & RAND_B_MASK;
    (ts << TS_SHIFT) | (0x7 << 76) | (rand_a << 64) | (0b10 << 62) | rand_b
}

fn decode(text: &[u8], table: &[u8; 256]) -> Result<Id, IdParseError> {
    if text.len() != TEXT_LEN {
        return Err(IdParseError::Length(text.len()));
    }
    let mut v = 0u128;
    for (index, &c) in text.iter().enumerate() {
        let digit = table[usize::from(c)];
        if digit == 0xff {
            return Err(IdParseError::Character { index });
        }
        if index == 0 && digit > 7 {
            return Err(IdParseError::Overflow);
        }
        v = (v << 5) | u128::from(digit);
    }
    Ok(Id::from_u128(v))
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = self.to_text();
        // The alphabet is ASCII, so this cannot fail.
        f.write_str(core::str::from_utf8(&text).map_err(|_| fmt::Error)?)
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({self})")
    }
}

impl FromStr for Id {
    type Err = IdParseError;

    fn from_str(s: &str) -> Result<Id, IdParseError> {
        Id::parse(s)
    }
}

impl serde::Serialize for Id {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            s.collect_str(self)
        } else {
            s.serialize_bytes(&self.0)
        }
    }
}

impl<'de> serde::Deserialize<'de> for Id {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Id, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = Id;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an id: 26 Crockford base32 characters or 16 bytes")
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Id, E> {
                Id::parse(v).map_err(E::custom)
            }

            fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Id, E> {
                <[u8; 16]>::try_from(v)
                    .map(Id)
                    .map_err(|_| E::invalid_length(v.len(), &self))
            }
        }
        if d.is_human_readable() {
            d.deserialize_str(Visitor)
        } else {
            d.deserialize_bytes(Visitor)
        }
    }
}

/// Why a text is not an id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdParseError {
    /// The text is not 26 characters long.
    Length(usize),
    /// The character at `index` is not a Crockford base32 digit (in canonical form: not an
    /// upper-case one).
    Character {
        /// Position of the character.
        index: usize,
    },
    /// The first digit is above 7, so the value does not fit in 128 bits.
    Overflow,
}

impl fmt::Display for IdParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdParseError::Length(n) => write!(f, "an id has 26 characters, not {n}"),
            IdParseError::Character { index } => {
                write!(f, "character {index} is not a base32 digit")
            }
            IdParseError::Overflow => f.write_str("the first character of an id is 0 to 7"),
        }
    }
}

impl std::error::Error for IdParseError {}

/// Hands out UUIDv7 ids that rise strictly within one session, even when several ids fall into
/// the same millisecond or the clock steps back: then the 74-bit random part of the previous id
/// is counted up by one (RFC 9562 §6.2, method 2), carrying into the timestamp if it overflows.
///
/// The caller passes the clock and the randomness, so this works the same on every platform,
/// including wasm32, and in tests.
#[derive(Clone, Debug, Default)]
pub struct IdGenerator {
    last: u128,
}

impl IdGenerator {
    /// A generator that has not handed out an id yet.
    pub const fn new() -> IdGenerator {
        IdGenerator { last: 0 }
    }

    /// The next id for the given Unix time in ms and 10 random bytes.
    pub fn next(&mut self, unix_ms: u64, random: [u8; 10]) -> Id {
        let candidate = Id::v7(unix_ms, random).to_u128();
        let id = if candidate > self.last {
            candidate
        } else {
            let ts = (self.last >> TS_SHIFT) as u64;
            let rand_a = (self.last >> 64) & 0xfff;
            let rand = (rand_a << RAND_B_BITS) | (self.last & RAND_B_MASK);
            if rand == RAND_MASK {
                assemble_v7(ts + 1, 0)
            } else {
                assemble_v7(ts, rand + 1)
            }
        };
        self.last = id;
        Id::from_u128(id)
    }
}

macro_rules! typed_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default,
            serde::Serialize, serde::Deserialize,
        )]
        #[serde(transparent)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "string"))]
        pub struct $name(pub Id);

        impl $name {
            /// The underlying id.
            pub const fn id(self) -> Id {
                self.0
            }
        }

        impl From<Id> for $name {
            fn from(id: Id) -> $name {
                $name(id)
            }
        }

        impl From<$name> for Id {
            fn from(id: $name) -> Id {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "({})"), self.0)
            }
        }

        impl FromStr for $name {
            type Err = IdParseError;

            fn from_str(s: &str) -> Result<$name, IdParseError> {
                Id::parse(s).map($name)
            }
        }
    };
}

typed_id!(
    /// A Loro document: a library, notebook (course), page or private document.
    DocId
);
typed_id!(
    /// A stroke, the key in a page's `ink` map.
    StrokeId
);
typed_id!(
    /// An item on a page (photo, text box, code box, shape, template, link) or in a tray.
    ItemId
);
typed_id!(
    /// A section of a course: lecture, tutorial, exercise sheet or exam.
    SectionId
);
typed_id!(
    /// A flash card: hash(course, anchor) once accepted.
    CardId
);
typed_id!(
    /// A private mark (★ ? ☐).
    MarkId
);
typed_id!(
    /// A correction of a reading or a block.
    CorrectionId
);
typed_id!(
    /// One review of a card (append-only).
    ReviewId
);
typed_id!(
    /// A person with an account on a home server.
    UserId
);
typed_id!(
    /// A running export (`export.run`), valid in this process until it ends.
    JobId
);
typed_id!(
    /// A paired device.
    DeviceId
);
typed_id!(
    /// An editing session: one app window or browser tab, with its own Loro peer and undo
    /// journal. Created by the core in `session.open`, never stored.
    SessionId
);

#[cfg(test)]
mod tests {
    use super::*;

    fn rand(seed: u8) -> [u8; 10] {
        core::array::from_fn(|i| seed.wrapping_mul(31).wrapping_add(i as u8 * 7))
    }

    #[test]
    fn v7_layout() {
        let id = Id::v7(0x0123_4567_89ab, [0xff; 10]);
        assert_eq!(id.version(), 7);
        assert_eq!(id.as_bytes()[8] >> 6, 0b10, "RFC 9562 variant");
        assert_eq!(id.v7_unix_ms(), Some(0x0123_4567_89ab));
        assert_eq!(&id.as_bytes()[..6], &[0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
    }

    #[test]
    fn text_is_26_crockford_characters() {
        let id = Id::v7(1_797_400_000_000, rand(3));
        let text = id.to_string();
        assert_eq!(text.len(), 26);
        assert!(text.bytes().all(|c| ALPHABET.contains(&c)));
        assert!(text.as_bytes()[0] <= b'7');
        assert_eq!(text.parse::<Id>(), Ok(id));
        assert_eq!(Id::NIL.to_string(), "00000000000000000000000000");
        assert_eq!(
            Id::from_u128(u128::MAX).to_string(),
            "7ZZZZZZZZZZZZZZZZZZZZZZZZZ"
        );
    }

    #[test]
    fn known_value() {
        // Reference value computed independently (5-bit groups from the most significant end).
        let id = Id::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
        assert_eq!(id.to_string(), "014D2PF2DBSQQG28T5CY4TQKFF");
        assert_eq!(Id::parse("014D2PF2DBSQQG28T5CY4TQKFF"), Ok(id));
    }

    #[test]
    fn strict_parse_rejects_non_canonical_text() {
        let id = Id::v7(1_797_400_000_000, rand(9));
        let text = id.to_string();
        let lower = text.to_lowercase();
        match text.bytes().position(|c| c.is_ascii_alphabetic()) {
            Some(index) => assert_eq!(Id::parse(&lower), Err(IdParseError::Character { index })),
            None => assert_eq!(Id::parse(&lower), Ok(id)),
        }
        assert_eq!(Id::parse(&text[1..]), Err(IdParseError::Length(25)));
        assert_eq!(
            Id::parse("80000000000000000000000000"),
            Err(IdParseError::Overflow)
        );
        assert_eq!(
            Id::parse("0000000000000000000000000U"),
            Err(IdParseError::Character { index: 25 })
        );
        assert_eq!(Id::parse_lenient(&text.to_lowercase()), Ok(id));
        assert_eq!(
            Id::parse_lenient("oooooooooooooooooooooooool"),
            Ok(Id::from_u128(1))
        );
    }

    #[test]
    fn text_order_equals_byte_order() {
        let mut ids: Vec<Id> = (0..200u32)
            .map(|i| {
                let ms = 1_797_400_000_000 + u64::from(i % 7) * 1000;
                Id::v7(ms, rand(i as u8))
            })
            .collect();
        let mut by_text = ids.clone();
        ids.sort();
        by_text.sort_by_key(|id| id.to_string());
        assert_eq!(ids, by_text);
    }

    #[test]
    fn generator_rises_within_a_millisecond_and_across_clock_steps() {
        let mut generator = IdGenerator::new();
        let mut last = Id::NIL;
        // Same millisecond with random bytes that would sort backwards, then a clock step back.
        let times = [5_000u64, 5_000, 5_000, 4_000, 4_000, 5_000, 6_000];
        for (i, ms) in times.into_iter().enumerate() {
            let id = generator.next(ms, [0xff - i as u8; 10]);
            assert!(id > last, "{id:?} after {last:?}");
            assert_eq!(id.version(), 7);
            last = id;
        }
        assert_eq!(last.v7_unix_ms(), Some(6_000));
    }

    #[test]
    fn generator_carries_into_the_timestamp() {
        let mut generator = IdGenerator::new();
        let first = generator.next(10, [0xff; 10]);
        let second = generator.next(10, [0; 10]);
        assert!(second > first);
        assert_eq!(second.v7_unix_ms(), Some(11));
    }

    #[test]
    fn derived_ids_are_stable_and_separated() {
        let a = Id::derive("paigares test", &[b"course", b"2026-12-15"]);
        assert_eq!(a, Id::derive("paigares test", &[b"course", b"2026-12-15"]));
        assert_eq!(a.version(), 8);
        assert_eq!(a.as_bytes()[8] >> 6, 0b10);
        assert_ne!(a, Id::derive("paigares test", &[b"course2", b"026-12-15"]));
        assert_ne!(a, Id::derive("paigares other", &[b"course", b"2026-12-15"]));
    }

    #[test]
    fn serde_text_and_typed_ids() {
        let id = DocId(Id::v7(1_797_400_000_000, rand(1)));
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{id}\""));
        assert_eq!(serde_json::from_str::<DocId>(&json).unwrap(), id);
        assert!(serde_json::from_str::<DocId>("\"not an id\"").is_err());
        assert_eq!(format!("{id:?}"), format!("DocId({id})"));
    }
}
