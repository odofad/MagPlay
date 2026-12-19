use super::*;
use magplay_core::fixture::Manifest;
use magplay_core::media::decode::{VideoDecoder, VideoFrame};
use magplay_core::media::{self, Tagged};

const BT709_LIMITED: Colour = Colour { matrix: Matrix::Bt709, range: Range::Limited, tagged: Tagged::Yes };

fn near(got: [f64; 3], want: [f64; 3], within: f64) -> bool {
    got.iter().zip(want).all(|(g, w)| (g - w).abs() <= within)
}

#[test]
fn limited_range_black_and_white_are_16_and_235() {
    let eight = Conversion::of(BT709_LIMITED, PixelLayout::Yuv420);
    assert!(near(eight.rgb([16, 128, 128]), [0.0; 3], 1e-3));
    assert!(near(eight.rgb([235, 128, 128]), [255.0; 3], 1e-3));
    let ten = Conversion::of(BT709_LIMITED, PixelLayout::Yuv420Ten);
    assert!(near(ten.rgb([64, 512, 512]), [0.0; 3], 1e-3));
    assert!(near(ten.rgb([940, 512, 512]), [255.0; 3], 1e-3));
}

#[test]
fn full_range_black_and_white_are_0_and_255() {
    let full = Colour { range: Range::Full, ..BT709_LIMITED };
    let eight = Conversion::of(full, PixelLayout::Yuv420);
    assert!(near(eight.rgb([0, 128, 128]), [0.0; 3], 1e-3));
    assert!(near(eight.rgb([255, 128, 128]), [255.0; 3], 1e-3));
}

#[test]
fn the_uniform_is_five_rows_of_four_floats() {
    assert_eq!(Conversion::of(BT709_LIMITED, PixelLayout::Yuv420).bytes().len(), 5 * 4 * 4);
}

/// Frame 1 of a clip: frame 0 is a flash frame, white all over.
fn second_frame(path: &std::path::Path, info: &media::MediaInfo) -> VideoFrame {
    let mut decoder = VideoDecoder::open(path, info).expect("open");
    decoder.next_frame().expect("frame 0").expect("frame 0");
    decoder.next_frame().expect("frame 1").expect("frame 1")
}

/// A sample's code value; 10-bit samples are two bytes, little-endian.
fn code(frame: &VideoFrame, plane: usize, x: u32, y: u32) -> u32 {
    let plane = frame.plane(plane).expect("plane");
    let (x, y) = (usize::try_from(x).expect("x"), usize::try_from(y).expect("y"));
    match frame.layout() {
        PixelLayout::Yuv420 => u32::from(plane.data[y * plane.stride + x]),
        PixelLayout::Yuv420Ten => {
            let at = y * plane.stride + 2 * x;
            u32::from(u16::from_le_bytes([plane.data[at], plane.data[at + 1]]))
        }
    }
}

#[test]
fn every_bar_of_every_colour_fixture_comes_back_as_its_rgb() {
    let manifest = Manifest::load();
    let mut checked = 0;
    for clip in manifest.clips().iter().filter(|c| c.value("bars").is_some()) {
        let path = manifest.path_of(clip);
        let info = media::probe(&path).expect("probe");
        let frame = second_frame(&path, &info);
        let conversion = Conversion::of(info.video.colour, frame.layout());
        let bars = clip.value("bars").expect("bars");
        let mut words = bars.split(' ');
        let (width, height) = words.next().and_then(|s| s.split_once('x')).expect("WxH");
        let (width, height): (u32, u32) = (width.parse().expect("width"), height.parse().expect("height"));
        for (i, hex) in (0u32..).zip(words) {
            let want = [0, 2, 4].map(|at| f64::from(u8::from_str_radix(&hex[at..at + 2], 16).expect("hex")));
            // The bar's middle, away from its edges, where chroma is shared with its neighbour.
            let (x, y) = (i * width + width / 2, height / 2);
            let got =
                conversion.rgb([code(&frame, 0, x, y), code(&frame, 1, x / 2, y / 2), code(&frame, 2, x / 2, y / 2)]);
            // Lossy coding moves flat colours by a few codes.
            assert!(near(got, want, 6.0), "{}: bar {hex} came back as {got:?}", clip.name());
            checked += 1;
        }
    }
    assert!(checked >= 8 * 4, "only {checked} bars were checked: are the colour fixtures made?");
}
