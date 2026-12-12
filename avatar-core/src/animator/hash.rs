//! Hash maps keyed by target ids and state ids, which the animator builds and probes many times a frame: std's
//! default SipHash cost a third of a frame's animation.

use std::hash::{BuildHasherDefault, Hasher};

pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Fx>>;
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<Fx>>;

#[derive(Default)]
pub struct Fx(u64);

const K: u64 = 0xf135_7aea_2e62_a9c5;

impl Fx {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(26) ^ word).wrapping_mul(K);
    }
}

impl Hasher for Fx {
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let mut tail = [0; 8];
        tail[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
        self.add(u64::from_le_bytes(tail) ^ bytes.len() as u64);
    }
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    fn write_u16(&mut self, i: u16) {
        self.add(i as u64);
    }
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
}

/// A 128-bit digest of a stream of words, which stands in for the stream when two are compared: a frame compares
/// what its blend reads with what an earlier one read without writing either out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Digest(u64, u64);

const K2: u64 = 0x9e37_79b9_7f4a_7c15;

impl Default for Digest {
    fn default() -> Digest {
        Digest(0x243f_6a88_85a3_08d3, 0x1319_8a2e_0370_7344)
    }
}

fn avalanche(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Digest {
    pub fn word(&mut self, w: u32) {
        self.0 = (self.0.rotate_left(26) ^ w as u64).wrapping_mul(K);
        self.1 = (self.1.rotate_left(37) ^ w as u64).wrapping_mul(K2);
    }

    pub fn words(&mut self, ws: impl IntoIterator<Item = u32>) {
        ws.into_iter().for_each(|w| self.word(w));
    }

    /// Adds a set of pairs whatever order it is visited in.
    pub fn unordered(&mut self, pairs: impl IntoIterator<Item = (u32, u32)>) {
        let (mut n, mut a, mut b) = (0u32, 0u64, 0u64);
        for (x, y) in pairs {
            let v = (x as u64) << 32 | y as u64;
            n += 1;
            a = a.wrapping_add(avalanche(v ^ K));
            b = b.wrapping_add(avalanche(v ^ K2));
        }
        self.words([n, a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32]);
    }

    pub fn finish(&self) -> Digest {
        Digest(avalanche(self.0), avalanche(self.1 ^ self.0))
    }
}
