//! Shows one frame of a clip in MagPlay's window until standard input closes: for checking
//! the picture (build plan M1.8; `tests/view/sway.sh` takes a screenshot of it).
//!
//!     cargo run -p magplay-view --example still -- CLIP FRAME

use magplay_core::log::{self, DebugLines};
use magplay_core::media::{self, decode::VideoDecoder};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    log::start(None, DebugLines::On);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path, frame] = args.as_slice() else {
        magplay_core::log_error!("usage: still CLIP FRAME");
        return ExitCode::from(2);
    };
    let Ok(wanted) = frame.parse::<u64>() else {
        magplay_core::log_error!("FRAME is a number: {frame:?}");
        return ExitCode::from(2);
    };
    let path = PathBuf::from(path);
    media::init();
    let frame = media::probe(&path).and_then(|info| {
        let mut decoder = VideoDecoder::open(&path, &info)?;
        loop {
            match decoder.next_frame()? {
                Some(frame) if frame.number().0 >= wanted => return Ok((frame, info.video.colour)),
                Some(_) => {}
                None => {
                    let message = format!("the clip ends before frame {wanted}");
                    return Err(magplay_core::error::Error::new(magplay_core::error::ErrorCode::BadValue, message));
                }
            }
        }
    });
    let (frame, colour) = match frame {
        Ok(found) => found,
        Err(e) => {
            magplay_core::log_error!("{}", e.message());
            return ExitCode::from(1);
        }
    };
    // No state file: a tool's window does not remember a size.
    let shown = magplay_view::window::run(
        None,
        move |ready, handle| {
            magplay_core::log_info!("showing {frame:?} on {:?}, {:?}", ready.backend, ready.drawing);
            handle.show(std::sync::Arc::new(frame), colour, magplay_view::window::Fresh::Yes);
            let ending = std::thread::spawn(move || {
                // Standard input closing is the signal to end; what it holds does not matter.
                let _ = std::io::stdin().read_to_end(&mut Vec::new());
                handle.close();
            });
            drop(ending);
        },
        |command| magplay_core::log_info!("a key gave {command:?}"),
        || (),
    );
    match shown {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            magplay_core::log_error!("{}", e.message());
            ExitCode::from(1)
        }
    }
}
