//! The binary encoding of [`Frame`]s on the WebSocket.
//!
//! A frame is one tag byte and its fields in order: integers as unsigned LEB128, byte strings
//! and text as a LEB128 length and the bytes, ids as their 16 bytes, an option as `0` or `1`
//! and the value, a role or reading route as one byte, an error code as its wire name. The
//! decoder rejects anything else: an unknown tag, a length beyond the end, an integer that
//! does not fit, text that is not UTF-8, and bytes after the last field. Nothing here
//! allocates more than the input holds.

use paigares_model::{DeviceId, DocId, ErrorCode, Id, ReadingRoute, Role, UserId};

use crate::frame::{Frame, Hello, Welcome};

/// Why bytes are no frame.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    /// The bytes end inside a field.
    #[error("the frame ends early")]
    Truncated,
    /// The first byte names no frame.
    #[error("unknown frame tag {0}")]
    UnknownTag(u8),
    /// An integer is longer than ten bytes or larger than its field.
    #[error("an integer does not fit")]
    Overflow,
    /// Text is not UTF-8.
    #[error("text is not UTF-8")]
    Utf8,
    /// A field holds a value it may not have.
    #[error("bad value in {0}")]
    Value(&'static str),
    /// Bytes follow the last field.
    #[error("{0} bytes after the frame")]
    Trailing(usize),
}

mod tag {
    pub const HELLO: u8 = 1;
    pub const WELCOME: u8 = 2;
    pub const CHANGES: u8 = 3;
    pub const DOC_CHANGED: u8 = 4;
    pub const CHANGES_DONE: u8 = 5;
    pub const JOIN: u8 = 6;
    pub const JOINED: u8 = 7;
    pub const WANT: u8 = 8;
    pub const UPDATE: u8 = 9;
    pub const ACK: u8 = 10;
    pub const EPHEMERAL: u8 = 11;
    pub const CLAIM: u8 = 12;
    pub const PING: u8 = 13;
    pub const PONG: u8 = 14;
    pub const SLOW_DOWN: u8 = 15;
    pub const ROLE_CHANGED: u8 = 16;
    pub const REVOKED: u8 = 17;
    pub const ERROR: u8 = 18;
}

struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn uint(&mut self, mut v: u64) {
        loop {
            let byte = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.0.push(byte);
                return;
            }
            self.0.push(byte | 0x80);
        }
    }

    fn bytes(&mut self, b: &[u8]) {
        self.uint(b.len() as u64);
        self.0.extend_from_slice(b);
    }

    fn text(&mut self, s: &str) {
        self.bytes(s.as_bytes());
    }

    fn id(&mut self, id: Id) {
        self.0.extend_from_slice(id.as_bytes());
    }

    fn bool(&mut self, b: bool) {
        self.u8(u8::from(b));
    }
}

struct In<'a> {
    rest: &'a [u8],
}

impl<'a> In<'a> {
    fn u8(&mut self) -> Result<u8, WireError> {
        let (&first, rest) = self.rest.split_first().ok_or(WireError::Truncated)?;
        self.rest = rest;
        Ok(first)
    }

    fn uint(&mut self) -> Result<u64, WireError> {
        let mut value = 0u64;
        for i in 0..10 {
            let byte = self.u8()?;
            let bits = u64::from(byte & 0x7f);
            if i == 9 && bits > 1 {
                return Err(WireError::Overflow);
            }
            value |= bits << (7 * i);
            if byte & 0x80 == 0 {
                // The shortest form only: a trailing zero byte would give two encodings.
                if i > 0 && byte == 0 {
                    return Err(WireError::Overflow);
                }
                return Ok(value);
            }
        }
        Err(WireError::Overflow)
    }

    fn u32(&mut self) -> Result<u32, WireError> {
        u32::try_from(self.uint()?).map_err(|_| WireError::Overflow)
    }

    fn u16(&mut self) -> Result<u16, WireError> {
        u16::try_from(self.uint()?).map_err(|_| WireError::Overflow)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        if n > self.rest.len() {
            return Err(WireError::Truncated);
        }
        let (head, rest) = self.rest.split_at(n);
        self.rest = rest;
        Ok(head)
    }

    fn bytes(&mut self) -> Result<Vec<u8>, WireError> {
        let n = usize::try_from(self.uint()?).map_err(|_| WireError::Overflow)?;
        Ok(self.take(n)?.to_vec())
    }

    fn text(&mut self) -> Result<String, WireError> {
        String::from_utf8(self.bytes()?).map_err(|_| WireError::Utf8)
    }

    fn id(&mut self) -> Result<Id, WireError> {
        let raw: [u8; 16] = self
            .take(16)?
            .try_into()
            .map_err(|_| WireError::Truncated)?;
        Ok(Id::from_bytes(raw))
    }

    fn bool(&mut self) -> Result<bool, WireError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(WireError::Value("bool")),
        }
    }
}

const fn role_code(role: Role) -> u8 {
    match role {
        Role::Owner => 0,
        Role::Editor => 1,
        Role::Viewer => 2,
    }
}

fn role_of(code: u8) -> Result<Role, WireError> {
    match code {
        0 => Ok(Role::Owner),
        1 => Ok(Role::Editor),
        2 => Ok(Role::Viewer),
        _ => Err(WireError::Value("role")),
    }
}

const fn route_code(route: ReadingRoute) -> u8 {
    match route {
        ReadingRoute::Auto => 0,
        ReadingRoute::Device => 1,
        ReadingRoute::Server => 2,
        ReadingRoute::Off => 3,
    }
}

fn route_of(code: u8) -> Result<ReadingRoute, WireError> {
    match code {
        0 => Ok(ReadingRoute::Auto),
        1 => Ok(ReadingRoute::Device),
        2 => Ok(ReadingRoute::Server),
        3 => Ok(ReadingRoute::Off),
        _ => Err(WireError::Value("routing")),
    }
}

fn code_of(name: &str) -> Result<ErrorCode, WireError> {
    // A code from a newer server becomes `Unknown` (`serde(other)`), as in JSON.
    serde_json::from_value(serde_json::Value::String(name.to_owned()))
        .map_err(|_| WireError::Value("code"))
}

impl Frame {
    /// The frame's bytes on the wire.
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out(Vec::with_capacity(32));
        match self {
            Frame::Hello(h) => {
                o.u8(tag::HELLO);
                o.uint(u64::from(h.protocol));
                o.text(&h.app);
                o.text(&h.platform);
                o.uint(h.main_peer);
                o.u8(route_code(h.routing));
                o.uint(h.caps_digest);
            }
            Frame::Welcome(w) => {
                o.u8(tag::WELCOME);
                o.uint(u64::from(w.protocol));
                o.text(&w.server);
                o.text(&w.min_client);
                o.id(w.user.0);
                o.id(w.device.0);
                o.uint(w.hub_seq);
                o.uint(w.epoch);
                o.uint(w.now_ms);
            }
            Frame::Changes { since, ask } => {
                o.u8(tag::CHANGES);
                o.uint(*since);
                o.uint(u64::from(*ask));
            }
            Frame::DocChanged { doc, hub_seq, ask } => {
                o.u8(tag::DOC_CHANGED);
                o.id(doc.0);
                o.uint(*hub_seq);
                o.uint(u64::from(*ask));
            }
            Frame::ChangesDone {
                ask,
                hub_seq,
                more,
                count,
            } => {
                o.u8(tag::CHANGES_DONE);
                o.uint(u64::from(*ask));
                o.uint(*hub_seq);
                o.bool(*more);
                o.uint(u64::from(*count));
            }
            Frame::Join { doc, vv } => {
                o.u8(tag::JOIN);
                o.id(doc.0);
                o.bytes(vv);
            }
            Frame::Joined { doc, role, vv } => {
                o.u8(tag::JOINED);
                o.id(doc.0);
                o.u8(role_code(*role));
                o.bytes(vv);
            }
            Frame::Want { doc, vv } => {
                o.u8(tag::WANT);
                o.id(doc.0);
                o.bytes(vv);
            }
            Frame::Update {
                doc,
                batch,
                part,
                parts,
                bytes,
            } => {
                o.u8(tag::UPDATE);
                o.id(doc.0);
                o.uint(*batch);
                o.uint(u64::from(*part));
                o.uint(u64::from(*parts));
                o.bytes(bytes);
            }
            Frame::Ack { doc, batch } => {
                o.u8(tag::ACK);
                o.id(doc.0);
                o.uint(*batch);
            }
            Frame::Ephemeral { doc, bytes } => {
                o.u8(tag::EPHEMERAL);
                o.id(doc.0);
                o.bytes(bytes);
            }
            Frame::Claim { region, model } => {
                o.u8(tag::CLAIM);
                o.text(region);
                o.text(model);
            }
            Frame::Ping { t0 } => {
                o.u8(tag::PING);
                o.uint(*t0);
            }
            Frame::Pong {
                t0,
                ts,
                hub_seq,
                epoch,
            } => {
                o.u8(tag::PONG);
                o.uint(*t0);
                o.uint(*ts);
                o.uint(*hub_seq);
                o.uint(*epoch);
            }
            Frame::SlowDown {
                retry_after_ms,
                doc,
                batch,
            } => {
                o.u8(tag::SLOW_DOWN);
                o.uint(u64::from(*retry_after_ms));
                match doc {
                    Some(d) => {
                        o.u8(1);
                        o.id(d.0);
                    }
                    None => o.u8(0),
                }
                o.uint(*batch);
            }
            Frame::RoleChanged { doc, role } => {
                o.u8(tag::ROLE_CHANGED);
                o.id(doc.0);
                match role {
                    Some(r) => {
                        o.u8(1);
                        o.u8(role_code(*r));
                    }
                    None => o.u8(0),
                }
            }
            Frame::Revoked => o.u8(tag::REVOKED),
            Frame::Error { doc, code, reason } => {
                o.u8(tag::ERROR);
                match doc {
                    Some(d) => {
                        o.u8(1);
                        o.id(d.0);
                    }
                    None => o.u8(0),
                }
                o.text(code.as_str());
                match reason {
                    Some(r) => {
                        o.u8(1);
                        o.text(r);
                    }
                    None => o.u8(0),
                }
            }
        }
        o.0
    }

    /// Reads a frame; see the module documentation for what is rejected.
    pub fn decode(bytes: &[u8]) -> Result<Frame, WireError> {
        let mut i = In { rest: bytes };
        let doc = |i: &mut In<'_>| i.id().map(DocId);
        let frame = match i.u8()? {
            tag::HELLO => Frame::Hello(Hello {
                protocol: i.u16()?,
                app: i.text()?,
                platform: i.text()?,
                main_peer: i.uint()?,
                routing: route_of(i.u8()?)?,
                caps_digest: i.uint()?,
            }),
            tag::WELCOME => Frame::Welcome(Welcome {
                protocol: i.u16()?,
                server: i.text()?,
                min_client: i.text()?,
                user: UserId(i.id()?),
                device: DeviceId(i.id()?),
                hub_seq: i.uint()?,
                epoch: i.uint()?,
                now_ms: i.uint()?,
            }),
            tag::CHANGES => Frame::Changes {
                since: i.uint()?,
                ask: i.u32()?,
            },
            tag::DOC_CHANGED => Frame::DocChanged {
                doc: doc(&mut i)?,
                hub_seq: i.uint()?,
                ask: i.u32()?,
            },
            tag::CHANGES_DONE => Frame::ChangesDone {
                ask: i.u32()?,
                hub_seq: i.uint()?,
                more: i.bool()?,
                count: i.u32()?,
            },
            tag::JOIN => Frame::Join {
                doc: doc(&mut i)?,
                vv: i.bytes()?,
            },
            tag::JOINED => Frame::Joined {
                doc: doc(&mut i)?,
                role: role_of(i.u8()?)?,
                vv: i.bytes()?,
            },
            tag::WANT => Frame::Want {
                doc: doc(&mut i)?,
                vv: i.bytes()?,
            },
            tag::UPDATE => {
                let doc = doc(&mut i)?;
                let batch = i.uint()?;
                let part = i.u32()?;
                let parts = i.u32()?;
                if parts == 0 || part >= parts {
                    return Err(WireError::Value("part"));
                }
                Frame::Update {
                    doc,
                    batch,
                    part,
                    parts,
                    bytes: i.bytes()?,
                }
            }
            tag::ACK => Frame::Ack {
                doc: doc(&mut i)?,
                batch: i.uint()?,
            },
            tag::EPHEMERAL => Frame::Ephemeral {
                doc: doc(&mut i)?,
                bytes: i.bytes()?,
            },
            tag::CLAIM => Frame::Claim {
                region: i.text()?,
                model: i.text()?,
            },
            tag::PING => Frame::Ping { t0: i.uint()? },
            tag::PONG => Frame::Pong {
                t0: i.uint()?,
                ts: i.uint()?,
                hub_seq: i.uint()?,
                epoch: i.uint()?,
            },
            tag::SLOW_DOWN => Frame::SlowDown {
                retry_after_ms: i.u32()?,
                doc: match i.u8()? {
                    0 => None,
                    1 => Some(doc(&mut i)?),
                    _ => return Err(WireError::Value("option")),
                },
                batch: i.uint()?,
            },
            tag::ROLE_CHANGED => Frame::RoleChanged {
                doc: doc(&mut i)?,
                role: match i.u8()? {
                    0 => None,
                    1 => Some(role_of(i.u8()?)?),
                    _ => return Err(WireError::Value("option")),
                },
            },
            tag::REVOKED => Frame::Revoked,
            tag::ERROR => {
                let doc = match i.u8()? {
                    0 => None,
                    1 => Some(doc(&mut i)?),
                    _ => return Err(WireError::Value("option")),
                };
                let code = code_of(&i.text()?)?;
                let reason = match i.u8()? {
                    0 => None,
                    1 => Some(i.text()?),
                    _ => return Err(WireError::Value("option")),
                };
                Frame::Error { doc, code, reason }
            }
            other => return Err(WireError::UnknownTag(other)),
        };
        if !i.rest.is_empty() {
            return Err(WireError::Trailing(i.rest.len()));
        }
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(n: u8) -> DocId {
        DocId(Id::v7(1_797_400_000_000 + u64::from(n), [n; 10]))
    }

    fn all() -> Vec<Frame> {
        vec![
            Frame::Hello(Hello {
                protocol: 1,
                app: "0.4.0-alpha.0".into(),
                platform: "linux".into(),
                main_peer: u64::MAX >> 1,
                routing: ReadingRoute::Server,
                caps_digest: 77,
            }),
            Frame::Welcome(Welcome {
                protocol: 1,
                server: "0.4.0".into(),
                min_client: "0.4.0-alpha.0".into(),
                user: UserId(Id::from_u128(5)),
                device: DeviceId(Id::from_u128(6)),
                hub_seq: 1 << 40,
                epoch: u64::MAX,
                now_ms: 1_797_400_000_000,
            }),
            Frame::Changes { since: 0, ask: 1 },
            Frame::DocChanged {
                doc: doc(1),
                hub_seq: 300,
                ask: 1,
            },
            Frame::DocChanged {
                doc: doc(1),
                hub_seq: 301,
                ask: 0,
            },
            Frame::ChangesDone {
                ask: u32::MAX,
                hub_seq: 300,
                more: true,
                count: 1,
            },
            Frame::Join {
                doc: doc(2),
                vv: vec![],
            },
            Frame::Joined {
                doc: doc(2),
                role: Role::Viewer,
                vv: vec![1, 2, 3],
            },
            Frame::Want {
                doc: doc(3),
                vv: vec![9; 40],
            },
            Frame::Update {
                doc: doc(4),
                batch: 12,
                part: 2,
                parts: 3,
                bytes: vec![0xab; 1000],
            },
            Frame::Ack {
                doc: doc(4),
                batch: 12,
            },
            Frame::Ephemeral {
                doc: doc(5),
                bytes: vec![1],
            },
            Frame::Claim {
                region: "ab12".into(),
                model: "qwen3-vl-2b".into(),
            },
            Frame::Ping { t0: 5 },
            Frame::Pong {
                t0: 5,
                ts: 9,
                hub_seq: 4,
                epoch: 3,
            },
            Frame::SlowDown {
                retry_after_ms: 1_000,
                doc: Some(doc(8)),
                batch: 12,
            },
            Frame::SlowDown {
                retry_after_ms: 1,
                doc: None,
                batch: 0,
            },
            Frame::RoleChanged {
                doc: doc(6),
                role: Some(Role::Editor),
            },
            Frame::RoleChanged {
                doc: doc(6),
                role: None,
            },
            Frame::Revoked,
            Frame::Error {
                doc: Some(doc(7)),
                code: ErrorCode::Rejected,
                reason: Some("ink value does not decode".into()),
            },
            Frame::Error {
                doc: None,
                code: ErrorCode::UpgradeRequired,
                reason: None,
            },
        ]
    }

    #[test]
    fn every_frame_round_trips() {
        for frame in all() {
            let bytes = frame.encode();
            assert_eq!(Frame::decode(&bytes), Ok(frame.clone()), "{}", frame.name());
            // Every proper prefix is rejected, and so is one byte more.
            for cut in 0..bytes.len() {
                assert!(
                    Frame::decode(&bytes[..cut]).is_err(),
                    "{} cut at {cut}",
                    frame.name()
                );
            }
            let mut longer = bytes.clone();
            longer.push(0);
            assert_eq!(Frame::decode(&longer), Err(WireError::Trailing(1)));
        }
    }

    #[test]
    fn bad_values_are_rejected() {
        assert_eq!(Frame::decode(&[0]), Err(WireError::UnknownTag(0)));
        assert_eq!(Frame::decode(&[99]), Err(WireError::UnknownTag(99)));
        // A part beyond the count, and a batch of no parts.
        let mut update = vec![tag::UPDATE];
        update.extend_from_slice(doc(1).0.as_bytes());
        for bad in [[1u8, 3, 3], [1, 0, 0]] {
            let mut b = update.clone();
            b.extend_from_slice(&bad);
            b.push(0);
            assert_eq!(Frame::decode(&b), Err(WireError::Value("part")));
        }
        // Integers: too long, too large, not in the shortest form.
        assert_eq!(
            Frame::decode(&[
                tag::CHANGES,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0xff,
                0x7f
            ]),
            Err(WireError::Overflow)
        );
        assert_eq!(
            Frame::decode(&[tag::CHANGES, 0x80, 0x00]),
            Err(WireError::Overflow)
        );
        assert_eq!(
            Frame::decode(&[tag::SLOW_DOWN, 0x80, 0x80, 0x80, 0x80, 0x10]),
            Err(WireError::Overflow)
        );
        // Text that is not UTF-8.
        assert_eq!(
            Frame::decode(&[tag::CLAIM, 1, 0xff, 0]),
            Err(WireError::Utf8)
        );
        // A length beyond the end.
        assert_eq!(
            Frame::decode(&[tag::CLAIM, 5, b'a']),
            Err(WireError::Truncated)
        );
        // An unknown error code from a newer server still decodes.
        let mut e = vec![tag::ERROR, 0];
        e.push(4);
        e.extend_from_slice(b"gone");
        e.push(0);
        assert!(matches!(
            Frame::decode(&e),
            Ok(Frame::Error {
                code: ErrorCode::Unknown,
                ..
            })
        ));
    }

    #[test]
    fn the_largest_update_part_fits_a_frame() {
        let frame = Frame::Update {
            doc: doc(1),
            batch: u64::MAX,
            part: u32::MAX - 1,
            parts: u32::MAX,
            bytes: vec![0; crate::MAX_PART_BYTES],
        };
        assert!(frame.encode().len() <= crate::MAX_FRAME_BYTES);
    }
}
