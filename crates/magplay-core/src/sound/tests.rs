use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// The system allocator, counting this thread's allocations: the callback's path must not
/// allocate. Per thread, because the test harness runs other tests at the same time.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call goes straight to the system allocator; only a count is added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // A thread that is ending has no thread-local any more; its count does not matter.
        let _ = ALLOCATIONS.try_with(|a| a.set(a.get() + 1));
        // SAFETY: the caller's contract is passed on unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is passed on unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn the_callbacks_path_does_not_allocate() {
    let (mut producer, consumer) = ring::ring(1024);
    let mut sink = NullAudioSink::new(consumer, 48_000);
    sink.set_running(Running::Yes);
    let mut out = vec![0.0f32; 256];
    producer.push(&vec![0.5; 512]);
    let before = ALLOCATIONS.with(Cell::get);
    // Three pulls of 256: 512 there, then 356, then 100 (an underrun).
    sink.pull(&mut out);
    producer.push(&[0.25; 100]);
    sink.pull(&mut out);
    sink.pull(&mut out);
    let _ = sink.played();
    let _ = sink.underruns();
    assert_eq!(ALLOCATIONS.with(Cell::get), before, "the callback's path allocated");
    assert_eq!(sink.underruns(), 1);
}

#[test]
fn the_null_sink_counts_frames_played_and_fills_the_rest_with_silence() {
    let (mut producer, consumer) = ring::ring(64);
    let mut sink = NullAudioSink::new(consumer, 44_100);
    assert_eq!(sink.rate(), 44_100);
    sink.set_running(Running::Yes);
    producer.push(&[1.0, -1.0, 0.5, -0.5]);
    let mut out = [9.0f32; 6];
    sink.pull(&mut out);
    assert_eq!(out.map(f32::to_bits), [1.0, -1.0, 0.5, -0.5, 0.0, 0.0].map(f32::to_bits));
    assert_eq!(sink.played(), 3, "three stereo frames, the silent one included");
    assert_eq!(sink.underruns(), 1);
}
