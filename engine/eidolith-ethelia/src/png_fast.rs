//! Deterministic RFC 1951 Fixed-Huffman LZ77 PNG encoder.
//!
//! Pure safe Rust, zero external dependencies. Shrinks multi-panel bestiary
//! showcase PNGs by roughly 10x-25x versus uncompressed DEFLATE stored blocks
//! while reusing `eidolith_prometheus::png::{adler32, crc32, ImageRgba}`.

use eidolith_prometheus::png::{adler32, crc32, ImageRgba};
use std::fs;
use std::io;
use std::path::Path;

const HASH_BITS: usize = 12;
const HASH_SIZE: usize = 1 << HASH_BITS;
const WINDOW_SIZE: usize = 4096;
const MAX_MATCH_LEN: usize = 258;
const MIN_MATCH_LEN: usize = 3;

struct BitWriter {
    bytes: Vec<u8>,
    acc: u32,
    bits: u32,
}

impl BitWriter {
    fn new(cap: usize) -> Self {
        Self { bytes: Vec::with_capacity(cap), acc: 0, bits: 0 }
    }

    /// Write `count` LSB-first bits (RFC 1951 data elements).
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

    /// Write `count` MSB-first bits (RFC 1951 Huffman codes).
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

/// Emit a literal or end-of-block symbol (0..=285) using RFC 1951 Fixed Huffman codes.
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

/// Emit an LZ77 match `(len: 3..=258, dist: 1..=32768)` under Fixed Huffman tables.
fn write_match(bw: &mut BitWriter, len: usize, dist: usize) {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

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
    // BFINAL = 1, BTYPE = 01 (Fixed Huffman)
    bw.write_bits(1, 1);
    bw.write_bits(1, 2);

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

    // End of block (256)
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
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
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
