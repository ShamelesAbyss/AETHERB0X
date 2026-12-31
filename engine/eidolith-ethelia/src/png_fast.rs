//! Deterministic RFC 1951 Fixed-Huffman LZ77 PNG encoder AND independent
//! pure-Rust PNG decoder (`BTYPE = 00 / 01 / 10`, CRC-32, Adler-32, unfilters
//! `0..=4`, strict resource caps).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero external dependencies.

use crate::error::EtheliaError;
use eidolith_prometheus::png::{adler32, crc32, ImageRgba};
use std::fs;
use std::io;
use std::path::Path;

pub const MAX_PNG_INPUT_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_PNG_DIM: usize = 4096;
pub const MAX_PNG_PIXELS: usize = 4096 * 4096;

const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

const HASH_BITS: usize = 12;
const HASH_SIZE: usize = 1 << HASH_BITS;
const WINDOW_SIZE: usize = 4096;
const MAX_MATCH_LEN: usize = 258;
const MIN_MATCH_LEN: usize = 3;

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

struct BitWriter {
    bytes: Vec<u8>,
    acc: u32,
    bits: u32,
}

impl BitWriter {
    fn new(cap: usize) -> Self {
        Self { bytes: Vec::with_capacity(cap), acc: 0, bits: 0 }
    }

    #[inline]
    fn write_bits(&mut self, val: u32, count: u32) {
        self.acc |= val << self.bits;
        self.bits += count;
        while self.bits >= 8 {
            self.bytes.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.bits -= 8;
        }
    }

    #[inline]
    fn write_huffman(&mut self, code: u16, count: u32) {
        let mut rev = 0u32;
        for i in 0..count {
            rev = (rev << 1) | ((u32::from(code) >> i) & 1);
        }
        self.write_bits(rev, count);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.acc & 0xFF) as u8);
            self.acc = 0;
            self.bits = 0;
        }
        self.bytes
    }
}

#[inline]
fn write_fixed_sym(bw: &mut BitWriter, sym: u16) {
    if sym <= 143 {
        bw.write_huffman(0x30 + sym, 8);
    } else if sym <= 255 {
        bw.write_huffman(0x190 + (sym - 144), 9);
    } else if sym <= 279 {
        bw.write_huffman(sym - 256, 7);
    } else {
        bw.write_huffman(0xC0 + (sym - 280), 8);
    }
}

fn write_match(bw: &mut BitWriter, len: usize, dist: usize) {
    let l = len as u16;
    let mut li = 28usize;
    for i in 0..28 {
        if l < LEN_BASE[i + 1] {
            li = i;
            break;
        }
    }
    write_fixed_sym(bw, 257 + li as u16);
    if LEN_EXTRA[li] > 0 {
        bw.write_bits(u32::from(l - LEN_BASE[li]), u32::from(LEN_EXTRA[li]));
    }

    let d = dist as u16;
    let mut di = 29usize;
    for i in 0..29 {
        if d < DIST_BASE[i + 1] {
            di = i;
            break;
        }
    }
    bw.write_huffman(di as u16, 5);
    if DIST_EXTRA[di] > 0 {
        bw.write_bits(u32::from(d - DIST_BASE[di]), u32::from(DIST_EXTRA[di]));
    }
}

#[inline]
fn hash3(b0: u8, b1: u8, b2: u8) -> usize {
    let v = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
    (v.wrapping_mul(0x9E37_79B1) >> (32 - HASH_BITS)) as usize
}

fn deflate_fixed_lz77(raw: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new(raw.len() / 3 + 64);
    bw.write_bits(1, 1); // BFINAL = 1
    bw.write_bits(1, 2); // BTYPE = 01 (Fixed Huffman)

    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut prev = vec![u32::MAX; WINDOW_SIZE];
    let mut pos = 0usize;
    let len = raw.len();

    while pos < len {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;

        if pos + MIN_MATCH_LEN <= len {
            let h = hash3(raw[pos], raw[pos + 1], raw[pos + 2]);
            let mut cand = head[h];
            let mut chain = 0usize;
            while cand != u32::MAX && chain < 16 {
                let cpos = cand as usize;
                let dist = pos.saturating_sub(cpos);
                if dist == 0 || dist > WINDOW_SIZE {
                    break;
                }
                let max_l = (len - pos).min(MAX_MATCH_LEN);
                if raw[cpos] == raw[pos]
                    && raw[cpos + best_len.min(max_l - 1)] == raw[pos + best_len.min(max_l - 1)]
                {
                    let mut m = 0usize;
                    while m < max_l && raw[cpos + m] == raw[pos + m] {
                        m += 1;
                    }
                    if m >= MIN_MATCH_LEN && m > best_len {
                        best_len = m;
                        best_dist = dist;
                        if m == max_l {
                            break;
                        }
                    }
                }
                let slot = prev[cpos & (WINDOW_SIZE - 1)];
                if slot == cand || (slot != u32::MAX && slot as usize >= cpos) {
                    break;
                }
                cand = slot;
                chain += 1;
            }
            prev[pos & (WINDOW_SIZE - 1)] = head[h];
            head[h] = pos as u32;
        }

        if best_len >= MIN_MATCH_LEN {
            write_match(&mut bw, best_len, best_dist);
            let step_end = (pos + best_len).min(len);
            for p in (pos + 1)..step_end {
                if p + MIN_MATCH_LEN <= len {
                    let hh = hash3(raw[p], raw[p + 1], raw[p + 2]);
                    prev[p & (WINDOW_SIZE - 1)] = head[hh];
                    head[hh] = p as u32;
                }
            }
            pos = step_end;
        } else {
            write_fixed_sym(&mut bw, u16::from(raw[pos]));
            pos += 1;
        }
    }

    write_fixed_sym(&mut bw, 256);
    bw.finish()
}

fn push_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let c = crc32(&out[start..]);
    out.extend_from_slice(&c.to_be_bytes());
}

/// Encode straight-alpha RGBA8 pixels into a deterministic compressed PNG.
/// Chooses row-by-row between PNG filter `0` (None) and `1` (Sub) to maximize LZ77 gains.
pub fn encode_rgba_png_compressed(img: &ImageRgba) -> Vec<u8> {
    let w = img.width;
    let h = img.height;
    let stride = w * 4;
    let mut filtered = Vec::with_capacity((stride + 1) * h);
    let mut row_sub = vec![0u8; stride];

    for y in 0..h {
        let row = &img.data[y * stride..(y + 1) * stride];
        let mut score_none = 0u64;
        let mut score_sub = 0u64;
        for x in 0..stride {
            let v = row[x];
            let left = if x >= 4 { row[x - 4] } else { 0 };
            let sub = v.wrapping_sub(left);
            row_sub[x] = sub;
            score_none += u64::from((v as i8).unsigned_abs());
            score_sub += u64::from((sub as i8).unsigned_abs());
        }
        if score_sub < score_none {
            filtered.push(1);
            filtered.extend_from_slice(&row_sub);
        } else {
            filtered.push(0);
            filtered.extend_from_slice(row);
        }
    }

    let deflated = deflate_fixed_lz77(&filtered);
    let mut zlib = Vec::with_capacity(deflated.len() + 6);
    zlib.push(0x78);
    zlib.push(0x01);
    zlib.extend_from_slice(&deflated);
    zlib.extend_from_slice(&adler32(&filtered).to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&PNG_SIG);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    push_chunk(&mut out, b"IHDR", &ihdr);
    push_chunk(&mut out, b"IDAT", &zlib);
    push_chunk(&mut out, b"IEND", &[]);
    out
}

/// Write a compressed PNG deterministically, creating parent directories as needed.
pub fn write_png_compressed(img: &ImageRgba, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, encode_rgba_png_compressed(img))
}

// ===========================================================================
// Independent pure-Rust PNG / zlib / RFC 1951 DEFLATE decoder & verifier
// ===========================================================================

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, acc: 0, bits: 0 }
    }

    fn ensure(&mut self, count: u32) -> Result<(), EtheliaError> {
        while self.bits < count {
            if self.pos >= self.data.len() {
                return Err(EtheliaError::InvalidPng("unexpected EOF in DEFLATE stream".into()));
            }
            self.acc |= u64::from(self.data[self.pos]) << self.bits;
            self.pos += 1;
            self.bits += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, count: u32) -> Result<u32, EtheliaError> {
        if count == 0 {
            return Ok(0);
        }
        self.ensure(count)?;
        let mask = (1u64 << count) - 1;
        let val = (self.acc & mask) as u32;
        self.acc >>= count;
        self.bits -= count;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let drop = self.bits & 7;
        self.acc >>= drop;
        self.bits -= drop;
    }

    fn read_aligned_bytes(&mut self, out: &mut [u8]) -> Result<(), EtheliaError> {
        self.align_byte();
        for slot in out.iter_mut() {
            if self.bits >= 8 {
                *slot = (self.acc & 0xFF) as u8;
                self.acc >>= 8;
                self.bits -= 8;
            } else if self.pos < self.data.len() {
                *slot = self.data[self.pos];
                self.pos += 1;
            } else {
                return Err(EtheliaError::InvalidPng("truncated stored DEFLATE block".into()));
            }
        }
        Ok(())
    }
}

const MAX_HUFF_BITS: usize = 15;

struct HuffTable {
    counts: [u16; MAX_HUFF_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, EtheliaError> {
        let mut counts = [0u16; MAX_HUFF_BITS + 1];
        for &l in lengths {
            let li = l as usize;
            if li > MAX_HUFF_BITS {
                return Err(EtheliaError::InvalidPng("Huffman code length > 15".into()));
            }
            if li > 0 {
                counts[li] = counts[li].saturating_add(1);
            }
        }
        let mut left = 1i32;
        for &c in counts.iter().take(MAX_HUFF_BITS + 1).skip(1) {
            left <<= 1;
            left -= i32::from(c);
            if left < 0 {
                return Err(EtheliaError::InvalidPng("over-subscribed Huffman tree".into()));
            }
        }
        let mut offsets = [0usize; MAX_HUFF_BITS + 1];
        for bits in 1..MAX_HUFF_BITS {
            offsets[bits + 1] = offsets[bits] + counts[bits] as usize;
        }
        let total: usize = counts.iter().skip(1).map(|&c| c as usize).sum();
        let mut symbols = vec![0u16; total];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let li = l as usize;
                symbols[offsets[li]] = sym as u16;
                offsets[li] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn fixed_litlen() -> Self {
        let mut lens = [0u8; 288];
        for (i, l) in lens.iter_mut().enumerate() {
            *l = if i <= 143 {
                8
            } else if i <= 255 {
                9
            } else if i <= 279 {
                7
            } else {
                8
            };
        }
        Self::from_lengths(&lens).expect("fixed litlen valid")
    }

    fn fixed_dist() -> Self {
        Self::from_lengths(&[5u8; 32]).expect("fixed dist valid")
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, EtheliaError> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for len in 1..=MAX_HUFF_BITS {
            code |= br.read_bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(EtheliaError::InvalidPng("invalid Huffman code".into()))
    }
}

fn inflate_zlib(zlib: &[u8], expected_len: usize) -> Result<Vec<u8>, EtheliaError> {
    if zlib.len() < 6 {
        return Err(EtheliaError::InvalidPng("zlib stream too short".into()));
    }
    let cmf = zlib[0];
    let flg = zlib[1];
    if (cmf & 0x0F) != 8 {
        return Err(EtheliaError::InvalidPng("unsupported zlib compression method".into()));
    }
    if (cmf >> 4) > 7 {
        return Err(EtheliaError::InvalidPng("invalid zlib window size".into()));
    }
    if ((u16::from(cmf) << 8) | u16::from(flg)) % 31 != 0 {
        return Err(EtheliaError::InvalidPng("zlib header check failed".into()));
    }
    if (flg & 0x20) != 0 {
        return Err(EtheliaError::InvalidPng("preset zlib dictionaries unsupported".into()));
    }

    let deflate_data = &zlib[2..zlib.len() - 4];
    let stored_adler = u32::from_be_bytes([
        zlib[zlib.len() - 4],
        zlib[zlib.len() - 3],
        zlib[zlib.len() - 2],
        zlib[zlib.len() - 1],
    ]);

    let mut br = BitReader::new(deflate_data);
    let mut out = Vec::with_capacity(expected_len.min(1024 * 1024));
    let fixed_ll = HuffTable::fixed_litlen();
    let fixed_d = HuffTable::fixed_dist();

    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                let mut hdr = [0u8; 4];
                br.read_aligned_bytes(&mut hdr)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if (len as u16) != !nlen {
                    return Err(EtheliaError::InvalidPng("stored DEFLATE LEN/NLEN mismatch".into()));
                }
                if out.len() + len > expected_len {
                    return Err(EtheliaError::ResourceLimitExceeded {
                        resource: "png_inflated_bytes",
                        actual: out.len() + len,
                        limit: expected_len,
                    });
                }
                let start = out.len();
                out.resize(start + len, 0);
                br.read_aligned_bytes(&mut out[start..start + len])?;
            }
            1 | 2 => {
                let (ll_tbl, d_tbl);
                let (ll, dist_t) = if btype == 1 {
                    (&fixed_ll, &fixed_d)
                } else {
                    let hlit = br.read_bits(5)? as usize + 257;
                    let hdist = br.read_bits(5)? as usize + 1;
                    let hclen = br.read_bits(4)? as usize + 4;
                    if hlit > 286 || hdist > 30 {
                        return Err(EtheliaError::InvalidPng("invalid dynamic Huffman counts".into()));
                    }
                    const CL_ORDER: [usize; 19] = [
                        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                    ];
                    let mut cl_lens = [0u8; 19];
                    for i in 0..hclen {
                        cl_lens[CL_ORDER[i]] = br.read_bits(3)? as u8;
                    }
                    let cl_tbl = HuffTable::from_lengths(&cl_lens)?;
                    let mut all_lens = Vec::with_capacity(hlit + hdist);
                    while all_lens.len() < hlit + hdist {
                        let sym = cl_tbl.decode(&mut br)? as usize;
                        if sym < 16 {
                            all_lens.push(sym as u8);
                        } else if sym == 16 {
                            let prev = *all_lens.last().ok_or_else(|| {
                                EtheliaError::InvalidPng("repeat code at start of lengths".into())
                            })?;
                            let rep = br.read_bits(2)? as usize + 3;
                            for _ in 0..rep {
                                all_lens.push(prev);
                            }
                        } else if sym == 17 {
                            let rep = br.read_bits(3)? as usize + 3;
                            all_lens.resize(all_lens.len() + rep, 0);
                        } else if sym == 18 {
                            let rep = br.read_bits(7)? as usize + 11;
                            all_lens.resize(all_lens.len() + rep, 0);
                        } else {
                            return Err(EtheliaError::InvalidPng("invalid code-length symbol".into()));
                        }
                        if all_lens.len() > hlit + hdist {
                            return Err(EtheliaError::InvalidPng("Huffman lengths overflow".into()));
                        }
                    }
                    ll_tbl = HuffTable::from_lengths(&all_lens[..hlit])?;
                    d_tbl = HuffTable::from_lengths(&all_lens[hlit..])?;
                    (&ll_tbl, &d_tbl)
                };

                loop {
                    let sym = ll.decode(&mut br)?;
                    if sym < 256 {
                        if out.len() + 1 > expected_len {
                            return Err(EtheliaError::ResourceLimitExceeded {
                                resource: "png_inflated_bytes",
                                actual: out.len() + 1,
                                limit: expected_len,
                            });
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else if sym <= 285 {
                        let li = (sym - 257) as usize;
                        let length = usize::from(LEN_BASE[li])
                            + br.read_bits(u32::from(LEN_EXTRA[li]))? as usize;
                        let di = dist_t.decode(&mut br)? as usize;
                        if di >= 30 {
                            return Err(EtheliaError::InvalidPng("invalid distance symbol".into()));
                        }
                        let dist = usize::from(DIST_BASE[di])
                            + br.read_bits(u32::from(DIST_EXTRA[di]))? as usize;
                        if dist == 0 || dist > out.len() {
                            return Err(EtheliaError::InvalidPng("back-reference out of range".into()));
                        }
                        if out.len() + length > expected_len {
                            return Err(EtheliaError::ResourceLimitExceeded {
                                resource: "png_inflated_bytes",
                                actual: out.len() + length,
                                limit: expected_len,
                            });
                        }
                        for _ in 0..length {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    } else {
                        return Err(EtheliaError::InvalidPng("invalid lit/len symbol".into()));
                    }
                }
            }
            _ => return Err(EtheliaError::InvalidPng("reserved DEFLATE block type 11".into())),
        }
        if bfinal == 1 {
            break;
        }
    }

    if out.len() != expected_len {
        return Err(EtheliaError::InvalidLength { expected: expected_len, actual: out.len() });
    }
    let calc_adler = adler32(&out);
    if calc_adler != stored_adler {
        return Err(EtheliaError::ChecksumMismatch { expected: calc_adler, actual: stored_adler });
    }
    Ok(out)
}

#[inline]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let ai = i32::from(a);
    let bi = i32::from(b);
    let ci = i32::from(c);
    let p = ai + bi - ci;
    let pa = (p - ai).abs();
    let pb = (p - bi).abs();
    let pc = (p - ci).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Independently decode and verify an 8-bit straight-alpha RGBA PNG.
/// Validates PNG signature, every chunk's IEEE CRC-32, IHDR invariants, resource
/// caps, zlib header, Adler-32 trailer, DEFLATE (`BTYPE = 00/01/10`), and PNG
/// row unfiltering (`0..=4`).
pub fn decode_rgba_png(bytes: &[u8]) -> Result<ImageRgba, EtheliaError> {
    if bytes.len() > MAX_PNG_INPUT_BYTES {
        return Err(EtheliaError::ResourceLimitExceeded {
            resource: "png_input_bytes",
            actual: bytes.len(),
            limit: MAX_PNG_INPUT_BYTES,
        });
    }
    if bytes.len() < 8 || bytes[0..8] != PNG_SIG {
        return Err(EtheliaError::InvalidPng("missing or invalid PNG signature".into()));
    }

    let mut pos = 8usize;
    let mut ihdr: Option<(usize, usize)> = None;
    let mut idat = Vec::new();
    let mut saw_iend = false;

    while pos < bytes.len() {
        if pos + 12 > bytes.len() {
            return Err(EtheliaError::InvalidPng("truncated PNG chunk header".into()));
        }
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
            as usize;
        pos += 4;
        if pos + 4 + len + 4 > bytes.len() {
            return Err(EtheliaError::InvalidPng("truncated PNG chunk payload/CRC".into()));
        }
        let type_and_data = &bytes[pos..pos + 4 + len];
        let ctype = [bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]];
        let data = &bytes[pos + 4..pos + 4 + len];
        let stored_crc = u32::from_be_bytes([
            bytes[pos + 4 + len],
            bytes[pos + 4 + len + 1],
            bytes[pos + 4 + len + 2],
            bytes[pos + 4 + len + 3],
        ]);
        let calc_crc = crc32(type_and_data);
        if stored_crc != calc_crc {
            return Err(EtheliaError::ChecksumMismatch { expected: calc_crc, actual: stored_crc });
        }
        pos += 4 + len + 4;

        match &ctype {
            b"IHDR" => {
                if ihdr.is_some() || len != 13 {
                    return Err(EtheliaError::InvalidPng("invalid or duplicate IHDR chunk".into()));
                }
                let w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let h = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
                if w == 0 || h == 0 || w > MAX_PNG_DIM || h > MAX_PNG_DIM {
                    return Err(EtheliaError::ResourceLimitExceeded {
                        resource: "png_dimension",
                        actual: w.max(h),
                        limit: MAX_PNG_DIM,
                    });
                }
                let pixels = w.checked_mul(h).ok_or_else(|| {
                    EtheliaError::InvalidPng("PNG dimension overflow".into())
                })?;
                if pixels > MAX_PNG_PIXELS {
                    return Err(EtheliaError::ResourceLimitExceeded {
                        resource: "png_pixels",
                        actual: pixels,
                        limit: MAX_PNG_PIXELS,
                    });
                }
                if data[8] != 8 || data[9] != 6 || data[10] != 0 || data[11] != 0 || data[12] != 0 {
                    return Err(EtheliaError::InvalidPng(
                        "only 8-bit non-interlaced RGBA PNGs are supported".into(),
                    ));
                }
                ihdr = Some((w, h));
            }
            b"IDAT" => {
                if ihdr.is_none() {
                    return Err(EtheliaError::InvalidPng("IDAT before IHDR".into()));
                }
                idat.extend_from_slice(data);
            }
            b"IEND" => {
                if len != 0 {
                    return Err(EtheliaError::InvalidPng("non-empty IEND chunk".into()));
                }
                saw_iend = true;
                break;
            }
            _ => {}
        }
    }

    let (w, h) = ihdr.ok_or_else(|| EtheliaError::InvalidPng("missing IHDR chunk".into()))?;
    if !saw_iend {
        return Err(EtheliaError::InvalidPng("missing IEND chunk".into()));
    }
    if idat.is_empty() {
        return Err(EtheliaError::InvalidPng("missing IDAT chunk".into()));
    }

    let stride = w * 4;
    let expected_raw = h * (1 + stride);
    let raw = inflate_zlib(&idat, expected_raw)?;

    let mut rgba = vec![0u8; h * stride];
    for y in 0..h {
        let src_off = y * (1 + stride);
        let filter = raw[src_off];
        let src = &raw[src_off + 1..src_off + 1 + stride];
        let dst_off = y * stride;
        let prev_off = dst_off.saturating_sub(stride);
        for x in 0..stride {
            let left = if x >= 4 { rgba[dst_off + x - 4] } else { 0 };
            let up = if y > 0 { rgba[prev_off + x] } else { 0 };
            let up_left = if y > 0 && x >= 4 { rgba[prev_off + x - 4] } else { 0 };
            let recon = match filter {
                0 => src[x],
                1 => src[x].wrapping_add(left),
                2 => src[x].wrapping_add(up),
                3 => src[x].wrapping_add(((u16::from(left) + u16::from(up)) >> 1) as u8),
                4 => src[x].wrapping_add(paeth(left, up, up_left)),
                _ => {
                    return Err(EtheliaError::InvalidPng(format!(
                        "unsupported PNG filter type {filter} at row {y}"
                    )));
                }
            };
            rgba[dst_off + x] = recon;
        }
    }

    Ok(ImageRgba { width: w, height: h, data: rgba })
}

/// Read a PNG from disk with strict size capping and full verification.
pub fn read_png_verified(path: &Path) -> Result<ImageRgba, EtheliaError> {
    let meta = fs::metadata(path)?;
    if meta.len() as usize > MAX_PNG_INPUT_BYTES {
        return Err(EtheliaError::ResourceLimitExceeded {
            resource: "png_input_bytes",
            actual: meta.len() as usize,
            limit: MAX_PNG_INPUT_BYTES,
        });
    }
    let bytes = fs::read(path)?;
    decode_rgba_png(&bytes)
}
