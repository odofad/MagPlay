//! The `magplay` program: the protocol on standard input and output, joining core and view.
//!
//! Thin, as the rulebook asks (§2): read the switches, start the log, open the window, run
//! the loop, and give the exit code: 0 after `quit` or when the host goes, 1 when MagPlay
//! cannot start (`no_display`, `no_gpu`), 2 for switches it does not know (written into
//! PLAN §4 at M4.5).
//!
//! The window's loop takes the main thread (`winit` needs it); the protocol loop runs on the
//! `player` thread, started once the window can draw, so `hello` can say how it draws.

mod protocol;
mod run;

use magplay_core::command::event::{Backend, Drawing, Event};
use magplay_core::log::{self, DebugLines};
use magplay_view::keys::Pressed;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

/// The switches MagPlay knows.
const USAGE: &str = "usage: magplay [--debug] [--headless]";

/// With the window or without (the test switch, PLAN §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Window,
    Headless,
}

/// What the switches ask for, or the first switch MagPlay does not know.
fn switches(args: impl Iterator<Item = String>) -> Result<(DebugLines, Mode), String> {
    let mut asked = (DebugLines::Off, Mode::Window);
    for arg in args {
        match arg.as_str() {
            "--debug" => asked.0 = DebugLines::On,
            "--headless" => asked.1 = Mode::Headless,
            _ => return Err(arg),
        }
    }
    Ok(asked)
}

fn main() -> ExitCode {
    let (debug, mode) = match switches(std::env::args().skip(1)) {
        Ok(asked) => asked,
        Err(arg) => {
            log::start(None, DebugLines::Off);
            magplay_core::log_error!("unknown switch {arg:?}; {USAGE}");
            return ExitCode::from(2);
        }
    };
    log::start(log::default_folder(), debug);
    log::panics_to_the_log();
    magplay_core::log_info!("magplay {} started", env!("CARGO_PKG_VERSION"));
    let (own, lines) = match protocol::spawn_reader(std::io::stdin()) {
        Ok(both) => both,
        Err(e) => {
            magplay_core::log_error!("cannot start reading the protocol: {e}");
            return ExitCode::from(1);
        }
    };
    match mode {
        Mode::Headless => {
            // Nothing is drawn and nothing is heard, so hello says software GL and no sound
            // device is opened (`docs/host-guide.md` §11 says what differs headless).
            let hello = run::hello(Backend::Gl, Drawing::Software);
            // On its own thread, as with the window, so a panic in the loop is a plain exit 1.
            let player = std::thread::Builder::new().name("player".into()).spawn(move || {
                let ended = run::run(&lines, &mut protocol::Writer::new(), hello, &run::NoScreen, run::Sound::Silent);
                magplay_core::log_info!("magplay ended: {}", ended.why());
            });
            match player.map(std::thread::JoinHandle::join) {
                Ok(Ok(())) => ExitCode::SUCCESS,
                Ok(Err(_)) => ExitCode::from(1),
                Err(e) => {
                    magplay_core::log_error!("cannot start the player thread: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Mode::Window => with_window(lines, own),
    }
}

/// Closes the window when the player thread ends, however it ends: a panic there must not
/// leave a window open that answers no one, and it makes the exit code 1.
struct ClosesWindow {
    handle: magplay_view::window::Handle,
    failed: Arc<AtomicBool>,
}

impl Drop for ClosesWindow {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.failed.store(true, Ordering::Relaxed);
        }
        self.handle.close();
    }
}

/// Opens the window, then runs the protocol loop on the `player` thread until it ends. The
/// window's keys join the host's lines as commands.
fn with_window(lines: Receiver<protocol::Input>, own: Sender<protocol::Input>) -> ExitCode {
    let no_player = Arc::new(AtomicBool::new(false));
    let failed = Arc::clone(&no_player);
    let on_ready = move |ready: magplay_view::window::Ready, handle: magplay_view::window::Handle| {
        let window = handle.clone();
        let closes = ClosesWindow { handle: handle.clone(), failed: Arc::clone(&failed) };
        let player = std::thread::Builder::new().name("player".into()).spawn(move || {
            let _closes = closes;
            let hello = run::hello(ready.backend, ready.drawing);
            let ended = run::run(&lines, &mut protocol::Writer::new(), hello, &handle, run::Sound::Device);
            magplay_core::log_info!("magplay ended: {}", ended.why());
        });
        if let Err(e) = player {
            // Without the player nothing answers the host: end, and exit with 1.
            magplay_core::log_error!("cannot start the player thread: {e}");
            failed.store(true, Ordering::Relaxed);
            window.close();
        }
    };
    let unseen = own.clone();
    let on_unseen = move || {
        if unseen.send(protocol::Input::Unseen).is_err() {
            magplay_core::log_debug!("the window went unseen after the player had ended");
        }
    };
    let on_key = move |pressed| {
        let input = match pressed {
            Pressed::Command(command) => protocol::Input::Own(command),
            Pressed::Host { key, mods } => protocol::Input::Key { key, mods },
        };
        if own.send(input).is_err() {
            magplay_core::log_debug!("a key came after the player had ended");
        }
    };
    // A panic in the window's loop (a drawing fault) is exit 1 like any other, said by the
    // panic hook; nothing of MagPlay's is used after it.
    let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        magplay_view::window::run(magplay_view::state::default_path(), on_ready, on_key, on_unseen)
    }));
    match started {
        Err(_) => ExitCode::from(1),
        Ok(Ok(())) if no_player.load(Ordering::Relaxed) => ExitCode::from(1),
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(error)) => {
            magplay_core::log_error!("cannot start: {}", error.message());
            // Best effort: if the host has gone, there is no one to tell.
            let _ = protocol::Writer::new().send(&Event::error(None, &error));
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(args: &[&str]) -> Result<(DebugLines, Mode), String> {
        switches(args.iter().map(ToString::to_string))
    }

    #[test]
    fn no_switches_means_a_window_and_no_debug_lines() {
        assert_eq!(asked(&[]), Ok((DebugLines::Off, Mode::Window)));
    }

    #[test]
    fn the_switches_are_read_in_any_order() {
        assert_eq!(asked(&["--headless", "--debug"]), Ok((DebugLines::On, Mode::Headless)));
    }

    #[test]
    fn an_unknown_switch_is_named() {
        assert_eq!(asked(&["--debug", "--fullscreen"]), Err("--fullscreen".to_string()));
    }
}
