//! The colour table: how the shader turns a stream's Y′CbCr samples into R′G′B′ (coding
//! rulebook §19; PLAN §3).
//!
//! The CPU only works out these few numbers from the stream's tags; every pixel is converted
//! in the shader. A stream with no tags is BT.709, limited range (core's `Colour` says so).
//! No grading and no tone mapping: log footage is shown as it is.

use magplay_core::media::decode::PixelLayout;
use magplay_core::media::{Colour, Matrix, Range};

/// The numbers the shader needs, laid out as its `Colour` uniform (four `vec4<f32>` rows
/// for R′, G′, B′ and Y′, then one for Cb and Cr).
///
/// The shader reads each sample as `raw`, the code value over its largest (255 or 1023), and
/// computes `y = raw_y * y_scale + y_offset`, the same for Cb and Cr, then
/// `rgb = rows * (y, cb, cr)`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Conversion {
    /// R′, G′ and B′ from (Y′, Cb, Cr); the fourth number of each row is unused.
    pub rows: [[f32; 4]; 3],
    /// Y′'s scale and offset, then 1 for 10-bit samples (two bytes a sample), then unused.
    pub y: [f32; 4],
    /// Cb's and Cr's scale and offset, then unused.
    pub c: [f32; 4],
}

impl Conversion {
    /// The conversion for a stream's colour and its samples' layout.
    #[must_use]
    pub fn of(colour: Colour, layout: PixelLayout) -> Self {
        let (largest, step, ten) = match layout {
            PixelLayout::Yuv420 => (255.0, 1.0, 0.0),
            PixelLayout::Yuv420Ten => (1023.0, 4.0, 1.0),
        };
        let (y, c) = match colour.range {
            // Limited: Y′ 16–235 and Cb, Cr 16–240, at 8 bits; times 4 at 10.
            Range::Limited => ([largest / (219.0 * step), -16.0 / 219.0], [largest / (224.0 * step), -128.0 / 224.0]),
            Range::Full => ([1.0, 0.0], [1.0, -128.0 * step / largest]),
        };
        let (kr, kb) = match colour.matrix {
            Matrix::Bt601 => (0.299, 0.114),
            Matrix::Bt709 => (0.2126, 0.0722),
        };
        let kg = 1.0 - kr - kb;
        let rows = [
            [1.0, 0.0, 2.0 * (1.0 - kr), 0.0],
            [1.0, -2.0 * kb * (1.0 - kb) / kg, -2.0 * kr * (1.0 - kr) / kg, 0.0],
            [1.0, 2.0 * (1.0 - kb), 0.0, 0.0],
        ];
        Self { rows, y: [y[0], y[1], ten, 0.0], c: [c[0], c[1], 0.0, 0.0] }
    }

    /// The bytes of the uniform buffer.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        self.rows.iter().flatten().chain(&self.y).chain(&self.c).flat_map(|v| v.to_le_bytes()).collect()
    }

    /// What the shader computes for one sample's code values, as 0–255 R′G′B′. Tests only:
    /// MagPlay never converts colours on the CPU.
    #[cfg(test)]
    fn rgb(&self, codes: [u32; 3]) -> [f64; 3] {
        let largest = if self.y[2] > 0.5 { 1023.0 } else { 255.0 };
        let raw = codes.map(|v| f64::from(v) / largest);
        let y = raw[0] * f64::from(self.y[0]) + f64::from(self.y[1]);
        let cb = raw[1] * f64::from(self.c[0]) + f64::from(self.c[1]);
        let cr = raw[2] * f64::from(self.c[0]) + f64::from(self.c[1]);
        self.rows.map(|r| {
            let v = f64::from(r[0]) * y + f64::from(r[1]) * cb + f64::from(r[2]) * cr;
            v.clamp(0.0, 1.0) * 255.0
        })
    }
}

#[cfg(test)]
mod tests;
