//! Headless, on a `ManualClock`, with decoding on the test's thread so it always keeps up.

use super::*;
use crate::clock::ManualClock;
use crate::command::{Command, Open, Seek};
use crate::fixture::Manifest;
use crate::media;
use crate::player::Player;
use std::time::Duration;

/// A player that has opened `name` with play, and a feed of that clip decoded in step.
fn playing(name: &str) -> (Player, ManualClock, FrameFeed, u64, (u64, u64)) {
    let manifest = Manifest::load();
    let clip = manifest.clip(name);
    let path = manifest.path_of(clip);
    let info = media::probe(&path).expect("probe");
    let rate = clip.rate().expect("rate");
    let clock = ManualClock::new();
    let mut player = Player::new(Box::new(clock.clone()));
    let open =
        Open { path: path.to_string_lossy().into_owned(), title: None, start_tc: None, frame: None, play: Some(true) };
    player.apply(&Command::Open(open)).expect("open");
    let opener: Opener = Box::new(move |from, span| {
        Ok(Box::new(VideoDecoder::open_span(&path, &info, from, span)?) as Box<dyn FrameSource>)
    });
    (player, clock, FrameFeed::new(opener), clip.frames(), (u64::from(rate.num()), u64::from(rate.den())))
}

/// When frame `n` starts, in nanoseconds since play began: rounded up, so it is due.
fn start_of(n: u64, (num, den): (u64, u64)) -> u64 {
    (n * den * 1_000_000_000).div_ceil(num)
}

/// Moves the clock to `nanos` since it started.
fn move_to(clock: &ManualClock, now: &mut u64, nanos: u64) {
    clock.advance(Duration::from_nanos(nanos - *now));
    *now = nanos;
}

#[test]
fn at_1x_every_frame_is_shown_once_in_order_at_every_rate() {
    for name in ["2397-g24.mp4", "25-g25.mp4", "2997-g30.mp4", "50-g50.mp4", "5994-g60.mp4"] {
        let (mut player, clock, mut feed, frames, rate) = playing(name);
        let (mut now, mut shown) = (0, Vec::new());
        for n in 0..frames {
            move_to(&clock, &mut now, start_of(n, rate));
            player.tick();
            // Twice per frame: a refresh between frames must show nothing new.
            shown.extend(feed.take_due(player.frame().expect("open")).map(|f| f.number().0));
            move_to(&clock, &mut now, start_of(n, rate) + (start_of(n + 1, rate) - start_of(n, rate)) / 2);
            player.tick();
            shown.extend(feed.take_due(player.frame().expect("open")).map(|f| f.number().0));
        }
        assert_eq!(shown, (0..frames).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn when_frames_are_late_the_one_due_is_shown_and_the_late_ones_passed_over() {
    let (mut player, clock, mut feed, _, rate) = playing("25-g25.mp4");
    let mut now = 0;
    assert_eq!(feed.take_due(player.frame().expect("open")).map(|f| f.number().0), Some(0));
    move_to(&clock, &mut now, start_of(5, rate));
    player.tick();
    assert_eq!(feed.take_due(player.frame().expect("open")).map(|f| f.number().0), Some(5));
}

#[test]
fn going_back_decodes_again_from_the_start() {
    let (mut player, clock, mut feed, frames, rate) = playing("25-g25.mp4");
    let mut now = 0;
    move_to(&clock, &mut now, start_of(frames + 10, rate));
    player.tick();
    let last = feed.take_due(player.frame().expect("open")).map(|f| f.number().0);
    assert_eq!(last, Some(frames - 1));
    // Play after the end starts again at frame 0.
    player.apply(&Command::Play).expect("play");
    assert_eq!(feed.take_due(player.frame().expect("open")).map(|f| f.number().0), Some(0));
}

#[test]
fn a_paused_frame_is_handed_out_once() {
    let (mut player, _, mut feed, _, _) = playing("25-g25.mp4");
    player.apply(&Command::Pause).expect("pause");
    let due = player.frame().expect("open");
    assert!(feed.take_due(due).is_some());
    assert!(feed.take_due(due).is_none());
}

/// A source that has a frame only every other time it is asked: decoding running behind.
struct Slow {
    decoder: VideoDecoder,
    ready: bool,
}

impl FrameSource for Slow {
    fn poll(&mut self) -> Polled {
        self.ready = !self.ready;
        if self.ready {
            self.decoder.poll()
        } else {
            Polled::NotYet
        }
    }
}

#[test]
fn while_decoding_is_behind_nothing_earlier_than_the_frame_due_is_shown() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = media::probe(&path).expect("probe");
    let opener: Opener = Box::new(move |_, _| {
        Ok(Box::new(Slow { decoder: VideoDecoder::open(&path, &info)?, ready: false }) as Box<dyn FrameSource>)
    });
    let mut feed = FrameFeed::new(opener);
    let mut shown = Vec::new();
    for _ in 0..20 {
        shown.extend(feed.take_due(FrameNumber(3)).map(|f| f.number().0));
    }
    assert_eq!(shown, [3]);
}

#[test]
fn decoding_that_cannot_start_is_tried_once_per_start_not_on_every_call() {
    use crate::error::{Error, ErrorCode};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    let tries = Arc::new(AtomicU32::new(0));
    let counted = Arc::clone(&tries);
    let opener: Opener = Box::new(move |_, _| {
        counted.fetch_add(1, Ordering::Relaxed);
        Err(Error::new(ErrorCode::DecodeFailed, "a test double: decoding never starts"))
    });
    let mut feed = FrameFeed::new(opener);
    for _ in 0..100 {
        assert!(feed.take_due(FrameNumber(5)).is_none());
    }
    assert_eq!(tries.load(Ordering::Relaxed), 1, "one try for 100 calls");
}

/// A test double: two frames of a real clip, then decoding fails.
struct FailsAfterTwo {
    decoder: VideoDecoder,
    given: u32,
}

impl FrameSource for FailsAfterTwo {
    fn poll(&mut self) -> Polled {
        self.given += 1;
        if self.given > 2 {
            return Polled::Failed(crate::error::Error::new(
                crate::error::ErrorCode::DecodeFailed,
                "a test double: the stream breaks",
            ));
        }
        self.decoder.poll()
    }
}

#[test]
fn a_failure_mid_clip_is_passed_on_once_and_the_last_good_frame_stays() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = media::probe(&path).expect("probe");
    let opener: Opener = Box::new(move |_, _| {
        Ok(Box::new(FailsAfterTwo { decoder: VideoDecoder::open(&path, &info)?, given: 0 }) as Box<dyn FrameSource>)
    });
    let mut feed = FrameFeed::new(opener);
    assert!(feed.take_failure().is_none());
    // Frame 5 is due; only 0 and 1 come, so 1 is shown, the newest there will be.
    assert_eq!(feed.take_due(FrameNumber(5)).map(|f| f.number().0), Some(1));
    assert_eq!(feed.take_failure().map(|e| e.code()), Some(crate::error::ErrorCode::DecodeFailed));
    assert!(feed.take_failure().is_none(), "once");
    assert!(feed.take_due(FrameNumber(6)).is_none());
    assert!(feed.take_failure().is_none(), "no second report while the frame due moves on");
}

#[test]
fn a_decode_thread_that_ends_without_a_word_is_a_failure() {
    let (sender, receiver) = std::sync::mpsc::sync_channel::<crate::media::decode::Decoded>(1);
    drop(sender);
    let mut source = receiver;
    assert!(matches!(source.poll(), Polled::Failed(_)));
}

#[test]
fn a_file_that_ends_before_its_last_frame_is_said_in_a_persons_words() {
    let manifest = Manifest::load();
    let clip = manifest.clip("broken-cut.mp4");
    let path = manifest.path_of(clip);
    let info = media::probe(&path).expect("probe");
    let expected = info.video.frames;
    let mut feed = FrameFeed::decoding(path.clone(), info.clone());
    // Ask past the end: the seek lands past the cut, where the file gives nothing.
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut failure = None;
    while failure.is_none() && std::time::Instant::now() < deadline {
        assert!(feed.take_due(FrameNumber(expected + 10)).is_none(), "nothing past the cut");
        failure = feed.take_failure();
        std::thread::yield_now();
    }
    let e = failure.expect("a failure");
    assert_eq!(e.message(), format!("the file gives no frame at {}; it may end before", expected - 1));
    // Decoding through from a frame before the cut finds the last good frame and the cut.
    let mut feed = FrameFeed::decoding(path, info);
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut last = None;
    while last.is_none() && std::time::Instant::now() < deadline {
        last = feed.take_due(FrameNumber(80)).map(|f| f.number().0);
        std::thread::yield_now();
    }
    assert_eq!(last, Some(80));
    let mut last = None;
    while last.is_none() && std::time::Instant::now() < deadline {
        last = feed.take_due(FrameNumber(80 + 40)).map(|f| f.number().0);
        std::thread::yield_now();
    }
    let last = last.expect("the last good frame");
    assert!(last + 1 < expected, "the clip is cut: {last} of {expected}");
    let e = feed.take_failure().expect("the cut is a failure");
    assert_eq!(e.code(), crate::error::ErrorCode::DecodeFailed);
    assert_eq!(e.message(), format!("the file ends at frame {last}, before its last frame ({})", expected - 1));
    assert!(feed.take_failure().is_none(), "once");
    assert!(feed.take_due(FrameNumber(expected + 11)).is_none());
    assert!(feed.take_failure().is_none(), "the closed decode channel is not a second failure");
}

#[test]
fn a_whole_clip_ending_is_no_failure() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g1.mp4"));
    let info = media::probe(&path).expect("probe");
    let expected = info.video.frames;
    let mut feed = FrameFeed::decoding(path, info);
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut last = None;
    while last.is_none() && std::time::Instant::now() < deadline {
        last = feed.take_due(FrameNumber(expected + 10)).map(|f| f.number().0);
        std::thread::yield_now();
    }
    assert_eq!(last, Some(expected - 1));
    assert!(feed.take_failure().is_none());
    assert!(feed.take_due(FrameNumber(expected + 11)).is_none());
    assert!(feed.take_failure().is_none());
}

/// A source that counts how often it is opened and how many frames it decodes.
struct Counted {
    decoder: VideoDecoder,
    decoded: Arc<std::sync::atomic::AtomicU32>,
}

impl FrameSource for Counted {
    fn poll(&mut self) -> Polled {
        self.decoded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.decoder.poll()
    }
}

#[test]
fn a_step_back_inside_the_cache_decodes_nothing_and_a_far_one_seeks() {
    use std::sync::atomic::{AtomicU32, Ordering};
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = media::probe(&path).expect("probe");
    let opens = Arc::new(AtomicU32::new(0));
    let decoded = Arc::new(AtomicU32::new(0));
    let (o, d) = (Arc::clone(&opens), Arc::clone(&decoded));
    let opener: Opener = Box::new(move |from, span| {
        o.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Counted { decoder: VideoDecoder::open_span(&path, &info, from, span)?, decoded: Arc::clone(&d) })
            as Box<dyn FrameSource>)
    });
    let mut feed = FrameFeed::new(opener);
    // Play 0 to 60: every frame once.
    for n in 0..=60 {
        assert_eq!(feed.take_due(FrameNumber(n)).map(|f| f.number().0), Some(n));
    }
    assert_eq!(opens.load(Ordering::Relaxed), 1);
    let decoded_so_far = decoded.load(Ordering::Relaxed);
    assert_eq!(feed.cached(), 61);
    // Step back across a GOP edge and forward again: all from the cache.
    for n in [59, 50, 49, 25, 24, 10, 11, 60] {
        assert_eq!(feed.take_due(FrameNumber(n)).map(|f| f.number().0), Some(n));
    }
    assert_eq!(opens.load(Ordering::Relaxed), 1, "no new decoder");
    assert_eq!(decoded.load(Ordering::Relaxed), decoded_so_far, "nothing decoded");
    // The same frame asked twice is handed out once.
    assert!(feed.take_due(FrameNumber(60)).is_none());
    // Far ahead, outside the cache: a seek, and the frames between are not decoded through.
    assert_eq!(feed.take_due(FrameNumber(140)).map(|f| f.number().0), Some(140));
    assert_eq!(opens.load(Ordering::Relaxed), 2, "a seek");
    assert!(decoded.load(Ordering::Relaxed) - decoded_so_far < 40, "from the keyframe at 125, not from 61");
}

#[test]
fn backwards_every_frame_comes_out_in_falling_order_across_gop_edges() {
    use crate::command::Rate;
    for name in ["25-g1.mp4", "25-g25.mp4", "25-g250.mp4"] {
        let (mut player, clock, mut feed, frames, rate) = playing(name);
        let mut now = 0;
        // To the end, then back at -1x from the last frame.
        move_to(&clock, &mut now, start_of(frames + 10, rate));
        player.tick();
        assert_eq!(feed.take_due(player.frame().expect("open")).map(|f| f.number().0), Some(frames - 1));
        player.apply(&Command::Rate { value: Rate::Back1 }).expect("-1x");
        feed.set_direction(Direction::Back);
        let from = now;
        assert!(feed.take_due(player.frame().expect("open")).is_none(), "{name}: the last frame is on screen already");
        let mut shown = Vec::new();
        for n in 1..frames {
            move_to(&clock, &mut now, from + start_of(n, rate));
            player.tick();
            shown.push(feed.take_due(player.frame().expect("open")).map(|f| f.number().0));
            // A refresh between frames shows nothing new.
            move_to(&clock, &mut now, from + start_of(n, rate) + (start_of(n + 1, rate) - start_of(n, rate)) / 2);
            player.tick();
            let between = feed.take_due(player.frame().expect("open"));
            assert!(
                between.is_none(),
                "{name}: between frames at {n}: due {:?}, got {:?}, shown {:?}",
                player.frame(),
                between.map(|f| f.number()),
                shown.last()
            );
        }
        let want: Vec<Option<u64>> = (0..frames - 1).rev().map(Some).collect();
        assert_eq!(shown, want, "{name}");
        // Forward again from frame 0: in order out of the cache and the decoder.
        player.apply(&Command::Rate { value: Rate::Forward1 }).expect("1x");
        feed.set_direction(Direction::Forward);
        let from = now;
        let mut forward = Vec::new();
        for n in 0..30 {
            move_to(&clock, &mut now, from + start_of(n, rate));
            player.tick();
            forward.extend(feed.take_due(player.frame().expect("open")).map(|f| f.number().0));
        }
        assert_eq!(forward, (1..30).collect::<Vec<_>>(), "{name}: forward after reverse (frame 0 is on screen)");
    }
}

#[test]
fn backwards_a_group_still_being_decoded_is_waited_for_and_frames_gone_by_are_passed_over() {
    use std::sync::atomic::{AtomicU32, Ordering};
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = media::probe(&path).expect("probe");
    let opens = Arc::new(AtomicU32::new(0));
    let o = Arc::clone(&opens);
    // Decoding on a thread, as in the player, so a group takes time.
    let opener: Opener = Box::new(move |from, span| {
        o.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(decode::spawn_span(path.clone(), &info, from, span, AHEAD)?) as Box<dyn FrameSource>)
    });
    let mut feed = FrameFeed::new(opener);
    feed.set_direction(Direction::Back);
    // Frame 60 (keyframe 50): the group 50..=60 is decoded; 60 comes when decoded.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut got = None;
    while got.is_none() && std::time::Instant::now() < deadline {
        got = feed.take_due(FrameNumber(60));
        std::thread::yield_now();
    }
    assert_eq!(got.map(|f| f.number().0), Some(60));
    assert_eq!(opens.load(Ordering::Relaxed), 1);
    // 59 down to 50 are in the cache at once, in any order asked; meanwhile the group
    // before (25 to 49) is decoded ahead, once the first group has ended.
    for n in (50..60).rev() {
        assert_eq!(feed.take_due(FrameNumber(n)).map(|f| f.number().0), Some(n), "frame {n} from the cache");
    }
    while opens.load(Ordering::Relaxed) < 2 && std::time::Instant::now() < deadline {
        assert_eq!(feed.take_due(FrameNumber(50)).map(|f| f.number().0), Some(50));
        std::thread::yield_now();
    }
    assert_eq!(opens.load(Ordering::Relaxed), 2, "the group before is decoded ahead");
    // 49 comes from that group, when it is decoded; 45 and the keyframe 25 with it.
    let mut got = None;
    while got.is_none() && std::time::Instant::now() < deadline {
        got = feed.take_due(FrameNumber(49));
        std::thread::yield_now();
    }
    assert_eq!(got.map(|f| f.number().0), Some(49));
    assert_eq!(opens.load(Ordering::Relaxed), 2, "no new decoder: the group ahead holds 49");
    assert_eq!(feed.take_due(FrameNumber(45)).map(|f| f.number().0), Some(45), "from the cache");
    assert_eq!(feed.take_due(FrameNumber(25)).map(|f| f.number().0), Some(25), "the group's keyframe is in the cache");
    // And the group before that is being decoded ahead in turn.
    while opens.load(Ordering::Relaxed) < 3 && std::time::Instant::now() < deadline {
        assert_eq!(feed.take_due(FrameNumber(25)).map(|f| f.number().0), Some(25));
        std::thread::yield_now();
    }
    assert_eq!(opens.load(Ordering::Relaxed), 3, "the next group is decoded ahead in turn");
}

/// A steady reverse at one frame every 40 ms never waits at a group's edge: the group
/// before is decoded (a few milliseconds) while the cache serves the one it is in.
#[test]
fn backwards_at_a_steady_pace_the_edge_of_a_group_shows_no_wait() {
    let manifest = Manifest::load();
    let path = manifest.path_of(manifest.clip("25-g25.mp4"));
    let info = media::probe(&path).expect("probe");
    let opener: Opener = Box::new(move |from, span| {
        Ok(Box::new(decode::spawn_span(path.clone(), &info, from, span, AHEAD)?) as Box<dyn FrameSource>)
    });
    let mut feed = FrameFeed::new(opener);
    feed.set_direction(Direction::Back);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut got = None;
    while got.is_none() && std::time::Instant::now() < deadline {
        got = feed.take_due(FrameNumber(74));
        std::thread::yield_now();
    }
    assert_eq!(got.map(|f| f.number().0), Some(74));
    // 73 down to 1: every frame at once, across the edges at 50 and 25.
    let mut missed = Vec::new();
    for n in (1..74).rev() {
        // §7 allowed: the pace itself is the test; polling would give the group ahead no time
        std::thread::sleep(Duration::from_millis(40));
        if feed.take_due(FrameNumber(n)).map(|f| f.number().0) != Some(n) {
            missed.push(n);
        }
    }
    assert!(missed.is_empty(), "frames not ready at their time: {missed:?}");
}

/// Playing out of the cache into frames the decoder has gone past must start the decoder
/// again: without that the picture froze at the cache's end on a real screen.
#[test]
fn playing_past_the_end_of_the_cache_starts_decoding_there_instead_of_freezing() {
    let (mut player, clock, mut feed, _, rate) = playing("25-g250.mp4");
    let mut now = 0;
    // Plays `count` frames from where the picture is (that frame is on screen already).
    let play_through = |player: &mut Player, feed: &mut FrameFeed, now: &mut u64, from: u64, count: u64| {
        let start = *now;
        let mut got = Vec::new();
        for n in 1..=count {
            move_to(&clock, now, start + start_of(n, rate));
            player.tick();
            got.extend(feed.take_due(player.frame().expect("open")).map(|f| f.number().0));
        }
        assert_eq!(got, (from + 1..=from + count).collect::<Vec<_>>(), "from {from}");
    };
    assert_eq!(feed.take_due(FrameNumber(0)).map(|f| f.number().0), Some(0));
    // 1. Play a second from frame 0, pause: frames 0 to 24 are in the cache.
    play_through(&mut player, &mut feed, &mut now, 0, 25);
    player.apply(&Command::Pause).expect("pause");
    // 2. Seek to 150, play a second, pause: the decoder is at about 175.
    player.apply(&Command::Seek(Seek { frame: Some(FrameNumber(150)), seconds: None, tc: None })).expect("seek");
    assert_eq!(feed.take_due(FrameNumber(150)).map(|f| f.number().0), Some(150));
    player.apply(&Command::Play).expect("play");
    play_through(&mut player, &mut feed, &mut now, 150, 25);
    player.apply(&Command::Pause).expect("pause");
    // 3. Seek to 10 and play on: out of the cache to 24, and the decoder must give 25 on.
    player.apply(&Command::Seek(Seek { frame: Some(FrameNumber(10)), seconds: None, tc: None })).expect("seek");
    assert_eq!(feed.take_due(FrameNumber(10)).map(|f| f.number().0), Some(10));
    player.apply(&Command::Play).expect("play");
    play_through(&mut player, &mut feed, &mut now, 10, 60);
}
