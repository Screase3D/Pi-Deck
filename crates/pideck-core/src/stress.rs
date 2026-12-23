//! A test that heats the processor and checks its arithmetic. An unstable
//! clock shows up as a wrong result long before the system crashes.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Different starting points, so that the cores do not all do the same.
const SEEDS: [u64; 4] = [
    0x9e37_79b9_7f4a_7c15,
    0xd1b5_4a32_d192_ed03,
    0x94d0_49bb_1331_11eb,
    0x2545_f491_4f6c_dd1d,
];

/// Results on a machine at its regular clock.
const EXPECTED: [u64; 4] = [
    0x7a44_a491_2bd9_606a,
    0xd02b_38dc_8874_9a81,
    0xbbd1_d78e_2f90_fe63,
    0x81a6_bb0d_1771_f89b,
];

const MATRIX: usize = 96;
const MEMORY_WORDS: usize = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Passed,
    /// The processor calculated something wrong.
    Errors,
    /// The deck did not survive the test.
    Crashed,
    /// Slowed down because of the temperature.
    TooHot,
    /// The supply could not keep up.
    LowVoltage,
    /// Stopped by the user.
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StressStatus {
    pub running: bool,
    pub seconds: u32,
    pub elapsed: u32,
    /// Blocks of calculations that were checked.
    pub rounds: u64,
    pub errors: u64,
    pub peak_c: Option<f32>,
    pub verdict: Option<Verdict>,
}

fn step(x: &mut u64) -> u64 {
    // xorshift64*
    *x ^= *x >> 12;
    *x ^= *x << 25;
    *x ^= *x >> 27;
    x.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

/// Memory of one core, reused for every round.
pub struct Bench {
    memory: Vec<u64>,
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            memory: vec![0; MEMORY_WORDS],
            a: vec![0.0; MATRIX * MATRIX],
            b: vec![0.0; MATRIX * MATRIX],
            c: vec![0.0; MATRIX * MATRIX],
        }
    }
}

impl Bench {
    /// One round: floating point, memory and integers, summed up in a number
    /// that is the same on every correct processor.
    pub fn round(&mut self, seed: u64) -> u64 {
        let mut x = seed;

        for v in self.a.iter_mut().chain(&mut self.b) {
            // Between -1 and 1 with a full mantissa.
            *v = (step(&mut x) >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
        }
        for _ in 0..3 {
            self.c.fill(0.0);
            for i in 0..MATRIX {
                for k in 0..MATRIX {
                    let factor = self.a[i * MATRIX + k];
                    let from = &self.b[k * MATRIX..(k + 1) * MATRIX];
                    let to = &mut self.c[i * MATRIX..(i + 1) * MATRIX];
                    for (t, f) in to.iter_mut().zip(from) {
                        *t += factor * f;
                    }
                }
            }
            for (a, c) in self.a.iter_mut().zip(&self.c) {
                *a = c * 0.25;
            }
        }
        let mut sum = self
            .c
            .iter()
            .fold(0u64, |s, v| s.rotate_left(5) ^ v.to_bits());

        for word in &mut self.memory {
            *word = step(&mut x);
        }
        // Every word decides where to read next, so nothing can be prepared.
        let mut at = sum as usize % MEMORY_WORDS;
        for _ in 0..MEMORY_WORDS / 4 {
            sum = sum.rotate_left(7).wrapping_add(self.memory[at]);
            at = (self.memory[at] ^ sum) as usize % MEMORY_WORDS;
        }

        let mut hash = Sha256::new();
        for block in self.memory.chunks(1024).take(96) {
            for word in block {
                hash.update(word.to_le_bytes());
            }
        }
        let hash = hash.finalize();
        let head: [u8; 8] = hash[..8].try_into().unwrap_or_default();
        sum ^ u64::from_le_bytes(head)
    }
}

/// Counts what the cores have done so far.
#[derive(Default)]
pub struct Tally {
    pub rounds: AtomicU64,
    pub errors: AtomicU64,
}

/// Keeps all cores busy for a while and compares every result.
pub fn run(duration: Duration, tally: &Tally, stop: &AtomicBool) {
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    let end = Instant::now() + duration;
    std::thread::scope(|scope| {
        for core in 0..cores {
            scope.spawn(move || {
                let mut bench = Bench::default();
                let mut turn = core;
                while Instant::now() < end && !stop.load(Ordering::Relaxed) {
                    let which = turn % SEEDS.len();
                    let right = bench.round(SEEDS[which]) == EXPECTED[which];
                    tally.rounds.fetch_add(1, Ordering::Relaxed);
                    if !right {
                        tally.errors.fetch_add(1, Ordering::Relaxed);
                    }
                    turn += 1;
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_the_known_ones() {
        let mut bench = Bench::default();
        let results = SEEDS.map(|seed| bench.round(seed));
        assert_eq!(results, EXPECTED, "{results:#x?}");
        // What was in the memory before does not matter.
        assert_eq!(bench.round(SEEDS[0]), EXPECTED[0]);
    }

    #[test]
    fn a_single_wrong_bit_changes_the_result() {
        let mut bench = Bench::default();
        assert_ne!(bench.round(SEEDS[0] ^ 1), EXPECTED[0]);
    }

    #[test]
    fn stops_when_asked() {
        let tally = Tally::default();
        let started = Instant::now();
        run(Duration::from_secs(60), &tally, &AtomicBool::new(true));
        assert!(started.elapsed() < Duration::from_secs(20));
        run(Duration::from_millis(500), &tally, &AtomicBool::new(false));
        assert!(tally.rounds.load(Ordering::Relaxed) > 0);
        assert_eq!(tally.errors.load(Ordering::Relaxed), 0);
    }
}
