use super::*;
use crate::fixture::Manifest;
use crate::media::decode::VideoDecoder;
use crate::media::probe;

/// The first `count` frames of `25-g1.mp4`, shared.
fn frames(count: usize) -> Vec<Arc<VideoFrame>> {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let info = probe(&path).expect("probe");
    let mut decoder = VideoDecoder::open(&path, &info).expect("open");
    (0..count).map(|_| Arc::new(decoder.next_frame().expect("frame").expect("a frame"))).collect()
}

#[test]
fn a_frame_in_the_cache_comes_back_as_itself_and_the_bytes_are_counted() {
    let frames = frames(3);
    let one = frames[0].bytes();
    assert!(one >= 568 * 320 * 3 / 2, "a 568x320 4:2:0 frame is at least {} bytes, not {one}", 568 * 320 * 3 / 2);
    let mut cache = FrameCache::new(one * 10);
    for f in &frames {
        cache.insert(f, FrameNumber(0));
    }
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.bytes(), 3 * one);
    assert!(Arc::ptr_eq(&cache.get(FrameNumber(1)).expect("kept"), &frames[1]), "shared, not copied");
    assert!(cache.get(FrameNumber(3)).is_none());
    cache.insert(&frames[1], FrameNumber(0));
    assert_eq!(cache.len(), 3, "the same frame twice is kept once");
}

#[test]
fn over_the_limit_the_frames_furthest_from_the_position_go_first() {
    let frames = frames(10);
    let one = frames[0].bytes();
    let mut cache = FrameCache::new(one * 5);
    for f in &frames {
        cache.insert(f, FrameNumber(9));
    }
    assert_eq!(cache.len(), 5);
    assert!((5..10).all(|n| cache.has(FrameNumber(n))), "the five nearest 9");
    // Now around frame 2: inserting 0 again pushes out the far end.
    cache.insert(&frames[0], FrameNumber(2));
    assert!(cache.has(FrameNumber(0)) && !cache.has(FrameNumber(9)));
    assert!(cache.bytes() <= one * 5);
}

#[test]
fn a_frame_larger_than_the_limit_is_not_kept() {
    let frames = frames(1);
    let mut cache = FrameCache::new(frames[0].bytes() - 1);
    cache.insert(&frames[0], FrameNumber(0));
    assert!(cache.is_empty());
    cache.clear();
    assert_eq!(cache.bytes(), 0);
}
