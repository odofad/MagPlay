//! The FFmpeg calls the safe `ffmpeg-next` API does not cover (coding rulebook §10). Every
//! `unsafe` block of the media module is here, with its safety argument.

use ffmpeg_next as ff;
use std::ffi::CStr;
use std::os::raw::c_char;

/// FFmpeg's own name for a channel layout: `mono`, `stereo`, `5.1`, `7.1`, or
/// `8 channels` when the layout has no name. Empty if FFmpeg cannot describe it.
pub fn layout_name(layout: &ff::ChannelLayout) -> String {
    let mut buf = [0 as c_char; 64];
    let size = buf.len();
    // SAFETY: `layout.0` is a valid `AVChannelLayout` owned by `layout` and only read here.
    // `buf` is writable for `size` bytes; `av_channel_layout_describe` writes at most that
    // many, NUL-terminated, and returns a negative number on failure.
    let written = unsafe { ff::ffi::av_channel_layout_describe(&raw const layout.0, buf.as_mut_ptr(), size) };
    if written < 0 {
        return String::new();
    }
    // SAFETY: on success the buffer holds a NUL-terminated string inside its 64 bytes.
    let name = unsafe { CStr::from_ptr(buf.as_ptr()) };
    name.to_string_lossy().into_owned()
}

/// Seeks `input` so that the next packet read of stream `stream` is the keyframe at or before
/// `pts` (in the stream's time base), or the first keyframe if none is before it.
///
/// # Errors
///
/// FFmpeg's error when the file cannot be seeked.
pub fn seek_stream_to_keyframe_before(
    input: &mut ff::format::context::Input,
    stream: usize,
    pts: i64,
) -> Result<(), ff::Error> {
    let index = i32::try_from(stream).map_err(|_| ff::Error::Bug)?;
    // SAFETY: `input` owns a valid, open `AVFormatContext`; `avformat_seek_file` reads and
    // repositions it and touches nothing else. Reading from the stream's start up to `pts`
    // asks for the last keyframe at or before `pts`; FFmpeg gives the first if none is.
    let status = unsafe { ff::ffi::avformat_seek_file(input.as_mut_ptr(), index, i64::MIN, pts, pts, 0) };
    if status >= 0 {
        Ok(())
    } else {
        Err(ff::Error::from(status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_ffmpegs_names() {
        assert_eq!(layout_name(&ff::ChannelLayout::MONO), "mono");
        assert_eq!(layout_name(&ff::ChannelLayout::STEREO), "stereo");
        // FFmpeg's plain 5.1 has back speakers; its side-speaker twin is "5.1(side)".
        assert_eq!(layout_name(&ff::ChannelLayout::_5POINT1_BACK), "5.1");
        assert_eq!(layout_name(&ff::ChannelLayout::_5POINT1), "5.1(side)");
        assert_eq!(layout_name(&ff::ChannelLayout::_7POINT1), "7.1");
    }
}
