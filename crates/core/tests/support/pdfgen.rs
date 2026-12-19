//! Hostile PDFs for the import tests and the fuzz seeds: a flate bomb in an object stream, an
//! xref stream, deeply nested dictionaries. Written by hand, so the tests need no compressor.
#![allow(dead_code)]

/// Bits into bytes, least significant bit first (RFC 1951 §3.1.1).
struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn new() -> Bits {
        Bits {
            out: Vec::new(),
            acc: 0,
            n: 0,
        }
    }

    /// Writes `count` bits of `value`, low bit first.
    fn put(&mut self, value: u32, count: u32) {
        for i in 0..count {
            self.acc |= ((value >> i) & 1) << self.n;
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.acc as u8);
                self.acc = 0;
                self.n = 0;
            }
        }
    }

    /// Writes a Huffman code, most significant bit first.
    fn code(&mut self, code: u32, len: u32) {
        for i in (0..len).rev() {
            self.put((code >> i) & 1, 1);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

/// A zlib stream that inflates to `1 + 258 * repeats` zero bytes: one literal 0, then matches
/// of length 258 at distance 1, with the fixed Huffman codes (13 bits per 258 bytes).
pub fn zlib_zeros(repeats: u64) -> Vec<u8> {
    let mut bits = Bits::new();
    bits.put(1, 1); // BFINAL
    bits.put(1, 2); // BTYPE 01: fixed codes
    bits.code(0b0011_0000, 8); // literal 0
    for _ in 0..repeats {
        bits.code(0b1100_0101, 8); // length code 285: 258
        bits.code(0, 5); // distance code 0: 1
    }
    bits.code(0, 7); // end of block
    let n = 1 + 258 * repeats;
    // Adler-32 of n zero bytes: a = 1, b = n.
    let adler = ((n % 65_521) << 16) as u32 | 1;
    let mut out = vec![0x78, 0x01];
    out.extend(bits.finish());
    out.extend(adler.to_be_bytes());
    out
}

/// A PDF with one page and an object stream that inflates to about `mib` MiB of zeros, without
/// an xref table, so a reader repairs it and decodes the stream (the reviewer's bomb).
pub fn flate_bomb(mib: u64) -> Vec<u8> {
    let data = zlib_zeros(mib * 1024 * 1024 / 258);
    let mut out = b"%PDF-1.7\n\
        1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n\
        2 0 obj <</Type/Pages/Kids[3 0 R]/Count 1>> endobj\n\
        3 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]>> endobj\n"
        .to_vec();
    out.extend(
        format!(
            "4 0 obj <</Type/ObjStm/N 1/First 4/Filter/FlateDecode/Length {}>> stream\n",
            data.len()
        )
        .as_bytes(),
    );
    out.extend(&data);
    out.extend(b"\nendstream endobj\ntrailer <</Root 1 0 R/Size 5>>\n%%EOF\n");
    out
}

/// A PDF whose crop box is `depth` nested dictionaries (the reviewer's slow parse).
pub fn nested_dicts(depth: usize) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n\
        1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n\
        2 0 obj <</Type/Pages/Kids[3 0 R]/Count 1>> endobj\n\
        3 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]/CropBox "
        .to_vec();
    out.extend("<</A ".repeat(depth).as_bytes());
    out.extend(b">> endobj\ntrailer <</Root 1 0 R/Size 4>>\n%%EOF\n");
    out
}

/// A PDF 1.5 file with an xref stream and an object stream holding the page tree, both flate
/// encoded (stored blocks, so no compressor is needed).
pub fn xref_stream_pdf() -> Vec<u8> {
    fn stored(data: &[u8]) -> Vec<u8> {
        let mut out = vec![0x78, 0x01, 0x01];
        let len = data.len() as u16;
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.extend(data);
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in data {
            a = (a + u32::from(byte)) % 65_521;
            b = (b + a) % 65_521;
        }
        out.extend(((b << 16) | a).to_be_bytes());
        out
    }
    let objs =
        b"<</Type/Pages/Kids[3 0 R]/Count 1>> <</Type/Page/Parent 2 0 R/MediaBox[0 0 960 540]>>";
    let header = b"2 0 3 37 ";
    let mut body = header.to_vec();
    body.extend(objs);
    let objstm = stored(&body);
    let mut out = b"%PDF-1.5\n".to_vec();
    let o1 = out.len();
    out.extend(b"1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n");
    let o4 = out.len();
    out.extend(
        format!(
            "4 0 obj <</Type/ObjStm/N 2/First {}/Filter/FlateDecode/Length {}>> stream\n",
            header.len(),
            objstm.len()
        )
        .as_bytes(),
    );
    out.extend(&objstm);
    out.extend(b"\nendstream endobj\n");
    let o5 = out.len();
    // Rows: type, offset or stream number (4 bytes), generation or index (1 byte).
    let mut rows = Vec::new();
    for (t, a, b) in [
        (0u8, 0u32, 255u8),
        (1, o1 as u32, 0),
        (2, 4, 0),
        (2, 4, 1),
        (1, o4 as u32, 0),
        (1, o5 as u32, 0),
    ] {
        rows.push(t);
        rows.extend(a.to_be_bytes());
        rows.push(b);
    }
    let xref = stored(&rows);
    out.extend(
        format!(
            "5 0 obj <</Type/XRef/Size 6/W[1 4 1]/Root 1 0 R/Filter/FlateDecode/Length {}>> stream\n",
            xref.len()
        )
        .as_bytes(),
    );
    out.extend(&xref);
    out.extend(format!("\nendstream endobj\nstartxref\n{o5}\n%%EOF\n").as_bytes());
    out
}
