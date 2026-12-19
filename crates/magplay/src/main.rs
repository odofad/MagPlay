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
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, Sender};

/// The switches MagPlay knows.
const USAGE: &str = "usage: magplay [--debug] [--headless]";

/// With the window or without (the test switch, PLAN §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Window,
    Headless,
}

fn main() -> ExitCode {
    let mut debug = DebugLines::Off;
    let mut mode = Mode::Window;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--debug" => debug = DebugLines::On,
            "--headless" => mode = Mode::Headless,
            _ => {
                log::start(None, DebugLines::Off);
                magplay_core::log_error!("unknown switch {arg:?}; {USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    log::start(log::default_folder(), debug);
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
            // Nothing is drawn, so hello says software GL (M4.6 documents this mode).
            let hello = run::hello(Backend::Gl, Drawing::Software);
            let ended = run::run(&lines, &mut protocol::Writer::new(), hello, &run::NoScreen);
            magplay_core::log_info!("magplay ended: {}", ended.why());
            ExitCode::SUCCESS
        }
        Mode::Window => with_window(lines, own),
    }
}

/// Opens the window, then runs the protocol loop on the `player` thread until it ends. The
/// window's keys join the host's lines as commands.
fn with_window(lines: Receiver<protocol::Input>, own: Sender<protocol::Input>) -> ExitCode {
    let on_ready = move |ready: magplay_view::window::Ready, handle: magplay_view::window::Handle| {
        let player = std::thread::Builder::new().name("player".into()).spawn(move || {
            let hello = run::hello(ready.backend, ready.drawing);
            let ended = run::run(&lines, &mut protocol::Writer::new(), hello, &handle);
            magplay_core::log_info!("magplay ended: {}", ended.why());
            handle.close();
        });
        if let Err(e) = player {
            magplay_core::log_error!("cannot start the player thread: {e}");
        }
    };
    let on_command = move |command| {
        if own.send(protocol::Input::Own(command)).is_err() {
            magplay_core::log_debug!("a key came after the player had ended");
        }
    };
    let started = magplay_view::window::run(on_ready, on_command);
    match started {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            magplay_core::log_error!("cannot start: {}", error.message());
            // Best effort: if the host has gone, there is no one to tell.
            let _ = protocol::Writer::new().send(&Event::error(None, &error));
            ExitCode::from(1)
        }
    }
}
