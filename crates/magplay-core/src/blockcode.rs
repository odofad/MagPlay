//! Reads the frame number a fixture clip carries as a block code (testing guidelines §5).
//!
//! Test support: tests check the frame on screen by this code, never by the index the
//! code under test computed. The code is 16 squares in a row, white for 1 and black for 0:
//! 1, 0, then 13 bits of the frame number (highest first), then a bit that makes the number
//! of white squares among the last 14 even. The middle of each square is read, and white and
//! black are taken from the first two squares, so it reads at any brightness scale (8 or
//! 10 bits) and survives a 320p H.264 encode.

use crate::time::FrameNumber;

/// How many squares the code has.
const SQUARES: u32 = 16;

/// Where a clip's block code is: its left and top edge and the size of a square, in pixels
/// (the manifest's `code` key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodePlace {
    /// The left edge of the first square.
    pub left: u32,
    /// The top edge of the squares.
    pub top: u32,
    /// The side of a square.
    pub square: u32,
}

/// The frame number in the block code at `place`, or `None` if it does not read: the start
/// squares are not white then black, the parity is wrong, or `luma` has no value there.
///
/// `luma(x, y)` gives the brightness (the Y sample) at a pixel, at any bit depth.
pub fn read(place: CodePlace, luma: impl Fn(u32, u32) -> Option<u32>) -> Option<FrameNumber> {
    let y = place.top + place.square / 2;
    let sample = |i: u32| luma(place.left + i * place.square + place.square / 2, y);
    let white = sample(0)?;
    let black = sample(1)?;
    if white <= black {
        return None;
    }
    let middle = (white + black) / 2;
    let mut bits = Vec::with_capacity(14);
    for i in 2..SQUARES {
        bits.push(sample(i)? > middle);
    }
    let ones = bits.iter().filter(|&&b| b).count();
    if ones % 2 != 0 {
        return None;
    }
    let number = bits[..13].iter().fold(0u64, |n, &b| (n << 1) | u64::from(b));
    Some(FrameNumber(number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{Manifest, ManifestClip};
    use ffmpeg_next as ff;

    /// A drawn code: the 16 squares' brightness for frame `n`; `Flip::Yes` breaks its parity.
    fn drawn(n: u64, flip_parity: Flip) -> Vec<u32> {
        let mut bits = vec![true, false];
        bits.extend((0..13).rev().map(|i| n >> i & 1 == 1));
        let ones = bits[2..].iter().filter(|&&b| b).count();
        bits.push((ones % 2 == 1) != (flip_parity == Flip::Yes));
        bits.into_iter().map(|b| if b { 235 } else { 16 }).collect()
    }

    #[derive(PartialEq)]
    enum Flip {
        No,
        Yes,
    }

    fn read_drawn(squares: &[u32]) -> Option<FrameNumber> {
        let place = CodePlace { left: 10, top: 5, square: 4 };
        read(place, |x, y| {
            let i = usize::try_from(x.checked_sub(10)? / 4).ok()?;
            (5..9).contains(&y).then(|| squares.get(i).copied()).flatten()
        })
    }

    #[test]
    fn a_drawn_code_reads_as_its_number() {
        for n in [0, 1, 2, 24, 255, 1000, 4096, 8191] {
            assert_eq!(read_drawn(&drawn(n, Flip::No)), Some(FrameNumber(n)), "{n}");
        }
    }

    #[test]
    fn a_broken_code_does_not_read() {
        assert_eq!(read_drawn(&drawn(7, Flip::Yes)), None, "wrong parity");
        let mut swapped = drawn(7, Flip::No);
        swapped.swap(0, 1);
        assert_eq!(read_drawn(&swapped), None, "start squares black then white");
        assert_eq!(read_drawn(&[235, 16, 235]), None, "squares missing");
    }

    /// Every frame of `clip`, in presentation order, read by its block code.
    fn codes_of(manifest: &Manifest, clip: &ManifestClip) -> Vec<Option<FrameNumber>> {
        ff::init().expect("FFmpeg initialises");
        let path = manifest.path_of(clip);
        let mut input = ff::format::input(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let stream = input.streams().best(ff::media::Type::Video).expect("a video stream");
        let index = stream.index();
        let context = ff::codec::context::Context::from_parameters(stream.parameters()).expect("parameters");
        let mut decoder = context.decoder().video().expect("a video decoder");
        let place = clip.code_place().expect("a code key");
        let mut codes = Vec::new();
        let mut frame = ff::frame::Video::empty();
        let mut drain = |decoder: &mut ff::decoder::Video, codes: &mut Vec<_>| {
            while decoder.receive_frame(&mut frame).is_ok() {
                codes.push(read(place, |x, y| luma_at(&frame, x, y)));
            }
        };
        for (stream, packet) in input.packets() {
            if stream.index() == index {
                decoder.send_packet(&packet).expect("a packet decodes");
                drain(&mut decoder, &mut codes);
            }
        }
        decoder.send_eof().expect("end of stream");
        drain(&mut decoder, &mut codes);
        codes
    }

    /// The Y sample at a pixel of an 8-bit or 10-bit (little-endian) frame.
    fn luma_at(frame: &ff::frame::Video, x: u32, y: u32) -> Option<u32> {
        if x >= frame.width() || y >= frame.height() {
            return None;
        }
        let row = usize::try_from(y).ok()? * frame.stride(0);
        let x = usize::try_from(x).ok()?;
        let data = frame.data(0);
        match frame.format() {
            ff::format::Pixel::YUV420P10LE => {
                let i = row + 2 * x;
                Some(u32::from(u16::from_le_bytes([*data.get(i)?, *data.get(i + 1)?])))
            }
            _ => data.get(row + x).map(|&v| u32::from(v)),
        }
    }

    #[test]
    fn every_frame_of_the_gop_1_fixtures_reads_as_its_number() {
        let manifest = Manifest::load();
        for name in ["2397-g1.mp4", "25-g1.mp4", "2997-g1.mp4", "50-g1.mp4", "5994-g1.mp4", "hq-hevc10.mp4"] {
            let clip = manifest.clip(name);
            let codes = codes_of(&manifest, clip);
            let want: Vec<_> = (0..clip.frames()).map(|n| Some(FrameNumber(n))).collect();
            assert_eq!(codes, want, "{name}");
        }
    }
}
