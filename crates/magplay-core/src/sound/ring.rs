//! A ring of samples between the mixing thread and the audio callback (build plan M2.3).
//!
//! One writer, one reader, no locks and no allocation after it is made: the callback must
//! never wait or allocate (design philosophy; PLAN §3). Every slot is an atomic, so the ring
//! needs no `unsafe` and no crate. At 96 000 samples a second (stereo at 48 kHz) the atomics
//! cost nothing that matters.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

struct Shared {
    slots: Box<[AtomicU32]>,
    /// Samples written so far, ever.
    written: AtomicU64,
    /// Samples read so far, ever.
    read: AtomicU64,
}

impl Shared {
    fn capacity(&self) -> u64 {
        self.slots.len() as u64
    }
}

/// The writing end: the mixer's.
pub struct Producer {
    shared: Arc<Shared>,
}

/// The reading end: the callback's.
pub struct Consumer {
    shared: Arc<Shared>,
}

/// A ring holding `capacity` samples, as its two ends.
///
/// # Panics
///
/// With a capacity of 0.
#[must_use]
pub fn ring(capacity: usize) -> (Producer, Consumer) {
    assert!(capacity > 0, "a ring holds at least one sample");
    let slots = (0..capacity).map(|_| AtomicU32::new(0)).collect();
    let shared = Arc::new(Shared { slots, written: AtomicU64::new(0), read: AtomicU64::new(0) });
    (Producer { shared: Arc::clone(&shared) }, Consumer { shared })
}

impl Producer {
    /// How many samples can be written now.
    #[must_use]
    pub fn free(&self) -> usize {
        let s = &self.shared;
        let held = s.written.load(Ordering::Acquire) - s.read.load(Ordering::Acquire);
        usize::try_from(s.capacity() - held).unwrap_or(usize::MAX)
    }

    /// Writes as many of `samples` as fit; how many were written.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        let s = &self.shared;
        let count = samples.len().min(self.free());
        let start = s.written.load(Ordering::Relaxed);
        let capacity = s.capacity();
        for (i, &sample) in (0u64..).zip(&samples[..count]) {
            let at = usize::try_from((start + i) % capacity).unwrap_or(0);
            s.slots[at].store(sample.to_bits(), Ordering::Relaxed);
        }
        s.written.store(start + count as u64, Ordering::Release);
        count
    }

    /// How many samples the ring holds in all.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.shared.slots.len()
    }

    /// Samples written so far, ever.
    #[must_use]
    pub fn written(&self) -> u64 {
        self.shared.written.load(Ordering::Acquire)
    }
}

impl Consumer {
    /// How many samples can be read now.
    #[must_use]
    pub fn available(&self) -> usize {
        let s = &self.shared;
        usize::try_from(s.written.load(Ordering::Acquire) - s.read.load(Ordering::Acquire)).unwrap_or(usize::MAX)
    }

    /// Reads as many samples as there are into `out`, from its start; how many were read.
    /// The rest of `out` is not touched: the caller fills it with silence if it must.
    pub fn pop(&mut self, out: &mut [f32]) -> usize {
        let s = &self.shared;
        let count = out.len().min(self.available());
        let start = s.read.load(Ordering::Relaxed);
        let capacity = s.capacity();
        for (i, slot) in (0u64..).zip(&mut out[..count]) {
            let at = usize::try_from((start + i) % capacity).unwrap_or(0);
            *slot = f32::from_bits(s.slots[at].load(Ordering::Relaxed));
        }
        s.read.store(start + count as u64, Ordering::Release);
        count
    }

    /// Samples read so far, ever: the audio clock's count.
    #[must_use]
    pub fn read(&self) -> u64 {
        self.shared.read.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_comes_out_in_order_around_the_end() {
        let (mut p, mut c) = ring(5);
        assert_eq!(p.push(&[1.0, 2.0, 3.0]), 3);
        let mut out = [0.0; 2];
        assert_eq!(c.pop(&mut out), 2);
        assert_eq!(out.map(f32::to_bits), [1.0, 2.0].map(f32::to_bits));
        // Wraps: 4 free, 3 written past the end.
        assert_eq!(p.push(&[4.0, 5.0, 6.0, 7.0, 8.0]), 4);
        let mut out = [0.0; 8];
        assert_eq!(c.pop(&mut out), 5);
        let bits: Vec<u32> = out.iter().map(|v| v.to_bits()).collect();
        assert_eq!(bits, [3.0, 4.0, 5.0, 6.0, 7.0, 0.0, 0.0, 0.0].map(f32::to_bits), "the rest is not touched");
    }

    #[test]
    fn a_full_ring_takes_nothing_and_an_empty_one_gives_nothing() {
        let (mut p, mut c) = ring(2);
        assert_eq!(p.push(&[1.0, 2.0, 3.0]), 2);
        assert_eq!(p.free(), 0);
        assert_eq!(p.push(&[9.0]), 0);
        let mut out = [0.0; 3];
        assert_eq!(c.pop(&mut out), 2);
        assert_eq!(c.pop(&mut out), 0);
        assert_eq!(c.available(), 0);
    }

    #[test]
    fn the_counts_never_reset() {
        let (mut p, mut c) = ring(3);
        let mut out = [0.0; 3];
        for _ in 0..1000 {
            p.push(&[1.0, 1.0]);
            c.pop(&mut out);
        }
        assert_eq!(p.written(), 2000);
        assert_eq!(c.read(), 2000);
    }

    #[test]
    fn a_writer_and_a_reader_on_two_threads_agree() {
        let (mut p, mut c) = ring(64);
        let writer = std::thread::spawn(move || {
            let mut next = 0usize;
            while next < 10_000 {
                let batch: Vec<f32> = (next..(next + 7).min(10_000)).map(|n| n as f32).collect();
                let n = p.push(&batch);
                next += n;
                if n == 0 {
                    std::thread::yield_now();
                }
            }
        });
        let mut got = Vec::new();
        let mut out = [0.0; 13];
        while got.len() < 10_000 {
            let n = c.pop(&mut out);
            got.extend_from_slice(&out[..n]);
            if n == 0 {
                std::thread::yield_now();
            }
        }
        writer.join().expect("the writer");
        assert!(got.iter().enumerate().all(|(i, &v)| v.to_bits() == (i as f32).to_bits()));
    }
}
