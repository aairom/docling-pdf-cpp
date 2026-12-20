//! Dependency-free PNG encoder (LZ77 + fixed-Huffman deflate) and base64. The algorithm is the one of the
//! C++ demo.

use std::fmt;

/// An argument the encoder cannot use.
#[derive(Debug, PartialEq, Eq)]
pub enum PngError {
    EmptyImage,
    StrideTooSmall,
}

impl fmt::Display for PngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PngError::EmptyImage => f.write_str("png: empty image"),
            PngError::StrideTooSmall => f.write_str("png: stride too small"),
        }
    }
}

impl std::error::Error for PngError {}

/// CRC-32 (IEEE) of `data`, continuing from `crc` (0 to start).
pub fn crc32(data: &[u8], crc: u32) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut c = !crc;
    for &b in data {
        c = table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// Adler-32 of `data`.
pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// One PNG chunk: length, type, data, CRC over type and data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    put32(out, data.len() as u32);
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    put32(out, crc32(&body, 0));
}

/// Bit writer for deflate: bits go out least significant first; Huffman codes most significant first.
#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    cur: u8,
    used: u32,
}

impl BitWriter {
    fn put_bit(&mut self, b: u32) {
        self.cur |= ((b & 1) as u8) << self.used;
        self.used += 1;
        if self.used == 8 {
            self.out.push(self.cur);
            self.cur = 0;
            self.used = 0;
        }
    }
    fn bits(&mut self, value: u32, count: u32) {
        for i in 0..count {
            self.put_bit(value >> i);
        }
    }
    fn code(&mut self, value: u32, count: u32) {
        for i in (0..count).rev() {
            self.put_bit(value >> i);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.used != 0 {
            self.out.push(self.cur);
        }
        self.out
    }
}

const LEN_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// A literal/length symbol in the fixed Huffman code of RFC 1951.
fn fixed_symbol(w: &mut BitWriter, sym: u32) {
    match sym {
        0..=143 => w.code(0x30 + sym, 8),
        144..=255 => w.code(0x190 + (sym - 144), 9),
        256..=279 => w.code(sym - 256, 7),
        _ => w.code(0xC0 + (sym - 280), 8),
    }
}

/// Raw deflate stream (RFC 1951): one final block with fixed Huffman codes and greedy LZ77 matching (one
/// hash slot per 3 bytes, 32 KiB window).
pub fn deflate(data: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 32768;
    const MAX_MATCH: usize = 258;
    const HASH_SIZE: usize = 1 << 15;

    let mut w = BitWriter::default();
    w.bits(1, 1); // BFINAL
    w.bits(1, 2); // BTYPE = 01: fixed Huffman
    let mut head: Vec<Option<usize>> = vec![None; HASH_SIZE];
    let hash = |i: usize| -> usize {
        (((u32::from(data[i]) << 10) ^ (u32::from(data[i + 1]) << 5) ^ u32::from(data[i + 2]))
            as usize)
            & (HASH_SIZE - 1)
    };

    let size = data.len();
    let mut i = 0;
    while i < size {
        let (mut best_len, mut best_dist) = (0usize, 0usize);
        if i + 3 <= size {
            let h = hash(i);
            let cand = head[h];
            head[h] = Some(i);
            if let Some(c) = cand {
                if i - c <= WINDOW {
                    let limit = MAX_MATCH.min(size - i);
                    let mut len = 0;
                    while len < limit && data[c + len] == data[i + len] {
                        len += 1;
                    }
                    if len >= 3 {
                        best_len = len;
                        best_dist = i - c;
                    }
                }
            }
        }
        if best_len >= 3 {
            let li = LEN_BASE.iter().rposition(|&b| b <= best_len).unwrap_or(0);
            fixed_symbol(&mut w, 257 + li as u32);
            w.bits((best_len - LEN_BASE[li]) as u32, LEN_EXTRA[li]);
            let di = DIST_BASE.iter().rposition(|&b| b <= best_dist).unwrap_or(0);
            w.code(di as u32, 5);
            w.bits((best_dist - DIST_BASE[di]) as u32, DIST_EXTRA[di]);
            // Index the skipped positions so later matches can find them.
            let mut k = 1;
            while k < best_len && i + k + 3 <= size {
                head[hash(i + k)] = Some(i + k);
                k += 1;
            }
            i += best_len;
        } else {
            fixed_symbol(&mut w, u32::from(data[i]));
            i += 1;
        }
    }
    fixed_symbol(&mut w, 256); // end of block
    w.finish()
}

/// Encodes RGBA pixels (`stride` bytes per row) as an 8-bit RGB PNG; the alpha channel is dropped.
pub fn encode_rgb(
    width: usize,
    height: usize,
    rgba: &[u8],
    stride: usize,
) -> Result<Vec<u8>, PngError> {
    if width == 0 || height == 0 || rgba.is_empty() {
        return Err(PngError::EmptyImage);
    }
    if stride < width * 4 || rgba.len() < stride * (height - 1) + width * 4 {
        return Err(PngError::StrideTooSmall);
    }

    // Raw scanlines, each starting with filter type 0 (None).
    let mut raw = Vec::with_capacity(height * (1 + width * 3));
    for y in 0..height {
        raw.push(0);
        let row = &rgba[y * stride..y * stride + width * 4];
        for px in row.chunks_exact(4) {
            raw.extend_from_slice(&px[..3]);
        }
    }

    // zlib stream: header, deflate data, Adler-32.
    let mut z = vec![0x78, 0x01];
    z.extend_from_slice(&deflate(&raw));
    put32(&mut z, adler32(&raw));

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::with_capacity(13);
    put32(&mut ihdr, width as u32);
    put32(&mut ihdr, height as u32);
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bit, RGB, deflate, no filter method, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// Standard base64 with padding (RFC 4648).
pub fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for group in data.chunks(3) {
        let b0 = u32::from(group[0]);
        let b1 = group.get(1).map_or(0, |&b| u32::from(b));
        let b2 = group.get(2).map_or(0, |&b| u32::from(b));
        let v = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((v >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((v >> 12) & 63) as usize] as char);
        out.push(if group.len() > 1 {
            ALPHABET[((v >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if group.len() > 2 {
            ALPHABET[(v & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An independent inflater for one fixed-Huffman block (what `deflate` writes).
    fn inflate_fixed(input: &[u8]) -> Vec<u8> {
        let mut bit = 0usize;
        let mut get_bit = || -> u32 {
            let b = (input[bit >> 3] >> (bit & 7)) & 1;
            bit += 1;
            u32::from(b)
        };
        let get_bits = |n: u32, get_bit: &mut dyn FnMut() -> u32| -> u32 {
            (0..n).fold(0, |v, i| v | (get_bit() << i))
        };
        let get_code = |n: u32, get_bit: &mut dyn FnMut() -> u32| -> u32 {
            (0..n).fold(0, |v, _| (v << 1) | get_bit())
        };
        assert_eq!(get_bits(1, &mut get_bit), 1, "final block");
        assert_eq!(get_bits(2, &mut get_bit), 1, "fixed Huffman");
        let mut out: Vec<u8> = Vec::new();
        loop {
            let mut code = get_code(7, &mut get_bit);
            let sym;
            if code <= 0x17 {
                sym = 256 + code;
            } else {
                code = (code << 1) | get_bit();
                if (0x30..=0xBF).contains(&code) {
                    sym = code - 0x30;
                } else if (0xC0..=0xC7).contains(&code) {
                    sym = 280 + (code - 0xC0);
                } else {
                    code = (code << 1) | get_bit();
                    sym = 144 + (code - 0x190);
                }
            }
            if sym < 256 {
                out.push(sym as u8);
            } else if sym == 256 {
                return out;
            } else {
                let li = (sym - 257) as usize;
                let len = LEN_BASE[li] + get_bits(LEN_EXTRA[li], &mut get_bit) as usize;
                let di = get_code(5, &mut get_bit) as usize;
                let dist = DIST_BASE[di] + get_bits(DIST_EXTRA[di], &mut get_bit) as usize;
                for _ in 0..len {
                    out.push(out[out.len() - dist]);
                }
            }
        }
    }

    #[test]
    fn crc32_and_adler32_match_known_values() {
        assert_eq!(crc32(b"123456789", 0), 0xCBF4_3926);
        assert_eq!(adler32(b"123456789"), 0x091E_01DE);
    }

    #[test]
    fn base64_matches_the_rfc_4648_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn encoded_image_has_signature_ihdr_and_iend_and_drops_alpha() {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 0];
        let data = encode_rgb(2, 2, &rgba, 8).unwrap();
        assert_eq!(
            &data[..8],
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
        );
        assert_eq!(&data[12..16], b"IHDR");
        assert_eq!(data[19], 2);
        assert_eq!(data[23], 2);
        assert_eq!(data[24], 8);
        assert_eq!(data[25], 2);
        assert_eq!(&data[data.len() - 8..data.len() - 4], b"IEND");
    }

    #[test]
    fn ihdr_crc_is_correct() {
        let data = encode_rgb(1, 1, &[1, 2, 3, 255], 4).unwrap();
        let crc = crc32(&data[12..29], 0);
        assert_eq!(
            crc,
            u32::from_be_bytes([data[29], data[30], data[31], data[32]])
        );
    }

    #[test]
    fn deflate_round_trips() {
        let mut inputs: Vec<Vec<u8>> = vec![vec![], vec![1, 2], vec![7; 100_000]];
        inputs.push((0..5000).map(|i| b"abcdefg"[i % 7]).collect());
        let mut seed = 12345u32;
        inputs.push(
            (0..20_000)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 24) as u8
                })
                .collect(),
        );
        for data in inputs {
            assert_eq!(inflate_fixed(&deflate(&data)), data);
        }
    }

    #[test]
    fn a_flat_page_compresses_far_below_its_raw_size() {
        let rgba = vec![255u8; 400 * 400 * 4];
        let data = encode_rgb(400, 400, &rgba, 400 * 4).unwrap();
        assert!(data.len() < 400 * 400 * 3 / 20);
    }

    #[test]
    fn invalid_arguments_are_errors() {
        assert_eq!(encode_rgb(0, 1, &[0; 4], 4), Err(PngError::EmptyImage));
        assert_eq!(encode_rgb(1, 1, &[], 4), Err(PngError::EmptyImage));
        assert_eq!(encode_rgb(2, 1, &[0; 4], 4), Err(PngError::StrideTooSmall));
        assert_eq!(encode_rgb(2, 2, &[0; 8], 8), Err(PngError::StrideTooSmall));
    }
}
