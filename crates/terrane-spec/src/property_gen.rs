//! Deterministic PRNG, boundary corpus, and byte-mutation generators for structured fuzzing.

use crate::ast::FuzzGen;
use terrane_wasm::TypedVal;

/// Deterministic `XorShift64` PRNG for reproducible fuzzing across platforms.
pub(crate) struct XorShift64(u64);

impl XorShift64 {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub(crate) fn range_usize(&mut self, lo: usize, hi: usize) -> usize {
        if lo >= hi {
            return lo;
        }
        let span = (hi - lo) as u64 + 1;
        lo + usize::try_from(self.next_u64() % span).unwrap_or(0)
    }

    pub(crate) fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if lo >= hi {
            return lo;
        }
        let span = hi.abs_diff(lo);
        if span == u64::MAX {
            return i64::from_ne_bytes(self.next_u64().to_ne_bytes());
        }
        let off = self.next_u64() % (span + 1);
        lo.wrapping_add_unsigned(off)
    }
}

/// Generates one typed input value using boundary-first corpus seeding and mutations.
pub(crate) fn generate_value(
    generator: &FuzzGen,
    run_idx: u32,
    corpus: &[TypedVal],
    rng: &mut XorShift64,
) -> TypedVal {
    match *generator {
        FuzzGen::IntRange { lo, hi } => match run_idx {
            0 => TypedVal::I64(lo),
            1 => TypedVal::I64(hi),
            2 if lo < 0 && 0 < hi => TypedVal::I64(0),
            _ => TypedVal::I64(rng.range_i64(lo, hi)),
        },
        FuzzGen::Bytes { min_len, max_len } => TypedVal::Bytes(generate_bytes(
            min_len, max_len, false, run_idx, corpus, rng,
        )),
        FuzzGen::Ascii { min_len, max_len } => {
            TypedVal::Bytes(generate_bytes(min_len, max_len, true, run_idx, corpus, rng))
        }
        FuzzGen::Buf {
            min_len,
            max_len,
            elem_lo,
            elem_hi,
        } => {
            let elems = match run_idx {
                0 => vec![elem_lo; min_len],
                1 => vec![elem_hi; max_len],
                2 => {
                    let n = min_len.max(max_len.min(4));
                    let pat = [elem_lo, 0i64.clamp(elem_lo, elem_hi), elem_hi];
                    (0..n).map(|i| pat[i % pat.len()]).collect()
                }
                _ => {
                    let n = rng.range_usize(min_len, max_len);
                    (0..n).map(|_| rng.range_i64(elem_lo, elem_hi)).collect()
                }
            };
            TypedVal::Buf(elems)
        }
    }
}

fn generate_bytes(
    min_len: usize,
    max_len: usize,
    ascii: bool,
    run_idx: u32,
    corpus: &[TypedVal],
    rng: &mut XorShift64,
) -> Vec<u8> {
    let fill_byte = if ascii { b'a' } else { 0u8 };
    match run_idx {
        0 => vec![fill_byte; min_len],
        1 => vec![if ascii { b'Z' } else { 0xFF }; max_len],
        2 => {
            let edge: &[u8] = if ascii {
                b"09AZaz\"'\\!@# ~"
            } else {
                &[0x00, 0x01, 0x0A, 0x20, 0x22, 0x5C, 0x7E, 0x7F, 0x80, 0xFF]
            };
            let n = max_len.min(edge.len().max(min_len));
            (0..n).map(|i| edge[i % edge.len()]).collect()
        }
        _ => {
            if !corpus.is_empty()
                && (rng.next_u64() & 1) == 0
                && let TypedVal::Bytes(seed_bytes) =
                    &corpus[usize::try_from(rng.next_u64()).unwrap_or(0) % corpus.len()]
                && !seed_bytes.is_empty()
            {
                let mut mutated = seed_bytes.clone();
                let pos = usize::try_from(rng.next_u64()).unwrap_or(0) % mutated.len();
                mutated[pos] = if ascii {
                    0x20 + u8::try_from(rng.next_u64() % 95).unwrap_or(0)
                } else {
                    mutated[pos] ^ (1u8 << (rng.next_u64() & 7))
                };
                return mutated;
            }
            let n = rng.range_usize(min_len, max_len);
            (0..n)
                .map(|_| {
                    if ascii {
                        0x20 + u8::try_from(rng.next_u64() % 95).unwrap_or(0)
                    } else {
                        u8::try_from(rng.next_u64() & 0xFF).unwrap_or(0)
                    }
                })
                .collect()
        }
    }
}
