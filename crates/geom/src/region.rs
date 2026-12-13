//! The region input hash. A reading is stored under `"<region hash hex>/<model id>"`, so equal
//! regions on any machine give equal keys and two devices never read the same line twice.
//!
//! Hash = BLAKE3("pg-region-v1" ‖ kind u8 ‖ lang u8 ‖ crop policy u16 LE ‖ member count u32 LE ‖
//! for each member sorted by stroke id: id[16] ‖ has xf u8 (0 or 1) ‖ xf[25, only if 1] ‖
//! tool u8), truncated to 128 bits.
//!
//! The count and the presence byte make the input self-delimiting: architecture §4.5 wrote
//! `xf[25 or 0]` without a marker, so different member lists could feed BLAKE3 the same bytes
//! (17 members with a transform and 42 without have the same length). Readings are synced under
//! this key, so the layout is fixed from the first stored reading on; a change needs a new
//! domain string and a migration.

use core::fmt;

use paigares_ink::Tool;
use paigares_model::StrokeId;

/// What kind of crop a region is read as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RegionKind {
    /// A line of text.
    Line = 0,
    /// A formula.
    Math = 1,
    /// A label inside a diagram.
    Label = 2,
    /// A line or block of code.
    Code = 3,
}

/// The language a region is read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Lang {
    /// German.
    De = 0,
    /// English.
    En = 1,
    /// German and English mixed.
    DeEn = 2,
}

/// One stroke of a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionMember<'a> {
    /// The stroke id.
    pub id: StrokeId,
    /// The lasso transform from `ink_xf` (version byte and six f32), if the stroke has one.
    pub xf: Option<&'a [u8; 25]>,
    /// The stroke's current tool (after `ink_style`).
    pub tool: Tool,
}

/// A region input hash: BLAKE3 truncated to 128 bits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionHash(pub [u8; 16]);

impl fmt::Display for RegionHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for RegionHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RegionHash({self})")
    }
}

/// The domain string at the start of every region hash input.
pub const DOMAIN: &[u8] = b"pg-region-v1";

/// The input hash of a region. The member order does not matter.
pub fn region_hash(
    kind: RegionKind,
    lang: Lang,
    crop_policy: u16,
    members: &[RegionMember<'_>],
) -> RegionHash {
    let input = region_hash_input(kind, lang, crop_policy, members);
    let mut out = [0u8; 16];
    out.copy_from_slice(&blake3::hash(&input).as_bytes()[..16]);
    RegionHash(out)
}

/// The exact bytes [`region_hash`] hashes, members sorted by stroke id.
pub fn region_hash_input(
    kind: RegionKind,
    lang: Lang,
    crop_policy: u16,
    members: &[RegionMember<'_>],
) -> Vec<u8> {
    let mut sorted: Vec<&RegionMember<'_>> = members.iter().collect();
    sorted.sort_by_key(|m| m.id);
    let count = u32::try_from(sorted.len()).unwrap_or(u32::MAX);
    let mut input = Vec::with_capacity(DOMAIN.len() + 8 + sorted.len() * 43);
    input.extend_from_slice(DOMAIN);
    input.extend_from_slice(&[kind as u8, lang as u8]);
    input.extend_from_slice(&crop_policy.to_le_bytes());
    input.extend_from_slice(&count.to_le_bytes());
    for m in sorted {
        input.extend_from_slice(m.id.0.as_bytes());
        match m.xf {
            Some(xf) => {
                input.push(1);
                input.extend_from_slice(xf);
            }
            None => input.push(0),
        }
        input.push(m.tool.code());
    }
    input
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::Id;

    fn member(n: u64, xf: Option<&[u8; 25]>) -> RegionMember<'_> {
        RegionMember {
            id: StrokeId(Id::v7(1_797_400_000_000 + n, [n as u8; 10])),
            xf,
            tool: Tool::Fountain,
        }
    }

    #[test]
    fn order_of_members_does_not_matter() {
        let a = [member(1, None), member(2, None), member(3, None)];
        let b = [member(3, None), member(1, None), member(2, None)];
        let ha = region_hash(RegionKind::Line, Lang::De, 1, &a);
        assert_eq!(ha, region_hash(RegionKind::Line, Lang::De, 1, &b));
        assert_eq!(ha.to_string().len(), 32);
    }

    #[test]
    fn every_input_changes_the_hash() {
        let xf = [1u8; 25];
        let base = [member(1, None), member(2, None)];
        let h = region_hash(RegionKind::Line, Lang::De, 1, &base);
        assert_ne!(h, region_hash(RegionKind::Math, Lang::De, 1, &base));
        assert_ne!(h, region_hash(RegionKind::Line, Lang::En, 1, &base));
        assert_ne!(h, region_hash(RegionKind::Line, Lang::De, 2, &base));
        assert_ne!(h, region_hash(RegionKind::Line, Lang::De, 1, &base[..1]));
        let moved = [member(1, Some(&xf)), member(2, None)];
        assert_ne!(h, region_hash(RegionKind::Line, Lang::De, 1, &moved));
        let mut pencil = base;
        pencil[0].tool = Tool::Pencil;
        assert_ne!(h, region_hash(RegionKind::Line, Lang::De, 1, &pencil));
    }

    #[test]
    fn the_hash_differs_when_only_the_presence_of_xf_differs() {
        // An all-zero transform must not read like "no transform" followed by zero bytes.
        let zero = [0u8; 25];
        let without = [member(1, None)];
        let with_zero = [member(1, Some(&zero))];
        assert_ne!(
            region_hash(RegionKind::Line, Lang::De, 1, &without),
            region_hash(RegionKind::Line, Lang::De, 1, &with_zero)
        );
    }

    /// Regression: the input had no member count and no marker for `xf`, so it was not
    /// self-delimiting. Now it parses back into exactly the members it was made from.
    #[test]
    fn the_input_parses_back_into_its_members() {
        let xf = [7u8; 25];
        let members = [member(3, None), member(1, Some(&xf)), member(2, None)];
        let input = region_hash_input(RegionKind::Math, Lang::DeEn, 513, &members);

        let (head, mut rest) = input.split_at(DOMAIN.len() + 8);
        assert_eq!(&head[..DOMAIN.len()], DOMAIN);
        assert_eq!(&head[DOMAIN.len()..], [1, 2, 1, 2, 3, 0, 0, 0]);
        let mut parsed = Vec::new();
        for _ in 0..3 {
            let (id, after) = rest.split_at(16);
            let (has_xf, after) = after.split_first().unwrap();
            let (xf, after) = match has_xf {
                0 => (None, after),
                1 => {
                    let (xf, after) = after.split_at(25);
                    (Some(xf.to_vec()), after)
                }
                other => panic!("presence byte {other}"),
            };
            let (tool, after) = after.split_first().unwrap();
            parsed.push((id.to_vec(), xf, *tool));
            rest = after;
        }
        assert!(rest.is_empty(), "trailing bytes");

        let mut expected: Vec<_> = members
            .iter()
            .map(|m| {
                (
                    m.id.0.as_bytes().to_vec(),
                    m.xf.map(|x| x.to_vec()),
                    m.tool.code(),
                )
            })
            .collect();
        expected.sort();
        assert_eq!(parsed, expected);
    }
}
